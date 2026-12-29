//! The performance row: the `DEVICE`, `PATTERN` and `RANDOM` sections.
//!
//! Every face draws the three bordered sections in [`layout::drum_boxes`], the performance band above the action row;
//! the mini piano roll's expanded editor keeps drawing them under its area.

use eframe::egui;

use crate::state::SharedState;

use super::{PanelState, device_box, layout, pattern_box, random_box, theme};

/// Draw the performance row: the three boxes on every face, in [`layout::drum_boxes`].
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    device_box::draw(state, shared, ui, l, s, p);
    pattern_box::draw(state, shared, ui, l, s, p);
    random_box::draw(state, shared, ui, l, s, p);
}
