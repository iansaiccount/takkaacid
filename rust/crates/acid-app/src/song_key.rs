//! The song-wide key: `OFF` plus the 24 Major/Minor keys, and the root-aware pitch sets that snap and draw from them.
//!
//! One catalogue for the top band's `KEY` picker, the save file's byte and every played-note snap. The order is the
//! picker order and the save byte order — root chromatic, Major then Minor per root — and the byte numbers are pinned in
//! tests so a reorder cannot silently re-mean a song a player saved.

use acid_core::pattern::Pattern;
use acid_core::pitch::Pitch;

use crate::ui::scale::Scale;

/// How many roots the key picker offers: every pitch class below the octave note `CHigh`.
const ROOT_COUNT: usize = Pitch::CHigh.semitones() as usize;

/// How many keys the picker offers: one root per pitch class, Major and Minor each.
const KEY_COUNT: usize = ROOT_COUNT * KeyMode::ALL.len();

/// The note names of the twelve roots, indexed by pitch class. ASCII, `#` for sharp.
const ROOT_NAMES: [&str; ROOT_COUNT] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The `index`-th root in `Pitch::ALL`: the pitches below `CHigh`, in catalogue order.
///
/// Selecting by semitone rather than by position keeps the roots right wherever `CHigh` sits in the pitch catalogue.
const fn root_at(index: usize) -> Pitch {
    let mut seen = 0;
    let mut at = 0;
    while at < Pitch::ALL.len() {
        if (Pitch::ALL[at].semitones() as usize) < ROOT_COUNT {
            if seen == index {
                return Pitch::ALL[at];
            }
            seen += 1;
        }
        at += 1;
    }
    Pitch::C
}

/// The mode half of a key: a major or a natural minor scale.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    /// Every mode, in the picker's order: Major before Minor for each root.
    pub const ALL: [KeyMode; 2] = [KeyMode::Major, KeyMode::Minor];

    /// Where this mode sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every mode is in ALL")
    }

    /// The mode at `index`, clamped to the last mode.
    pub fn from_index(index: usize) -> KeyMode {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The mode's short face name, ASCII.
    pub fn label(self) -> &'static str {
        match self {
            KeyMode::Major => "MAJ",
            KeyMode::Minor => "MIN",
        }
    }

    /// The scale this mode draws from: the natural major or natural minor.
    pub fn scale(self) -> Scale {
        match self {
            KeyMode::Major => Scale::Major,
            KeyMode::Minor => Scale::Minor,
        }
    }
}

/// One song key: a root in `C..B` and a Major or Minor mode.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct SongKey {
    /// The key's root: one of the twelve roots `C` up to `B`, never the octave note `CHigh`.
    pub root: Pitch,
    /// Major or natural minor.
    pub mode: KeyMode,
}

const fn build_all() -> [SongKey; KEY_COUNT] {
    let mut all = [SongKey {
        root: Pitch::C,
        mode: KeyMode::Major,
    }; KEY_COUNT];
    let mut index = 0;
    while index < KEY_COUNT {
        all[index] = SongKey {
            root: root_at(index / KeyMode::ALL.len()),
            mode: KeyMode::ALL[index % KeyMode::ALL.len()],
        };
        index += 1;
    }
    all
}

impl SongKey {
    /// Every key in picker order: `C MAJ`, `C MIN`, `C# MAJ`, …, `B MIN`.
    pub const ALL: [SongKey; KEY_COUNT] = build_all();

    /// Where this key sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every song key is in ALL")
    }

    /// The key at `index`, clamped to the last key.
    pub fn from_index(index: usize) -> SongKey {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The root's note name: `C`, `C#`, `D`, …, `B`.
    pub fn root_name(self) -> &'static str {
        ROOT_NAMES[usize::from(self.root.semitones() % 12)]
    }

    /// The picker's `ROOT MODE` label, e.g. `C MAJ`. Allocates; UI thread only.
    pub fn label(self) -> String {
        format!("{} {}", self.root_name(), self.mode.label())
    }

    /// The picker value this key is: `1..=24`, with `0` reserved for `OFF`.
    pub fn picker_index(self) -> usize {
        self.index() + 1
    }

    /// The key at a picker or save byte: `0` is `OFF` (`None`), anything past `24` clamps to `B MIN`.
    pub fn from_picker_index(index: usize) -> Option<SongKey> {
        match index {
            0 => None,
            index => Some(Self::from_index(index - 1)),
        }
    }

    /// The key a save byte names: `0` is `OFF` (`None`), anything past `24` clamps to `B MIN`.
    pub fn from_byte(byte: u8) -> Option<SongKey> {
        Self::from_picker_index(usize::from(byte))
    }

    /// The save byte for a key: `0` for `OFF`, `1..=24` for a key.
    pub fn to_byte(key: Option<SongKey>) -> u8 {
        match key {
            None => 0,
            Some(key) => key.picker_index() as u8,
        }
    }

    /// Whether `midi` is in this key.
    pub fn contains(self, midi: i32) -> bool {
        PitchSet::of_key(self).contains(midi)
    }

    /// The nearest note in this key; ties snap down.
    pub fn snap_midi(self, midi: i32) -> i32 {
        PitchSet::of_key(self).snap_midi(midi)
    }
}

/// A scale rooted on a pitch class: the one note source for random rolls and played-note snapping.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct PitchSet {
    root: u8,
    scale: Scale,
}

impl PitchSet {
    /// The scale rooted on `C`, where the device's own scale picker draws.
    pub fn of_scale(scale: Scale) -> Self {
        Self { root: 0, scale }
    }

    /// The song key's Major or Minor scale rooted on the key's root.
    pub fn of_key(key: SongKey) -> Self {
        Self {
            root: key.root.semitones() % 12,
            scale: key.mode.scale(),
        }
    }

    /// The root pitch class, `0..=11` (0 is C).
    pub fn root(self) -> u8 {
        self.root
    }

    /// The scale the set draws its intervals from.
    pub fn scale(self) -> Scale {
        self.scale
    }

    /// How many pitch classes the set holds.
    pub fn member_count(self) -> usize {
        self.scale.members().len()
    }

    /// The pitch class at `index` in scale-degree order from the root, clamped to the last member.
    pub fn member(self, index: usize) -> u8 {
        let members = self.scale.members();
        (self.root + members[index.min(members.len() - 1)]) % 12
    }

    /// Whether `midi`'s pitch class is in the set.
    pub fn contains(self, midi: i32) -> bool {
        let pitch_class = midi.rem_euclid(12) as u8;
        (0..self.member_count()).any(|index| self.member(index) == pitch_class)
    }

    /// The nearest note in the set. An in-key note is unchanged; an out-of-key note moves to the nearest member,
    /// preferring the lower note on a tie. No range clamping, so a pattern note outside the playable register
    /// round-trips in its own octave.
    pub fn snap_midi(self, midi: i32) -> i32 {
        if self.contains(midi) {
            return midi;
        }
        for distance in 1..=6 {
            for delta in [-distance, distance] {
                if self.contains(midi + delta) {
                    return midi + delta;
                }
            }
        }
        midi
    }
}

impl From<Scale> for PitchSet {
    fn from(scale: Scale) -> Self {
        Self::of_scale(scale)
    }
}

/// Snap every pitch in `pattern` to `key`: the melody's timing, lengths, accents, slides, velocities and rests are
/// preserved, and a rest's stored pitch snaps too so re-enabling it lands in key.
pub fn snap_pattern(pattern: Pattern, key: SongKey) -> Pattern {
    pattern.mapped_pitches(|midi| key.snap_midi(midi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pitch_set_rooted_on_a_key_stays_inside_its_octave() {
        for key in SongKey::ALL {
            let set = PitchSet::of_key(key);
            assert!(set.root() < 12, "{} root is a pitch class", key.label());
            assert!(
                (0..set.member_count()).all(|index| set.member(index) < 12),
                "{} member is a pitch class",
                key.label()
            );
            assert_eq!(set.member_count(), key.mode.scale().members().len());
        }
    }

    /// A tie is two in-key notes equally far from the note played, and the lower one wins. A minor pentatonic has a
    /// two-semitone gap from `F` to `G`, so `F#`, one semitone above `F` and one below `G`, is a tie and snaps down to
    /// `F`.
    #[test]
    fn a_tie_snaps_to_the_lower_note() {
        let set = PitchSet::of_scale(Scale::MinorPentatonic);
        assert_eq!(set.snap_midi(66), 65, "F#4 snaps down to F4 on a tie");
        assert_eq!(set.snap_midi(65), 65, "F4 is in key");
        assert_eq!(set.snap_midi(67), 67, "G4 is in key");
    }

    #[test]
    fn an_in_key_note_is_unchanged_in_every_key() {
        for key in SongKey::ALL {
            for midi in 0..=127 {
                let snapped = key.snap_midi(midi);
                assert!(
                    key.contains(snapped),
                    "{} snaps {midi} into the key",
                    key.label()
                );
                assert!(
                    (snapped - midi).abs() <= 2,
                    "{}: {midi} stays near the played note",
                    key.label()
                );
                if key.contains(midi) {
                    assert_eq!(snapped, midi, "{} leaves {midi} alone", key.label());
                }
            }
        }
    }

    #[test]
    fn snap_pattern_snaps_steps_and_rests_and_keeps_their_performance_fields() {
        use acid_core::pattern::{Pattern, Step};

        let c_major = SongKey {
            root: Pitch::C,
            mode: KeyMode::Major,
        };
        let mut steps = [Step::rest(); 16];
        steps[0] = Step {
            accent: true,
            slide: true,
            velocity: 91,
            length: 3,
            ..Step::note(Pitch::CSharp, 3)
        };
        steps[2] = Step::note(Pitch::E, 3);
        steps[4] = Step {
            slide: true,
            velocity: 55,
            length: 2,
            ..Step::note(Pitch::ASharp, 2)
        };
        steps[8] = Step {
            accent: true,
            velocity: 77,
            length: 4,
            ..Step::note(Pitch::FSharp, 4)
        };
        steps[12] = Step {
            pitch: Pitch::ASharp,
            octave_offset: 2,
            accent: true,
            slide: true,
            velocity: 33,
            length: 2,
            ..Step::rest()
        };
        let pattern = Pattern::from_steps(steps);

        let snapped = snap_pattern(pattern, c_major);

        assert_eq!(snapped.grid, pattern.grid, "the grid is kept");
        for index in 0..pattern.len() {
            let (old, new) = (pattern.steps[index], snapped.steps[index]);
            assert_eq!(new.on, old.on, "on at step {index}");
            assert_eq!(new.accent, old.accent, "accent at step {index}");
            assert_eq!(new.slide, old.slide, "slide at step {index}");
            assert_eq!(new.velocity, old.velocity, "velocity at step {index}");
            assert_eq!(new.length, old.length, "length at step {index}");
            assert_eq!(new.hits, old.hits, "hits at step {index}");
            assert_eq!(new.accents, old.accents, "accents at step {index}");
        }
        assert_eq!(snapped.steps[0].pitch, Pitch::C, "C# snaps to C");
        assert_eq!(snapped.steps[0].midi(), 48);
        assert_eq!(
            snapped.steps[2].midi(),
            pattern.steps[2].midi(),
            "E is in key"
        );
        assert_eq!(snapped.steps[4].pitch, Pitch::A, "A# snaps to A");
        assert_eq!(snapped.steps[4].midi(), 45);
        assert_eq!(snapped.steps[8].pitch, Pitch::F, "F# snaps to F");
        assert_eq!(snapped.steps[8].midi(), 65);
        assert_eq!(
            snapped.steps[12].pitch,
            Pitch::A,
            "a rest's pitch snaps consistently"
        );
        assert_eq!(snapped.steps[12].midi(), 45);
        assert!(!snapped.steps[12].on, "a rest stays a rest");
    }

    #[test]
    fn snap_pattern_snaps_notes_and_keeps_timing_length_velocity_and_accent() {
        use acid_core::pattern::{Grid, Note, Pattern};

        let c_major = SongKey {
            root: Pitch::C,
            mode: KeyMode::Major,
        };
        let mut pattern = Pattern::empty_in(Grid::Sixteenth);
        pattern
            .add_note(Note::new(Pitch::CSharp, 3, 100, true, 0, 2))
            .expect("room");
        pattern
            .add_note(Note::new(Pitch::FSharp, 4, 80, false, 4, 3))
            .expect("room");
        // A note held beyond the bar: `start` is outside the sixteenth bar and `length` runs past its end.
        pattern
            .add_note(Note::new(Pitch::ASharp, 2, 60, true, 20, 30))
            .expect("room");

        let snapped = snap_pattern(pattern, c_major);

        let before: Vec<Note> = pattern.notes().copied().collect();
        let after: Vec<Note> = snapped.notes().copied().collect();
        assert_eq!(after.len(), before.len(), "every note is kept");
        for (old, new) in before.iter().zip(after.iter()) {
            assert_eq!(new.start, old.start, "start is preserved");
            assert_eq!(new.length, old.length, "velocity is preserved");
            assert_eq!(new.velocity, old.velocity, "velocity is preserved");
            assert_eq!(new.accent, old.accent, "accent is preserved");
        }
        assert_eq!(after[0].pitch, Pitch::C, "C# snaps to C");
        assert_eq!(after[0].midi(), 48);
        assert_eq!(after[1].pitch, Pitch::F, "F# snaps to F");
        assert_eq!(after[1].midi(), 65);
        assert_eq!(after[2].pitch, Pitch::A, "A# snaps to A");
        assert_eq!(after[2].midi(), 45);
    }

    /// Snapping a silent bar in a key that excludes C must leave the slots above the bar canonical rests: mapping
    /// their stored C pitch would make `Serialize` write a spurious `held` array for a pattern with no held notes.
    #[test]
    fn snap_pattern_in_d_major_keeps_trailing_rests_canonical_and_serializes_without_held() {
        use acid_core::pattern::{Grid, Pattern, Step};

        let d_major = SongKey {
            root: Pitch::D,
            mode: KeyMode::Major,
        };
        let snapped = snap_pattern(Pattern::empty_in(Grid::Sixteenth), d_major);
        assert_eq!(
            snapped.steps[0].pitch,
            Pitch::B,
            "an in-bar rest's stored C snaps down to B in D major"
        );
        assert!(!snapped.steps[0].on, "the rest stays silent");
        assert!(
            snapped.steps[16..].iter().all(|step| *step == Step::rest()),
            "the slots above the bar stay canonical rests"
        );
        let json = serde_json::to_string(&snapped).expect("the pattern serialises");
        assert!(
            !json.contains("\"held\""),
            "a silent snapped pattern writes no held array: {json}"
        );

        // A non-canonical slot above the bar is held, so it still maps and still writes `held`.
        let mut held = Pattern::empty_in(Grid::Sixteenth);
        held.steps[20] = Step::note(Pitch::C, 3);
        let snapped_held = snap_pattern(held, d_major);
        assert_eq!(
            snapped_held.steps[20].pitch,
            Pitch::B,
            "a held C above the bar snaps to B in D major"
        );
        assert_eq!(snapped_held.steps[20].midi(), 47);
        let json = serde_json::to_string(&snapped_held).expect("the pattern serialises");
        assert!(
            json.contains("\"held\""),
            "the held step is still written: {json}"
        );
    }
}
