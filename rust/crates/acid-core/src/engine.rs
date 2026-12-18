//! The audio engine — the only type the audio thread touches.
//!
//! Created with the device's sample rate and asked to fill buffers. Everything it needs is preallocated
//! at construction, so `render` never allocates and never locks. The engine also *stores* every knob
//! position: the UI writes knobs here, the panel reads them back, and Phase 08 persists them.

use std::sync::Arc;

use crate::drive::Drive;
use crate::limiter::Limiter;
use crate::midi_fx::{self, EventBuffer, NoteEvent, Token, TrackFx};
use crate::oscillator::Waveform;
use crate::param;
use crate::pattern::Pattern;
use crate::pitch::midi_to_hz;
use crate::sequencer::{Performer, Sequencer};
use crate::voice::{
    DEFAULT_ACCENT_KNOB, DEFAULT_CUTOFF_KNOB, DEFAULT_DECAY_KNOB, DEFAULT_ENV_MOD_KNOB,
    DEFAULT_RESONANCE_KNOB, Voice,
};

/// TUNING knob at launch: centred, no transpose.
pub const DEFAULT_TUNING_KNOB: f32 = 0.5;
/// VOLUME knob at launch. The engine does not apply it any more — the mixer's strip gain does, because the fader *is* this
/// knob — so what is left here is the value a fresh engine and a fresh device start at.
pub const DEFAULT_VOLUME_KNOB: f32 = 0.8;
/// DRIVE knob at launch: clean, so the first thing you hear is the voice, not the clipping.
pub const DEFAULT_DRIVE_KNOB: f32 = 0.0;

/// What the factory pattern should measure at launch settings, in dBFS. The voice's amplitude is staged for
/// this; `tests/gain_staging.rs` holds it to a ±4 dB window.
pub const TARGET_RMS_DB: f32 = -14.0;

/// Every knob position, so readback and persistence have one source of truth.
#[derive(Copy, Clone, Debug)]
struct Knobs {
    waveform: Waveform,
    tuning: f32,
    cutoff: f32,
    resonance: f32,
    env_mod: f32,
    decay: f32,
    accent: f32,
    drive: f32,
}

impl Default for Knobs {
    fn default() -> Self {
        Self {
            waveform: Waveform::Saw,
            tuning: DEFAULT_TUNING_KNOB,
            cutoff: DEFAULT_CUTOFF_KNOB,
            resonance: DEFAULT_RESONANCE_KNOB,
            env_mod: DEFAULT_ENV_MOD_KNOB,
            decay: DEFAULT_DECAY_KNOB,
            accent: DEFAULT_ACCENT_KNOB,
            drive: DEFAULT_DRIVE_KNOB,
        }
    }
}

/// First token for pattern steps; live notes use their MIDI number (0..=127) and generated notes set the high bit.
const PATTERN_TOKEN_BASE: Token = 0x1000;

pub struct Engine {
    sample_rate: f32,
    voice: Voice,
    sequencer: Sequencer,
    drive: Drive,
    limiter: Limiter,
    playing: bool,
    /// Semitones of performance transpose, on top of the saved TUNING knob. Not part of the patch.
    transpose: i32,
    knobs: Knobs,
    fx: TrackFx,
    fx_slots: [Option<midi_fx::Setting>; 2],
    fx_active: bool,
    current_token: Option<Token>,
    pattern_token: Option<Token>,
    next_pattern_token: Token,
    paused: bool,
}

impl Engine {
    pub fn new(sample_rate: f32) -> Self {
        let knobs = Knobs::default();
        let mut voice = Voice::new(sample_rate);
        // Push the launch patch into the voice so a fresh engine already sounds like the panel.
        voice.set_waveform(knobs.waveform);
        voice.set_tuning_semitones(param::tuning_semitones(knobs.tuning));
        voice.set_cutoff_knob(knobs.cutoff);
        voice.set_resonance_knob(knobs.resonance);
        voice.set_env_mod_knob(knobs.env_mod);
        voice.set_decay_knob(knobs.decay);
        voice.set_accent_knob(knobs.accent);
        Self {
            sample_rate,
            voice,
            sequencer: Sequencer::new(sample_rate),
            drive: Drive::new(sample_rate),
            limiter: Limiter::new(sample_rate),
            playing: false,
            transpose: 0,
            knobs,
            fx: TrackFx::new(),
            fx_slots: [None, None],
            fx_active: false,
            current_token: None,
            pattern_token: None,
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Fill `out` with the next block of mono samples.
    pub fn render(&mut self, out: &mut [f32]) {
        // The sequencer owns the transport: it splits at step boundaries, triggers the steps, and keeps
        // rendering the release tail after a stop so it never cuts mid-cycle.
        let active = self.fx_active;
        let mut performer = AcidPerformer {
            voice: &mut self.voice,
            fx: &mut self.fx,
            active,
            current_token: &mut self.current_token,
            pattern_token: &mut self.pattern_token,
            next_pattern_token: &mut self.next_pattern_token,
        };
        self.sequencer.render(&mut performer, out);
        // Master chain, in this order: voice/sequencer → drive → limiter. The VOLUME gain is *not* here: the fader is the
        // machine's volume, and the mixer owns it because the strip is where a pre-fader send has to tap the machine. What
        // the engine does is unchanged up to the ceiling, so a 303 heard on its own is the same machine.
        for sample in out.iter_mut() {
            *sample = self.limiter.process(self.drive.process(*sample));
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// True while a note is sounding, regardless of what the transport is doing.
    pub fn is_playing_something(&self) -> bool {
        self.voice.is_active()
    }

    /// Start the transport at step 0 of the current pattern.
    pub fn start(&mut self) {
        self.start_at(0);
    }

    /// Start the transport on `step`: the **paused** rack's path, where a joining device lands on the step the resume will
    /// use. A device joining a *playing* rack is held for its bar line and starts with [`Engine::start_later`].
    pub fn start_at(&mut self, step: usize) {
        self.playing = true;
        self.paused = false;
        self.sequencer.start_at(step);
    }

    /// Start the transport on `step` after `silence` samples of the next block: a device joining a rack mid-block begins on
    /// the bar line's own sample rather than at the top of the block.
    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.playing = true;
        self.paused = false;
        self.sequencer.start_later(step, silence);
    }

    /// Where step 0 began in the last block, in samples from its start, if it began at all.
    ///
    /// The rack's bar line is its devices' — every playing device is in step with every other — so this is what a device
    /// waiting to join waits for.
    pub fn bar_line(&self) -> Option<usize> {
        self.sequencer.bar_line()
    }

    /// Stop the transport and close the gate. Closing it here as well as in the sequencer means a stop
    /// silences immediately even if no render follows.
    /// A direction waiting for the bar is taken with the stop: the next start returns to the top of the bar, so that bar is
    /// the first chance the direction will get. A pause does not take it — the bar it was asked in arrives on the resume.
    pub fn stop(&mut self) {
        self.playing = false;
        self.paused = false;
        self.sequencer.stop();
        self.sequencer.settle_direction();
        self.flush_midi_fx();
    }

    /// Panic: cut the voice, its filter and drive state and its MIDI effects to silence and stop the clock now.
    pub fn panic(&mut self) {
        self.playing = false;
        self.paused = false;
        self.sequencer.stop();
        self.sequencer.settle_direction();
        self.flush_midi_fx();
        self.voice.panic();
        self.limiter.clear();
        self.current_token = None;
        self.pattern_token = None;
    }

    /// Stop the clock and keep the step, so [`Engine::resume`] carries on from it.
    ///
    /// The same silence as [`Engine::stop`], because below this line the two are the same thing. The third state exists
    /// because of what follows: a stop is answered with `start`, which returns to the top of the bar, and a pause with
    /// `resume`, which does not.
    pub fn pause(&mut self) {
        self.playing = false;
        self.paused = true;
        self.sequencer.stop();
        self.flush_midi_fx();
    }

    /// Carry on from the step a pause kept. Unlike [`Engine::start`] this does not return to the top of the bar.
    ///
    /// **Not for coming out of a stop.** The engine keeps its step through a stop as well, so it cannot tell the two states
    /// apart: a caller that resumes from `Stopped` gets the stale step rather than the bar's first. Play from `Stopped` is
    /// [`Engine::start`]; the app's `Rack::transport` is what knows which of the two the player pressed.
    pub fn resume(&mut self) {
        self.playing = true;
        self.paused = false;
        self.sequencer.resume();
    }

    /// Swap the playing pattern without disturbing position, glide history or the clock.
    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern(pattern);
    }

    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern_at_bar(pattern);
    }

    /// TEMPO, in BPM; the clock clamps it to the panel's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
        if self.fx_active {
            let bpm = self.sequencer.clock().bpm();
            self.fx.configure(self.fx_slots, bpm, self.sample_rate);
        }
    }

    pub fn bpm(&self) -> f32 {
        self.sequencer.clock().bpm()
    }

    /// SWING, `0.0` straight to `1.0` full shuffle.
    pub fn set_swing(&mut self, swing: f32) {
        self.sequencer.set_swing(swing);
    }

    /// The step being played, `0..pattern.len()`.
    pub fn position(&self) -> usize {
        self.sequencer.position()
    }

    /// Play a note directly, outside the sequencer, at full velocity (the on-screen keyboard has no velocity to offer).
    pub fn note_on(&mut self, hz: f32, accent: bool) {
        self.note_at(hz, accent, crate::pattern::DEFAULT_VELOCITY);
    }

    /// Play a note directly at a given velocity: a MIDI keyboard knows how hard the key was struck, and what the player
    /// hears has to match the step it writes.
    pub fn note_at(&mut self, hz: f32, accent: bool, velocity: u8) {
        self.voice.note_at(hz, accent, velocity);
    }

    pub fn note_off(&mut self) {
        self.voice.note_off();
    }

    /// SLIDE: glide to `hz` without retriggering the envelope.
    pub fn glide_to(&mut self, hz: f32) {
        self.voice.glide_to(hz);
    }

    /// Set the two track slots' MIDI effects before the voice; `None` is bypassed or an audio kind.
    ///
    /// Changing a slot's kind or bypassing the chain releases every note the effect had sounding and clears its
    /// pending repeats/ticks/latches.
    pub fn set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2]) {
        let new_active = slots[0].is_some() || slots[1].is_some();
        let was_active = self.fx_active;
        if was_active && !new_active {
            self.flush_midi_fx();
        }
        self.fx_slots = slots;
        self.fx.configure(slots, self.bpm(), self.sample_rate);
        self.fx_active = new_active;
        if !was_active && new_active {
            self.voice.note_off();
            self.current_token = None;
            self.pattern_token = None;
        }
    }

    /// Play a MIDI note into the effect chain, or straight into the voice when no MIDI effect is active.
    pub fn midi_note_on(&mut self, note: u8, velocity: u8, accent: bool) {
        if self.paused {
            return;
        }
        if self.fx_active {
            self.fx
                .source_on(u32::from(note), note, velocity, accent, None);
        } else {
            self.voice
                .note_at(midi_to_hz(f32::from(note)), accent, velocity);
        }
    }

    /// Release a MIDI note started with [`Engine::midi_note_on`].
    pub fn midi_note_off(&mut self, note: u8) {
        if self.paused {
            return;
        }
        if self.fx_active {
            self.fx.source_off(u32::from(note));
        } else {
            self.voice.note_off();
        }
    }

    fn flush_midi_fx(&mut self) {
        let mut buffer = EventBuffer::new();
        self.fx.flush(&mut buffer);
        if !buffer.is_empty() {
            self.voice.note_off();
        }
        self.current_token = None;
        self.pattern_token = None;
    }

    // ---- knobs: set, then read back -------------------------------------------------------------

    /// WAVEFORM switch.
    pub fn set_waveform(&mut self, waveform: Waveform) {
        self.knobs.waveform = waveform;
        self.voice.set_waveform(waveform);
    }

    pub fn waveform(&self) -> Waveform {
        self.knobs.waveform
    }

    /// TUNING knob, in knob domain: `0.5` is centre.
    pub fn set_tuning(&mut self, knob: f32) {
        self.knobs.tuning = knob.clamp(0.0, 1.0);
        self.apply_tuning();
    }

    /// The performance transpose: semitones added to whatever the TUNING knob already says, and deliberately never saved.
    /// The knob is the patch; this is the rehearsal.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
        self.apply_tuning();
    }

    pub fn transpose(&self) -> i32 {
        self.transpose
    }

    /// Run the sequencer's line backwards: a direction on the clock, not a different pattern.
    pub fn set_reverse(&mut self, reverse: bool) {
        self.sequencer.set_reverse(reverse);
    }

    /// Whether the direction asked for is waiting for the next bar line.
    pub fn reverse_is_pending(&self) -> bool {
        self.sequencer.reverse_is_pending()
    }

    /// The direction the line is playing in now.
    pub fn is_reverse(&self) -> bool {
        self.sequencer.is_reverse()
    }

    /// The one place that turns the saved knob and the unsaved transpose into one semitone offset at the voice.
    fn apply_tuning(&mut self) {
        let knob = param::tuning_semitones(self.knobs.tuning);
        self.voice
            .set_tuning_semitones(knob + self.transpose as f32);
    }

    pub fn tuning(&self) -> f32 {
        self.knobs.tuning
    }

    /// CUT OFF knob.
    pub fn set_cutoff(&mut self, knob: f32) {
        self.knobs.cutoff = knob.clamp(0.0, 1.0);
        self.voice.set_cutoff_knob(self.knobs.cutoff);
    }

    pub fn cutoff(&self) -> f32 {
        self.knobs.cutoff
    }

    /// RESONANCE knob.
    pub fn set_resonance(&mut self, knob: f32) {
        self.knobs.resonance = knob.clamp(0.0, 1.0);
        self.voice.set_resonance_knob(self.knobs.resonance);
    }

    pub fn resonance(&self) -> f32 {
        self.knobs.resonance
    }

    /// ENV MOD knob.
    pub fn set_env_mod(&mut self, knob: f32) {
        self.knobs.env_mod = knob.clamp(0.0, 1.0);
        self.voice.set_env_mod_knob(self.knobs.env_mod);
    }

    pub fn env_mod(&self) -> f32 {
        self.knobs.env_mod
    }

    /// DECAY knob.
    pub fn set_decay(&mut self, knob: f32) {
        self.knobs.decay = knob.clamp(0.0, 1.0);
        self.voice.set_decay_knob(self.knobs.decay);
    }

    pub fn decay(&self) -> f32 {
        self.knobs.decay
    }

    /// ACCENT knob.
    pub fn set_accent(&mut self, knob: f32) {
        self.knobs.accent = knob.clamp(0.0, 1.0);
        self.voice.set_accent_knob(self.knobs.accent);
    }

    pub fn accent(&self) -> f32 {
        self.knobs.accent
    }

    /// Nothing would sound if this block were rendered now: the line is stopped and no voice is active.
    ///
    /// The condition `set_volume` used to snap its smoother on, kept because whoever owns the gain still needs it: a fader
    /// moved on a stopped 303 has to reach the next hit whole, and only the machine can say whether it is stopped.
    pub fn is_quiet(&self) -> bool {
        !self.playing && !self.voice.is_active()
    }

    /// DRIVE knob: `0.0` is a wire, `1.0` is maximum dirt.
    pub fn set_drive(&mut self, knob: f32) {
        self.knobs.drive = knob.clamp(0.0, 1.0);
        self.drive.set_amount(self.knobs.drive);
    }

    pub fn drive(&self) -> f32 {
        self.knobs.drive
    }
}

/// The performer bridge: no active MIDI effect delegates to the voice exactly as before; an active chain turns
/// pattern steps into timed source notes and splits the voice's render at every output event.
struct AcidPerformer<'a> {
    voice: &'a mut Voice,
    fx: &'a mut TrackFx,
    active: bool,
    current_token: &'a mut Option<Token>,
    pattern_token: &'a mut Option<Token>,
    next_pattern_token: &'a mut Token,
}

impl AcidPerformer<'_> {
    fn next_pattern(&mut self) -> Token {
        let token = *self.next_pattern_token;
        *self.next_pattern_token = token.wrapping_add(1);
        if *self.next_pattern_token < PATTERN_TOKEN_BASE {
            *self.next_pattern_token = PATTERN_TOKEN_BASE;
        }
        token
    }

    fn apply(&mut self, event: NoteEvent) {
        if event.on {
            self.voice.note_at(
                midi_to_hz(f32::from(event.note)),
                event.accent,
                event.velocity,
            );
            *self.current_token = Some(event.token);
        } else if *self.current_token == Some(event.token) {
            self.voice.note_off();
            *self.current_token = None;
        }
    }
}

impl Performer for AcidPerformer<'_> {
    fn step(&mut self, at: usize, pattern: &Pattern) {
        if !self.active {
            Performer::step(&mut *self.voice, at, pattern);
            return;
        }
        if let Some(previous) = self.pattern_token.take() {
            self.fx.source_off(previous);
        }
        let step = &pattern.steps[at];
        if step.on && step.audible() {
            let token = self.next_pattern();
            let note = step.midi().clamp(0, 127) as u8;
            self.fx
                .source_on(token, note, step.velocity, step.accent, None);
            *self.pattern_token = Some(token);
        }
    }

    fn release(&mut self) {
        if !self.active {
            Performer::release(&mut *self.voice);
            return;
        }
        let mut buffer = EventBuffer::new();
        self.fx.flush(&mut buffer);
        self.voice.note_off();
        *self.current_token = None;
        *self.pattern_token = None;
    }

    fn render(&mut self, out: &mut [f32]) {
        if !self.active {
            Performer::render(&mut *self.voice, out);
            return;
        }
        if out.is_empty() {
            return;
        }
        let mut buffer = EventBuffer::new();
        self.fx.process(out.len() as u32, &mut buffer);
        let mut cursor = 0usize;
        for i in 0..buffer.len() {
            let Some(timed) = buffer.get(i) else {
                break;
            };
            let at = (timed.at as usize).min(out.len());
            if at > cursor {
                Performer::render(&mut *self.voice, &mut out[cursor..at]);
                cursor = at;
            }
            self.apply(timed.event);
        }
        if cursor < out.len() {
            Performer::render(&mut *self.voice, &mut out[cursor..]);
        }
    }

    fn arm(&mut self) {
        Performer::arm(&mut *self.voice);
        if self.active
            && let Some(previous) = self.pattern_token.take()
        {
            self.fx.source_off(previous);
        }
    }
}
