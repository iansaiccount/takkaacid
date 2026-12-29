//! The polyphonic CEAZY machine and its rack-facing performer wrapper.
//!
//! Two phase-distortion lines per voice: eight single-line voice slots in the
//! `1` and `2` modes, and four paired slots in `1+1'` and `1+2'`. A paired slot
//! runs line 1 together with a detuned copy of line 1 (or line 2), with the
//! patch's ring or noise modulation on the second line. The CZ has no filter,
//! no chorus and a mono output, so the stereo render duplicates the mono mix.
//!
//! The eight-step DCA envelope normally shapes amplitude; the shared `ADSR`
//! box is a live macro: while it equals [`CeazyPatch::amp_env`] the full
//! 8-step DCA runs, and a moved box overrides both lines' DCA with the shared
//! ADSR envelope until another voice is loaded.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::envelope::Envelope;
use crate::midi_fx::{self, Token};
use crate::pattern::Pattern;
use crate::pitch::midi_to_hz;
use crate::sampler::{
    FxBridge, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer, PolyPatternFx, PolyPlayer,
    PolySurface,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::velocity_to_gain;

use super::env::{EnvelopeKind, EnvelopeRunner, dca_rate_scale, dcw_effect_scale};
use super::patch::{CeazyPatch, LineSelect, Modulation, StepEnvelope, VibratoWave, Waveform};
use super::pd::PdOscillator;
use super::vibrato::VibratoLfo;

/// The largest pool: eight voices when a single line plays.
const MAX_SLOTS: usize = 8;
/// The render inner block length, matching the Junior/FM machines.
const BLOCK: usize = 64;
/// Per-voice output gain, leaving headroom for eight voices.
const VOICE_GAIN: f32 = 0.25;

/// One line's patch fields, copied into the machine at `set_patch`.
#[derive(Copy, Clone)]
struct LineConfig {
    wave: Waveform,
    second: Option<Waveform>,
    dca: StepEnvelope,
    dcw: StepEnvelope,
    dco: StepEnvelope,
    dca_key_follow: u8,
    dcw_key_follow: u8,
}

/// Everything the render loop needs from the patch, without a heap handle.
#[derive(Copy, Clone)]
struct EnginePatch {
    line_select: LineSelect,
    octave_offset: f32,
    detune: f32,
    vibrato_wave: VibratoWave,
    vibrato_delay: u8,
    vibrato_rate: u8,
    vibrato_depth: u8,
    modulation: Modulation,
    lines: [LineConfig; 2],
}

impl EnginePatch {
    fn new(patch: &CeazyPatch) -> Self {
        let line = |line1: bool| {
            let (wave, second, dca, dcw, dco, dca_key, dcw_key) = if line1 {
                (
                    patch.line1_first_wave(),
                    patch.line1_second_wave(),
                    patch.line1_dca_envelope(),
                    patch.line1_dcw_envelope(),
                    patch.line1_dco_envelope(),
                    patch.line1_dca_key_follow(),
                    patch.line1_dcw_key_follow(),
                )
            } else {
                (
                    patch.line2_first_wave(),
                    patch.line2_second_wave(),
                    patch.line2_dca_envelope(),
                    patch.line2_dcw_envelope(),
                    patch.line2_dco_envelope(),
                    patch.line2_dca_key_follow(),
                    patch.line2_dcw_key_follow(),
                )
            };
            LineConfig {
                wave,
                second,
                dca,
                dcw,
                dco,
                dca_key_follow: dca_key,
                dcw_key_follow: dcw_key,
            }
        };
        let magnitude = f32::from(patch.detune_octave()) * 12.0
            + f32::from(patch.detune_note())
            + f32::from(patch.detune_fine()) / 60.0;
        Self {
            line_select: patch.line_select(),
            octave_offset: f32::from(patch.octave()) * 12.0,
            detune: if patch.detune_down() {
                -magnitude
            } else {
                magnitude
            },
            vibrato_wave: patch.vibrato_wave(),
            vibrato_delay: patch.vibrato_delay(),
            vibrato_rate: patch.vibrato_rate(),
            vibrato_depth: patch.vibrato_depth(),
            modulation: patch.line1_modulation(),
            lines: [line(true), line(false)],
        }
    }

    fn voice_limit(&self) -> usize {
        match self.line_select {
            LineSelect::One | LineSelect::Two => MAX_SLOTS,
            LineSelect::OnePlusOne | LineSelect::OnePlusTwo => MAX_SLOTS / 2,
        }
    }

    fn second_line_config(&self) -> &LineConfig {
        match self.line_select {
            LineSelect::OnePlusOne => &self.lines[0],
            LineSelect::OnePlusTwo => &self.lines[1],
            LineSelect::One | LineSelect::Two => &self.lines[1],
        }
    }
}

/// One line's oscillator and three 8-step envelopes.
struct LineState {
    osc: PdOscillator,
    dca: EnvelopeRunner,
    dcw: EnvelopeRunner,
    dco: EnvelopeRunner,
}

impl LineState {
    fn new(sample_rate: f32) -> Self {
        let empty = StepEnvelope::default();
        Self {
            osc: PdOscillator::new(sample_rate),
            dca: EnvelopeRunner::new(sample_rate, EnvelopeKind::Dca, empty),
            dcw: EnvelopeRunner::new(sample_rate, EnvelopeKind::Dcw, empty),
            dco: EnvelopeRunner::new(sample_rate, EnvelopeKind::Dco, empty),
        }
    }

    fn retrigger(&mut self, config: &LineConfig) {
        self.osc.reset();
        self.osc.set_waveforms(config.wave, config.second);
        self.dca.set_envelope(config.dca);
        self.dca.gate_on();
        self.dcw.set_envelope(config.dcw);
        self.dcw.gate_on();
        self.dco.set_envelope(config.dco);
        self.dco.gate_on();
    }

    fn apply_config(&mut self, config: &LineConfig) {
        self.osc.set_waveforms(config.wave, config.second);
        self.dca.set_envelope(config.dca);
        self.dcw.set_envelope(config.dcw);
        self.dco.set_envelope(config.dco);
    }

    #[allow(clippy::too_many_arguments)]
    fn tick(
        &mut self,
        config: &LineConfig,
        base_note: f32,
        octave_offset: f32,
        detune: f32,
        vibrato: f32,
        pitch_mod: f32,
        override_amp: Option<f32>,
    ) -> f32 {
        let dco_offset = self.dco.tick(1.0);
        let hz = midi_to_hz(base_note + octave_offset + detune + vibrato + pitch_mod + dco_offset);
        self.osc.set_frequency(hz);
        self.osc.set_waveforms(config.wave, config.second);
        let dcw = self.dcw.tick(1.0) * dcw_effect_scale(base_note, config.dcw_key_follow);
        self.osc.set_dcw(dcw);
        let dca = self
            .dca
            .tick(dca_rate_scale(base_note, config.dca_key_follow));
        let amp = match override_amp {
            Some(level) => level,
            None => dca,
        };
        self.osc.next_sample() * amp
    }
}

/// One voice slot: two line states, the vibrato LFO and the shared-ADSR
/// override for this voice.
struct CeazyVoice {
    line1: LineState,
    line2: LineState,
    vibrato: VibratoLfo,
    amp_override: Envelope,
    override_active: bool,
    noise_state: u32,
    noise_pm: f32,
    noise_counter: u32,
    active: bool,
    owner: Option<Owner>,
    midi: Option<u8>,
    note: u8,
    velocity: f32,
    age: u64,
}

impl CeazyVoice {
    fn new(sample_rate: f32) -> Self {
        Self {
            line1: LineState::new(sample_rate),
            line2: LineState::new(sample_rate),
            vibrato: VibratoLfo::new(sample_rate),
            amp_override: Envelope::new(sample_rate),
            override_active: false,
            noise_state: 1,
            noise_pm: 0.0,
            noise_counter: 0,
            active: false,
            owner: None,
            midi: None,
            note: 60,
            velocity: 0.0,
            age: 0,
        }
    }

    fn apply_amp_env_settings(&mut self, settings: AmpEnvSettings) {
        let mapped = settings.clamped().mapped();
        self.amp_override.set_attack_ms(mapped.attack_ms);
        self.amp_override.set_decay_seconds(mapped.decay_seconds);
        self.amp_override.set_sustain(mapped.sustain);
        self.amp_override.set_release_ms(mapped.release_ms);
    }

    fn set_override(&mut self, active: bool, was_active: bool, settings: AmpEnvSettings) {
        if active {
            self.apply_amp_env_settings(settings);
            if !was_active && self.active {
                self.amp_override.gate_on();
            }
            self.override_active = true;
        } else {
            self.override_active = false;
        }
    }

    fn retrigger(&mut self, engine: &EnginePatch, settings: AmpEnvSettings, override_active: bool) {
        self.line1.retrigger(&engine.lines[0]);
        let second = engine.second_line_config();
        self.line2.retrigger(second);
        self.vibrato.trigger();
        self.vibrato.set(
            engine.vibrato_wave,
            engine.vibrato_delay,
            engine.vibrato_rate,
            engine.vibrato_depth,
        );
        self.override_active = override_active;
        if override_active {
            self.apply_amp_env_settings(settings);
            self.amp_override.silence_now();
            self.amp_override.gate_on();
        }
        self.noise_state = (0x9E37_79B9u32
            ^ (u32::from(self.note) << 16)
            ^ (self.age as u32).wrapping_mul(0x85EB_CA6B))
        .max(1);
        self.noise_pm = 0.0;
        self.noise_counter = 0;
    }

    fn apply_patch(&mut self, engine: &EnginePatch) {
        self.line1.apply_config(&engine.lines[0]);
        self.line2.apply_config(engine.second_line_config());
        self.vibrato.set(
            engine.vibrato_wave,
            engine.vibrato_delay,
            engine.vibrato_rate,
            engine.vibrato_depth,
        );
    }

    fn note_off(&mut self) {
        if self.active {
            self.line1.dca.gate_off();
            self.line2.dca.gate_off();
            if self.override_active {
                self.amp_override.gate_off();
            }
            self.owner = None;
            self.midi = None;
        }
    }

    fn level(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        if self.override_active {
            self.amp_override.level() * self.velocity
        } else {
            self.line1.dca.value().max(self.line2.dca.value()) * self.velocity
        }
    }

    fn is_finished(&self, engine: &EnginePatch) -> bool {
        if self.override_active {
            return self.amp_override.is_idle();
        }
        let silent_line = |line: &LineState| line.dca.is_finished() && line.dca.value() < 1e-3;
        match engine.line_select {
            LineSelect::One => silent_line(&self.line1),
            LineSelect::Two => silent_line(&self.line2),
            LineSelect::OnePlusOne | LineSelect::OnePlusTwo => {
                silent_line(&self.line1) && silent_line(&self.line2)
            }
        }
    }

    fn tick(&mut self, engine: &EnginePatch, transpose: i32) -> f32 {
        let base_note = f32::from(self.note) + transpose as f32;
        let vibrato = self.vibrato.next();

        // The uPD933 re-evaluates its noise-driven pitch bit every eight samples.
        if self.noise_counter & 7 == 0 {
            let mut state = self.noise_state;
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            self.noise_state = state;
            self.noise_pm = if state & 1 != 0 { 32.0 } else { 0.0 };
        }
        self.noise_counter = self.noise_counter.wrapping_add(1);

        let override_amp = if self.override_active {
            Some(self.amp_override.next())
        } else {
            None
        };
        let octave = engine.octave_offset;
        let config1 = &engine.lines[0];
        let config2 = engine.second_line_config();

        let output = match engine.line_select {
            LineSelect::One => {
                self.line1
                    .tick(config1, base_note, octave, 0.0, vibrato, 0.0, override_amp)
            }
            LineSelect::Two => {
                self.line2
                    .tick(config2, base_note, octave, 0.0, vibrato, 0.0, override_amp)
            }
            LineSelect::OnePlusOne | LineSelect::OnePlusTwo => {
                let a =
                    self.line1
                        .tick(config1, base_note, octave, 0.0, vibrato, 0.0, override_amp);
                let pitch_mod = match engine.modulation {
                    Modulation::Noise => self.noise_pm,
                    Modulation::Off | Modulation::Ring => 0.0,
                };
                let b = self.line2.tick(
                    config2,
                    base_note,
                    octave,
                    engine.detune,
                    vibrato,
                    pitch_mod,
                    override_amp,
                );
                let b = match engine.modulation {
                    Modulation::Off | Modulation::Noise => b,
                    Modulation::Ring => b * a * 2.0,
                };
                a + b
            }
        };
        output * VOICE_GAIN * self.velocity
    }
}

/// The polyphonic CEAZY machine: eight single-line or four paired voice slots
/// driven by one patch.
pub struct CeazyMachine {
    patch: Arc<CeazyPatch>,
    engine: EnginePatch,
    seed: AmpEnvSettings,
    amp_env: AmpEnvSettings,
    override_active: bool,
    voices: [CeazyVoice; MAX_SLOTS],
    next_note_id: NoteId,
    next_age: u64,
    transpose: i32,
    pending: [f32; BLOCK],
    pending_pos: usize,
    pending_len: usize,
}

impl CeazyMachine {
    /// Create a CEAZY machine playing `patch`.
    pub fn new(sample_rate: f32, patch: Arc<CeazyPatch>) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let engine = EnginePatch::new(&patch);
        let seed = patch.amp_env().clamped();
        let voices: [CeazyVoice; MAX_SLOTS] = std::array::from_fn(|_| CeazyVoice::new(sample_rate));
        Self {
            patch,
            engine,
            seed,
            amp_env: seed,
            override_active: false,
            voices,
            next_note_id: 0,
            next_age: 0,
            transpose: 0,
            pending: [0.0; BLOCK],
            pending_pos: 0,
            pending_len: 0,
        }
    }

    /// Swap the patch this machine plays. Active voices adopt the new patch;
    /// the amp-envelope seed becomes the new patch's `amp_env()`.
    pub fn set_patch(&mut self, patch: Arc<CeazyPatch>) {
        self.patch = patch;
        self.engine = EnginePatch::new(&self.patch);
        self.seed = self.patch.amp_env().clamped();
        let was_override = self.override_active;
        self.override_active = self.amp_env != self.seed;
        let limit = self.engine.voice_limit();
        let engine = self.engine;
        let override_active = self.override_active;
        let amp_env = self.amp_env;
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if index >= limit && voice.active {
                voice.active = false;
                voice.owner = None;
                voice.midi = None;
            } else if voice.active {
                voice.apply_patch(&engine);
                voice.set_override(override_active, was_override, amp_env);
            }
        }
    }

    /// Set the shared ADSR amp envelope. Restating the seed keeps the full
    /// 8-step DCA; a moved box overrides both lines' DCA until another voice
    /// is loaded.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        if self.amp_env == settings {
            return;
        }
        let was_active = self.override_active;
        self.amp_env = settings;
        self.override_active = settings != self.seed;
        for voice in &mut self.voices {
            voice.set_override(self.override_active, was_active, settings);
        }
    }

    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_voice(midi, velocity, Owner::Key);
    }

    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, _accent: bool) {
        self.start_voice(midi, velocity_to_gain(velocity), Owner::Key);
    }

    pub fn note_off(&mut self, midi: u8) {
        if let Some(index) = self.newest_key_playing(midi) {
            self.voices[index].note_off();
        }
    }

    pub fn midi_note_off(&mut self, midi: u8) {
        self.note_off(midi);
    }

    pub fn note_off_all(&mut self) {
        for voice in &mut self.voices {
            voice.note_off();
        }
    }

    /// Cut every voice and pending block to silence immediately, for panic.
    pub fn panic(&mut self) {
        for voice in &mut self.voices {
            voice.active = false;
            voice.owner = None;
            voice.midi = None;
            voice.amp_override.silence_now();
        }
        self.pending.fill(0.0);
        self.pending_pos = 0;
        self.pending_len = 0;
    }

    pub fn strike(&mut self, midi: u8, velocity: f32, _accent: bool) -> Option<NoteId> {
        self.next_note_id = self.next_note_id.wrapping_add(1);
        let id = self.next_note_id;
        self.start_voice(midi, velocity, Owner::Seq(id))?;
        Some(id)
    }

    pub fn release_note(&mut self, id: NoteId) {
        if let Some(index) = self.token_voice(id) {
            self.voices[index].note_off();
        }
    }

    pub fn token_active(&self, id: NoteId) -> bool {
        self.token_voice(id).is_some()
    }

    fn token_voice(&self, id: NoteId) -> Option<usize> {
        (0..self.engine.voice_limit()).find(|index| {
            self.voices[*index].active && self.voices[*index].owner == Some(Owner::Seq(id))
        })
    }

    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.active).count()
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.voices.iter().any(|voice| {
            voice.active && voice.midi == Some(midi) && matches!(voice.owner, Some(Owner::Key))
        })
    }

    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.voices
            .iter()
            .filter_map(|voice| match (voice.owner, voice.midi) {
                (Some(Owner::Key), Some(midi)) if voice.active => Some(midi),
                _ => None,
            })
    }

    pub fn held_into(&self, out: &mut [u8]) -> usize {
        let mut count = 0;
        for midi in self.held() {
            if count >= out.len() {
                break;
            }
            out[count] = midi;
            count += 1;
        }
        count
    }

    /// The CEAZY has no rack pan LFO; its output is mono, centred.
    pub fn pan(&self) -> f32 {
        0.0
    }

    fn start_voice(&mut self, midi: u8, velocity: f32, owner: Owner) -> Option<usize> {
        let index = match owner {
            Owner::Key => self.take_key_voice(midi),
            Owner::Seq(_) => self.take_sequence_voice(),
        };
        self.next_age += 1;
        let age = self.next_age;
        let engine = self.engine;
        let settings = self.amp_env;
        let override_active = self.override_active;
        let voice = &mut self.voices[index];
        voice.active = true;
        voice.owner = Some(owner);
        voice.midi = Some(midi);
        voice.note = midi;
        voice.velocity = velocity.clamp(0.0, 1.0);
        voice.age = age;
        voice.retrigger(&engine, settings, override_active);
        Some(index)
    }

    fn free_voice(&self) -> Option<usize> {
        (0..self.engine.voice_limit()).find(|index| {
            !self.voices[*index].active || self.voices[*index].is_finished(&self.engine)
        })
    }

    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..self.engine.voice_limit())
            .filter(|index| {
                let voice = &self.voices[*index];
                voice.active && voice.midi == Some(midi) && matches!(voice.owner, Some(Owner::Key))
            })
            .max_by_key(|index| self.voices[*index].age)
    }

    fn take_key_voice(&self, midi: u8) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        if let Some(index) = self.newest_key_playing(midi) {
            return index;
        }
        self.quietest_or_oldest()
    }

    fn take_sequence_voice(&self) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        self.quietest_or_oldest()
    }

    fn quietest_or_oldest(&self) -> usize {
        let limit = self.engine.voice_limit();
        let mut chosen = 0;
        for index in 1..limit {
            let quieter = self.voices[index].level() < self.voices[chosen].level();
            let tied_and_older = self.voices[index].level() == self.voices[chosen].level()
                && self.voices[index].age < self.voices[chosen].age;
            if quieter || tied_and_older {
                chosen = index;
            }
        }
        chosen
    }

    fn cleanup_finished(&mut self) {
        let engine = self.engine;
        for voice in &mut self.voices {
            if voice.active && voice.is_finished(&engine) {
                voice.active = false;
                voice.owner = None;
                voice.midi = None;
            }
        }
    }

    fn step_lfos(&mut self) {}

    fn arm_lfos(&mut self) {}

    fn render_block(&mut self) {
        self.cleanup_finished();
        let engine = self.engine;
        let transpose = self.transpose;
        let mut block = [0.0f32; BLOCK];
        for slot in &mut block {
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if voice.active {
                    sum += voice.tick(&engine, transpose);
                }
            }
            *slot = if sum.is_finite() {
                sum.clamp(-0.999, 0.999)
            } else {
                0.0
            };
        }
        self.pending = block;
        self.pending_pos = 0;
        self.pending_len = BLOCK;
        self.cleanup_finished();
    }

    /// Render the machine's stereo output; the CZ is mono, so both channels
    /// carry the same mix, read to the shorter of the two buffers.
    pub fn render_stereo(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut copied = 0;
        while copied < n {
            if self.pending_pos == self.pending_len {
                self.render_block();
            }
            let take = (self.pending_len - self.pending_pos).min(n - copied);
            for k in 0..take {
                let sample = self.pending[self.pending_pos + k].clamp(-0.999, 0.999);
                out_l[copied + k] = sample;
                out_r[copied + k] = sample;
            }
            self.pending_pos += take;
            copied += take;
        }
    }

    /// Render the mono output the shared [`PolySurface`] / player path carries.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut copied = 0;
        while copied < out.len() {
            if self.pending_pos == self.pending_len {
                self.render_block();
            }
            let take = (self.pending_len - self.pending_pos).min(out.len() - copied);
            for k in 0..take {
                out[copied + k] = self.pending[self.pending_pos + k].clamp(-0.999, 0.999);
            }
            self.pending_pos += take;
            copied += take;
        }
    }
}

impl PolySurface for CeazyMachine {
    fn step_lfos(&mut self) {
        CeazyMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        CeazyMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        CeazyMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        CeazyMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        CeazyMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        CeazyMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        CeazyMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        CeazyMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        CeazyMachine::token_active(self, id)
    }
    fn render(&mut self, out: &mut [f32]) {
        CeazyMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        CeazyMachine::sounding(self)
    }
}

/// The rack-facing CEAZY machine: the shared clock and MIDI-effect bridge over
/// [`CeazyMachine`], with the same public surface the Junior wrapper offers.
pub struct Ceazy {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer<CeazyMachine>,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Ceazy {
    pub fn new(sample_rate: f32, patch: Arc<CeazyPatch>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(CeazyMachine::new(sample_rate, patch)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    pub fn set_patch(&mut self, patch: Arc<CeazyPatch>) {
        self.player.machine.set_patch(patch);
    }

    /// Set the machine's ADSR amp envelope.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.player.machine.set_amp_env(settings);
    }

    pub fn set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2]) {
        let new_active = slots[0].is_some() || slots[1].is_some();
        let was_active = self.bridge.active;
        let bpm = self.sequencer.clock().bpm();
        if was_active != new_active {
            if was_active {
                self.pattern.clear(&mut self.bridge);
            } else {
                self.player.release();
                self.player.machine.note_off_all();
            }
        }
        self.bridge
            .set_midi_fx(slots, bpm, self.sample_rate, &mut self.player.machine);
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
            self.bridge
                .source_on(u32::from(midi), midi, velocity, false, None);
        } else {
            self.player.machine.note_on(midi, velocity);
        }
    }

    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, accent: bool) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge
                .source_on(u32::from(midi), midi, velocity, accent, None);
        } else {
            self.player
                .machine
                .note_on(midi, velocity_to_gain(velocity));
        }
    }

    pub fn note_off(&mut self, midi: u8) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    pub fn midi_note_off(&mut self, midi: u8) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    pub fn note_off_all(&mut self) {
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
    }

    pub fn sounding(&self) -> usize {
        self.player.machine.sounding()
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.player.machine.is_held(midi)
    }

    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.player.machine.held()
    }

    pub fn held_into(&self, out: &mut [u8]) -> usize {
        self.player.machine.held_into(out)
    }

    pub fn pan(&self) -> f32 {
        self.player.machine.pan()
    }

    pub fn render(&mut self, out: &mut [f32]) {
        let active = self.bridge.active;
        if active {
            let mut performer = PolyFxPerformer {
                machine: &mut self.player.machine,
                bridge: &mut self.bridge,
                pattern: &mut self.pattern,
                next_token: &mut self.next_pattern_token,
            };
            self.sequencer.render(&mut performer, out);
        } else {
            let Self {
                sequencer, player, ..
            } = self;
            sequencer.render(player, out);
        }
    }

    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern(pattern);
    }

    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern_at_bar(pattern);
    }

    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
        let bpm = self.sequencer.clock().bpm();
        self.bridge.update_tempo(bpm, self.sample_rate);
    }

    pub fn set_swing(&mut self, swing: f32) {
        self.sequencer.set_swing(swing);
    }

    pub fn position(&self) -> usize {
        self.sequencer.position()
    }

    pub fn start(&mut self) {
        self.paused = false;
        self.sequencer.start();
    }

    pub fn start_at(&mut self, step: usize) {
        self.paused = false;
        self.sequencer.start_at(step);
    }

    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.paused = false;
        self.sequencer.start_later(step, silence);
    }

    pub fn stop(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Panic: stop the clock, flush MIDI effects and cut every voice to silence now.
    pub fn panic(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.panic();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    pub fn pause(&mut self) {
        self.paused = true;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.sequencer.resume();
    }

    pub fn set_reverse(&mut self, on: bool) {
        self.sequencer.set_reverse(on);
    }

    pub fn is_reverse(&self) -> bool {
        self.sequencer.is_reverse()
    }

    pub fn bar_line(&self) -> Option<usize> {
        self.sequencer.bar_line()
    }

    pub fn set_transpose(&mut self, semitones: i32) {
        self.player.machine.set_transpose(semitones);
    }
}
