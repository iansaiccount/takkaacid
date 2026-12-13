//! The computer keyboard must reach the same gate a MIDI keyboard writes, so both play one voice.

mod common;
use common::*;

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use eframe::egui::{self, Key};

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
