//! The `PATTERN` box in the performance band, driven through `draw_panel` on every face.
//!
//! On the non-drum faces the box sits under `LFO1`, holds the grid selector (`GRID` arrows and value well) beside the
//! octave selector (`OCT`) across its top row and the `SHUFFLE` strip beside `CLEAR` and `REVERSE` across its bottom
//! row, with `COPY` and `PASTE` in its first two heading spare slots and the CHOPPER's `RESET` in its third. On `DRUMS`
//! the box sits in the drum box band, the grid selector spans the top row (no `OCT`), and the actions edit hit masks.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::learn::Step;
use acid_app::ui::section_box::{self, Column};
use acid_app::ui::{
    PanelState, arrow_selector, bottom_row, layout as ui_layout, pattern_box, random_box, theme,
    transport,
};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, Pattern, Step as PatternStep};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Modifiers, Pos2, Rect};

mod common;
use common::*;

/// Every non-drum face draws the three-box band.
const NON_DRUM: [DeviceKind; 10] = [
    DeviceKind::Acid,
    DeviceKind::Sampler,
    DeviceKind::PolySampler,
    DeviceKind::Fm,
    DeviceKind::Junior,
    DeviceKind::Texzy,
    DeviceKind::Ceazy,
    DeviceKind::RePlayer,
    DeviceKind::Chopper,
    DeviceKind::Corgy,
];

/// A pattern whose sounding note is at octave +1, in each face's own half of `Pattern`.
fn pattern_at_octave_one(kind: DeviceKind) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    if kind.has_roll() {
        pattern
            .add_note(Note::new(Pitch::C, 1, 100, false, 0, 4))
            .unwrap();
    } else {
        pattern.steps[0] = PatternStep::note(Pitch::C, 1);
    }
    pattern
}

/// The centre of the bottom row's `LEARN` key.
fn learn_centre() -> Pos2 {
    bottom_row::cell(layout(design_screen()).actions, bottom_row::Action::Learn).center()
}

fn start_choosing(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    assert_eq!(panel.learn, Step::Idle);
    click_in(
        ctx,
        design_screen(),
        panel,
        shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Choosing);
}

fn stop_learn(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    click_in(
        ctx,
        design_screen(),
        panel,
        shared,
        learn_centre(),
        Modifiers::default(),
    );
    assert_eq!(panel.learn, Step::Idle);
}

fn centre_in(placed: &[(Rect, String)], cell: Rect, wanted: &str) -> bool {
    placed
        .iter()
        .any(|(rect, text)| text == wanted && cell.expand(1.0).contains_rect(*rect))
}

#[test]
fn the_pattern_box_is_painted_in_the_middle_column_on_every_face() {
    let l = layout(design_screen());
    let border = theme::BLACK.silkscreen.gamma_multiply(0.7);
    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let b = pattern_box::layout(&l, kind);
        let s = section_box::section(&l, Column::Pattern);
        assert_eq!(b.outer, s.outer);
        assert!((b.outer.left() - 334.0).abs() < 0.05);
        assert!((b.outer.right() - 646.0).abs() < 0.05);
        assert!((b.outer.top() - 499.0).abs() < 0.05);
        assert!((b.outer.bottom() - 611.0).abs() < 0.05);
        assert!(
            painted_strokes(&output).iter().any(|(rect, stroke)| {
                stroke.color == border
                    && (rect.min - b.outer.min).length() < 0.5
                    && (rect.max - b.outer.max).length() < 0.5
            }),
            "{kind:?}: no border painted at the PATTERN box"
        );
        let placed = painted_text_rects(&output);
        let title = placed
            .iter()
            .find(|(rect, text)| text == "PATTERN" && b.heading.contains_rect(*rect))
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("{kind:?}: no PATTERN title in the box heading"));
        assert!(
            title.center().x < b.outer.center().x && title.center().y < b.outer.center().y,
            "{kind:?}: PATTERN title is not in the top-left corner"
        );
    }

    let (mut panel, shared) = face(DeviceKind::Drums);
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let b = pattern_box::layout(&l, DeviceKind::Drums);
    let s = section_box::section_in(acid_app::ui::layout::drum_boxes(&l), Column::Pattern);
    assert_eq!(b.outer, s.outer);
    assert!((b.outer.left() - 334.0).abs() < 0.05);
    assert!((b.outer.right() - 646.0).abs() < 0.05);
    assert!((b.outer.top() - 499.0).abs() < 0.05);
    assert!((b.outer.bottom() - 611.0).abs() < 0.05);
    assert!(
        painted_strokes(&output).iter().any(|(rect, stroke)| {
            stroke.color == border
                && (rect.min - b.outer.min).length() < 0.5
                && (rect.max - b.outer.max).length() < 0.5
        }),
        "DRUMS paints the PATTERN border in the drum band"
    );
    let placed = painted_text_rects(&output);
    let title = placed
        .iter()
        .find(|(rect, text)| text == "PATTERN" && b.heading.contains_rect(*rect))
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("DRUMS: no PATTERN title in the box heading"));
    assert!(
        title.center().x < b.outer.center().x && title.center().y < b.outer.center().y,
        "DRUMS: PATTERN title is not in the top-left corner"
    );
    assert!(
        !placed
            .iter()
            .any(|(rect, text)| text == "OCT" && b.outer.intersects(*rect)),
        "DRUMS: no OCT caption in the PATTERN box"
    );
}

#[test]
fn clear_sits_in_the_bottom_row_and_takes_two_clicks() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    assert!((b.clear.height() - s.main_top.height()).abs() < 0.05);
    assert!((b.clear.center().y - s.main_bottom.center().y).abs() < 0.05);
    assert!(s.main_bottom.contains_rect(b.clear));
    assert!((b.clear.width() - b.reverse.width()).abs() < 0.05);
    assert_eq!(b.copy, s.spares[0]);
    assert_eq!(b.paste, s.spares[1]);
    assert_eq!(b.reset, s.spares[2]);

    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        shared.set_pattern(Arc::new(pattern_at_octave_one(kind)));
        let ctx = Context::default();
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.clear.center(),
            Modifiers::default(),
        );
        assert!(panel.clear_armed_at.is_some(), "{kind:?}: first click arms");
        let pattern = shared.pattern();
        assert!(
            pattern.steps.iter().any(|step| step.on) || pattern.note_count() > 0,
            "{kind:?}: one click must not empty the pattern"
        );
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.clear, "CLEAR?"),
            "{kind:?}: the armed key says CLEAR?"
        );

        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.clear.center(),
            Modifiers::default(),
        );
        assert!(
            shared.pattern().steps.iter().all(|step| !step.on),
            "{kind:?}: second click empties the steps"
        );
        assert_eq!(
            shared.pattern().note_count(),
            0,
            "{kind:?}: second click empties the notes"
        );
        assert!(panel.clear_armed_at.is_none(), "{kind:?}: and disarms");
        assert!(panel.dirty, "{kind:?}: clearing dirties the session");
    }

    // Held Shift reveals CLEAR's shortcut letter as the small key's underline; releasing it clears the mark.
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let palette = theme::palette(Scheme::Black);
    let plain = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(
        !underline_in(&plain, b.clear, palette.led_accent),
        "CLEAR wears no mnemonic without Shift"
    );
    let shifted = run_frame(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![eframe::egui::Event::ModifiersChanged(Modifiers {
            shift: true,
            ..Modifiers::default()
        })],
    );
    assert!(
        underline_in(&shifted, b.clear, palette.led_accent),
        "CLEAR underlines its C while Shift is held"
    );
}

/// Whether the frame drew a horizontal mnemonic line inside `rect` in `ink`.
fn underline_in(output: &eframe::egui::FullOutput, rect: Rect, ink: eframe::egui::Color32) -> bool {
    fn walk(shape: &eframe::egui::Shape, rect: Rect, ink: eframe::egui::Color32) -> bool {
        match shape {
            eframe::egui::Shape::LineSegment { points, stroke } => {
                stroke.color == ink
                    && rect.contains(points[0])
                    && rect.contains(points[1])
                    && (points[0].y - points[1].y).abs() < 0.01
            }
            eframe::egui::Shape::Vec(shapes) => shapes.iter().any(|shape| walk(shape, rect, ink)),
            _ => false,
        }
    }
    output
        .shapes
        .iter()
        .any(|clipped| walk(&clipped.shape, rect, ink))
}

/// Click a control at the design window and return the release frame's output, so a test can read commands it sent.
fn click_at(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    at: Pos2,
) -> eframe::egui::FullOutput {
    drop(run_frame(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![eframe::egui::Event::PointerMoved(at)],
    ));
    drop(run_frame(
        ctx,
        design_screen(),
        panel,
        shared,
        vec![
            eframe::egui::Event::PointerMoved(at),
            press(at, Modifiers::default()),
        ],
    ));
    run_frame(ctx, design_screen(), panel, shared, vec![release(at)])
}

fn asked_for_paste(output: &eframe::egui::FullOutput) -> bool {
    output.viewport_output.values().any(|viewport| {
        viewport
            .commands
            .contains(&eframe::egui::ViewportCommand::RequestPaste)
    })
}

#[test]
fn copy_and_paste_are_the_first_two_spares_with_copy_text_collar_and_notice() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let lfo = acid_app::ui::boxed::rects(ui_layout::knob_rows(l.knobs.area).lfo[0].area).extras;
    for kind in NON_DRUM {
        let b = pattern_box::layout(&l, kind);
        let s = section_box::section(&l, Column::Pattern);
        assert_eq!(b.copy, s.spares[0], "{kind:?}: COPY is the first spare");
        assert_eq!(b.paste, s.spares[1], "{kind:?}: PASTE is the second spare");
        assert_eq!(b.reset, s.spares[2], "{kind:?}: RESET is the third spare");
        assert!(s.inner.contains_rect(b.copy));
        assert!(s.inner.contains_rect(b.paste));
        assert!((b.copy.width() - lfo[0].width()).abs() < 0.05);
        assert!((b.copy.height() - lfo[0].height()).abs() < 0.05);
        for spare in [b.copy, b.paste, b.reset] {
            assert!(
                (spare.bottom() - b.clear.bottom()).abs() < 0.05
                    && (spare.bottom() - b.reverse.bottom()).abs() < 0.05,
                "{kind:?}: the spare does not bottom-align with CLEAR/REVERSE: {:?} vs {:?}",
                spare,
                b.clear
            );
        }
    }
    assert!(
        (b.copy.width() - 26.6).abs() < 0.1,
        "spare width ~26.6: {}",
        b.copy.width()
    );
    assert!(
        (b.copy.height() - 18.0).abs() < 0.1,
        "spare height 18: {}",
        b.copy.height()
    );
    assert!(
        (b.outer.bottom() - b.copy.bottom() - 10.0).abs() < 0.1,
        "spare bottom inset is 10: {}",
        b.outer.bottom() - b.copy.bottom()
    );
    assert!(
        (b.outer.bottom() - b.copy.top() - 28.0).abs() < 0.1,
        "spare grows upward to top 40: {}",
        b.outer.bottom() - b.copy.top()
    );

    let (mut panel, shared) = face(DeviceKind::Acid);
    shared.set_pattern(Arc::new(pattern_at_octave_one(DeviceKind::Acid)));
    let ctx = Context::default();
    let first = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&first);
    assert!(centre_in(&placed, b.copy, "COPY"));
    assert!(centre_in(&placed, b.paste, "PASTE"));
    let copy_count = placed.iter().filter(|(_, text)| text == "COPY").count();
    let paste_count = placed.iter().filter(|(_, text)| text == "PASTE").count();
    assert_eq!(copy_count, 1, "COPY is painted once, in the PATTERN box");
    assert_eq!(paste_count, 1, "PASTE is painted once, in the PATTERN box");

    // COPY and PASTE are drawn through the boxed key painter: unlit `key_face` with the silkscreen outline.
    let palette = theme::palette(Scheme::Black);
    for rect in [b.copy, b.paste] {
        assert!(
            painted_rects(&first).iter().any(|(drawn, colour)| {
                *colour == palette.key_face
                    && (drawn.center() - rect.center()).length() < 1.0
                    && (drawn.width() - rect.width()).abs() < 0.1
                    && (drawn.height() - rect.height()).abs() < 0.1
            }),
            "a spare key is drawn on the unlit key face"
        );
        assert!(
            painted_strokes(&first).iter().any(|(drawn, stroke)| {
                stroke.color == palette.silkscreen_dim
                    && (drawn.center() - rect.center()).length() < 1.0
                    && (drawn.width() - rect.width()).abs() < 0.1
            }),
            "a spare key carries the silkscreen outline"
        );
    }

    // PASTE is greyed and disabled without a payload: a click asks egui for nothing.
    let colours = painted_text_colours(&first);
    assert!(
        colours
            .iter()
            .any(|(text, colour)| text == "PASTE" && *colour == palette.silkscreen_dim),
        "disabled PASTE is greyed out"
    );
    let off = click_at(&ctx, &mut panel, &shared, b.paste.center());
    assert!(!asked_for_paste(&off), "disabled PASTE asks for no paste");

    // COPY writes the pattern text, notices the slot and draws its inner collar while holding.
    let copied = click_at(&ctx, &mut panel, &shared, b.copy.center());
    assert!(panel.clipboard_has_pattern, "copy makes PASTE available");
    assert!(panel.copied.is_some());
    assert_eq!(
        panel.notice.as_ref().map(|(said, _)| said.as_str()),
        Some("copied A1"),
        "copy notices the slot it copied"
    );
    let _ = copied;
    let held = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let collar = painted_strokes(&held).into_iter().any(|(rect, stroke)| {
        stroke.color == palette.silkscreen_dim
            && (rect.min - b.copy.shrink(2.0).min).length() < 1.0
            && (rect.max - b.copy.shrink(2.0).max).length() < 1.0
    });
    assert!(collar, "the holding COPY key draws its inner collar");

    // With a payload PASTE is lit and asks egui for a paste.
    let ready = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let colours = painted_text_colours(&ready);
    assert!(
        colours
            .iter()
            .any(|(text, colour)| text == "PASTE" && *colour == palette.lit_ink),
        "available PASTE is lit"
    );
    assert!(
        painted_rects(&ready).iter().any(|(drawn, colour)| {
            *colour == palette.panel_raised
                && (drawn.center() - b.paste.center()).length() < 1.0
                && (drawn.width() - b.paste.width()).abs() < 0.1
        }),
        "available PASTE wears the lit raised slab"
    );
    let on = click_at(&ctx, &mut panel, &shared, b.paste.center());
    assert!(
        asked_for_paste(&on),
        "available PASTE asks egui for a paste"
    );
}

#[test]
fn the_octave_selector_transposes_and_the_well_tracks_the_median_note() {
    let palette = theme::palette(Scheme::Black);
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    let top = section_box::cells(s.main_top, 2);
    assert_eq!(b.grid_selector, top[0]);
    assert_eq!(b.octave_selector, top[1]);
    let arrows = arrow_selector::layout(b.octave_selector);
    assert_eq!(b.octave_up, arrows.up);
    assert_eq!(b.octave_down, arrows.down);
    assert_eq!(b.octave_display, arrows.display);

    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        shared.set_pattern(Arc::new(Pattern::empty_in(Grid::Sixteenth)));
        let silent = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&silent);
        assert!(
            centre_in(&placed, b.octave_display, "+0"),
            "{kind:?}: silence prints the neutral octave: {placed:?}"
        );
        let inks = painted_text_inks(&silent);
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "+0"
                && *ink == palette.silkscreen_dim
                && b.octave_display.contains_rect(*rect)),
            "{kind:?}: the neutral octave is dim: {inks:?}"
        );
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "OCT"
                && *ink == palette.silkscreen_dim
                && b.octave_display.contains_rect(*rect)),
            "{kind:?}: the OCT caption is dim: {inks:?}"
        );

        shared.set_pattern(Arc::new(pattern_at_octave_one(kind)));
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.octave_display, "OCT"),
            "{kind:?}: the well carries the OCT caption"
        );
        assert!(
            centre_in(&placed, b.octave_display, "+1"),
            "{kind:?}: the well shows the pattern's median octave: {placed:?}"
        );
        let inks = painted_text_inks(&output);
        assert!(
            inks.iter().any(|(rect, text, ink)| text == "+1"
                && *ink == palette.led_accent
                && b.octave_display.contains_rect(*rect)),
            "{kind:?}: a moved octave is the accent ink: {inks:?}"
        );

        // An octave move changes the pattern, so an armed CLEAR is spent.
        panel.clear_armed_at = Some(std::time::Instant::now());
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.octave_up.center(),
            Modifiers::default(),
        );
        assert!(
            panel.clear_armed_at.is_none(),
            "{kind:?}: moving the octave disarms CLEAR"
        );
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.octave_display, "+2"),
            "{kind:?}: the well follows the transposed pattern: {placed:?}"
        );
        assert!(panel.dirty, "{kind:?}: transposing dirties the session");

        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.octave_down.center(),
            Modifiers::default(),
        );
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.octave_display, "+1"),
            "{kind:?}: moving back restores the readout"
        );
    }
}

#[test]
fn shuffle_is_in_the_bottom_row_aligned_to_the_grid_and_writes_the_swing() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    assert!((b.shuffle.left() - s.main_bottom.left()).abs() < 0.05);
    assert!((b.shuffle.width() - s.main_top.height()).abs() < 0.05);
    assert_eq!(b.shuffle.left(), b.grid_selector.left());
    assert!((b.shuffle.bottom() - s.main_bottom.bottom()).abs() < 0.05);

    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        assert_eq!(shared.swing.get(), 0.0);
        let at = b.shuffle.center();
        run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
        run_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            vec![
                eframe::egui::Event::PointerMoved(at),
                press(at, Modifiers::default()),
            ],
        );
        run_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            vec![eframe::egui::Event::PointerMoved(
                at - eframe::egui::vec2(0.0, 30.0),
            )],
        );
        assert!(
            shared.swing.get() > 0.0,
            "{kind:?}: SHUFFLE in the PATTERN box did not turn the swing"
        );
        assert!(panel.dirty, "{kind:?}: turning SHUFFLE dirties the session");
    }
}

#[test]
fn reverse_is_in_the_bottom_row_and_toggles_the_direction() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    assert!((b.reverse.height() - s.main_top.height()).abs() < 0.05);
    assert!((b.reverse.center().y - s.main_bottom.center().y).abs() < 0.05);
    assert!((b.reverse.right() - s.main_bottom.right()).abs() < 0.05);
    assert!((b.reverse.left() - b.clear.right() - theme::GAP).abs() < 0.05);
    assert!((b.clear.left() - b.shuffle.right() - theme::GAP).abs() < 0.05);
    assert!(
        (b.reverse.width() - 77.1).abs() < 0.05,
        "REVERSE narrowed to ~77.1 design px: {}",
        b.reverse.width()
    );
    assert!((b.clear.width() - b.reverse.width()).abs() < 0.01);
    assert!(
        (b.grid_selector.width() - b.octave_selector.width()).abs() < 0.05,
        "GRID and OCT share the top row's cells"
    );
    assert_eq!(
        b.shuffle.left(),
        b.grid_selector.left(),
        "SHUFFLE's dial face starts at GRID's left edge"
    );

    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.reverse.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.transport_request,
            Some(transport::Request::Reverse(true)),
            "{kind:?}: REVERSE asks the rack to run backwards"
        );
        assert!(
            !shared.is_reversed(),
            "{kind:?}: REVERSE must not write the device itself"
        );
        assert!(!panel.dirty, "{kind:?}: direction is not saved");

        shared.set_reversed(true);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert!(
            painted_rects(&output).iter().any(|(rect, colour)| {
                *colour == theme::BLACK.panel_raised
                    && (rect.center() - b.reverse.center()).length() < 1.0
                    && (rect.width() - b.reverse.width()).abs() < 1.0
            }),
            "{kind:?}: the REVERSE key is lit from the device's direction"
        );
    }
}

#[test]
fn the_octave_keys_shuffle_and_reverse_pick_their_learn_targets() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let device = DeviceScope::Device(1);
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);

    for (cell, target) in [
        (b.octave_down, PerformanceTarget::OctaveDown { device }),
        (b.octave_up, PerformanceTarget::OctaveUp { device }),
        (b.shuffle, PerformanceTarget::Swing { device }),
        (b.reverse, PerformanceTarget::Reverse { device }),
    ] {
        start_choosing(&ctx, &mut panel, &shared);
        let before = *shared.pattern();
        let swing = shared.swing.get();
        panel.transport_request = None;
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cell.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(target),
            "a click in learn mode picks {target:?}"
        );
        assert_eq!(*shared.pattern(), before, "picking does not act");
        assert_eq!(
            shared.swing.get(),
            swing,
            "picking SHUFFLE does not turn it"
        );
        assert_eq!(
            panel.transport_request, None,
            "picking REVERSE does not ask for a direction"
        );
        stop_learn(&ctx, &mut panel, &shared);
    }
}

#[test]
fn the_grid_selector_steps_the_grid_each_way_and_the_well_shows_it() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    let top = section_box::cells(s.main_top, 2);
    assert_eq!(b.grid_selector, top[0]);
    let arrows = arrow_selector::layout(b.grid_selector);
    assert_eq!(b.grid_up, arrows.up);
    assert_eq!(b.grid_down, arrows.down);
    assert_eq!(b.grid_display, arrows.display);
    let palette = theme::palette(Scheme::Black);

    // One face walks the catalogue both ways, wraps in both directions, and keeps the mirror, shared bar, dirty flag and
    // status line in step.
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    let first = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let inks = painted_text_inks(&first);
    assert!(
        inks.iter()
            .any(|(rect, text, _)| text == "1/16" && b.grid_display.contains_rect(*rect)),
        "the well shows sixteenths on a fresh pattern: {inks:?}"
    );
    assert!(
        inks.iter().any(|(rect, text, ink)| text == "1/16"
            && *ink == palette.silkscreen_dim
            && b.grid_display.contains_rect(*rect)),
        "1/16 is the dim default grid: {inks:?}"
    );
    assert!(
        inks.iter().any(|(rect, text, ink)| text == "GRID"
            && *ink == palette.silkscreen_dim
            && b.grid_display.contains_rect(*rect)),
        "the GRID caption is dim in the well: {inks:?}"
    );

    panel.clear_armed_at = Some(std::time::Instant::now());
    panel.dirty = false;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_up.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.pattern.grid, Grid::ThirtySecond);
    assert_eq!(shared.pattern().grid, Grid::ThirtySecond);
    assert!(
        panel.clear_armed_at.is_none(),
        "a grid step spends an armed CLEAR"
    );
    assert!(panel.dirty, "a grid step is a change to save");
    assert_eq!(
        panel.notice.as_ref().map(|(said, _)| said.as_str()),
        Some("16 TO 32 STEPS")
    );
    let second = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(centre_in(
        &painted_text_rects(&second),
        b.grid_display,
        "1/32"
    ));
    let inks = painted_text_inks(&second);
    assert!(
        inks.iter().any(|(rect, text, ink)| text == "1/32"
            && *ink == palette.led_accent
            && b.grid_display.contains_rect(*rect)),
        "off the plain grid, the value turns to the accent ink: {inks:?}"
    );

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_up.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.pattern.grid, Grid::EighthTriplet);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_up.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.pattern.grid,
        Grid::Sixteenth,
        "the up arrow wraps after triplets"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.pattern.grid,
        Grid::EighthTriplet,
        "the down arrow wraps from sixteenths to triplets"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_down.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.pattern.grid, Grid::ThirtySecond);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_down.center(),
        Modifiers::default(),
    );
    assert_eq!(panel.pattern.grid, Grid::Sixteenth);

    // The down arrow shares the transport key's grid change: a shorter bar counts the steps it rests and clamps the
    // selection into the bar that arrives.
    let mut steps = [PatternStep::rest(); acid_core::pattern::PATTERN_SLOTS];
    steps[5] = PatternStep::note(Pitch::A, 1);
    steps[20] = PatternStep::note(Pitch::C, 2);
    shared.set_pattern(Arc::new(Pattern::from_steps_in(Grid::ThirtySecond, steps)));
    panel.pattern = shared.pattern();
    panel.selected = 20;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.grid_down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.pattern.grid,
        Grid::Sixteenth,
        "down steps from thirty-seconds to sixteenths"
    );
    assert!(
        panel.pattern.steps[20].on,
        "the step outside the shorter bar is held, not destroyed"
    );
    assert_eq!(
        panel.notice.as_ref().map(|(said, _)| said.as_str()),
        Some("32 TO 16 STEPS, 1 HELD")
    );
    assert_eq!(
        panel.selected, 15,
        "the selection is pulled into the arriving bar"
    );

    // Every other non-drum face draws the same selector and its arrows step the grid there too.
    for kind in NON_DRUM {
        if matches!(kind, DeviceKind::Acid) {
            continue;
        }
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.grid_up.center(),
            Modifiers::default(),
        );
        assert_eq!(shared.pattern().grid, Grid::ThirtySecond, "{kind:?}");
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.grid_down.center(),
            Modifiers::default(),
        );
        assert_eq!(shared.pattern().grid, Grid::Sixteenth, "{kind:?}");
    }
}

#[test]
fn the_grid_arrows_are_not_learnable_and_show_their_tip() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);

    // Hovering either arrow explains the grid.
    for rect in [b.grid_up, b.grid_down] {
        let seen = hover(&ctx, &mut panel, &shared, design_screen(), rect.center());
        assert!(
            seen.iter()
                .any(|text| text.contains("Sets this pattern's grid")),
            "no GRID tip over {rect:?}: {seen:?}"
        );
    }

    // While LEARN is choosing a control, both arrows do nothing: GRID is not a learn target.
    start_choosing(&ctx, &mut panel, &shared);
    let before = *shared.pattern();
    for rect in [b.grid_up, b.grid_down] {
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            rect.center(),
            Modifiers::default(),
        );
        assert_eq!(panel.learn, Step::Choosing, "GRID arrows are not learnable");
        assert_eq!(
            *shared.pattern(),
            before,
            "and they act on nothing while learning"
        );
    }

    // Nor do they act while listening for a picked target.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.octave_up.center(),
        Modifiers::default(),
    );
    assert!(matches!(
        panel.learn,
        Step::Listening(PerformanceTarget::OctaveUp { .. })
    ));
    for rect in [b.grid_up, b.grid_down] {
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            rect.center(),
            Modifiers::default(),
        );
        assert_eq!(
            *shared.pattern(),
            before,
            "a listening session ignores the GRID arrows"
        );
    }
    stop_learn(&ctx, &mut panel, &shared);
}

#[test]
fn the_grid_well_fits_its_value_and_caption_at_every_scale() {
    let ctx = Context::default();
    for factor in [0.65, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
        let l = layout(window);
        let b = pattern_box::layout(&l, DeviceKind::Acid);
        let well = b.grid_display;
        let (mut panel, shared) = face(DeviceKind::Acid);
        let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        let find = |wanted: &str| {
            placed
                .iter()
                .find(|(rect, text)| text == wanted && well.contains_rect(*rect))
                .map(|(rect, _)| *rect)
                .unwrap_or_else(|| {
                    panic!("at {factor}x the GRID well painted no {wanted:?}: {placed:?}")
                })
        };
        let value = find("1/16");
        let caption = find("GRID");
        assert!(
            well.contains_rect(value),
            "at {factor}x the 1/16 value escapes the well: {value:?} in {well:?}"
        );
        assert!(
            well.contains_rect(caption),
            "at {factor}x the GRID caption escapes the well: {caption:?} in {well:?}"
        );
        assert!(
            !value.intersects(caption),
            "at {factor}x the value and caption overlap: {value:?} and {caption:?}"
        );
    }
}

#[test]
fn the_pattern_box_fits_at_every_scale_and_its_controls_stay_inside_it() {
    let ctx = Context::default();
    for window in [
        Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        design_screen(),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let band = l.perform_top.union(l.perform);
        let rows = ui_layout::knob_rows(l.knobs.area);
        for kind in NON_DRUM {
            let b = pattern_box::layout(&l, kind);
            assert!(
                band.contains_rect(b.outer),
                "{kind:?} at {window:?}: the box escapes the performance band"
            );
            assert!(
                (b.outer.left() - rows.lfo[0].area.left()).abs() < 0.05
                    && (b.outer.width() - rows.lfo[0].area.width()).abs() < 0.05,
                "{kind:?} at {window:?}: the box does not sit under LFO1"
            );
            for rect in [
                b.copy,
                b.paste,
                b.clear,
                b.reset,
                b.grid_selector,
                b.grid_down,
                b.grid_display,
                b.grid_up,
                b.octave_selector,
                b.octave_down,
                b.octave_display,
                b.octave_up,
                b.shuffle,
                b.reverse,
            ] {
                assert!(
                    b.outer.contains_rect(rect),
                    "{kind:?} at {window:?}: a control escapes the box: {rect:?}"
                );
            }
            assert!(!b.shuffle.intersects(b.clear));
            assert!(!b.clear.intersects(b.reverse));
            assert!((b.clear.width() - b.reverse.width()).abs() < 0.05);
            assert!((b.shuffle.left() - b.grid_selector.left()).abs() < 0.05);
            assert!((b.grid_selector.width() - b.octave_selector.width()).abs() < 0.05);
            let other = ui_layout::box_columns(band)[0];
            assert!(
                !b.outer.intersects(other),
                "{kind:?} at {window:?}: the PATTERN box overlaps the DEVICE column"
            );

            let (mut panel, shared) = face(kind);
            let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
            let placed = painted_text_rects(&output);
            for (cell, label) in [
                (b.heading, "PATTERN"),
                (b.copy, "COPY"),
                (b.paste, "PASTE"),
                (b.clear, "CLEAR"),
                (b.grid_display, "GRID"),
                (b.grid_display, "1/16"),
                (b.octave_display, "OCT"),
                (b.octave_display, "+0"),
                (b.reverse, "REVERSE"),
            ] {
                assert!(
                    centre_in(&placed, cell, label),
                    "{kind:?} at {window:?}: {label} does not fit its cell {cell:?}: {placed:?}"
                );
            }
            // SHUFFLE's caption under a 42-design-px dial strip is allowed into the gap at small scales, but must not
            // reach its CLEAR neighbour.
            let gap = theme::GAP * (l.panel.width() / theme::DESIGN_SIZE.x);
            assert!(
                centre_in(&placed, b.shuffle.expand(gap), "SHUFFLE"),
                "{kind:?} at {window:?}: SHUFFLE caption missing"
            );
            let shuffle = placed
                .iter()
                .find(|(_, text)| text == "SHUFFLE")
                .map(|(rect, _)| *rect)
                .expect("SHUFFLE caption");
            let clear = placed
                .iter()
                .find(|(rect, text)| text == "CLEAR" && b.clear.expand(1.0).contains_rect(*rect))
                .map(|(rect, _)| *rect)
                .expect("CLEAR caption");
            assert!(
                !shuffle.intersects(clear),
                "{kind:?} at {window:?}: SHUFFLE caption overlaps CLEAR"
            );
        }
    }
}

#[test]
fn chopper_reset_is_in_the_pattern_box_second_spare_and_only_chopper_paints_it() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Chopper);
    let s = section_box::section(&l, Column::Pattern);
    assert_eq!(
        b.reset, s.spares[2],
        "CHOPPER RESET is the third spare slot"
    );
    assert!((b.reset.left() - s.spares[1].right() - theme::GAP).abs() < 0.05);
    assert!(!b.reset.intersects(s.spares[1]));
    assert_eq!(b.copy, s.spares[0]);
    assert_eq!(b.paste, s.spares[1]);
    assert!(!b.reset.intersects(b.copy));
    assert!(!b.reset.intersects(b.paste));
    let random = random_box::layout(&l, DeviceKind::Chopper);
    assert!(
        !random.outer.contains_rect(b.reset),
        "RESET is not inside the RANDOM box"
    );
    assert!(!b.reset.intersects(random.outer));

    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Chopper);
    let mut scrambled = Pattern::empty_in(Grid::Sixteenth);
    scrambled
        .add_note(Note::new(Pitch::C, 3, 100, false, 2, 1))
        .unwrap();
    shared.set_pattern(Arc::new(scrambled));
    panel.pattern = shared.pattern();
    panel.clear_armed_at = Some(std::time::Instant::now());
    panel.dirty = false;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.reset.center(),
        Modifiers::default(),
    );
    assert_eq!(
        *shared.pattern(),
        acid_core::chopper::play_in_order(Grid::Sixteenth),
        "RESET restores the whole break in order"
    );
    assert!(panel.dirty, "RESET dirties the session");
    assert!(panel.clear_armed_at.is_none(), "RESET disarms CLEAR");

    // CHOPPER paints RESET once, inside the PATTERN box; the other faces paint none of it.
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&output);
    let resets: Vec<Rect> = placed
        .iter()
        .filter(|(_, text)| text == "RESET")
        .map(|(rect, _)| *rect)
        .collect();
    assert_eq!(resets.len(), 1, "CHOPPER paints exactly one RESET key");
    assert!(
        b.reset.expand(1.0).contains_rect(resets[0]),
        "RESET is painted in the PATTERN box's third spare: {:?}",
        resets[0]
    );
    assert!(
        !placed
            .iter()
            .any(|(rect, text)| text == "RESET" && random.outer.intersects(*rect)),
        "random_box paints no RESET"
    );

    for kind in NON_DRUM {
        if matches!(kind, DeviceKind::Chopper) {
            continue;
        }
        let (mut panel, shared) = face(kind);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert!(
            !painted_text_rects(&output)
                .iter()
                .any(|(_, text)| text == "RESET"),
            "{kind:?}: only the CHOPPER paints RESET"
        );
    }
}

#[test]
fn the_drum_pattern_box_spans_its_top_row_and_edits_hit_masks() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Drums);
    let s = section_box::section_in(acid_app::ui::layout::drum_boxes(&l), Column::Pattern);
    assert_eq!(b.copy, s.spares[0], "COPY is the first heading spare");
    assert_eq!(b.paste, s.spares[1], "PASTE is the second heading spare");
    assert_eq!(b.grid_selector, s.main_top, "GRID spans the full top row");
    assert_eq!(
        b.octave_selector,
        Rect::NOTHING,
        "DRUMS has no OCT selector"
    );
    assert_eq!(b.octave_up, Rect::NOTHING);
    assert_eq!(b.octave_down, Rect::NOTHING);
    assert_eq!(b.octave_display, Rect::NOTHING);
    assert_eq!(
        b.shuffle.left(),
        b.grid_selector.left(),
        "SHUFFLE's dial edge starts at GRID's left edge"
    );
    assert!(b.outer.contains_rect(b.clear));
    assert!(b.outer.contains_rect(b.reverse));

    let (mut panel, shared) = face(DeviceKind::Drums);
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    pattern.steps[0].hit(Drum::Kick, false);
    pattern.steps[0].hit(Drum::Snare, true);
    shared.set_pattern(Arc::new(pattern));
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&output);
    for (cell, label) in [
        (b.heading, "PATTERN"),
        (b.copy, "COPY"),
        (b.paste, "PASTE"),
        (b.clear, "CLEAR"),
        (b.reverse, "REVERSE"),
        (b.grid_display, "GRID"),
        (b.grid_display, "1/16"),
    ] {
        assert!(
            centre_in(&placed, cell, label),
            "DRUMS: {label} does not fit its cell {cell:?}: {placed:?}"
        );
    }
    assert!(
        !placed
            .iter()
            .any(|(rect, text)| text == "OCT" && b.outer.intersects(*rect)),
        "DRUMS paints no OCT caption: {placed:?}"
    );

    // COPY encodes the hit masks and accents, and makes PASTE available.
    let _ = click_at(&ctx, &mut panel, &shared, b.copy.center());
    assert!(panel.clipboard_has_pattern, "COPY makes PASTE available");
    assert_eq!(
        panel.notice.as_ref().map(|(said, _)| said.as_str()),
        Some("copied A1")
    );
    let text = panel
        .copy_text
        .as_ref()
        .expect("copy_text cached")
        .2
        .clone();
    match acid_app::clipboard::decode(&text).expect("a clipboard payload") {
        acid_app::clipboard::Clip::Pattern {
            pattern: copied,
            from,
        } => {
            assert_eq!(from.as_deref(), Some("A1"));
            assert!(copied.steps[0].is_hit(Drum::Kick));
            assert!(
                copied.steps[0].is_accented(Drum::Snare),
                "the clipboard carries the hit accents"
            );
        }
    }
    let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let pasted = click_at(&ctx, &mut panel, &shared, b.paste.center());
    assert!(
        asked_for_paste(&pasted),
        "PASTE requests a paste once the clipboard holds a pattern"
    );

    // CLEAR still takes two clicks and empties the hit masks.
    let _ = click_at(&ctx, &mut panel, &shared, b.clear.center());
    assert!(panel.clear_armed_at.is_some(), "first CLEAR click arms");
    assert!(
        Drum::ALL
            .iter()
            .any(|drum| shared.pattern().steps[0].is_hit(*drum)),
        "one click does not empty the grid"
    );
    let _ = click_at(&ctx, &mut panel, &shared, b.clear.center());
    assert!(
        !shared
            .pattern()
            .steps
            .iter()
            .any(|step| Drum::ALL.iter().any(|drum| step.is_hit(*drum))),
        "second CLEAR click empties every hit"
    );

    // REVERSE asks the rack for the drum device's direction.
    panel.transport_request = None;
    let _ = click_at(&ctx, &mut panel, &shared, b.reverse.center());
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Reverse(true)),
        "REVERSE asks the rack to run the drum machine backwards"
    );

    // SHUFFLE turns the device's swing from inside the PATTERN box.
    let at = b.shuffle.center();
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![
            eframe::egui::Event::PointerMoved(at),
            press(at, Modifiers::default()),
        ],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![eframe::egui::Event::PointerMoved(
            at - eframe::egui::vec2(0.0, 30.0),
        )],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![release(at - eframe::egui::vec2(0.0, 30.0))],
    );
    assert!(
        shared.swing.get() > 0.0,
        "SHUFFLE in the drum PATTERN box moves the device's swing"
    );
}

#[test]
fn shuffle_takes_the_hand_during_a_capturing_recording_pass() {
    use acid_app::automation::{AutomationTarget, DeviceOverrides, ShownAutomation};
    use acid_app::record::Phase;

    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let at = b.shuffle.center();

    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    panel.automation = ShownAutomation {
        device: DeviceOverrides {
            swing: Some(0.2),
            ..Default::default()
        },
        ..Default::default()
    };
    panel.record.phase = Phase::Recording;
    panel.record.targets.song = true;
    panel.record.targets.clip = false;
    panel.record.arms_mut(1).auto = true;
    assert_eq!(shared.swing.get(), 0.0, "manual base starts at zero");
    run_in(&ctx, design_screen(), &mut panel, &shared, vec![]);
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![
            eframe::egui::Event::PointerMoved(at),
            press(at, Modifiers::default()),
        ],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![eframe::egui::Event::PointerMoved(
            at - eframe::egui::vec2(0.0, 30.0),
        )],
    );
    assert!(
        (shared.swing.get() - (0.2 + 30.0 / 180.0)).abs() < 0.03,
        "SHUFFLE took over from the lane's 0.2: {}",
        shared.swing.get()
    );
    assert_eq!(
        panel.automation_touch,
        Some(AutomationTarget::Swing { device: 1 })
    );
    assert!(panel.dirty);
    let written = shared.swing.get();
    run_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        vec![release(at - eframe::egui::vec2(0.0, 30.0))],
    );
    assert_eq!(panel.automation_touch, None);
    assert!((shared.swing.get() - written).abs() < 1e-6);

    // Outside a capturing pass — here merely Armed — the automated SHUFFLE refuses the hand again.
    let (mut armed_panel, armed_shared) = face(DeviceKind::Acid);
    armed_panel.automation = ShownAutomation {
        device: DeviceOverrides {
            swing: Some(0.2),
            ..Default::default()
        },
        ..Default::default()
    };
    armed_panel.record.phase = Phase::Armed;
    armed_panel.record.targets.song = true;
    armed_panel.record.arms_mut(1).auto = true;
    let ctx = Context::default();
    run_in(
        &ctx,
        design_screen(),
        &mut armed_panel,
        &armed_shared,
        vec![],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut armed_panel,
        &armed_shared,
        vec![
            eframe::egui::Event::PointerMoved(at),
            press(at, Modifiers::default()),
        ],
    );
    run_in(
        &ctx,
        design_screen(),
        &mut armed_panel,
        &armed_shared,
        vec![eframe::egui::Event::PointerMoved(
            at - eframe::egui::vec2(0.0, 30.0),
        )],
    );
    assert_eq!(armed_shared.swing.get(), 0.0, "Armed still refuses");
    assert_eq!(armed_panel.automation_touch, None);
    assert!(!armed_panel.dirty);
}
