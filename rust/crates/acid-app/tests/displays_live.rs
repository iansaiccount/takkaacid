//! The tempo's digits: the well must actually have a number in it. This exists because the number silently vanished in round
//! 3a and only a screenshot noticed — a test that asserts the text is *there* would have failed loudly.

use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::{PanelState, panel};
use eframe::egui::{Context, Pos2, Shape};

mod common;
use common::*;
// This file's window is the design size: the readouts are read off the picture at the size a screenshot is taken at.
use common::design_screen as screen;

/// Every painted bar and string, with where it was put. A seven-segment display paints **rects**, not text: a test that looks
/// for text in a display well is asking the wrong question — the first version of this file did, and passed a blank well.
fn texts(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<(Pos2, String)> {
    fn walk(shape: &Shape, out: &mut Vec<(Pos2, String)>) {
        match shape {
            Shape::Text(text) => out.push((text.pos, text.galley.text().to_string())),
            Shape::Rect(rect) => out.push((rect.rect.center(), "bar".to_string())),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let output = run_frame(ctx, screen(), panel, shared, Vec::new());
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn the_tempo_well_holds_a_number() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let top = layout(screen()).top;
    let well = panel::tempo_display_rect(top);

    let said = texts(&ctx, &mut panel, &shared);
    let inside: Vec<&(Pos2, String)> = said.iter().filter(|(at, _)| well.contains(*at)).collect();
    let bars = inside.iter().filter(|(_, what)| what == "bar").count();
    assert!(
        bars > 4,
        "the tempo well at {well:?} holds {bars} bars; the whole band painted: {said:?}"
    );
}

#[test]
fn the_pattern_well_holds_its_name() {
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let ctx = Context::default();
    let top = layout(screen()).top;
    let well = panel::pattern_display_rect(top);
    let said = texts(&ctx, &mut panel, &shared);
    let bars = said
        .iter()
        .filter(|(at, what)| well.contains(*at) && what == "bar")
        .count();
    assert!(
        bars > 4,
        "the pattern well at {well:?} holds {bars} bars; painted: {said:?}"
    );
}
