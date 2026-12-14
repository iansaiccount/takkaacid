//! The sampler: ten voices over a patch's zones, each a 303 with a recording in place of its oscillator.
//!
//! The machine is the drum machine's shape and the 303's sound. [`Sequencer`] is the same clock the other two machines run
//! on, so a sampler bar and a 303 bar started on the same frame are the same bar; the pool is ten [`Voice`]s, each with the
//! tone section this crate already had and a sample for a source; and the two [`Lfo`]s are the machine's, not a voice's, so
//! a chord is modulated by one phase the way a rack is.
//!
//! What is new here is *allocation*: a drum machine has one voice per drum, while a sampler has ten voices and no idea which
//! note is coming, so a note takes a voice — a free one, the one already playing it, the quietest, or the oldest — and a
//! released voice returns to the pool once its release has run out.

use std::sync::Arc;

use crate::lfo::{Dest, Lfo, Setting};
use crate::pattern::Pattern;
use crate::pitch::{midi_to_hz, step_midi};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::{Voice, velocity_to_gain};

/// Voices in the pool. Ten is what a player's two hands plus a sequence need, and one block of ten 303s is cheap: a voice
/// that is idle costs one branch.
pub const VOICES: usize = 10;

/// LFOs on the machine. Two: one is usually enough, and a third would be a second page on a face that has one row.
pub const LFOS: usize = 2;

/// A zone's sustain loop: the span a held note wraps inside, in sample indices into the zone's file. It is independent
/// of the playback region and may lie anywhere in the file, including past the playback end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub start: f32,
    pub end: f32,
}

/// The part of a zone's file the voice plays: the start and end of the trimmed playback region, and an optional sustain
/// loop anywhere in the file. Sample indices into the zone's file, resolved at compile time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub start: f32,
    pub end: f32,
    pub sustain: Option<Loop>,
}

impl Region {
    /// The whole file, one-shot: what a factory zone and a v16 document both mean.
    pub fn whole(len: usize) -> Self {
        Self {
            start: 0.0,
            end: len as f32,
            sustain: None,
        }
    }

    /// The region's length in samples.
    pub fn span(&self) -> f32 {
        (self.end - self.start).max(0.0)
    }

    /// The one place every region invariant is decided: `0 <= start < end <= len`, and when a sustain loop is present
    /// `0 <= sustain.start < sustain.end <= len` — the loop is independent of the playback start and end and may start at
    /// the playback end and run to the end of the file. Load, import and the card all go through it, so a hand-edited
    /// document or a drag can never hand the voice a region it would read backwards.
    pub fn clamped(self, len: usize) -> Self {
        let max = len as f32;
        if len == 0 {
            return Self::whole(0);
        }
        let mut start = if self.start.is_finite() {
            self.start
        } else {
            0.0
        };
        let mut end = if self.end.is_finite() { self.end } else { max };
        start = start.clamp(0.0, max);
        end = end.clamp(0.0, max);
        if start > end {
            std::mem::swap(&mut start, &mut end);
        }
        if start == end {
            return Self::whole(len);
        }
        let sustain = self.sustain.and_then(|sustain| {
            if !sustain.start.is_finite() || !sustain.end.is_finite() {
                return None;
            }
            let mut loop_start = sustain.start.clamp(0.0, max);
            let mut loop_end = sustain.end.clamp(0.0, max);
            if loop_start > loop_end {
                std::mem::swap(&mut loop_start, &mut loop_end);
            }
            (loop_start < loop_end).then_some(Loop {
                start: loop_start,
                end: loop_end,
            })
        });
        Self {
            start,
            end,
            sustain,
        }
    }
}

/// One key range of a patch: a recording, the note it was recorded at, and the keys that reach for it.
#[derive(Clone, Debug)]
pub struct Zone {
    /// The file, mono, at the engine's rate — already decoded and resampled, because decoding on the audio path is the one
    /// thing this machine must never do.
    pub sample: Arc<[f32]>,
    /// The frequency the recording was made at. A note at this pitch plays the file at its own speed.
    pub root_hz: f32,
    /// The lowest and highest MIDI note that reaches this zone, inclusive.
    pub key_low: u8,
    pub key_high: u8,
    /// This zone's level in the patch, `0.0..=1.0`: the balance between a choir and a string bed under one hand.
    pub level: f32,
    /// The part of the file this zone plays, and the loop it sustains into.
    pub region: Region,
}

impl Zone {
    /// Whether a key reaches this zone.
    pub fn covers(&self, midi: u8) -> bool {
        midi >= self.key_low && midi <= self.key_high
    }

    /// Whether a held note wraps inside the region's sustain loop. Derived from the region, so the two cannot disagree.
    pub fn looped(&self) -> bool {
        self.region.sustain.is_some()
    }
}

/// The six tone knobs of the machine, in knob domain — the same six the 303's face has, minus its waveform.
///
/// Named fields rather than an array because the sampler's face draws a seven-entry catalogue including `ZONE`, which is not
/// a tone at all; a positional array here would be a second hand-kept list agreeing with that catalogue by luck.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tone {
    pub tuning: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub env_mod: f32,
    pub decay: f32,
    pub accent: f32,
}

impl Tone {
    /// The six knobs a sampler arrives on: the 303's own launch patch.
    ///
    /// The tone here *is* the 303's tone — one filter, one envelope, one accent — so a sampler that opened on a different
    /// filter would be a second sound rather than the same one with a recording in it. The four numbers live in `voice` and
    /// `engine` beside the knobs they are, and this is the one place they are gathered into a sampler's launch.
    pub const LAUNCH: Tone = Tone {
        tuning: crate::engine::DEFAULT_TUNING_KNOB,
        cutoff: crate::voice::DEFAULT_CUTOFF_KNOB,
        resonance: crate::voice::DEFAULT_RESONANCE_KNOB,
        env_mod: crate::voice::DEFAULT_ENV_MOD_KNOB,
        decay: crate::voice::DEFAULT_DECAY_KNOB,
        accent: crate::voice::DEFAULT_ACCENT_KNOB,
    };
}

/// A patch: a name, the zones of its map, and the tone it launches with.
#[derive(Clone, Debug)]
pub struct Patch {
    /// The word a document stores and the card prints. Owned because a patch the player brought in has a name that
    /// exists only at runtime — the sixteen factory names are literals that arrive here as `String`s.
    pub name: String,
    pub zones: Vec<Zone>,
    /// What choosing this patch does to the six tone knobs. A patch is a sound, not only a sample set.
    pub launch: Tone,
}

impl Patch {
    /// The zone a key reaches, if any.
    ///
    /// A gap in a hand-built map is not the machine's business: what a key no range covers plays is the `ZONE` knob's zone,
    /// which `SamplerMachine::strike` asks for when this answers `None`. A neighbour's file would make a mistake in the map
    /// sound like a feature, and the factory patches cover the keyboard end to end, so the question does not arise for them.
    pub fn zone_for(&self, midi: u8) -> Option<&Zone> {
        self.zones.iter().find(|zone| zone.covers(midi))
    }
}

/// The key ranges a set of roots lays out, one per root, in the order the roots were given.
///
/// A patch the player brought in has no hand-set ranges: its roots are the only input, and the map follows from them.
/// The boundary between two neighbours sits at the midpoint **in pitch** — the geometric mean of the two frequencies,
/// which between 32 Hz and 261 Hz is 92 Hz and not the 146 Hz an arithmetic midpoint would give — so a zone reaches
/// exactly as far as its ratio to each neighbour says it should. The lowest zone starts at key 0 and the highest ends at
/// 127, which is what makes "no gap" a property of the arithmetic rather than a rule to remember.
///
/// Two zones rooted on the same note share one range: a repeated root cannot split the map, so [`Patch::zone_for`] gives
/// those keys to the first and the later duplicate is reachable only with the `ZONE` knob.
pub fn lay_out(roots_hz: &[f32]) -> Vec<(u8, u8)> {
    let none = vec![None; roots_hz.len()];
    lay_out_with_overrides(roots_hz, &none)
}

/// The pitch slot of each root in `roots_hz`, in document order: roots that round to the same note share one slot, and
/// the slots themselves are numbered in increasing pitch.
///
/// The same grouping [`lay_out`] uses, exposed so a range edit can find the slot a zone belongs to and its neighbour's
/// slot without a second copy of the arithmetic.
pub fn pitch_slots(roots_hz: &[f32]) -> Vec<usize> {
    let distinct = distinct_pitches(roots_hz);
    roots_hz
        .iter()
        .map(|root| {
            distinct
                .iter()
                .position(|other| note_of(*other) == note_of(*root))
                .expect("every root is one of the distinct pitches")
        })
        .collect()
}

/// The key ranges a set of roots lays out, one per root, with an optional `key_high` split override per zone (`None` is
/// the auto map).
///
/// [`lay_out`] is the all-`None` case: a boundary between two pitch slots sits at the midpoint in pitch, the lowest slot
/// starts at key 0 and the highest ends at key 127. An override moves one slot's upper boundary, clamped so every slot
/// keeps at least one key and the map remains a partition of `0..=127`. Zones sharing a root share one slot and one
/// range; the first `Some` override among that slot's zones in document order wins, and an override on the highest slot is
/// ignored because the top of the keyboard is fixed.
pub fn lay_out_with_overrides(roots_hz: &[f32], key_high: &[Option<u8>]) -> Vec<(u8, u8)> {
    const LOW: u8 = 0;
    const HIGH: u8 = 127;
    if roots_hz.is_empty() {
        return Vec::new();
    }
    let distinct = distinct_pitches(roots_hz);
    let slots = pitch_slots(roots_hz);
    let count = distinct.len();
    // The first Some in document order within each pitch slot; the slot owns the override, not the zone.
    let mut overrides: Vec<Option<u8>> = vec![None; count];
    for (index, slot) in slots.iter().enumerate() {
        if overrides[*slot].is_none()
            && let Some(Some(key)) = key_high.get(index)
        {
            overrides[*slot] = Some(*key);
        }
    }
    let mut slot_ranges: Vec<(u8, u8)> = Vec::with_capacity(count);
    let mut previous_high: i32 = -1;
    for slot in 0..count {
        let remaining = (count - 1 - slot) as i32;
        let low = if slot == 0 {
            LOW
        } else {
            (previous_high + 1) as u8
        };
        let high = if slot + 1 == count {
            HIGH
        } else {
            let auto = boundary_of(distinct[slot], distinct[slot + 1]);
            let wanted = i32::from(overrides[slot].unwrap_or(auto));
            let minimum = previous_high + 1;
            let maximum = i32::from(HIGH) - remaining;
            wanted.clamp(minimum, maximum) as u8
        };
        slot_ranges.push((low, high));
        previous_high = i32::from(high);
    }
    slots.iter().map(|slot| slot_ranges[*slot]).collect()
}

/// The note a frequency sits nearest, which is also the clamping the map needs at both ends of the keyboard.
fn note_of(hz: f32) -> u8 {
    crate::pitch::hz_to_midi(hz).round().clamp(0.0, 127.0) as u8
}

/// The last key of the lower of two zones: the midpoint in pitch, floored, so the cut between two keys sits within half a
/// semitone of it. Clamped below 127 because a boundary at the top would leave the upper zone no keys.
fn boundary_of(low_hz: f32, high_hz: f32) -> u8 {
    let middle = (low_hz * high_hz).sqrt();
    (crate::pitch::hz_to_midi(middle).floor() as i32).clamp(0, 126) as u8
}

/// Every distinct pitch in order, by frequency rather than by the note it rounds to: the boundary is a midpoint in pitch,
/// so rounding the roots first would move it. Two roots that round to the same note are one pitch here.
fn distinct_pitches(roots_hz: &[f32]) -> Vec<f32> {
    let mut distinct: Vec<f32> = roots_hz.to_vec();
    distinct.sort_by(f32::total_cmp);
    distinct.dedup_by(|a, b| note_of(*a) == note_of(*b));
    distinct
}

/// What the machine is told at every block, and re-states into its voices and LFOs.
#[derive(Clone, Debug)]
struct Settings {
    tone: Tone,
    lfos: [Setting; LFOS],
    /// The `ZONE` knob: which zone a key outside the map falls back to.
    zone: u8,
}

/// Ten voices, the patch they play, and the two LFOs over them. The pool and the sound, without a clock.
pub struct SamplerMachine {
    patch: Arc<Patch>,
    voices: [Voice; VOICES],
    /// The MIDI note each voice is playing, so a `note_off` finds its voice and a repeat takes it back.
    notes: [Option<u8>; VOICES],
    /// When each voice was struck: a full pool takes the lowest level, and the oldest when the levels tie.
    ages: [u64; VOICES],
    next_age: u64,
    lfos: [Lfo; LFOS],
    /// The rack's performance transpose, in semitones, on top of the TUNING knob. Not part of the patch, never saved.
    transpose: i32,
    settings: Settings,
    /// The note the sequence struck, if any — the one `Performer::release` closes, so a stop does not cut the player's keys.
    sequence_note: Option<u8>,
    /// Whether the step just played asked to slide into the next, exactly as the 303's voice remembers it.
    prev_slide: bool,
}

impl SamplerMachine {
    pub fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        let settings = Settings {
            tone: patch.launch,
            lfos: [Setting::default(); LFOS],
            zone: 0,
        };
        // A voice is born pointed at silence: `note_on` re-points it at its zone's file before anything is heard, so the
        // pool is allocated once, here, and never again.
        let empty: Arc<[f32]> = Arc::from(Vec::new());
        let mut machine = Self {
            patch,
            voices: std::array::from_fn(|_| {
                Voice::sample(sample_rate, Arc::clone(&empty), 440.0, Region::whole(0))
            }),
            notes: [None; VOICES],
            ages: [0; VOICES],
            next_age: 0,
            lfos: std::array::from_fn(|_| Lfo::new(sample_rate)),
            transpose: 0,
            settings,
            sequence_note: None,
            prev_slide: false,
        };
        machine.apply_settings();
        machine
    }

    /// Swap the patch: what a note will play. Notes already sounding keep the file they were struck with — the `Arc` in the
    /// voice is what keeps a swapped-out patch alive for the block that is still playing it.
    pub fn set_patch(&mut self, patch: Arc<Patch>) {
        self.patch = patch;
        // The ZONE knob cannot name a zone the new patch does not have.
        self.settings.zone = self.clamp_zone(self.settings.zone);
    }

    /// What every voice and both LFOs are told: the six tone knobs, the two LFOs' routing, and the `ZONE` knob.
    ///
    /// Re-stated every block, like the drum machine's kit, so a dial turn is heard at once and nothing is retriggered.
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        self.settings.tone = tone;
        self.settings.lfos = lfos;
        self.settings.zone = self.clamp_zone(zone);
        self.apply_settings();
    }

    fn apply_settings(&mut self) {
        let Tone {
            tuning,
            cutoff,
            resonance,
            env_mod,
            decay,
            accent,
        } = self.settings.tone;
        for voice in &mut self.voices {
            // The rack's transpose is on top of the TUNING knob, so both land in one place: the voice's own tuning.
            let semitones = crate::param::tuning_semitones(tuning) + self.transpose as f32;
            voice.set_tuning_semitones(semitones);
            voice.set_cutoff_knob(cutoff);
            voice.set_resonance_knob(resonance);
            voice.set_env_mod_knob(env_mod);
            voice.set_decay_knob(decay);
            voice.set_accent_knob(accent);
        }
        for (lfo, setting) in self.lfos.iter_mut().zip(self.settings.lfos) {
            setting.apply_to(lfo);
        }
    }

    fn clamp_zone(&self, zone: u8) -> u8 {
        let last = self
            .patch
            .zones
            .len()
            .saturating_sub(1)
            .min(usize::from(u8::MAX)) as u8;
        zone.min(last)
    }

    /// Play `midi` at `velocity` in `0.0..=1.0`. A key the map does not reach plays the `ZONE` knob's zone.
    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.strike(midi, velocity, false);
    }

    /// Release `midi`: its voice starts its release and leaves the pool when the tail has run out.
    pub fn note_off(&mut self, midi: u8) {
        // The newest voice playing that note is the one a key was holding; an older one was stolen from the same key.
        if let Some(index) = self.newest_playing(midi) {
            self.voices[index].note_off();
            self.notes[index] = None;
        }
    }

    /// Silence everything, releasing each voice rather than cutting it: a stop fades the tails out.
    pub fn note_off_all(&mut self) {
        for (voice, note) in self.voices.iter_mut().zip(self.notes.iter_mut()) {
            voice.note_off();
            *note = None;
        }
        self.sequence_note = None;
    }

    /// How many voices are still sounding — what a face shows and what a test can see the pool by.
    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }

    /// Whether `midi` is sounding: a voice holds it, and has not yet run its release out.
    pub fn is_held(&self, midi: u8) -> bool {
        self.voices
            .iter()
            .zip(self.notes.iter())
            .any(|(voice, note)| *note == Some(midi) && voice.is_active())
    }

    /// Strike `midi`, taking a voice for it, and return that voice's index.
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<usize> {
        // A key the map does not reach plays the `ZONE` knob's zone: a patch whose ranges leave a hole is not silent there, it
        // plays the sample a hand chose. What the voice needs is copied out first, so the borrow of the patch ends before the
        // pool does its own bookkeeping.
        let (sample, root_hz, region, level) = {
            let zone = self
                .patch
                .zone_for(midi)
                .or_else(|| self.patch.zones.get(usize::from(self.settings.zone)))?;
            (
                Arc::clone(&zone.sample),
                zone.root_hz,
                zone.region,
                zone.level,
            )
        };
        let index = self.take_voice(midi);
        self.next_age += 1;
        let age = self.next_age;
        self.ages[index] = age;
        self.notes[index] = Some(midi);

        let hz = midi_to_hz(f32::from(midi));
        let level = level.clamp(0.0, 1.0);
        // The zone's own level and the note's velocity are the same gain as far as the voice is concerned, and the voice
        // speaks velocity in whole MIDI steps — so they are multiplied here rather than kept as a second field.
        let velocity = (velocity.clamp(0.0, 1.0) * level * 127.0).round() as u8;
        let voice = &mut self.voices[index];
        voice.set_sample(sample, root_hz, region);
        voice.note_at(hz, accent, velocity);
        Some(index)
    }

    /// Choose the voice a note takes: a free one, the one already playing that note, the quietest, then the oldest.
    fn take_voice(&self, midi: u8) -> usize {
        if let Some(index) = self.voices.iter().position(|voice| !voice.is_active()) {
            return index;
        }
        if let Some(index) = self.newest_playing(midi) {
            return index;
        }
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

    /// The newest voice playing `midi`.
    fn newest_playing(&self, midi: u8) -> Option<usize> {
        (0..VOICES)
            .filter(|index| self.notes[*index] == Some(midi))
            .max_by_key(|index| self.ages[*index])
    }

    /// The `PITCH` and `CUTOFF` destinations, per sample, in each voice's own unit.
    fn modulation(&self, values: [f32; 2]) -> (f32, f32, f32) {
        let mut pitch_semitones = 0.0;
        let mut cutoff_octaves = 0.0;
        let mut amp = 0.0;
        for (lfo, value) in self.lfos.iter().zip(values) {
            let depth = value * lfo.amount();
            // Written out in full: a new destination must fail to compile here rather than silently do nothing.
            match lfo.dest() {
                Dest::Pitch => pitch_semitones += depth,
                Dest::Cutoff => cutoff_octaves += depth,
                Dest::Amp => amp += depth,
                // The mixer's, not the machine's: `render_slot`'s pan stage is where this lands.
                Dest::Pan => {}
            }
        }
        (2f32.powf(pitch_semitones / 12.0), cutoff_octaves, amp)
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

    /// Every MIDI note a voice is still holding — the set a reader compares a keyboard against, so a key let go releases
    /// exactly its own note and nothing else.
    ///
    /// A released note is not here: `note_off` clears the slot when the release starts, so this is "holding", not "sounding".
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.notes.iter().flatten().copied()
    }
}

impl Performer for SamplerMachine {
    /// A step is a note on this machine: a rest closes the sequence's note, a slide glides the one already sounding, and
    /// anything else strikes a fresh voice. The player's own keys are untouched — the machine is polyphonic, and a step is
    /// only one of the things playing it.
    fn step(&mut self, at: usize, pattern: &Pattern) {
        let step = &pattern.steps[at];
        if !step.on || !step.audible() {
            if let Some(note) = self.sequence_note.take() {
                self.note_off(note);
            }
            // A rest cannot glide out of anything, and a rest keeps its flags, so a slide on one is not passed on.
            self.prev_slide = false;
            return;
        }
        let midi = step_midi(step.pitch, step.octave_offset).clamp(0, 127) as u8;

        if self.prev_slide
            && let Some(note) = self.sequence_note
        {
            // SLIDE: the same voice, retuned without retriggering — the tape bends rather than restarts.
            if let Some(index) = self.newest_playing(note) {
                self.notes[index] = Some(midi);
                self.voices[index].glide_to(midi_to_hz(f32::from(midi)));
                self.sequence_note = Some(midi);
                self.prev_slide = step.slide;
                return;
            }
        }

        // A new note: the sequence's own previous note ends first, so a line is monophonic even on a polyphonic machine.
        if let Some(note) = self.sequence_note.take() {
            self.note_off(note);
        }
        let velocity = velocity_to_gain(step.velocity);
        self.strike(midi, velocity, step.accent);
        self.sequence_note = Some(midi);
        self.prev_slide = step.slide;
    }

    /// The sequence's note ends. The player's held keys are not the clock's to close.
    fn release(&mut self) {
        if let Some(note) = self.sequence_note.take() {
            self.note_off(note);
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        for slot in out.iter_mut() {
            let mut values = [0.0f32; LFOS];
            for (slot, lfo) in values.iter_mut().zip(self.lfos.iter_mut()) {
                *slot = lfo.tick();
            }
            let (pitch, cutoff, amp) = self.modulation(values);
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if !voice.is_active() {
                    continue;
                }
                // Pitch and cutoff are the voice's, so they are set on every voice before its sample is rendered. An LFO no
                // voice is routed at leaves both at their rest value, which is a bit-exact no-op.
                voice.set_pitch_mod(pitch);
                voice.set_cutoff_mod_octaves(cutoff);
                sum += voice.tick();
            }
            // `Amp` swings around unity, so a tremolo at full depth dips to half rather than cutting the note.
            *slot = sum * (1.0 + amp);
        }
    }

    /// A start strikes its first note: the slide history belongs to the run, so the last step of the run before cannot
    /// retune it with the gate still shut.
    fn arm(&mut self) {
        self.prev_slide = false;
    }
}

/// The sampler as the rack holds it: the 303's clock, and the pool under it.
pub struct Sampler {
    sequencer: Sequencer,
    machine: SamplerMachine,
}

impl Sampler {
    pub fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        Self {
            sequencer: Sequencer::new(sample_rate),
            machine: SamplerMachine::new(sample_rate, patch),
        }
    }

    /// Swap the patch this machine plays: every note after this one uses it, and notes already sounding keep theirs.
    pub fn set_patch(&mut self, patch: Arc<Patch>) {
        self.machine.set_patch(patch);
    }

    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        self.machine.set_params(tone, lfos, zone);
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.machine.note_on(midi, velocity);
    }

    pub fn note_off(&mut self, midi: u8) {
        self.machine.note_off(midi);
    }

    pub fn note_off_all(&mut self) {
        self.machine.note_off_all();
    }

    pub fn sounding(&self) -> usize {
        self.machine.sounding()
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.machine.is_held(midi)
    }

    /// Every note a voice is still holding — see [`SamplerMachine::held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.machine.held()
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the mixer's pan stage.
    pub fn pan(&self) -> f32 {
        self.machine.pan()
    }

    /// Fill `out` with the next block.
    pub fn render(&mut self, out: &mut [f32]) {
        // The clock and the voices are two fields of one machine; `Sequencer::render` needs both at once.
        let Self { sequencer, machine } = self;
        sequencer.render(machine, out);
    }

    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern(pattern);
    }

    /// TEMPO, in BPM; the clock clamps it to the panel's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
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
        self.sequencer.start();
    }

    pub fn start_at(&mut self, step: usize) {
        self.sequencer.start_at(step);
    }

    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.sequencer.start_later(step, silence);
    }

    /// Stop the transport: every voice releases, so a long sample is cut where the stop says.
    pub fn stop(&mut self) {
        self.machine.note_off_all();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Stop the clock and keep the step, so [`Sampler::resume`] carries on from it.
    pub fn pause(&mut self) {
        self.machine.note_off_all();
        self.sequencer.stop();
    }

    pub fn resume(&mut self) {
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
        self.machine.transpose = semitones.clamp(-12, 12);
        self.machine.apply_settings();
    }
}
