//! Randomising a pattern: which steps sound, and what they play.
//!
//! This is a jump start, not a variation of what is already there, so the gates are rerolled with the notes. What a step
//! keeps is its character — accent, slide, velocity — so a rerolled pattern still has the accent touches and glides the
//! player put there, now carrying new notes.
//!
//! Seeded so a result can be reproduced: the panel seeds it from the clock, a test from a number. The seed, the density
//! and the pitch set together decide the result; nothing else does, so a report of "it gave me this" can be replayed.

use crate::song_key::PitchSet;
use acid_core::chopper::SLICE_BASE;
use acid_core::drums::Drum;
use acid_core::pattern::{DEFAULT_VELOCITY, Note, Pattern, Step};
use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, Pitch, step_midi};

/// How full a pattern a fresh session rolls: one step in two, which is dense enough to be a pattern and open enough to
/// hear the shuffle.
pub const DEFAULT_DENSITY: f32 = 0.5;

/// Whether a roll face's randomiser writes a chord progression (`Poly`) or a single-note lead line (`Mono`).
///
/// Only the seven chord-generating kinds offer the choice; the setting lives on every device's state so a document has one
/// shape per device.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum RandomMode {
    #[default]
    Poly,
    Mono,
}

impl RandomMode {
    /// Every mode, in the order the catalogue stores them; `POLY` is the launch default.
    pub const ALL: [RandomMode; 2] = [RandomMode::Poly, RandomMode::Mono];

    /// Where this mode sits in [`Self::ALL`]; the device's atomic and the saved `mono` flag both derive from it.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every mode is in ALL")
    }

    /// The mode at `index`, clamped: a raw byte past the catalogue reads as the last entry.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The saved `mono` boolean: `true` only for [`RandomMode::Mono`].
    pub fn mono(self) -> bool {
        match self {
            RandomMode::Poly => false,
            RandomMode::Mono => true,
        }
    }

    /// The caption printed on the face key: `POLY` or `MONO`.
    pub fn label(self) -> &'static str {
        match self {
            RandomMode::Poly => "POLY",
            RandomMode::Mono => "MONO",
        }
    }

    /// Whether the face key is lit: `MONO` is the non-default mode, so it lights like an LFO's shape key.
    pub fn lit(self) -> bool {
        match self {
            RandomMode::Poly => false,
            RandomMode::Mono => true,
        }
    }

    /// The other mode, which a click on the face key selects.
    pub fn other(self) -> Self {
        match self {
            RandomMode::Poly => RandomMode::Mono,
            RandomMode::Mono => RandomMode::Poly,
        }
    }

    /// The mode a saved `mono` boolean names.
    pub fn from_mono(mono: bool) -> Self {
        match mono {
            false => RandomMode::Poly,
            true => RandomMode::Mono,
        }
    }
}

/// A whole new pattern: which steps sound, and what they play, drawn from `set`'s root and scale.
pub fn randomised(pattern: Pattern, seed: u64, density: f32, set: impl Into<PitchSet>) -> Pattern {
    let set = set.into();
    let mut rng = Rng::new(seed);
    // A thousand ticks give the knob enough resolution that 25% does not quietly become 20%.
    let chance = (density.clamp(0.0, 1.0) * 1000.0).round() as u64;
    let mut steps = pattern.steps;
    // Only the bar's own steps are rolled: every slot above `len()` is a rest by the pattern's invariant, and a roll that
    // filled one would be sound the row and the file never show.
    for step in &mut steps[..pattern.len()] {
        let on = rng.below(1000) < chance;
        let pitch = Pitch::ALL[set.member(rng.below(set.member_count() as u64) as usize) as usize];
        *step = Step {
            on,
            pitch,
            octave_offset: nearest_octave(pitch, step.octave_offset),
            ..*step
        };
    }
    // A jump start that lands on silence is not a jump start: one step always sounds, whatever the density says.
    if !steps[..pattern.len()].iter().any(|step| step.on) {
        steps[0].on = true;
    }
    // The bar comes back on the grid it went in on, and the steps a narrower bar is holding come back with it: a reroll
    // is new notes, never a reason to lose the ones the grid is not playing.
    let mut next = pattern;
    next.steps = steps;
    next
}

/// A fresh drum `SWAP` mapping for `seed`: every trigger row `0..Drum::ALL.len()` plays a distinct voice from
/// `Drum::ALL`, seeded so a report of "it gave me this" can be replayed. It may come out as the identity, which is a
/// permutation like any other, just a rare one.
///
pub fn shuffled_mapping(seed: u64) -> [Drum; Drum::ALL.len()] {
    let mut rng = Rng::new(seed);
    let mut mapping = Drum::identity_mapping();
    // Fisher-Yates: each slot takes one of the voices not already placed, so duplicates are impossible by construction.
    for slot in (1..mapping.len()).rev() {
        let pick = rng.below(slot as u64 + 1) as usize;
        mapping.swap(slot, pick);
    }
    mapping
}

/// A fresh drum hit roll for `seed`: for every step in the bar and every one of the sixteen voices, strike that cell
/// with probability `density` (1000-tick resolution, like [`randomised`]). Each surviving hit keeps the accent it had;
/// new hits are plain and an accent whose hit was cleared goes with it. The 303's note fields and the steps outside the
/// bar are left alone, and the bar always sounds at least one hit: a plain `KICK` on step 0 if nothing else landed.
pub fn randomised_hits(pattern: Pattern, seed: u64, density: f32) -> Pattern {
    let mut rng = Rng::new(seed);
    // A thousand ticks give the knob enough resolution that 25% does not quietly become 20%.
    let chance = (density.clamp(0.0, 1.0) * 1000.0).round() as u64;
    let len = pattern.len();
    let mut steps = pattern.steps;
    for step in &mut steps[..len] {
        let old_hits = step.hits;
        let old_accents = step.accents;
        let mut hits = 0u16;
        let mut accents = 0u16;
        for drum in Drum::ALL {
            if rng.below(1000) >= chance {
                continue;
            }
            let bit = drum.bit();
            hits |= bit;
            // Only a hit that was both struck and accented before, and is struck again, keeps its accent.
            if old_hits & bit != 0 && old_accents & bit != 0 {
                accents |= bit;
            }
        }
        step.hits = hits;
        step.accents = accents;
        step.on = hits != 0;
    }
    // A jump start that lands on silence is not a jump start: one plain KICK always sounds, whatever the density says.
    if !steps[..len].iter().any(|step| step.hits != 0) {
        let bit = Drum::Kick.bit();
        steps[0].hits |= bit;
        steps[0].accents &= !bit;
        steps[0].on = true;
    }
    let mut next = pattern;
    next.steps = steps;
    next
}

/// One progression template's scale degrees, in chord order. Classic cadences first, so a fresh roll almost always
/// sounds like a song rather than a random walk.
const PROGRESSIONS: [[usize; 4]; 8] = [
    [0, 4, 5, 3], // I - V - vi - IV
    [0, 3, 4, 0], // I - IV - V - I
    [0, 5, 3, 4], // I - vi - IV - V
    [0, 1, 4, 0], // I - ii - V - I
    [0, 5, 1, 4], // I - vi - ii - V
    [0, 3, 0, 4], // I - IV - I - V
    [0, 2, 5, 4], // I - iii - vi - V
    [0, 6, 3, 4], // I - vii - IV - V
];

/// Two-chord cadences for a sparse bar.
const CADENCES: [[usize; 2]; 4] = [[0, 4], [0, 3], [0, 5], [0, 1]];

/// Put one rolled note into the table, keeping notes held outside a narrower bar when there is room. When the table is
/// full, a held note outside the bar makes way; if none is left, the last slot does — the guarantee that a roll is never
/// silent must not fail because unrelated held notes filled the table.
fn place_note(pattern: &mut Pattern, note: Note, len: usize) {
    if pattern.add_note(note).is_some() {
        return;
    }
    let slot = pattern
        .notes
        .iter()
        .position(|slot| slot.is_some_and(|held| usize::from(held.start) >= len))
        .or_else(|| pattern.notes.iter().rposition(Option::is_some));
    if let Some(slot) = slot {
        pattern.set_note(slot, Some(note));
    }
}

/// A whole new single-note lead line for a roll face in `MONO`: the bar's live notes are replaced by one-cell notes
/// drawn from the density dial and the pitch set's root and scale in the roll's home register (C2-B3, MIDI 36..=59).
///
/// Each cell in `0..pattern.len()` sounds with probability `density`, taking a pitch from the set's members; at
/// least one note always lands, on the first cell when nothing else did. Notes are single-cell and non-overlapping,
/// and the step half of the pattern and notes held outside a narrower bar are left alone.
pub fn randomised_mono(
    pattern: Pattern,
    seed: u64,
    density: f32,
    set: impl Into<PitchSet>,
) -> Pattern {
    let set = set.into();
    let mut rng = Rng::new(seed);
    // A thousand ticks give the knob enough resolution that 25% does not quietly become 20%.
    let chance = (density.clamp(0.0, 1.0) * 1000.0).round() as u64;
    let len = pattern.len();
    let mut next = pattern;
    // A fresh roll: clear the bar's notes, keep notes held outside a narrower grid (as `randomised_chords` does).
    for slot in &mut next.notes {
        if slot.is_some_and(|note| usize::from(note.start) < len) {
            *slot = None;
        }
    }
    for at in 0..len {
        if rng.below(1000) >= chance {
            continue;
        }
        let member = set.member(rng.below(set.member_count() as u64) as usize);
        let octave = rng.below(2) as u8;
        let midi = 36 + octave * 12 + member;
        let (pitch, octave_offset) = super::edit::from_midi_note(midi);
        place_note(
            &mut next,
            Note::new(pitch, octave_offset, DEFAULT_VELOCITY, false, at as u8, 1),
            len,
        );
    }
    // A jump start that lands on silence is not a jump start: one note always sounds, whatever the density says.
    if !next.notes().any(|note| usize::from(note.start) < len) {
        let member = set.member(rng.below(set.member_count() as u64) as usize);
        let octave = rng.below(2) as u8;
        let midi = 36 + octave * 12 + member;
        let (pitch, octave_offset) = super::edit::from_midi_note(midi);
        place_note(
            &mut next,
            Note::new(pitch, octave_offset, DEFAULT_VELOCITY, false, 0, 1),
            len,
        );
    }
    next
}

/// A whole new chord roll for a PolySampler/FM bar: the live notes are replaced by a chord progression drawn from
/// the density dial and the pitch set's root and scale.
///
/// Bars below two thirds hold two long chords below one third and four above it; from two thirds the count ramps to
/// the bar's own length, so full density writes one chord per cell. Each chord fills a contiguous slice of the bar
/// from column 0 to the bar's end. Each chord is a diatonic triad from the set's harmony members, voiced in the
/// roll's home register rooted on the key's root and shifted to the inversion closest to the previous chord's
/// centre. The step half of the pattern and notes held outside a narrower bar are left alone. At least one chord
/// always lands.
pub fn randomised_chords(
    pattern: Pattern,
    seed: u64,
    density: f32,
    set: impl Into<PitchSet>,
) -> Pattern {
    let set = set.into();
    let mut rng = Rng::new(seed);
    let harmony = set.scale().harmony_members();
    let base = 36 + i32::from(set.root());
    let len = pattern.len();
    let wanted_chords = if density < 1.0 / 3.0 {
        2
    } else if density < 2.0 / 3.0 {
        4
    } else {
        let base = 8.min(len.max(1));
        let t = ((density - 2.0 / 3.0) / (1.0 / 3.0)).clamp(0.0, 1.0);
        base + (t * (len.max(1) - base) as f32).round() as usize
    };
    let chord_count = wanted_chords.min(len).max(1);
    let degrees: Vec<usize> = if chord_count == 1 {
        vec![0]
    } else if chord_count == 2 {
        let cadence = CADENCES[rng.below(CADENCES.len() as u64) as usize];
        cadence.to_vec()
    } else {
        let progression = PROGRESSIONS[rng.below(PROGRESSIONS.len() as u64) as usize];
        (0..chord_count)
            .map(|index| progression[index % progression.len()])
            .collect()
    };
    // A little room for the first voicing to sit a different height on different rolls.
    let mut target_center = 39.0 + rng.below(5) as f32;
    let mut made = Vec::new();
    for (index, degree) in degrees.iter().enumerate() {
        let start = (index * len) / chord_count;
        let end = ((index + 1) * len) / chord_count;
        let length = (end - start).max(1).min(len - start);
        let root_degree = degree % harmony.len();
        let semitones = triad(harmony, root_degree);
        let mut best: Option<([i32; 3], f32)> = None;
        for shift in [-24i32, -12, 0, 12] {
            for inversion in 0..3 {
                let mut midis = [
                    base + semitones[0] + shift,
                    base + semitones[1] + shift,
                    base + semitones[2] + shift,
                ];
                match inversion {
                    0 => {}
                    1 => midis[0] += 12,
                    _ => {
                        midis[0] += 12;
                        midis[1] += 12;
                    }
                }
                midis.sort_unstable();
                if midis
                    .iter()
                    .any(|midi| !(NOTE_LOW..=NOTE_HIGH).contains(midi))
                {
                    continue;
                }
                let center = (midis[0] + midis[1] + midis[2]) as f32 / 3.0;
                let distance = (center - target_center).abs();
                if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                    best = Some((midis, center));
                }
            }
        }
        let Some((midis, center)) = best else {
            continue;
        };
        target_center = center;
        for midi in midis {
            let (pitch, octave) = super::edit::from_midi_note(midi as u8);
            made.push(Note::new(
                pitch,
                octave,
                DEFAULT_VELOCITY,
                false,
                start as u8,
                length as u16,
            ));
        }
    }
    let mut next = pattern;
    for slot in &mut next.notes {
        if let Some(note) = *slot
            && usize::from(note.start) < len
        {
            *slot = None;
        }
    }
    for note in made.into_iter() {
        place_note(&mut next, note, len);
    }
    next
}

/// One bar of `REPEAT RANDOM` for a CHOPPER: each of the bar's steps, with probability `amount`, re-rolls to a fresh
/// coin-flip gate and a random slice inside `0..slices`; with probability `1 - amount` it keeps the gate and slice it
/// had. `amount` of `0.0` is the identity and `1.0` re-decides every step. Accent, velocity and a kept note's length are
/// the player's touch and stay with the note they belong to.
///
/// A slice is one of the CHOPPER's trigger notes: slice `i` is MIDI `SLICE_BASE + i`, so a roll can only write notes the
/// slice machine plays. Only the bar's own steps are rolled; a note held outside a narrower bar is left alone.
pub fn rerolled_slices(pattern: Pattern, seed: u64, amount: f32, slices: usize) -> Pattern {
    let mut rng = Rng::new(seed);
    // A thousand ticks give AMOUNT the same resolution `randomised` gives the density knob.
    let chance = (amount.clamp(0.0, 1.0) * 1000.0).round() as u64;
    let len = pattern.len();
    let slices = slices.max(1);
    let mut next = pattern;
    for at in 0..len {
        // The step's fate is decided before anything is written, so `AMOUNT = 1.0` rolls the same bar whatever the
        // pattern held: every step is re-decided.
        if rng.below(1000) >= chance {
            continue;
        }
        for slot in &mut next.notes {
            if slot.is_some_and(|note| usize::from(note.start) == at) {
                *slot = None;
            }
        }
        // A fresh gate: a coin flip decides whether the step sounds at all.
        if rng.below(2) == 0 {
            let midi = SLICE_BASE + rng.below(slices as u64) as u8;
            let (pitch, octave_offset) = super::edit::from_midi_note(midi);
            next.add_note(Note::new(
                pitch,
                octave_offset,
                DEFAULT_VELOCITY,
                false,
                at as u8,
                1,
            ));
        }
    }
    // The re-roll keeps every note it does not touch, and a grid change can leave a kept note's slice out of the
    // new range: squash each in-bar note back onto the slice rows so the pattern always stays playable.
    let high = i32::from(SLICE_BASE) + slices as i32 - 1;
    for slot in &mut next.notes {
        let Some(note) = slot.as_mut() else { continue };
        if usize::from(note.start) >= len {
            continue;
        }
        let midi = note.midi().clamp(i32::from(SLICE_BASE), high);
        let (pitch, octave) = super::edit::from_midi_note(midi as u8);
        note.pitch = pitch;
        note.octave_offset = octave;
    }
    next
}

/// A whole new chopper pattern: one 1-cell slice note per sounding cell, the slice drawn at random from `0..slices`.
///
/// The chopper's RANDOM — a fresh roll, not a variation: the bar's notes are cleared and refilled from the slice rows
/// only (no scale, no chords), each note a single cell so it triggers exactly one slice. `density` sets how many cells
/// sound, exactly as it does for the step randomiser.
pub fn randomised_slices(pattern: Pattern, seed: u64, density: f32, slices: usize) -> Pattern {
    let mut rng = Rng::new(seed);
    // A thousand ticks give the knob enough resolution that 25% does not quietly become 20%.
    let chance = (density.clamp(0.0, 1.0) * 1000.0).round() as u64;
    let len = pattern.len();
    let slices = slices.max(1);
    let mut next = pattern;
    // A fresh roll: clear the bar's notes, keep notes held outside a narrower grid (as `randomised_chords` does).
    for slot in &mut next.notes {
        if slot.is_some_and(|note| usize::from(note.start) < len) {
            *slot = None;
        }
    }
    for at in 0..len {
        if rng.below(1000) >= chance {
            continue;
        }
        let midi = SLICE_BASE + rng.below(slices as u64) as u8;
        let (pitch, octave_offset) = super::edit::from_midi_note(midi);
        next.add_note(Note::new(
            pitch,
            octave_offset,
            DEFAULT_VELOCITY,
            false,
            at as u8,
            1,
        ));
    }
    // A jump start that lands on silence is not a jump start.
    if !next.notes().any(|note| usize::from(note.start) < len) {
        let (pitch, octave_offset) = super::edit::from_midi_note(SLICE_BASE);
        next.notes[0] = Some(Note::new(
            pitch,
            octave_offset,
            DEFAULT_VELOCITY,
            false,
            0,
            1,
        ));
    }
    next
}

/// The three semitones of a triad stacked in scale degrees `[0, 2, 4]` above `degree`, measured from C of the
/// chord's own octave. Degree arithmetic wraps the scale's octave.
fn triad(members: &[u8], degree: usize) -> [i32; 3] {
    let count = members.len();
    [0usize, 2, 4].map(|step| {
        let position = degree + step;
        i32::from(members[position % count]) + 12 * (position / count) as i32
    })
}

/// The octave closest to `wanted` that keeps `pitch` inside the instrument's range.
///
/// A randomiser that produced silent steps would look broken: the note would be drawn, nothing would sound, and the
/// player would blame the engine.
fn nearest_octave(pitch: Pitch, wanted: i8) -> i8 {
    let fits = |octave: i8| {
        let midi = step_midi(pitch, octave);
        (NOTE_LOW..=NOTE_HIGH).contains(&midi)
    };
    let mut octave = wanted;
    // Walk towards the range one octave at a time; at most a few steps, and never a loop that cannot end.
    for _ in 0..8 {
        if fits(octave) || octave == i8::MAX || octave == i8::MIN {
            break;
        }
        octave += if step_midi(pitch, octave) < NOTE_LOW {
            1
        } else {
            -1
        };
    }
    octave
}

/// xorshift64: nothing to depend on, nothing to seed, and good enough to shuffle twelve pitch classes.
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        // Zero is a fixed point of xorshift, so a zero seed would randomise nothing at all.
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub(crate) fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_key::{KeyMode, SongKey};
    use crate::ui::scale::Scale;
    use acid_core::pattern::{Grid, PATTERN_SLOTS};

    /// A pattern with three accents placed on alternating steps, so gate/accent/slide survival has something to prove.
    fn pattern() -> Pattern {
        let mut steps = [Step::rest(); 16];
        for (index, pitch) in [Pitch::C, Pitch::D, Pitch::F].into_iter().enumerate() {
            steps[index * 2] = Step {
                accent: index == 1,
                slide: index == 2,
                velocity: 40 + index as u8,
                ..Step::note(pitch, 0)
            };
        }
        Pattern::from_steps(steps)
    }

    /// The factory roll: half full, chromatic.
    fn roll(seed: u64) -> Pattern {
        randomised(pattern(), seed, DEFAULT_DENSITY, Scale::Chromatic)
    }

    #[test]
    fn the_gates_and_the_notes_are_both_rerolled() {
        let before = pattern();
        let after = roll(7);

        assert_ne!(after, before, "nothing was randomised");
        assert!(
            (0..Grid::Sixteenth.steps_per_bar())
                .any(|index| after.steps[index].on != before.steps[index].on),
            "the gates should move too: it is a jump start, not a variation"
        );
        assert!(
            after.steps.iter().any(|step| step.on),
            "a jump start that lands on silence is not a jump start"
        );
    }

    #[test]
    fn a_steps_own_character_survives_the_reroll() {
        // Accent, slide and velocity are the player's touch; only the gate and the note are rerolled.
        let before = pattern();
        let after = roll(9);
        for index in 0..Grid::Sixteenth.steps_per_bar() {
            assert_eq!(after.steps[index].accent, before.steps[index].accent);
            assert_eq!(after.steps[index].slide, before.steps[index].slide);
            assert_eq!(after.steps[index].velocity, before.steps[index].velocity);
        }
    }

    #[test]
    fn every_random_note_is_inside_the_range() {
        // Both registers matter: a pattern low in the range can take any pitch class, one at the top cannot; the octave
        // clamp is what stops a randomise from writing notes that would be drawn but never heard. Roll every grid,
        // scale and density, and both registers, on every seed.
        let mut top = [Step::rest(); 16];
        for step in &mut top {
            *step = Step::note(Pitch::A, 5);
        }
        for grid in Grid::ALL {
            let sources = [pattern().with_grid(grid), Pattern::from_steps_in(grid, top)];
            for source in sources {
                for scale in Scale::ALL {
                    for seed in 0..16 {
                        for density in [0.0, 0.25, 0.5, 0.75, 1.0] {
                            let after = randomised(source, seed, density, scale);
                            for step in after.steps[..after.len()].iter().filter(|step| step.on) {
                                let midi = step.midi();
                                assert!(
                                    (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                    "{grid:?} {scale:?} seed {seed} density {density}: MIDI {midi} outside {NOTE_LOW}..={NOTE_HIGH}"
                                );
                                assert!(
                                    step.audible(),
                                    "seed {seed} wrote a silent note: {step:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_scale_limits_the_notes_it_can_write() {
        for scale in Scale::ALL {
            for seed in 0..32 {
                let after = randomised(pattern(), seed, DEFAULT_DENSITY, scale);
                for step in after.steps.iter().filter(|step| step.on) {
                    let semitone = step.pitch.semitones();
                    assert!(
                        scale.members().contains(&semitone),
                        "{scale:?} wrote {semitone} on seed {seed}"
                    );
                }
            }
        }
    }

    #[test]
    fn density_sets_how_many_steps_land_on() {
        let count = |density: f32| {
            randomised(pattern(), 21, density, Scale::Chromatic)
                .steps
                .iter()
                .filter(|step| step.on)
                .count()
        };
        assert_eq!(count(0.0), 1, "the guaranteed step, and nothing else");
        assert_eq!(
            count(1.0),
            Grid::Sixteenth.steps_per_bar(),
            "every step sounds"
        );
        assert!(count(0.25) < count(0.5), "a thinner setting is thinner");
        assert!(count(0.5) < count(0.75));
    }

    #[test]
    fn the_same_seed_and_settings_give_the_same_pattern() {
        assert_eq!(roll(42), roll(42));
        assert_ne!(roll(42), roll(43));
        // Settings are part of the roll, not decoration.
        assert_ne!(
            randomised(pattern(), 42, 0.5, Scale::Chromatic),
            randomised(pattern(), 42, 0.5, Scale::Minor),
        );
        assert_ne!(
            randomised(pattern(), 42, 0.5, Scale::Chromatic),
            randomised(pattern(), 42, 0.9, Scale::Chromatic),
        );
    }

    #[test]
    fn an_empty_pattern_comes_back_as_a_pattern() {
        // A jump start from silence: the whole point is that something comes out, even at zero density.
        for density in [0.0, DEFAULT_DENSITY, 1.0] {
            let after = randomised(Pattern::empty(), 11, density, Scale::MinorPentatonic);
            assert!(
                after.steps.iter().any(|step| step.on),
                "still silent at {density}"
            );
            assert!(
                after
                    .steps
                    .iter()
                    .filter(|step| step.on)
                    .all(|step| step.audible())
            );
        }
    }

    #[test]
    fn a_note_at_the_top_of_the_range_is_pulled_down_rather_than_silenced() {
        // Every step sits at the top of the range, so a pitch class that would overshoot must be moved down an octave —
        // for every seed, not just the one that happens to be lucky.
        let mut steps = [Step::rest(); 16];
        for step in &mut steps {
            *step = Step::note(Pitch::B, 5); // the highest note there is
        }
        for seed in 0..64 {
            let after = randomised(
                Pattern::from_steps(steps),
                seed,
                DEFAULT_DENSITY,
                Scale::Chromatic,
            );
            for step in after.steps.iter().filter(|step| step.on) {
                assert!(step.audible(), "seed {seed} left a silent note: {step:?}");
            }
        }
    }

    #[test]
    fn a_zero_seed_still_randomises() {
        // Zero is xorshift's fixed point; the panel seeds from the clock, but a zero must not collapse to a constant.
        assert_ne!(roll(0), pattern(), "a zero seed randomised nothing");
        assert_ne!(roll(0), roll(1));
    }

    #[test]
    fn a_shuffled_mapping_is_a_seeded_permutation_of_the_sixteen_voices() {
        let mapping = shuffled_mapping(0x5EED);
        assert_eq!(
            mapping,
            shuffled_mapping(0x5EED),
            "the same seed gives the same permutation"
        );
        let mut seen = 0u32;
        for drum in mapping {
            let bit = 1u32 << drum.index();
            assert_eq!(seen & bit, 0, "a voice appears twice in the mapping");
            seen |= bit;
        }
        assert_eq!(seen, u32::from(u16::MAX), "all sixteen voices appear once");

        // Different seeds do not stick on one permutation, and every one is still a permutation.
        assert_ne!(
            shuffled_mapping(1),
            shuffled_mapping(2),
            "different seeds gave the same mapping"
        );
        assert!(
            (0..16u64).any(|seed| shuffled_mapping(seed) != Drum::identity_mapping()),
            "every seed left the mapping as the identity"
        );
        for seed in 0..16u64 {
            let mapping = shuffled_mapping(seed);
            let mut seen = 0u32;
            for drum in mapping {
                let bit = 1u32 << drum.index();
                assert_eq!(seen & bit, 0, "seed {seed} repeated a voice");
                seen |= bit;
            }
            assert_eq!(seen, u32::from(u16::MAX), "seed {seed} dropped a voice");
        }
    }

    /// A reroll keeps the bar it was given: the grid decides how many steps are rolled, and nothing outside the bar is
    /// written. A randomise that quietly returned a sixteenth pattern would shrink a thirty-second one on the press.
    #[test]
    fn a_reroll_keeps_the_grid_and_rolls_only_the_bar() {
        for grid in Grid::ALL {
            let source = Pattern::empty_in(grid);
            let after = randomised(source, 5, 1.0, Scale::Chromatic);
            assert_eq!(
                after.grid,
                grid,
                "{} came back as another grid",
                grid.name()
            );
            assert_eq!(after.len(), source.len(), "{} changed length", grid.name());
            assert!(
                after.iter().all(|step| step.on),
                "{}: every step of the bar sounds at full density",
                grid.name()
            );
            assert!(
                after.steps[source.len()..].iter().all(|step| !step.on),
                "{}: nothing above the bar was written",
                grid.name()
            );
        }
    }
    /// A reroll must not lose the steps a narrower grid is holding: they are music the player wrote, and the press that
    /// makes new notes is not a press that throws the old ones away.
    #[test]
    fn a_reroll_keeps_the_steps_a_narrow_grid_is_holding() {
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        steps[20] = Step::note(Pitch::C, 2);
        let wide = Pattern::from_steps_in(Grid::ThirtySecond, steps);
        let narrow = wide.with_grid(Grid::EighthTriplet);

        let after = randomised(narrow, 7, DEFAULT_DENSITY, Scale::Chromatic);

        assert_eq!(after.grid, Grid::EighthTriplet, "the grid is kept");
        assert!(
            after.steps[20].on,
            "a reroll must not lose a note the bar is holding"
        );
        assert!(
            after.with_grid(Grid::ThirtySecond).steps[20].on,
            "and widening brings it back"
        );
    }
    /// A `REPEAT RANDOM` roll keeps the bar it was given and rolls only the bar's own steps: every rolled trigger is
    /// one of the slice notes, and a note held outside a narrower bar is left alone.
    #[test]
    fn a_slice_reroll_keeps_the_grid_and_the_notes_outside_the_bar() {
        for grid in Grid::ALL {
            let n = grid.steps_per_bar();
            let source = Pattern::empty_in(grid);
            for seed in 0..32 {
                let after = rerolled_slices(source, seed, 1.0, n);
                assert_eq!(
                    after.grid,
                    grid,
                    "{} came back as another grid",
                    grid.name()
                );
                assert_eq!(after.len(), source.len(), "{} changed length", grid.name());
                for note in after.notes() {
                    let midi = note.midi();
                    assert!(
                        (i32::from(SLICE_BASE)..i32::from(SLICE_BASE) + n as i32).contains(&midi),
                        "{}: seed {seed} rolled MIDI {midi} outside the {n} slices",
                        grid.name()
                    );
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi) && note.audible(),
                        "{}: seed {seed} rolled a silent slice note: {note:?}",
                        grid.name()
                    );
                    assert!(
                        usize::from(note.start) < n,
                        "{}: seed {seed} started a trigger outside the bar",
                        grid.name()
                    );
                }
            }
        }
        let mut wide = Pattern::empty_in(Grid::ThirtySecond);
        wide.add_note(Note::new(Pitch::C, 3, DEFAULT_VELOCITY, false, 20, 1))
            .expect("room");
        let narrow = wide.with_grid(Grid::EighthTriplet);
        let after = rerolled_slices(narrow, 7, 1.0, Grid::EighthTriplet.steps_per_bar());
        assert!(
            after.notes().any(|note| note.start == 20),
            "a note held outside a narrower bar must survive"
        );
    }

    /// A partial roll keeps every note it does not touch, so a note a grid change left out of range is squashed back
    /// onto the slice rows rather than staying silent.
    #[test]
    fn a_slice_reroll_squashes_kept_out_of_range_notes_onto_the_slice_rows() {
        let mut wide = Pattern::empty_in(Grid::ThirtySecond);
        let (pitch, octave) = crate::ui::edit::from_midi_note(SLICE_BASE + 20);
        wide.add_note(Note::new(pitch, octave, DEFAULT_VELOCITY, false, 0, 1))
            .expect("room");
        let narrow = wide.with_grid(Grid::Sixteenth);
        // AMOUNT 0 keeps every note; the clamp alone must bring slice 20 back onto the sixteen slices.
        let after = rerolled_slices(narrow, 7, 0.0, Grid::Sixteenth.steps_per_bar());
        for note in after.notes() {
            let midi = note.midi();
            assert!(
                (i32::from(SLICE_BASE)
                    ..i32::from(SLICE_BASE) + Grid::Sixteenth.steps_per_bar() as i32)
                    .contains(&midi),
                "a kept note outside the slices was not squashed: MIDI {midi}"
            );
        }
    }

    /// A partial `AMOUNT` is a per-step probability, not all or nothing: some steps keep the trigger they had and
    /// others are re-decided.
    #[test]
    fn a_partial_slice_reroll_keeps_the_steps_it_does_not_touch() {
        // Every step of a sixteenth bar holds a different slice, so a kept step is visible in its note.
        let mut source = Pattern::empty();
        for at in 0..16u8 {
            let (pitch, octave) = crate::ui::edit::from_midi_note(SLICE_BASE + at);
            source
                .add_note(Note::new(pitch, octave, DEFAULT_VELOCITY, false, at, 1))
                .expect("room");
        }
        let at = |pattern: &Pattern, cell: usize| {
            pattern
                .notes()
                .find(|note| usize::from(note.start) == cell)
                .copied()
        };
        let mut kept = 0;
        let mut moved = 0;
        for seed in 0..64 {
            let after = rerolled_slices(source, seed, 0.5, 16);
            for cell in 0..16 {
                if at(&after, cell) == at(&source, cell) {
                    kept += 1;
                } else {
                    moved += 1;
                }
            }
        }
        assert!(kept > 0, "a partial AMOUNT keeps some steps as they were");
        assert!(moved > 0, "and re-decides others");
    }

    #[test]
    fn randomised_chords_is_deterministic_and_honours_density_and_scale() {
        let count_chords = |seed: u64, density: f32, scale: Scale| {
            let after = randomised_chords(pattern(), seed, density, scale);
            let mut starts: Vec<u8> = after.notes().map(|note| note.start).collect();
            starts.sort_unstable();
            starts.dedup();
            starts.len()
        };
        let base = randomised_chords(pattern(), 42, 0.5, Scale::Chromatic);
        assert_eq!(
            base,
            randomised_chords(pattern(), 42, 0.5, Scale::Chromatic),
            "the same seed and settings give the same progression"
        );
        assert_ne!(
            randomised_chords(pattern(), 42, 0.5, Scale::Chromatic),
            randomised_chords(pattern(), 42, 0.5, Scale::Minor),
            "the scale shapes the chords"
        );
        let rolls: Vec<Pattern> = (0..12)
            .map(|seed| randomised_chords(pattern(), seed, 0.5, Scale::Major))
            .collect();
        assert!(
            rolls.windows(2).any(|pair| pair[0] != pair[1]),
            "different seeds should vary the roll"
        );
        assert_eq!(
            count_chords(21, 0.0, Scale::Chromatic),
            2,
            "sparse: two chords"
        );
        assert_eq!(
            count_chords(21, 0.5, Scale::Chromatic),
            4,
            "medium: four chords"
        );
        assert_eq!(
            count_chords(21, 2.0 / 3.0, Scale::Chromatic),
            8,
            "from two thirds: eight chords"
        );
        assert_eq!(
            count_chords(21, 1.0, Scale::Chromatic),
            pattern().len(),
            "full density fills the grid with one chord per cell"
        );
    }

    #[test]
    fn randomised_chords_density_curve_reaches_the_grid_and_clamps() {
        let count = |source: Pattern, seed: u64, density: f32| {
            let after = randomised_chords(source, seed, density, Scale::Major);
            let mut starts: Vec<u8> = after.notes().map(|note| note.start).collect();
            starts.sort_unstable();
            starts.dedup();
            starts.len()
        };
        for grid in Grid::ALL {
            let len = grid.steps_per_bar();
            let source = Pattern::empty_in(grid);
            assert_eq!(count(source, 21, 0.0), 2, "{grid:?}: sparse tier");
            assert_eq!(count(source, 21, 0.2), 2, "{grid:?}: below one third");
            assert_eq!(count(source, 21, 0.5), 4, "{grid:?}: medium tier");
            assert_eq!(
                count(source, 21, 2.0 / 3.0),
                8,
                "{grid:?}: eight chords from two thirds"
            );
            assert_eq!(count(source, 21, 1.0), len, "{grid:?}: one chord per cell");
            assert_eq!(count(source, 21, 2.0), len, "{grid:?}: clamps above 1");
            assert_eq!(count(source, 21, -1.0), 2, "{grid:?}: clamps below 0");
            for seed in 0..8 {
                let mut previous = 0;
                for density in [0.0, 0.2, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75, 0.9, 1.0] {
                    let chords = count(source, seed, density);
                    assert!(
                        (1..=len).contains(&chords),
                        "{grid:?} seed {seed} density {density}: {chords} chords in a {len}-cell bar"
                    );
                    assert!(
                        chords >= previous,
                        "{grid:?} seed {seed}: chord count fell at density {density}"
                    );
                    previous = chords;
                }
            }
        }
    }

    #[test]
    fn randomised_chords_at_full_density_fills_every_cell_within_max_notes() {
        use acid_core::pattern::MAX_NOTES;

        for grid in Grid::ALL {
            let len = grid.steps_per_bar();
            let after = randomised_chords(Pattern::empty_in(grid), 21, 1.0, Scale::Major);
            assert!(
                after.note_count() <= MAX_NOTES,
                "{grid:?}: {} notes overflow MAX_NOTES",
                after.note_count()
            );
            assert_eq!(
                after.note_count(),
                3 * len,
                "{grid:?}: one triad per cell at full density"
            );
            for at in 0..len {
                let chord: Vec<_> = after
                    .notes()
                    .filter(|note| usize::from(note.start) == at)
                    .collect();
                assert_eq!(
                    chord.len(),
                    3,
                    "{grid:?}: cell {at} holds {} notes, not a triad",
                    chord.len()
                );
                assert!(
                    chord.iter().all(|note| note.length == 1),
                    "{grid:?}: cell {at}'s chord does not fill one cell"
                );
            }
        }
    }

    #[test]
    fn randomised_chords_tiles_the_bar_with_three_note_chords_in_scale() {
        let base = pattern();
        for grid in Grid::ALL {
            let source = base.with_grid(grid);
            for scale in Scale::ALL {
                for seed in 0..12 {
                    for density in [0.0, 0.25, 0.5, 0.9, 1.0] {
                        let after = randomised_chords(source, seed, density, scale);
                        assert_eq!(
                            after.steps, source.steps,
                            "a chord roll leaves the steps alone"
                        );
                        assert_eq!(after.grid, source.grid, "the grid is kept");
                        let len = after.len();
                        let mut by_start: std::collections::BTreeMap<u8, Vec<Note>> =
                            std::collections::BTreeMap::new();
                        for note in after.notes() {
                            let midi = note.midi();
                            assert!(usize::from(note.start) < len, "a chord starts in the bar");
                            assert!(note.length >= 1, "every chord holds at least one cell");
                            assert_eq!(note.velocity, DEFAULT_VELOCITY);
                            assert!(!note.accent);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi) && note.audible(),
                                "{grid:?}, seed {seed}, {scale:?}: voicing MIDI {midi} is out of range"
                            );
                            assert!(
                                scale.members().contains(&note.pitch.semitones()),
                                "{grid:?}, seed {seed}, {scale:?}: {} left the scale",
                                note.pitch.semitones()
                            );
                            by_start.entry(note.start).or_default().push(*note);
                        }
                        assert!(!by_start.is_empty(), "at least one chord lands");
                        let mut expected_start = 0usize;
                        for (start, notes) in &by_start {
                            assert_eq!(
                                usize::from(*start),
                                expected_start,
                                "chords tile from column 0"
                            );
                            assert_eq!(notes.len(), 3, "every chord is a triad");
                            let length = notes[0].length;
                            assert!(notes.iter().all(|note| note.length == length));
                            expected_start += usize::from(length);
                            let mut midis: Vec<i32> = notes.iter().map(Note::midi).collect();
                            midis.sort_unstable();
                            midis.dedup();
                            assert_eq!(midis.len(), 3, "chord tones are distinct");
                        }
                        assert_eq!(expected_start, len, "the chords fill the bar");
                    }
                }
            }
        }
    }

    #[test]
    fn randomised_chords_keep_held_notes_outside_a_narrow_bar() {
        let mut source = Pattern::empty_in(Grid::ThirtySecond);
        source
            .add_note(Note::new(Pitch::C, 2, 100, false, 20, 2))
            .expect("room");
        let narrow = source.with_grid(Grid::EighthTriplet);
        let after = randomised_chords(narrow, 5, 0.5, Scale::Major);
        assert!(
            after
                .notes()
                .any(|note| note.start == 20 && note.midi() == 36),
            "a held note outside the bar must survive"
        );
    }

    #[test]
    fn randomised_chords_move_smoothly_between_chords() {
        for profile in 0..12u64 {
            let after = randomised_chords(pattern(), profile, 0.5, Scale::Major);
            let mut centers: Vec<f32> = Vec::new();
            let mut starts: Vec<u8> = after.notes().map(|note| note.start).collect();
            starts.sort_unstable();
            starts.dedup();
            for start in starts {
                let midis: Vec<i32> = after
                    .notes()
                    .filter(|note| note.start == start)
                    .map(Note::midi)
                    .collect();
                centers.push(midis.iter().sum::<i32>() as f32 / midis.len() as f32);
            }
            for pair in centers.windows(2) {
                assert!(
                    (pair[1] - pair[0]).abs() <= 12.0,
                    "seed profile {profile} jumped {:.1} semitones",
                    (pair[1] - pair[0]).abs()
                );
            }
        }
    }

    #[test]
    fn random_mode_is_a_catalogue_with_poly_as_its_default() {
        assert_eq!(RandomMode::default(), RandomMode::Poly);
        assert_eq!(RandomMode::ALL.len(), 2);
        for (index, mode) in RandomMode::ALL.iter().enumerate() {
            assert_eq!(mode.index(), index, "{mode:?} is at its own index");
            assert_eq!(RandomMode::from_index(index), *mode);
        }
        assert_eq!(
            RandomMode::from_index(99),
            *RandomMode::ALL.last().unwrap(),
            "an index past the catalogue clamps to the last"
        );
        assert!(!RandomMode::Poly.mono());
        assert!(RandomMode::Mono.mono());
        for mode in RandomMode::ALL {
            assert_eq!(RandomMode::from_mono(mode.mono()), mode);
            assert_eq!(mode.lit(), mode.mono());
            assert!(mode.label().is_ascii());
            assert!(!mode.label().is_empty());
        }
        assert_eq!(RandomMode::Poly.label(), "POLY");
        assert_eq!(RandomMode::Mono.label(), "MONO");
        assert!(!RandomMode::Poly.lit());
        assert!(RandomMode::Mono.lit());
        assert_eq!(RandomMode::Poly.other(), RandomMode::Mono);
        assert_eq!(RandomMode::Mono.other(), RandomMode::Poly);
    }

    #[test]
    fn randomised_mono_is_deterministic_and_honours_density_and_scale() {
        let base = randomised_mono(pattern(), 42, 0.5, Scale::Chromatic);
        assert_eq!(
            base,
            randomised_mono(pattern(), 42, 0.5, Scale::Chromatic),
            "the same seed and settings give the same line"
        );
        assert_ne!(
            base,
            randomised_mono(pattern(), 43, 0.5, Scale::Chromatic),
            "different seeds should vary the roll"
        );
        assert_ne!(
            randomised_mono(pattern(), 42, 0.5, Scale::Chromatic),
            randomised_mono(pattern(), 42, 0.5, Scale::Minor),
            "the scale shapes the line"
        );
        assert_ne!(
            randomised_mono(pattern(), 42, 0.5, Scale::Chromatic),
            randomised_mono(pattern(), 42, 0.75, Scale::Chromatic),
            "the density shapes the line"
        );
    }

    #[test]
    fn randomised_mono_writes_one_cell_non_overlapping_notes_in_scale_and_range() {
        let source = pattern();
        for grid in Grid::ALL {
            let source = source.with_grid(grid);
            for scale in Scale::ALL {
                for seed in 0..24 {
                    for density in [0.0, 0.35, 0.5, 1.0] {
                        let after = randomised_mono(source, seed, density, scale);
                        assert_eq!(after.grid, grid, "the grid is kept");
                        assert_eq!(after.len(), source.len(), "the bar length is kept");
                        assert_eq!(after.steps, source.steps, "the step half is untouched");
                        let mut starts = std::collections::BTreeSet::new();
                        let mut count = 0usize;
                        for note in after
                            .notes()
                            .filter(|note| usize::from(note.start) < after.len())
                        {
                            assert_eq!(
                                note.length, 1,
                                "seed {seed}: mono note spans cells: {note:?}"
                            );
                            assert_eq!(note.velocity, DEFAULT_VELOCITY);
                            assert!(!note.accent);
                            assert!(note.audible(), "seed {seed}: wrote silent note {note:?}");
                            let midi = note.midi();
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "seed {seed}: MIDI {midi} outside {NOTE_LOW}..={NOTE_HIGH}"
                            );
                            assert!(
                                (36..=59).contains(&midi),
                                "seed {seed}: MIDI {midi} outside C2-B3"
                            );
                            assert!(
                                scale.members().contains(&note.pitch.semitones()),
                                "seed {seed}, {scale:?}: {} left the scale",
                                note.pitch.semitones()
                            );
                            assert!(
                                starts.insert(note.start),
                                "seed {seed}: two notes start on cell {}",
                                note.start
                            );
                            count += 1;
                        }
                        assert!(count >= 1, "density {density}: at least one note lands");
                    }
                }
            }
        }
    }

    #[test]
    fn randomised_mono_density_sets_how_many_cells_sound() {
        let len = pattern().len();
        let count = |density: f32| {
            randomised_mono(pattern(), 21, density, Scale::Chromatic)
                .notes()
                .filter(|note| usize::from(note.start) < len)
                .count()
        };
        assert_eq!(count(0.0), 1, "the guaranteed note, and nothing else");
        let zero = randomised_mono(pattern(), 21, 0.0, Scale::Chromatic);
        let note = zero.notes().next().expect("a guaranteed note");
        assert_eq!(note.start, 0, "the guaranteed note sits on the first cell");
        assert_eq!(count(1.0), len, "every cell sounds");
        let full = randomised_mono(pattern(), 21, 1.0, Scale::Chromatic);
        for at in 0..len {
            assert!(
                full.notes().any(|note| usize::from(note.start) == at),
                "cell {at} is silent at full density"
            );
        }
        assert!(count(0.25) < count(0.5), "a thinner setting is thinner");
        assert!(count(0.5) < count(0.75));
    }

    #[test]
    fn randomised_mono_keeps_held_notes_outside_a_narrow_bar() {
        let mut wide = Pattern::empty_in(Grid::ThirtySecond);
        wide.add_note(Note::new(Pitch::C, 2, 100, false, 20, 2))
            .expect("room for a note");
        let narrow = wide.with_grid(Grid::EighthTriplet);
        let after = randomised_mono(narrow, 5, 0.5, Scale::Major);
        assert!(
            after
                .notes()
                .any(|note| note.start == 20 && note.midi() == 36 && note.length == 2),
            "a held note outside the bar must survive"
        );
        for note in after
            .notes()
            .filter(|note| usize::from(note.start) < after.len())
        {
            assert_eq!(note.length, 1, "in-bar notes are single-cell");
        }
    }

    #[test]
    fn randomised_mono_lands_even_when_the_note_table_is_full_of_held_notes() {
        let mut full = Pattern::empty_in(Grid::ThirtySecond);
        for index in 0..acid_core::pattern::MAX_NOTES {
            full.add_note(Note::new(
                Pitch::C,
                2,
                100,
                false,
                20 + (index % 12) as u8,
                1,
            ))
            .expect("fills the table with held notes");
        }
        let narrow = full.with_grid(Grid::EighthTriplet);
        let zero = randomised_mono(narrow, 7, 0.0, Scale::Chromatic);
        assert!(
            zero.notes().any(|note| note.start == 0),
            "the guaranteed note lands even when the table is full"
        );
        let one = randomised_mono(narrow, 7, 1.0, Scale::Chromatic);
        for at in 0..one.len() as u8 {
            assert!(
                one.notes()
                    .any(|note| note.start == at && usize::from(note.start) < one.len()),
                "cell {at} is silent at full density with a full table"
            );
        }
    }

    #[test]
    fn randomised_mono_from_an_empty_pattern_comes_back_with_a_note() {
        for grid in Grid::ALL {
            for density in [0.0, 0.5, 1.0] {
                let after =
                    randomised_mono(Pattern::empty_in(grid), 11, density, Scale::MinorPentatonic);
                assert_eq!(after.grid, grid, "the grid is kept");
                assert!(
                    after
                        .notes()
                        .any(|note| usize::from(note.start) < after.len()),
                    "{grid:?} at {density}: still silent"
                );
            }
        }
    }

    #[test]
    fn randomised_slices_fills_one_cell_slice_notes_in_range() {
        for grid in Grid::ALL {
            let source = Pattern::empty_in(grid);
            let n = grid.steps_per_bar();
            for seed in 0..12 {
                for density in [0.0, 0.25, 0.5, 0.9, 1.0] {
                    let after = randomised_slices(source, seed, density, n);
                    assert_eq!(after.grid, grid, "{grid:?}: the grid is kept");
                    for note in after.notes() {
                        assert!(
                            usize::from(note.start) < after.len(),
                            "a note starts in the bar"
                        );
                        assert_eq!(note.length, 1, "every slice note is one cell");
                        let midi = note.midi();
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi) && note.audible(),
                            "seed {seed}: wrote silent slice note {note:?}"
                        );
                        let slice = midi - i32::from(SLICE_BASE);
                        assert!(
                            (0..n as i32).contains(&slice),
                            "seed {seed}: slice {slice} outside 0..{n}"
                        );
                        assert_eq!(note.velocity, DEFAULT_VELOCITY);
                        assert!(!note.accent);
                    }
                    assert!(
                        after
                            .notes()
                            .any(|note| usize::from(note.start) < after.len()),
                        "density {density}: at least one slice sounds"
                    );
                }
            }
        }
    }

    /// A drum bar with every voice in play at some point, accents on a spread of strikes, so survival has something to
    /// prove.
    fn hit_pattern() -> Pattern {
        let mut steps = [Step::rest(); 16];
        for (at, step) in steps.iter_mut().enumerate() {
            let mut one = Step::note(Pitch::D, 2);
            one.velocity = 50 + at as u8;
            one.accent = at % 2 == 0;
            one.slide = at % 3 == 0;
            one.length = 1 + (at % 2) as u8;
            one.hit(Drum::Kick, at % 2 == 0 && at != 0);
            one.hit(Drum::Snare, at % 3 == 0);
            one.hit(Drum::Shaker, true);
            one.hit(Drum::ALL[at], at % 4 == 0 && at != 0);
            *step = one;
        }
        Pattern::from_steps_in(Grid::Sixteenth, steps)
    }

    #[test]
    fn randomised_hits_is_deterministic_and_bounds_density() {
        let source = Pattern::empty();
        let base = randomised_hits(source, 42, 0.5);
        assert_eq!(
            base,
            randomised_hits(source, 42, 0.5),
            "the same seed and density reproduce the roll"
        );
        assert_ne!(
            base,
            randomised_hits(source, 43, 0.5),
            "a different seed rolls a different bar"
        );
        assert_ne!(
            base,
            randomised_hits(source, 42, 0.9),
            "density is part of the roll"
        );

        // Density 0 still leaves the one guaranteed plain KICK on step 0 and nothing else.
        let zero = randomised_hits(hit_pattern(), 42, 0.0);
        assert_eq!(zero.steps[0].hits, Drum::Kick.bit());
        assert_eq!(zero.steps[0].accents, 0, "the guaranteed hit is plain");
        assert!(zero.steps[0].on);
        for step in &zero.steps[1..zero.len()] {
            assert_eq!(step.hits, 0);
            assert_eq!(step.accents, 0);
            assert!(!step.on);
        }

        // Density 1 strikes every voice on every step of the bar.
        let one = randomised_hits(source, 42, 1.0);
        for step in &one.steps[..one.len()] {
            assert_eq!(step.hits, u16::MAX);
            assert!(step.on);
        }

        // A fuller setting fills more cells.
        let count = |density: f32| {
            randomised_hits(source, 21, density).steps[..source.len()]
                .iter()
                .map(|step| step.hits.count_ones())
                .sum::<u32>()
        };
        assert!(count(0.25) < count(0.5));
        assert!(count(0.5) < count(0.75));
    }

    #[test]
    fn randomised_hits_keeps_surviving_accents_and_clears_the_rest() {
        for seed in 0..16 {
            for density in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let before = hit_pattern();
                let after = randomised_hits(before, seed, density);
                for (old, new) in before.steps[..before.len()]
                    .iter()
                    .zip(&after.steps[..before.len()])
                {
                    assert_eq!(new.on, new.hits != 0, "seed {seed} density {density}");
                    for drum in Drum::ALL {
                        let bit = drum.bit();
                        let struck = new.hits & bit != 0;
                        let kept = struck && old.hits & old.accents & bit != 0;
                        assert_eq!(
                            new.accents & bit != 0,
                            kept,
                            "seed {seed} density {density} {drum:?}: accent survival"
                        );
                    }
                    assert_eq!(
                        new.accents & !new.hits,
                        0,
                        "seed {seed} density {density}: accent without a hit"
                    );
                }
            }
        }
    }

    #[test]
    fn randomised_hits_preserves_303_fields_and_steps_outside_the_bar() {
        for grid in Grid::ALL {
            let source = hit_pattern().with_grid(grid);
            let after = randomised_hits(source, 7, 0.5);
            assert_eq!(after.grid, grid, "{grid:?}: the grid is kept");
            for (old, new) in source.steps[..source.len()]
                .iter()
                .zip(&after.steps[..source.len()])
            {
                assert_eq!(new.pitch, old.pitch, "{grid:?}: pitch preserved");
                assert_eq!(
                    new.octave_offset, old.octave_offset,
                    "{grid:?}: octave preserved"
                );
                assert_eq!(new.accent, old.accent, "{grid:?}: step accent preserved");
                assert_eq!(new.slide, old.slide, "{grid:?}: slide preserved");
                assert_eq!(new.velocity, old.velocity, "{grid:?}: velocity preserved");
                assert_eq!(new.length, old.length, "{grid:?}: length preserved");
            }
            for (old, new) in source.steps[source.len()..PATTERN_SLOTS]
                .iter()
                .zip(&after.steps[source.len()..PATTERN_SLOTS])
            {
                assert_eq!(new, old, "{grid:?}: a held step outside the bar moved");
            }
        }

        // A hit held outside a narrower bar is left alone.
        let mut wide = hit_pattern().with_grid(Grid::ThirtySecond);
        wide.steps[20].hit(Drum::Clap, true);
        let held = wide.steps[20];
        let narrow = wide.with_grid(Grid::Sixteenth);
        let after = randomised_hits(narrow, 9, 0.5);
        assert_eq!(
            (
                after.steps[20].hits,
                after.steps[20].accents,
                after.steps[20].on
            ),
            (held.hits, held.accents, held.on),
            "a hit outside the rolled bar must survive"
        );
    }

    #[test]
    fn a_key_limits_random_notes_to_its_pitch_classes() {
        let keys = [
            SongKey {
                root: Pitch::C,
                mode: KeyMode::Major,
            },
            SongKey {
                root: Pitch::FSharp,
                mode: KeyMode::Minor,
            },
            SongKey {
                root: Pitch::A,
                mode: KeyMode::Minor,
            },
        ];
        for key in keys {
            let set = PitchSet::of_key(key);
            for seed in 0..24 {
                let after = randomised(Pattern::empty(), seed, 1.0, set);
                for step in after.steps[..after.len()].iter().filter(|step| step.on) {
                    assert!(
                        set.contains(step.midi()),
                        "{} seed {seed}: MIDI {} is outside the key",
                        key.label(),
                        step.midi()
                    );
                }
            }
        }
    }

    #[test]
    fn randomised_mono_in_a_minor_stays_in_range_and_in_key() {
        let key = SongKey {
            root: Pitch::A,
            mode: KeyMode::Minor,
        };
        let set = PitchSet::of_key(key);
        for seed in 0..24 {
            let after = randomised_mono(Pattern::empty(), seed, 0.75, set);
            assert!(
                after.notes().any(|note| note.start < 16),
                "seed {seed}: at least one note lands in the bar"
            );
            for note in after.notes() {
                let midi = note.midi();
                assert!(
                    (36..=59).contains(&midi),
                    "seed {seed}: MIDI {midi} outside C2-B3"
                );
                assert!(
                    set.contains(midi),
                    "seed {seed}: MIDI {midi} outside A minor"
                );
            }
        }
    }

    #[test]
    fn randomised_chords_in_a_minor_uses_natural_minor_triads() {
        use std::collections::BTreeMap;

        let key = SongKey {
            root: Pitch::A,
            mode: KeyMode::Minor,
        };
        let set = PitchSet::of_key(key);
        let triads: [[u8; 3]; 7] = [
            [9, 0, 4],  // A C E
            [11, 2, 5], // B D F
            [0, 4, 7],  // C E G
            [2, 5, 9],  // D F A
            [4, 7, 11], // E G B
            [5, 9, 0],  // F A C
            [7, 11, 2], // G B D
        ];
        for seed in 0..8 {
            for density in [0.0, 0.5, 1.0] {
                let after = randomised_chords(Pattern::empty(), seed, density, set);
                let mut by_start: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
                for note in after.notes() {
                    let midi = note.midi();
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi) && note.audible(),
                        "seed {seed} density {density}: MIDI {midi} is out of range"
                    );
                    assert!(
                        set.contains(midi),
                        "seed {seed} density {density}: MIDI {midi} is outside A minor"
                    );
                    by_start
                        .entry(note.start)
                        .or_default()
                        .push(note.pitch.semitones() % 12);
                }
                assert!(
                    !by_start.is_empty(),
                    "seed {seed}: at least one chord lands"
                );
                for (start, mut chord) in by_start {
                    chord.sort_unstable();
                    assert_eq!(
                        chord.len(),
                        3,
                        "seed {seed} density {density} start {start}: not a triad"
                    );
                    let mut sorted: Vec<Vec<u8>> = triads
                        .iter()
                        .map(|triad| {
                            let mut triad = triad.to_vec();
                            triad.sort_unstable();
                            triad
                        })
                        .collect();
                    sorted.sort_unstable();
                    assert!(
                        sorted.contains(&chord),
                        "seed {seed} density {density} start {start}: {chord:?} is not a diatonic A minor triad"
                    );
                }
            }
        }
    }

    #[test]
    fn a_c_rooted_scale_roll_matches_the_pinned_pre_key_pattern() {
        // Pinned against the pattern this exact seed produced before the root-aware change: root C (KEY off) must
        // roll the steps it always did, byte for byte.
        let after = randomised(Pattern::empty(), 42, 0.75, Scale::Minor);
        let expected = [
            (true, 0u8),
            (false, 10),
            (true, 10),
            (true, 5),
            (true, 2),
            (true, 8),
            (true, 2),
            (false, 3),
            (false, 2),
            (true, 10),
            (true, 2),
            (true, 3),
            (true, 3),
            (false, 3),
            (true, 8),
            (true, 10),
        ];
        assert_eq!(after.len(), expected.len());
        for (index, (on, pitch_class)) in expected.into_iter().enumerate() {
            assert_eq!(after.steps[index].on, on, "on at step {index}");
            assert_eq!(
                after.steps[index].pitch.semitones(),
                pitch_class,
                "pitch at step {index}"
            );
            assert_eq!(
                after.steps[index].octave_offset, 0,
                "octave at step {index}"
            );
        }
        for step in &after.steps[expected.len()..] {
            assert_eq!(*step, Step::rest(), "steps above the bar are rests");
        }
    }
}
