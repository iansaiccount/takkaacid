//! The RE-PLAYER's face: the sampler's six tone dials, `ADSR`, both LFO boxes and the shared performance row.
//!
//! The `START` dial, `REPITCH`/`RESTART` keys and the sample card are this machine's own and arrive in a later task.

use std::sync::Arc;

use eframe::egui::Ui;

use crate::state::SharedState;

use super::{
    PanelState, knob, layout, learn, panel, row_env, row_lfo, row_perform, sampler_panel, theme,
};

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past a test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("replayer-knob", slot_index))
}

/// Draw the minimal RE-PLAYER face: the six tone dials, the `ADSR` and LFO boxes, and the shared performance row.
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
            crate::ui::tips::Control::for_knob(knob_of),
            target,
            || knob_of.value_text(knob_of.read(shared)),
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-replayer-knob-{slot_index}"),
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
    row_env::draw(state, shared, ui, l, s, p, "replayer-amp-knob");
    row_lfo::draw(state, shared, ui, l, s, p, "replayer-lfo");
    row_perform::draw(state, shared, ui, l, s, p);
}
