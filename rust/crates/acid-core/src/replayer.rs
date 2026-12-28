//! The RE-PLAYER: one voice, one sample, the sampler's tone stage and two LFOs.
//!
//! It has no zone map and no measured root: the file plays at its native speed for middle C (`MIDI 48`), every semitone
//! away from it scales that speed while `REPITCH` is on, and `START` chooses the offset the next note begins at. `RESTART`
//! chooses whether a new note rewinds to `START` or carries on from where a held, still-advancing voice already is.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::lfo::{Dest, Lfo, RETRIGGER_OFF, Setting, clamp_retrigger};
use crate::live_stretch::tempo_speed;
use crate::midi_fx::{self, Token};
use crate::pattern::Pattern;
use crate::pitch::midi_to_hz;
use crate::sampler::{
    COUNTDOWN_ARMED, FxBridge, LFOS, NoteId, NoteSource, Owner, PATTERN_TOKEN_BASE,
    PolyFxPerformer, PolyPatternFx, PolySurface, Region, Tone, lfo2_rate_offset, modulation,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::{Voice, velocity_to_gain};

/// The one sample player: a single [`Voice`], the tone and amp envelope it plays through, and the two LFOs over it.
pub struct RePlayerMachine {
    /// The sample the next note will play. Empty when no file is loaded.
    sample: Arc<[f32]>,
    sample_rate: f32,
    voice: Voice,
    /// The `Arc` the sounding voice began with, so a sample swap can be told apart from the same file still advancing.
    playing_sample: Arc<[f32]>,
    /// The frequency a file is native at: middle C, `MIDI 48`.
    root_hz: f32,
    /// The MIDI note the one voice is playing.
    playing_midi: Option<u8>,
    /// Why the voice sounds: a keyboard key, or a sequence note's token.
    owner: Option<Owner>,
    /// Whether the one voice's gate is open; a release tail with the gate shut does not count as held.
    gate_open: bool,
    next_note_id: NoteId,
    /// The `START` offset in seconds, clamped to the sample's duration.
    start_seconds: f32,
    repitch: bool,
    restart: bool,
    tone: Tone,
    /// The rack's performance transpose, in semitones, on top of the TUNING knob.
    transpose: i32,
    lfos: [Lfo; LFOS],
    settings_lfos: [Setting; LFOS],
    /// Steps left until each LFO's next phase reset; [`COUNTDOWN_ARMED`] arms the next delivered step.
    retrigger_countdown: [u8; LFOS],
    amp_env: AmpEnvSettings,
    /// True once a caller supplied the envelope explicitly; until then the amp decay stays tied to the tone `DECAY`.
    amp_env_explicit: bool,
}

impl RePlayerMachine {
    pub fn new(sample_rate: f32) -> Self {
        let empty: Arc<[f32]> = Arc::from(Vec::new());
        let root_hz = midi_to_hz(48.0);
        let mut machine = Self {
            sample: Arc::clone(&empty),
            sample_rate,
            voice: Voice::sample_with_hi_q(
                sample_rate,
                Arc::clone(&empty),
                root_hz,
                Region::whole(0),
            ),
            playing_sample: empty,
            root_hz,
            playing_midi: None,
            owner: None,
            gate_open: false,
            next_note_id: 0,
            start_seconds: 0.0,
            repitch: true,
            restart: true,
            tone: Tone::LAUNCH,
            transpose: 0,
            lfos: std::array::from_fn(|_| Lfo::new(sample_rate)),
            settings_lfos: [Setting::default(); LFOS],
            retrigger_countdown: [COUNTDOWN_ARMED; LFOS],
            amp_env: AmpEnvSettings::sampler_launch(),
            amp_env_explicit: false,
        };
        machine.apply_settings();
        machine
    }

    /// Swap the stored sample: the next note plays it, while a sounding voice keeps the `Arc` it was struck with.
    pub fn set_sample(&mut self, sample: Arc<[f32]>) {
        self.sample = sample;
        self.start_seconds = self.clamp_start(self.start_seconds);
    }

    /// Re-state tone, LFOs and the `START`/`REPITCH`/`RESTART` controls without touching a sounding voice's read
    /// position or retriggering it.
    pub fn set_params(
        &mut self,
        tone: Tone,
        mut lfos: [Setting; LFOS],
        start_seconds: f32,
        repitch: bool,
        restart: bool,
    ) {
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
        self.start_seconds = self.clamp_start(start_seconds);
        self.repitch = repitch;
        self.restart = restart;
        self.apply_settings();
    }

    /// Live `STRETCH` request: new notes sample it, a sounding note keeps the mode it was struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.voice.set_stretch(on);
    }

    /// Live stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral): new notes sample it,
    /// a sounding note keeps the quality it was struck with.
    pub fn set_live(&mut self, live: bool) {
        self.voice.set_live(live);
    }

    /// Session tempo in BPM for live stretch: the voice follows it as a speed relative to the 130 BPM launch tempo.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.voice.set_tempo_speed(tempo_speed(bpm));
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        if self.amp_env_explicit && self.amp_env == settings {
            return;
        }
        self.amp_env = settings;
        self.amp_env_explicit = true;
        self.voice.set_amp_env(settings);
    }

    /// The rack's performance transpose, in semitones, on top of the tone `TUNING`.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
        self.apply_settings();
    }

    /// Play `midi` from a keyboard or MIDI key.
    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_note(midi, velocity, false, Owner::Key);
    }

    /// Release `midi`: only a keyboard key still holding the one voice may close it.
    pub fn note_off(&mut self, midi: u8) {
        if self.owner == Some(Owner::Key) && self.playing_midi == Some(midi) {
            self.release_voice();
        }
    }

    /// Release the one voice rather than cutting it, so a stop fades the tail out.
    pub fn note_off_all(&mut self) {
        self.release_voice();
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the rack to apply where it applies a strip's pan.
    pub fn pan(&self) -> f32 {
        let mut pan = 0.0;
        for lfo in &self.lfos {
            if let Dest::Pan = lfo.dest() {
                pan += lfo.value() * lfo.amount();
            }
        }
        pan.clamp(-1.0, 1.0)
    }

    /// Cut the one voice to silence immediately, for panic.
    pub fn panic(&mut self) {
        self.voice.panic();
        self.gate_open = false;
        self.owner = None;
        self.playing_midi = None;
    }

    /// Strike `midi` for the sequence and return its token, or `None` when there is no playable sample region.
    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        let id = self.next_note_id.wrapping_add(1);
        if self.start_note(midi, velocity, accent, Owner::Seq(id)) {
            self.next_note_id = id;
            Some(id)
        } else {
            None
        }
    }

    /// Release the sequence note `id` only if its token still holds the one voice.
    pub fn release_note(&mut self, id: NoteId) {
        if self.owner == Some(Owner::Seq(id)) {
            self.release_voice();
        }
    }

    /// Whether sequence token `id` still holds an active voice.
    pub fn token_active(&self, id: NoteId) -> bool {
        self.owner == Some(Owner::Seq(id)) && self.voice.is_active()
    }

    /// How many voices are still sounding: always zero or one.
    pub fn sounding(&self) -> usize {
        if self.voice.is_active() { 1 } else { 0 }
    }

    /// The keyboard key still holding the one voice, if any.
    fn key_held(&self) -> Option<u8> {
        if self.owner == Some(Owner::Key) && self.voice.is_active() {
            self.playing_midi
        } else {
            None
        }
    }

    /// Every keyboard key still held: at most the one note the monophonic voice is holding.
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.key_held().into_iter()
    }

    /// Whether a keyboard key holds `midi`.
    pub fn is_held(&self, midi: u8) -> bool {
        self.key_held() == Some(midi)
    }

    /// Render the next `out.len()` samples from the one voice and both LFOs, allocating nothing.
    pub fn render(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            let lfo1_value = self.lfos[0].tick();
            let lfo2_offset = lfo2_rate_offset(&self.lfos[0], lfo1_value);
            let lfo2_value = self.lfos[1].tick_with_rate_offset(lfo2_offset);
            let modulation = modulation(&self.lfos, [lfo1_value, lfo2_value]);
            let sample = if self.voice.is_active() {
                self.voice.set_pitch_mod(modulation.pitch);
                self.voice.set_cutoff_mod_octaves(modulation.cutoff);
                self.voice.set_resonance_mod(modulation.resonance);
                self.voice.set_env_mod_mod(modulation.env_mod);
                self.voice.set_decay_mod(modulation.decay);
                self.voice.tick()
            } else {
                0.0
            };
            *slot = sample * (1.0 + modulation.amp);
        }
    }

    /// A fresh start or resume re-arms both LFO retriggers for the first delivered step.
    fn arm_lfos(&mut self) {
        self.retrigger_countdown = [COUNTDOWN_ARMED; LFOS];
    }

    /// Advance the LFO retrigger schedule by one clock step, as the sampler does.
    fn step_lfos(&mut self) {
        for index in 0..LFOS {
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

    fn clamp_start(&self, seconds: f32) -> f32 {
        let duration = if self.sample_rate > 0.0 {
            self.sample.len() as f32 / self.sample_rate
        } else {
            0.0
        };
        if seconds.is_finite() {
            seconds.clamp(0.0, duration)
        } else {
            0.0
        }
    }

    fn apply_settings(&mut self) {
        if !self.amp_env_explicit {
            self.amp_env.decay = self.tone.decay.clamp(0.0, 1.0);
        }
        let amp_env = self.amp_env;
        let semitones = crate::param::pitch_semitones(self.tone.tuning, self.transpose);
        self.voice.set_tuning_semitones(semitones);
        self.voice.set_cutoff_knob(self.tone.cutoff);
        self.voice.set_resonance_knob(self.tone.resonance);
        self.voice.set_env_mod_knob(self.tone.env_mod);
        self.voice.set_filter_decay_knob(self.tone.decay);
        self.voice.set_amp_env(amp_env);
        self.voice.set_accent_knob(self.tone.accent);
        for (lfo, setting) in self.lfos.iter_mut().zip(self.settings_lfos) {
            setting.apply_to(lfo);
        }
    }

    /// Start (or continue) the one voice at `midi`. Returns false when there is no playable sample region.
    fn start_note(&mut self, midi: u8, velocity: f32, accent: bool, owner: Owner) -> bool {
        let sample = Arc::clone(&self.sample);
        let len = sample.len();
        if len == 0 {
            return false;
        }
        let raw_start = self.start_seconds * self.sample_rate;
        let start_samples = if raw_start.is_finite() {
            raw_start.clamp(0.0, len as f32)
        } else {
            0.0
        };
        if start_samples >= len as f32 {
            return false;
        }
        let region = Region {
            start: start_samples,
            end: len as f32,
            sustain: None,
        }
        .clamped(len);
        let hz = if self.repitch {
            midi_to_hz(f32::from(midi))
        } else {
            self.root_hz
        };
        let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
        let continuing = !self.restart
            && self.gate_open
            && self.voice.is_active()
            && !self.voice.sample_finished()
            && Arc::ptr_eq(&self.playing_sample, &sample);
        if continuing {
            self.voice.note_continue(hz, accent, velocity);
        } else {
            self.voice
                .set_sample(Arc::clone(&sample), self.root_hz, region);
            self.voice.note_at(hz, accent, velocity);
            self.playing_sample = sample;
        }
        self.gate_open = true;
        self.owner = Some(owner);
        self.playing_midi = Some(midi);
        true
    }

    fn release_voice(&mut self) {
        self.voice.note_off();
        self.gate_open = false;
        self.owner = None;
        self.playing_midi = None;
    }
}

impl PolySurface for RePlayerMachine {
    fn step_lfos(&mut self) {
        RePlayerMachine::step_lfos(self);
    }

    fn arm_lfos(&mut self) {
        RePlayerMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        RePlayerMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        RePlayerMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        RePlayerMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        RePlayerMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        RePlayerMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        RePlayerMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        RePlayerMachine::token_active(self, id)
    }
    fn render(&mut self, out: &mut [f32]) {
        RePlayerMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        RePlayerMachine::sounding(self)
    }
}

/// One roll note held by the monophonic player: the token that owns the voice, the cells left before it releases and
/// the note table source that started it, so a still-held note suppresses only its own next start.
#[derive(Copy, Clone)]
struct ActiveNote {
    id: NoteId,
    remaining: u16,
    source: NoteSource,
}

/// The monophonic roll runner beneath [`RePlayer`]: one active note counting down its whole-cell length over the
/// shared [`Performer`] seam, mirroring `PolyPlayer`'s source suppression and countdown order.
struct MonoRollPlayer<M: PolySurface = RePlayerMachine> {
    machine: M,
    active: Option<ActiveNote>,
}

impl<M: PolySurface> MonoRollPlayer<M> {
    fn new(machine: M) -> Self {
        Self {
            machine,
            active: None,
        }
    }

    fn release_active(&mut self) {
        if let Some(active) = self.active.take() {
            self.machine.release_note(active.id);
        }
    }

    fn panic(&mut self) {
        self.active = None;
        self.machine.panic();
    }
}

impl<M: PolySurface> Performer for MonoRollPlayer<M> {
    fn step(&mut self, at: usize, pattern: &Pattern) {
        self.machine.step_lfos();
        // Count down first: at zero the held note releases, and a voice stolen from under its token is dropped rather
        // than suppressing the note that replaced it.
        if let Some(active) = self.active {
            let remaining = active.remaining.saturating_sub(1);
            if remaining == 0 || !self.machine.token_active(active.id) {
                self.machine.release_note(active.id);
                self.active = None;
            } else {
                self.active = Some(ActiveNote {
                    remaining,
                    ..active
                });
            }
        }

        // A roll note's length is whole cells and may run past the bar: the countdown, not the bar edge, decides when
        // it ends. With one voice the newest note at a column wins.
        for (slot, note) in pattern
            .notes
            .iter()
            .enumerate()
            .filter_map(|(slot, note)| note.map(|note| (slot, note)))
        {
            if usize::from(note.start) != at || !note.audible() {
                continue;
            }
            let source = NoteSource::of(slot, &note);
            if self.active.is_some_and(|active| {
                active.source == source && self.machine.token_active(active.id)
            }) {
                continue;
            }
            let midi = note.midi().clamp(0, 127) as u8;
            let length = note.length.max(1);
            let velocity = velocity_to_gain(note.velocity);
            if let Some(id) = self.machine.strike(midi, velocity, note.accent) {
                self.active = Some(ActiveNote {
                    id,
                    remaining: length,
                    source,
                });
            }
        }
    }

    fn release(&mut self) {
        self.release_active();
    }

    fn render(&mut self, out: &mut [f32]) {
        self.machine.render(out);
    }

    fn arm(&mut self) {
        self.release_active();
        self.machine.arm_lfos();
    }
}

/// The RE-PLAYER as the rack holds it: the 303's clock, the one-voice machine, its roll runner, the MIDI-effect
/// bridge and the fixed table of held roll notes.
pub struct RePlayer {
    sample_rate: f32,
    sequencer: Sequencer,
    player: MonoRollPlayer,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl RePlayer {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: MonoRollPlayer::new(RePlayerMachine::new(sample_rate)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    /// Swap the sample this machine plays: the next note uses it, while a sounding voice keeps the `Arc` it began
    /// with.
    pub fn set_sample(&mut self, sample: Arc<[f32]>) {
        self.player.machine.set_sample(sample);
    }

    pub fn set_params(
        &mut self,
        tone: Tone,
        lfos: [Setting; LFOS],
        start_seconds: f32,
        repitch: bool,
        restart: bool,
    ) {
        self.player
            .machine
            .set_params(tone, lfos, start_seconds, repitch, restart);
    }

    /// Live `STRETCH` request: new notes sample it, a sounding note keeps the mode it was struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.player.machine.set_stretch(on);
    }

    /// Live stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral): new notes sample it,
    /// a sounding note keeps the quality it was struck with.
    pub fn set_live(&mut self, live: bool) {
        self.player.machine.set_live(live);
    }

    /// Set the machine's ADSR amp envelope.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.player.machine.set_amp_env(settings);
    }

    /// Set the two track slots' MIDI effects; `None` is bypassed or an audio kind.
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

    /// Play a MIDI note with velocity and accent through the active MIDI-effect chain.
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

    /// Release a MIDI note started with [`RePlayer::midi_note_on`].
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

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the mixer's pan stage.
    pub fn pan(&self) -> f32 {
        self.player.machine.pan()
    }

    /// Every note a keyboard key is still holding — see [`RePlayerMachine::held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.player.machine.held()
    }

    /// Fill `out` with the next block.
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

    /// TEMPO, in BPM; the clock clamps it to the panel's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
        let bpm = self.sequencer.clock().bpm();
        self.player.machine.set_bpm(bpm);
        self.bridge.update_tempo(bpm, self.sample_rate);
    }

    /// SWING, `0.0` straight to `1.0` full shuffle — the same clock control the 303 and the drums have.
    pub fn set_swing(&mut self, swing: f32) {
        self.sequencer.set_swing(swing);
    }

    /// The step being played, `0..pattern.len()`.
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

    /// Stop the transport: the one voice releases, so a long sample is cut where the stop says.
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

    /// Panic: stop the clock, flush MIDI effects and cut the one voice to silence now.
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

    /// Stop the clock and keep the step, so [`RePlayer::resume`] carries on from it.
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

    /// The direction this machine is actually playing.
    pub fn is_reverse(&self) -> bool {
        self.sequencer.is_reverse()
    }

    pub fn bar_line(&self) -> Option<usize> {
        self.sequencer.bar_line()
    }

    /// The rack's performance transpose, in semitones: every note bends, and nothing is saved.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.player.machine.set_transpose(semitones);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lfo::{Dest, Shape};

    fn retriggering(steps: u8) -> Setting {
        Setting {
            rate: 0.5,
            shape: Shape::Saw,
            dest: Dest::Amp,
            depth: 1.0,
            retrigger: steps,
            on: true,
        }
    }

    #[test]
    fn retrigger_counts_are_per_lfo_and_changing_one_resets_only_its_own() {
        let mut machine = RePlayerMachine::new(48_000.0);
        machine.set_params(
            Tone::LAUNCH,
            [retriggering(4), retriggering(2)],
            0.0,
            true,
            true,
        );
        machine.arm_lfos();
        machine.step_lfos();
        assert_eq!(machine.retrigger_countdown, [3, 1]);
        machine.step_lfos();
        assert_eq!(machine.retrigger_countdown, [2, 0]);
        machine.step_lfos();
        assert_eq!(machine.retrigger_countdown, [1, 1]);
        machine.step_lfos();
        assert_eq!(machine.retrigger_countdown, [0, 0]);
        machine.step_lfos();
        assert_eq!(
            machine.retrigger_countdown,
            [3, 1],
            "LFO 1 resets every four steps and LFO 2 every two"
        );
        machine.set_params(
            Tone::LAUNCH,
            [retriggering(4), retriggering(8)],
            0.0,
            true,
            true,
        );
        assert_eq!(
            machine.retrigger_countdown,
            [3, 0],
            "only the changed LFO's countdown is reset"
        );
        machine.arm_lfos();
        assert_eq!(
            machine.retrigger_countdown,
            [0, 0],
            "a fresh start re-arms both LFOs"
        );
    }
}
