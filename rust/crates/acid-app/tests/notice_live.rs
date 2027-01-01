//! The face names the song the session is on, and a notice takes the status line for a moment — without ever becoming
//! something the player has to dismiss, and without dying with the card that caused it.

use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::{PanelState, panel};
use eframe::egui::Context;

mod common;
use common::*;

/// Paint one frame and answer every line it drew, with the width that line really took.
///
/// `painted_text` answers the words alone, which is what most tests need. A notice has to *fit* the band it lands in, so this
/// file reads the width with it — one walker, a wider answer.
fn frame(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<(String, f32)> {
    painted_lines(&run_frame(ctx, screen(), panel, shared, vec![]))
}

/// Every string egui drew this frame and how wide it was, so a test can assert on what the face says and on whether it
/// fits the room it was given.
fn painted_lines(output: &eframe::egui::FullOutput) -> Vec<(String, f32)> {
    fn walk(shape: &eframe::egui::Shape, out: &mut Vec<(String, f32)>) {
        match shape {
            eframe::egui::Shape::Text(text) => {
                out.push((text.galley.text().to_string(), text.galley.rect.width()));
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The label fills the corridor before the tape deck and nowhere near the things it could cover.
#[test]
fn the_song_label_sits_clear_of_everything_it_could_cover() {
    let l = layout(screen());
    let s = scale(screen());
    let label = panel::song_label_rect(l.top, s);
    let key = panel::key_stepper_cells(l.top);

    for (what, rect) in [
        ("the pattern display", panel::pattern_display_rect(l.top)),
        ("the tempo display", panel::tempo_display_rect(l.top)),
        ("the wordmark", panel::brand_rect(l.top)),
        ("the song key well", panel::key_display_rect(l.top)),
        ("the song key down arrow", key[0]),
        ("the song key up arrow", key[2]),
    ] {
        assert!(
            !label.intersects(rect),
            "the song label must not cover {what}"
        );
    }
    assert!(
        l.top.contains_rect(label),
        "the label lives on the top strip"
    );
}

/// A notice is on the status line at once, and gone by itself after its time is up.
#[test]
fn a_notice_is_shown_and_then_clears_itself() {
    let mut panel = PanelState::default();
    assert_eq!(panel.notice_now(std::time::Instant::now()), None);

    panel.notify("saved Acid 2");
    let now = std::time::Instant::now();
    assert_eq!(panel.notice_now(now), Some("saved Acid 2"));
    assert_eq!(
        panel.notice_now(now + PanelState::NOTICE_FOR),
        None,
        "a notice is not a dialog: nobody should have to dismiss it"
    );
}

/// The message belongs to the panel, not to the card, so closing the card does not take the words with it.
#[test]
fn a_notice_survives_the_card_closing() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.notify("saved Acid 2");

    run_on(&ctx, &mut panel, &shared, vec![]);

    assert_eq!(
        panel.notice_now(std::time::Instant::now()),
        Some("saved Acid 2"),
        "a frame and a closed card must not eat the message"
    );
}

/// The panel draws a notice without disturbing the session: no dirty flag, no request, nothing written.
#[test]
fn drawing_a_notice_changes_nothing_else() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.songs.name = Some("Acid 1".to_string());
    panel.notify("exported to /tmp/Acid 1.json");

    run_on(&ctx, &mut panel, &shared, vec![]);

    assert!(!panel.dirty, "saying something is not an edit");
    assert_eq!(panel.songs.request, None);
    assert!(!panel.save_requested);
}

/// The gear sits beside the help dot and clear of everything the strip already uses.
#[test]
fn the_gear_sits_beside_the_help_dot_and_clear_of_the_lamp() {
    let l = layout(screen());
    let s = scale(screen());
    let gear = panel::gear_rect(l.top, s);
    let help = panel::help_rect(l.top, s);
    let key = panel::key_stepper_cells(l.top);

    assert!(!gear.intersects(help), "the gear is its own button");
    for (what, rect) in [
        ("the pattern display", panel::pattern_display_rect(l.top)),
        ("the tempo display", panel::tempo_display_rect(l.top)),
        ("the song key well", panel::key_display_rect(l.top)),
        ("the song key down arrow", key[0]),
        ("the song key up arrow", key[2]),
    ] {
        assert!(!gear.intersects(rect), "the gear must not cover {what}");
    }
    assert!(
        gear.width() > 0.0 && gear.height() > 0.0,
        "a button needs a hit area"
    );
}

/// The song label is a fixed corridor after the session's two buttons, and before the deck.
///
/// Round 3a moved it out of the middle of the band, where it had been a corridor to the deck; the player then asked for the
/// order logo, settings, help, name, transport, so the name follows the buttons. A fixed width is what keeps the deck's own
/// place stable: a corridor that grew with the name would move six keys every time a song was named.
#[test]
fn the_song_label_is_a_fixed_corridor_after_the_buttons() {
    let l = layout(screen());
    let s = scale(screen());
    let label = panel::song_label_rect(l.top, s);
    let gap = acid_app::ui::theme::GAP;

    assert!(
        (label.left() - (panel::help_rect(l.top, s).right() + gap)).abs() <= 1.0,
        "the name starts after the help dot: {} vs {}",
        label.left(),
        panel::help_rect(l.top, s).right() + gap
    );
    assert!(
        label.width() > 60.0,
        "a name still needs room to be a name: {}",
        label.width()
    );
    let tape = panel::tape_cells(l.top);
    assert!(
        label.right() <= tape[0].left(),
        "and ends before the deck: {} vs {}",
        label.right(),
        tape[0].left()
    );
    let stepper = panel::tempo_stepper_cells(l.top);
    let key = panel::key_stepper_cells(l.top);
    for (what, rect) in [
        ("the wordmark", panel::brand_rect(l.top)),
        ("the gear", panel::gear_rect(l.top, s)),
        ("the help dot", panel::help_rect(l.top, s)),
        ("the pattern display", panel::pattern_display_rect(l.top)),
        ("the tempo display", panel::tempo_display_rect(l.top)),
        ("the tempo stepper's `+`", stepper[2]),
        ("the song key well", panel::key_display_rect(l.top)),
        ("the song key down arrow", key[0]),
        ("the song key up arrow", key[2]),
    ] {
        assert!(!label.intersects(rect), "the name must not cover {what}");
    }
    assert!(
        l.top.contains_rect(label),
        "the label lives on the top strip"
    );
}

/// The session name is the only thing on the face that says whether the session is at risk, so its **colour** is the
/// state: `led_accent` while there are unsaved changes, `silkscreen` once it is written. Round 3a shipped that with no test; this
/// is it.
#[test]
fn the_name_says_saved_or_unsaved_by_its_own_colour() {
    use eframe::egui::Shape;

    fn name_colour(shapes: &[Shape], out: &mut Vec<(String, eframe::egui::Color32)>) {
        for shape in shapes {
            match shape {
                Shape::Text(text) => {
                    out.push((text.galley.text().to_string(), text.fallback_color))
                }
                Shape::Vec(inner) => name_colour(inner, out),
                _ => {}
            }
        }
    }

    let painted = |panel: &mut PanelState, shared: &SharedState| {
        let ctx = Context::default();
        let output = run_frame(&ctx, screen(), panel, shared, vec![]);
        let shapes: Vec<Shape> = output.shapes.iter().map(|c| c.shape.clone()).collect();
        let mut said = Vec::new();
        name_colour(&shapes, &mut said);
        said
    };

    let shared = SharedState::new();
    let mut panel = PanelState {
        // A **named** session with unsaved changes: an unnamed one paints `SONG` in dim, which is a third state and not this
        // test's. The first version left the name empty and read the dim colour, which is how this test earned its own fix.
        dirty: true,
        ..PanelState::default()
    };
    panel.songs.name = Some("New song".to_string());
    let said = painted(&mut panel, &shared);
    let unsaved = said
        .iter()
        .find(|(text, _)| text.starts_with("SONG"))
        .unwrap_or_else(|| panic!("the name is on the face: {said:?}"));
    assert_eq!(
        unsaved.1,
        acid_app::ui::theme::BLACK.led_accent,
        "an unsaved session's name is in the accent"
    );

    panel.dirty = false;
    let said = painted(&mut panel, &shared);
    let saved = said
        .iter()
        .find(|(text, _)| text.starts_with("SONG"))
        .expect("the name is still on the face");
    assert_eq!(
        saved.1,
        acid_app::ui::theme::BLACK.silkscreen,
        "a written session's name is plain silk"
    );
}

/// A notice longer than the label keeps its beginning. The clip rect used to cut the message at both ends, so the player
/// read neither the verb at the front nor the detail at the back.
#[test]
fn a_long_notice_keeps_its_beginning() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let long = "could not import: No such file or directory (os error 2), and the file it names is not here either";
    panel.notify(long);

    let lines = frame(&ctx, &mut panel, &shared);
    let (line, width) = lines
        .iter()
        .find(|(text, _)| text.starts_with("could not import"))
        .expect("the notice must be on the line");

    let l = layout(screen());
    let rect = panel::song_label_rect(l.top, scale(screen()));
    assert!(
        line.ends_with('…'),
        "a line that was cut has to say it was cut: {line}"
    );
    assert!(
        *width <= rect.width() + 0.5,
        "the notice has to fit the line it is given: {width} in {}",
        rect.width()
    );
    assert!(
        line.len() > 8,
        "the beginning is the part worth keeping: {line}"
    );
}

/// A notice that fits is left exactly as it was written: no ellipsis, no cut.
#[test]
fn a_notice_that_fits_is_untouched() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.notify("saved Acid 1");

    let lines = frame(&ctx, &mut panel, &shared);
    let found = lines.iter().any(|(text, _)| text == "saved Acid 1");
    assert!(found, "a short notice is painted as written: {lines:?}");
}

/// The name answers a click by opening the bank browser, and a second click closes it — the same toggle the `BANKS` key is.
///
/// This is the way back into loading and saving after round 3a removed the two document icons for room the deck needed: without
/// it the only door was a switch in the row below, which a player looking at the session name would not find.
#[test]
fn clicking_the_session_name_opens_the_bank_browser() {
    use eframe::egui::{Event, Modifiers, PointerButton};

    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let label = panel::song_label_rect(layout(screen()).top, scale(screen()));

    // A frame with events of its own: this file's `frame` helper publishes none, and a click is two events and two frames.
    let run = |panel: &mut PanelState, events: Vec<Event>| {
        drop(run_frame(&ctx, screen(), panel, &shared, events));
    };
    let click_at = |panel: &mut PanelState, at: eframe::egui::Pos2| {
        let button = |pressed: bool| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        run(panel, vec![Event::PointerMoved(at)]);
        run(panel, vec![button(true)]);
        run(panel, vec![button(false)]);
    };

    click_at(&mut panel, label.center());
    assert!(
        panel.songs.card.is_some(),
        "the name opens the bank browser"
    );

    // The card covers the face; a click in the window margin outside it dismisses through the shield, like the BANKS key.
    click_at(&mut panel, eframe::egui::Pos2::new(4.0, 4.0));
    assert!(
        panel.songs.card.is_none(),
        "and a click outside closes it, like the BANKS key"
    );
}
