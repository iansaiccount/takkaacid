use crate::device::DeviceKind;
use crate::state::SharedState;
use eframe::egui;

use super::PanelState;
use super::{clear, edit, layout, step_key, theme};
use crate::amp_env::AmpEnvControl;
use crate::knobs::{Kind, Knob};
use acid_core::pattern::Step;
use acid_core::sequencer::sounding_step;

/// The computer keyboard, on the face that shows it.
///
/// The keys are answered when this face answers them or a keyboard-lock chain contains a machine that does: a drum face
/// leaves them to the shortcuts unless a locked pitched device plays from the chain, and a chain of drums alone releases
/// what was held. Which target hears which key is `play_computer_keys`' business.
pub fn computer_keys(
    ui: &egui::Ui,
    state: &mut PanelState,
    shared: &SharedState,
    kind: DeviceKind,
) {
    // The keyboard lock chain can point at machines other than the one on the panel, and the keys are answered when the
    // selected face answers or any locked chain member does: a locked acid plays while a drum face is selected, and a
    // chain of drums alone answers nothing. How the keys split across a chain is `play_computer_keys`' own business.
    let chain_answers = match &super::keyboard_route(state) {
        super::KeyboardRoute::Selected => false,
        super::KeyboardRoute::Chain(targets) => targets
            .iter()
            .any(|target| super::kind_answers_keys(target.kind)),
    };
    if super::kind_answers_keys(kind) || chain_answers {
        super::play_computer_keys(shared, ui, state);
    } else {
        super::release_computer_keys(shared, state);
    }
}

/// What one automatable face control shows this frame and whether the hand may edit it.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AutoHand {
    pub value: f32,
    pub automated: bool,
    pub editable: bool,
}

/// Decide what `target` shows this frame and whether the hand may turn it.
///
/// An automated control shows the lane's value and refuses the hand unless a recording pass captures it; during a
/// takeover it follows the manual base while [`PanelState::automation_touch`] holds it.
pub fn hand_begin(
    state: &mut PanelState,
    target: crate::automation::AutomationTarget,
    base: f32,
    learning: bool,
) -> AutoHand {
    let override_value = state.automation.value_for(target);
    let automated = override_value.is_some();
    let can_take = crate::automation::can_take_over(&state.record, target);
    if (!automated || !can_take) && state.automation_touch == Some(target) {
        state.automation_touch = None;
    }
    let touching = state.automation_touch == Some(target);
    let value = match override_value {
        Some(override_value) if !touching => override_value,
        _ => base,
    };
    AutoHand {
        value,
        automated,
        editable: !learning && (!automated || can_take),
    }
}

/// After the widget moved `moved`: returns `Some(base)` when the caller should publish it.
///
/// A takeover control latches [`PanelState::automation_touch`] when it moves and releases it when the pointer is no
/// longer held, so the face returns to the lane on the next frame.
pub fn hand_finish(
    state: &mut PanelState,
    target: crate::automation::AutomationTarget,
    hand: &AutoHand,
    response: &egui::Response,
    moved: f32,
) -> Option<f32> {
    if !hand.editable {
        if state.automation_touch == Some(target) {
            state.automation_touch = None;
        }
        return None;
    }
    if !hand.automated {
        return Some(moved);
    }
    let changed = moved != hand.value;
    let touching = state.automation_touch == Some(target);
    if changed {
        state.automation_touch = Some(target);
    }
    let held = response.ctx.input(|i| i.pointer.primary_down());
    if (response.drag_stopped() || !held) && state.automation_touch == Some(target) {
        state.automation_touch = None;
    }
    (changed || touching).then_some(moved)
}

/// A 1-design-px accent ring around a knob face that the song is driving.
pub fn paint_automated(painter: &egui::Painter, face: egui::Rect, s: f32, p: &theme::Palette) {
    painter.circle_stroke(
        face.center(),
        face.width() * 0.5 + 2.0 * s,
        egui::Stroke::new(1.0 * s, p.led_accent),
    );
}

/// A 1-design-px accent outline around a rectangular control that the song is driving.
pub fn paint_automated_rect(painter: &egui::Painter, rect: egui::Rect, s: f32, p: &theme::Palette) {
    painter.rect_stroke(
        super::panel::learn_highlight_bounds(rect, s),
        6.0 * s,
        egui::Stroke::new(1.0 * s, p.led_accent),
        egui::StrokeKind::Outside,
    );
}

/// The seven dials, read back from their own atomics — on the face that shows them.
///
/// A drum face fills the same seven slots from the selected voice's kit fields inside `drum_panel`, so the 303 read must not run
/// there: it would overwrite them with the 303's atomics. Written out, so a third machine says where its seven slots come from.
pub fn read_knobs(state: &mut PanelState, shared: &SharedState, kind: DeviceKind) {
    match kind {
        // A sampler's six tone knobs *are* these six atomics — the tone stage is the 303's — so its face reads the same
        // mirror and draws its own captions over it. Only the drum machine keeps its seven in the kit instead.
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Texzy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            for knob in Knob::ALL {
                if knob.kind() == Kind::Dial {
                    state.knobs[knob.index()] = knob.read(shared);
                }
            }
        }
        // The Junior's dials are its own catalogue, not the 303's six — they drive the playing `JuniorPatch`, so they read
        // into their own slots and leave `state.knobs` alone.
        DeviceKind::Junior => {
            for knob in crate::junior_knobs::JuniorKnob::ALL {
                state.junior_knobs[knob.index()] = knob.read(shared);
            }
        }
        // The CEAZY dials are its own catalogue, not the 303's six — they drive the playing `CeazyPatch`, so they read into
        // their own slots and leave `state.knobs` alone.
        DeviceKind::Ceazy => {
            for knob in crate::ceazy_knobs::CeazyKnob::ALL {
                state.ceazy_knobs[knob.index()] = knob.read(shared);
            }
        }
        // The CORGY dials are its own catalogue, not the 303's six — they drive the playing `CorgyPatch`, so they read
        // into their own slots and leave `state.knobs` alone.
        DeviceKind::Corgy => {
            for knob in crate::corgy_knobs::CorgyKnob::ALL {
                state.corgy_knobs[knob.index()] = knob.read(shared);
            }
        }
        DeviceKind::Drums => {}
    }
    match kind {
        DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            for control in AmpEnvControl::ALL {
                state.amp_env[control.index()] = control.read(shared);
            }
        }
        DeviceKind::Acid | DeviceKind::Drums => {}
    }
}

/// The 303's step row: one key per step, and the gestures that write to it.
///
/// The face is the panel's, not the frame's: which machine is showing is a question `draw_panel` no longer answers with a
/// comparison, and a third machine has to say here what its editor is.
pub fn step_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    shared: &SharedState,
    l: &super::layout::PanelLayout,
    s: f32,
    p: &super::theme::Palette,
    kind: DeviceKind,
) {
    let learning = super::learn::active(state.learn);
    if learning {
        state.drag = None;
    }
    match kind {
        // A sampler plays the same `Pattern` a 303 does, so its editor is this row — the same keys, the same border, the
        // same clipboard and the same grid. Task 7 draws its own face above it; nothing about the row changes.
        crate::device::DeviceKind::Acid | crate::device::DeviceKind::Sampler => {
            let keys = layout::step_cells(l.steps, state.pattern.len());
            // The LED is on the step that **sounds**, not the step the clock is on: under `REVERSE` the line reads the bar from
            // its other end, so the light walks back along the keys with the notes it is sounding. The direction is the one the
            // audio thread published, not the one the key asked for — a running line takes a request at the bar line, and a light
            // on the request would turn a bar ahead of the sound.
            let sounding = sounding_step(
                state.position,
                shared.is_reverse_active(),
                state.pattern.len(),
            );
            // The row is the bar: one key per step of the pattern's own grid, so twelve keys at `1/8T` and thirty-two at
            // `1/32`. Every index below is the step's own — the old `% 16` folded a longer bar back onto sixteen keys.
            let len = state.pattern.len();
            for (i, cell) in keys.iter().enumerate() {
                let step = state.pattern.steps[i];
                let view = step_key::step_view(
                    &step,
                    i,
                    state.pattern.grid,
                    sounding,
                    state.playing,
                    i == state.selected,
                    state.drag.is_some_and(|drag| drag.index == i),
                    // A slide only glides into a step that sounds, so the keycap needs to know about the next one.
                    state.pattern.steps[(i + 1) % len].on,
                );
                let response = step_key::step_key(ui, i, &step, &view, *cell, p);
                let (shift, alt, ctrl) =
                    ui.input(|i| (i.modifiers.shift, i.modifiers.alt, i.modifiers.ctrl));
                // Every click moves the selection, editing or not: the outline must always say where the keyboard
                // and the next gesture will land.
                if response.clicked() || response.drag_started() {
                    state.selected = i;
                }
                let gesture = edit::gesture_from_input(
                    response.clicked(),
                    shift,
                    alt,
                    ctrl,
                    response.double_clicked(),
                );
                if !learning
                    && let Some(gesture) = gesture
                    && gesture != edit::StepGesture::Select
                {
                    let edited =
                        edit::apply_gesture(step, gesture, state.last_pitch, state.last_octave);
                    if edited.on {
                        state.last_pitch = edited.pitch;
                        state.last_octave = edited.octave_offset;
                    }
                    shared.set_step(i, edited);
                    state.pattern = shared.pattern();
                    state.dirty = true;
                    // An edit makes a pending CLEAR stale: it was armed against a pattern that no longer exists.
                    clear::disarm(state);
                }

                // Drag changes pitch, or — on a lit sampler step — length when the drag locks horizontally. The
                // displacement is measured from where the press started, so reversing the drag returns to the original
                // note instead of walking further away. Dragging a rest brings it in at the dragged pitch: with
                // ctrl+click being the only other way to make a note, this is how a fresh note gets its pitch from the
                // mouse.
                if response.dragged() && !learning {
                    let mut drag = match state.drag {
                        Some(drag) if drag.index == i => drag,
                        _ => edit::StepDrag {
                            index: i,
                            pitch: step.pitch,
                            octave: step.octave_offset,
                            start_length: step.length,
                            moved: 0.0,
                            axis: None,
                        },
                    };
                    let (total_dx, total_dy) = ui.input(|input| {
                        match (
                            input.pointer.press_origin(),
                            input
                                .pointer
                                .interact_pos()
                                .or_else(|| input.pointer.hover_pos()),
                        ) {
                            (Some(origin), Some(pos)) => (pos.x - origin.x, pos.y - origin.y),
                            _ => (0.0, drag.moved + response.drag_delta().y),
                        }
                    });
                    let length_allowed = match kind {
                        DeviceKind::Sampler => step.on,
                        DeviceKind::Acid
                        | DeviceKind::Drums
                        | DeviceKind::PolySampler
                        | DeviceKind::Fm
                        | DeviceKind::Junior
                        | DeviceKind::Texzy
                        | DeviceKind::Ceazy
                        | DeviceKind::Corgy
                        | DeviceKind::RePlayer
                        | DeviceKind::Chopper => false,
                    };
                    if drag.axis.is_none() {
                        drag.axis = edit::drag_axis(total_dx, total_dy, length_allowed, 4.0 * s);
                    }
                    if let Some(axis) = drag.axis {
                        match axis {
                            edit::StepDragAxis::Pitch => {
                                drag.moved = total_dy;
                                let (pitch, octave) =
                                    edit::drag_pitch((drag.pitch, drag.octave), drag.moved, shift);
                                let dragged = Step {
                                    on: true,
                                    pitch,
                                    octave_offset: octave,
                                    ..step
                                };
                                state.last_pitch = pitch;
                                state.last_octave = octave;
                                shared.set_step(drag.index, dragged);
                                state.pattern = shared.pattern();
                                state.dirty = true;
                                clear::disarm(state);
                                ui.painter().text(
                                    cell.center(),
                                    egui::Align2::CENTER_CENTER,
                                    edit::pitch_name(pitch, octave),
                                    theme::legend(10.0 * s),
                                    p.silkscreen,
                                );
                            }
                            edit::StepDragAxis::Length => {
                                drag.moved = total_dx;
                                let length = edit::step_length_from_drag(
                                    drag.start_length,
                                    drag.moved,
                                    cell.width(),
                                    len - i,
                                );
                                let dragged = Step { length, ..step };
                                if dragged != step {
                                    shared.set_step(drag.index, dragged);
                                    state.pattern = shared.pattern();
                                    state.dirty = true;
                                    clear::disarm(state);
                                }
                            }
                        }
                    }
                    state.drag = Some(drag);
                } else if state.drag.is_some_and(|drag| drag.index == i) {
                    state.drag = None;
                }
            }
            // A lit sampler step longer than one cell wears a thin tail bar across the keys it covers, at the top of
            // the row so it cannot be mistaken for the slide strip under the keycap.
            let length_editable = match kind {
                DeviceKind::Sampler => true,
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => false,
            };
            if length_editable {
                for (i, cell) in keys.iter().enumerate() {
                    let step = state.pattern.steps[i];
                    if !step.on || step.length <= 1 {
                        continue;
                    }
                    let end = (i + usize::from(step.length)).min(len);
                    if end <= i + 1 {
                        continue;
                    }
                    let tail = egui::Rect::from_min_max(
                        egui::Pos2::new(cell.left(), cell.top() + 1.0 * s),
                        egui::Pos2::new(keys[end - 1].right(), cell.top() + 4.0 * s),
                    );
                    ui.painter().rect_filled(tail, 1.5 * s, p.led_on);
                }
            }
        }
        // The poly sampler's step band is the roll's read-only mini preview; clicking it opens the roll.
        crate::device::DeviceKind::PolySampler
        | crate::device::DeviceKind::Fm
        | crate::device::DeviceKind::Junior
        | crate::device::DeviceKind::Texzy
        | crate::device::DeviceKind::Ceazy
        | crate::device::DeviceKind::Corgy
        | crate::device::DeviceKind::RePlayer
        | crate::device::DeviceKind::Chopper => {
            super::roll::preview(state, shared, ui, layout::roll_preview_band(l), s, p);
        }
        crate::device::DeviceKind::Drums => {}
    }
}
