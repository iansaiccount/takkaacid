//! The bottom action row: seven actions on every face, drawn disabled where they do nothing.
//!
//! One catalogue for the row, so adding an action widens the row and draws here without a second hand-kept list of
//! cells. Every action is present on every face; `ROLL` is the one action that is greyed out and inert on a machine
//! without a roll face.

use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use crate::device::DeviceKind;
use crate::midi;

use super::controls::{Key, switch_key, switch_key_tip};
use super::{PanelState, actions, layout, learn, panel, theme, tips, transport};

/// One action in the bottom row, left to right.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Action {
    Banks,
    Save,
    Mix,
    Roll,
    Step,
    Learn,
    Song,
}

impl Action {
    /// Where the action sits in [`ALL`].
    fn index(self) -> usize {
        ALL.iter()
            .position(|action| *action == self)
            .expect("every action is in ALL")
    }
}

/// Every action, in drawing order.
pub const ALL: [Action; 7] = [
    Action::Banks,
    Action::Save,
    Action::Mix,
    Action::Roll,
    Action::Step,
    Action::Learn,
    Action::Song,
];

/// What the action prints.
pub fn label(action: Action) -> &'static str {
    label_in_view(action, false)
}

/// What the action prints in the view the panel is showing: the timeline key reads `TIMELINE` from the device and
/// mix views and `DEVICE` while the timeline view is open, so the key always says where it will take you.
pub fn label_in_view(action: Action, timeline: bool) -> &'static str {
    match action {
        Action::Banks => "BANKS",
        Action::Save => "SAVE",
        Action::Mix => "MIX",
        Action::Roll => "ROLL",
        Action::Step => "STEP",
        Action::Learn => "LEARN",
        Action::Song => {
            if timeline {
                "DEVICE"
            } else {
                "TIMELINE"
            }
        }
    }
}

/// Whether the action does anything on `kind`: only `ROLL` is disabled, on a machine without a roll face.
pub fn enabled(action: Action, kind: DeviceKind) -> bool {
    match action {
        Action::Roll => kind.has_roll(),
        Action::Banks
        | Action::Save
        | Action::Mix
        | Action::Step
        | Action::Learn
        | Action::Song => true,
    }
}

/// The cell of one action in the row, its full height.
pub fn cell(area: Rect, action: Action) -> Rect {
    layout::knob_cells(area, ALL.len())[action.index()]
}

/// Draw the bottom action row into the action band.
pub(super) fn draw(
    state: &mut PanelState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    for action in ALL {
        let rect = cell(l.actions, action);
        if !enabled(action, kind) {
            transport::transport_button_disabled(ui, rect, label(action), p);
            continue;
        }
        match action {
            Action::Banks => {
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "songs",
                        rect,
                        label: label(action),
                        lit: state.songs.card.is_some(),
                        control: tips::Control::Banks,
                        target: None,
                    },
                    p,
                ) && !learning
                {
                    actions::banks(state);
                }
            }
            Action::Save => {
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "save",
                        rect,
                        label: label(action),
                        lit: false,
                        control: tips::Control::Save,
                        target: None,
                    },
                    p,
                ) && !learning
                {
                    actions::save(state);
                }
            }
            Action::Mix => {
                if let Some(outline) = learn::outline(
                    state.learn,
                    &state.performance,
                    midi::performance::PerformanceTarget::MixFace,
                ) {
                    panel::learn_highlight(ui.painter(), rect, s, p, outline);
                }
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "mix",
                        rect,
                        label: label(action),
                        lit: state.mixer,
                        control: tips::Control::Mix,
                        target: Some(midi::performance::PerformanceTarget::MixFace),
                    },
                    p,
                ) {
                    if learning {
                        learn::pick(
                            state,
                            &performance,
                            midi::performance::PerformanceTarget::MixFace,
                        );
                    } else {
                        actions::mix(state);
                    }
                }
            }
            Action::Roll => {
                if let Some(outline) = learn::outline(
                    state.learn,
                    &state.performance,
                    midi::performance::PerformanceTarget::RollFace,
                ) {
                    panel::learn_highlight(ui.painter(), rect, s, p, outline);
                }
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "roll",
                        rect,
                        label: label(action),
                        lit: state.roll,
                        control: tips::Control::Roll,
                        target: Some(midi::performance::PerformanceTarget::RollFace),
                    },
                    p,
                ) {
                    if learning {
                        learn::pick(
                            state,
                            &performance,
                            midi::performance::PerformanceTarget::RollFace,
                        );
                    } else {
                        actions::roll(state);
                    }
                }
            }
            Action::Step => {
                if let Some(outline) = learn::outline(
                    state.learn,
                    &state.performance,
                    midi::performance::PerformanceTarget::StepMode,
                ) {
                    panel::learn_highlight(ui.painter(), rect, s, p, outline);
                }
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "step-mode",
                        rect,
                        label: label(action),
                        lit: state.step_mode,
                        control: tips::Control::Step,
                        target: Some(midi::performance::PerformanceTarget::StepMode),
                    },
                    p,
                ) {
                    if learning {
                        learn::pick(
                            state,
                            &performance,
                            midi::performance::PerformanceTarget::StepMode,
                        );
                    } else {
                        actions::step(state);
                    }
                }
            }
            Action::Learn => {
                if switch_key(
                    ui,
                    state,
                    Key {
                        id: "learn",
                        rect,
                        label: learn::label(state.learn),
                        lit: state.learn != learn::Step::Idle,
                        control: tips::Control::Learn,
                        target: None,
                    },
                    p,
                ) {
                    actions::learn_toggle(state);
                }
            }
            Action::Song => {
                let view_label = label_in_view(action, state.timeline);
                let tip = if state.timeline {
                    tips::Tip {
                        title: "DEVICE",
                        what: "Leaves the timeline view and returns to the device view.",
                        shortcut: Some("shift+Q: toggle the timeline view"),
                    }
                } else {
                    tips::Control::Timeline.tip()
                };
                if switch_key_tip(
                    ui,
                    state,
                    Key {
                        id: "song",
                        rect,
                        label: view_label,
                        lit: state.timeline,
                        control: tips::Control::Timeline,
                        target: None,
                    },
                    tip,
                    p,
                ) && !learning
                {
                    actions::timeline(state);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, vec2};

    fn area(factor: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(948.0, 32.0) * factor)
    }

    #[test]
    fn there_are_seven_actions_in_the_face_order_with_ascii_labels() {
        assert_eq!(
            ALL,
            [
                Action::Banks,
                Action::Save,
                Action::Mix,
                Action::Roll,
                Action::Step,
                Action::Learn,
                Action::Song,
            ]
        );
        for action in ALL {
            assert!(!label(action).is_empty());
            assert!(label(action).is_ascii(), "{action:?} is not ASCII");
        }
    }

    #[test]
    fn only_roll_is_disabled_and_only_where_the_kind_has_no_roll() {
        for kind in DeviceKind::ALL {
            for action in ALL {
                let expected = match action {
                    Action::Roll => kind.has_roll(),
                    Action::Banks
                    | Action::Save
                    | Action::Mix
                    | Action::Step
                    | Action::Learn
                    | Action::Song => true,
                };
                assert_eq!(enabled(action, kind), expected, "{action:?} on {kind:?}");
            }
            assert!(enabled(Action::Step, kind), "STEP is enabled on drums too");
        }
        assert!(!enabled(Action::Roll, DeviceKind::Acid));
        assert!(!enabled(Action::Roll, DeviceKind::Sampler));
        assert!(!enabled(Action::Roll, DeviceKind::Drums));
        assert!(enabled(Action::Roll, DeviceKind::PolySampler));
    }

    #[test]
    fn the_seven_cells_split_the_row_evenly_and_do_not_overlap() {
        for factor in [0.65, 1.0, 1.6] {
            let area = area(factor);
            let cells: Vec<Rect> = ALL.iter().map(|action| cell(area, *action)).collect();
            assert_eq!(cells.len(), 7);
            assert!((cells[0].left() - area.left()).abs() < 0.01);
            assert!((cells[6].right() - area.right()).abs() < 0.01);
            for (index, rect) in cells.iter().enumerate() {
                assert!(
                    area.contains_rect(*rect),
                    "{index} escapes the row at {factor}x"
                );
                assert!(
                    (rect.height() - area.height()).abs() < 0.01,
                    "{index} is the full band height at {factor}x"
                );
                assert_eq!(
                    cell(area, ALL[index]),
                    *rect,
                    "cell lookup follows ALL at {factor}x"
                );
                if index > 0 {
                    assert!(
                        cells[index - 1].right() <= rect.left() + 0.01,
                        "{index} overlaps at {factor}x"
                    );
                }
            }
            assert!(
                (cells[0].width() - cells[6].width()).abs() < 0.05,
                "the row is seven equal cells at {factor}x"
            );
        }
        let design = area(1.0);
        assert!(
            (cell(design, Action::Banks).width() - ((948.0 - 6.0 * 6.0) / 7.0)).abs() < 0.05,
            "~130 design px per cell at 1x"
        );
    }

    #[test]
    fn the_row_is_one_key_scale_down_from_the_old_44px_keys() {
        let design = area(1.0);
        for action in ALL {
            let rect = cell(design, action);
            assert!((rect.height() - 32.0).abs() < 0.01);
            let scale = transport::key_scale(rect);
            assert!(
                (scale - 32.0 / 44.0).abs() < 0.01,
                "{action:?} scale {scale}"
            );
            assert!(scale < 1.0 && scale > 0.65);
        }
    }
}
