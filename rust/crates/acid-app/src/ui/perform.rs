//! The performance row: the controls in it, and the two clusters they hang off.
//!
//! The row was a positional list — `l.perform.cells[..]` destructured into seven names in the drawing, and three test files
//! that clicked `cells[2]`, `cells[3]` and `cells[4]` with a comment saying which control that was. A comment does not fail when
//! a control is inserted, so this is the name instead, and the row's two cluster counts are read off the catalogue rather than
//! kept beside it.
//!
//! The split is part of the catalogue and not of the geometry: which controls are *played* and which *shape the next roll* is a
//! fact about the row, and `layout::perform_cells` should not have to know a control's name to count a cluster.

use eframe::egui::Rect;

use super::layout;

/// One control in the performance row, in drawing order: the played keys on the left, the AUTO controls on the right.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Perform {
    OctaveDown,
    /// The current octave of the pattern, in a well between the two keys that move it. Not clickable.
    OctaveReadout,
    OctaveUp,
    Clear,
    Randomise,
    Shuffle,
    Density,
    Scale,
}

impl Perform {
    /// The left cluster: the things played while the pattern runs, including shuffle in the old randomise slot.
    pub const LEFT: [Perform; 5] = [
        Perform::OctaveDown,
        Perform::OctaveReadout,
        Perform::OctaveUp,
        Perform::Clear,
        Perform::Shuffle,
    ];

    /// The right cluster: the AUTO controls that shape the next roll, with randomise in the old shuffle slot.
    pub const RIGHT: [Perform; 3] = [Perform::Randomise, Perform::Density, Perform::Scale];

    /// Every control, in drawing order: `LEFT` then `RIGHT`.
    ///
    /// Written out rather than built from the two arrays at compile time — a const concatenation reads worse than the test that
    /// pins the two together, and the test is `the_left_cluster_is_the_played_keys_and_the_right_the_dials`.
    pub const ALL: [Perform; 8] = [
        Perform::OctaveDown,
        Perform::OctaveReadout,
        Perform::OctaveUp,
        Perform::Clear,
        Perform::Shuffle,
        Perform::Randomise,
        Perform::Density,
        Perform::Scale,
    ];

    /// Where the control sits in the row.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every control is in ALL")
    }

    /// Whether this control hangs off the row's left wall. Written out rather than read off `index()`: two hand-kept facts
    /// that could disagree are worse than one, and a match here fails to compile when a control is added.
    pub fn in_the_left_cluster(self) -> bool {
        match self {
            Perform::OctaveDown
            | Perform::OctaveReadout
            | Perform::OctaveUp
            | Perform::Clear
            | Perform::Shuffle => true,
            Perform::Randomise | Perform::Density | Perform::Scale => false,
        }
    }
}

/// The rect of one control in the performance row.
pub fn cell(area: Rect, which: Perform) -> Rect {
    layout::perform_cells(area)[which.index()]
}

/// The pattern's current octave, as the readout between `OCT -` and `OCT +` shows it: the octave of the median
/// sounding note (the live notes on a roll face, the sounding steps on a step face), or `0` for silence.
pub fn octave_value(pattern: &acid_core::pattern::Pattern, note_face: bool) -> Option<i8> {
    let mut midis: Vec<i32> = if note_face {
        pattern
            .notes()
            .filter(|note| usize::from(note.start) < pattern.len())
            .map(acid_core::pattern::Note::midi)
            .collect()
    } else {
        pattern
            .steps
            .iter()
            .take(pattern.len())
            .filter(|step| step.on)
            .map(|step| step.midi())
            .collect()
    };
    if midis.is_empty() {
        return None;
    }
    midis.sort_unstable();
    let middle = midis[midis.len() / 2];
    Some(((middle - 12).div_euclid(12)).clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;
    use eframe::egui::vec2;

    /// The performance band at the design size: 980 wide less the 16 px side inset, 62 tall.
    fn area() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(948.0, 62.0))
    }

    #[test]
    fn octave_value_reads_the_median_sounding_note_and_ignores_held_notes() {
        use acid_core::pattern::{Grid, Note, Pattern};
        use acid_core::pitch::Pitch;
        let mut notes = Pattern::empty_in(Grid::Sixteenth);
        notes
            .add_note(Note::new(Pitch::C, 2, 100, false, 0, 4))
            .unwrap();
        notes
            .add_note(Note::new(Pitch::E, 2, 100, false, 0, 4))
            .unwrap();
        notes
            .add_note(Note::new(Pitch::G, 2, 100, false, 0, 4))
            .unwrap();
        assert_eq!(octave_value(&notes, true), Some(2));
        assert_eq!(octave_value(&Pattern::empty(), true), None);
        // A note held outside the bar does not affect the readout.
        let mut narrow = Pattern::empty_in(Grid::EighthTriplet);
        narrow
            .add_note(Note::new(Pitch::C, 2, 100, false, 0, 3))
            .unwrap();
        narrow
            .add_note(Note::new(Pitch::C, 5, 100, false, 20, 2))
            .unwrap();
        assert_eq!(octave_value(&narrow, true), Some(2));
    }

    #[test]
    fn every_control_is_inside_the_row_and_clear_of_its_neighbour() {
        let cells: Vec<Rect> = Perform::ALL.iter().map(|c| cell(area(), *c)).collect();
        for (index, rect) in cells.iter().enumerate() {
            assert!(area().contains_rect(*rect), "{index} escapes the row");
            if index > 0 {
                assert!(
                    cells[index - 1].right() <= rect.left() + 0.01,
                    "{index} overlaps"
                );
            }
        }
        // The two clusters hang off their own walls, so the break between them is wider than the gap inside them — that
        // break is the row's whole shape.
        let inside = cells[1].left() - cells[0].right();
        let between = cells[Perform::LEFT.len()].left() - cells[Perform::LEFT.len() - 1].right();
        assert!(
            between > inside + 1.0,
            "the clusters must read as two groups: {inside} inside, {between} between"
        );
    }

    #[test]
    fn the_left_cluster_is_the_played_keys_and_the_right_the_dials() {
        // `ALL` is `LEFT` then `RIGHT`: a control added to one cluster and not to the other fails here rather than drawing
        // in the wrong group.
        for (index, control) in Perform::ALL.iter().enumerate() {
            let side = if index < Perform::LEFT.len() {
                Perform::LEFT[index]
            } else {
                Perform::RIGHT[index - Perform::LEFT.len()]
            };
            assert_eq!(*control, side, "ALL is LEFT then RIGHT at {index}");
            assert_eq!(
                control.in_the_left_cluster(),
                index < Perform::LEFT.len(),
                "{control:?} is on the wrong side of the break"
            );
        }
        // And the geometry hears the catalogue's counts: one falsifiable line, because the three `layout::PERFORM_*` constants
        // *are* these arrays' lengths and comparing them would restate the derivation rather than test it.
        assert_eq!(
            layout::perform_cells(area()).len(),
            Perform::ALL.len(),
            "the row draws one cell per control"
        );
    }
    #[test]
    fn shuffle_is_in_the_left_cluster_and_randomise_leads_the_auto_cluster() {
        assert_eq!(Perform::LEFT.last(), Some(&Perform::Shuffle));
        assert_eq!(Perform::RIGHT.first(), Some(&Perform::Randomise));
        assert!(Perform::Shuffle.in_the_left_cluster());
        assert!(!Perform::Randomise.in_the_left_cluster());
    }
}
