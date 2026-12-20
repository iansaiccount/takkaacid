//! The switches row: the engraved legends and the live keys, in one place so their number exists once.
//!
//! Every live key was previously found by indexing `layout::knob_cells(area, N)`, which meant that adding one key
//! silently broke the tests that pass a different `N`. They all ask this module now.

use eframe::egui::Rect;

use crate::device::DeviceKind;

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
    /// The piano roll: a face over the middle bands, shown only on a machine that has one.
    Roll,
    /// The song timeline: a rack-level face over the same middle bands as MIX and ROLL.
    Song,
    /// The mixer: one face over the four the row already has, which is why it is here and not a band of its own.
    Mix,
}

impl Switch {
    /// Every key, in drawing order.
    pub const ALL: [Switch; 10] = [
        Switch::Bank,
        Switch::Pattern,
        Switch::Copy,
        Switch::Paste,
        Switch::Save,
        Switch::Banks,
        Switch::Step,
        Switch::Roll,
        Switch::Song,
        Switch::Mix,
    ];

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
            Switch::Roll => "ROLL",
            Switch::Song => "SONG",
            Switch::Mix => "MIX",
        }
    }

    /// Whether the key does anything: BANK and PATTERN are engraving for now. Every other key acts.
    pub fn is_live(self) -> bool {
        !matches!(self, Switch::Bank | Switch::Pattern)
    }

    /// Whether this key is on the face of `kind`. `ROLL` belongs only to a machine that has a roll; every other key is
    /// shared by every face. Written out, so a key added here has to say which faces show it.
    pub fn applies_to(self, kind: DeviceKind) -> bool {
        match self {
            Switch::Roll => kind.has_roll(),
            Switch::Bank
            | Switch::Pattern
            | Switch::Copy
            | Switch::Paste
            | Switch::Save
            | Switch::Banks
            | Switch::Step
            | Switch::Song
            | Switch::Mix => true,
        }
    }
}

/// The keys a face actually shows, in `ALL`'s order: the eight shared keys, or nine on a face with a roll.
pub fn shown(kind: DeviceKind) -> Vec<Switch> {
    Switch::ALL
        .iter()
        .copied()
        .filter(|switch| switch.applies_to(kind))
        .collect()
}

/// The 44 px key rect of one switch, centred in its switch-row cell.
pub fn cell(kind: DeviceKind, area: Rect, switch: Switch) -> Rect {
    let shown = shown(kind);
    let index = shown
        .iter()
        .position(|key| *key == switch)
        .expect("the switch is shown on this face");
    layout::control_rect_in(
        layout::knob_cells(area, shown.len())[index],
        layout::SWITCH_BAND_HEIGHT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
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
        for kind in DeviceKind::ALL {
            let cells: Vec<Rect> = shown(kind).iter().map(|s| cell(kind, area(), *s)).collect();
            for (index, rect) in cells.iter().enumerate() {
                assert!(
                    (rect.height() - layout::BUTTON_HEIGHT).abs() < 0.01,
                    "{index} is not a 44 px key: {}",
                    rect.height()
                );
                assert!(
                    area().contains_rect(*rect),
                    "{index} escapes the {kind:?} row"
                );
                if index > 0 {
                    assert!(
                        cells[index - 1].right() <= rect.left() + 0.01,
                        "{index} overlaps on {kind:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn roll_is_shown_only_where_the_kind_has_roll() {
        for kind in DeviceKind::ALL {
            let has_roll = shown(kind).contains(&Switch::Roll);
            assert_eq!(has_roll, kind.has_roll(), "{kind:?} shows ROLL: {has_roll}");
            assert_eq!(Switch::Roll.applies_to(kind), has_roll);
            for switch in Switch::ALL {
                let shared = match switch {
                    Switch::Roll => false,
                    Switch::Bank
                    | Switch::Pattern
                    | Switch::Copy
                    | Switch::Paste
                    | Switch::Save
                    | Switch::Banks
                    | Switch::Step
                    | Switch::Song
                    | Switch::Mix => true,
                };
                if shared {
                    assert!(switch.applies_to(kind), "{switch:?} applies to every face");
                }
            }
        }
        assert_eq!(shown(DeviceKind::PolySampler).len(), Switch::ALL.len());
        assert_eq!(
            shown(DeviceKind::Acid).len(),
            Switch::ALL.len() - 1,
            "the other faces keep their eight keys"
        );
    }

    #[test]
    fn the_other_eight_switches_keep_their_order() {
        let acid = shown(DeviceKind::Acid);
        assert_eq!(
            acid,
            vec![
                Switch::Bank,
                Switch::Pattern,
                Switch::Copy,
                Switch::Paste,
                Switch::Save,
                Switch::Banks,
                Switch::Step,
                Switch::Song,
                Switch::Mix,
            ]
        );
        let poly = shown(DeviceKind::PolySampler);
        let without_roll: Vec<Switch> = poly
            .iter()
            .copied()
            .filter(|switch| match switch {
                Switch::Roll => false,
                Switch::Bank
                | Switch::Pattern
                | Switch::Copy
                | Switch::Paste
                | Switch::Save
                | Switch::Banks
                | Switch::Step
                | Switch::Song
                | Switch::Mix => true,
            })
            .collect();
        assert_eq!(
            without_roll, acid,
            "adding ROLL must not reorder any of the eight"
        );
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

    #[test]
    fn a_tenth_key_is_a_decision_not_a_surprise() {
        assert_eq!(
            Switch::ALL.len(),
            10,
            "SONG joined the switches row in phase 34 and is shared by every face"
        );
    }
}
