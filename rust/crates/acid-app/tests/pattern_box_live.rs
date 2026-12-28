//! The `PATTERN` box in the performance band, driven through `draw_panel` on every non-drum face.
//!
//! The box sits under `LFO1`, holds `CLEAR` in its first heading spare slot, `OCT -`/well/`OCT +` across its top row
//! and `SHUFFLE`/`REVERSE` across its bottom row; `DRUMS` has none.

use std::sync::Arc;

use acid_app::device::DeviceKind;
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::learn::Step;
use acid_app::ui::section_box::{self, Column};
use acid_app::ui::{
    PanelState, boxed, layout as ui_layout, pattern_box, random_box, theme, transport,
};
use acid_core::pattern::{Grid, Note, Pattern, Step as PatternStep};
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Modifiers, Pos2, Rect};

mod common;
use common::*;

/// Every non-drum face draws the three-box band.
const NON_DRUM: [DeviceKind; 8] = [
    DeviceKind::Acid,
    DeviceKind::Sampler,
    DeviceKind::PolySampler,
    DeviceKind::Fm,
    DeviceKind::Juno,
    DeviceKind::Tx81z,
    DeviceKind::RePlayer,
    DeviceKind::Chopper,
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

/// The centre of the transport row's `LEARN` key.
fn learn_centre() -> Pos2 {
    transport::cell(layout(design_screen()).transport, transport::Cell::Learn).center()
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
fn the_pattern_box_is_painted_in_the_middle_column_and_absent_on_drums() {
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
    assert_eq!(
        pattern_box::layout(&l, DeviceKind::Drums).outer,
        Rect::NOTHING
    );
    let s = section_box::section(&l, Column::Pattern);
    let placed = painted_text_rects(&output);
    assert!(
        !placed
            .iter()
            .any(|(rect, text)| text == "PATTERN" && s.outer.intersects(*rect)),
        "DRUMS paints no PATTERN box title"
    );
    assert!(
        !painted_strokes(&output).iter().any(|(rect, stroke)| {
            stroke.color == border
                && (rect.min - s.outer.min).length() < 0.5
                && (rect.max - s.outer.max).length() < 0.5
        }),
        "DRUMS paints no PATTERN border"
    );
}

#[test]
fn clear_sits_in_the_first_spare_slot_nudged_right_and_takes_two_clicks() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    assert!((b.clear.left() - s.spares[0].left() - 4.0).abs() < 0.05);
    assert!((b.clear.width() - s.spares[0].width()).abs() < 0.05);
    assert!((b.clear.height() - s.spares[0].height()).abs() < 0.05);
    assert!(s.heading.contains_rect(b.clear));
    assert!(b.clear.left() > s.spares[0].left() && b.clear.right() < s.heading.right());
    let lfo = boxed::rects(ui_layout::knob_rows(l.knobs.area).lfo[0].area).extras[0];
    assert!((b.clear.width() - lfo.width()).abs() < 0.05);
    assert!((b.clear.height() - lfo.height()).abs() < 0.05);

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
}

#[test]
fn the_octave_cells_transpose_and_the_readout_tracks_the_median_note() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    let top = section_box::cells(s.main_top, 3);
    assert_eq!(b.octave_down, top[0]);
    assert_eq!(b.octave_readout, top[1]);
    assert_eq!(b.octave_up, top[2]);

    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        shared.set_pattern(Arc::new(pattern_at_octave_one(kind)));
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(centre_in(&placed, b.octave_down, "OCT -"), "{kind:?}");
        assert!(centre_in(&placed, b.octave_up, "OCT +"), "{kind:?}");
        assert!(
            centre_in(&placed, b.octave_readout, "+1"),
            "{kind:?}: the well shows the pattern's median octave: {placed:?}"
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
            centre_in(&placed, b.octave_readout, "+2"),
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
            centre_in(&placed, b.octave_readout, "+1"),
            "{kind:?}: moving back restores the readout"
        );
    }
}

#[test]
fn shuffle_is_in_the_bottom_row_and_writes_the_swing() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Acid);
    let s = section_box::section(&l, Column::Pattern);
    assert_eq!(b.shuffle, section_box::cells(s.main_bottom, 2)[0]);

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
    let bottom = section_box::cells(s.main_bottom, 2);
    assert_eq!(b.reverse.left(), bottom[1].left());
    assert!((b.reverse.width() - bottom[1].width()).abs() < 0.05);
    assert!((b.reverse.height() - s.main_top.height()).abs() < 0.05);
    assert!((b.reverse.center().y - s.main_bottom.center().y).abs() < 0.05);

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
                b.clear,
                b.reset,
                b.octave_down,
                b.octave_readout,
                b.octave_up,
                b.shuffle,
                b.reverse,
            ] {
                assert!(
                    b.outer.contains_rect(rect),
                    "{kind:?} at {window:?}: a control escapes the box: {rect:?}"
                );
            }
            assert!(!b.shuffle.intersects(b.reverse));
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
                (b.clear, "CLEAR"),
                (b.octave_down, "OCT -"),
                (b.octave_up, "OCT +"),
                (b.shuffle, "SHUFFLE"),
                (b.reverse, "REVERSE"),
            ] {
                assert!(
                    centre_in(&placed, cell, label),
                    "{kind:?} at {window:?}: {label} does not fit its cell {cell:?}: {placed:?}"
                );
            }
        }
    }
}

#[test]
fn chopper_reset_is_in_the_pattern_box_second_spare_and_only_chopper_paints_it() {
    let l = layout(design_screen());
    let b = pattern_box::layout(&l, DeviceKind::Chopper);
    let s = section_box::section(&l, Column::Pattern);
    assert!(
        (b.reset.left() - s.spares[1].left() - 4.0).abs() < 0.05,
        "CHOPPER RESET is the DEST spare slot, nudged right with CLEAR"
    );
    assert!((b.reset.width() - s.spares[1].width()).abs() < 0.05);
    assert!((b.reset.height() - s.spares[1].height()).abs() < 0.05);
    assert!(s.heading.contains_rect(b.reset));
    assert!((b.reset.left() - b.clear.right() - theme::GAP).abs() < 0.05);
    assert!(!b.reset.intersects(b.clear));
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
        "RESET is painted in the PATTERN box's second spare: {:?}",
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
fn unlit_small_boxed_keys_wear_a_one_pixel_outline() {
    let ctx = Context::default();
    let l = layout(design_screen());
    for (kind, rect) in [
        (
            DeviceKind::Acid,
            pattern_box::layout(&l, DeviceKind::Acid).clear,
        ),
        (
            DeviceKind::Chopper,
            pattern_box::layout(&l, DeviceKind::Chopper).reset,
        ),
    ] {
        let (mut panel, shared) = face(kind);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert!(
            painted_strokes(&output).iter().any(|(drawn, stroke)| {
                stroke.width == 1.0
                    && stroke.color == theme::BLACK.silkscreen_dim
                    && (drawn.min - rect.min).length() < 0.5
                    && (drawn.max - rect.max).length() < 0.5
            }),
            "{kind:?}: the unlit spare key wears a 1 px silkscreen edge"
        );
    }
}
