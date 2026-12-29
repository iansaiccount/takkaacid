//! The performance row: the `DEVICE`, `PATTERN` and `RANDOM` sections.
//!
//! Every face draws the three bordered sections; the box layout picks the band, so `DRUMS` draws them in
//! [`layout::drum_boxes`] while the other faces draw them in the performance band.

use eframe::egui;

use crate::state::SharedState;

use super::{PanelState, device_box, layout, pattern_box, random_box, theme};

/// Draw the performance row: the three boxes on every face, in the band the box layout chooses for its kind.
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
