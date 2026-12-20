//! The amp-envelope box: `ATTACK`, `DECAY`, `SUSTAIN` and `RELEASE` under the tone row on the sampler, poly-sampler
//! and FM faces.

use eframe::egui::Ui;

use crate::amp_env::AmpEnvControl;
use crate::state::SharedState;

use super::{PanelState, boxed, layout, learn, panel, theme};

/// Draw the amp-envelope dials into their boxed cells and write their atomics. `id_prefix` keeps the egui ids distinct
/// between the sampler and FM faces (`sampler-amp-knob` / `fm-amp-knob`).
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
    id_prefix: &'static str,
) {
    let performance = std::sync::Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let rows = layout::knob_rows(l.knobs.area);
    let box_rects = boxed::rects(rows.env.area);
    boxed::outline(ui.painter(), rows.env.area, s, p);
    boxed::heading(ui.painter(), box_rects.heading, "ADSR", "", s, p);
    for control in AmpEnvControl::ALL {
        let Some(cell) = rows.env.cells.get(control.index()).copied() else {
            break;
        };
        let slot = control.index();
        let before = state.amp_env[slot];
        let target = control.learn_target(device);
        let mut scratch = before;
        let response = {
            let value = if learning {
                &mut scratch
            } else {
                &mut state.amp_env[slot]
            };
            boxed::dial(
                ui,
                cell,
                egui::Id::unique((id_prefix, slot)),
                control.caption(),
                value,
                s,
                p,
            )
        };
        let shown = if learning {
            scratch
        } else {
            state.amp_env[slot]
        };
        learn::hover_value(&response, state, control.tip(), target, || {
            control.value_text(shown)
        });
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-{id_prefix}-{slot}"),
                cell,
                target,
            );
            continue;
        }
        control.publish(shared, state.amp_env[slot]);
        if state.amp_env[slot] != before {
            state.dirty = true;
        }
    }
}
