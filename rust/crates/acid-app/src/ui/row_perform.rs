//! The performance row: the `DEVICE`, `PATTERN` and `RANDOM` sections, or the old left cluster on the rich faces.
//!
//! The switched faces (`ACID`, `FM`, `JUNO`, `TX81Z`) draw the three bordered sections. The sampler, poly-sampler,
//! chopper and re-player keep the old left cluster beside the `RANDOM` box until they are moved; `DRUMS` never reaches
//! this row.

use std::sync::Arc;

use eframe::egui;

use crate::device::DeviceKind;
use crate::midi;
use crate::state::SharedState;

use super::controls::{Key, learn_pick, switch_key};
use super::{
    PanelState, device_box, layout, learn, panel, pattern_box, perform, random_box, theme, tips,
    transport,
};

/// Draw the performance row: the three boxes on the switched faces, the old left cluster and `RANDOM` box on the rest.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    match state.showing_kind() {
        DeviceKind::Acid | DeviceKind::Fm | DeviceKind::Juno | DeviceKind::Tx81z => {
            device_box::draw(state, shared, ui, l, s, p);
            pattern_box::draw(state, shared, ui, l, s, p);
            random_box::draw(state, shared, ui, l, s, p);
        }
        DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Chopper
        | DeviceKind::RePlayer => {
            draw_old_left_cluster(state, shared, ui, l, s, p);
            random_box::draw(state, shared, ui, l, s, p);
        }
        DeviceKind::Drums => {}
    }
}

/// The old left cluster (`OCT -`, octave well, `OCT +`, `CLEAR`, `SHUFFLE`), kept for the rich faces until they move
/// onto the `PATTERN` box.
fn draw_old_left_cluster(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // One rect per control, asked for by name: the catalogue owns the order and the count, so a control added to the
    // cluster widens it instead of renumbering what a test clicks.
    let area = l.perform.area;
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let band_height = l.knobs.area.height();
    let octave_down = layout::control_rect(perform::cell(area, perform::Perform::OctaveDown));
    let octave_readout = layout::control_rect(perform::cell(area, perform::Perform::OctaveReadout));
    let octave_up = layout::control_rect(perform::cell(area, perform::Perform::OctaveUp));
    let clear_cell = layout::control_rect(perform::cell(area, perform::Perform::Clear));
    let shuffle_cell = perform::cell(area, perform::Perform::Shuffle);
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
    // writes the same atomic, so the fader and the hand meet in one place.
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
        random_box::perform_knob(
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
}
