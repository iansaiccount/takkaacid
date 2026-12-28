//! The two LFO boxes on the sampler, poly-sampler and FM faces.
//!
//! Each LFO is one effect-sized box with its title (`LFO1`, `LFO2`) inside the top-left corner, the shape and
//! destination keys in the heading's spare cells on the left, three small dials (`RATE`, `DEPTH`, `RETRIG`) across
//! the middle, and the `ON`/`OFF` key on the right like an effect's switch. `id_prefix` keeps the egui ids distinct
//! between the sampler and FM faces (`sampler-lfo` / `fm-lfo`), so moving the row never renames a drag.

use std::sync::Arc;

use eframe::egui::Ui;

use acid_core::lfo::{Dest, RETRIGGER_OFF, Shape, retrigger_from_position, retrigger_position};
use acid_core::sampler::LFOS;

use crate::knobs::snap_to_detent;
use crate::lfo_control::LfoControl;
use crate::state::SharedState;

use super::{PanelState, boxed, layout, learn, panel, theme};

/// Draw both LFO boxes in the row beneath the tone dials, each with its outline, title, the shape/destination keys in
/// the left extras, the dials across the middle and the `ON`/`OFF` key on the right. They share that row with `ADSR`
/// (the row's first box).
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
    id_prefix: &'static str,
) {
    let rows = layout::knob_rows(l.knobs.area);
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);

    for lfo in 0..LFOS {
        let section = rows.lfo[lfo].area;
        let box_rects = boxed::rects(section);
        let title = format!("LFO{}", lfo + 1);
        boxed::outline(ui.painter(), section, s, p);
        boxed::heading(ui.painter(), box_rects.heading, &title, "", s, p);
        let setting = shared.lfo(lfo);
        let on = setting.on;
        for which in LfoControl::ALL {
            let cell = rows.lfo[lfo].cells[which.index()];
            // The discriminant is the stable id suffix: a visual reorder must not rename the control's egui id.
            let id = format!("{id_prefix}-{lfo}-{}", which as usize);
            let target = crate::midi::performance::PerformanceTarget::Lfo {
                device,
                lfo: lfo as u8,
                control: which,
            };
            if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                panel::learn_highlight(ui.painter(), cell, s, p, outline);
            }
            if which.is_dial() {
                match which {
                    LfoControl::Rate => {
                        let before = setting.rate;
                        let mut value = setting.rate;
                        let response = boxed::dial(
                            ui,
                            cell,
                            egui::Id::unique(id.as_str()),
                            which.label(),
                            &mut value,
                            s,
                            p,
                        );
                        learn::hover_value(&response, state, which.tip(), target, || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-{id_prefix}-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            let next = value.clamp(0.0, 1.0);
                            if (next - before).abs() > 1e-6 {
                                shared.set_lfo_rate(lfo, next);
                                state.dirty = true;
                            }
                        }
                    }
                    LfoControl::Depth => {
                        let before = setting.depth;
                        let mut value = setting.depth;
                        let response = boxed::dial(
                            ui,
                            cell,
                            egui::Id::unique(id.as_str()),
                            which.label(),
                            &mut value,
                            s,
                            p,
                        );
                        learn::hover_value(&response, state, which.tip(), target, || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-{id_prefix}-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            let next = value.clamp(0.0, 1.0);
                            if (next - before).abs() > 1e-6 {
                                shared.set_lfo_depth(lfo, next);
                                state.dirty = true;
                            }
                        }
                    }
                    LfoControl::Retrig => {
                        let current = retrigger_position(setting.retrigger);
                        let mut position = if state.lfo_retrig_dragging != Some(lfo) || learning {
                            current
                        } else {
                            state.lfo_retrig_knob[lfo]
                        };
                        let shown = retrigger_from_position(position);
                        let caption = if shown == RETRIGGER_OFF {
                            "RETRIG OFF".to_string()
                        } else {
                            format!("RETRIG {shown}")
                        };
                        let response = boxed::dial(
                            ui,
                            cell,
                            egui::Id::unique(id.as_str()),
                            &caption,
                            &mut position,
                            s,
                            p,
                        );
                        learn::hover_value(&response, state, which.tip(), target, || {
                            if shown == RETRIGGER_OFF {
                                "Free".to_string()
                            } else {
                                format!("{shown} steps")
                            }
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-{id_prefix}-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            state.lfo_retrig_knob[lfo] = position;
                            if response.dragged() {
                                state.lfo_retrig_dragging = Some(lfo);
                                let next = retrigger_from_position(position);
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else if state.lfo_retrig_dragging == Some(lfo) {
                                state.lfo_retrig_dragging = None;
                                let snapped = snap_to_detent(
                                    position,
                                    retrigger_from_position,
                                    retrigger_position,
                                );
                                let next = retrigger_from_position(snapped);
                                state.lfo_retrig_knob[lfo] = snapped;
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else if (position - current).abs() > 1e-6 {
                                // The wheel or double-click moved the dial without a drag: snap to its detent.
                                let snapped = snap_to_detent(
                                    position,
                                    retrigger_from_position,
                                    retrigger_position,
                                );
                                let next = retrigger_from_position(snapped);
                                state.lfo_retrig_knob[lfo] = snapped;
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else {
                                state.lfo_retrig_knob[lfo] = current;
                            }
                        }
                    }
                    LfoControl::Dest | LfoControl::Shape | LfoControl::On => continue,
                }
                continue;
            }
            // A key: what it is set to, and a click takes the next one in its catalogue.
            let (caption, lit) = match which {
                LfoControl::Dest => (
                    setting.dest.name(),
                    setting.dest.index() != Dest::ALL[0].index(),
                ),
                LfoControl::Shape => (
                    setting.shape.name(),
                    setting.shape.index() != Shape::ALL[0].index(),
                ),
                LfoControl::On => (if on { "ON" } else { "OFF" }, on),
                LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => continue,
            };
            let response = ui.interact(cell, ui.scope_id().with(id.as_str()), egui::Sense::click());
            boxed::paint_key(ui.painter(), cell, caption, lit, s, p);
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                if learning {
                    learn::pick(state, &performance, target);
                } else {
                    match which {
                        LfoControl::Dest => {
                            shared.set_lfo_dest(lfo, Dest::next_on(lfo, setting.dest));
                            state.dirty = true;
                        }
                        LfoControl::Shape => {
                            shared.set_lfo_shape(lfo, next(&Shape::ALL, setting.shape.index()));
                            state.dirty = true;
                        }
                        LfoControl::On => {
                            shared.set_lfo_on(lfo, !on);
                            state.dirty = true;
                        }
                        LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => {}
                    }
                }
            }
            learn::hover(&response, state, which.tip(), target);
        }
    }
}

/// The cell after `now` in a catalogue, wrapping: the shape key's rule, derived from the catalogue's length.
/// The destination key uses `Dest::next_on` instead because LFO 2 skips one entry.
fn next<T: Copy>(all: &[T], now: usize) -> T {
    all[(now + 1) % all.len()]
}
