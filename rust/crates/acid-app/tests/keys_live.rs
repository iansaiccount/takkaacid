//! The computer keyboard must reach the same gate a MIDI keyboard writes, so both play one voice.

mod common;
use common::*;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::strip::StripCell;
use eframe::egui::{self, Key};
use std::sync::Arc;

fn key_event(key: Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    }
}

/// Run `draw_panel` through the given frames.
fn frames(shared: &SharedState, panel: &mut PanelState, per_frame: Vec<Vec<egui::Event>>) {
    let ctx = egui::Context::default();
    for events in per_frame {
        run_frame(&ctx, screen(), panel, shared, events);
    }
}

#[test]
fn holding_a_key_opens_the_gate_and_releasing_it_closes_it() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    frames(
        &shared,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(
        shared.notes.last(),
        Some(33),
        "A should open the gate at the panel's 55 Hz anchor"
    );

    frames(&shared, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(
        shared.notes.is_empty(),
        "releasing every mapped key should close the gate"
    );
}

#[test]
fn a_note_a_controller_is_holding_survives_a_panel_frame() {
    // The computer keyboard and a MIDI controller share one note set, so the sweep that lets go of a key whose release the
    // window never saw must let go of *its own* keys only. It emptied the whole set, which meant a held MIDI note — the one
    // thing a sampler's chords are made of — lasted exactly one frame of the panel showing the device.
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    shared.notes.press(64); // the MIDI thread's write, with no key on the panel's keyboard
    frames(&shared, &mut panel, vec![vec![], vec![]]);
    assert_eq!(
        shared.notes.last(),
        Some(64),
        "a controller's note is not the computer keyboard's to release"
    );

    // And the panel's own key still lets go: a press no release follows must not wedge the voice.
    frames(&shared, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(shared.notes.last(), Some(33));
    frames(&shared, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert_eq!(
        shared.notes.last(),
        Some(64),
        "letting go of A leaves the controller's note sounding"
    );
}

#[test]
fn the_octave_keys_move_the_range_and_clamp() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    frames(
        &shared,
        &mut panel,
        vec![vec![], vec![key_event(Key::X, true)]],
    );
    assert_eq!(shared.octave.load(std::sync::atomic::Ordering::Relaxed), 1);

    // Hold X for many frames: the offset must stop at 2.
    let holds: Vec<Vec<egui::Event>> = (0..4).map(|_| vec![key_event(Key::X, true)]).collect();
    frames(&shared, &mut panel, holds);
    assert_eq!(shared.octave.load(std::sync::atomic::Ordering::Relaxed), 2);
}

#[test]
fn the_keyboard_plays_in_the_selected_octave() {
    let shared = SharedState::new();
    shared.octave.store(1, std::sync::atomic::Ordering::Relaxed);
    let mut panel = PanelState::default();
    frames(
        &shared,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(shared.notes.last(), Some(45), "A an octave up is 110 Hz");
}

/// A rack mirror of devices by kind: each cell's stable number is its position plus one, the first is selected and
/// carried into `draw_panel` as the shown device.
fn rack_of(kinds: &[DeviceKind]) -> (Vec<Arc<SharedState>>, PanelState) {
    let states: Vec<Arc<SharedState>> = kinds
        .iter()
        .map(|kind| SharedState::for_kind(*kind))
        .collect();
    let mut panel = PanelState::default();
    panel.strip.cells = kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| StripCell {
            name: format!("{} {}", kind.name(), index + 1),
            kind: *kind,
            number: index + 1,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    panel.strip.selected = 0;
    panel.states = states.iter().map(Arc::clone).collect();
    (states, panel)
}

/// Two acid devices in the rack mirror: cell one is selected and carried into `draw_panel` as the shown device, cell two
/// is the other machine.
fn two_devices() -> (Arc<SharedState>, Arc<SharedState>, PanelState) {
    let first = SharedState::new();
    let second = SharedState::new();
    let mut panel = PanelState::default();
    panel.strip.cells = vec![
        StripCell {
            name: "ACID 1".to_string(),
            kind: acid_app::device::DeviceKind::Acid,
            number: 1,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
        StripCell {
            name: "ACID 2".to_string(),
            kind: acid_app::device::DeviceKind::Acid,
            number: 2,
            scheme: Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
    ];
    panel.strip.selected = 0;
    panel.states = vec![Arc::clone(&first), Arc::clone(&second)];
    (first, second, panel)
}

#[test]
fn the_keyboard_lock_plays_its_device_while_another_is_selected() {
    let (first, second, mut panel) = two_devices();
    panel.performance.set_keyboard_locks(vec![2]);
    frames(&first, &mut panel, vec![vec![]]);

    frames(&first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(
        second.notes.last(),
        Some(33),
        "A plays the keyboard-locked device at the panel's 55 Hz anchor"
    );
    assert!(
        first.notes.is_empty(),
        "the selected device hears nothing while another is locked"
    );

    frames(&first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(
        second.notes.is_empty(),
        "releasing the key closes the locked device's gate"
    );
}

#[test]
fn a_locked_note_key_does_not_write_the_selected_devices_step() {
    let (first, second, mut panel) = two_devices();
    panel.performance.set_keyboard_locks(vec![2]);
    let before = first.pattern().steps;
    let second_before = second.pattern().steps;
    frames(&first, &mut panel, vec![vec![]]);
    // The first frame loads this device's editor slot, which starts step mode off; set it on a settled frame.
    panel.step_mode = true;

    frames(&first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(
        first.pattern().steps,
        before,
        "a key pressed while another device is keyboard-locked leaves the selected pattern alone"
    );
    assert_eq!(panel.selected, 0, "and the selected border does not walk");
    assert_eq!(
        second.notes.last(),
        Some(33),
        "the locked device auditions the note instead"
    );

    frames(&first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert_eq!(
        panel.selected, 0,
        "the release does not walk the selected border either"
    );
    assert_eq!(
        second.pattern().steps,
        second_before,
        "the locked device only auditions while it is off the panel"
    );
}

#[test]
fn changing_the_keyboard_lock_while_a_key_is_held_releases_the_old_device() {
    let (first, second, mut panel) = two_devices();
    panel.performance.set_keyboard_locks(vec![2]);
    frames(
        &first,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(second.notes.last(), Some(33));

    // Move the lock to the selected device while A is still down: the note belongs to the device that was pressed, so it
    // lets go before the target moves.
    panel.performance.set_keyboard_locks(vec![1]);
    frames(&first, &mut panel, vec![vec![]]);
    assert!(second.notes.is_empty(), "the old device let go of the note");
    assert!(
        first.notes.is_empty(),
        "and the new target did not take a stuck note"
    );

    // The window's release for A then lands on a key that has already been let go.
    frames(&first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(first.notes.is_empty());
    assert!(second.notes.is_empty());
}

#[test]
fn changing_the_selection_while_a_key_is_held_releases_the_old_device() {
    let (first, second, mut panel) = two_devices();
    frames(
        &first,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(first.notes.last(), Some(33));

    // Select the other device while A is still down: the note lets go on the device that was pressed, and the outgoing
    // editor does not keep the key recorded as down.
    panel.strip.selected = 1;
    frames(&second, &mut panel, vec![vec![]]);
    assert!(
        first.notes.is_empty(),
        "the previously selected device let go of the note"
    );
    assert!(
        second.notes.is_empty(),
        "and the newly selected one did not take a stuck note"
    );
    assert!(
        panel
            .edit_slots
            .get(&1)
            .is_some_and(|slot| slot.placed.is_empty()),
        "the outgoing editor forgot the held key"
    );

    frames(&second, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(first.notes.is_empty());
    assert!(second.notes.is_empty());
}

#[test]
fn a_keyboard_lock_chain_plays_every_locked_pitched_device() {
    let (states, mut panel) = rack_of(&[
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Drums,
    ]);
    let (first, second, third, drums) = (&states[0], &states[1], &states[2], &states[3]);
    panel.performance.set_keyboard_locks(vec![2, 3, 4]);
    frames(first, &mut panel, vec![vec![]]);

    frames(first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(
        second.notes.last(),
        Some(33),
        "the first locked acid plays A"
    );
    assert_eq!(
        third.notes.last(),
        Some(33),
        "the second locked acid plays A too"
    );
    assert!(
        first.notes.is_empty(),
        "the selected device is not in the chain"
    );
    assert!(
        drums.notes.is_empty(),
        "a locked drum machine ignores the note keys"
    );
    assert!(
        drums.record_events.is_empty(),
        "the drum target records nothing either"
    );
    for (name, state) in [("second", second), ("third", third)] {
        let event = state
            .record_events
            .pop()
            .unwrap_or_else(|| panic!("the {name} locked acid recorded the press"));
        assert_eq!(
            (event.note, event.on),
            (33, true),
            "the {name} locked acid recorded the note-on"
        );
    }

    frames(first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(second.notes.is_empty(), "the first locked acid releases A");
    assert!(third.notes.is_empty(), "the second locked acid releases A");
    assert!(drums.notes.is_empty());
}

#[test]
fn a_chain_containing_the_selected_device_auditions_without_editing_its_face() {
    let (states, mut panel) = rack_of(&[DeviceKind::Acid, DeviceKind::Acid]);
    let (first, second) = (&states[0], &states[1]);
    panel.performance.set_keyboard_locks(vec![1, 2]);
    let before = first.pattern().steps;
    let second_before = second.pattern().steps;
    frames(first, &mut panel, vec![vec![]]);
    // The first frame loads this device's editor slot, which starts step mode off; set it on a settled frame.
    panel.step_mode = true;

    frames(first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(
        first.pattern().steps,
        before,
        "the chain auditions instead of writing the selected step"
    );
    assert_eq!(
        second.pattern().steps,
        second_before,
        "nor does it write the other chain member's step"
    );
    assert_eq!(panel.selected, 0, "the selected border does not walk");
    assert_eq!(
        first.notes.last(),
        Some(33),
        "the selected device auditions A"
    );
    assert_eq!(
        second.notes.last(),
        Some(33),
        "and so does the other chain member"
    );

    frames(first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(first.notes.is_empty(), "the selected device releases A");
    assert!(second.notes.is_empty(), "the other chain member releases A");
    assert_eq!(
        panel.selected, 0,
        "the release does not walk the selected border either"
    );
}

#[test]
fn changing_the_keyboard_chain_while_a_key_is_held_releases_every_old_device() {
    let (states, mut panel) = rack_of(&[DeviceKind::Acid, DeviceKind::Acid, DeviceKind::Acid]);
    let (first, second, third) = (&states[0], &states[1], &states[2]);
    panel.performance.set_keyboard_locks(vec![2, 3]);
    frames(
        first,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(second.notes.last(), Some(33));
    assert_eq!(third.notes.last(), Some(33));

    panel.performance.set_keyboard_locks(vec![1]);
    frames(first, &mut panel, vec![vec![]]);
    assert!(
        second.notes.is_empty(),
        "the first old chain member let go of the note"
    );
    assert!(
        third.notes.is_empty(),
        "the second old chain member let go too"
    );
    assert!(
        first.notes.is_empty(),
        "and the new target did not take a stuck note"
    );

    frames(first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert!(first.notes.is_empty());
    assert!(second.notes.is_empty());
    assert!(third.notes.is_empty());
}

#[test]
fn losing_window_focus_releases_every_key_held_on_a_chain() {
    let ctx = egui::Context::default();
    let (states, mut panel) = rack_of(&[DeviceKind::Acid, DeviceKind::Acid, DeviceKind::Acid]);
    let (first, second, third) = (&states[0], &states[1], &states[2]);
    panel.performance.set_keyboard_locks(vec![2, 3]);
    run_on(&ctx, &mut panel, first, vec![]);
    run_on(&ctx, &mut panel, first, vec![key_event(Key::A, true)]);
    assert_eq!(second.notes.last(), Some(33));
    assert_eq!(third.notes.last(), Some(33));

    run_unfocused(&ctx, &mut panel, first, vec![]);
    assert!(
        second.notes.is_empty(),
        "the first chain member lets go of the note on lost focus"
    );
    assert!(
        third.notes.is_empty(),
        "the second chain member lets go of the note on lost focus"
    );
    assert!(
        panel.held_keys.is_empty(),
        "the panel forgets every held key"
    );
}

#[test]
fn changing_the_keyboard_chain_to_drums_only_releases_every_old_device() {
    let (states, mut panel) = rack_of(&[
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Drums,
    ]);
    let (first, second, third, drums) = (&states[0], &states[1], &states[2], &states[3]);
    panel.performance.set_keyboard_locks(vec![2, 3]);
    frames(first, &mut panel, vec![vec![]]);
    frames(first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert_eq!(second.notes.last(), Some(33));
    assert_eq!(third.notes.last(), Some(33));

    // The chain now holds only the drum machine: its audience is empty, so the old pitched targets let go.
    panel.performance.set_keyboard_locks(vec![4]);
    frames(first, &mut panel, vec![vec![]]);
    assert!(
        second.notes.is_empty(),
        "the first old chain member let go of the note"
    );
    assert!(
        third.notes.is_empty(),
        "the second old chain member let go too"
    );
    assert!(drums.notes.is_empty(), "the drum target took no note");
    assert!(panel.held_keys.is_empty(), "nothing is still held");
}

#[test]
fn a_drum_face_with_no_answering_chain_releases_every_held_key() {
    let ctx = egui::Context::default();
    let (states, mut panel) = rack_of(&[DeviceKind::Acid, DeviceKind::Acid, DeviceKind::Drums]);
    let (first, second, drums) = (&states[0], &states[1], &states[2]);
    panel.performance.set_keyboard_locks(vec![2]);
    run_on(&ctx, &mut panel, first, vec![]);
    run_on(&ctx, &mut panel, first, vec![key_event(Key::A, true)]);
    assert_eq!(second.notes.last(), Some(33));

    // Select the drum machine and leave the chain on it alone: the drum face answers no keys and no chain member
    // answers them either, so the note held on the old chain member is released.
    panel.strip.selected = 2;
    panel.performance.set_keyboard_locks(vec![3]);
    run_on(&ctx, &mut panel, drums, vec![]);
    assert!(
        second.notes.is_empty(),
        "the old chain member let go of its note"
    );
    assert!(drums.notes.is_empty(), "the drum face took no note");
    assert!(
        panel.held_keys.is_empty(),
        "the drum face forgot every held key"
    );
}

#[test]
fn a_chain_of_only_the_selected_device_keeps_step_editing() {
    let (states, mut panel) = rack_of(&[DeviceKind::Acid, DeviceKind::Acid]);
    let (first, second) = (&states[0], &states[1]);
    panel.performance.set_keyboard_locks(vec![1]);
    let before = first.pattern().steps;
    let second_before = second.pattern().steps;
    frames(first, &mut panel, vec![vec![]]);
    // The first frame loads this device's editor slot, which starts step mode off; set it on a settled frame.
    panel.step_mode = true;

    frames(first, &mut panel, vec![vec![key_event(Key::A, true)]]);
    assert!(
        first.notes.is_empty(),
        "step editing writes the step instead of sounding"
    );
    assert_ne!(
        first.pattern().steps,
        before,
        "the selected step was written"
    );
    assert_eq!(
        panel.selected, 0,
        "the selected border waits for the release"
    );

    frames(first, &mut panel, vec![vec![key_event(Key::A, false)]]);
    assert_eq!(panel.selected, 1, "the release walks the selected border");
    assert_eq!(
        second.pattern().steps,
        second_before,
        "the other device is not in the chain"
    );
    assert!(second.notes.is_empty());
}

#[test]
fn a_chain_octave_key_moves_every_target() {
    use std::sync::atomic::Ordering;
    let (states, mut panel) = rack_of(&[
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Acid,
        DeviceKind::Drums,
    ]);
    let (first, second, third, drums) = (&states[0], &states[1], &states[2], &states[3]);
    second.octave.store(1, Ordering::Relaxed);
    panel.performance.set_keyboard_locks(vec![2, 3, 4]);
    frames(first, &mut panel, vec![vec![]]);

    frames(first, &mut panel, vec![vec![key_event(Key::X, true)]]);
    assert_eq!(
        first.octave.load(Ordering::Relaxed),
        0,
        "the selected device is not in the chain"
    );
    assert_eq!(
        second.octave.load(Ordering::Relaxed),
        2,
        "the first locked acid's octave moved up from its own"
    );
    assert_eq!(
        third.octave.load(Ordering::Relaxed),
        1,
        "and the second locked acid's octave moved up from its own"
    );
    assert_eq!(
        drums.octave.load(Ordering::Relaxed),
        0,
        "a drum target ignores the octave key"
    );
}

/// A card over the face is modal: a key that would write a step behind it is a note instead, and a MIDI note waiting to be
/// placed is drained without landing. The class the second review found one instance of, closed for all three writers.
#[test]
fn a_card_up_stops_a_key_and_a_midi_note_from_writing_a_step() {
    use acid_app::ui::banks::Banks;

    let shared = SharedState::new();
    let mut panel = PanelState {
        step_mode: true,
        songs: acid_app::ui::SongState {
            card: Some(Banks::default()),
            ..acid_app::ui::SongState::default()
        },
        ..PanelState::default()
    };
    let before = shared.pattern().steps;

    // Step mode would write this key into the selected step; behind a card it plays instead.
    frames(
        &shared,
        &mut panel,
        vec![vec![], vec![key_event(Key::A, true)]],
    );
    assert_eq!(
        shared.pattern().steps,
        before,
        "a key behind a card writes no step"
    );
    assert!(
        !shared.notes.is_empty(),
        "it is an audition instead: the gate is what a card does not hide"
    );
    assert!(!panel.dirty, "and the session is not marked unsaved by it");

    frames(&shared, &mut panel, vec![vec![key_event(Key::A, false)]]);

    // The same for a note that arrived from MIDI while the card was up: drained, not placed.
    assert!(shared.waiting.push(45, 100), "a note is waiting");
    frames(&shared, &mut panel, vec![vec![]]);
    assert_eq!(
        shared.pattern().steps,
        before,
        "a MIDI note behind a card writes no step either"
    );
    assert!(
        shared.waiting.is_empty(),
        "the note was drained, not left waiting to land when the card closes"
    );
}
