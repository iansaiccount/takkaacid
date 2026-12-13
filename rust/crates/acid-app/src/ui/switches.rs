//! The switches row: the engraved legends and the live keys, in one place so their number exists once.
//!
//! Every live key was previously found by indexing `layout::knob_cells(area, N)`, which meant that adding one key
//! silently broke the tests that pass a different `N`. They all ask this module now.

use eframe::egui::Rect;

use super::layout;

/// One key of the switches row, left to right.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Switch {
    Bank,
    Pattern,
    Copy,
    Paste,
    Save,
    Banks,
    Step,
    /// The mixer: one face over the four the row already has, which is why it is here and not a band of its own.
    Mix,
}

impl Switch {
    /// Every key, in drawing order.
    pub const ALL: [Switch; 8] = [
        Switch::Bank,
        Switch::Pattern,
        Switch::Copy,
        Switch::Paste,
        Switch::Save,
        Switch::Banks,
        Switch::Step,
        Switch::Mix,
    ];

    /// Where the key sits in the row.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|key| *key == self)
            .expect("every key is in ALL")
    }

    /// What the key prints.
    pub fn label(self) -> &'static str {
        match self {
            Switch::Bank => "BANK",
            Switch::Pattern => "PATTERN",
            Switch::Copy => "COPY",
            Switch::Paste => "PASTE",
            Switch::Save => "SAVE",
            Switch::Banks => "BANKS",
            Switch::Step => "STEP",
            Switch::Mix => "MIX",
        }
    }

    /// Whether the key does anything: BANK and PATTERN are engraving for now. Every other key acts.
    pub fn is_live(self) -> bool {
        !matches!(self, Switch::Bank | Switch::Pattern)
    }
}

/// The rect of one key in the switches row.
pub fn cell(area: Rect, switch: Switch) -> Rect {
    layout::knob_cells(area, Switch::ALL.len())[switch.index()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect, vec2};

    fn area() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(980.0, layout::SWITCH_BAND_HEIGHT))
    }

    #[test]
    fn every_key_has_a_label_the_font_can_draw() {
        for switch in Switch::ALL.iter() {
            assert!(!switch.label().is_empty());
            assert!(switch.label().is_ascii(), "{switch:?} is not ASCII");
        }
    }

    #[test]
    fn a_cell_is_inside_the_row_and_clear_of_its_neighbours() {
        let cells: Vec<Rect> = Switch::ALL.iter().map(|s| cell(area(), *s)).collect();
        for (index, rect) in cells.iter().enumerate() {
            assert!(area().contains_rect(*rect), "{index} escapes the row");
            if index > 0 {
                assert!(
                    cells[index - 1].right() <= rect.left() + 0.01,
                    "{index} overlaps"
                );
            }
        }
    }

    #[test]
    fn only_the_first_two_are_engraving() {
        assert!(!Switch::Bank.is_live());
        assert!(!Switch::Pattern.is_live());
        // The live set is derived: every key that is not one of the two engravings must be live, so a key added to the catalogue
        // is covered by this test without a second list to forget it in.
        for switch in Switch::ALL.iter() {
            let live = switch.is_live();
            assert_eq!(
                live,
                !matches!(switch, Switch::Bank | Switch::Pattern),
                "{switch:?} is live: {live}"
            );
        }
    }
}
