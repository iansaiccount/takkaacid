//! The performance row: the controls in its left cluster, read by name.
//!
//! The row was a positional list — `l.perform.cells[..]` destructured into seven names in the drawing, and three test files
//! that clicked `cells[2]`, `cells[3]` and `cells[4]` with a comment saying which control that was. A comment does not fail
//! when a control is inserted, so this is the name instead, and the row's cluster count is read off the catalogue rather
//! than kept beside it.
//!
//! The split is part of the catalogue and not of the geometry: which controls sit in the played left cluster is a fact
//! about the row, and `layout::perform_cells` should not have to know a control's name to count it. The randomise,
//! density and scale controls moved into the `RANDOM` box (`ui::random_box`).

use eframe::egui::Rect;

use super::layout;

/// One control in the performance row's left cluster, in drawing order.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Perform {
    OctaveDown,
    /// The current octave of the pattern, in a well between the two keys that move it. Not clickable.
    OctaveReadout,
    OctaveUp,
    Clear,
    Shuffle,
}

impl Perform {
    /// The left cluster: the things played while the pattern runs.
    pub const LEFT: [Perform; 5] = [
        Perform::OctaveDown,
        Perform::OctaveReadout,
        Perform::OctaveUp,
        Perform::Clear,
        Perform::Shuffle,
    ];

    /// Every control, in drawing order: the left cluster is the whole row.
    pub const ALL: [Perform; 5] = [
        Perform::OctaveDown,
        Perform::OctaveReadout,
        Perform::OctaveUp,
        Perform::Clear,
        Perform::Shuffle,
    ];

    /// Where the control sits in the row.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|control| *control == self)
            .expect("every control is in ALL")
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
    use crate::ui::theme;
    use eframe::egui::Pos2;
    use eframe::egui::vec2;

    /// The shared performance row at the design size: 980 wide less the 16 px side inset, 62 tall.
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
                    (rect.left() - cells[index - 1].right() - theme::GAP).abs() < 0.01,
                    "{index} is not one gap right of its neighbour"
                );
            }
        }
        assert!((cells[0].left() - area().left()).abs() < 0.01);
        assert!(
            cells[cells.len() - 1].right() < area().right() - area().width() / 4.0,
            "the left cluster leaves the middle and the RANDOM box open"
        );
        let width = cells[0].width();
        assert!(cells.iter().all(|cell| (cell.width() - width).abs() < 0.5));
        assert!(cells[0].width() < area().width() / 4.0);
    }

    #[test]
    fn the_catalogue_is_the_five_left_cluster_controls() {
        assert_eq!(Perform::ALL, Perform::LEFT);
        assert_eq!(
            Perform::ALL,
            [
                Perform::OctaveDown,
                Perform::OctaveReadout,
                Perform::OctaveUp,
                Perform::Clear,
                Perform::Shuffle,
            ]
        );
        for (index, control) in Perform::ALL.iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(cell(area(), *control), layout::perform_cells(area())[index]);
        }
        // The geometry hears the catalogue's length: one cell per left-cluster control.
        assert_eq!(
            layout::perform_cells(area()).len(),
            Perform::ALL.len(),
            "the row draws one cell per left-cluster control"
        );
    }
}
