//! The knob row: the six tone dials and the `WAVEFORM` selector, drawn in the catalogue's order.
//!
//! Everything the row needs about a knob — its slot, caption, hover help, learn target and the atomic it drives — comes
//! from `crate::knobs`, so this file cannot disagree with the saved file or the learn map. The waveform is the one knob
//! that is not a dial: it is a selector that steps the wave catalogue and draws the wave's shape in its cell.

use eframe::egui;

use crate::knobs::{Kind, Knob};
use crate::state::SharedState;

use super::{PanelState, face, knob, layout, learn, panel, stepper, theme, tips, wave_picture};

/// The `WAVEFORM` selector's stable interaction/focus id.
pub const WAVEFORM_SELECTOR_ID: &str = "acid-wave";

/// Draw the six tone dials and the `WAVEFORM` selector into the seven top-row tone cells, at the shared band scale.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut egui::Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    // The row is the catalogue, walked in drawing order: a knob's slot, caption, tooltip, learn target and the atomic it
    // drives all come from `Knob`, so this loop cannot disagree with the saved file or the learn map.
    let performance = std::sync::Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    for (knob, cell) in Knob::ALL.iter().zip(l.knobs.cells.iter()) {
        let knob = *knob;
        let slot = knob.index();
        let cell = *cell;
        if knob.kind() == Kind::Switch {
            // The waveform is a selector, not a rotatable dial: it steps the wave catalogue and draws the wave's shape.
            let before = shared.waveform();
            let target = knob.learn_target(device);
            let delta = stepper::draw(
                ui,
                state,
                s,
                p,
                stepper::Selector {
                    cell,
                    band_height: l.knobs.area.height(),
                    id: WAVEFORM_SELECTOR_ID,
                    caption: knob.caption(),
                    control: tips::Control::for_knob(knob),
                    target: Some(target),
                },
                || knob.value_text(knob.read(shared)),
                |painter, rect| {
                    wave_picture::draw_waveform(painter, rect, before, p.silkscreen, 2.0 * s)
                },
            );
            if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                panel::learn_highlight(ui.painter(), cell, s, p, outline);
            }
            if learning {
                super::controls::learn_pick(
                    ui,
                    state,
                    &performance,
                    "learn-acid-wave",
                    cell,
                    target,
                );
            } else if let Some(delta) = delta {
                let next = acid_core::oscillator::Waveform::from_index(stepper::stepped(
                    before.index(),
                    delta,
                    acid_core::oscillator::Waveform::ALL.len(),
                ));
                shared.set_waveform(next);
                if next != before {
                    state.dirty = true;
                }
            }
            continue;
        }
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let (shown, automated) = face::tone_value(state, knob);
        let before = state.knobs[slot];
        // While choosing a knob to teach, the knobs stand back: a click picks the knob instead of turning it, and
        // the turn goes into a scratch value so a stray drag cannot move the patch either. An automated dial draws into
        // the scratch too: the song owns its face and the manual base must stay untouched.
        let choosing = learning;
        let learn_target = knob.learn_target(device);
        let mut scratch = shown;
        // The caption is read before the knob borrows its value.
        let label = knob.label(shared);
        let target = if choosing || automated {
            &mut scratch
        } else {
            &mut state.knobs[slot]
        };
        let response = knob::knob(
            &mut cell_ui,
            egui::Id::unique(("knob", slot)),
            label,
            target,
            diameter,
            p,
        );
        if automated {
            face::paint_automated(ui.painter(), tone.face, s, p);
        }
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob),
            learn_target,
            || {
                format!(
                    "{}{}",
                    knob.value_text(shown),
                    if automated { " (automated)" } else { "" }
                )
            },
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, learn_target) {
            // Choosing asks "which one?" of every knob; once one is picked only it keeps the border, because the turn of
            // the controller is about to bind to it.
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if choosing {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-knob-{slot}"),
                cell,
                learn_target,
            );
            continue;
        }
        if !automated {
            // Publish straight away: the audio thread's next block picks it up, so the move is heard now.
            knob.publish(shared, state.knobs[slot]);
            // Only the hand marks the session unsaved.
            if state.knobs[slot] != before {
                state.dirty = true;
            }
        }
    }
}
