//! The CHOPPER: one break cut into a slice per grid step and played through the sampler's ten-voice pool.
//!
//! It is the polyphonic counterpart of the RE-PLAYER: the same [`Voice`](crate::voice::Voice), [`Tone`],
//! [`AmpEnvSettings`], two [`Lfo`](crate::lfo::Lfo)s and `FxBridge` seam, with the zone map replaced by a slice table
//! derived from the bar markers and the grid, and pitch
//! tracking replaced by a `SPEED` multiplier. Slice `i` is MIDI `SLICE_BASE + i`, where `SLICE_BASE` is C2 (36), and a
//! note plays only its own section of the break at `SPEED`'s playback rate — the MIDI note never changes pitch.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::lfo::Setting;
use crate::midi_fx::{self, Token};
use crate::pattern::{DEFAULT_VELOCITY, Grid, Note, PATTERN_SLOTS, Pattern};
use crate::pitch::{Pitch, ROOT_MIDI};
use crate::sampler::{
    FxBridge, LFOS, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer, PolyPatternFx, PolyPlayer,
    PolySurface, Region, Tone,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::velocity_to_gain;
use crate::voice_pool::VoicePool;

/// The MIDI note that triggers slice 0 (C2). Slice `i` is MIDI `SLICE_BASE + i`.
pub const SLICE_BASE: u8 = 36;

/// The frequency a break plays at its native rate with no `TUNING` or `TRANS`; in `SPEED` mode the voice reads at
/// `NATIVE_HZ * tape_speed` and in `STRETCH` mode at `NATIVE_HZ` before its tuning/transpose ratio is applied.
const NATIVE_HZ: f32 = 440.0;

/// The playback rate of each `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
const SPEED_RATIOS: [f32; 3] = [0.5, 1.0, 2.0];

/// The tempo multiplier relative to the app's default tempo: at `DEFAULT_BPM` the `SPEED` detents play their absolute
/// rates, and raising or lowering the tempo scales them like a tape. Invalid tempos fall back to 1.
fn tempo_speed(bpm: f32) -> f32 {
    if bpm.is_finite() && bpm > 0.0 {
        bpm / crate::timing::DEFAULT_BPM
    } else {
        1.0
    }
}

/// One `SPEED` detent's tape playback rate at the session tempo: `tempo_speed(bpm) * speed_ratio(speed)`.
fn tape_speed(bpm: f32, speed: u8) -> f32 {
    tempo_speed(bpm) * speed_ratio(speed)
}

/// The `playback_rate` argument for `stretch_offline` that prepares a `STRETCH` rendition for these controls: the
/// stretch result has length `input_len * pitch_ratio / tape_speed`, so the voice reading it at `pitch_ratio` gets the
/// final duration `1 / tape_speed` and the final pitch `pitch_ratio` independently.
pub fn stretch_rate(bpm: f32, speed: u8, tuning_knob: f32, transpose: i32) -> f32 {
    let tape = tape_speed(bpm, speed);
    let pitch = crate::param::pitch_ratio(tuning_knob, transpose);
    if tape.is_finite() && tape > 0.0 && pitch.is_finite() && pitch > 0.0 {
        tape / pitch
    } else {
        1.0
    }
}

/// The sample count a `STRETCH` rendition should have for these controls.
pub fn rendered_len(
    sample_len: usize,
    bpm: f32,
    speed: u8,
    tuning_knob: f32,
    transpose: i32,
) -> usize {
    let rate = stretch_rate(bpm, speed, tuning_knob, transpose);
    if rate.is_finite() && rate > 0.0 {
        ((sample_len as f64) / (rate as f64)).round().max(0.0) as usize
    } else {
        sample_len
    }
}

/// A prepared pitch-preserving rendition of one break for the current `SPEED`/tempo/transpose state.
///
/// The key fields let the engine reject a rendition the UI has not refreshed yet instead of playing it at the wrong
/// tempo or pitch. The sample is the stretched break; `None` falls back to tape speed.
#[derive(Debug)]
pub struct ChopperStretch {
    pub speed: u8,
    pub tempo_bpm: f32,
    pub tuning_knob: f32,
    pub transpose: i32,
    pub sample_rate: f32,
    pub sample: Arc<[f32]>,
}

impl ChopperStretch {
    /// Whether this rendition was prepared for exactly these controls.
    pub fn matches(
        &self,
        speed: u8,
        tempo_bpm: f32,
        tuning_knob: f32,
        transpose: i32,
        sample_rate: f32,
    ) -> bool {
        self.speed == speed
            && self.tempo_bpm.to_bits() == tempo_bpm.to_bits()
            && self.tuning_knob.to_bits() == tuning_knob.to_bits()
            && self.transpose == transpose
            && self.sample_rate.to_bits() == sample_rate.to_bits()
    }
}
/// The default chopper pattern: every slice once, in order, so the whole break plays normally at `NORM` speed.
///
/// One note per slice (MIDI `SLICE_BASE + i`), each a single cell long at full velocity, starting at its own cell:
/// slice 0 on cell 0, slice 1 on cell 1, and so on. A new `CHOPPER` opens on this, and `CLEAR` restores it.
pub fn play_in_order(grid: Grid) -> Pattern {
    let mut pattern = Pattern::empty_in(grid);
    for i in 0..grid.steps_per_bar() {
        let semitones = i32::from(SLICE_BASE) + i as i32 - i32::from(ROOT_MIDI);
        let pitch = Pitch::ALL[semitones.rem_euclid(12) as usize];
        let octave = (semitones.div_euclid(12)) as i8;
        pattern.notes[i] = Some(Note::new(
            pitch,
            octave,
            DEFAULT_VELOCITY,
            false,
            i as u8,
            1,
        ));
    }
    pattern
}

/// One section of the break: the half-open span of the file, in sample indices, that a slice note plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub start: f32,
    pub end: f32,
}

impl Slice {
    const EMPTY: Slice = Slice {
        start: 0.0,
        end: 0.0,
    };
}

/// One break, its slice table, and the sampler's ten-voice pool over it.
///
/// The slice table is derived from the bar markers and the grid by `rebuild_slices`, rebuilt on
/// `set_break` and `set_grid` and cached; nothing in [`ChopperMachine::render`] allocates.
pub struct ChopperMachine {
    /// The break the next note will play. Empty when none is loaded.
    sample: Arc<[f32]>,
    sample_rate: f32,
    /// The bar's markers, in seconds, clamped to the break's duration.
    bar_start: f32,
    bar_end: f32,
    grid: Grid,
    /// The derived slice table, valid in `0..slice_count`.
    slices: [Slice; PATTERN_SLOTS],
    slice_count: usize,
    /// The ten voices, the note bookkeeping that allocates them, the tone, the amp envelope and the two LFOs — the
    /// half the sampler plays too.
    pool: VoicePool,
    /// The `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
    speed: u8,
    /// The session tempo in BPM, clamped to the clock's range.
    bpm: f32,
    /// The `TUNING` knob position and performance transpose the voice applies.
    tuning_knob: f32,
    transpose: i32,
    /// Whether the SPEED detents use pitch-preserving stretch instead of tape repitch.
    stretch: bool,
    /// Whether `STRETCH` uses the live WSOLA engine (`true`) instead of the prepared Signalsmith rendition (`false`).
    live: bool,
    /// The prepared rendition of the current break for the current controls, when the UI has made one.
    stretched: Option<Arc<ChopperStretch>>,
}

impl ChopperMachine {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample: Arc::from(Vec::new()),
            sample_rate,
            bar_start: 0.0,
            bar_end: 0.0,
            grid: Grid::default(),
            slices: [Slice::EMPTY; PATTERN_SLOTS],
            slice_count: 0,
            // CHOPPER's `HI-Q` is its prepared offline rendition, so its voices stay WSOLA-only and
            // reserve no spectral workspace.
            pool: VoicePool::new(
                sample_rate,
                Tone::LAUNCH,
                AmpEnvSettings::sampler_launch(),
                false,
            ),
            speed: 1,
            bpm: crate::timing::DEFAULT_BPM,
            tuning_knob: Tone::LAUNCH.tuning,
            transpose: 0,
            stretch: false,
            live: false,
            stretched: None,
        }
    }

    /// Swap the break and its bar markers, in seconds, and re-slice. Sounding voices keep the break and region they
    /// were struck with. The markers are clamped to the break's duration; an empty or reversed span yields no slices.
    pub fn set_break(&mut self, sample: Arc<[f32]>, bar_start: f32, bar_end: f32) {
        self.sample = sample;
        self.stretched = None;
        let duration = if self.sample_rate > 0.0 {
            self.sample.len() as f32 / self.sample_rate
        } else {
            0.0
        };
        self.bar_start = clamp_marker(bar_start, duration);
        self.bar_end = clamp_marker(bar_end, duration);
        self.rebuild_slices();
    }

    /// Set the grid the break is divided by and re-slice: `grid.steps_per_bar()` slices over the marker span.
    pub fn set_grid(&mut self, grid: Grid) {
        self.grid = grid;
        self.rebuild_slices();
    }

    /// The derived slice table the current break and grid lay out, in sample indices into the break.
    pub fn slices(&self) -> &[Slice] {
        &self.slices[..self.slice_count]
    }

    /// How many voices in the pool preallocated a spectral engine (tests only): CHOPPER's
    /// `HI-Q` is the prepared offline rendition, so its voices stay WSOLA-only.
    #[cfg(test)]
    pub(crate) fn hi_q_engine_count(&self) -> usize {
        self.pool.hi_q_engine_count()
    }

    /// The six tone knobs, both LFO settings and the `SPEED` detent (`0 = HALF`, `1 = NORM`, `2 = DOUBLE`).
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], speed: u8) {
        self.speed = speed.min(2);
        self.tuning_knob = tone.tuning;
        self.pool.set_tone_and_lfos(tone, lfos);
        self.pool.set_tempo_speed(tape_speed(self.bpm, self.speed));
    }

    /// The session tempo, clamped to the clock's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.bpm = crate::timing::clamp_bpm(bpm);
        self.pool.set_tempo_speed(tape_speed(self.bpm, self.speed));
    }

    /// Switch the `SPEED` detents between tape repitch (`false`) and pitch-preserving stretch (`true`). Sampled at
    /// note-on, so a sounding voice keeps the mode it was struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.stretch = on;
        self.pool.set_stretch(self.stretch && self.live);
    }

    /// Switch `STRETCH` between the prepared `HI-Q` rendition (`false`) and the live `LIVE` WSOLA engine (`true`).
    /// Sampled at note-on, so a sounding voice keeps the quality it was struck with.
    pub fn set_live(&mut self, live: bool) {
        self.live = live;
        self.pool.set_stretch(self.stretch && self.live);
    }

    /// Supply the prepared stretch rendition of the current break, keyed by the controls that produced it. `None`
    /// falls back to tape speed until the UI publishes one for the current controls.
    pub fn set_stretched(&mut self, stretched: Option<Arc<ChopperStretch>>) {
        self.stretched = stretched;
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.pool.set_amp_env(settings);
    }

    /// The rack's performance transpose, in semitones on top of the tone `TUNING`.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
        self.pool.set_transpose(semitones);
    }

    /// Play `midi` from a keyboard or MIDI key: slice `midi - SLICE_BASE`, ignored outside the slice table.
    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_voice(midi, velocity, false, Owner::Key);
    }

    /// Release `midi`: the newest keyboard voice holding it starts its release.
    pub fn note_off(&mut self, midi: u8) {
        self.pool.note_off(midi);
    }

    /// Silence everything, releasing each voice rather than cutting it: a stop fades the tails out.
    pub fn note_off_all(&mut self) {
        self.pool.note_off_all();
    }

    /// Cut every voice to silence immediately, for panic.
    pub fn panic(&mut self) {
        self.pool.panic();
    }

    /// How many voices are still sounding.
    pub fn sounding(&self) -> usize {
        self.pool.sounding()
    }

    /// Whether a keyboard key holds `midi`: a sequence note is not a keyboard key.
    pub fn is_held(&self, midi: u8) -> bool {
        self.pool.is_held(midi)
    }

    /// Every MIDI note a keyboard key is still holding — see [`ChopperMachine::is_held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.pool.held()
    }

    /// Strike `midi` for the sequence, taking a voice and returning its token. `None` for an out-of-range slice.
    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        let id = self.pool.next_note_id();
        self.start_voice(midi, velocity, accent, Owner::Seq(id))?;
        Some(id)
    }

    /// Release the sequence note `id`: its voice starts its release only if that token still holds it.
    pub fn release_note(&mut self, id: NoteId) {
        self.pool.release_note(id);
    }

    /// The slice `midi` names, or `None` when it falls outside `SLICE_BASE..SLICE_BASE + slice_count`.
    fn slice_for(&self, midi: u8) -> Option<Slice> {
        let index = i32::from(midi) - i32::from(SLICE_BASE);
        if index < 0 {
            return None;
        }
        let index = index as usize;
        (index < self.slice_count).then(|| self.slices[index])
    }

    /// Strike `midi` for `owner`, taking a voice for it, and return that voice's index.
    fn start_voice(
        &mut self,
        midi: u8,
        velocity: f32,
        accent: bool,
        owner: Owner,
    ) -> Option<usize> {
        let slice = self.slice_for(midi)?;
        let speed = self.speed;
        let live = self.stretch && self.live;
        let tape = || {
            let sample = Arc::clone(&self.sample);
            let region = Region {
                start: slice.start,
                end: slice.end,
                sustain: None,
            }
            .clamped(sample.len());
            (sample, region, NATIVE_HZ * tape_speed(self.bpm, speed))
        };
        // `SPEED`, `STRETCH` and the session tempo are sampled at note-on: the voice's ratio is fixed when it is
        // struck, and the MIDI note selects only the slice. In `HI-Q` the tempo and SPEED scale duration through the
        // prepared rendition while the voice's tuning/transpose shifts pitch; in `LIVE` the original break's slice is
        // stretched by the voice's WSOLA engine, whose tempo speed the pool keeps current so live tempo and SPEED
        // changes move the sounding slice.
        let (sample, region, hz) = if live {
            let sample = Arc::clone(&self.sample);
            let region = Region {
                start: slice.start,
                end: slice.end,
                sustain: None,
            }
            .clamped(sample.len());
            (sample, region, NATIVE_HZ)
        } else if self.stretch {
            let expected = rendered_len(
                self.sample.len(),
                self.bpm,
                speed,
                self.tuning_knob,
                self.transpose,
            );
            let usable = self.stretched.as_ref().filter(|stretched| {
                !stretched.sample.is_empty()
                    && stretched.matches(
                        speed,
                        self.bpm,
                        self.tuning_knob,
                        self.transpose,
                        self.sample_rate,
                    )
                    && stretched.sample.len() == expected
            });
            match usable {
                Some(stretched) => {
                    let scale = stretched.sample.len() as f32 / self.sample.len() as f32;
                    let region = Region {
                        start: slice.start * scale,
                        end: slice.end * scale,
                        sustain: None,
                    }
                    .clamped(stretched.sample.len());
                    (Arc::clone(&stretched.sample), region, NATIVE_HZ)
                }
                None => tape(),
            }
        } else {
            tape()
        };
        let index = self.pool.claim(midi, owner);

        let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
        let voice = self.pool.voice_mut(index);
        voice.set_sample(sample, NATIVE_HZ, region);
        // Set the voice's own live-stretch request and tempo speed before `note_at`, so the note-on sample cannot
        // race a service order; the pool re-states both for sounding voices each block.
        voice.set_stretch(live);
        voice.set_tempo_speed(tape_speed(self.bpm, speed));
        voice.note_at(hz, accent, velocity);
        Some(index)
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the rack to apply where it applies a strip's pan.
    pub fn pan(&self) -> f32 {
        self.pool.pan()
    }

    /// A fresh start or resume re-arms both LFO retriggers for the first delivered step.
    fn arm_lfos(&mut self) {
        self.pool.arm_lfos();
    }

    /// Advance the LFO retrigger schedule by one clock step, as the sampler does.
    fn step_lfos(&mut self) {
        self.pool.step_lfos();
    }

    /// Rebuild the cached slice table: `steps_per_bar()` equal sections over the marker span, the last ending exactly
    /// at the bar end. Never allocates.
    fn rebuild_slices(&mut self) {
        let len = self.sample.len();
        let max = len as f32;
        let rate = self.sample_rate.max(0.0);
        let start = (self.bar_start * rate).clamp(0.0, max);
        let end = (self.bar_end * rate).clamp(0.0, max);
        let n = self.grid.steps_per_bar().min(PATTERN_SLOTS);
        if len == 0 || !start.is_finite() || !end.is_finite() || end <= start {
            self.slice_count = 0;
            return;
        }
        let span = end - start;
        let mut boundaries = [0.0f32; PATTERN_SLOTS + 1];
        for (i, boundary) in boundaries.iter_mut().enumerate().take(n) {
            *boundary = start + span * i as f32 / n as f32;
        }
        boundaries[n] = end;
        for i in 0..n {
            self.slices[i] = Slice {
                start: boundaries[i],
                end: boundaries[i + 1],
            };
        }
        self.slice_count = n;
    }

    /// Render the next `out.len()` samples from the pool and both LFOs, allocating nothing.
    pub fn render(&mut self, out: &mut [f32]) {
        self.pool.render(out);
    }
}

impl PolySurface for ChopperMachine {
    fn step_lfos(&mut self) {
        ChopperMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        ChopperMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        ChopperMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        ChopperMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        ChopperMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        ChopperMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        ChopperMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        ChopperMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        self.pool.token_active(id)
    }
    fn render(&mut self, out: &mut [f32]) {
        ChopperMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        ChopperMachine::sounding(self)
    }
}

/// Clamp a bar marker in seconds into `0.0..=duration`, repairing non-finite values to zero.
fn clamp_marker(seconds: f32, duration: f32) -> f32 {
    if seconds.is_finite() {
        seconds.clamp(0.0, duration.max(0.0))
    } else {
        0.0
    }
}

fn speed_ratio(speed: u8) -> f32 {
    SPEED_RATIOS[usize::from(speed.min(2))]
}

/// The CHOPPER as the rack holds it: the 303's clock, the ten-voice machine, its polyphonic roll runner and the
/// MIDI-effect bridge.
pub struct Chopper {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer<ChopperMachine>,
    /// Present only to keep the `PolyPlayer` seam uniform with the sampler: `accepts_midi_fx()` is false for a
    /// chopper, so the renderer never arms this bridge — a chopper's notes are slice triggers, not pitches.
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Chopper {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(ChopperMachine::new(sample_rate)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    /// Swap the break and its bar markers, in seconds: the next note uses it and the slice table is rebuilt, while a
    /// sounding voice keeps the break and region it was struck with.
    pub fn set_break(&mut self, sample: Arc<[f32]>, bar_start: f32, bar_end: f32) {
        self.player.machine.set_break(sample, bar_start, bar_end);
    }

    /// Set the grid the break is divided by and re-slice.
    pub fn set_grid(&mut self, grid: Grid) {
        self.player.machine.set_grid(grid);
    }

    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], speed: u8) {
        self.player.machine.set_params(tone, lfos, speed);
    }

    /// Switch `HALF`/`DOUBLE` between tape repitch and pitch-preserving stretch; sampled at note-on.
    pub fn set_stretch(&mut self, on: bool) {
        self.player.machine.set_stretch(on);
    }

    /// Switch `STRETCH` between the prepared `HI-Q` rendition (`false`) and the live `LIVE` WSOLA engine (`true`);
    /// sampled at note-on.
    pub fn set_live(&mut self, live: bool) {
        self.player.machine.set_live(live);
    }

    /// Supply the prepared stretched rendition of the current break; `None` falls back to tape speed.
    pub fn set_stretched(&mut self, stretched: Option<Arc<ChopperStretch>>) {
        self.player.machine.set_stretched(stretched);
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

    /// Release a MIDI note started with [`Chopper::midi_note_on`].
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

    /// Every note a keyboard key is still holding — see [`ChopperMachine::held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.player.machine.held()
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the mixer's pan stage.
    pub fn pan(&self) -> f32 {
        self.player.machine.pan()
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

    /// Swap the playing pattern and re-slice on its grid, so the slice table follows the bar the pattern is on.
    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.set_grid(pattern.grid);
        self.sequencer.set_pattern(pattern);
    }

    /// Swap the playing pattern at the next bar line and re-slice on its grid now, so the slice table never disagrees
    /// with the grid of the pattern the machine holds.
    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        self.set_grid(pattern.grid);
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

    /// Stop the transport: every voice releases, so a long slice is cut where the stop says.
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

    /// Stop the clock and keep the step, so [`Chopper::resume`] carries on from it.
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

    #[test]
    fn chopper_voices_build_no_spectral_engine() {
        assert_eq!(
            ChopperMachine::new(48_000.0).hi_q_engine_count(),
            0,
            "CHOPPER's offline HI-Q needs no spectral workspace in its voices"
        );
    }
}
