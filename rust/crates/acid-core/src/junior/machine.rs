//! The polyphonic Juno-106 machine and its rack-facing performer wrapper.
//!
//! Signal path per voice: DCO (saw or pulse-PWM, sub, noise) → four-stage
//! cascaded-OTA low-pass → VCA (the patch ADSR × VCA level). The patch LFO
//! moves both the DCO's pitch and the filter's cutoff, and the two-mode chorus
//! is applied post-VCA at the machine level (stereo).
//!
//! This reuses the shared [`Envelope`], [`Lfo`], [`AmpEnvSettings`] and
//! [`PolyPlayer`]/[`PolySurface`] scaffolding; [`Dco`], [`OtaFilter`] and
//! [`JuniorChorus`] are this engine's own DSP.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::envelope::Envelope;
use crate::lfo::{Dest, Lfo, Shape};
use crate::midi_fx::{self, Token};
use crate::pattern::Pattern;
use crate::pitch::midi_to_hz;
use crate::sampler::{
    FxBridge, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer, PolyPatternFx, PolyPlayer,
    PolySurface,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::velocity_to_gain;

use super::chorus::{ChorusMode, JuniorChorus};
use super::dco::Dco;
use super::ota::OtaFilter;
use super::patch::JuniorPatch;

/// The Juno-106 is a six-voice polysynth.
const JUNIOR_VOICES: usize = 6;

/// The render inner block length, matching the FM machine's pending buffer.
const BLOCK: usize = 64;

/// Lowest VCF frequency at `VCF FREQ` zero, in hertz.
const VCF_MIN_HZ: f32 = 20.0;
/// Highest VCF frequency at `VCF FREQ` 127, in hertz.
const VCF_MAX_HZ: f32 = 12_000.0;

/// How far the filter envelope (the shared ADSR) opens the cutoff at full
/// `VCF ENV`, in octaves.
const VCF_ENV_OCTAVES: f32 = 4.0;
/// How far the patch LFO moves the cutoff at full `VCF LFO`, in octaves.
const VCF_LFO_OCTAVES: f32 = 2.0;
/// Filter keyboard tracking at full `KEY TRACK`: one octave of cutoff per
/// octave of pitch.
const KEY_TRACK_OCTAVES: f32 = 1.0;
/// How far the patch LFO moves the DCO pitch at full `DCO LFO`, in semitones.
const DCO_LFO_SEMITONES: f32 = 2.0;
/// The longest LFO delay at `DELAY` 127, in seconds.
const MAX_LFO_DELAY_SECONDS: f32 = 2.0;
/// Per-voice output gain, leaving headroom for six voices.
const VOICE_GAIN: f32 = 0.5;

struct JuniorVoice {
    dco: Dco,
    filter: OtaFilter,
    amp_env: Envelope,
    active: bool,
    owner: Option<Owner>,
    midi: Option<u8>,
    note: u8,
    velocity: f32,
    age: u64,
}

impl JuniorVoice {
    fn new(sample_rate: f32) -> Self {
        Self {
            dco: Dco::new(sample_rate),
            filter: OtaFilter::new(sample_rate),
            amp_env: Envelope::new(sample_rate),
            active: false,
            owner: None,
            midi: None,
            note: 60,
            velocity: 0.0,
            age: 0,
        }
    }

    fn apply_patch(&mut self, patch: &JuniorPatch) {
        self.dco.set_wave(patch.wave);
        self.dco.set_pwm(f32::from(patch.pwm) / 127.0);
        self.dco.set_sub(f32::from(patch.sub) / 127.0);
        self.dco.set_noise(f32::from(patch.noise) / 127.0);
        self.filter.set_resonance(f32::from(patch.vcf_res) / 127.0);
    }

    fn apply_amp_env(&mut self, settings: AmpEnvSettings) {
        let mapped = settings.clamped().mapped();
        self.amp_env.set_attack_ms(mapped.attack_ms);
        self.amp_env.set_decay_seconds(mapped.decay_seconds);
        self.amp_env.set_sustain(mapped.sustain);
        self.amp_env.set_release_ms(mapped.release_ms);
    }

    fn is_finished(&self) -> bool {
        !self.active || self.amp_env.is_idle()
    }

    fn level(&self) -> f32 {
        if self.is_finished() {
            0.0
        } else {
            self.amp_env.level() * self.velocity
        }
    }

    fn note_off(&mut self) {
        if self.active {
            self.amp_env.gate_off();
            self.owner = None;
            self.midi = None;
        }
    }

    /// One sample of this voice, with the machine's LFO value (already scaled
    /// by the LFO delay ramp) and performance transpose.
    fn tick(&mut self, patch: &JuniorPatch, lfo: f32, transpose: i32) -> f32 {
        let dco_depth = f32::from(patch.dco_lfo) / 127.0;
        let pitch_semitones = lfo * dco_depth * DCO_LFO_SEMITONES;
        let note = f32::from(self.note) + transpose as f32 + pitch_semitones;
        self.dco.set_frequency(midi_to_hz(note));
        let raw = self.dco.next_sample();

        let vcf_freq = f32::from(patch.vcf_freq) / 127.0;
        let base = VCF_MIN_HZ * (VCF_MAX_HZ / VCF_MIN_HZ).powf(vcf_freq);
        let env_octaves =
            VCF_ENV_OCTAVES * (f32::from(patch.vcf_env) / 127.0) * self.amp_env.level();
        let lfo_octaves = VCF_LFO_OCTAVES * (f32::from(patch.vcf_lfo) / 127.0) * lfo;
        let key_octaves = KEY_TRACK_OCTAVES
            * (f32::from(patch.vcf_key) / 127.0)
            * ((f32::from(self.note) + transpose as f32 - 60.0) / 12.0);
        self.filter
            .set_cutoff_hz(base * 2f32.powf(env_octaves + lfo_octaves + key_octaves));
        let filtered = self.filter.process(raw);

        let level = f32::from(patch.level) / 127.0;
        let amp = self.amp_env.next() * level * self.velocity * VOICE_GAIN;
        filtered * amp
    }
}

/// The polyphonic Juno-106 machine: six voices driven by one patch, with the
/// patch's LFO and the machine-level stereo chorus.
pub struct JuniorMachine {
    sample_rate: f32,
    patch: Arc<JuniorPatch>,
    voices: [JuniorVoice; JUNIOR_VOICES],
    next_note_id: NoteId,
    next_age: u64,
    transpose: i32,
    amp_env: AmpEnvSettings,
    lfo: Lfo,
    lfo_delay_seconds: f32,
    lfo_delay_pos: f32,
    chorus: JuniorChorus,
    pending_l: [f32; BLOCK],
    pending_r: [f32; BLOCK],
    pending_pos: usize,
    pending_len: usize,
}

impl JuniorMachine {
    pub fn new(sample_rate: f32, patch: Arc<JuniorPatch>) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let voices: [JuniorVoice; JUNIOR_VOICES] =
            std::array::from_fn(|_| JuniorVoice::new(sample_rate));
        let amp_env = patch.amp_env();
        let mut machine = Self {
            sample_rate,
            patch,
            voices,
            next_note_id: 0,
            next_age: 0,
            transpose: 0,
            amp_env,
            lfo: Lfo::new(sample_rate),
            lfo_delay_seconds: 0.0,
            lfo_delay_pos: 0.0,
            chorus: JuniorChorus::new(sample_rate),
            pending_l: [0.0; BLOCK],
            pending_r: [0.0; BLOCK],
            pending_pos: 0,
            pending_len: 0,
        };
        machine.apply_patch();
        machine
    }

    /// Swap the patch this machine plays. Voices already sounding adopt the
    /// new parameters, and the patch's ADSR becomes the machine's envelope.
    pub fn set_patch(&mut self, patch: Arc<JuniorPatch>) {
        self.patch = patch;
        self.apply_patch();
    }

    fn apply_patch(&mut self) {
        let patch = Arc::clone(&self.patch);
        let amp_env = patch.amp_env();
        self.amp_env = amp_env;
        self.lfo.set(
            f32::from(patch.lfo_rate) / 127.0,
            Shape::Triangle,
            Dest::Pitch,
            0.0,
            true,
        );
        self.lfo_delay_seconds =
            (f32::from(patch.lfo_delay) / 127.0) * MAX_LFO_DELAY_SECONDS * self.sample_rate;
        self.lfo_delay_pos = self.lfo_delay_pos.min(self.lfo_delay_seconds);
        self.chorus.set_mode(patch.chorus);
        for voice in &mut self.voices {
            voice.apply_patch(&patch);
            voice.apply_amp_env(amp_env);
        }
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings
    /// costs no work; a patch load re-seeds it from the patch's ENV controls.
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
            voice.amp_env.silence_now();
        }
        self.pending_l.fill(0.0);
        self.pending_r.fill(0.0);
        self.pending_pos = 0;
        self.pending_len = 0;
        self.chorus.clear();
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
        (0..JUNIOR_VOICES).find(|index| {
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

    /// The Junior has no rack pan LFO; the chorus is the only stereo stage.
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
        self.lfo_delay_pos = 0.0;
        let patch = Arc::clone(&self.patch);
        let amp_env = self.amp_env;
        let voice = &mut self.voices[index];
        if !voice.active || voice.amp_env.is_idle() {
            voice.amp_env.silence_now();
            voice.filter.reset();
            voice.dco.reset_phase();
        }
        voice.active = true;
        voice.owner = Some(owner);
        voice.midi = Some(midi);
        voice.note = midi;
        voice.velocity = velocity.clamp(0.0, 1.0);
        voice.age = age;
        voice.apply_patch(&patch);
        voice.apply_amp_env(amp_env);
        voice.amp_env.gate_on();
        Some(index)
    }

    fn free_voice(&self) -> Option<usize> {
        self.voices.iter().position(|voice| voice.is_finished())
    }

    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..JUNIOR_VOICES)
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
        for index in 1..JUNIOR_VOICES {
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

    fn step_lfos(&mut self) {}

    fn arm_lfos(&mut self) {
        self.lfo_delay_pos = 0.0;
    }

    fn render_block(&mut self) {
        self.cleanup_finished();
        let patch = Arc::clone(&self.patch);
        let transpose = self.transpose;
        let delay_samples = self.lfo_delay_seconds;
        let mut dry = [0.0f32; BLOCK];
        for slot in &mut dry {
            let lfo_raw = self.lfo.tick();
            let lfo_delay = if delay_samples <= 0.0 {
                1.0
            } else {
                (self.lfo_delay_pos / delay_samples).clamp(0.0, 1.0)
            };
            self.lfo_delay_pos = (self.lfo_delay_pos + 1.0).min(delay_samples.max(0.0));
            let lfo = lfo_raw * lfo_delay;
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if voice.active {
                    sum += voice.tick(&patch, lfo, transpose);
                }
            }
            *slot = if sum.is_finite() { sum } else { 0.0 };
        }
        match patch.chorus {
            ChorusMode::Off => {
                self.pending_l = dry;
                self.pending_r = dry;
            }
            ChorusMode::One | ChorusMode::Two => {
                self.chorus
                    .process(&dry, &mut self.pending_l, &mut self.pending_r);
            }
        }
        self.pending_pos = 0;
        self.pending_len = BLOCK;
        self.cleanup_finished();
    }

    /// Render the machine's stereo output in interleaved blocks of `out_l` /
    /// `out_r`, reading to the shorter of the two.
    pub fn render_stereo(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut copied = 0;
        while copied < n {
            if self.pending_pos == self.pending_len {
                self.render_block();
            }
            let take = (self.pending_len - self.pending_pos).min(n - copied);
            for k in 0..take {
                out_l[copied + k] = self.pending_l[self.pending_pos + k].clamp(-0.999, 0.999);
                out_r[copied + k] = self.pending_r[self.pending_pos + k].clamp(-0.999, 0.999);
            }
            self.pending_pos += take;
            copied += take;
        }
    }

    /// Render the mono sum the shared [`PolySurface`] / player path carries.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut copied = 0;
        while copied < out.len() {
            if self.pending_pos == self.pending_len {
                self.render_block();
            }
            let take = (self.pending_len - self.pending_pos).min(out.len() - copied);
            for k in 0..take {
                let mono = 0.5
                    * (self.pending_l[self.pending_pos + k] + self.pending_r[self.pending_pos + k]);
                out[copied + k] = mono.clamp(-0.999, 0.999);
            }
            self.pending_pos += take;
            copied += take;
        }
    }
}

impl PolySurface for JuniorMachine {
    fn step_lfos(&mut self) {
        JuniorMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        JuniorMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        JuniorMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        JuniorMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        JuniorMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        JuniorMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        JuniorMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        JuniorMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        JuniorMachine::token_active(self, id)
    }
    fn render(&mut self, out: &mut [f32]) {
        JuniorMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        JuniorMachine::sounding(self)
    }
}

/// The rack-facing Junior machine: the shared clock and MIDI-effect bridge over
/// [`JuniorMachine`], with the same public surface the FM wrapper offers.
pub struct Junior {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer<JuniorMachine>,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Junior {
    pub fn new(sample_rate: f32, patch: Arc<JuniorPatch>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(JuniorMachine::new(sample_rate, patch)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    pub fn set_patch(&mut self, patch: Arc<JuniorPatch>) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::junior::patch::{Chorus, Wave, default_patch};
    use crate::pattern::Note;
    use crate::pitch::Pitch;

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

    /// A steady saw patch whose VCA decays to a low sustain, so a retrigger is visible as a fresh attack.
    fn decaying_patch() -> Arc<JuniorPatch> {
        let mut patch = default_patch();
        patch.wave = Wave::Saw;
        patch.sub = 0;
        patch.noise = 0;
        patch.dco_lfo = 0;
        patch.vcf_freq = 127;
        patch.vcf_res = 0;
        patch.vcf_env = 0;
        patch.vcf_lfo = 0;
        patch.vcf_key = 0;
        patch.level = 127;
        patch.attack = 0;
        patch.decay = 45;
        patch.sustain = 25;
        patch.release = 0;
        patch.chorus = Chorus::Off;
        patch.lfo_rate = 0;
        patch.lfo_delay = 0;
        Arc::new(patch)
    }

    #[test]
    fn junior_holds_a_long_note_across_the_loop() {
        let mut junior = Junior::new(48_000.0, decaying_patch());
        junior.set_bpm(120.0);
        let mut pattern = Pattern::empty();
        assert!(
            pattern
                .add_note(Note::new(Pitch::C, 4, 127, false, 0, 32))
                .is_some()
        );
        junior.set_pattern(Arc::new(pattern));
        junior.start();

        // 120 BPM: a sixteenth is exactly 6 000 samples, so each buffer is one whole step.
        let render_step = |junior: &mut Junior| {
            let mut out = vec![0.0f32; 6_000];
            junior.render(&mut out);
            out
        };
        let first = render_step(&mut junior);
        assert!(attack_ratio(&first) > 2.0, "step 0 attacks");
        for step in 1..16 {
            let buf = render_step(&mut junior);
            assert_eq!(junior.sounding(), 1, "step {step}: one held voice in bar 1");
            assert!(
                attack_ratio(&buf) < 1.4,
                "step {step}: no attack inside bar 1"
            );
        }

        // Bar 2, cell 0: the note has 16 cells left and suppresses its own restart.
        let bar2 = render_step(&mut junior);
        assert_eq!(
            junior.sounding(),
            1,
            "the long note is not doubled at bar 2"
        );
        assert!(
            attack_ratio(&bar2) < 1.4,
            "the start column did not retrigger inside bar 2"
        );
        for step in 17..31 {
            let buf = render_step(&mut junior);
            assert_eq!(junior.sounding(), 1, "step {step}: one held voice in bar 2");
            assert!(
                attack_ratio(&buf) < 1.4,
                "step {step}: no attack inside bar 2"
            );
        }

        // Bar 2's last cell holds; the countdown reaches zero at the boundary after it.
        let last = render_step(&mut junior);
        assert!(attack_ratio(&last) < 1.4, "the last cell of bar 2 holds");

        // Bar 3, cell 0: the 32-cell countdown ended, so the start column fires again.
        let bar3 = render_step(&mut junior);
        assert_eq!(junior.sounding(), 1, "the note restarted at bar 3");
        assert!(
            attack_ratio(&bar3) > 2.0,
            "the third bar's start column retriggered after 32 cells"
        );
    }
}
