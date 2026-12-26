//! The performance band's upper row: `REPEAT RANDOM` and `BARS` on every non-drum face, plus the CHOPPER's `AMOUNT`.
//!
//! The cluster is right-aligned inside `l.perform_top` so RE-PLAYER's `REPITCH`/`RESTART` keys keep the left side. The
//! toggle sits in the same place on every non-drum face, `BARS` is its right-hand neighbour and the chopper's `AMOUNT`
//! sits to its left. DRUMS has no upper-row cluster.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::chopper_control::ChopperControl;
use crate::device::DeviceKind;
use crate::repeat_random_control;
use crate::state::SharedState;

use super::{PanelState, controls, knob, layout, learn, panel, stepper, text, theme, tips};

/// Design widths of the upper-row cells and the gap between them, in design pixels.
const REPEAT_WIDTH: f32 = 132.0;
const AMOUNT_WIDTH: f32 = 104.0;
const BARS_WIDTH: f32 = 100.0;
const KEY_GAP: f32 = 6.0;

/// A cell of `width` design pixels flush against `row`'s right wall, `offset` design pixels in from it, clamped inside
/// the row at small scales.
fn right_cell(row: Rect, s: f32, offset: f32, width: f32) -> Rect {
    let width = (width * s).min(row.width()).max(0.0);
    let right = (row.right() - offset * s).clamp(row.left() + width, row.right());
    Rect::from_min_size(
        Pos2::new(right - width, row.top()),
        vec2(width, row.height()),
    )
}

/// The `REPEAT RANDOM` key's rect in the performance band's upper row, the same on every non-drum face.
pub fn repeat_random_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    right_cell(l.perform_top, s, BARS_WIDTH + KEY_GAP, REPEAT_WIDTH)
}

/// The CHOPPER's `AMOUNT` dial cell in the performance band's upper row, left of `REPEAT RANDOM`.
pub fn amount_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    right_cell(
        l.perform_top,
        s,
        BARS_WIDTH + KEY_GAP + REPEAT_WIDTH + KEY_GAP,
        AMOUNT_WIDTH,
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
        | DeviceKind::Chopper => right_cell(l.perform_top, s, 0.0, BARS_WIDTH),
    }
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
            draw_chopper_toggle(state, shared, ui, l, s, p);
            draw_amount(state, shared, ui, l, s, p);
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

/// The CHOPPER's `AMOUNT` dial: the per-step mutation probability on the bars between regenerations.
fn draw_amount(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::Amount;
    let cell = amount_cell(l, s);
    let before = control.read(shared);
    let learning = learn::active(state.learn);
    let target = control.learn_target(state.face_device());
    let mut value = before;
    let mut scratch = before;
    let value = if learning { &mut scratch } else { &mut value };
    let face = knob::small_face(cell, l.knobs.area.height(), s);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(face.rect));
    cell_ui.set_clip_rect(cell);
    let response = knob::knob(
        &mut cell_ui,
        egui::Id::unique(super::chopper_panel::control_id(control)),
        control.label(),
        value,
        face.diameter,
        p,
    );
    learn::hover_value(&response, state, control.tip(), target, || {
        control.value_text(*value)
    });
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        controls::learn_pick(
            ui,
            state,
            &performance,
            "learn-chopper-amount",
            cell,
            target,
        );
    } else if *value != before {
        control.publish(shared, *value);
        state.dirty = true;
    }
}

/// The `BARS` stepper: how many bar wraps between whole-pattern regenerations.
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
    let bars = shared.repeat_random_bars();
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: "repeat-random-bars",
            caption: "BARS",
            control: tips::Control::RepeatRandomBars,
            target: None,
        },
        || bars.to_string(),
        |painter, rect| paint_bars(painter, rect, bars, s, p),
    );
    let Some(delta) = delta else {
        return;
    };
    let index = repeat_random_control::bars_index(bars);
    let next = stepper::stepped(index, delta, repeat_random_control::BARS_STEPS.len());
    let next_bars = repeat_random_control::bars_from_index(next);
    if next_bars != bars {
        shared.set_repeat_random_bars(next_bars);
        state.dirty = true;
    }
}

/// Paint the `BARS` well: the current cadence in the legend font, ASCII digits only.
fn paint_bars(painter: &egui::Painter, rect: Rect, bars: usize, s: f32, p: &theme::Palette) {
    painter.rect_filled(rect, 3.0 * s, p.well);
    painter.rect_stroke(
        rect,
        3.0 * s,
        p.silkscreen_stroke(s),
        egui::StrokeKind::Inside,
    );
    let font = theme::legend((rect.height() * 0.8).max(8.0));
    let caption = bars.to_string();
    let fitted = text::fit(
        painter,
        &caption,
        font.clone(),
        (rect.width() - 8.0 * s).max(0.0),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        &fitted,
        font,
        p.silkscreen,
    );
}
