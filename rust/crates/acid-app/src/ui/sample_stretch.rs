//! The shared `STRETCH` key on the three pitched sample-player faces: `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`.
//!
//! The key draws, explains, highlights for MIDI learn and toggles through `crate::sample_stretch_control`, so all three
//! faces share one caption, tip, state flag and performance target; only the cell it is drawn in differs between the
//! sampler faces' left cell and the RE-PLAYER's third switch slot.

use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use crate::sample_stretch_control;
use crate::state::SharedState;

use super::{PanelState, controls, layout, learn, panel, theme};

/// The shared `STRETCH` key cell: the left side of the performance band's upper row, scaled like the CHOPPER's key.
pub fn stretch_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    super::row_repeat_random::stretch_cell(l, s)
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
            label: sample_stretch_control::LABEL,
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
