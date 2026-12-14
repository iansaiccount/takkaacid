//! The poly sampler's face and roll, driven through `draw_panel`.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme, Transport};
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, roll_area, scale};
use acid_app::ui::strip::StripCell;
use acid_app::ui::switches::{self, Switch};
use acid_app::ui::theme;
use acid_app::ui::{PanelState, drum_panel, edit, roll};
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::sequencer::sounding_step;
use eframe::egui::{Context, FullOutput, Rect};

mod common;
use common::*;

fn showing(kind: DeviceKind) -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(kind);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: format!("{} 1", kind.name()),
        kind,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
    }];
    panel.strip.selected = 0;
    (panel, shared)
}

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run_frame(ctx, screen(), panel, shared, vec![])
}

fn note_pattern() -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 127, false, 0, 4))
        .expect("room for a note");
    Arc::new(pattern)
}

#[test]
fn roll_switch_appears_only_on_a_poly_sampler() {
    let ctx = Context::default();

    let (mut poly, poly_shared) = showing(DeviceKind::PolySampler);
    let output = paint(&ctx, &mut poly, &poly_shared);
    assert!(
        painted_text(&output).iter().any(|text| text == "ROLL"),
        "a poly sampler's switch row shows ROLL: {:?}",
        painted_text(&output)
    );

    let (mut acid, acid_shared) = showing(DeviceKind::Acid);
    let output = paint(&ctx, &mut acid, &acid_shared);
    assert!(
        !painted_text(&output).iter().any(|text| text == "ROLL"),
        "the 303 face has no ROLL key"
    );
}

#[test]
fn roll_mode_swaps_the_middle_bands_and_alternates_with_mix() {
    let ctx = Context::default();
    let (mut panel, shared) = showing(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let l = layout(screen());
    let roll_at = switches::cell(DeviceKind::PolySampler, l.switches, Switch::Roll).center();
    let mix_at = switches::cell(DeviceKind::PolySampler, l.switches, Switch::Mix).center();

    let before = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        !before.iter().any(|text| text == "C1"),
        "the control face does not draw the roll's gutter labels"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll && !panel.mixer, "ROLL opens the roll");
    let during = painted_text(&paint(&ctx, &mut panel, &shared));
    let low_label = edit::pitch_name(edit::from_midi_note(24).0, edit::from_midi_note(24).1);
    assert!(
        during.iter().any(|text| text == low_label),
        "the roll draws its gutter labels ({low_label}): {during:?}"
    );
    assert!(
        !during.iter().any(|text| text == "CUT OFF"),
        "the roll replaces the sampler's knob band: {during:?}"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(!panel.roll, "ROLL again brings the control face back");
    let back = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        back.iter().any(|text| text == "CUT OFF"),
        "the control face is back: {back:?}"
    );

    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll);
    click(&ctx, &mut panel, &shared, mix_at);
    assert!(panel.mixer && !panel.roll, "MIX closes the roll");
    click(&ctx, &mut panel, &shared, roll_at);
    assert!(panel.roll && !panel.mixer, "ROLL closes the console");
}

#[test]
fn the_face_without_roll_draws_the_preview_and_no_step_keys() {
    let ctx = Context::default();
    let (mut panel, shared) = showing(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let output = paint(&ctx, &mut panel, &shared);
    let l = layout(screen());
    let fills = painted_rects(&output);
    let led = theme::BLACK.led_on;
    assert!(
        fills.iter().any(|(rect, colour)| *colour == led
            && l.steps.contains_rect(*rect)
            && rect.height() >= 2.0),
        "the mini preview draws the note as a block inside the step band"
    );
    assert!(
        !fills
            .iter()
            .any(|(rect, colour)| *colour == theme::BLACK.white_key
                && l.steps.contains(rect.center())),
        "the poly sampler face draws no step keys"
    );
    let texts = painted_text_rects(&output);
    assert!(
        !texts
            .iter()
            .any(|(rect, text)| l.steps.contains(rect.center())
                && text.chars().all(|c| c.is_ascii_digit())),
        "the mini preview has no step numbers"
    );
}

#[test]
fn clicking_the_preview_opens_the_roll() {
    let ctx = Context::default();
    let (mut panel, shared) = showing(DeviceKind::PolySampler);
    shared.set_pattern(note_pattern());
    let l = layout(screen());
    assert!(!panel.roll);
    click(&ctx, &mut panel, &shared, l.steps.center());
    assert!(panel.roll, "clicking the mini preview opens the roll");
}

#[test]
fn the_roll_playhead_follows_position_and_reverse() {
    let ctx = Context::default();
    let (mut panel, shared) = showing(DeviceKind::PolySampler);
    let _ = paint(&ctx, &mut panel, &shared); // the first frame lays the device's editor down
    panel.roll = true;
    shared.set_pattern(Arc::new(Pattern::empty()));
    let l = layout(screen());
    let s = scale(screen());
    let r = roll::layout(roll_area(&l), 16, s);
    let wash = drum_panel::playhead_fill(theme::palette(Scheme::Black));
    let columns = 16;

    let playhead_column = |panel: &mut PanelState, shared: &SharedState| {
        let output = paint(&ctx, panel, shared);
        let filled: Vec<Rect> = painted_rects(&output)
            .into_iter()
            .filter(|(_, colour)| *colour == wash)
            .map(|(rect, _)| rect)
            .collect();
        assert_eq!(filled.len(), 1, "one playhead wash");
        (0..columns)
            .find(|at| {
                let cell = roll::cell_rect(&r, *at, columns, 0);
                filled[0].center().x >= cell.left() && filled[0].center().x <= cell.right()
            })
            .expect("the wash sits over a column")
    };

    let position = 3;
    shared.set_reversed(false);
    shared
        .reverse_active
        .store(false, std::sync::atomic::Ordering::Relaxed);
    shared
        .position
        .store(position, std::sync::atomic::Ordering::Relaxed);
    shared.set_transport(Transport::Playing);
    assert_eq!(
        playhead_column(&mut panel, &shared),
        sounding_step(position, false, columns),
        "forwards, the wash is on the sounding column"
    );

    shared
        .reverse_active
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        playhead_column(&mut panel, &shared),
        sounding_step(position, true, columns),
        "reversed, the wash follows the sounding column, not the clock"
    );
}

#[test]
fn the_wheel_scrolls_the_pitch_window_and_clamps() {
    let ctx = Context::default();
    let (mut panel, shared) = showing(DeviceKind::PolySampler);
    let _ = paint(&ctx, &mut panel, &shared); // the first frame lays the device's editor down
    panel.roll = true;
    shared.set_pattern(Arc::new(Pattern::empty()));
    let l = layout(screen());
    let s = scale(screen());
    let grid = roll::layout(roll_area(&l), 16, s).grid;
    let at = grid.center();
    assert_eq!(panel.roll_low, roll::DEFAULT_ROLL_LOW);

    wheel_at(&ctx, &mut panel, &shared, at, 120.0);
    assert!(
        panel.roll_low > roll::DEFAULT_ROLL_LOW,
        "the wheel moved the pitch window: {}",
        panel.roll_low
    );

    for _ in 0..40 {
        wheel_at(&ctx, &mut panel, &shared, at, -120.0);
    }
    assert_eq!(panel.roll_low, 0, "the window stops at the lowest pitch");

    for _ in 0..40 {
        wheel_at(&ctx, &mut panel, &shared, at, 120.0);
    }
    assert_eq!(
        panel.roll_low,
        acid_core::pitch::NOTE_HIGH + 1 - roll::VISIBLE_ROWS as i32,
        "the window stops at the highest pitch"
    );
}
