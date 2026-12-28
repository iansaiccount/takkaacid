//! The shared `STRETCH` and `QUALITY` keys on the three pitched sample-player faces: `SAMPLER`, `POLYSAMPLER` and
//! `RE-PLAYER`.
//!
//! The shared mode key (`TAPE` while off, `STRETCH` while on) draws, explains, highlights for MIDI learn and toggles
//! through `crate::sample_stretch_control`, so all three faces share one caption, tip, state flag and performance target;
//! only the cell it is drawn in differs between the sampler faces' first key cell and the RE-PLAYER's third key cell. `QUALITY` sits immediately right of `STRETCH`
//! on every face, reads the shared `StretchQuality` state, is lit while `LIVE` is selected and is face-only: it is not
//! MIDI-learnable, so it wears no learn outline and a click while choosing a learn target does nothing.

use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use crate::device::DeviceKind;
use crate::sample_stretch_control;
use crate::state::SharedState;
use crate::stretch_quality::StretchQuality;

use super::{PanelState, controls, device_box, layout, learn, panel, theme};

/// The shared `STRETCH` key cell: the first of the DEVICE box's two bottom-row key cells.
pub fn stretch_cell(l: &layout::PanelLayout, kind: DeviceKind) -> Rect {
    device_box::key_cells(&device_box::layout(l, kind), 2)[0]
}

/// The shared `QUALITY` key cell: the second of the DEVICE box's two bottom-row key cells, immediately right of
/// `STRETCH`.
pub fn quality_cell(l: &layout::PanelLayout, kind: DeviceKind) -> Rect {
    device_box::key_cells(&device_box::layout(l, kind), 2)[1]
}

/// Draw the shared `STRETCH` key at `rect`: its learn outline, face, hover help, learn pick and toggle.
///
/// While a learn session is active a click picks the key's performance target instead of toggling; otherwise it flips the
/// shared flag and marks the session unsaved.
pub fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    let kind = state.showing_kind();
    let Some(id) = sample_stretch_control::control_id(kind) else {
        return;
    };
    let target = sample_stretch_control::learn_target(state.face_device());
    let lit = sample_stretch_control::read(shared);
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id,
            rect,
            label: sample_stretch_control::label(lit),
            lit,
            control: sample_stretch_control::tip(),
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
        sample_stretch_control::publish(shared, !lit);
        state.dirty = true;
    }
}

/// Draw the shared `QUALITY` key at `rect`: its face, hover help and toggle.
///
/// The key reads the one shared `StretchQuality` state and is lit while `LIVE` is selected. It is face-only and not
/// MIDI-learnable, so it wears no learn outline, a click during a learn session picks nothing and changes nothing,
/// and otherwise it publishes the other quality and marks the session unsaved.
pub fn draw_quality(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    _s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    let kind = state.showing_kind();
    let Some(id) = sample_stretch_control::quality_control_id(kind) else {
        return;
    };
    let quality = StretchQuality::read(shared);
    let lit = match quality {
        StretchQuality::HiQ => false,
        StretchQuality::Live => true,
    };
    let clicked = controls::switch_key(
        ui,
        state,
        controls::Key {
            id,
            rect,
            label: quality.label(),
            lit,
            control: sample_stretch_control::quality_tip(quality),
            target: None,
        },
        p,
    );
    if !clicked || learning {
        return;
    }
    quality.other().publish(shared);
    state.dirty = true;
}
