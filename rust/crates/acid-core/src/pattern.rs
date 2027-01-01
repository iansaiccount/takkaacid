//! The pattern — a bar of steps at a grid, the model the step keys, the sequencer and the file format all share.
//!
//! This is `acid-core`'s only serde type. Its shape is deliberately flat and `Copy` so the audio thread
//! can hold a snapshot and the UI can edit a clone without coordination.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::drums::Drum;
use crate::pitch::{Pitch, step_hz};

/// The most slots a pattern can hold: the longest bar any grid needs ([`Grid::ThirtySecond`]'s thirty-two).
///
/// A pattern is a fixed table of these with a `len()` from its grid, because `Pattern` is `Copy` on purpose — the audio
/// thread holds an `Arc` snapshot and every step edit copies the whole pattern.
pub const PATTERN_SLOTS: usize = 32;

/// The grid a pattern's bar is divided into.
///
/// A pattern is always exactly one 4/4 bar; the grid says how many steps that bar has. `1/16` is the sixteenths every
/// pattern born before this build is on, `1/32` divides the same bar twice as finely, and `1/8T` divides it into
/// eighth-note triplets, which sit *off* the sixteenth grid rather than inside it.
///
/// A catalogue, in this repo's sense: `ALL` is the order the face's key cycles, `name`/`from_name` are the mapping the
/// file uses, and every `match` over it is written out so a fourth grid fails to compile where a decision is owed.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Grid {
    /// Sixteen steps to the bar: the grid every file written before this build is on, and the one a new pattern takes.
    #[default]
    Sixteenth,
    /// Thirty-two steps to the bar: finer than a sixteenth.
    ThirtySecond,
    /// Twelve steps to the bar — eighth-note triplets.
    EighthTriplet,
}

impl Grid {
    /// Every grid, in the order the transport row's key cycles them.
    pub const ALL: [Grid; 3] = [Grid::Sixteenth, Grid::ThirtySecond, Grid::EighthTriplet];

    /// What the face and the file call it.
    pub fn name(self) -> &'static str {
        match self {
            Grid::Sixteenth => "1/16",
            Grid::ThirtySecond => "1/32",
            Grid::EighthTriplet => "1/8T",
        }
    }

    /// The grid a caption names, or `None` for a word this build does not know.
    pub fn from_name(name: &str) -> Option<Grid> {
        match name {
            "1/16" => Some(Grid::Sixteenth),
            "1/32" => Some(Grid::ThirtySecond),
            "1/8T" => Some(Grid::EighthTriplet),
            _ => None,
        }
    }

    /// Steps in one 4/4 bar of this grid.
    ///
    /// `const` because a test that builds a bar of steps sizes its array from it.
    pub const fn steps_per_bar(self) -> usize {
        match self {
            Grid::Sixteenth => 16,
            Grid::ThirtySecond => 32,
            Grid::EighthTriplet => 12,
        }
    }

    /// Whether `index` falls on a beat: every fourth step at `1/16`, every eighth at `1/32`, every third at `1/8T`.
    ///
    /// A beat is a quarter note and every grid divides the bar into four of them, so the interval *is*
    /// `steps_per_bar() / 4` — derived from the one catalogue rather than a second table of counts. `is_multiple_of`
    /// rather than `% n == 0`, which the workspace's clippy gate reads as a hand-rolled spelling of it.
    pub const fn is_beat(self, index: usize) -> bool {
        index.is_multiple_of(self.steps_per_bar() / 4)
    }

    /// The next grid the key cycles to: `ALL`'s order, wrapping back to sixteenths after eighth-note triplets.
    ///
    /// A full `match` with no `_` arm, so a fourth grid added to the catalogue fails to compile here until someone says
    /// where the key reaches it.
    pub fn next(self) -> Grid {
        match self {
            Grid::Sixteenth => Grid::ThirtySecond,
            Grid::ThirtySecond => Grid::EighthTriplet,
            Grid::EighthTriplet => Grid::Sixteenth,
        }
    }

    /// The previous grid the arrow steps back to: `next`'s reverse, wrapping from sixteenths round to eighth-note
    /// triplets.
    ///
    /// A full `match` with no `_` arm, so a fourth grid added to the catalogue fails to compile here until someone says
    /// where the arrow reaches it.
    pub fn previous(self) -> Grid {
        match self {
            Grid::Sixteenth => Grid::EighthTriplet,
            Grid::ThirtySecond => Grid::Sixteenth,
            Grid::EighthTriplet => Grid::ThirtySecond,
        }
    }
}

#[cfg(feature = "serde")]
impl Serialize for Grid {
    /// By caption, so a reader of the file can see which grid a pattern is on, and a caption this build does not know
    /// reads as sixteenths rather than refusing the song.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Grid {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Ok(Grid::from_name(&name).unwrap_or_default())
    }
}

/// The velocity a step plays at when nothing struck it: MIDI's full scale, so an untouched pattern sounds exactly as
/// loud as it did before velocity existed.
pub const DEFAULT_VELOCITY: u8 = 127;

/// Notes one bar can hold. 32 cells × four voices at the widest grid; a full slot table keeps `Pattern` `Copy`.
pub const MAX_NOTES: usize = 128;

/// The length of a step that has not asked for one, and the length of a rest.
pub const DEFAULT_STEP_LENGTH: u8 = 1;

/// Serde's stand-in for a file written before steps carried a length.
#[cfg(feature = "serde")]
fn default_step_length() -> u8 {
    DEFAULT_STEP_LENGTH
}

/// Serde's skip for a length that is the default, so a pre-24 pattern writes the same bytes.
#[cfg(feature = "serde")]
fn is_default_step_length(length: &u8) -> bool {
    *length == DEFAULT_STEP_LENGTH
}

/// Serde's stand-in for a file written before steps carried a velocity.
#[cfg(feature = "serde")]
fn default_velocity() -> u8 {
    DEFAULT_VELOCITY
}

/// One step of a pattern: a note or a rest, with its two performance flags, the velocity it was struck at, and the drum
/// voices it strikes.
///
/// A step serves both machines. The 303 reads `pitch`, `octave_offset`, `velocity`, `accent` and `slide` and ignores the
/// masks; a drum pattern writes the masks and ignores the note. `on` is the one field they share: the step sounds because
/// one of the two says so.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Step {
    /// A resting step still remembers its pitch and flags, so re-enabling restores them.
    pub on: bool,
    pub pitch: Pitch,
    pub octave_offset: i8,
    pub accent: bool,
    pub slide: bool,
    /// MIDI velocity, `0..=127`: the step's level. ACCENT is a separate boost on top of it, so a soft accented note is
    /// still louder than a soft plain one.
    #[cfg_attr(feature = "serde", serde(default = "default_velocity"))]
    pub velocity: u8,
    /// Which of the sixteen drum voices this step strikes: one bit per [`Drum`], in catalogue order. A pattern written
    /// before the drum machine existed has none, which is why the field defaults to silence rather than refusing.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hits: u16,
    /// Which of those strikes are accented. A bit without its `hits` bit means nothing, so the two are written together.
    #[cfg_attr(feature = "serde", serde(default))]
    pub accents: u16,
    /// How many whole grid cells this step holds, `1..=cells left in the bar`. A length of one is today's single-cell note
    /// and is omitted from the file; a longer step holds through following rests.
    #[cfg_attr(
        feature = "serde",
        serde(
            default = "default_step_length",
            skip_serializing_if = "is_default_step_length"
        )
    )]
    pub length: u8,
}

impl Default for Step {
    /// A rest at full velocity: `on: false` keeps it silent, and a rest that is switched on again must not be silent
    /// too, which is what a zero velocity would make it.
    fn default() -> Self {
        Self {
            on: false,
            pitch: Pitch::default(),
            octave_offset: 0,
            accent: false,
            slide: false,
            velocity: DEFAULT_VELOCITY,
            hits: 0,
            accents: 0,
            length: DEFAULT_STEP_LENGTH,
        }
    }
}

impl Step {
    /// A sounding step at `pitch`, transposed by whole octaves.
    pub fn note(pitch: Pitch, octave_offset: i8) -> Self {
        Self {
            on: true,
            pitch,
            octave_offset,
            accent: false,
            slide: false,
            velocity: DEFAULT_VELOCITY,
            hits: 0,
            accents: 0,
            length: DEFAULT_STEP_LENGTH,
        }
    }

    pub fn rest() -> Self {
        Self::default()
    }

    /// Frequency this step asks the voice for.
    pub fn hz(&self) -> f32 {
        step_hz(self.pitch, self.octave_offset)
    }

    /// The MIDI note this step names, with nothing clamped.
    pub fn midi(&self) -> i32 {
        crate::pitch::step_midi(self.pitch, self.octave_offset)
    }

    /// Whether this step's note is inside the instrument's range. An inaudible step plays as a rest.
    pub fn audible(&self) -> bool {
        (crate::pitch::NOTE_LOW..=crate::pitch::NOTE_HIGH).contains(&self.midi())
    }

    /// Strike `drum` on this step: the only writer of the two masks, and it writes `on` with them, so a step can never
    /// be struck and silent at once.
    ///
    /// `accented` is written rather than added: striking a voice again without the accent takes the accent off with it,
    /// so a bit in `accents` can never outlive the hit it belonged to.
    pub fn hit(&mut self, drum: Drum, accented: bool) {
        let bit = drum.bit();
        self.hits |= bit;
        if accented {
            self.accents |= bit;
        } else {
            self.accents &= !bit;
        }
        self.on = true;
    }

    /// Clear `drum` from this step: both of its bits, and `on` when that was the last voice left — a drum step with no
    /// hit is a rest.
    ///
    /// Clearing a voice the step does not strike changes nothing at all, so a stray click on an empty cell cannot rest a
    /// step the 303 put a note on.
    pub fn clear_hit(&mut self, drum: Drum) {
        let bit = drum.bit();
        let struck = self.hits & bit != 0;
        self.hits &= !bit;
        self.accents &= !bit;
        if self.hits == 0 && struck {
            self.on = false;
        }
    }

    /// Whether this step strikes `drum`.
    pub fn is_hit(&self, drum: Drum) -> bool {
        self.hits & drum.bit() != 0
    }

    /// Whether this step's strike on `drum` is accented. False for a voice the step does not strike, and false for an
    /// accent bit with no hit under it — nothing here writes one, but a hand-edited document can.
    pub fn is_accented(&self, drum: Drum) -> bool {
        self.hits & self.accents & drum.bit() != 0
    }

    /// This step moved by whole semitones, rolling into the octave: the same sound on a shifted lattice.
    pub fn transposed(self, semitones: i8) -> Self {
        let (pitch, octave_offset) = transposed_pair(self.pitch, self.octave_offset, semitones);
        Self {
            pitch,
            octave_offset,
            ..self
        }
    }
}

/// The canonical `(Pitch, octave_offset)` spelling of a total semitone count from C0, clamped to the octave range.
///
/// A `CHigh` folds into `C` with one more octave, so there is one spelling of every note on the lattice. Both [`Step`] and
/// [`Note`] transpose through this, and the file normaliser canonicalises saved notes through it.
fn canonical_pair(semitones: i32) -> (Pitch, i8) {
    (
        Pitch::ALL[semitones.rem_euclid(12) as usize],
        semitones
            .div_euclid(12)
            .clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
    )
}

/// `(pitch, octave_offset)` moved by `semitones`, canonically spelled.
fn transposed_pair(pitch: Pitch, octave_offset: i8, semitones: i8) -> (Pitch, i8) {
    canonical_pair(
        i32::from(pitch.semitones()) + 12 * i32::from(octave_offset) + i32::from(semitones),
    )
}

/// One note in a bar's note table: a pitch, the cell it starts at, how many cells it holds, and how it is played.
///
/// A whole-cell note for a polyphonic face. Its length is `u16` cells and may run past the bar: a long note holds
/// through the loop wrap until its countdown ends. Pitch is **not** required to be inside the playable range: like a
/// [`Step`], an out-of-range note stays stored and [`Note::audible`] answers false, so octave transposition round-trips.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Note {
    /// Grid cell it starts at, `0..PATTERN_SLOTS`.
    pub start: u8,
    /// Whole cells it holds, `1..=65535`; it may extend past the end of the bar.
    pub length: u16,
    pub pitch: Pitch,
    pub octave_offset: i8,
    /// MIDI velocity, `0..=127`, default [`DEFAULT_VELOCITY`].
    #[cfg_attr(feature = "serde", serde(default = "default_velocity"))]
    pub velocity: u8,
    #[cfg_attr(feature = "serde", serde(default))]
    pub accent: bool,
}

impl Default for Note {
    fn default() -> Self {
        Self {
            start: 0,
            length: u16::from(DEFAULT_STEP_LENGTH),
            pitch: Pitch::default(),
            octave_offset: 0,
            velocity: DEFAULT_VELOCITY,
            accent: false,
        }
    }
}

impl Note {
    /// A note at `(pitch, octave_offset)`, canonically spelled, starting at `start` and lasting `length` cells.
    pub fn new(
        pitch: Pitch,
        octave_offset: i8,
        velocity: u8,
        accent: bool,
        start: u8,
        length: u16,
    ) -> Self {
        let (pitch, octave_offset) =
            canonical_pair(i32::from(pitch.semitones()) + 12 * i32::from(octave_offset));
        Self {
            start,
            length: length.max(1),
            pitch,
            octave_offset,
            velocity: velocity.min(127),
            accent,
        }
    }

    /// The MIDI note this note names, with nothing clamped.
    pub fn midi(&self) -> i32 {
        crate::pitch::step_midi(self.pitch, self.octave_offset)
    }

    /// Whether this note is inside the instrument's range. An inaudible note plays as a rest.
    pub fn audible(&self) -> bool {
        (crate::pitch::NOTE_LOW..=crate::pitch::NOTE_HIGH).contains(&self.midi())
    }

    /// The cell this note stops at, exclusive: `start + length`.
    pub fn end(&self) -> u16 {
        u16::from(self.start).saturating_add(self.length)
    }

    /// This note moved by whole semitones, canonically spelled.
    pub fn transposed(self, semitones: i8) -> Self {
        let (pitch, octave_offset) = transposed_pair(self.pitch, self.octave_offset, semitones);
        Self {
            pitch,
            octave_offset,
            ..self
        }
    }
}

/// One bar of a pattern: the grid it is divided by, and its slots.
///
/// A pattern is always **exactly one 4/4 bar**, so `len()` is the grid's own count. The slots above it are **not played**:
/// a constructor rests what it is not given, a grid change *holds* what a narrower bar cannot play (so widening plays it
/// again), and the file writes the steps that play plus whatever is held.
#[derive(Copy, Clone, Eq, Debug)]
pub struct Pattern {
    /// How this bar is divided. A pattern is the grid's, not the device's, so a bank can hold all three.
    pub grid: Grid,
    /// The bar's slots. **Every slot at or above `len()` is not played** — it is a rest from a constructor, or a note a
    /// narrower grid is holding; either way `iter()` never yields it.
    pub steps: [Step; PATTERN_SLOTS],
    /// The bar's polyphonic notes, in a fixed slot table so `Pattern` stays `Copy` and the audio path allocates nothing.
    /// Every machine but a note face ignores this half; a note starting outside the current grid is held, not played.
    pub notes: [Option<Note>; MAX_NOTES],
}

/// Two patterns are the same music when their grid, steps and live notes in table order match. The slot a live note
/// occupies is an in-memory detail: serde compacts the table, so a gap left by a removed note must not make a pattern
/// compare unequal to its own saved form.
impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.grid == other.grid && self.steps == other.steps && self.notes().eq(other.notes())
    }
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            steps: [Step::default(); PATTERN_SLOTS],
            notes: [None; MAX_NOTES],
        }
    }
}

impl Pattern {
    /// An empty sixteenth bar: what a pattern that has never said otherwise is.
    pub fn empty() -> Self {
        Self::default()
    }

    /// An empty bar of `grid`: what `CLEAR` leaves behind, so clearing a pattern never shortens its bar.
    pub fn empty_in(grid: Grid) -> Self {
        Self {
            grid,
            ..Self::default()
        }
    }

    /// Steps in this bar: the grid's count, and the only count a player of this pattern asks.
    #[expect(
        clippy::len_without_is_empty,
        reason = "a bar always has steps; there is no empty pattern to name"
    )]
    pub fn len(&self) -> usize {
        self.grid.steps_per_bar()
    }

    /// A sixteenth pattern from its sixteen steps. Extra steps are dropped and missing ones are rests: a pattern is
    /// exactly one bar, and the grid says how long that is. Use [`Pattern::from_steps_in`] for any other grid.
    pub fn from_steps(steps: impl AsRef<[Step]>) -> Self {
        Self::from_steps_in(Grid::Sixteenth, steps)
    }

    /// A pattern of `grid` from up to `grid.steps_per_bar()` steps: the rest of the bar is rests, and anything past its
    /// end is dropped.
    pub fn from_steps_in(grid: Grid, steps: impl AsRef<[Step]>) -> Self {
        let steps = steps.as_ref();
        let mut pattern = Self::empty_in(grid);
        let taken = steps.len().min(pattern.len());
        pattern.steps[..taken].copy_from_slice(&steps[..taken]);
        pattern
    }

    /// The same music on another grid. A narrower grid **holds** the steps it stops playing: they keep their notes, stay
    /// silent, and play again when a later grid can hold them. Nothing is destroyed, in memory or in the file.
    pub fn with_grid(self, grid: Grid) -> Self {
        Self { grid, ..self }
    }

    /// How many steps **that sound** sit outside `grid`'s bar: how much music a press to that grid stops playing.
    ///
    /// The count is of notes, not slots. The row already shows the new length the moment it changes shape; what it cannot
    /// show is how much music the shorter bar holds back, and that is the number the status line says. Nothing is lost —
    /// the count is of steps that stop playing, and a wider grid plays them again.
    pub fn held_steps_beyond(&self, grid: Grid) -> usize {
        self.steps[grid.steps_per_bar()..]
            .iter()
            .filter(|step| step.on)
            .count()
    }

    /// The steps that play, in step order.
    pub fn iter(&self) -> impl Iterator<Item = &Step> {
        self.steps[..self.len()].iter()
    }

    /// The steps that play, for an edit to walk.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Step> {
        let len = self.len();
        self.steps[..len].iter_mut()
    }

    /// Every step's and every note's pitch replaced by `map` applied to its MIDI note, keeping every other field and
    /// spelling the result canonically. An in-bar rest's stored pitch is mapped too, so re-enabling it restores a note
    /// in the mapped set. A canonical rest above the bar is silence rather than a held note, so it stays `Step::rest()`;
    /// mapping it would make `Serialize` write a spurious `held` array for a silent pattern.
    pub fn mapped_pitches(self, map: impl Fn(i32) -> i32) -> Self {
        let map_step = |step: Step| {
            let (pitch, octave_offset) =
                canonical_pair(map(step.midi()) - i32::from(crate::pitch::ROOT_MIDI));
            Step {
                pitch,
                octave_offset,
                ..step
            }
        };
        let map_note = |note: Note| {
            let (pitch, octave_offset) =
                canonical_pair(map(note.midi()) - i32::from(crate::pitch::ROOT_MIDI));
            Note {
                pitch,
                octave_offset,
                ..note
            }
        };
        let len = self.len();
        Self {
            steps: std::array::from_fn(|index| {
                let step = self.steps[index];
                if index >= len && step == Step::rest() {
                    step
                } else {
                    map_step(step)
                }
            }),
            notes: self.notes.map(|slot| slot.map(map_note)),
            ..self
        }
    }

    /// Every step moved by whole semitones: the same sound, spelled on a different lattice.
    ///
    /// This exists for one migration: the lattice root moved from MIDI 33 to MIDI 12, so a pattern written before that
    /// has to be rewritten 21 semitones up to keep sounding the same.
    pub fn transposed(self, semitones: i8) -> Self {
        Self {
            steps: self.steps.map(|step| step.transposed(semitones)),
            notes: self
                .notes
                .map(|slot| slot.map(|note| note.transposed(semitones))),
            ..self
        }
    }

    // --- the note table ---

    /// Every live note, in slot order, regardless of the current grid. Playback filters `start >= len()`.
    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().flatten()
    }

    /// How many live notes the bar holds.
    pub fn note_count(&self) -> usize {
        self.notes.iter().flatten().count()
    }

    /// Append a note into the first free slot, normalising it to the table invariant. `None` when the table is full or the
    /// note cannot be made valid.
    pub fn add_note(&mut self, note: Note) -> Option<usize> {
        let note = normalised_note(note)?;
        let slot = self.notes.iter().position(Option::is_none)?;
        self.notes[slot] = Some(note);
        Some(slot)
    }

    /// Write or clear one slot, normalising a note written to it and ignoring a slot past the table.
    pub fn set_note(&mut self, slot: usize, note: Option<Note>) {
        if let Some(cell) = self.notes.get_mut(slot) {
            *cell = note.and_then(normalised_note);
        }
    }

    /// Clear one slot; a slot past the table is a no-op.
    pub fn remove_note(&mut self, slot: usize) {
        if let Some(cell) = self.notes.get_mut(slot) {
            *cell = None;
        }
    }

    /// How many live notes sit outside `grid`'s bar: the note face's counterpart of [`Pattern::held_steps_beyond`].
    pub fn held_notes_beyond(&self, grid: Grid) -> usize {
        let len = grid.steps_per_bar();
        self.notes()
            .filter(|note| usize::from(note.start) >= len)
            .count()
    }

    /// Convert this bar's steps into notes: each sounding, audible step in the current bar becomes a note at its step,
    /// carrying the step's pitch, velocity, accent and length clipped to the bar; slide is dropped. The steps are left
    /// alone. This is the one conversion from a step pattern to a note pattern.
    pub fn notes_from_steps(self) -> Self {
        let mut notes = [None; MAX_NOTES];
        let mut slot = 0;
        let len = self.len();
        for at in 0..len {
            let step = self.steps[at];
            if !step.on || !step.audible() || slot >= MAX_NOTES {
                continue;
            }
            let length = u16::from(step.length.max(1).min((len - at) as u8));
            notes[slot] = Some(Note::new(
                step.pitch,
                step.octave_offset,
                step.velocity,
                step.accent,
                at as u8,
                length,
            ));
            slot += 1;
        }
        Self { notes, ..self }
    }
}

/// One note inside the table invariant: a note starting outside the table, or with length zero, cannot exist; a
/// long note keeps its length past the bar, velocity clamps to MIDI's full scale, and the pitch spelling is made
/// canonical. `None` when invalid.
fn normalised_note(note: Note) -> Option<Note> {
    let start = usize::from(note.start);
    if start >= PATTERN_SLOTS || note.length == 0 {
        return None;
    }
    let (pitch, octave_offset) =
        canonical_pair(i32::from(note.pitch.semitones()) + 12 * i32::from(note.octave_offset));
    Some(Note {
        start: note.start,
        length: note.length,
        pitch,
        octave_offset,
        velocity: note.velocity.min(127),
        accent: note.accent,
    })
}

/// A compact live table from a saved list: invalid notes drop, excess notes truncate at [`MAX_NOTES`].
fn normalised_notes(notes: impl IntoIterator<Item = Note>) -> [Option<Note>; MAX_NOTES] {
    let mut table = [None; MAX_NOTES];
    let mut slot = 0;
    for note in notes {
        if slot >= MAX_NOTES {
            break;
        }
        if let Some(note) = normalised_note(note) {
            table[slot] = Some(note);
            slot += 1;
        }
    }
    table
}

/// `{ "grid": "1/32", "steps": [ … the steps that play … ] }`.
///
/// The shadow exists because the file writes a *list of the steps that play* while the pattern holds a fixed slot table:
/// a sixteenth pattern's step list is sixteen entries, exactly as a version-12 build wrote it, which is what lets an older
/// build read a sixteenth song this build saved.
#[cfg(feature = "serde")]
#[derive(Serialize, Deserialize)]
struct PatternFile {
    /// Absent in every version-12 file, and in a file naming a grid this build does not know: both read as sixteenths.
    #[serde(default)]
    grid: Grid,
    steps: Vec<Step>,
    /// The steps a grid change stopped playing. Absent when nothing is held, so a pattern with nothing held writes exactly
    /// the bytes it wrote before this field existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    held: Vec<Step>,
    /// The polyphonic notes, in document order. Absent when the table is empty, so a mono pattern writes the bytes it
    /// wrote before notes existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<Note>,
}

#[cfg(feature = "serde")]
impl Serialize for Pattern {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only what a grid change actually stopped playing: trailing rests are not a held note, so an untouched pattern
        // writes exactly the bytes it wrote before `held` existed.
        let len = self.len();
        let held = match self.steps[len..]
            .iter()
            .rposition(|step| *step != Step::rest())
        {
            Some(at) => self.steps[len..=len + at].to_vec(),
            None => Vec::new(),
        };
        PatternFile {
            grid: self.grid,
            steps: self.iter().copied().collect(),
            held,
            notes: self.notes().copied().collect(),
        }
        .serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Pattern {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // `from_steps_in` pads a short list with rests and drops a long one, so a hand-edited file lands on the invariant
        // rather than beside it.
        let file = PatternFile::deserialize(deserializer)?;
        let mut pattern = Pattern::from_steps_in(file.grid, &file.steps);
        // The held steps are restored above `len()`: they do not play, and a wider grid plays them again.
        let held = file.held;
        let len = pattern.len();
        let room = pattern.steps.len().saturating_sub(len).min(held.len());
        pattern.steps[len..len + room].copy_from_slice(&held[..room]);
        pattern.notes = normalised_notes(file.notes);
        Ok(pattern)
    }
}

/// Where a pattern lives: bank `0..=7` (A–H) and number `0..=7` (displayed 1–8).
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PatternId {
    pub bank: u8,
    pub number: u8,
}

impl std::fmt::Display for PatternId {
    /// Renders the hardware's label: `A1` .. `H8`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let letter = (b'A' + self.bank.min(7)) as char;
        write!(f, "{letter}{}", self.number.min(7) + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drums::Drum;

    #[test]
    fn a_hit_sets_the_mask_the_accent_and_on() {
        let mut step = Step::rest();
        assert!(!step.on, "a rest does not sound");

        step.hit(Drum::Kick, false);
        assert!(step.on, "a drum step is on because a voice hits it");
        assert!(step.is_hit(Drum::Kick));
        assert!(!step.is_accented(Drum::Kick));
        assert_eq!(step.hits, Drum::Kick.bit());
        for drum in Drum::ALL {
            if drum != Drum::Kick {
                assert!(!step.is_hit(drum), "{drum:?} was struck by a kick");
            }
        }

        step.hit(Drum::Snare, true);
        assert_eq!(step.hits, Drum::Kick.bit() | Drum::Snare.bit());
        assert!(step.is_accented(Drum::Snare));
        assert!(
            !step.is_accented(Drum::Kick),
            "one voice's accent is its own"
        );

        // The same voice struck again without the accent drops it. A bit in `accents` with no `hits` bit under it means
        // nothing, so the two masks are written together or the accent outlives the accent the pointer has moved off.
        step.hit(Drum::Snare, false);
        assert!(step.is_hit(Drum::Snare));
        assert!(!step.is_accented(Drum::Snare));
        assert_eq!(step.hits, Drum::Kick.bit() | Drum::Snare.bit());

        // The last voice in the catalogue is the top bit, and it is a bit like any other.
        step.hit(Drum::Shaker, true);
        assert_eq!(
            step.hits,
            Drum::Kick.bit() | Drum::Snare.bit() | Drum::Shaker.bit()
        );
        assert!(step.is_accented(Drum::Shaker));

        // A transposition moves the note and leaves the drums where they were: the lattice migration rewrites every step
        // of an old bank, and it must not rewrite which voices a step strikes.
        let moved = step.transposed(12);
        assert_eq!((moved.hits, moved.accents), (step.hits, step.accents));
        assert_ne!(moved.octave_offset, step.octave_offset);
    }

    #[test]
    fn clearing_the_last_hit_rests_the_step() {
        let mut step = Step::rest();
        step.hit(Drum::ClosedHat, true);
        step.hit(Drum::OpenHat, false);

        step.clear_hit(Drum::ClosedHat);
        assert!(step.on, "another voice still hits this step");
        assert!(!step.is_hit(Drum::ClosedHat));
        assert!(
            !step.is_accented(Drum::ClosedHat),
            "the accent goes with it"
        );
        assert!(step.is_hit(Drum::OpenHat));

        step.clear_hit(Drum::OpenHat);
        assert!(!step.on, "no voice left, so the step rests");
        assert_eq!((step.hits, step.accents), (0, 0));

        // Clearing a voice that never hit is a no-op, not a wipe: a stray click on an empty cell must not rest a step
        // another voice is holding — nor one the 303 put a note on, which is the case the grid cannot reach today but a
        // hand-built step can.
        let mut held = Step::rest();
        held.hit(Drum::Kick, true);
        held.clear_hit(Drum::Ride);
        assert!(held.on);
        assert!(held.is_hit(Drum::Kick) && held.is_accented(Drum::Kick));

        let mut note = Step::note(Pitch::C, 1);
        note.clear_hit(Drum::Kick);
        assert!(note.on, "a clear that removed nothing cannot rest a note");
        assert_eq!((note.hits, note.accents), (0, 0));
    }

    #[test]
    fn an_accent_with_no_hit_under_it_is_not_an_accent() {
        // Nothing in the four methods can write an accent bit without its hit, but a save file is JSON a human may edit.
        // The accent belongs to a strike, so a bit with no strike under it answers as nothing rather than as an accent a
        // later bank would play.
        let disagreeing = Step {
            accents: Drum::Ride.bit(),
            ..Step::rest()
        };
        assert!(!disagreeing.is_hit(Drum::Ride));
        assert!(!disagreeing.is_accented(Drum::Ride));
        assert!(!disagreeing.on, "and the step is still a rest");
    }

    #[test]
    fn a_drum_edit_leaves_the_303_fields_alone() {
        // A step is both worlds' type, so a drum edit must not reach into the 303's note. `on` is the one field they
        // share, by design: the step sounds because one of the two machines says so.
        let mut step = Step {
            accent: true,
            slide: true,
            velocity: 91,
            ..Step::note(Pitch::G, 2)
        };
        let note = (
            step.pitch,
            step.octave_offset,
            step.accent,
            step.slide,
            step.velocity,
            step.on,
        );

        step.hit(Drum::Clap, true);
        step.hit(Drum::Shaker, true);
        step.hit(Drum::Clap, false);
        step.clear_hit(Drum::Shaker);

        assert_eq!(
            (
                step.pitch,
                step.octave_offset,
                step.accent,
                step.slide,
                step.velocity,
                step.on,
            ),
            note,
            "a drum edit moved the 303's note"
        );
    }

    #[test]
    fn a_pattern_without_masks_is_a_303_pattern() {
        // The masks are additive: the factory's starter phrase was written before the drum machine existed and still
        // strikes no drum, and its `on` flags say exactly what they always said.
        let phrase = crate::factory::starter();
        assert!(
            phrase
                .steps
                .iter()
                .all(|step| step.hits == 0 && step.accents == 0),
            "the 303's phrase strikes a drum"
        );
        assert!(
            phrase.steps.iter().any(|step| step.on),
            "and it still sounds"
        );

        // Every constructor leaves the masks zeroed too, so a step built today is the step an old file holds.
        let note = Step::note(Pitch::A, 1);
        assert_eq!((note.hits, note.accents), (0, 0));
        assert!(note.on);
        let rest = Step::rest();
        assert_eq!((rest.hits, rest.accents), (0, 0));
        assert!(!rest.on);
    }

    #[test]
    fn mapped_pitches_shifts_every_step_and_note_and_keeps_the_rest_of_the_step() {
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        let in_range = Step {
            accent: true,
            slide: true,
            velocity: 61,
            length: 3,
            ..Step::note(Pitch::C, 3)
        };
        let high = Step {
            slide: true,
            velocity: 100,
            length: 2,
            ..Step::note(Pitch::B, 6)
        };
        let rest = Step {
            pitch: Pitch::ASharp,
            octave_offset: 2,
            velocity: 42,
            length: 4,
            ..Step::rest()
        };
        steps[0] = in_range;
        steps[4] = high;
        steps[8] = rest;
        let mut pattern = Pattern::from_steps(steps);
        pattern
            .add_note(Note::new(Pitch::C, 3, 90, true, 1, 2))
            .expect("room");
        pattern
            .add_note(Note::new(Pitch::B, 6, 70, false, 5, 3))
            .expect("room");

        let mapped = pattern.mapped_pitches(|midi| midi + 1);

        assert_eq!(mapped.grid, pattern.grid, "the grid is kept");
        for index in 0..pattern.len() {
            let (old, new) = (pattern.steps[index], mapped.steps[index]);
            assert_eq!(new.on, old.on, "on at step {index}");
            assert_eq!(new.accent, old.accent, "accent at step {index}");
            assert_eq!(new.slide, old.slide, "slide at step {index}");
            assert_eq!(new.velocity, old.velocity, "velocity at step {index}");
            assert_eq!(new.length, old.length, "length at step {index}");
            assert_eq!(new.hits, old.hits, "hits at step {index}");
            assert_eq!(new.accents, old.accents, "accents at step {index}");
            assert_eq!(new.midi(), old.midi() + 1, "pitch at step {index}");
        }
        assert!(!mapped.steps[8].on, "a rest stays a rest");
        assert_eq!(
            (mapped.steps[4].pitch, mapped.steps[4].octave_offset),
            (Pitch::C, 7),
            "a high note rolls into the next octave"
        );

        let before: Vec<Note> = pattern.notes().copied().collect();
        let after: Vec<Note> = mapped.notes().copied().collect();
        assert_eq!(after.len(), before.len(), "every note is kept");
        for (old, new) in before.iter().zip(after.iter()) {
            assert_eq!(new.start, old.start, "start is preserved");
            assert_eq!(new.length, old.length, "length is preserved");
            assert_eq!(new.velocity, old.velocity, "velocity is preserved");
            assert_eq!(new.accent, old.accent, "accent is preserved");
            assert_eq!(new.midi(), old.midi() + 1, "note pitch shifts by one");
        }
    }

    #[test]
    fn mapped_pitches_identity_keeps_a_canonical_pattern_and_canonicalises_chigh() {
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        steps[0] = Step::note(Pitch::C, 3);
        steps[4] = Step {
            accent: true,
            slide: true,
            velocity: 80,
            length: 2,
            ..Step::note(Pitch::F, 4)
        };
        let mut pattern = Pattern::from_steps(steps);
        pattern
            .add_note(Note::new(Pitch::A, 2, 100, true, 2, 2))
            .expect("room");

        assert_eq!(
            pattern.mapped_pitches(|midi| midi),
            pattern,
            "the identity map equals the original pattern"
        );

        // `CHigh` is the same note as `C` one octave up, and the canonical spelling is the lower pitch plus an octave.
        let mut odd = Pattern::from_steps([Step::note(Pitch::CHigh, 0)]);
        odd.notes[0] = Some(Note {
            pitch: Pitch::CHigh,
            octave_offset: 0,
            start: 0,
            length: 1,
            velocity: 100,
            accent: false,
        });
        let canonical = odd.mapped_pitches(|midi| midi);
        assert_eq!(
            (canonical.steps[0].pitch, canonical.steps[0].octave_offset),
            (Pitch::C, 1),
            "CHigh canonicalises to C one octave up"
        );
        assert_eq!(canonical.steps[0].midi(), odd.steps[0].midi());
        let note = canonical.notes().next().expect("the note is kept");
        assert_eq!((note.pitch, note.octave_offset), (Pitch::C, 1));
    }
}
