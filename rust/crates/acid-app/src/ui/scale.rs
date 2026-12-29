//! The scales the randomiser may draw from, all rooted on the lattice's own C.
//!
//! One root, sixteen scales: a root selector would be a second control and a second saved field, and this instrument
//! sits in one key at a time. The catalogue is the only decoder of a scale, so a seventeenth entry cannot leave a stale
//! `match` behind — the same rule the wave catalogue follows.

use acid_core::pitch::Pitch;

/// A set of notes a randomise may use, as semitone offsets from C.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Scale {
    #[default]
    Chromatic,
    Major,
    Minor,
    Dorian,
    MinorPentatonic,
    MajorPentatonic,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    HarmonicMinor,
    MelodicMinor,
    PhrygianDominant,
    Blues,
    WholeTone,
    HalfWholeDiminished,
}

impl Scale {
    /// Every scale, in the order the picker steps through them.
    pub const ALL: [Scale; 16] = [
        Scale::Chromatic,
        Scale::Major,
        Scale::Minor,
        Scale::Dorian,
        Scale::MinorPentatonic,
        Scale::MajorPentatonic,
        Scale::Phrygian,
        Scale::Lydian,
        Scale::Mixolydian,
        Scale::Locrian,
        Scale::HarmonicMinor,
        Scale::MelodicMinor,
        Scale::PhrygianDominant,
        Scale::Blues,
        Scale::WholeTone,
        Scale::HalfWholeDiminished,
    ];

    /// Where this scale sits in [`Self::ALL`]; the save file stores this number.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|scale| *scale == self)
            .expect("every scale is in ALL")
    }

    /// The scale at `index`, clamped: a file from a newer build names a scale this one lacks, and the last entry is
    /// kinder than refusing to load.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The picker well's short name for the scale: ASCII, short enough for a caption.
    pub fn name(self) -> &'static str {
        match self {
            Scale::Chromatic => "CHROM",
            Scale::Major => "MAJOR",
            Scale::Minor => "MINOR",
            Scale::Dorian => "DORIAN",
            Scale::MinorPentatonic => "MIN PEN",
            Scale::MajorPentatonic => "MAJ PEN",
            Scale::Phrygian => "PHRYG",
            Scale::Lydian => "LYDIAN",
            Scale::Mixolydian => "MIXO",
            Scale::Locrian => "LOCRIAN",
            Scale::HarmonicMinor => "HARMIN",
            Scale::MelodicMinor => "MELMIN",
            Scale::PhrygianDominant => "PHR DOM",
            Scale::Blues => "BLUES",
            Scale::WholeTone => "WHOLE",
            Scale::HalfWholeDiminished => "DIMIN",
        }
    }

    /// The semitones above C this scale uses, ascending, starting on 0.
    pub fn members(self) -> &'static [u8] {
        match self {
            Scale::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Scale::MinorPentatonic => &[0, 3, 5, 7, 10],
            Scale::MajorPentatonic => &[0, 2, 4, 7, 9],
            Scale::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Scale::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Scale::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Scale::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Scale::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Scale::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Scale::PhrygianDominant => &[0, 1, 4, 5, 7, 8, 10],
            Scale::Blues => &[0, 3, 5, 6, 7, 10],
            Scale::WholeTone => &[0, 2, 4, 6, 8, 10],
            Scale::HalfWholeDiminished => &[0, 1, 3, 4, 6, 7, 9, 10],
        }
    }

    /// The pitch pool used to spell chords: every scale's own members, except that Chromatic borrows Major so its
    /// chords are tonal triads rather than clusters of semitones.
    pub fn harmony_members(self) -> &'static [u8] {
        match self {
            Scale::Chromatic => Scale::Major.members(),
            Scale::Major => Scale::Major.members(),
            Scale::Minor => Scale::Minor.members(),
            Scale::Dorian => Scale::Dorian.members(),
            Scale::MinorPentatonic => Scale::MinorPentatonic.members(),
            Scale::MajorPentatonic => Scale::MajorPentatonic.members(),
            Scale::Phrygian => Scale::Phrygian.members(),
            Scale::Lydian => Scale::Lydian.members(),
            Scale::Mixolydian => Scale::Mixolydian.members(),
            Scale::Locrian => Scale::Locrian.members(),
            Scale::HarmonicMinor => Scale::HarmonicMinor.members(),
            Scale::MelodicMinor => Scale::MelodicMinor.members(),
            Scale::PhrygianDominant => Scale::PhrygianDominant.members(),
            Scale::Blues => Scale::Blues.members(),
            Scale::WholeTone => Scale::WholeTone.members(),
            Scale::HalfWholeDiminished => Scale::HalfWholeDiminished.members(),
        }
    }

    /// The pitches this scale uses, in the panel's own spelling.
    pub fn pitches(self) -> impl Iterator<Item = Pitch> {
        self.members()
            .iter()
            .map(|offset| Pitch::ALL[*offset as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_has_sixteen_scales() {
        assert_eq!(Scale::ALL.len(), 16);
    }

    #[test]
    fn every_scale_starts_on_its_root_and_stays_in_the_octave() {
        for scale in Scale::ALL {
            let members = scale.members();
            assert_eq!(members[0], 0, "{scale:?} does not start on C");
            assert!(members.len() >= 5, "{scale:?} has fewer than five members");
            assert!(
                members.iter().all(|offset| *offset < 12),
                "{scale:?} reaches past the octave"
            );
            assert!(
                members.windows(2).all(|pair| pair[0] < pair[1]),
                "{scale:?} is not ascending"
            );
            assert_eq!(
                scale.pitches().count(),
                members.len(),
                "{scale:?} loses a pitch"
            );
        }
    }

    #[test]
    fn the_new_scales_use_the_designed_intervals() {
        assert_eq!(Scale::Phrygian.members(), &[0, 1, 3, 5, 7, 8, 10]);
        assert_eq!(Scale::Lydian.members(), &[0, 2, 4, 6, 7, 9, 11]);
        assert_eq!(Scale::Mixolydian.members(), &[0, 2, 4, 5, 7, 9, 10]);
        assert_eq!(Scale::Locrian.members(), &[0, 1, 3, 5, 6, 8, 10]);
        assert_eq!(Scale::HarmonicMinor.members(), &[0, 2, 3, 5, 7, 8, 11]);
        assert_eq!(Scale::MelodicMinor.members(), &[0, 2, 3, 5, 7, 9, 11]);
        assert_eq!(Scale::PhrygianDominant.members(), &[0, 1, 4, 5, 7, 8, 10]);
        assert_eq!(Scale::Blues.members(), &[0, 3, 5, 6, 7, 10]);
        assert_eq!(Scale::WholeTone.members(), &[0, 2, 4, 6, 8, 10]);
        assert_eq!(
            Scale::HalfWholeDiminished.members(),
            &[0, 1, 3, 4, 6, 7, 9, 10]
        );
    }

    #[test]
    fn the_names_are_short_ascii_and_distinct() {
        let mut names: Vec<&str> = Scale::ALL.iter().map(|scale| scale.name()).collect();
        assert_eq!(names.len(), 16);
        for name in &names {
            assert!(name.is_ascii() && !name.is_empty());
            assert!(name.len() <= 7, "{name} is too wide for a caption");
        }
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "two scales share a name");
    }

    #[test]
    fn every_harmony_scale_starts_on_its_root_and_stays_in_the_octave() {
        for scale in Scale::ALL {
            let members = scale.harmony_members();
            assert_eq!(members[0], 0, "{scale:?} harmony does not start on C");
            assert!(
                members.iter().all(|offset| *offset < 12),
                "{scale:?} harmony reaches past the octave"
            );
            assert!(
                members.windows(2).all(|pair| pair[0] < pair[1]),
                "{scale:?} harmony is not ascending"
            );
        }
        assert_eq!(
            Scale::Chromatic.harmony_members(),
            Scale::Major.members(),
            "Chromatic borrows Major for its chords"
        );
    }

    #[test]
    fn a_file_from_a_newer_build_clamps_to_the_last_scale() {
        for (index, scale) in Scale::ALL.iter().enumerate() {
            assert_eq!(Scale::from_index(index), *scale);
        }
        for index in [Scale::ALL.len(), 16, 99, usize::MAX] {
            assert_eq!(
                Scale::from_index(index),
                Scale::HalfWholeDiminished,
                "index {index} clamps to the last scale"
            );
        }
    }

    /// The number each scale is saved as, pinned in values: `SavedRandom::scale` stores it, so reordering `ALL` without a
    /// format change must fail here rather than quietly re-meaning every song a player has saved. The round-trip above
    /// cannot make that claim — `index()` is the position in the same `ALL` that loop walks.
    #[test]
    fn the_saved_scale_numbers_do_not_move() {
        for (scale, saved) in [
            (Scale::Chromatic, 0usize),
            (Scale::Major, 1),
            (Scale::Minor, 2),
            (Scale::Dorian, 3),
            (Scale::MinorPentatonic, 4),
            (Scale::MajorPentatonic, 5),
            (Scale::Phrygian, 6),
            (Scale::Lydian, 7),
            (Scale::Mixolydian, 8),
            (Scale::Locrian, 9),
            (Scale::HarmonicMinor, 10),
            (Scale::MelodicMinor, 11),
            (Scale::PhrygianDominant, 12),
            (Scale::Blues, 13),
            (Scale::WholeTone, 14),
            (Scale::HalfWholeDiminished, 15),
        ] {
            assert_eq!(scale.index(), saved, "{scale:?} moved in the save byte");
        }
    }
}
