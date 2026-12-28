//! The polyphonic TEXZY machine and its rack-facing performer wrapper.
//!
//! A structural sibling of `fm::machine`: eight voices, each a 4-op
//! [`TexzyNote`] through the shared 303 tone stage (`LadderFilter` plus the
//! amp `Envelope`), with two rack `Lfo`s and the patch `FmLfo`. The envelope,
//! filter, LFO, pattern-player and MIDI-effect scaffolding are reused, not
//! re-implemented.

use std::sync::Arc;

use crate::adsr::{AmpEnvSettings, LEGACY_RELEASE_MS};
use crate::envelope::{Envelope, Stage};
use crate::filter::LadderFilter;
use crate::lfo::{Dest, Lfo, RETRIGGER_OFF, Setting, clamp_retrigger};
use crate::midi_fx::{self, Token};
use crate::param;
use crate::pattern::Pattern;
use crate::sampler::{
    FxBridge, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer, PolyPatternFx, PolyPlayer,
    PolySurface, Tone,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::{
    ACCENT_DECAY_MS, ACCENT_GAIN, ACCENT_SWEEP_OCTAVES, DEFAULT_ACCENT_KNOB, DEFAULT_CUTOFF_KNOB,
    DEFAULT_DECAY_KNOB, DEFAULT_ENV_MOD_KNOB, DEFAULT_RESONANCE_KNOB, ENV_MOD_OCTAVES,
    FILTER_ATTACK_MS, FILTER_DECAY_RATIO, velocity_to_gain,
};

use super::core::{TexzyModCache, TexzyNote};
use super::patch::TexzyPatch;
use crate::fm::FmCtrl;
use crate::fm::FmLfo;
use crate::fm::tables::FreqLut;

const TEXZY_VOICES: usize = 8;
const TEXZY_LFOS: usize = 2;
const COUNTDOWN_ARMED: u8 = 0;
/// The raw `i32` operator sum is Q28-ish before the reference's `>> 4` and
/// Q24 conversion; this scaling brings it to the same unity range as the
/// sampler voice before the post-FM filter and mixer.
const TEXZY_SCALE: f32 = 5.0 / (16_777_216.0 * 16.0);

#[derive(Copy, Clone, Debug, Default)]
struct TexzyModulation {
    pitch: f32,
    cutoff: f32,
    amp: f32,
    resonance: f32,
    env_mod: f32,
    decay: f32,
}

struct TexzyVoice {
    note: TexzyNote,
    active: bool,
    owner: Option<Owner>,
    midi: Option<u8>,
    age: u64,
    sample_rate: f32,
    filter: LadderFilter,
    filter_env: Envelope,
    /// The per-voice VCA envelope laid over the TEXZY operator sum. Bypassed while `amp_bypass` is true.
    amp_env: Envelope,
    amp_bypass: bool,
    amp_decay_knob: f32,
    accent: bool,
    accent_amount: f32,
    accent_pulse: f32,
    accent_pulse_coeff: f32,
    cutoff_knob: f32,
    resonance_knob: f32,
    env_mod_knob: f32,
    decay_knob: f32,
    cutoff_mod_octaves: f32,
    resonance_mod: f32,
    resonance_mod_active: bool,
    env_mod_mod: f32,
    decay_mod: f32,
    decay_mod_active: bool,
    amp_mod: f32,
    last_output: f32,
    click_offset: f32,
    click_decay: f32,
}

impl TexzyVoice {
    fn new(sample_rate: f32) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let fs = sample_rate.round() as u32;
        let mut filter_env = Envelope::new(sample_rate);
        filter_env.set_attack_ms(FILTER_ATTACK_MS);
        filter_env.set_sustain(0.0);
        filter_env.set_release_ms(LEGACY_RELEASE_MS);
        filter_env.set_decay_seconds(FILTER_DECAY_RATIO * param::decay_seconds(DEFAULT_DECAY_KNOB));
        let mut filter = LadderFilter::new(sample_rate);
        filter.set_cutoff_hz(param::cutoff_hz(DEFAULT_CUTOFF_KNOB));
        filter.set_resonance(param::resonance(DEFAULT_RESONANCE_KNOB));
        Self {
            note: TexzyNote::new(fs),
            active: false,
            owner: None,
            midi: None,
            age: 0,
            sample_rate,
            filter,
            filter_env,
            amp_env: Envelope::new(sample_rate),
            amp_bypass: true,
            amp_decay_knob: DEFAULT_DECAY_KNOB,
            accent: false,
            accent_amount: param::accent_amount(DEFAULT_ACCENT_KNOB),
            accent_pulse: 0.0,
            accent_pulse_coeff: (-1.0 / (ACCENT_DECAY_MS * 0.001 * sample_rate)).exp(),
            cutoff_knob: DEFAULT_CUTOFF_KNOB,
            resonance_knob: DEFAULT_RESONANCE_KNOB,
            env_mod_knob: DEFAULT_ENV_MOD_KNOB,
            decay_knob: DEFAULT_DECAY_KNOB,
            cutoff_mod_octaves: 0.0,
            resonance_mod: 0.0,
            resonance_mod_active: false,
            env_mod_mod: 0.0,
            decay_mod: 0.0,
            decay_mod_active: false,
            amp_mod: 0.0,
            last_output: 0.0,
            click_offset: 0.0,
            click_decay: (-1.0 / (0.004 * sample_rate)).exp(),
        }
    }

    fn apply_tone(&mut self, tone: Tone) {
        self.cutoff_knob = tone.cutoff.clamp(0.0, 1.0);
        self.resonance_knob = tone.resonance.clamp(0.0, 1.0);
        self.env_mod_knob = param::env_mod(tone.env_mod);
        self.decay_knob = tone.decay.clamp(0.0, 1.0);
        self.accent_amount = param::accent_amount(tone.accent);
        self.filter
            .set_resonance(param::resonance(self.resonance_knob));
        self.filter_env
            .set_decay_seconds(FILTER_DECAY_RATIO * param::decay_seconds(self.decay_knob));
    }

    fn apply_amp_env(&mut self, settings: AmpEnvSettings) {
        let was_bypass = self.amp_bypass;
        let settings = settings.clamped();
        let mapped = settings.mapped();
        let now_bypass = settings.is_fm_neutral();
        let mut keep_bypass_for_tail = false;
        if self.active {
            if !was_bypass && now_bypass {
                match self.amp_env.stage() {
                    // The VCA owned the release and so the TEXZY note was never keyed up; hand the remaining
                    // tail to the TEXZY envelope instead of leaving the held operator sum ringing forever.
                    Stage::Release => {
                        if self.note.keydown {
                            self.note.keyup();
                        }
                    }
                    // The VCA release already reached silence and this voice is about to retire; retiring it
                    // now avoids resurrecting a held TEXZY note when the bypass filter opens.
                    Stage::Idle => {
                        self.active = false;
                        self.owner = None;
                        self.midi = None;
                    }
                    Stage::Attack | Stage::Decay | Stage::Sustain => {}
                }
            } else if was_bypass && !now_bypass && !self.note.keydown {
                // A neutral TEXZY tail is already releasing; keep this voice on the TEXZY lifetime until it finishes.
                // New notes synchronise from the machine in `start_voice`.
                keep_bypass_for_tail = true;
            }
        }
        self.amp_bypass = now_bypass || keep_bypass_for_tail;
        self.amp_decay_knob = settings.decay;
        self.amp_env.set_attack_ms(mapped.attack_ms);
        self.amp_env.set_decay_seconds(mapped.decay_seconds);
        self.amp_env.set_sustain(mapped.sustain);
        self.amp_env.set_release_ms(mapped.release_ms);
    }

    fn is_finished(&self) -> bool {
        if self.amp_bypass {
            self.note.is_finished()
        } else {
            self.amp_env.is_idle()
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        patch: &TexzyPatch,
        midi: u8,
        pitch: u8,
        velocity: u8,
        accent: bool,
        owner: Owner,
        age: u64,
        algo: u8,
        tuning_cents: i32,
    ) {
        if self.active {
            self.click_offset = self.last_output;
        } else {
            self.click_offset = 0.0;
            self.amp_env.silence_now();
        }
        self.note.init(
            patch,
            pitch,
            velocity,
            tuning_cents,
            self.sample_rate.round() as u32,
        );
        self.note.algorithm = i32::from(algo & 7);
        self.note.fb_buf = [0, 0];
        self.active = true;
        self.owner = Some(owner);
        self.midi = Some(midi);
        self.age = age;
        self.accent = accent;
        self.accent_pulse = if accent { 1.0 } else { 0.0 };
        self.filter_env.gate_on();
        self.amp_env.gate_on();
        self.accent_pulse_coeff = (-1.0 / (ACCENT_DECAY_MS * 0.001 * self.sample_rate)).exp();
    }

    fn note_off(&mut self) {
        if self.active {
            if self.amp_bypass {
                self.note.keyup();
            }
            self.filter_env.gate_off();
            self.amp_env.gate_off();
        }
    }

    fn level(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let dx = self
            .note
            .env
            .iter()
            .map(|env| env.level() as f32)
            .fold(0.0, f32::max)
            / 16_777_216.0;
        if self.amp_bypass {
            dx
        } else {
            dx * self.amp_env.level()
        }
    }

    fn set_modulation(&mut self, m: TexzyModulation) {
        self.cutoff_mod_octaves = m.cutoff;
        self.resonance_mod = m.resonance;
        self.env_mod_mod = m.env_mod;
        self.decay_mod = m.decay;
        self.amp_mod = m.amp;
        // Rack LFO PITCH is applied in blocked cents through the note's
        // pitch offset; see `TexzyMachine::render_block`.
    }

    fn tick(&mut self, raw: i32) -> f32 {
        if self.decay_mod != 0.0 {
            let tone_seconds =
                param::decay_seconds((self.decay_knob + self.decay_mod).clamp(0.0, 1.0));
            let amp_seconds =
                param::decay_seconds((self.amp_decay_knob + self.decay_mod).clamp(0.0, 1.0));
            self.amp_env.set_decay_seconds(amp_seconds);
            self.filter_env
                .set_decay_seconds(FILTER_DECAY_RATIO * tone_seconds);
            self.decay_mod_active = true;
        } else if self.decay_mod_active {
            self.amp_env
                .set_decay_seconds(param::decay_seconds(self.amp_decay_knob));
            self.filter_env
                .set_decay_seconds(FILTER_DECAY_RATIO * param::decay_seconds(self.decay_knob));
            self.decay_mod_active = false;
        }

        let filter_level = self.filter_env.next();
        let kick = ACCENT_SWEEP_OCTAVES * self.accent_amount * self.accent_pulse;
        self.accent_pulse *= self.accent_pulse_coeff;
        let env_mod = (self.env_mod_knob + self.env_mod_mod).clamp(0.0, 1.0);
        let octaves = ENV_MOD_OCTAVES * env_mod * filter_level + kick + self.cutoff_mod_octaves;
        let cutoff = param::cutoff_hz(self.cutoff_knob) * 2f32.powf(octaves);
        self.filter.set_cutoff_hz(cutoff);
        if self.resonance_mod != 0.0 || self.resonance_mod_active {
            let resonance =
                param::resonance((self.resonance_knob + self.resonance_mod).clamp(0.0, 1.0));
            self.filter.set_resonance(resonance);
            self.resonance_mod_active = self.resonance_mod != 0.0;
        }

        let accent_gain = if self.accent {
            1.0 + self.accent_amount * (ACCENT_GAIN - 1.0)
        } else {
            1.0
        };
        let filtered = self.filter.process(raw as f32 * TEXZY_SCALE);
        let amp_level = self.amp_env.next();
        let base = filtered * accent_gain * (1.0 + self.amp_mod);
        let base = if self.amp_bypass {
            base
        } else {
            base * amp_level
        };
        let sample = (base + self.click_offset).clamp(-0.999, 0.999);
        self.click_offset *= self.click_decay;
        let sample = if sample.abs() < 1e-20 { 0.0 } else { sample };
        self.last_output = sample;
        sample
    }
}

/// The polyphonic TEXZY machine: eight four-operator voices through the shared tone stage.
pub struct TexzyMachine {
    fs: u32,
    patch: Arc<TexzyPatch>,
    voices: [TexzyVoice; TEXZY_VOICES],
    next_note_id: NoteId,
    next_age: u64,
    lfos: [Lfo; TEXZY_LFOS],
    retrigger_countdown: [u8; TEXZY_LFOS],
    settings_lfos: [Setting; TEXZY_LFOS],
    tone: Tone,
    /// The machine's ADSR amp envelope; neutral by launch so the TEXZY operator envelopes pass through untouched.
    amp_env: AmpEnvSettings,
    transpose: i32,
    algo: u8,
    lfo: FmLfo,
    ctrl: FmCtrl,
    mod_cache: TexzyModCache,
    freq_lut: FreqLut,
    pending: [f32; 64],
    pending_pos: usize,
    pending_len: usize,
    dc_r: f32,
    dc_x1: f32,
    dc_y1: f32,
}

impl TexzyMachine {
    pub fn new(sample_rate: f32, patch: Arc<TexzyPatch>) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let fs = sample_rate.round() as u32;
        let algo = patch.algorithm;
        let tone = Tone::LAUNCH;
        let amp_env = AmpEnvSettings::fm_launch();
        let mut voices: [TexzyVoice; TEXZY_VOICES] =
            std::array::from_fn(|_| TexzyVoice::new(sample_rate));
        for voice in &mut voices {
            voice.apply_tone(tone);
            voice.apply_amp_env(amp_env);
        }
        let mut lfo = FmLfo::default();
        let params = [
            patch.lfo_speed,
            patch.lfo_delay,
            patch.lfo_pmd,
            patch.lfo_amd,
            patch.lfo_sync as u8,
            patch.lfo_waveform,
        ];
        lfo.reset(&params, fs, 64);
        Self {
            fs,
            patch,
            voices,
            next_note_id: 0,
            next_age: 0,
            lfos: std::array::from_fn(|_| Lfo::new(sample_rate)),
            retrigger_countdown: [COUNTDOWN_ARMED; TEXZY_LFOS],
            settings_lfos: [Setting::default(); TEXZY_LFOS],
            tone,
            amp_env,
            transpose: 0,
            algo,
            lfo,
            ctrl: FmCtrl::default(),
            mod_cache: TexzyModCache::default(),
            freq_lut: FreqLut::new(fs).expect("unsupported FM sample rate"),
            pending: [0.0; 64],
            pending_pos: 0,
            pending_len: 0,
            dc_r: 1.0 - 126.0 / sample_rate,
            dc_x1: 0.0,
            dc_y1: 0.0,
        }
    }

    pub fn set_patch(&mut self, patch: Arc<TexzyPatch>) {
        self.patch = patch;
        self.algo = self.patch.algorithm;
        let params = [
            self.patch.lfo_speed,
            self.patch.lfo_delay,
            self.patch.lfo_pmd,
            self.patch.lfo_amd,
            self.patch.lfo_sync as u8,
            self.patch.lfo_waveform,
        ];
        self.lfo.reset(&params, self.fs, 64);
    }

    pub fn set_params(&mut self, tone: Tone, mut lfos: [Setting; 2], algo: u8) {
        for setting in &mut lfos {
            setting.retrigger = clamp_retrigger(setting.retrigger);
        }
        for (index, setting) in lfos.iter().enumerate() {
            if self.settings_lfos[index].retrigger != setting.retrigger {
                self.retrigger_countdown[index] = COUNTDOWN_ARMED;
            }
        }
        self.tone = tone;
        self.settings_lfos = lfos;
        self.algo = algo & 7;
        for voice in &mut self.voices {
            voice.apply_tone(tone);
            if voice.active {
                voice.note.algorithm = i32::from(self.algo);
            }
        }
        for (lfo, setting) in self.lfos.iter_mut().zip(self.settings_lfos) {
            setting.apply_to(lfo);
        }
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        if self.amp_env == settings {
            return;
        }
        self.amp_env = settings;
        for voice in &mut self.voices {
            voice.apply_amp_env(settings);
        }
    }

    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
    }

    fn arm_lfos(&mut self) {
        self.retrigger_countdown = [COUNTDOWN_ARMED; TEXZY_LFOS];
    }

    fn step_lfos(&mut self) {
        for index in 0..TEXZY_LFOS {
            let steps = self.settings_lfos[index].retrigger;
            if steps == RETRIGGER_OFF {
                self.retrigger_countdown[index] = COUNTDOWN_ARMED;
                continue;
            }
            if self.retrigger_countdown[index] == COUNTDOWN_ARMED {
                self.lfos[index].retrigger();
                self.retrigger_countdown[index] = steps;
            }
            self.retrigger_countdown[index] = self.retrigger_countdown[index].saturating_sub(1);
        }
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_voice(midi, velocity, false, Owner::Key);
    }

    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, accent: bool) {
        self.start_voice(midi, velocity_to_gain(velocity), accent, Owner::Key);
    }

    pub fn note_off(&mut self, midi: u8) {
        if let Some(index) = self.newest_key_playing(midi) {
            self.voices[index].note_off();
            self.voices[index].owner = None;
            self.voices[index].midi = None;
        }
    }

    pub fn midi_note_off(&mut self, midi: u8) {
        self.note_off(midi);
    }

    pub fn note_off_all(&mut self) {
        for voice in &mut self.voices {
            voice.note_off();
            voice.owner = None;
            voice.midi = None;
        }
    }

    /// Cut every voice and pending block to silence immediately, for panic.
    pub fn panic(&mut self) {
        for voice in &mut self.voices {
            voice.active = false;
            voice.owner = None;
            voice.midi = None;
            voice.click_offset = 0.0;
            voice.last_output = 0.0;
            voice.amp_env.silence_now();
        }
        self.pending.fill(0.0);
        self.pending_pos = 0;
        self.pending_len = 0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
    }

    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        self.next_note_id = self.next_note_id.wrapping_add(1);
        let id = self.next_note_id;
        self.start_voice(midi, velocity, accent, Owner::Seq(id))?;
        Some(id)
    }

    pub fn release_note(&mut self, id: NoteId) {
        if let Some(index) = self.token_voice(id) {
            self.voices[index].note_off();
            self.voices[index].owner = None;
            self.voices[index].midi = None;
        }
    }

    pub fn token_active(&self, id: NoteId) -> bool {
        self.token_voice(id).is_some()
    }

    fn token_voice(&self, id: NoteId) -> Option<usize> {
        (0..TEXZY_VOICES).find(|index| {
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

    pub fn pan(&self) -> f32 {
        let mut pan = 0.0;
        for lfo in &self.lfos {
            if let Dest::Pan = lfo.dest() {
                pan += lfo.value() * lfo.amount();
            }
        }
        pan.clamp(-1.0, 1.0)
    }

    fn start_voice(
        &mut self,
        midi: u8,
        velocity: f32,
        accent: bool,
        owner: Owner,
    ) -> Option<usize> {
        let pitch = i32::from(midi) + i32::from(self.patch.transpose) - 24;
        if !(0..=127).contains(&pitch) {
            return None;
        }
        let index = match owner {
            Owner::Key => self.take_key_voice(midi),
            Owner::Seq(_) => self.take_sequence_voice(),
        };
        self.next_age += 1;
        let age = self.next_age;
        let midi_velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
        let dx_velocity = ((u32::from(midi_velocity) * 100) >> 7) as u8;
        let semitones = param::pitch_semitones(self.tone.tuning, self.transpose);
        let tuning_cents = (semitones * 100.0).round() as i32;
        let patch = Arc::clone(&self.patch);
        self.lfo.keydown();
        self.voices[index].start(
            &patch,
            midi,
            pitch as u8,
            dx_velocity,
            accent,
            owner,
            age,
            self.algo,
            tuning_cents,
        );
        // A voice kept on bypass while a neutral TEXZY tail finished inherits the machine's current VCA mode.
        self.voices[index].apply_amp_env(self.amp_env);
        Some(index)
    }

    fn free_voice(&self) -> Option<usize> {
        self.voices
            .iter()
            .position(|voice| !voice.active || voice.is_finished())
    }

    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..TEXZY_VOICES)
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
        let mut chosen = 0;
        for index in 1..TEXZY_VOICES {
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
        for voice in &mut self.voices {
            if voice.active && voice.is_finished() {
                voice.active = false;
                voice.owner = None;
                voice.midi = None;
            }
        }
    }

    fn modulation(&self, values: [f32; TEXZY_LFOS]) -> TexzyModulation {
        let mut pitch_semitones = 0.0;
        let mut modulation = TexzyModulation::default();
        for (lfo, value) in self.lfos.iter().zip(values) {
            let depth = value * lfo.amount();
            match lfo.dest() {
                Dest::Pitch => pitch_semitones += depth,
                Dest::Cutoff => modulation.cutoff += depth,
                Dest::Amp => modulation.amp += depth,
                Dest::Pan => {}
                Dest::Resonance => modulation.resonance += depth,
                Dest::EnvMod => modulation.env_mod += depth,
                Dest::Decay => modulation.decay += depth,
                Dest::Lfo2Rate => {}
            }
        }
        modulation.pitch = 2f32.powf(pitch_semitones / 12.0);
        modulation
    }

    fn render_block(&mut self) {
        let mut mods = [TexzyModulation::default(); 64];
        for slot in &mut mods {
            let lfo1_value = self.lfos[0].tick();
            let lfo2_rate_offset = match self.lfos[0].dest() {
                Dest::Lfo2Rate => lfo1_value * self.lfos[0].amount(),
                Dest::Pitch
                | Dest::Cutoff
                | Dest::Amp
                | Dest::Pan
                | Dest::Resonance
                | Dest::EnvMod
                | Dest::Decay => 0.0,
            };
            let lfo2_value = self.lfos[1].tick_with_rate_offset(lfo2_rate_offset);
            *slot = self.modulation([lfo1_value, lfo2_value]);
        }
        let lfo_val = self.lfo.sample_block();
        let lfo_delay = self.lfo.delay();
        // Q24 log-frequency: one octave is 1 << 24, so log2(ratio) * (1 << 24).
        let pitch_offset = (mods[0].pitch.max(1e-6).log2() * ((1i32 << 24) as f32)).round() as i32;
        let mut mix = [0.0f32; 64];
        let mut scratch = [0i32; 128];
        self.cleanup_finished();
        let ctrl = self.ctrl;
        let freq_lut = &self.freq_lut;
        let mod_cache = &mut self.mod_cache;
        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            if voice.is_finished() {
                voice.active = false;
                voice.owner = None;
                voice.midi = None;
                continue;
            }
            // The rack LFO pitch offset holds for the whole block. `glide_offset` is
            // decayed per block when a glide step is nonzero; the machine never sets
            // a glide step, so this stays the block's LFO pitch offset.
            voice.note.glide_offset = pitch_offset;
            let mut raw = [0i32; 64];
            voice.note.compute_block(
                &mut raw,
                &mut scratch,
                lfo_val,
                lfo_delay,
                &ctrl,
                mod_cache,
                freq_lut,
            );
            for (i, sample) in raw.iter().enumerate().take(64) {
                voice.set_modulation(mods[i]);
                mix[i] += voice.tick(*sample);
            }
        }
        let mut out = [0.0f32; 64];
        for (i, x) in mix.iter().enumerate() {
            let y = *x - self.dc_x1 + self.dc_r * self.dc_y1;
            self.dc_x1 = *x;
            self.dc_y1 = y;
            out[i] = y.clamp(-0.999, 0.999);
        }
        self.pending = out;
        self.pending_pos = 0;
        self.pending_len = 64;
        self.cleanup_finished();
    }

    pub fn render(&mut self, out: &mut [f32]) {
        let mut copied = 0;
        while copied < out.len() {
            if self.pending_pos == self.pending_len {
                self.render_block();
            }
            let take = (self.pending_len - self.pending_pos).min(out.len() - copied);
            out[copied..copied + take]
                .copy_from_slice(&self.pending[self.pending_pos..self.pending_pos + take]);
            self.pending_pos += take;
            copied += take;
        }
    }
}

impl PolySurface for TexzyMachine {
    fn step_lfos(&mut self) {
        TexzyMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        TexzyMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        TexzyMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        TexzyMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        TexzyMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        TexzyMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        TexzyMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        TexzyMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        TexzyMachine::token_active(self, id)
    }
    fn render(&mut self, out: &mut [f32]) {
        TexzyMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        TexzyMachine::sounding(self)
    }
}

/// The rack-facing TEXZY machine: the shared clock and MIDI-effect bridge over
/// [`TexzyMachine`], with the same public surface the two sampler wrappers offer.
pub struct Texzy {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer<TexzyMachine>,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Texzy {
    pub fn new(sample_rate: f32, patch: Arc<TexzyPatch>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(TexzyMachine::new(sample_rate, patch)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    pub fn set_patch(&mut self, patch: Arc<TexzyPatch>) {
        self.player.machine.set_patch(patch);
    }

    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], algo: u8) {
        self.player.machine.set_params(tone, lfos, algo);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Note;
    use crate::pitch::Pitch;
    use crate::texzy::patch::{TexzyWave, default_patch};

    /// How much louder a step's first 10 ms are than its last 10 ms: a fresh strike attacks from zero and decays
    /// towards the sustain, so the ratio is well above one, while a held note sits at its sustain and reads near one.
    fn attack_ratio(step: &[f32]) -> f32 {
        let peak = |slice: &[f32]| slice.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        let early = peak(&step[..480]);
        let late = peak(&step[step.len() - 480..]);
        if late <= 1e-6 {
            return f32::INFINITY;
        }
        early / late
    }

    fn audible_patch() -> TexzyPatch {
        let mut patch = default_patch();
        patch.algorithm = 7; // algorithm 8: all four operators are carriers
        patch.feedback = 0;
        for op in &mut patch.operators {
            op.waveform = TexzyWave::Sine;
            op.ratio_coarse = 4; // ratio 1.00
            op.freq_fine = 0;
            op.eg_rates = [31, 31, 0, 15];
            op.eg_level = 15;
            op.level_scaling = 0;
            op.rate_scaling = 0;
            op.key_velocity_sensitivity = 0;
            op.output_level = 0;
            op.eg_shift = 0;
        }
        patch.operators[3].output_level = 99; // OP1 carrier
        patch
    }

    #[test]
    fn an_off_lfo_matches_the_depth_zero_texzy_baseline() {
        let patch = Arc::new(audible_patch());
        let algo = patch.algorithm;
        let render = |setting: Setting| {
            let mut machine = TexzyMachine::new(44_100.0, patch.clone());
            machine.set_params(Tone::LAUNCH, [setting, Setting::default()], algo);
            machine.note_on(69, 0.9);
            let mut out = vec![0.0f32; 2_048];
            machine.render(&mut out);
            out
        };
        let off = Setting {
            rate: 0.8,
            shape: crate::lfo::Shape::Saw,
            dest: Dest::Cutoff,
            depth: 1.0,
            retrigger: 0,
            on: false,
        };
        let baseline = Setting { depth: 0.0, ..off };
        assert_eq!(
            render(off),
            render(baseline),
            "an off LFO renders exactly the depth-zero TEXZY baseline"
        );
        assert_ne!(
            render(Setting { on: true, ..off }),
            render(baseline),
            "turning the TEXZY LFO on restores modulation"
        );
    }

    #[test]
    fn machine_starts_and_releases_a_note() {
        let mut machine = TexzyMachine::new(44_100.0, Arc::new(audible_patch()));
        assert_eq!(machine.sounding(), 0);
        machine.note_on(69, 0.9);
        assert_eq!(machine.sounding(), 1, "keyboard note should take a voice");

        let mut out = vec![0.0f32; 2048];
        machine.render(&mut out);
        assert!(
            out.iter().any(|sample| sample.abs() > 1e-4),
            "a held note should be audible"
        );

        machine.note_off(69);
        let mut released = vec![0.0f32; 44_100];
        machine.render(&mut released);
        assert_eq!(machine.sounding(), 0, "released note should free its voice");
    }

    #[test]
    fn texzy_holds_a_long_note_across_the_loop() {
        let patch = Arc::new(audible_patch());
        let algo = patch.algorithm;
        let mut tx = Texzy::new(48_000.0, patch);
        tx.set_params(Tone::LAUNCH, [Setting::default(); 2], algo);
        // A decaying VCA makes a retrigger visible: a fresh strike attacks from the top, a held note sits at its
        // sustain.
        tx.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 0.2,
            sustain: 0.2,
            release: 0.0,
        });
        tx.set_bpm(120.0);
        let mut pattern = Pattern::empty();
        assert!(
            pattern
                .add_note(Note::new(Pitch::C, 4, 127, false, 0, 32))
                .is_some()
        );
        tx.set_pattern(Arc::new(pattern));
        tx.start();

        // 120 BPM: a sixteenth is exactly 6 000 samples, so each buffer is one whole step.
        let render_step = |tx: &mut Texzy| {
            let mut out = vec![0.0f32; 6_000];
            tx.render(&mut out);
            out
        };
        let first = render_step(&mut tx);
        assert!(attack_ratio(&first) > 2.0, "step 0 attacks");
        for step in 1..16 {
            let buf = render_step(&mut tx);
            assert_eq!(tx.sounding(), 1, "step {step}: one held voice in bar 1");
            assert!(
                attack_ratio(&buf) < 1.4,
                "step {step}: no attack inside bar 1"
            );
        }

        // Bar 2, cell 0: the note has 16 cells left and suppresses its own restart.
        let bar2 = render_step(&mut tx);
        assert_eq!(tx.sounding(), 1, "the long note is not doubled at bar 2");
        assert!(
            attack_ratio(&bar2) < 1.4,
            "the start column did not retrigger inside bar 2"
        );
        for step in 17..31 {
            let buf = render_step(&mut tx);
            assert_eq!(tx.sounding(), 1, "step {step}: one held voice in bar 2");
            assert!(
                attack_ratio(&buf) < 1.4,
                "step {step}: no attack inside bar 2"
            );
        }

        // Bar 2's last cell holds; the countdown reaches zero at the boundary after it.
        let last = render_step(&mut tx);
        assert!(attack_ratio(&last) < 1.4, "the last cell of bar 2 holds");

        // Bar 3, cell 0: the 32-cell countdown ended, so the start column fires again.
        let bar3 = render_step(&mut tx);
        assert_eq!(tx.sounding(), 1, "the note restarted at bar 3");
        assert!(
            attack_ratio(&bar3) > 2.0,
            "the third bar's start column retriggered after 32 cells"
        );
    }
}
