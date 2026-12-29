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

type PaintedText = (Rect, String);
type PaintedColour = (String, Color32);

/// Every painted text with where it landed and the colour it was drawn in. The readouts are proportional text now: a
/// well with no text in it is blank.
fn texts(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
) -> (Vec<PaintedText>, Vec<PaintedColour>) {
    let output = run_frame(ctx, screen(), panel, shared, Vec::new());
    (painted_text_rects(&output), painted_text_colours(&output))
}

/// The colour `word` was painted in, checked to be painted exactly once.
fn colour_of(colours: &[(String, Color32)], word: &str) -> Color32 {
    let found: Vec<&Color32> = colours
        .iter()
        .filter(|(text, _)| text == word)
        .map(|(_, colour)| colour)
        .collect();
    assert_eq!(found.len(), 1, "{word:?} painted once: {colours:?}");
    *found[0]
}

#[test]
fn the_tempo_well_holds_a_number() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let top = layout(screen()).top;
    let well = panel::tempo_display_rect(top);
    let expected = display::format_tempo(DEFAULT_BPM);

    let (said, colours) = texts(&ctx, &mut panel, &shared);
    let inside: Vec<&(Rect, String)> = said
        .iter()
        .filter(|(at, _)| well.contains(at.center()))
        .collect();
    assert!(
        inside.iter().any(|(_, what)| *what == expected),
        "the tempo well at {well:?} does not hold {expected:?}; it holds {inside:?}; the whole band painted: {said:?}"
    );
    assert!(
        inside.iter().any(|(_, what)| what == "BPM"),
        "the tempo well at {well:?} does not carry its BPM caption; it holds {inside:?}"
    );
    assert_eq!(
        colour_of(&colours, "BPM"),
        theme::BLACK.silkscreen_dim,
        "the BPM caption is the dim silk"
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

    let (said, colours) = texts(&ctx, &mut panel, &shared);
    let inside: Vec<&(Rect, String)> = said
        .iter()
        .filter(|(at, _)| well.contains(at.center()))
        .collect();
    assert!(
        inside.iter().any(|(_, what)| *what == expected),
        "the pattern well at {well:?} does not hold {expected:?}; it holds {inside:?}; painted: {said:?}"
    );
    assert!(
        inside.iter().any(|(_, what)| what == "PTN"),
        "the pattern well at {well:?} does not carry its PTN caption; it holds {inside:?}"
    );
    assert_eq!(
        colour_of(&colours, "PTN"),
        theme::BLACK.silkscreen_dim,
        "the PTN caption is the dim silk"
    );
}
