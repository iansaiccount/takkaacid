//! The CORGY AI synthesis engine: PCM sample playback through [`Zone`]s, two
//! oscillators, non-resonant 2-pole VDF, 6-stage VDA/VDF envelopes, pitch EG,
//! pitch/VDF MGs, and the voice pool that the polyphonic machine drives.
//!
//! Everything here runs in floating point at the engine sample rate and is
//! allocation- and lock-free: a voice copies the `Arc` handles of the zones it
//! plays when the note starts, and the render loop only touches plain numbers.

use std::f32::consts::TAU;
use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::envelope::Envelope;
use crate::pitch::midi_to_hz;
use crate::sampler::{Owner, Region, Zone};

use super::multisound::Multisound;
use super::program::{CorgyPatch, MgWave, Octave, OscMode, Oscillator};

/// The largest voice pool: sixteen single-oscillator voices, halved in double mode.
pub(crate) const MAX_VOICES: usize = 16;

/// Per-voice output gain, leaving headroom for sixteen voices.
pub(crate) const VOICE_GAIN: f32 = 0.2;

const MAX_ATTACK_SECONDS: f32 = 4.0;
const MAX_DECAY_SECONDS: f32 = 8.0;
const MAX_RELEASE_SECONDS: f32 = 8.0;
const MAX_PITCH_EG_SECONDS: f32 = 2.0;
const MAX_PITCH_EG_SEMITONES: f32 = 12.0;
const MIN_MG_HZ: f32 = 0.1;
const MAX_MG_HZ: f32 = 10.0;
const MAX_MG_DELAY_SECONDS: f32 = 2.0;
const MAX_PITCH_MG_SEMITONES: f32 = 4.0;
const MAX_VDF_MG_CUTOFF_UNITS: f32 = 40.0;
const MAX_OSC2_DELAY_SECONDS: f32 = 2.0;
const MIN_CUTOFF_HZ: f32 = 30.0;
const MAX_CUTOFF_HZ: f32 = 18_000.0;
/// How far one semitone of keyboard tracking moves the cutoff, in 0..=99 units.
const KBD_TRACK_SCALE: f32 = 1.5;

/// The decoded sample bank: one zone list per catalogue multisound.
#[derive(Debug)]
pub struct CorgyBank {
    multisounds: [Vec<Zone>; Multisound::ALL.len()],
}

impl CorgyBank {
    /// Build a bank from the 48 multisound zone lists.
    pub fn new(multisounds: [Vec<Zone>; Multisound::ALL.len()]) -> Self {
        Self { multisounds }
    }

    /// The zones of one multisound.
    pub fn zones(&self, sound: Multisound) -> &[Zone] {
        &self.multisounds[sound.index()]
    }

    /// The zone a key reaches, falling back to the first zone then silence.
    fn zone_for(&self, sound: Multisound, midi: u8) -> Option<&Zone> {
        let zones = self.zones(sound);
        zones
            .iter()
            .find(|zone| zone.covers(midi))
            .or_else(|| zones.first())
    }
}

fn octave_offset(octave: Octave) -> f32 {
    match octave {
        Octave::Down16 => -12.0,
        Octave::Normal8 => 0.0,
        Octave::Up4 => 12.0,
    }
}

/// One MG's patch fields.
#[derive(Copy, Clone)]
pub(crate) struct MgConfig {
    pub(crate) wave: MgWave,
    pub(crate) freq: u8,
    pub(crate) delay: u8,
    pub(crate) intensity: u8,
    pub(crate) osc1: bool,
    pub(crate) osc2: bool,
    pub(crate) key_sync: bool,
}

/// One oscillator's patch fields, copied out of [`CorgyPatch`] at `set_patch`.
#[derive(Copy, Clone)]
pub(crate) struct OscConfig {
    multisound: Multisound,
    octave_semitones: f32,
    interval_semitones: f32,
    detune_semitones: f32,
    delay_start: u8,
    pitch_eg: PitchEgConfig,
    cutoff: u8,
    kbd_center: u8,
    cutoff_kbd_track: i8,
    vdf_eg_intensity: i8,
    vdf_eg_time_kbd_track: i8,
    vdf_eg_time_vel_sens: i8,
    vdf_eg_intensity_vel_sens: i8,
    vdf_eg: EgConfig,
    vdf_eg_time_kbd_switch: bool,
    vdf_eg_time_vel_switch: bool,
    vda_level: u8,
    vda_kbd_center: u8,
    vda_kbd_track: i8,
    vda_velocity_sens: i8,
    vda_eg_time_kbd_track: i8,
    vda_eg_time_vel_sens: i8,
    vda_eg: EgConfig,
    vda_eg_time_kbd_switch: bool,
    vda_eg_time_vel_switch: bool,
}

impl OscConfig {
    fn new(
        patch: &CorgyPatch,
        osc: Oscillator,
        interval: f32,
        detune_cents: f32,
        delay: u8,
    ) -> Self {
        Self {
            multisound: Multisound::for_m1_slot(match osc {
                Oscillator::One => patch.osc1_multisound(),
                Oscillator::Two => patch.osc2_multisound(),
            }),
            octave_semitones: octave_offset(match osc {
                Oscillator::One => patch.osc1_octave(),
                Oscillator::Two => patch.osc2_octave(),
            }),
            interval_semitones: interval,
            detune_semitones: detune_cents / 100.0,
            delay_start: delay,
            pitch_eg: PitchEgConfig {
                start_level: patch.pitch_eg_start_level(osc),
                attack_time: patch.pitch_eg_attack_time(osc),
                attack_level: patch.pitch_eg_attack_level(osc),
                decay_time: patch.pitch_eg_decay_time(osc),
                release_time: patch.pitch_eg_release_time(osc),
                release_level: patch.pitch_eg_release_level(osc),
                time_key_track: patch.pitch_eg_time_key_track(osc),
                intensity: patch.pitch_eg_intensity(osc),
            },
            cutoff: patch.vdf_cutoff(osc),
            kbd_center: patch.vdf_kbd_center(osc),
            cutoff_kbd_track: patch.vdf_cutoff_kbd_track(osc),
            vdf_eg_intensity: patch.vdf_eg_intensity(osc),
            vdf_eg_time_kbd_track: patch.vdf_eg_time_kbd_track(osc),
            vdf_eg_time_vel_sens: patch.vdf_eg_time_vel_sens(osc),
            vdf_eg_intensity_vel_sens: patch.vdf_eg_intensity_vel_sens(osc),
            vdf_eg: EgConfig {
                attack_time: patch.vdf_eg_attack_time(osc),
                attack_level: patch.vdf_eg_attack_level(osc),
                break_point: patch.vdf_eg_break_point(osc),
                decay_time: patch.vdf_eg_decay_time(osc),
                decay_level: patch.vdf_eg_decay_level(osc),
                sustain_level: patch.vdf_eg_sustain_level(osc),
                release_time: patch.vdf_eg_release_time(osc),
                release_level: patch.vdf_eg_release_level(osc),
            },
            vdf_eg_time_kbd_switch: patch.vdf_eg_time_kbd_track_switch(osc),
            vdf_eg_time_vel_switch: patch.vdf_eg_time_vel_sens_switch(osc),
            vda_level: patch.vda_level(osc),
            vda_kbd_center: patch.vda_kbd_center(osc),
            vda_kbd_track: patch.vda_kbd_track(osc),
            vda_velocity_sens: patch.vda_velocity_sens(osc),
            vda_eg_time_kbd_track: patch.vda_eg_time_kbd_track(osc),
            vda_eg_time_vel_sens: patch.vda_eg_time_vel_sens(osc),
            vda_eg: EgConfig {
                attack_time: patch.vda_eg_attack_time(osc),
                attack_level: patch.vda_eg_attack_level(osc),
                break_point: patch.vda_eg_break_point(osc),
                decay_time: patch.vda_eg_decay_time(osc),
                decay_level: patch.vda_eg_decay_level(osc),
                sustain_level: patch.vda_eg_sustain_level(osc),
                release_time: patch.vda_eg_release_time(osc),
                release_level: 0,
            },
            vda_eg_time_kbd_switch: patch.vda_eg_time_kbd_track_switch(osc),
            vda_eg_time_vel_switch: patch.vda_eg_time_vel_sens_switch(osc),
        }
    }
}

/// Everything the render loop needs from a patch, without a heap handle.
#[derive(Copy, Clone)]
pub(crate) struct EnginePatch {
    pub(crate) osc_mode: OscMode,
    pub(crate) mono: bool,
    pub(crate) hold: bool,
    osc1: OscConfig,
    osc2: OscConfig,
    pitch_mg: MgConfig,
    vdf_mg: MgConfig,
}

impl EnginePatch {
    pub(crate) fn new(patch: &CorgyPatch) -> Self {
        let pitch_mg = MgConfig {
            wave: patch.pitch_mg_wave(),
            freq: patch.pitch_mg_freq(),
            delay: patch.pitch_mg_delay(),
            intensity: patch.pitch_mg_intensity(),
            osc1: patch.pitch_mg_osc1(),
            osc2: patch.pitch_mg_osc2(),
            key_sync: patch.pitch_mg_key_sync(),
        };
        let vdf_mg = MgConfig {
            wave: patch.vdf_mg_wave(),
            freq: patch.vdf_mg_freq(),
            delay: patch.vdf_mg_delay(),
            intensity: patch.vdf_mg_intensity(),
            osc1: patch.vdf_mg_osc1(),
            osc2: patch.vdf_mg_osc2(),
            key_sync: patch.vdf_mg_key_sync(),
        };
        Self {
            osc_mode: patch.osc_mode(),
            mono: patch.assign_mono(),
            hold: patch.assign_hold(),
            osc1: OscConfig::new(patch, Oscillator::One, 0.0, 0.0, 0),
            osc2: OscConfig::new(
                patch,
                Oscillator::Two,
                f32::from(patch.osc2_interval()),
                f32::from(patch.osc2_detune()),
                patch.osc2_delay(),
            ),
            pitch_mg,
            vdf_mg,
        }
    }

    pub(crate) fn is_double(&self) -> bool {
        match self.osc_mode {
            OscMode::Single => false,
            OscMode::Double => true,
        }
    }

    pub(crate) fn advance_pitch_mg(&self, phase: &mut f32, sample_rate: f32) {
        advance_phase(phase, self.pitch_mg.freq, sample_rate);
    }

    pub(crate) fn advance_vdf_mg(&self, phase: &mut f32, sample_rate: f32) {
        advance_phase(phase, self.vdf_mg.freq, sample_rate);
    }
}

fn advance_phase(phase: &mut f32, freq: u8, sample_rate: f32) {
    *phase += mg_rate_hz(freq) / sample_rate;
    if *phase >= 1.0 {
        *phase -= phase.floor();
    }
}

fn mg_rate_hz(freq: u8) -> f32 {
    let t = f32::from(freq.min(99)) / 99.0;
    MIN_MG_HZ + t * t * (MAX_MG_HZ - MIN_MG_HZ)
}

fn mg_shape(wave: MgWave, phase: f32) -> f32 {
    match wave {
        MgWave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        MgWave::SawUp => phase * 2.0 - 1.0,
        MgWave::SawDown => 1.0 - phase * 2.0,
        MgWave::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

fn time_seconds(value: u8, max_seconds: f32) -> f32 {
    let t = f32::from(value.min(99)) / 99.0;
    t * t * max_seconds
}

fn level_of(value: u8) -> f32 {
    f32::from(value.min(99)) / 99.0
}

fn signed_level(value: i8) -> f32 {
    f32::from(value.clamp(-99, 99)) / 99.0
}

/// The 6-stage VDA/VDF envelope parameters.
#[derive(Copy, Clone)]
struct EgConfig {
    attack_time: u8,
    attack_level: u8,
    break_point: u8,
    decay_time: u8,
    decay_level: u8,
    sustain_level: u8,
    release_time: u8,
    release_level: u8,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum EgPhase {
    Attack,
    DecayToBreak,
    DecayToLevel,
    SustainRamp,
    Hold,
    Release,
    Finished,
}

/// One six-stage envelope runner: attack, decay through the break point to the
/// decay level, a short move to the sustain level, sustain hold, and release.
#[derive(Copy, Clone)]
struct SixStageEnvelope {
    sample_rate: f32,
    config: EgConfig,
    phase: EgPhase,
    level: f32,
    target: f32,
    step: f32,
    time_scale: f32,
    finished: bool,
}

impl SixStageEnvelope {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            config: EgConfig {
                attack_time: 0,
                attack_level: 99,
                break_point: 99,
                decay_time: 0,
                decay_level: 99,
                sustain_level: 99,
                release_time: 0,
                release_level: 0,
            },
            phase: EgPhase::Finished,
            level: 0.0,
            target: 0.0,
            step: 0.0,
            time_scale: 1.0,
            finished: true,
        }
    }

    fn set_config(&mut self, config: EgConfig) {
        self.config = config;
    }

    fn enter(&mut self, phase: EgPhase, target: f32, seconds: f32) {
        self.phase = phase;
        self.target = target;
        let samples = seconds / self.time_scale * self.sample_rate;
        if samples <= 0.0 || (target - self.level).abs() < 1e-9 {
            self.step = 0.0;
        } else {
            self.step = (target - self.level) / samples;
        }
    }

    fn gate_on(&mut self, time_scale: f32) {
        self.time_scale = finite_scale(time_scale);
        self.level = 0.0;
        self.finished = false;
        self.enter(
            EgPhase::Attack,
            level_of(self.config.attack_level),
            time_seconds(self.config.attack_time, MAX_ATTACK_SECONDS),
        );
    }

    fn gate_off(&mut self) {
        if self.finished {
            return;
        }
        self.enter(
            EgPhase::Release,
            level_of(self.config.release_level),
            time_seconds(self.config.release_time, MAX_RELEASE_SECONDS),
        );
    }

    fn advance(&mut self) {
        let decay = time_seconds(self.config.decay_time, MAX_DECAY_SECONDS);
        match self.phase {
            EgPhase::Attack => self.enter(
                EgPhase::DecayToBreak,
                level_of(self.config.break_point),
                decay * 0.5,
            ),
            EgPhase::DecayToBreak => self.enter(
                EgPhase::DecayToLevel,
                level_of(self.config.decay_level),
                decay * 0.5,
            ),
            EgPhase::DecayToLevel => self.enter(
                EgPhase::SustainRamp,
                level_of(self.config.sustain_level),
                decay * 0.25,
            ),
            EgPhase::SustainRamp => {
                self.phase = EgPhase::Hold;
                self.level = level_of(self.config.sustain_level);
                self.target = self.level;
                self.step = 0.0;
            }
            EgPhase::Hold => {}
            EgPhase::Release => {
                self.phase = EgPhase::Finished;
                self.finished = true;
                self.step = 0.0;
            }
            EgPhase::Finished => {}
        }
    }

    fn tick(&mut self) -> f32 {
        if !self.finished {
            for _ in 0..8 {
                match self.phase {
                    EgPhase::Hold | EgPhase::Finished => break,
                    _ => {}
                }
                let diff = self.target - self.level;
                if self.step == 0.0 || diff == 0.0 || diff.abs() <= self.step.abs() {
                    self.level = self.target;
                    self.advance();
                } else {
                    self.level += self.step;
                    break;
                }
            }
        }
        self.level
    }

    fn is_finished(&self) -> bool {
        self.finished
    }

    fn level(&self) -> f32 {
        self.level
    }
}

fn finite_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(0.05, 20.0)
    } else {
        1.0
    }
}

/// How much keyboard/velocity time modulation speeds or slows an envelope.
/// Larger than one shortens the envelope.
fn eg_time_scale(
    key: f32,
    velocity: f32,
    kbd_switch: bool,
    kbd_track: i8,
    vel_switch: bool,
    vel_sens: i8,
) -> f32 {
    let mut scale = 1.0f32;
    if kbd_switch {
        let octaves = (key - 60.0) / 12.0;
        scale *= 2f32.powf(octaves * f32::from(kbd_track) / 99.0);
    }
    if vel_switch {
        let offset = velocity.clamp(0.0, 1.0) * 2.0 - 1.0;
        scale *= 2f32.powf(offset * f32::from(vel_sens) / 99.0);
    }
    finite_scale(scale)
}

#[derive(Copy, Clone)]
struct PitchEgConfig {
    start_level: i8,
    attack_time: u8,
    attack_level: i8,
    decay_time: u8,
    release_time: u8,
    release_level: i8,
    time_key_track: i8,
    intensity: u8,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum PitchEgPhase {
    Attack,
    Decay,
    Hold,
    Release,
    Finished,
}

#[derive(Copy, Clone)]
struct PitchEgState {
    sample_rate: f32,
    config: PitchEgConfig,
    phase: PitchEgPhase,
    level: f32,
    target: f32,
    step: f32,
    time_scale: f32,
    finished: bool,
}

impl PitchEgState {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            config: PitchEgConfig {
                start_level: 0,
                attack_time: 0,
                attack_level: 0,
                decay_time: 0,
                release_time: 0,
                release_level: 0,
                time_key_track: 0,
                intensity: 0,
            },
            phase: PitchEgPhase::Finished,
            level: 0.0,
            target: 0.0,
            step: 0.0,
            time_scale: 1.0,
            finished: true,
        }
    }

    fn set_config(&mut self, config: PitchEgConfig) {
        self.config = config;
    }

    fn enter(&mut self, phase: PitchEgPhase, target: f32, seconds: f32) {
        self.phase = phase;
        self.target = target;
        let samples = seconds / self.time_scale * self.sample_rate;
        if samples <= 0.0 || (target - self.level).abs() < 1e-9 {
            self.step = 0.0;
        } else {
            self.step = (target - self.level) / samples;
        }
    }

    fn gate_on(&mut self, config: PitchEgConfig, key: f32) {
        self.config = config;
        let octaves = (key - 60.0) / 12.0;
        let scale = 2f32.powf(octaves * f32::from(config.time_key_track) / 99.0);
        self.time_scale = finite_scale(scale);
        self.level = signed_level(config.start_level);
        self.finished = false;
        self.enter(
            PitchEgPhase::Attack,
            signed_level(config.attack_level),
            time_seconds(config.attack_time, MAX_PITCH_EG_SECONDS),
        );
    }

    fn gate_off(&mut self) {
        if self.finished {
            return;
        }
        self.enter(
            PitchEgPhase::Release,
            signed_level(self.config.release_level),
            time_seconds(self.config.release_time, MAX_PITCH_EG_SECONDS),
        );
    }

    fn advance(&mut self) {
        match self.phase {
            PitchEgPhase::Attack => self.enter(
                PitchEgPhase::Decay,
                0.0,
                time_seconds(self.config.decay_time, MAX_PITCH_EG_SECONDS),
            ),
            PitchEgPhase::Decay => {
                self.phase = PitchEgPhase::Hold;
                self.level = 0.0;
                self.target = 0.0;
                self.step = 0.0;
            }
            PitchEgPhase::Hold => {}
            PitchEgPhase::Release => {
                self.phase = PitchEgPhase::Finished;
                self.finished = true;
                self.step = 0.0;
            }
            PitchEgPhase::Finished => {}
        }
    }

    fn tick(&mut self) -> f32 {
        if !self.finished {
            for _ in 0..6 {
                match self.phase {
                    PitchEgPhase::Hold | PitchEgPhase::Finished => break,
                    _ => {}
                }
                let diff = self.target - self.level;
                if self.step == 0.0 || diff == 0.0 || diff.abs() <= self.step.abs() {
                    self.level = self.target;
                    self.advance();
                } else {
                    self.level += self.step;
                    break;
                }
            }
        }
        self.level * level_of(self.config.intensity) * MAX_PITCH_EG_SEMITONES
    }
}

/// One oscillator's amplitude/pitch/filter state plus its MG phase and delay.
#[derive(Copy, Clone)]
struct MgState {
    phase: f32,
    delay_pos: f32,
}

impl MgState {
    fn new() -> Self {
        Self {
            phase: 0.0,
            delay_pos: 0.0,
        }
    }

    fn trigger(&mut self, free_phase: f32, key_sync: bool) {
        self.phase = if key_sync { 0.0 } else { free_phase };
        self.delay_pos = 0.0;
    }

    fn next(&mut self, config: &MgConfig, sample_rate: f32, free_phase: f32, enabled: bool) -> f32 {
        if !enabled {
            return 0.0;
        }
        let delay = time_seconds(config.delay, MAX_MG_DELAY_SECONDS);
        let gain = if delay <= 0.0 {
            1.0
        } else {
            let gain = (self.delay_pos / delay).clamp(0.0, 1.0);
            self.delay_pos = (self.delay_pos + 1.0 / sample_rate).min(delay);
            gain
        };
        let phase = if config.key_sync {
            self.phase
        } else {
            free_phase
        };
        let shape = mg_shape(config.wave, phase);
        if config.key_sync {
            self.phase += mg_rate_hz(config.freq) / sample_rate;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
            }
        }
        shape * gain
    }
}

#[derive(Clone)]
struct SampleState {
    sample: Arc<[f32]>,
    root_hz: f32,
    region: Region,
    level: f32,
}

impl SampleState {
    fn from_zone(zone: &Zone) -> Self {
        Self {
            sample: Arc::clone(&zone.sample),
            root_hz: zone.root_hz.max(1.0),
            region: zone.region,
            level: zone.level,
        }
    }
}

struct OscState {
    sample_rate: f32,
    sample: Option<SampleState>,
    position: f32,
    filter1: f32,
    filter2: f32,
    delay_remaining: f32,
    delay_started: bool,
    enabled: bool,
    pitch_eg: PitchEgState,
    vdf_eg: SixStageEnvelope,
    vda_eg: SixStageEnvelope,
    pitch_mg: MgState,
    vdf_mg: MgState,
}

impl OscState {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            sample: None,
            position: 0.0,
            filter1: 0.0,
            filter2: 0.0,
            delay_remaining: 0.0,
            delay_started: true,
            enabled: false,
            pitch_eg: PitchEgState::new(sample_rate),
            vdf_eg: SixStageEnvelope::new(sample_rate),
            vda_eg: SixStageEnvelope::new(sample_rate),
            pitch_mg: MgState::new(),
            vdf_mg: MgState::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn retrigger(
        &mut self,
        config: &OscConfig,
        zone: Option<&Zone>,
        key: f32,
        velocity: f32,
        is_osc2: bool,
    ) {
        let sample = zone.map(SampleState::from_zone);
        self.position = sample.as_ref().map_or(0.0, |sample| sample.region.start);
        self.sample = sample;
        self.filter1 = 0.0;
        self.filter2 = 0.0;
        self.delay_remaining = if is_osc2 {
            time_seconds(config.delay_start, MAX_OSC2_DELAY_SECONDS) * self.sample_rate
        } else {
            0.0
        };
        self.delay_started = self.delay_remaining <= 0.0;
        self.enabled = true;
        self.pitch_eg.gate_on(config.pitch_eg, key);
        self.vdf_eg.set_config(config.vdf_eg);
        self.vdf_eg.gate_on(eg_time_scale(
            key,
            velocity,
            config.vdf_eg_time_kbd_switch,
            config.vdf_eg_time_kbd_track,
            config.vdf_eg_time_vel_switch,
            config.vdf_eg_time_vel_sens,
        ));
        self.vda_eg.set_config(config.vda_eg);
        self.vda_eg.gate_on(eg_time_scale(
            key,
            velocity,
            config.vda_eg_time_kbd_switch,
            config.vda_eg_time_kbd_track,
            config.vda_eg_time_vel_switch,
            config.vda_eg_time_vel_sens,
        ));
    }

    fn apply_patch(&mut self, config: &OscConfig) {
        self.pitch_eg.set_config(config.pitch_eg);
        self.vdf_eg.set_config(config.vdf_eg);
        self.vda_eg.set_config(config.vda_eg);
    }

    fn note_off(&mut self) {
        self.delay_started = true;
        self.delay_remaining = 0.0;
        self.pitch_eg.gate_off();
        self.vdf_eg.gate_off();
        self.vda_eg.gate_off();
    }

    fn is_finished(&self) -> bool {
        !self.enabled || self.vda_eg.is_finished()
    }

    fn level(&self) -> f32 {
        if self.enabled {
            self.vda_eg.level()
        } else {
            0.0
        }
    }

    fn read_sample(&mut self, hz: f32) -> f32 {
        let Some(sample) = &self.sample else {
            return 0.0;
        };
        if sample.sample.is_empty() {
            return 0.0;
        }
        if let Some(loop_region) = sample.region.sustain {
            let loop_len = loop_region.end - loop_region.start;
            if loop_len > 0.0 && self.position >= loop_region.end {
                self.position =
                    loop_region.start + (self.position - loop_region.end).rem_euclid(loop_len);
            }
        } else if self.position >= sample.region.end {
            return 0.0;
        }
        let len = sample.sample.len();
        let pos = self.position.clamp(0.0, (len - 1) as f32);
        let index = pos.floor() as usize;
        let next = (index + 1).min(len - 1);
        let frac = pos - index as f32;
        let value = sample.sample[index] * (1.0 - frac) + sample.sample[next] * frac;
        self.position += hz / sample.root_hz;
        value * sample.level
    }

    #[allow(clippy::too_many_arguments)]
    fn tick(
        &mut self,
        config: &OscConfig,
        key: f32,
        velocity: f32,
        transpose: f32,
        pitch_mg: f32,
        vdf_mg: f32,
        override_amp: Option<f32>,
    ) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        if !self.delay_started {
            self.delay_remaining -= 1.0;
            if self.delay_remaining > 0.0 {
                return 0.0;
            }
            self.delay_started = true;
        }
        let vda_env = self.vda_eg.tick();
        let vdf_env = self.vdf_eg.tick();
        let pitch_eg = self.pitch_eg.tick();
        let note = key
            + transpose
            + config.octave_semitones
            + config.interval_semitones
            + config.detune_semitones
            + pitch_mg
            + pitch_eg;
        let hz = midi_to_hz(note);

        let key_offset = (f32::from(config.cutoff_kbd_track) / 99.0)
            * (key - f32::from(config.kbd_center))
            * KBD_TRACK_SCALE;
        let vel_bipolar = velocity.clamp(0.0, 1.0) * 2.0 - 1.0;
        let intensity = f32::from(config.vdf_eg_intensity)
            * (1.0 + (f32::from(config.vdf_eg_intensity_vel_sens) / 99.0) * vel_bipolar);
        let cutoff = f32::from(config.cutoff) + key_offset + intensity * vdf_env + vdf_mg;
        let cutoff = cutoff.clamp(0.0, 99.0);
        let cutoff_hz = MIN_CUTOFF_HZ * (MAX_CUTOFF_HZ / MIN_CUTOFF_HZ).powf(cutoff / 99.0);
        let coeff = (1.0 - (-TAU * cutoff_hz / self.sample_rate).exp()).clamp(0.0, 1.0);

        let raw = self.read_sample(hz);
        self.filter1 += coeff * (raw - self.filter1);
        self.filter2 += coeff * (self.filter1 - self.filter2);

        let amp = override_amp.unwrap_or(vda_env);
        let vda_level = f32::from(config.vda_level) / 99.0;
        let key_gain = (1.0
            + (f32::from(config.vda_kbd_track) / 99.0)
                * ((key - f32::from(config.vda_kbd_center)) / 48.0))
            .clamp(0.0, 2.0);
        let vel_gain = velocity_gain(config.vda_velocity_sens, velocity);
        self.filter2 * amp * vda_level * key_gain * vel_gain
    }
}

fn velocity_gain(sensitivity: i8, velocity: f32) -> f32 {
    let s = (f32::from(sensitivity) / 99.0).clamp(-1.0, 1.0);
    let v = velocity.clamp(0.0, 1.0);
    if s >= 0.0 {
        1.0 - s * (1.0 - v)
    } else {
        1.0 + s * v
    }
}

/// One polyphonic voice: two oscillators and the shared ADSR override.
pub(crate) struct CorVoice {
    pub(crate) active: bool,
    pub(crate) owner: Option<Owner>,
    pub(crate) midi: Option<u8>,
    pub(crate) note: u8,
    pub(crate) velocity: f32,
    pub(crate) age: u64,
    sample_rate: f32,
    osc1: OscState,
    osc2: OscState,
    amp_override: Envelope,
    override_active: bool,
}

impl CorVoice {
    pub(crate) fn new(sample_rate: f32) -> Self {
        let sample_rate = sample_rate.max(1.0);
        Self {
            active: false,
            owner: None,
            midi: None,
            note: 60,
            velocity: 0.0,
            age: 0,
            sample_rate,
            osc1: OscState::new(sample_rate),
            osc2: OscState::new(sample_rate),
            amp_override: Envelope::new(sample_rate),
            override_active: false,
        }
    }

    fn apply_amp_env_settings(&mut self, settings: AmpEnvSettings) {
        let mapped = settings.clamped().mapped();
        self.amp_override.set_attack_ms(mapped.attack_ms);
        self.amp_override.set_decay_seconds(mapped.decay_seconds);
        self.amp_override.set_sustain(mapped.sustain);
        self.amp_override.set_release_ms(mapped.release_ms);
    }

    pub(crate) fn set_override(
        &mut self,
        active: bool,
        was_active: bool,
        settings: AmpEnvSettings,
    ) {
        if !active {
            self.override_active = false;
            return;
        }
        if self.owner.is_some() {
            self.apply_amp_env_settings(settings);
            if !was_active && self.active {
                self.amp_override.gate_on();
            }
            self.override_active = true;
        } else if self.override_active {
            // A released voice already running the override's release tail keeps
            // its release going; never gate it back on and sustain forever.
            self.apply_amp_env_settings(settings);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn retrigger(
        &mut self,
        engine: &EnginePatch,
        bank: &CorgyBank,
        note: u8,
        velocity: f32,
        age: u64,
        settings: AmpEnvSettings,
        override_active: bool,
        pitch_free: f32,
        vdf_free: f32,
    ) {
        self.active = true;
        self.note = note;
        self.velocity = velocity.clamp(0.0, 1.0);
        self.age = age;
        let key = f32::from(note);
        let zone1 = bank.zone_for(engine.osc1.multisound, note);
        self.osc1
            .retrigger(&engine.osc1, zone1, key, self.velocity, false);
        self.osc1
            .pitch_mg
            .trigger(pitch_free, engine.pitch_mg.key_sync);
        self.osc1.vdf_mg.trigger(vdf_free, engine.vdf_mg.key_sync);
        if engine.is_double() {
            let zone2 = bank.zone_for(engine.osc2.multisound, note);
            self.osc2
                .retrigger(&engine.osc2, zone2, key, self.velocity, true);
            self.osc2
                .pitch_mg
                .trigger(pitch_free, engine.pitch_mg.key_sync);
            self.osc2.vdf_mg.trigger(vdf_free, engine.vdf_mg.key_sync);
        } else {
            self.osc2.enabled = false;
        }
        self.override_active = override_active;
        if override_active {
            self.apply_amp_env_settings(settings);
            self.amp_override.silence_now();
            self.amp_override.gate_on();
        }
    }

    pub(crate) fn apply_patch(&mut self, engine: &EnginePatch, bank: &CorgyBank) {
        self.osc1.apply_patch(&engine.osc1);
        if !engine.is_double() {
            self.osc2.enabled = false;
            return;
        }
        self.osc2.apply_patch(&engine.osc2);
        // Only a held voice starts the second oscillator on a patch change; a
        // released voice must not retrigger an un-gated OSC2 that never ends.
        if !self.osc2.enabled && self.owner.is_some() {
            let key = f32::from(self.note);
            let zone2 = bank.zone_for(engine.osc2.multisound, self.note);
            self.osc2
                .retrigger(&engine.osc2, zone2, key, self.velocity, true);
        }
    }

    pub(crate) fn deactivate(&mut self) {
        self.active = false;
        self.owner = None;
        self.midi = None;
    }

    pub(crate) fn note_off(&mut self) {
        if !self.active {
            return;
        }
        self.osc1.note_off();
        if self.osc2.enabled {
            self.osc2.note_off();
        }
        if self.override_active {
            self.amp_override.gate_off();
        }
        self.owner = None;
        self.midi = None;
    }

    pub(crate) fn panic(&mut self) {
        self.deactivate();
        self.amp_override.silence_now();
    }

    pub(crate) fn level(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let env = if self.override_active {
            self.amp_override.level()
        } else {
            self.osc1.level().max(if self.osc2.enabled {
                self.osc2.level()
            } else {
                0.0
            })
        };
        env * self.velocity
    }

    pub(crate) fn is_finished(&self, engine: &EnginePatch) -> bool {
        if !self.active {
            return true;
        }
        if self.override_active {
            return self.amp_override.is_idle();
        }
        self.osc1.is_finished()
            && if engine.is_double() {
                self.osc2.is_finished()
            } else {
                true
            }
    }

    pub(crate) fn tick(
        &mut self,
        engine: &EnginePatch,
        transpose: f32,
        pitch_free: f32,
        vdf_free: f32,
    ) -> f32 {
        if !self.active {
            return 0.0;
        }
        let pitch_enabled = engine.pitch_mg.osc1 || engine.pitch_mg.osc2;
        let vdf_enabled = engine.vdf_mg.osc1 || engine.vdf_mg.osc2;
        let pitch_shape = self.osc1.pitch_mg.next(
            &engine.pitch_mg,
            self.sample_rate,
            pitch_free,
            pitch_enabled,
        );
        let vdf_shape =
            self.osc1
                .vdf_mg
                .next(&engine.vdf_mg, self.sample_rate, vdf_free, vdf_enabled);
        let pitch_depth = level_of(engine.pitch_mg.intensity) * MAX_PITCH_MG_SEMITONES;
        let vdf_depth = level_of(engine.vdf_mg.intensity) * MAX_VDF_MG_CUTOFF_UNITS;
        let pitch_signal = pitch_shape * pitch_depth;
        let vdf_signal = vdf_shape * vdf_depth;
        let pitch1 = if engine.pitch_mg.osc1 {
            pitch_signal
        } else {
            0.0
        };
        let pitch2 = if engine.pitch_mg.osc2 {
            pitch_signal
        } else {
            0.0
        };
        let vdf1 = if engine.vdf_mg.osc1 { vdf_signal } else { 0.0 };
        let vdf2 = if engine.vdf_mg.osc2 { vdf_signal } else { 0.0 };

        let override_amp = if self.override_active {
            Some(self.amp_override.next())
        } else {
            None
        };
        let key = f32::from(self.note);
        let out1 = self.osc1.tick(
            &engine.osc1,
            key,
            self.velocity,
            transpose,
            pitch1,
            vdf1,
            override_amp,
        );
        let out2 = if engine.is_double() {
            self.osc2.tick(
                &engine.osc2,
                key,
                self.velocity,
                transpose,
                pitch2,
                vdf2,
                override_amp,
            )
        } else {
            0.0
        };
        (out1 + out2) * VOICE_GAIN
    }
}
