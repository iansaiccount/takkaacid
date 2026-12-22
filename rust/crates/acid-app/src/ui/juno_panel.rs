//! The Juno-106 machine's face: the shared performance row with the Juno patch heading in its open middle.
//!
//! **Task 3 stub.** Only the performance row and the patch heading are drawn. Task 4 fills in the rest: the six Juno
//! tone dials (`PWM`, `SUB`, `NOISE`, `CUT OFF`, `RES`, `ENV`) and the `WAVE` selector in the seventh tone cell, the
//! shared `ADSR` box, the two Juno-captioned `LFO`/`VCF` boxes, and the `JUNO PATCH` card over the shared patch card.

use eframe::egui::{Rect, Ui};

use crate::state::SharedState;

use super::sampler_panel::heading_cell;
use super::{PanelState, layout, row_perform, text, theme, transport};

/// The name the heading shows: the Juno patch playing, or the engine's init voice's name while none is resolved.
fn patch_name(shared: &SharedState) -> String {
    shared
        .juno_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| acid_core::juno::default_patch().name)
}

/// Draw the Juno face: the patch heading in the shared performance row, then the row itself.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let heading = heading_cell(l.perform.area);
    draw_heading(state, shared, ui, heading, s, p);
    row_perform::draw(state, shared, ui, l, s, p);
}

fn draw_heading(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let font = theme::legend(11.0 * s);
    let name = text::fit(
        ui.painter(),
        &patch_name(shared),
        font.clone(),
        cell.width() - 12.0 * s,
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        cell,
        transport::key_scale(cell),
        state.patch_card.open,
        p,
    );
    painter.text(
        cell.center(),
        egui::Align2::CENTER_CENTER,
        &name,
        font,
        p.silkscreen,
    );
}
