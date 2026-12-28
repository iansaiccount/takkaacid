//! The performance band's upper row: `REPEAT RANDOM` and `BARS` on every non-drum face, with the CHOPPER's `RESET`
//! key to their left; the CHOPPER's `AMOUNT` dial lives in the shared row's `SCALE` cell.
//!
//! The cluster is right-aligned inside `l.perform_top` so the left side stays open for the CHOPPER's and the pitched
//! sample players' `STRETCH` and `QUALITY` keys, and for RE-PLAYER's `REPITCH`/`RESTART` keys. The toggle sits in the
//! same place on
//! every non-drum face, `BARS` is its right-hand neighbour, the chopper's `RESET` is the left-hand neighbour, and the
//! shared right cluster is aligned under it. DRUMS has no upper-row cluster.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::chopper_control::ChopperControl;
use crate::device::DeviceKind;
use crate::repeat_random_control;
use crate::state::SharedState;

use super::{PanelState, controls, layout, learn, panel, stepper, theme, tips, transport};

/// Design width of the `STRETCH` key at the left of the upper row, shared by the CHOPPER and the pitched sample players.
const STRETCH_KEY_WIDTH: f32 = 104.0;

/// Design width of the `QUALITY` key shared by the CHOPPER and the pitched sample players, immediately right of
/// `STRETCH`.
const QUALITY_KEY_WIDTH: f32 = 104.0;

/// The `STRETCH` key cell: the left side of the performance band's upper row, shared by the CHOPPER and the pitched
/// sample-player faces.
pub fn stretch_cell(l: &layout::PanelLayout, _s: f32) -> Rect {
    let row = l.perform_top;
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let width = (STRETCH_KEY_WIDTH * unit).min(row.width()).max(0.0);
    Rect::from_min_size(Pos2::new(row.left(), row.top()), vec2(width, row.height()))
}

/// The `QUALITY` key cell shared by the CHOPPER and the pitched sample players: immediately right of `STRETCH` in the
/// performance band's upper row, one `UPPER_GAP` away and clamped inside the row at small scales.
pub fn quality_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    let row = l.perform_top;
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let left = stretch_cell(l, s).right() + layout::UPPER_GAP * unit;
    let width = (QUALITY_KEY_WIDTH * unit)
        .min((row.right() - left).max(0.0))
        .max(0.0);
    Rect::from_min_size(Pos2::new(left, row.top()), vec2(width, row.height()))
}

/// A cell of `width` design pixels flush against `row`'s right wall, `offset` design pixels in from it, clamped inside
/// the row at small scales.
fn right_cell(row: Rect, _s: f32, offset: f32, width: f32) -> Rect {
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let width = (width * unit).min(row.width()).max(0.0);
    let right = (row.right() - offset * unit).clamp(row.left() + width, row.right());
    Rect::from_min_size(
        Pos2::new(right - width, row.top()),
        vec2(width, row.height()),
    )
}

/// The `REPEAT RANDOM` key's rect in the performance band's upper row, the same on every non-drum face.
pub fn repeat_random_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    right_cell(
        l.perform_top,
        s,
        layout::BARS_WIDTH + layout::UPPER_GAP,
        layout::REPEAT_RANDOM_WIDTH,
    )
}

/// The CHOPPER's `RESET` key in the performance band's upper row, left of `REPEAT RANDOM`.
pub fn reset_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    right_cell(
        l.perform_top,
        s,
        layout::BARS_WIDTH + layout::UPPER_GAP + layout::REPEAT_RANDOM_WIDTH + layout::UPPER_GAP,
        layout::RESET_WIDTH,
    )
}

/// The `BARS` stepper's cell in the performance band's upper row, right of `REPEAT RANDOM`; `DRUMS` has none.
pub fn bars_cell(kind: DeviceKind, l: &layout::PanelLayout, s: f32) -> Rect {
    match kind {
        DeviceKind::Drums => Rect::NOTHING,
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => right_cell(l.perform_top, s, 0.0, layout::BARS_WIDTH),
    }
}

/// The parts of a `BARS` cell: the two stacked arrow keys and the value well, all full cell height.
#[derive(Clone, Copy, Debug)]
pub struct BarsLayout {
    pub up: Rect,
    pub down: Rect,
    pub display: Rect,
}

/// Lay the `BARS` arrows and value well across the full height of the upper-row cell.
pub fn bars_layout(cell: Rect, _s: f32) -> BarsLayout {
    let unit = (cell.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let key_w = (24.0 * unit).min(cell.width() * 0.35).max(1.0);
    let gap = 2.0 * unit;
    let half = ((cell.height() - gap) / 2.0).max(1.0);
    let up = Rect::from_min_size(Pos2::new(cell.left(), cell.top()), vec2(key_w, half));
    let down_top = cell.top() + half + gap;
    let down = Rect::from_min_size(
        Pos2::new(cell.left(), down_top),
        vec2(key_w, (cell.bottom() - down_top).max(1.0)),
    );
    let display_left = (cell.left() + key_w + gap).min(cell.right());
    let display = Rect::from_min_max(Pos2::new(display_left, cell.top()), cell.max);
    BarsLayout { up, down, display }
}

/// Draw the upper-row `REPEAT RANDOM` cluster for the face on the panel.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    match kind {
        DeviceKind::Chopper => {
            draw_reset(state, shared, ui, l, s, p);
            draw_chopper_toggle(state, shared, ui, l, s, p);
            draw_bars(kind, state, shared, ui, l, s, p);
        }
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer => {
            draw_generic_toggle(state, shared, ui, l, s, p);
            draw_bars(kind, state, shared, ui, l, s, p);
        }
        DeviceKind::Drums => {}
    }
}

/// The CHOPPER's `RESET` key in the upper row: restores the whole break playing in order.
fn draw_reset(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let rect = reset_cell(l, s);
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id: "reset-pattern",
            rect,
            label: "RESET",
            lit: false,
            control: tips::Control::ChopperReset,
            target: None,
        },
        p,
    );
    if clicked && !learning {
        let reset = Arc::new(acid_core::chopper::play_in_order(shared.pattern().grid));
        shared.set_pattern(Arc::clone(&reset));
        state.pattern = reset;
        state.dirty = true;
        super::clear::disarm(state);
    }
}

/// The CHOPPER's `REPEAT RANDOM` key: the original learnable target and id.
fn draw_chopper_toggle(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::RepeatRandom;
    let lit = shared.repeat_random();
    let rect = repeat_random_rect(l, s);
    let learning = learn::active(state.learn);
    let target = control.learn_target(state.face_device());
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id: super::chopper_panel::control_id(control),
            rect,
            label: control.label(),
            lit,
            control: control.tip(),
            target: Some(target),
        },
        p,
    );
    if !clicked {
        return;
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        learn::pick(state, &performance, target);
    } else {
        control.publish(shared, if lit { 0.0 } else { 1.0 });
        state.dirty = true;
    }
}

/// The generic `REPEAT RANDOM` key on every non-chopper non-drum face.
fn draw_generic_toggle(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let lit = shared.repeat_random();
    let learning = learn::active(state.learn);
    let rect = repeat_random_rect(l, s);
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id: "repeat-random",
            rect,
            label: "REPEAT RANDOM",
            lit,
            control: tips::Control::RepeatRandom,
            target: None,
        },
        p,
    );
    if clicked && !learning {
        shared.set_repeat_random(!lit);
        state.dirty = true;
    }
}

/// The `BARS` picker: how many bars pass between `REPEAT RANDOM`'s rolls, 1 to 16, with its label inside the well.
fn draw_bars(
    kind: DeviceKind,
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = bars_cell(kind, l, s);
    if cell == Rect::NOTHING {
        return;
    }
    let bars = shared.repeat_random_bars();
    let layout = bars_layout(cell, s);
    let mut delta = None;
    for (which, rect, up) in [(1i8, layout.up, true), (-1i8, layout.down, false)] {
        let key_id = format!("repeat-random-bars-{}", if up { "up" } else { "down" });
        let response = ui.interact(rect, ui.scope_id().with(key_id), egui::Sense::CLICK);
        let scale = transport::key_scale(rect);
        {
            let painter = ui.painter();
            theme::key_face(painter, rect, scale, false, p);
            stepper::paint_arrow(painter, rect, up, p.silkscreen);
            if response.hovered() {
                theme::key_ring(painter, rect, scale, false, p);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        tips::hover(&response, state.help(), tips::Control::RepeatRandomBars);
        if response.clicked() {
            delta = Some(which);
        }
    }
    let display_response = ui.interact(
        layout.display,
        ui.scope_id().with("repeat-random-bars-display"),
        egui::Sense::hover(),
    );
    tips::hover(
        &display_response,
        state.help(),
        tips::Control::RepeatRandomBars,
    );
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_bars(ui.painter(), layout.display, bars, s, p);
    let Some(delta) = delta else {
        return;
    };
    let next_bars = repeat_random_control::bars_next(bars, delta);
    if next_bars != bars {
        shared.set_repeat_random_bars(next_bars);
        state.dirty = true;
    }
}

/// Paint the `BARS` well: the current cadence on the left and the word `BARS` right-aligned inside the same display.
fn paint_bars(painter: &egui::Painter, rect: Rect, bars: usize, s: f32, p: &theme::Palette) {
    painter.rect_filled(rect, 3.0 * s, p.well);
    painter.rect_stroke(
        rect,
        3.0 * s,
        p.silkscreen_stroke(s),
        egui::StrokeKind::Inside,
    );
    let font = theme::legend((rect.height() * 0.45).max(8.0 * s));
    let unit = (rect.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let pad = 6.0 * unit;
    painter.text(
        Pos2::new(rect.left() + pad, rect.center().y),
        Align2::LEFT_CENTER,
        bars.to_string(),
        font.clone(),
        p.silkscreen,
    );
    painter.text(
        Pos2::new(rect.right() - pad, rect.center().y),
        Align2::RIGHT_CENTER,
        "BARS",
        font,
        p.silkscreen_dim,
    );
}
