//! The SAVE key: a click raises a request for `main`, which owns writing the file, and the top strip says
//! whether anything is unsaved.

use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::{PanelState, dispatch};
use acid_app::ui::{bottom_row, pattern_box};
use acid_core::bank::PatternBank;
use eframe::egui::{Context, Pos2, Rect, vec2};

mod common;
use common::*;

/// SAVE's key comes from the switches catalogue, so this test does not care how many cells the row has or where the key sits
/// in it.
fn save_centre() -> Pos2 {
    bottom_row::cell(layout(screen()).actions, bottom_row::Action::Save).center()
}

/// The PATTERN box's `PASTE` spare key.
fn paste_centre() -> Pos2 {
    pattern_box::layout(&layout(screen()), acid_app::device::DeviceKind::Acid)
        .paste
        .center()
}

#[test]
fn clicking_save_asks_for_a_write_and_leaves_the_dirty_flag_to_main() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        dirty: true,
        ..PanelState::default()
    };

    click(&ctx, &mut panel, &shared, save_centre());

    assert!(panel.save_requested, "the key must ask for a write");
    assert!(
        panel.dirty,
        "the panel cannot know the write worked, so it leaves `dirty` to main"
    );
}

#[test]
fn a_click_elsewhere_does_not_ask_for_a_write() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();

    // The middle of the panel, nowhere near the switches row.
    click(&ctx, &mut panel, &shared, Pos2::new(500.0, 250.0));

    assert!(!panel.save_requested);
}

/// `main` owns the write; the panel owns what its outcome means for the panel. A failed write used to go to `eprintln!`,
/// where a GUI player never sees it, and the session has to stay dirty or SAVE has nothing left to ask for.
#[test]
fn a_write_that_fails_says_so_and_leaves_the_session_dirty() {
    let mut panel = PanelState {
        dirty: true,
        ..PanelState::default()
    };

    panel.write_finished(Err("the disk is full".to_string()), true);
    assert_eq!(
        panel.notice_now(std::time::Instant::now()),
        Some("could not save: the disk is full")
    );
    assert!(panel.dirty, "a failed save is the player's to press again");

    panel.write_finished(Ok(()), true);
    assert!(!panel.dirty, "a session whose file and kit wrote is clean");

    panel.dirty = true;
    panel.write_finished(Ok(()), false);
    assert!(panel.dirty, "a kit that did not write still needs SAVE");

    // A session that already matched its file stays clean when a write fails: the disk still holds the last good copy, so
    // the name is not amber for a failure that changed nothing. The notice above is what tells the player it happened.
    panel.dirty = false;
    panel.write_finished(Err("the disk is full".to_string()), true);
    assert!(
        !panel.dirty,
        "a failed write does not unsave a session that was already saved"
    );
}

#[test]
fn the_name_sits_inside_the_top_strip_and_clear_of_the_help_dot() {
    // Cheap guard for the layout: a word painted outside its band would be invisible or overlap the `?`.
    let top = layout(screen()).top;
    let rect = acid_app::ui::panel::song_label_rect(top, acid_app::ui::layout::scale(screen()));
    assert!(top.contains_rect(rect));
    let help_dot = egui_help_dot(top);
    assert!(
        !rect.intersects(help_dot),
        "the session name must not sit under the ? that opens the card"
    );
}

/// The `?` sits `10 px` in from the wordmark's right edge, 18 px across — the same geometry `draw_panel` uses.
fn egui_help_dot(top: Rect) -> Rect {
    let brand = acid_app::ui::panel::brand_rect(top);
    Rect::from_center_size(
        Pos2::new(brand.right() - 10.0, top.center().y),
        vec2(18.0, 18.0),
    )
}

/// The PASTE key does not paste itself: it asks egui for a paste, so the event path `Ctrl+V` uses does the work — including
/// refusing while a text field has focus. It only answers while the clipboard holds a pattern this build can paste.
fn click_paste(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
) -> eframe::egui::FullOutput {
    let at = paste_centre();
    let button = |pressed: bool| eframe::egui::Event::PointerButton {
        pos: at,
        button: eframe::egui::PointerButton::Primary,
        pressed,
        modifiers: eframe::egui::Modifiers::default(),
    };
    let mut output = run_frame(ctx, screen(), panel, shared, vec![]);
    for events in [
        vec![eframe::egui::Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ] {
        output = run_frame(ctx, screen(), panel, shared, events);
    }
    output
}

fn asked_for_paste(output: &eframe::egui::FullOutput) -> bool {
    output.viewport_output.values().any(|viewport| {
        viewport
            .commands
            .contains(&eframe::egui::ViewportCommand::RequestPaste)
    })
}

#[test]
fn the_paste_key_asks_egui_for_a_paste() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let mut bank = PatternBank::factory();
    let ctx = Context::default();
    dispatch::clipboard(
        &[eframe::egui::Event::Copy],
        false,
        &mut panel,
        &shared,
        &mut bank,
    );
    let output = click_paste(&ctx, &mut panel, &shared);
    assert!(
        asked_for_paste(&output),
        "the PASTE key must ask egui for a paste, not paste behind its back"
    );
}

#[test]
fn the_paste_key_is_disabled_until_the_clipboard_holds_a_pattern() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let mut bank = PatternBank::factory();
    let ctx = Context::default();

    // An empty clipboard leaves PASTE disabled: a click asks for nothing.
    let output = click_paste(&ctx, &mut panel, &shared);
    assert!(
        !asked_for_paste(&output),
        "PASTE must be disabled while the clipboard has no pattern"
    );

    // Foreign text is not a pattern either.
    dispatch::clipboard(
        &[eframe::egui::Event::Paste("hello".to_string())],
        false,
        &mut panel,
        &shared,
        &mut bank,
    );
    let output = click_paste(&ctx, &mut panel, &shared);
    assert!(
        !asked_for_paste(&output),
        "foreign clipboard text keeps PASTE disabled"
    );

    // A copied pattern enables it.
    dispatch::clipboard(
        &[eframe::egui::Event::Copy],
        false,
        &mut panel,
        &shared,
        &mut bank,
    );
    let output = click_paste(&ctx, &mut panel, &shared);
    assert!(
        asked_for_paste(&output),
        "a copied pattern lights PASTE and lets it ask for a paste"
    );

    // A foreign paste turns it off again.
    dispatch::clipboard(
        &[eframe::egui::Event::Paste("hello".to_string())],
        false,
        &mut panel,
        &shared,
        &mut bank,
    );
    let output = click_paste(&ctx, &mut panel, &shared);
    assert!(
        !asked_for_paste(&output),
        "a foreign paste disables PASTE again"
    );
}
