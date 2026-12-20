//! The amp-envelope row: four dials under the tone row on the sampler, poly-sampler and FM faces.

use eframe::egui::Ui;

use crate::amp_env::AmpEnvControl;
use crate::state::SharedState;

use super::{PanelState, group, knob, layout, learn, panel, theme};

/// Draw the four amp-envelope dials into their cells and write their atomics. `id_prefix` keeps the egui ids distinct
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
    group::frame(ui.painter(), rows.env.area, "ADSR", s, p);
    let band_height = l.knobs.area.height();
    for control in AmpEnvControl::ALL {
        let Some(cell) = rows.env.cells.get(control.index()).copied() else {
            break;
        };
        let slot = control.index();
        let before = state.amp_env[slot];
        let face = knob::small_face(cell, band_height, s);
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(face.rect));
        cell_ui.set_clip_rect(cell);
        let target = control.learn_target(device);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.amp_env[slot]
        };
        let response = knob::knob(
            &mut cell_ui,
            egui::Id::unique((id_prefix, slot)),
            control.caption(),
            value,
            face.diameter,
            p,
        );
        learn::hover_value(&response, state, control.tip(), target, || {
            control.value_text(control.read(shared))
        });
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), layout::control_rect(cell), s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-{id_prefix}-{slot}"),
                layout::control_rect(cell),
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
