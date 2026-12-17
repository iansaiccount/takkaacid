//! The transport row: the device's direction and transpose, the pattern's grid and its readout, and the MIDI LEARN key.

use eframe::egui;

use acid_core::pattern::Grid;

use crate::state::SharedState;

use super::controls::{Key, switch_key};
use super::{PanelState, actions, layout, learn, panel, theme, tips, transport};
use crate::midi;

/// Draw the transport row into its cells.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // Every key here is a *request*: the rack owns the transport and fans it out to every device, so a row that wrote the
    // displayed device's atomic would be undone by the next sync.
    // One rect per cell, asked for by name. The catalogue owns the count, so adding a cell widens the row and draws here
    // without a second list of numbers.
    let reverse_cell = transport::cell(l.transport, transport::Cell::Reverse);
    let transpose_down = transport::cell(l.transport, transport::Cell::TransposeDown);
    let readout = transport::cell(l.transport, transport::Cell::Readout);
    let transpose_up = transport::cell(l.transport, transport::Cell::TransposeUp);
    let grid_cell = transport::cell(l.transport, transport::Cell::Grid);
    let grid_well = transport::cell(l.transport, transport::Cell::GridWell);
    let learn_cell = transport::cell(l.transport, transport::Cell::Learn);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = std::sync::Arc::clone(&state.performance);
    // REVERSE is the displayed device's direction, read from its own state and asked for as a request: the engine takes
    // it at the bar line, so the key may be lit for a bar before the line turns.
    let reversed = shared.is_reversed();
    let reverse_target = midi::performance::PerformanceTarget::Reverse { device };
    if let Some(outline) = learn::outline(state.learn, &state.performance, reverse_target) {
        panel::learn_highlight(ui.painter(), reverse_cell, s, p, outline);
    }
    if switch_key(
        ui,
        state,
        Key {
            id: "reverse",
            rect: reverse_cell,
            label: "REVERSE",
            lit: reversed,
            control: tips::Control::Reverse,
            target: Some(reverse_target),
        },
        p,
    ) {
        if learning {
            learn::pick(state, &performance, reverse_target);
        } else {
            // Not `dirty`: the direction lives in `SharedState` and no save file has a field for it. The transpose keys
            // beside it do not dirty for the same reason, and one of them dirtying is a file written for nothing.
            actions::reverse(state, shared);
        }
    }
    // The transpose pair: this device, a semitone at a time, as performance and never as the patch. The readout and both keys'
    // litness read `shared`, the device on the panel, so the row shows exactly the cell the keys write.
    let transpose_down_target = midi::performance::PerformanceTarget::TransposeDown { device };
    if let Some(outline) = learn::outline(state.learn, &state.performance, transpose_down_target) {
        panel::learn_highlight(ui.painter(), transpose_down, s, p, outline);
    }
    if switch_key(
        ui,
        state,
        Key {
            id: "transpose-down",
            rect: transpose_down,
            label: "TRANS -",
            lit: shared.transpose() < 0,
            control: tips::Control::TransposeDown,
            target: Some(transpose_down_target),
        },
        p,
    ) {
        if learning {
            learn::pick(state, &performance, transpose_down_target);
        } else {
            state.transport_request = Some(transport::Request::Transpose(-1));
        }
    }
    let transpose_up_target = midi::performance::PerformanceTarget::TransposeUp { device };
    if let Some(outline) = learn::outline(state.learn, &state.performance, transpose_up_target) {
        panel::learn_highlight(ui.painter(), transpose_up, s, p, outline);
    }
    if switch_key(
        ui,
        state,
        Key {
            id: "transpose-up",
            rect: transpose_up,
            label: "TRANS +",
            lit: shared.transpose() > 0,
            control: tips::Control::TransposeUp,
            target: Some(transpose_up_target),
        },
        p,
    ) {
        if learning {
            learn::pick(state, &performance, transpose_up_target);
        } else {
            state.transport_request = Some(transport::Request::Transpose(1));
        }
    }

    // The transpose reads out between the two keys that move it, in a well of its own: the value and the keys that change
    // it are one cluster, the way the tempo's `-` and `+` stack beside its number in the top band. The well scales off its
    // own rect like the keys beside it, so a small window shows a smaller number rather than a key-sized one in a row that
    // shrank around it.
    {
        let well = readout;
        let scale = transport::key_scale(well);
        let painter = ui.painter();
        painter.rect_filled(well, 3.0 * scale, p.well);
        painter.rect_stroke(
            well,
            3.0 * scale,
            p.silkscreen_stroke(scale),
            egui::StrokeKind::Inside,
        );
        let semitones = shared.transpose();
        painter.text(
            well.center(),
            egui::Align2::CENTER_CENTER,
            format!("{semitones:+}"),
            theme::legend(14.0 * scale),
            if semitones == 0 {
                p.silkscreen_dim
            } else {
                p.led_accent
            },
        );
    }

    // GRID: a **pattern edit**, not a transport request — the grid belongs to the pattern, so the key writes it at once and
    // the engine hears it on its next block. The well beside it prints the grid the pattern is on, dim at `1/16` and in
    // the accent otherwise: "this pattern is not on the plain grid" at a glance.
    if switch_key(
        ui,
        state,
        Key {
            id: "grid",
            rect: grid_cell,
            label: "GRID",
            lit: false,
            control: tips::Control::Grid,
            target: None,
        },
        p,
    ) && !learning
    {
        actions::grid(state, shared);
    }
    {
        let well = grid_well;
        let scale = transport::key_scale(well);
        let painter = ui.painter();
        painter.rect_filled(well, 3.0 * scale, p.well);
        painter.rect_stroke(
            well,
            3.0 * scale,
            p.silkscreen_stroke(scale),
            egui::StrokeKind::Inside,
        );
        let grid = state.pattern.grid;
        painter.text(
            well.center(),
            egui::Align2::CENTER_CENTER,
            grid.name(),
            theme::legend(14.0 * scale),
            if match grid {
                Grid::Sixteenth => true,
                Grid::ThirtySecond | Grid::EighthTriplet => false,
            } {
                p.silkscreen_dim
            } else {
                p.led_accent
            },
        );
    }

    // The last cell is the MIDI LEARN key (see `ui::learn`). It is asked for as `Cell::Learn`, so a re-ordered row cannot
    // bind a learn to whatever now sits in slot six.
    if switch_key(
        ui,
        state,
        Key {
            id: "learn",
            rect: learn_cell,
            label: learn::label(state.learn),
            lit: state.learn != learn::Step::Idle,
            control: tips::Control::Learn,
            target: None,
        },
        p,
    ) {
        actions::learn_toggle(state);
    }
}
