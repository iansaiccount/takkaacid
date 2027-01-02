//! The CHOPPER's face: the six tone dials and `SPEED`, the `ADSR`/`LFO1`/`LFO2` boxes, the break heading, the shared
//! performance row with `STRETCH` and `QUALITY` in the `DEVICE` box, the bordered `RANDOM` box at the right holding
//! `REPEAT RANDOM`, `BARS` and `AMOUNT` with `NOW` and `DENSITY`, and `RESET` in the `PATTERN` box; no
//! `ZONE`/`PATCH` or patch card.
//!
//! It is the sampler/RE-PLAYER panel family: the tone dials are `crate::knobs::Knob`'s six (the sampler's tone is the
//! 303's tone, and the chopper's too), and the `ADSR` and LFO boxes are the shared `row_env`/`row_lfo` rows. The controls
//! the chopper adds of its own — `SPEED`, `REPEAT RANDOM`, `AMOUNT` and `STRETCH` — live in `crate::chopper_control`'s
//! catalogue, so the face and the performance map read one list; the face-only `QUALITY` key reads the shared
//! `StretchQuality` catalogue and the CHOPPER's own tips from `chopper_control`, and is not learnable.

use std::sync::Arc;

use eframe::egui::{self, Align2, Rect, Ui};

use crate::chopper_control::{
    ChopperControl, SPEED_CAPTIONS, quality_tip, speed_caption, speed_position, speed_step,
};
use crate::device::DeviceKind;
use crate::state::SharedState;
use crate::stretch_quality::StretchQuality;

use super::{
    PanelState, break_card, controls, face, knob, layout, learn, panel, row_env, row_lfo,
    row_perform, sampler_panel, stepper, text, theme, tips,
};

/// The `SPEED` selector's stable interaction/focus id.
pub const SPEED_SELECTOR_ID: &str = "chopper-speed";

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past the test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("chopper-knob", slot_index))
}

/// The stable interaction id of one of the chopper's own controls.
pub(super) fn control_id(control: ChopperControl) -> &'static str {
    match control {
        ChopperControl::Speed => SPEED_SELECTOR_ID,
        ChopperControl::RepeatRandom => "chopper-repeat-random",
        ChopperControl::Amount => "chopper-amount",
        ChopperControl::Stretch => "chopper-stretch",
    }
}

/// The `SPEED` selector's cell: the seventh of the tone row, where the acid keeps its `ACCENT`.
pub fn speed_cell(l: &layout::PanelLayout) -> Rect {
    sampler_panel::tone_cells(l)[sampler_panel::dials().count()]
}

/// The CHOPPER's `STRETCH` key cell: the first of the DEVICE box's two bottom-row key cells.
pub fn stretch_cell(l: &layout::PanelLayout) -> Rect {
    super::sample_stretch::stretch_cell(l)
}

/// The CHOPPER's `QUALITY` key cell: the second of the DEVICE box's two bottom-row key cells.
pub fn quality_cell(l: &layout::PanelLayout) -> Rect {
    super::sample_stretch::quality_cell(l)
}

/// The CHOPPER's `REPEAT RANDOM` key rect in its `RANDOM` box.
pub fn repeat_random_rect(l: &layout::PanelLayout, _s: f32) -> Rect {
    super::random_box::layout(l, crate::device::DeviceKind::Chopper).repeat_random
}

/// The CHOPPER's `RESET` key cell: the `PATTERN` box's second heading spare slot.
pub fn reset_cell(l: &layout::PanelLayout, kind: DeviceKind) -> Rect {
    super::pattern_box::layout(l, kind).reset
}

/// The CHOPPER's `AMOUNT` dial cell in the `RANDOM` box's scale cell.
pub fn amount_cell(l: &layout::PanelLayout, _s: f32) -> Rect {
    super::random_box::layout(l, crate::device::DeviceKind::Chopper).scale
}

/// The CHOPPER's `BARS` stepper cell in its `RANDOM` box.
pub fn bars_cell(l: &layout::PanelLayout, _s: f32) -> Rect {
    super::random_box::layout(l, crate::device::DeviceKind::Chopper).bars
}

/// Draw the CHOPPER's face: the tone row (six dials and `SPEED`), the `ADSR` and LFO boxes, the break heading and the
/// three performance boxes with `RESET` in the `PATTERN` box.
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
        let auto_target = crate::automation::AutomationTarget::Knob {
            device: state.face_device_number(),
            knob: knob_of,
        };
        let hand = face::hand_begin(state, auto_target, before, learning);
        let mut value = hand.value;
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let response = knob::knob(
            &mut cell_ui,
            tone_knob_id(slot_index),
            knob_of.label(shared),
            &mut value,
            diameter,
            p,
        );
        if hand.automated {
            face::paint_automated(ui.painter(), tone.face, s, p);
        }
        let shown = if hand.editable { value } else { hand.value };
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob_of),
            target,
            || {
                format!(
                    "{}{}",
                    knob_of.value_text(shown),
                    if hand.automated { " (automated)" } else { "" }
                )
            },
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
        if let Some(published) = face::hand_finish(state, auto_target, &hand, &response, value) {
            state.knobs[slot_index] = published;
            knob_of.publish(shared, state.knobs[slot_index]);
            if state.knobs[slot_index] != before {
                state.dirty = true;
            }
        }
    }
    draw_speed(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "chopper-amp-knob");
    break_card::draw_heading(state, shared, ui, l, s, p);
    row_lfo::draw(state, shared, ui, l, s, p, "chopper-lfo");
    row_perform::draw(state, shared, ui, l, s, p);
    draw_stretch(state, shared, ui, l, s, p);
    draw_quality(state, shared, ui, l, p);
}

/// The `STRETCH` toggle key in the performance band's left side: lit when `SPEED` keeps pitch while changing duration.
fn draw_stretch(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::Stretch;
    let lit = shared.chopper_stretch();
    let rect = stretch_cell(l);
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
            label: if lit {
                control.label()
            } else {
                ChopperControl::Speed.label()
            },
            lit,
            control: if lit {
                control.tip()
            } else {
                tips::Control::ChopperSpeedMode
            },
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

/// The `QUALITY` key beside `STRETCH`: `HI-Q` dark by default, `LIVE` lit when live stretch is selected. It is
/// face-only and not MIDI-learnable, so it wears no learn outline and a click during LEARN picks nothing.
fn draw_quality(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    p: &theme::Palette,
) {
    let quality = StretchQuality::read(shared);
    let rect = quality_cell(l);
    let learning = learn::active(state.learn);
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id: "chopper-quality",
            rect,
            label: quality.label(),
            lit: matches!(quality, StretchQuality::Live),
            control: quality_tip(quality),
            target: None,
        },
        p,
    );
    if clicked && !learning {
        quality.other().publish(shared);
        state.dirty = true;
    }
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
