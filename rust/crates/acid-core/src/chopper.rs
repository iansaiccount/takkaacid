//! The CHOPPER: one break cut into a slice per grid step and played through the sampler's ten-voice pool.
//!
//! It is the polyphonic counterpart of the RE-PLAYER: the same [`Voice`], [`Tone`], [`AmpEnvSettings`], two [`Lfo`]s and
//! `FxBridge` seam, with the zone map replaced by a slice table derived from the bar markers and the grid, and pitch
//! tracking replaced by a `SPEED` multiplier. Slice `i` is MIDI `SLICE_BASE + i`, where `SLICE_BASE` is C2 (36), and a
//! note plays only its own section of the break at `SPEED`'s playback rate — the MIDI note never changes pitch.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::lfo::{Dest, Lfo, RETRIGGER_OFF, Setting, clamp_retrigger};
use crate::midi_fx::{self, Token};
use crate::pattern::{Grid, PATTERN_SLOTS, Pattern};
use crate::sampler::{
    COUNTDOWN_ARMED, FxBridge, LFOS, NoteId, Owner, PATTERN_TOKEN_BASE, PolyFxPerformer,
    PolyPatternFx, PolyPlayer, PolySurface, Region, Tone, VOICES, lfo2_rate_offset, modulation,
};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::{Voice, velocity_to_gain};

/// The MIDI note that triggers slice 0 (C2). Slice `i` is MIDI `SLICE_BASE + i`.
pub const SLICE_BASE: u8 = 36;

/// The frequency a break plays at its native rate with no `TUNING` or `TRANS`; the voice's playback ratio is
/// `NATIVE_HZ * speed / NATIVE_HZ = speed`.
const NATIVE_HZ: f32 = 440.0;

/// The playback rate of each `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
const SPEED_RATIOS: [f32; 3] = [0.5, 1.0, 2.0];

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
    voices: [Voice; VOICES],
    /// The MIDI note each voice is playing, so a `note_off` finds its voice and a repeat takes it back.
    notes: [Option<u8>; VOICES],
    /// Why each voice sounds: a keyboard key, or a sequence note's token.
    owners: [Option<Owner>; VOICES],
    next_note_id: NoteId,
    /// When each voice was struck: a full pool takes the lowest level, and the oldest when the levels tie.
    ages: [u64; VOICES],
    next_age: u64,
    tone: Tone,
    /// The `SPEED` detent: `0 = HALF`, `1 = NORM`, `2 = DOUBLE`.
    speed: u8,
    lfos: [Lfo; LFOS],
    settings_lfos: [Setting; LFOS],
    /// Steps left until each LFO's next phase reset; [`COUNTDOWN_ARMED`] arms the next delivered step.
    retrigger_countdown: [u8; LFOS],
    /// The rack's performance transpose, in semitones, on top of the TUNING knob.
    transpose: i32,
    amp_env: AmpEnvSettings,
    /// True once a caller supplied the envelope explicitly; until then the amp decay stays tied to the tone `DECAY`.
    amp_env_explicit: bool,
}

impl ChopperMachine {
    pub fn new(sample_rate: f32) -> Self {
        let mut machine = Self {
            sample: Arc::from(Vec::new()),
            sample_rate,
            bar_start: 0.0,
            bar_end: 0.0,
            grid: Grid::default(),
            slices: [Slice::EMPTY; PATTERN_SLOTS],
            slice_count: 0,
            voices: std::array::from_fn(|_| {
                Voice::sample(
                    sample_rate,
                    Arc::from(Vec::new()),
                    NATIVE_HZ,
                    Region::whole(0),
                )
            }),
            notes: [None; VOICES],
            owners: [None; VOICES],
            next_note_id: 0,
            ages: [0; VOICES],
            next_age: 0,
            tone: Tone::LAUNCH,
            speed: 1,
            lfos: std::array::from_fn(|_| Lfo::new(sample_rate)),
            settings_lfos: [Setting::default(); LFOS],
            retrigger_countdown: [COUNTDOWN_ARMED; LFOS],
            transpose: 0,
            amp_env: AmpEnvSettings::sampler_launch(),
            amp_env_explicit: false,
        };
        machine.apply_settings();
        machine
    }

    /// Swap the break and its bar markers, in seconds, and re-slice. Sounding voices keep the break and region they
    /// were struck with. The markers are clamped to the break's duration; an empty or reversed span yields no slices.
    pub fn set_break(&mut self, sample: Arc<[f32]>, bar_start: f32, bar_end: f32) {
        self.sample = sample;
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

    /// The six tone knobs, both LFO settings and the `SPEED` detent (`0 = HALF`, `1 = NORM`, `2 = DOUBLE`).
    pub fn set_params(&mut self, tone: Tone, mut lfos: [Setting; LFOS], speed: u8) {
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
        self.speed = speed.min(2);
        self.apply_settings();
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        if self.amp_env_explicit && self.amp_env == settings {
            return;
        }
        self.amp_env = settings;
        self.amp_env_explicit = true;
        for voice in &mut self.voices {
            voice.set_amp_env(settings);
        }
    }

    /// The rack's performance transpose, in semitones on top of the tone `TUNING`.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
        self.apply_settings();
    }

    /// Play `midi` from a keyboard or MIDI key: slice `midi - SLICE_BASE`, ignored outside the slice table.
    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_voice(midi, velocity, false, Owner::Key);
    }

    /// Release `midi`: the newest keyboard voice holding it starts its release.
    pub fn note_off(&mut self, midi: u8) {
        if let Some(index) = self.newest_key_playing(midi) {
            self.voices[index].note_off();
            self.notes[index] = None;
            self.owners[index] = None;
        }
    }

    /// Silence everything, releasing each voice rather than cutting it: a stop fades the tails out.
    pub fn note_off_all(&mut self) {
        for ((voice, note), owner) in self
            .voices
            .iter_mut()
            .zip(self.notes.iter_mut())
            .zip(self.owners.iter_mut())
        {
            voice.note_off();
            *note = None;
            *owner = None;
        }
    }

    /// Cut every voice to silence immediately, for panic.
    pub fn panic(&mut self) {
        for ((voice, note), owner) in self
            .voices
            .iter_mut()
            .zip(self.notes.iter_mut())
            .zip(self.owners.iter_mut())
        {
            voice.panic();
            *note = None;
            *owner = None;
        }
    }

    /// How many voices are still sounding.
    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }

    /// Whether a keyboard key holds `midi`: a sequence note is not a keyboard key.
    pub fn is_held(&self, midi: u8) -> bool {
        self.voices
            .iter()
            .zip(self.notes.iter())
            .zip(self.owners.iter())
            .any(|((voice, note), owner)| {
                *note == Some(midi) && matches!(owner, Some(Owner::Key)) && voice.is_active()
            })
    }

    /// Every MIDI note a keyboard key is still holding — see [`ChopperMachine::is_held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.owners
            .iter()
            .zip(self.notes.iter())
            .filter_map(|(owner, note)| match (owner, note) {
                (Some(Owner::Key), Some(midi)) => Some(*midi),
                _ => None,
            })
    }

    /// Strike `midi` for the sequence, taking a voice and returning its token. `None` for an out-of-range slice.
    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        self.next_note_id = self.next_note_id.wrapping_add(1);
        let id = self.next_note_id;
        self.start_voice(midi, velocity, accent, Owner::Seq(id))?;
        Some(id)
    }

    /// Release the sequence note `id`: its voice starts its release only if that token still holds it.
    pub fn release_note(&mut self, id: NoteId) {
        if let Some(index) = self.token_voice(id) {
            self.voices[index].note_off();
            self.notes[index] = None;
            self.owners[index] = None;
        }
    }

    /// Whether sequence token `id` still sounds in a voice of its own.
    fn token_active(&self, id: NoteId) -> bool {
        self.token_voice(id).is_some()
    }

    /// The voice holding sequence token `id`, if it is still active.
    fn token_voice(&self, id: NoteId) -> Option<usize> {
        (0..VOICES).find(|index| {
            self.owners[*index] == Some(Owner::Seq(id)) && self.voices[*index].is_active()
        })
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
        let sample = Arc::clone(&self.sample);
        let region = Region {
            start: slice.start,
            end: slice.end,
            sustain: None,
        }
        .clamped(sample.len());
        let index = match owner {
            Owner::Key => self.take_key_voice(midi),
            Owner::Seq(_) => self.take_sequence_voice(),
        };
        self.next_age += 1;
        let age = self.next_age;
        self.ages[index] = age;
        self.notes[index] = Some(midi);
        self.owners[index] = Some(owner);

        // `SPEED` is sampled at note-on: the voice's ratio is speed * the tuning transpose, and the MIDI note selects
        // only the slice.
        let hz = NATIVE_HZ * speed_ratio(self.speed);
        let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
        let voice = &mut self.voices[index];
        voice.set_sample(sample, NATIVE_HZ, region);
        voice.note_at(hz, accent, velocity);
        Some(index)
    }

    /// Choose the voice a keyboard note takes: a free one, the newest keyboard voice already playing that note, the
    /// quietest, then the oldest.
    fn take_key_voice(&self, midi: u8) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        if let Some(index) = self.newest_key_playing(midi) {
            return index;
        }
        self.quietest_or_oldest()
    }

    /// Choose the voice a sequence strike takes: a free one, the quietest, then the oldest.
    fn take_sequence_voice(&self) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        self.quietest_or_oldest()
    }

    /// The first idle voice in the pool.
    fn free_voice(&self) -> Option<usize> {
        self.voices.iter().position(|voice| !voice.is_active())
    }

    /// The quietest voice, the oldest when levels tie.
    fn quietest_or_oldest(&self) -> usize {
        let mut chosen = 0;
        for index in 1..VOICES {
            let quieter = self.voices[index].level() < self.voices[chosen].level();
            let tied_and_older = self.voices[index].level() == self.voices[chosen].level()
                && self.ages[index] < self.ages[chosen];
            if quieter || tied_and_older {
                chosen = index;
            }
        }
        chosen
    }

    /// The newest keyboard voice holding `midi`.
    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..VOICES)
            .filter(|index| {
                self.notes[*index] == Some(midi)
                    && matches!(self.owners[*index], Some(Owner::Key))
                    && self.voices[*index].is_active()
            })
            .max_by_key(|index| self.ages[*index])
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

    fn apply_settings(&mut self) {
        if !self.amp_env_explicit {
            self.amp_env.decay = self.tone.decay.clamp(0.0, 1.0);
        }
        let amp_env = self.amp_env;
        for voice in &mut self.voices {
            let semitones =
                crate::param::tuning_semitones(self.tone.tuning) + self.transpose as f32;
            voice.set_tuning_semitones(semitones);
            voice.set_cutoff_knob(self.tone.cutoff);
            voice.set_resonance_knob(self.tone.resonance);
            voice.set_env_mod_knob(self.tone.env_mod);
            voice.set_filter_decay_knob(self.tone.decay);
            voice.set_amp_env(amp_env);
            voice.set_accent_knob(self.tone.accent);
        }
        for (lfo, setting) in self.lfos.iter_mut().zip(self.settings_lfos) {
            setting.apply_to(lfo);
        }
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
        out.fill(0.0);
        for slot in out.iter_mut() {
            let lfo1_value = self.lfos[0].tick();
            let lfo2_offset = lfo2_rate_offset(&self.lfos[0], lfo1_value);
            let lfo2_value = self.lfos[1].tick_with_rate_offset(lfo2_offset);
            let modulation = modulation(&self.lfos, [lfo1_value, lfo2_value]);
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if !voice.is_active() {
                    continue;
                }
                voice.set_pitch_mod(modulation.pitch);
                voice.set_cutoff_mod_octaves(modulation.cutoff);
                voice.set_resonance_mod(modulation.resonance);
                voice.set_env_mod_mod(modulation.env_mod);
                voice.set_decay_mod(modulation.decay);
                sum += voice.tick();
            }
            *slot = sum * (1.0 + modulation.amp);
        }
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
        ChopperMachine::token_active(self, id)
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
