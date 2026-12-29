//! The tempo and pattern readouts: the well must actually show its value in the normal face font. This exists because the
//! number silently vanished in round 3a and only a screenshot noticed — a test that asserts the text is *there* fails loudly.

use acid_app::state::{DEFAULT_BPM, SharedState};
use acid_app::ui::display;
use acid_app::ui::layout::layout;
use acid_app::ui::{PanelState, panel, theme};
use acid_core::pattern::PatternId;
use eframe::egui::{Color32, Context, Rect};

mod common;
use common::*;
// This file's window is the design size: the readouts are read off the picture at the size a screenshot is taken at.
use common::design_screen as screen;

#[test]
fn the_tempo_well_holds_a_number() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let top = layout(screen()).top;
    let well = panel::tempo_display_rect(top);
    let expected = display::format_tempo(DEFAULT_BPM);

    let output = run_frame(&ctx, screen(), &mut panel, &shared, Vec::new());
    let inks = painted_text_inks(&output);
    let inside: Vec<&(Rect, String, Color32)> = inks
        .iter()
        .filter(|(at, _, _)| well.contains(at.center()))
        .collect();
    assert!(
        inside.iter().any(|(_, what, _)| *what == expected),
        "the tempo well at {well:?} does not hold {expected:?}; it holds {inside:?}; the whole band painted: {inks:?}"
    );
    assert!(
        inside
            .iter()
            .any(|(_, what, ink)| what == "BPM" && *ink == theme::BLACK.silkscreen_dim),
        "the tempo well at {well:?} does not carry its BPM caption in the dim silk; it holds {inside:?}"
    );
    assert!(
        inside
            .iter()
            .any(|(_, what, ink)| *what == expected && *ink == theme::BLACK.led_accent),
        "the tempo value is in the accent ink: {inside:?}"
    );
}

#[test]
fn the_pattern_well_holds_its_name() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let top = layout(screen()).top;
    let well = panel::pattern_display_rect(top);
    let expected = display::format_pattern(PatternId { bank: 0, number: 0 });

    let output = run_frame(&ctx, screen(), &mut panel, &shared, Vec::new());
    let inks = painted_text_inks(&output);
    let inside: Vec<&(Rect, String, Color32)> = inks
        .iter()
        .filter(|(at, _, _)| well.contains(at.center()))
        .collect();
    assert!(
        inside.iter().any(|(_, what, _)| *what == expected),
        "the pattern well at {well:?} does not hold {expected:?}; it holds {inside:?}; painted: {inks:?}"
    );
    assert!(
        inside
            .iter()
            .any(|(_, what, ink)| what == "PTN" && *ink == theme::BLACK.silkscreen_dim),
        "the pattern well at {well:?} does not carry its PTN caption in the dim silk; it holds {inside:?}"
    );
    assert!(
        inside
            .iter()
            .any(|(_, what, ink)| *what == expected && *ink == theme::BLACK.led_accent),
        "the pattern value is in the accent ink: {inside:?}"
    );
}
