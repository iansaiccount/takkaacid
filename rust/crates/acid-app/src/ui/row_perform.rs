//! The performance row: the `DEVICE`, `PATTERN` and `RANDOM` sections.
//!
//! Every non-drum face draws the three bordered sections; `DRUMS` keeps its own face and never reaches this row.

use eframe::egui;

use crate::device::DeviceKind;
use crate::state::SharedState;

use super::{PanelState, device_box, layout, pattern_box, random_box, theme};

/// Draw the performance row: the three boxes on every non-drum face.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    match state.showing_kind() {
        DeviceKind::Drums => {}
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            device_box::draw(state, shared, ui, l, s, p);
            pattern_box::draw(state, shared, ui, l, s, p);
            random_box::draw(state, shared, ui, l, s, p);
        }
    }
}
