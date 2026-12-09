//! The help card and the device picker must both be dismissable without the keyboard.

use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use eframe::egui::{Context, Event, Modifiers, Pos2, Rect, vec2};

mod common;
use common::*;

#[test]
fn a_click_anywhere_closes_the_help_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        help_visible: true,
        ..PanelState::default()
    };
    // Somewhere in the middle of the panel, far from the `?` dot.
    click(&ctx, &mut panel, &shared, Pos2::new(490.0, 430.0));
    assert!(!panel.help_visible, "a click on the card must take it away");
}

#[test]
fn a_click_in_the_margin_outside_the_panel_frame_also_closes_the_help_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        help_visible: true,
        ..PanelState::default()
    };
    // The panel face is inset from the window by `MARGIN`; this click lands in that border.
    click(&ctx, &mut panel, &shared, Pos2::new(4.0, 556.0));
    assert!(
        !panel.help_visible,
        "the card ignored a click outside the panel frame"
    );
}

/// A resized window letterboxes the panel, and the card must still close from the letterbox band.
#[test]
fn a_click_in_the_letterbox_band_closes_the_help_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        help_visible: true,
        ..PanelState::default()
    };
    // A 1400-wide window letterboxes the 980-wide design; x = 40 is outside the panel, inside the window.
    let wide = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 560.0));
    let at = Pos2::new(40.0, 280.0);
    for events in [
        vec![Event::PointerMoved(at)],
        vec![press(at, Modifiers::default())],
        vec![release(at)],
    ] {
        run_in(&ctx, wide, &mut panel, &shared, events);
    }
    assert!(
        !panel.help_visible,
        "the card ignored a click in the letterbox band"
    );
}

#[test]
fn the_question_dot_still_opens_the_help_card() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    assert!(!panel.help_visible);

    // The dot sits at the right end of the wordmark, vertically centred in the top strip.
    click(&ctx, &mut panel, &shared, help_dot());
    assert!(panel.help_visible, "the ? dot did not open the card");
}

/// Where `draw_panel` puts the help dot: asked of the layout, not re-derived. The band moved in round 3a, and a test that
/// knew the old arithmetic ("the wordmark's right edge minus ten points") would have gone on passing against a rect nothing
/// paints — the second hand-kept list this repo has paid for twice.
fn help_dot() -> Pos2 {
    let window = screen();
    let l = acid_app::ui::layout::layout(window);
    acid_app::ui::panel::help_rect(l.top, acid_app::ui::layout::scale(window)).center()
}
