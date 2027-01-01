//! The song-wide key: `OFF` plus the 24 Major/Minor keys, and the root-aware pitch sets that snap and draw from them.
//!
//! One catalogue for the top band's `KEY` picker, the save file's byte and every played-note snap. The order is the
//! picker order and the save byte order — root chromatic, Major then Minor per root — and the byte numbers are pinned in
//! tests so a reorder cannot silently re-mean a song a player saved.

use acid_core::pitch::Pitch;

use crate::ui::scale::Scale;

/// The twelve roots of the key picker: `C` up to `B`, in chromatic order. `CHigh` is the octave note, not a root.
const ROOTS: usize = Pitch::ALL.len() - 1;

/// How many keys the picker offers: twelve roots, Major and Minor each.
const KEY_COUNT: usize = ROOTS * KeyMode::ALL.len();

/// The note names of the twelve roots, indexed by pitch class. ASCII, `#` for sharp.
const ROOT_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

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
    pub root: Pitch,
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
            root: Pitch::ALL[index / KeyMode::ALL.len()],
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
}
