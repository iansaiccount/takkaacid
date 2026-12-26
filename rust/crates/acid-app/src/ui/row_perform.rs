//! The performance row: OCT -, +2, OCT +, CLEAR and SHUFFLE on the left; RANDOM, 50% and CHROM on the right.

use std::sync::Arc;

use eframe::egui;

use crate::chopper_control::ChopperControl;

use crate::device::DeviceKind;
use crate::knobs::snap_to_detent;
use crate::midi;
use crate::state::SharedState;

use super::controls::{Key, learn_pick, switch_key};
use super::{
    PanelState, knob, layout, learn, panel, perform, row_repeat_random, scale, theme, tips,
    transport,
};

/// Draw the performance row into its cells.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // One rect per control, asked for by name: the catalogue owns the order and the count, so a control added to a cluster
    // widens that cluster instead of renumbering what a test clicks.
    let area = l.perform.area;
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let band_height = l.knobs.area.height();
    let octave_down = layout::control_rect(perform::cell(area, perform::Perform::OctaveDown));
    let octave_readout = layout::control_rect(perform::cell(area, perform::Perform::OctaveReadout));
    let octave_up = layout::control_rect(perform::cell(area, perform::Perform::OctaveUp));
    let clear_cell = layout::control_rect(perform::cell(area, perform::Perform::Clear));
    let randomise_cell = layout::control_rect(perform::cell(area, perform::Perform::Randomise));
    let shuffle_cell = perform::cell(area, perform::Perform::Shuffle);
    let density_cell = perform::cell(area, perform::Perform::Density);
    let scale_cell = perform::cell(area, perform::Perform::Scale);
    {
        let well = octave_readout;
        let scale = transport::key_scale(well);
        let painter = ui.painter();
        painter.rect_filled(well, 3.0 * scale, p.well);
        painter.rect_stroke(
            well,
            3.0 * scale,
            p.silkscreen_stroke(scale),
            egui::StrokeKind::Inside,
        );
        let octave = perform::octave_value(&state.pattern, state.showing_kind().has_roll());
        painter.text(
            well.center(),
            egui::Align2::CENTER_CENTER,
            octave.map_or_else(|| "+0".to_string(), |value| format!("{value:+}")),
            theme::legend(14.0 * scale),
            if octave.is_none() {
                p.silkscreen_dim
            } else {
                p.led_accent
            },
        );
    }
    for (rect, id, label, octaves, control) in [
        (
            octave_down,
            "octave-down",
            "OCT -",
            -1,
            tips::Control::OctaveDown,
        ),
        (octave_up, "octave-up", "OCT +", 1, tips::Control::OctaveUp),
    ] {
        let target = if octaves < 0 {
            midi::performance::PerformanceTarget::OctaveDown { device }
        } else {
            midi::performance::PerformanceTarget::OctaveUp { device }
        };
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, s, p, outline);
        }
        if switch_key(
            ui,
            state,
            Key {
                id,
                rect,
                label,
                lit: false,
                control,
                target: Some(target),
            },
            p,
        ) {
            if learning {
                learn::pick(state, &performance, target);
            } else {
                let moved = state.pattern.transposed(12 * octaves);
                state.pattern = Arc::new(moved);
                shared.set_pattern(Arc::clone(&state.pattern));
                state.dirty = true;
                // An octave move changes the pattern, so an armed CLEAR is stale: the second click would empty the line the
                // player has just transposed rather than the one they armed it against.
                super::clear::disarm(state);
            }
        }
    }

    // CLEAR empties the pattern on screen. It is the one action here with no undo, so it takes two clicks
    // (`ui::clear`), and it lives beside the octave keys because it is a thing done to the pattern rather than to the roll.
    let now = std::time::Instant::now();
    let armed = super::clear::is_armed(state.clear_armed_at, now);
    if switch_key(
        ui,
        state,
        Key {
            id: "clear-pattern",
            rect: clear_cell,
            label: if armed { "CLEAR?" } else { "CLEAR" },
            lit: armed,
            control: tips::Control::Clear,
            target: None,
        },
        p,
    ) && !learning
    {
        super::actions::clear(state, shared, now);
    }

    // SHUFFLE is a knob, not a key: it is the `swing` value the clock has always used, and a learned controller
    // writes the same atomic, so the fader and the hand meet in one place. It now sits in the old RANDOM slot on the
    // left, beside the octave keys and CLEAR.
    //
    // While a learn is choosing, the face stays on the panel — a control that disappears when the player is asked to
    // click it cannot be clicked — and the hand turns a scratch value instead, exactly as the tone knobs do.
    let choosing = learning;
    let before_swing = shared.swing.get();
    let mut swing = before_swing;
    let mut scratch = before_swing;
    let swing_target = midi::performance::PerformanceTarget::Swing { device };
    let shuffle_rect = shuffle_cell;
    let response = {
        let value = if choosing { &mut scratch } else { &mut swing };
        perform_knob(
            ui,
            shuffle_cell,
            band_height,
            s,
            "shuffle",
            "SHUFFLE",
            value,
            p,
        )
    };
    learn::hover_value(
        &response,
        state,
        tips::Control::Shuffle,
        swing_target,
        || format!("{:.0}%", swing.clamp(0.0, 1.0) * 100.0),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, swing_target) {
        panel::learn_highlight(ui.painter(), shuffle_rect, s, p, outline);
    }
    if choosing {
        learn_pick(
            ui,
            state,
            &performance,
            "learn-shuffle",
            shuffle_rect,
            swing_target,
        );
    } else if swing != before_swing {
        shared.swing.set(swing.clamp(0.0, 1.0));
        state.dirty = true;
    }

    // DENSITY is how much of the pattern a roll fills: 0 leaves the one guaranteed step, 1 fills every step.
    let before_density = state.density;
    let mut density = state.density;
    let caption = format!("{:.0}%", density.clamp(0.0, 1.0) * 100.0);
    let response = perform_knob(
        ui,
        density_cell,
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
    // notes — so the SCALE cell is the chopper's AMOUNT dial instead, while its RESET key lives in the upper row.
    match state.showing_kind() {
        DeviceKind::Chopper => {
            draw_chopper_amount(state, shared, ui, scale_cell, band_height, s, p);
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
                scale_cell,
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

    // The `REPEAT RANDOM` runner reads the focused device's `SharedState`, not the panel, so the panel publishes its DENSITY
    // and SCALE into the device each frame (not while a learn is choosing, which turns a scratch value). A knob move or a
    // focus switch then reaches the device before the next frame's pump.
    if !learning {
        shared.set_repeat_random_density(state.density);
        shared.set_repeat_random_scale(state.scale);
    }

    if switch_key(
        ui,
        state,
        Key {
            id: "randomise",
            rect: randomise_cell,
            label: "RANDOM",
            lit: false,
            control: tips::Control::Randomise,
            target: None,
        },
        p,
    ) && !learning
    {
        super::actions::randomise(state, shared);
    }
    row_repeat_random::draw(state, shared, ui, l, s, p);
}

/// The CHOPPER's `AMOUNT` dial in the shared row's `SCALE` cell, where every other face keeps `CHROM`.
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
        learn_pick(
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
fn perform_knob(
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
