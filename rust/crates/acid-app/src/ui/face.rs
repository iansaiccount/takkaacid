use crate::device::DeviceKind;
use crate::state::SharedState;
use eframe::egui;

use super::PanelState;
use super::{clear, edit, layout, step_key, theme};
use crate::knobs::{Kind, Knob};
use acid_core::pattern::Step;
use acid_core::sequencer::sounding_step;

/// The computer keyboard, on the face that answers it.
///
/// A drum machine does not answer it at all: its notes are not the 303's pitches and the grid is its editor, so the keys are left
/// to the shortcuts. Written out, so a third machine says here whether it plays from the keyboard.
pub fn computer_keys(
    ui: &egui::Ui,
    state: &mut PanelState,
    shared: &SharedState,
    kind: DeviceKind,
) {
    match kind {
        // The sampler plays from the same keys a 303 does: its notes are pitches on a keyboard, which is the difference
        // between it and the drum machine, whose keys the grid already owns.
        DeviceKind::Acid | DeviceKind::Sampler | DeviceKind::PolySampler => {
            super::play_computer_keys(shared, ui, state);
        }
        DeviceKind::Drums => {}
    }
}

/// The seven dials, read back from their own atomics — on the face that shows them.
///
/// A drum face fills the same seven slots from the selected voice's kit fields inside `drum_panel`, so the 303 read must not run
/// there: it would overwrite them with the 303's atomics. Written out, so a third machine says where its seven slots come from.
pub fn read_knobs(state: &mut PanelState, shared: &SharedState, kind: DeviceKind) {
    match kind {
        // A sampler's six tone knobs *are* these six atomics — the tone stage is the 303's — so its face reads the same
        // mirror and draws its own captions over it. Only the drum machine keeps its seven in the kit instead.
        DeviceKind::Acid | DeviceKind::Sampler | DeviceKind::PolySampler => {
            for knob in Knob::ALL {
                if knob.kind() == Kind::Dial {
                    state.knobs[knob.index()] = knob.read(shared);
                }
            }
        }
        DeviceKind::Drums => {}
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
                    state.drag.is_some_and(|(dragged, ..)| dragged == i),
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
                if let Some(gesture) = gesture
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

                // Drag changes the pitch. The movement is accumulated from where the press started, so reversing
                // the drag returns to the original note instead of walking further away. Dragging a rest brings it in
                // at the dragged pitch: with ctrl+click being the only other way to make a note, this is how a fresh
                // note gets its pitch from the mouse.
                if response.dragged() {
                    let (index, start_pitch, start_octave, moved) = match state.drag {
                        Some((dragged, pitch, octave, moved)) if dragged == i => {
                            (dragged, pitch, octave, moved)
                        }
                        _ => (i, step.pitch, step.octave_offset, 0.0),
                    };
                    let moved = moved + response.drag_delta().y;
                    state.drag = Some((index, start_pitch, start_octave, moved));
                    let (pitch, octave) =
                        edit::drag_pitch((start_pitch, start_octave), moved, shift);
                    let dragged = Step {
                        on: true,
                        pitch,
                        octave_offset: octave,
                        ..step
                    };
                    state.last_pitch = pitch;
                    state.last_octave = octave;
                    shared.set_step(index, dragged);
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
                } else {
                    state.drag = None;
                }
            }
        }
        // The poly sampler's step band is the roll's read-only mini preview; clicking it opens the roll.
        crate::device::DeviceKind::PolySampler => {
            super::roll::preview(state, shared, ui, l.steps, s, p);
        }
        crate::device::DeviceKind::Drums => {}
    }
}
