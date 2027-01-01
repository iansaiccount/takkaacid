//! The top band's `KEY` picker: the song key its arrows set, the well it shows, and its place among the band's controls.
//!
//! The picker lives in the top band, is drawn by `tape::draw`, and is deliberately not a learn target: a learn session
//! ignores it so a click meant to teach a controller cannot change the song's key.

use acid_app::song_key::SongKey;
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::{PanelState, learn, panel};
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect};

mod common;
use common::*;
// The top band's own window: the deck and the picker are drawn at the design size.
use common::design_screen as screen;

/// One frame at this file's window.
fn run(ctx: &Context, panel: &mut PanelState, shared: &SharedState, events: Vec<Event>) {
    run_in(ctx, screen(), panel, shared, events);
}

/// A primary click at `at`, over three frames at this file's window.
fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

/// The picker's three cells: the down arrow, the well and the up arrow.
fn key_cells() -> [Rect; panel::KEY_STEPPER_CELLS] {
    panel::key_stepper_cells(layout(screen()).top)
}

/// The text a frame paints inside the key well, so a stray `OFF` elsewhere on the face cannot stand in for the well.
fn painted_in_well(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
    let well = panel::key_display_rect(layout(screen()).top);
    let out = run_frame(ctx, screen(), panel, shared, vec![]);
    painted_text_rects(&out)
        .into_iter()
        .filter(|(rect, _)| well.intersects(*rect))
        .map(|(_, text)| text)
        .collect()
}

/// The up arrow walks OFF, then the twenty-four keys in `SongKey::ALL` order; the down arrow walks back, and neither end
/// wraps.
#[test]
fn the_key_picker_steps_through_the_song_keys() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let [down, _well, up] = key_cells();

    run(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(shared.song_key(), None, "a fresh song is key OFF");
    assert!(!panel.dirty);

    click(&ctx, &mut panel, &shared, up.center());
    assert_eq!(
        shared.song_key(),
        Some(SongKey::ALL[0]),
        "one press of up leaves OFF for C MAJ"
    );
    assert!(panel.dirty, "choosing a key is an unsaved edit");
    assert_eq!(
        panel.transport_request, None,
        "the key picker is not a transport key"
    );

    for (index, expected) in SongKey::ALL.iter().enumerate().skip(1) {
        click(&ctx, &mut panel, &shared, up.center());
        assert_eq!(
            shared.song_key(),
            Some(*expected),
            "up step {} lands on {}",
            index + 1,
            expected.label()
        );
    }
    // B MIN is the last key: one more press must not leave it.
    click(&ctx, &mut panel, &shared, up.center());
    assert_eq!(
        shared.song_key(),
        Some(SongKey::ALL[SongKey::ALL.len() - 1]),
        "up from B MIN stays B MIN"
    );

    // And back down: B MIN down to B MAJ, on down to C MAJ, then one more step to OFF, then down from OFF stays OFF.
    for expected in SongKey::ALL[..SongKey::ALL.len() - 1].iter().rev() {
        click(&ctx, &mut panel, &shared, down.center());
        assert_eq!(
            shared.song_key(),
            Some(*expected),
            "down lands on {}",
            expected.label()
        );
    }
    click(&ctx, &mut panel, &shared, down.center());
    assert_eq!(shared.song_key(), None, "down from C MAJ is OFF");
    click(&ctx, &mut panel, &shared, down.center());
    assert_eq!(shared.song_key(), None, "down from OFF stays OFF");
}

/// The well shows `OFF` until a key is chosen and then the key's `ROOT MODE` label, with the `KEY` caption beside it.
#[test]
fn the_key_well_paints_the_off_value_then_the_chosen_key() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let [_down, _well, up] = key_cells();

    let off = painted_in_well(&ctx, &mut panel, &shared);
    assert!(
        off.iter().any(|text| text == "OFF"),
        "the well shows OFF while no key is chosen: {off:?}"
    );
    assert!(
        off.iter().any(|text| text == "KEY"),
        "the well carries the KEY caption: {off:?}"
    );

    click(&ctx, &mut panel, &shared, up.center());
    let chosen = painted_in_well(&ctx, &mut panel, &shared);
    assert!(
        chosen.iter().any(|text| text == "C MAJ"),
        "the well shows the chosen key as ROOT MODE: {chosen:?}"
    );
    assert!(
        !chosen.iter().any(|text| text == "OFF"),
        "OFF is gone once a key is chosen: {chosen:?}"
    );
    assert!(
        chosen.iter().any(|text| text == "KEY"),
        "the KEY caption stays: {chosen:?}"
    );
}

/// The well and both arrows carry the same hover tip, the catalogue's `SONG KEY` words, on the real frame.
#[test]
fn the_key_picker_shows_the_song_key_tip_on_hover() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let [down, well, up] = key_cells();

    for at in [well.center(), up.center(), down.center()] {
        let mut panel = PanelState::default();
        let said = hover(&ctx, &mut panel, &shared, screen(), at);
        assert!(
            said.iter().any(|line| line.contains("SONG KEY")),
            "the picker at {at:?} shows its tip: {said:?}"
        );
    }
}

/// The picker is a hover tip and a click, never a learn target: a learn in its choosing step ignores the click, picking
/// nothing and leaving the key where it was.
#[test]
fn the_key_picker_is_not_a_learn_target() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        learn: learn::Step::Choosing,
        ..PanelState::default()
    };
    let bindings_before = panel.performance.layers().binding_count();
    let [down, well, up] = key_cells();

    for at in [up.center(), down.center(), well.center()] {
        click(&ctx, &mut panel, &shared, at);
        assert_eq!(
            shared.song_key(),
            None,
            "a learn session must not change the song key at {at:?}"
        );
        assert_eq!(
            panel.learn,
            learn::Step::Choosing,
            "nothing on the picker is picked at {at:?}"
        );
    }
    assert_eq!(
        panel.performance.layers().binding_count(),
        bindings_before,
        "a learn session adds no binding from the picker"
    );
    assert_eq!(panel.transport_request, None);
}
