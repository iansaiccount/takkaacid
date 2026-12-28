//! The bordered `RANDOM` section in the performance band.
//!
//! One LFO box wide and two LFO boxes tall, right-aligned in the performance band and flush with it:
//! `REPEAT RANDOM` and `BARS` across its top row on the same inset visual band as an LFO box's dials, and the
//! right-aligned bottom row holding `NOW` (under `REPEAT RANDOM`, the same height), `DENSITY` and the scale dial
//! (CHOPPER's `AMOUNT`). `DRUMS` has no section. The CHOPPER's `RESET` stays outside, immediately left of the box.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::chopper_control::ChopperControl;
use crate::device::DeviceKind;
use crate::knobs::snap_to_detent;
use crate::repeat_random_control;
use crate::state::SharedState;

use super::controls;
use super::{
    PanelState, boxed, knob, layout, learn, panel, scale, stepper, theme, tips, transport,
};

/// A single column-width boxed section's geometry, in window pixels.
///
/// `outer` is the bordered box; the rest are the key or cell rect each control is drawn in. `now` is the `NOW`
/// key rect — the same height as `repeat_random`, centred in the bottom row's first cell — while `density` and
/// `scale` are their cells. `outer` is an empty rect on `DRUMS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RandomBoxLayout {
    pub outer: Rect,
    pub heading: Rect,
    pub repeat_random: Rect,
    pub bars: Rect,
    pub now: Rect,
    pub density: Rect,
    pub scale: Rect,
}

/// The parts of a `BARS` cell: the two stacked arrow keys and the value well, all full cell height.
#[derive(Clone, Copy, Debug)]
pub struct BarsLayout {
    pub up: Rect,
    pub down: Rect,
    pub display: Rect,
}

fn empty() -> RandomBoxLayout {
    RandomBoxLayout {
        outer: Rect::NOTHING,
        heading: Rect::NOTHING,
        repeat_random: Rect::NOTHING,
        bars: Rect::NOTHING,
        now: Rect::NOTHING,
        density: Rect::NOTHING,
        scale: Rect::NOTHING,
    }
}

/// Lay the `RANDOM` section out inside the performance band for `kind`.
///
/// The box is right-aligned and flush with the band's top and bottom: width `boxed::column_width` and height
/// `2 * boxed::BOX_HEIGHT` at the design size (312 × 112 design px). `DRUMS` gets an empty layout.
pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> RandomBoxLayout {
    match kind {
        DeviceKind::Drums => empty(),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            let band = l.perform_top.union(l.perform.area);
            let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
            let width = boxed::column_width(band.width()).min(band.width());
            let height = (2.0 * boxed::BOX_HEIGHT * unit).min(band.height());
            let outer = Rect::from_min_max(
                Pos2::new(band.right() - width, band.top()),
                Pos2::new(band.right(), band.top() + height),
            );
            let pad = 3.0 * unit;
            let inner = outer.shrink(pad);
            let gap = theme::GAP * unit;

            let rows = layout::perform_rows(band);
            let top_row = Rect::from_min_max(
                Pos2::new(inner.left(), inner.top()),
                Pos2::new(inner.right(), rows.top.bottom().max(inner.top())),
            );
            let repeat_width = layout::REPEAT_RANDOM_WIDTH * unit;
            let bars_width = layout::BARS_WIDTH * unit;
            let heading_width = (inner.width() - repeat_width - bars_width - 2.0 * gap).max(0.0);
            let heading = Rect::from_min_size(top_row.min, vec2(heading_width, top_row.height()));
            // The top-row keys share an LFO box's dial visual band: inset the same distance from the box's top edge
            // and the same height, so they clear the border like the LFO dials do. The heading stays at `inner.top`.
            let box_unit = (outer.height() / (2.0 * boxed::BOX_HEIGHT)).max(0.0);
            let top_band = boxed::dial_band(Rect::from_min_size(
                outer.min,
                vec2(outer.width(), boxed::BOX_HEIGHT * box_unit),
            ));
            let repeat_random = Rect::from_min_size(
                Pos2::new(heading.right() + gap, top_band.top()),
                vec2(repeat_width, top_band.height()),
            );
            let bars = Rect::from_min_size(
                Pos2::new(repeat_random.right() + gap, top_band.top()),
                vec2(bars_width, top_band.height()),
            );

            // The bottom row is right-aligned with the top row, starting under REPEAT RANDOM and ending at the
            // box's inner right wall, so the part under the RANDOM heading stays open.
            let bottom = Rect::from_min_max(
                Pos2::new(repeat_random.left(), rows.shared.top()),
                Pos2::new(inner.right(), rows.shared.bottom()),
            );
            let cell_width = ((inner.right() - repeat_random.left() - 2.0 * gap) / 3.0).max(0.0);
            let cell = |index: usize| {
                Rect::from_min_size(
                    Pos2::new(
                        repeat_random.left() + index as f32 * (cell_width + gap),
                        bottom.top(),
                    ),
                    vec2(cell_width, bottom.height()),
                )
            };
            // NOW is a key the height of REPEAT RANDOM, centred in its bottom-row cell.
            let now_cell = cell(0);
            let now_height = repeat_random.height();
            let now = Rect::from_min_size(
                Pos2::new(now_cell.left(), bottom.center().y - now_height * 0.5),
                vec2(cell_width, now_height),
            );

            RandomBoxLayout {
                outer,
                heading,
                repeat_random,
                bars,
                now,
                density: cell(1),
                scale: cell(2),
            }
        }
    }
}

/// Lay the `BARS` arrows and value well across the full height of the box's `BARS` cell.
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

/// Draw the `RANDOM` box for the face on the panel: border, title, both rows and their controls.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let b = layout(l, kind);
    if b.outer == Rect::NOTHING {
        return;
    }
    let band_height = l.knobs.area.height();
    let learning = learn::active(state.learn);

    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "RANDOM", "", s, p);

    match kind {
        DeviceKind::Drums => return,
        DeviceKind::Chopper => {
            draw_reset(state, shared, ui, l, s, p);
            draw_chopper_toggle(state, shared, ui, b.repeat_random, s, p);
        }
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer => {
            draw_generic_toggle(state, shared, ui, b.repeat_random, p);
        }
    }
    draw_bars(kind, state, shared, ui, b, s, p);

    // DENSITY is how much of the pattern a roll fills: 0 leaves the one guaranteed step, 1 fills every step.
    let before_density = state.density;
    let mut density = state.density;
    let caption = format!("{:.0}%", density.clamp(0.0, 1.0) * 100.0);
    let response = perform_knob(
        ui,
        b.density,
        band_height,
        s,
        "density",
        &caption,
        &mut density,
        p,
    );
    tips::hover_value(&response, state.help(), tips::Control::Density, || {
        format!("{:.0}%", density.clamp(0.0, 1.0) * 100.0)
    });
    if !learning {
        state.density = density.clamp(0.0, 1.0);
        if state.density != before_density {
            state.dirty = true;
        }
    }

    // SCALE snaps on release, never mid-drag: a frame-by-frame snap pulls the position back onto the detent it
    // started from, and a slow drag could never cross a midpoint. A chopper has no scale — its RANDOM rolls slice
    // notes — so the scale cell is the chopper's AMOUNT dial instead, while its RESET key lives in the upper row.
    match kind {
        DeviceKind::Chopper => {
            draw_chopper_amount(state, shared, ui, b.scale, band_height, s, p);
        }
        DeviceKind::Acid
        | DeviceKind::Drums
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer => {
            let mut position = state.scale_knob;
            let response = perform_knob(
                ui,
                b.scale,
                band_height,
                s,
                "scale",
                state.scale.name(),
                &mut position,
                p,
            );
            tips::hover_value(&response, state.help(), tips::Control::Scale, || {
                scale::scale_from_position(position).name().to_string()
            });
            if !learning {
                state.scale_knob = position.clamp(0.0, 1.0);
                if !response.dragged() {
                    state.scale_knob = snap_to_detent(
                        state.scale_knob,
                        scale::scale_from_position,
                        scale::scale_position,
                    );
                    let snapped = scale::scale_from_position(state.scale_knob);
                    if snapped != state.scale {
                        state.scale = snapped;
                        state.dirty = true;
                    }
                }
            }
        }
    }

    // The `REPEAT RANDOM` runner reads the focused device's `SharedState`, not the panel, so the panel publishes its
    // DENSITY and SCALE into the device each frame (not while a learn is choosing, which turns a scratch value). A knob
    // move or a focus switch then reaches the device before the next frame's pump.
    if !learning {
        shared.set_repeat_random_density(state.density);
        shared.set_repeat_random_scale(state.scale);
    }

    if controls::switch_key(
        ui,
        state,
        controls::Key {
            id: "randomise",
            rect: b.now,
            label: "NOW",
            lit: false,
            control: tips::Control::Randomise,
            target: None,
        },
        p,
    ) && !learning
    {
        super::actions::randomise(state, shared);
    }
}

/// The CHOPPER's `RESET` key, outside and immediately left of the `RANDOM` box.
fn draw_reset(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let rect = super::row_repeat_random::reset_cell(l, s);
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
    rect: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::RepeatRandom;
    let lit = shared.repeat_random();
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
    rect: Rect,
    p: &theme::Palette,
) {
    let lit = shared.repeat_random();
    let learning = learn::active(state.learn);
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
    b: RandomBoxLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = match kind {
        DeviceKind::Drums => return,
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => b.bars,
    };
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

/// The CHOPPER's `AMOUNT` dial in the RANDOM box's scale cell, where every other face keeps the scale.
fn draw_chopper_amount(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    cell: egui::Rect,
    band_height: f32,
    s: f32,
    p: &theme::Palette,
) {
    let control = ChopperControl::Amount;
    let before = control.read(shared);
    let learning = learn::active(state.learn);
    let target = control.learn_target(state.face_device());
    let mut value = before;
    let mut scratch = before;
    let value = if learning { &mut scratch } else { &mut value };
    let face = knob::small_face(cell, band_height, s);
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

/// A small knob in a performance-row cell: 42 px face and caption, centred in the full row-height cell.
#[allow(clippy::too_many_arguments)]
pub(super) fn perform_knob(
    ui: &mut egui::Ui,
    cell: egui::Rect,
    band_height: f32,
    s: f32,
    id: &str,
    label: &str,
    value: &mut f32,
    p: &theme::Palette,
) -> egui::Response {
    let face = knob::small_face(cell, band_height, s);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(face.rect));
    cell_ui.set_clip_rect(cell);
    knob::knob(
        &mut cell_ui,
        egui::Id::unique(id),
        label,
        value,
        face.diameter,
        p,
    )
}
