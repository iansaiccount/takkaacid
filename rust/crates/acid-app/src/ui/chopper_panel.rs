//! The CHOPPER's face: the six tone dials and `SPEED`, the `ADSR`/`LFO1`/`LFO2` boxes, the break heading, the shared
//! performance row with `REPEAT RANDOM` and `AMOUNT` in its upper row, and no `ZONE`/`PATCH` or patch card.
//!
//! It is the sampler/RE-PLAYER panel family: the tone dials are `crate::knobs::Knob`'s six (the sampler's tone is the
//! 303's tone, and the chopper's too), and the `ADSR` and LFO boxes are the shared `row_env`/`row_lfo` rows. The controls
//! the chopper adds of its own — `SPEED`, `REPEAT RANDOM` and `AMOUNT` — live in `crate::chopper_control`'s catalogue,
//! so the face and the performance map read one list.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::chopper_control::{
    ChopperControl, SPEED_CAPTIONS, speed_caption, speed_position, speed_step,
};
use crate::state::SharedState;

use super::{
    PanelState, break_card, controls, knob, layout, learn, panel, row_env, row_lfo, row_perform,
    sampler_panel, stepper, text, theme, tips,
};

/// The `SPEED` selector's stable interaction/focus id.
pub const SPEED_SELECTOR_ID: &str = "chopper-speed";

/// How wide the `REPEAT RANDOM` key and the `AMOUNT` dial's cell are in the performance band's upper row, in design
/// pixels, with the gap between them.
const REPEAT_WIDTH: f32 = 132.0;
const AMOUNT_WIDTH: f32 = 104.0;
const KEY_GAP: f32 = 6.0;

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past the test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("chopper-knob", slot_index))
}

/// The stable interaction id of one of the chopper's own controls.
fn control_id(control: ChopperControl) -> &'static str {
    match control {
        ChopperControl::Speed => SPEED_SELECTOR_ID,
        ChopperControl::RepeatRandom => "chopper-repeat-random",
        ChopperControl::Amount => "chopper-amount",
    }
}

/// The `SPEED` selector's cell: the seventh of the tone row, where the acid keeps its `ACCENT`.
pub fn speed_cell(l: &layout::PanelLayout) -> Rect {
    sampler_panel::tone_cells(l)[sampler_panel::dials().count()]
}

/// The `REPEAT RANDOM` key's rect in the performance band's upper row.
pub fn repeat_random_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    let row = l.perform_top;
    let width = (REPEAT_WIDTH * s).min(row.width());
    Rect::from_min_size(row.min, vec2(width, row.height()))
}

/// The `AMOUNT` dial's cell in the performance band's upper row, right of `REPEAT RANDOM`.
pub fn amount_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    let row = l.perform_top;
    let left = (repeat_random_rect(l, s).right() + KEY_GAP * s).min(row.right());
    let width = (AMOUNT_WIDTH * s).min((row.right() - left).max(0.0));
    Rect::from_min_size(Pos2::new(left, row.top()), vec2(width, row.height()))
}

/// Draw the CHOPPER's face: the tone row (six dials and `SPEED`), the `ADSR` and LFO boxes, the break heading and the
/// shared performance row, with `REPEAT RANDOM` and `AMOUNT` in the band's upper row.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let tone_cells = sampler_panel::tone_cells(l);
    for (slot, knob_of) in sampler_panel::dials().enumerate() {
        let Some(cell) = tone_cells.get(slot).copied() else {
            break;
        };
        let slot_index = knob_of.index();
        let before = state.knobs[slot_index];
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.knobs[slot_index]
        };
        let response = knob::knob(
            &mut cell_ui,
            tone_knob_id(slot_index),
            knob_of.label(shared),
            value,
            diameter,
            p,
        );
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob_of),
            target,
            || knob_of.value_text(knob_of.read(shared)),
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-chopper-knob-{slot_index}"),
                cell,
                target,
            );
            continue;
        }
        knob_of.publish(shared, state.knobs[slot_index]);
        if state.knobs[slot_index] != before {
            state.dirty = true;
        }
    }
    draw_speed(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "chopper-amp-knob");
    break_card::draw_heading(state, shared, ui, l, s, p);
    row_lfo::draw(state, shared, ui, l, s, p, "chopper-lfo");
    row_perform::draw(state, shared, ui, l, s, p);
    draw_repeat_random(state, shared, ui, l, s, p);
    draw_amount(state, shared, ui, l, s, p);
}

/// The `SPEED` stepper in the seventh tone cell: three detents captioned `HALF`, `NORM` and `DOUBLE`.
fn draw_speed(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::Speed;
    let position = control.read(shared);
    let step = speed_step(position);
    let caption = speed_caption(position);
    let cell = speed_cell(l);
    let learning = learn::active(state.learn);
    let target = control.learn_target(state.face_device());
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: control_id(control),
            caption: control.label(),
            control: control.tip(),
            target: Some(target),
        },
        || control.value_text(position),
        |painter, rect| paint_speed(painter, rect, caption, s, p),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        controls::learn_pick(ui, state, &performance, "learn-chopper-speed", cell, target);
    } else if let Some(delta) = delta {
        let next = stepper::stepped(step, delta, SPEED_CAPTIONS.len());
        if next != step {
            control.publish(shared, speed_position(next));
            state.dirty = true;
        }
    }
}

/// Paint the `SPEED` well: the detent's caption in the legend font, ASCII only (`HALF`, `NORM`, `DOUBLE`).
fn paint_speed(painter: &egui::Painter, rect: Rect, caption: &str, s: f32, p: &theme::Palette) {
    painter.rect_filled(rect, 3.0 * s, p.well);
    painter.rect_stroke(
        rect,
        3.0 * s,
        p.silkscreen_stroke(s),
        egui::StrokeKind::Inside,
    );
    let font = theme::legend(16.0 * s);
    let fitted = text::fit(
        painter,
        caption,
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

/// The `REPEAT RANDOM` toggle key in the performance band's upper row.
fn draw_repeat_random(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::RepeatRandom;
    let lit = shared.chopper_repeat_random();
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
            id: control_id(control),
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

/// The `AMOUNT` dial in the performance band's upper row: the per-step mutation probability of `REPEAT RANDOM`.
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
        egui::Id::unique(control_id(control)),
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
