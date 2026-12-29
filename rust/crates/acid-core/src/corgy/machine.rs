//! The polyphonic CORGY machine and its rack-facing performer wrapper.
//!
//! A single program plays as sixteen one-oscillator voices or eight two-oscillator
//! voices, with quietest/oldest voice stealing, mono last-note assignment and
//! hold. The `ADSR` box is a live macro over the oscillators' VDA envelopes: the
//! seed is [`CorgyPatch::amp_env`], and while the box equals it the native
//! 6-stage VDA EG runs; a moved box overrides both oscillators' VDA until another
//! voice is loaded.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::midi_fx::{self, Token};
use crate::pattern::Pattern;
use crate::sampler::{
    FxBridge, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer, PolyPatternFx, PolyPlayer,
    PolySurface,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::velocity_to_gain;

use super::engine::{CorVoice, CorgyBank, EnginePatch, MAX_VOICES};
use super::program::CorgyPatch;

/// The render inner block length, matching the other poly machines.
const BLOCK: usize = 64;

/// The polyphonic CORGY machine: sixteen or eight voice slots driven by one
/// program over a sample bank.
pub struct CorgyMachine {
    sample_rate: f32,
    patch: Arc<CorgyPatch>,
    bank: Arc<CorgyBank>,
    engine: EnginePatch,
    seed: AmpEnvSettings,
    amp_env: AmpEnvSettings,
    override_active: bool,
    voices: [CorVoice; MAX_VOICES],
    next_note_id: NoteId,
    next_age: u64,
    transpose: i32,
    pitch_mg_free_phase: f32,
    vdf_mg_free_phase: f32,
    pending: [f32; BLOCK],
    pending_pos: usize,
    pending_len: usize,
}

impl CorgyMachine {
    /// Create a CORGY machine playing `patch` from `bank`.
    pub fn new(sample_rate: f32, patch: Arc<CorgyPatch>, bank: Arc<CorgyBank>) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let engine = EnginePatch::new(&patch);
        let seed = patch.amp_env().clamped();
        let voices: [CorVoice; MAX_VOICES] = std::array::from_fn(|_| CorVoice::new(sample_rate));
        Self {
            sample_rate,
            patch,
            bank,
            engine,
            seed,
            amp_env: seed,
            override_active: false,
            voices,
            next_note_id: 0,
            next_age: 0,
            transpose: 0,
            pitch_mg_free_phase: 0.0,
            vdf_mg_free_phase: 0.0,
            pending: [0.0; BLOCK],
            pending_pos: 0,
            pending_len: 0,
        }
    }

    /// Swap the program this machine plays. Active voices adopt the new patch;
    /// the amp-envelope seed becomes the new patch's `amp_env()`.
    pub fn set_patch(&mut self, patch: Arc<CorgyPatch>) {
        self.patch = patch;
        self.engine = EnginePatch::new(&self.patch);
        self.seed = self.patch.amp_env().clamped();
        let was_override = self.override_active;
        self.override_active = self.amp_env != self.seed;
        let limit = self.voice_limit();
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if index >= limit && voice.active {
                voice.deactivate();
            } else if voice.active {
                voice.apply_patch(&self.engine, &self.bank);
                voice.set_override(self.override_active, was_override, self.amp_env);
            }
        }
    }

    /// Swap the decoded sample bank. Active notes keep the samples they started
    /// with; new notes read the new bank.
    pub fn set_bank(&mut self, bank: Arc<CorgyBank>) {
        self.bank = bank;
    }

    /// Set the shared ADSR amp envelope. Restating the seed keeps the native
    /// 6-stage VDA EGs; a moved box overrides both oscillators' VDA until another
    /// voice is loaded.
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
        if self.engine.hold {
            return;
        }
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
            voice.panic();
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
        (0..self.voice_limit()).find(|index| {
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

    /// CORGY has no rack pan LFO; its output is mono, centred.
    pub fn pan(&self) -> f32 {
        0.0
    }

    fn voice_limit(&self) -> usize {
        if self.engine.is_double() {
            MAX_VOICES / 2
        } else {
            MAX_VOICES
        }
    }

    fn start_voice(&mut self, midi: u8, velocity: f32, owner: Owner) -> Option<usize> {
        let index = match owner {
            Owner::Key => self.take_key_voice(midi),
            Owner::Seq(_) => self.take_sequence_voice(),
        };
        self.next_age += 1;
        let age = self.next_age;
        let engine = self.engine;
        let bank = &self.bank;
        let settings = self.amp_env;
        let override_active = self.override_active;
        let pitch_free = self.pitch_mg_free_phase;
        let vdf_free = self.vdf_mg_free_phase;
        let voice = &mut self.voices[index];
        voice.owner = Some(owner);
        voice.midi = Some(midi);
        voice.retrigger(
            &engine,
            bank,
            midi,
            velocity,
            age,
            settings,
            override_active,
            pitch_free,
            vdf_free,
        );
        Some(index)
    }

    fn free_voice(&self) -> Option<usize> {
        (0..self.voice_limit()).find(|index| {
            !self.voices[*index].active || self.voices[*index].is_finished(&self.engine)
        })
    }

    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..self.voice_limit())
            .filter(|index| {
                let voice = &self.voices[*index];
                voice.active && voice.midi == Some(midi) && matches!(voice.owner, Some(Owner::Key))
            })
            .max_by_key(|index| self.voices[*index].age)
    }

    fn newest_any_key(&self) -> Option<usize> {
        (0..self.voice_limit())
            .filter(|index| {
                let voice = &self.voices[*index];
                voice.active && matches!(voice.owner, Some(Owner::Key))
            })
            .max_by_key(|index| self.voices[*index].age)
    }

    fn take_key_voice(&self, midi: u8) -> usize {
        if self.engine.mono {
            if let Some(index) = self
                .newest_any_key()
                .or_else(|| self.newest_key_playing(midi))
            {
                return index;
            }
            if let Some(index) = self.free_voice() {
                return index;
            }
            return self.quietest_or_oldest();
        }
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
        let limit = self.voice_limit();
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
                voice.deactivate();
            }
        }
    }

    fn step_lfos(&mut self) {}

    fn arm_lfos(&mut self) {}

    fn render_block(&mut self) {
        self.cleanup_finished();
        let engine = self.engine;
        let transpose = self.transpose as f32;
        let sample_rate = self.sample_rate;
        let mut pitch_free = self.pitch_mg_free_phase;
        let mut vdf_free = self.vdf_mg_free_phase;
        let mut block = [0.0f32; BLOCK];
        for slot in &mut block {
            engine.advance_pitch_mg(&mut pitch_free, sample_rate);
            engine.advance_vdf_mg(&mut vdf_free, sample_rate);
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if voice.active {
                    sum += voice.tick(&engine, transpose, pitch_free, vdf_free);
                }
            }
            *slot = if sum.is_finite() {
                sum.clamp(-0.999, 0.999)
            } else {
                0.0
            };
        }
        self.pitch_mg_free_phase = pitch_free;
        self.vdf_mg_free_phase = vdf_free;
        self.pending = block;
        self.pending_pos = 0;
        self.pending_len = BLOCK;
        self.cleanup_finished();
    }

    /// Render the machine's stereo output; CORGY is mono, so both channels carry
    /// the same mix, read to the shorter of the two buffers.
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

impl PolySurface for CorgyMachine {
    fn step_lfos(&mut self) {
        CorgyMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        CorgyMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        CorgyMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        CorgyMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        CorgyMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        CorgyMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        CorgyMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        CorgyMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        CorgyMachine::token_active(self, id)
    }
    fn render(&mut self, out: &mut [f32]) {
        CorgyMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        CorgyMachine::sounding(self)
    }
}

/// The rack-facing CORGY machine: the shared clock and MIDI-effect bridge over
/// [`CorgyMachine`], with the same public surface the CEAZY wrapper offers.
pub struct Corgy {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer<CorgyMachine>,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Corgy {
    pub fn new(sample_rate: f32, patch: Arc<CorgyPatch>, bank: Arc<CorgyBank>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(CorgyMachine::new(sample_rate, patch, bank)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    pub fn set_patch(&mut self, patch: Arc<CorgyPatch>) {
        self.player.machine.set_patch(patch);
    }

    pub fn set_bank(&mut self, bank: Arc<CorgyBank>) {
        self.player.machine.set_bank(bank);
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

    pub fn render_stereo(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let samples = out_l.len().min(out_r.len());
        if samples == 0 {
            return;
        }
        self.render(&mut out_l[..samples]);
        out_r[..samples].copy_from_slice(&out_l[..samples]);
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
