//! The `DEVICE` box and its BARS-style transpose selector, driven through `draw_panel` on every non-drum face.
//!
//! The box sits under `ADSR`; its top row holds the face's heading button on the left (on the faces that have one) and
//! the transpose selector right-aligned, and its bottom row holds the face's own keys; `DRUMS` has none.

use acid_app::device::DeviceKind;
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::bottom_row;
use acid_app::ui::layout::layout;
use acid_app::ui::learn::Step;
use acid_app::ui::section_box::{self, Column};
use acid_app::ui::{
    PanelState, arrow_selector, device_box, pattern_box, random_box, theme, transport,
};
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
fn the_device_box_is_painted_in_the_left_column_and_absent_on_drums() {
    let l = layout(design_screen());
    let border = theme::BLACK.silkscreen.gamma_multiply(0.7);
    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let b = device_box::layout(&l, kind);
        let s = section_box::section(&l, Column::Device);
        assert_eq!(b.outer, s.outer);
        assert!((b.outer.left() - 16.0).abs() < 0.05);
        assert!((b.outer.right() - 328.0).abs() < 0.05);
        assert!((b.outer.top() - 499.0).abs() < 0.05);
        assert!((b.outer.bottom() - 611.0).abs() < 0.05);
        assert!(
            painted_strokes(&output).iter().any(|(rect, stroke)| {
                stroke.color == border
                    && (rect.min - b.outer.min).length() < 0.5
                    && (rect.max - b.outer.max).length() < 0.5
            }),
            "{kind:?}: no border painted at the DEVICE box"
        );
        let placed = painted_text_rects(&output);
        let title = placed
            .iter()
            .find(|(rect, text)| text == "DEVICE" && b.heading.contains_rect(*rect))
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("{kind:?}: no DEVICE title in the box heading"));
        assert!(
            title.center().x < b.outer.center().x && title.center().y < b.outer.center().y,
            "{kind:?}: DEVICE title is not in the top-left corner"
        );
    }

    let (mut panel, shared) = face(DeviceKind::Drums);
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let b = device_box::layout(&l, DeviceKind::Drums);
    let s = section_box::section_in(acid_app::ui::layout::drum_boxes(&l), Column::Device);
    assert_eq!(b.outer, s.outer);
    assert!((b.outer.left() - 16.0).abs() < 0.05);
    assert!((b.outer.right() - 328.0).abs() < 0.05);
    assert!((b.outer.top() - 499.0).abs() < 0.05);
    assert!((b.outer.bottom() - 611.0).abs() < 0.05);
    assert!(
        painted_strokes(&output).iter().any(|(rect, stroke)| {
            stroke.color == border
                && (rect.min - b.outer.min).length() < 0.5
                && (rect.max - b.outer.max).length() < 0.5
        }),
        "DRUMS paints the DEVICE border in the drum band"
    );
    let placed = painted_text_rects(&output);
    let title = placed
        .iter()
        .find(|(rect, text)| text == "DEVICE" && b.heading.contains_rect(*rect))
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("DRUMS: no DEVICE title in the box heading"));
    assert!(
        title.center().x < b.outer.center().x && title.center().y < b.outer.center().y,
        "DRUMS: DEVICE title is not in the top-left corner"
    );
}

#[test]
fn the_patch_heading_sits_in_the_top_row_and_opens_the_card() {
    let l = layout(design_screen());
    let s = section_box::section(&l, Column::Device);
    let b = device_box::layout(&l, DeviceKind::Fm);
    assert!((b.patch.left() - s.main_top.left()).abs() < 0.05);
    assert!((b.patch.top() - s.main_top.top()).abs() < 0.05);
    assert!((b.patch.height() - s.main_top.height()).abs() < 0.05);
    assert!((b.patch.center().y - s.main_top.center().y).abs() < 0.05);
    assert!((b.patch.right() - b.trans.left() + acid_app::ui::theme::GAP).abs() < 0.05);

    for kind in [
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
        DeviceKind::RePlayer,
        DeviceKind::Chopper,
    ] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let b = device_box::layout(&l, kind);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            placed
                .iter()
                .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
            "{kind:?}: the patch/sample/break heading paints its name inside the patch cell"
        );
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.patch.center(),
            Modifiers::default(),
        );
        match kind {
            DeviceKind::Sampler | DeviceKind::PolySampler => {
                assert!(
                    panel.sampler_card,
                    "{kind:?}: the heading opens the sampler card"
                );
            }
            DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => {
                assert!(
                    panel.patch_card.open,
                    "{kind:?}: the heading opens the patch card"
                );
                assert_eq!(panel.patch_card.scroll, 0);
            }
            DeviceKind::RePlayer => {
                assert!(panel.replayer_card, "the heading opens the sample card");
            }
            DeviceKind::Chopper => {
                assert!(panel.chopper_card, "the heading opens the break card");
            }
            DeviceKind::Acid | DeviceKind::Drums => unreachable!(),
        }
    }

    // The acid has no heading button there: the cell is open and a click on it opens nothing.
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let b = device_box::layout(&l, DeviceKind::Acid);
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&output);
    assert!(
        !placed.iter().any(|(rect, _)| b.patch.contains_rect(*rect)),
        "the acid paints no heading in the DEVICE patch cell"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.patch.center(),
        Modifiers::default(),
    );
    assert!(!panel.patch_card.open);
    assert!(!panel.sampler_card);
    assert!(!panel.replayer_card);
    assert!(!panel.chopper_card);
}

#[test]
fn the_transpose_selector_is_right_aligned_in_the_top_row() {
    let l = layout(design_screen());
    let s = section_box::section(&l, Column::Device);
    for kind in NON_DRUM {
        let b = device_box::layout(&l, kind);
        assert!(
            (b.trans.width() - 100.0).abs() < 0.05,
            "{kind:?}: BARS selector width"
        );
        assert!((b.trans.height() - s.main_top.height()).abs() < 0.05);
        assert!((b.trans.right() - s.inner.right()).abs() < 0.05);
        assert!((b.trans.top() - s.main_top.top()).abs() < 0.05);
        assert!((b.trans.center().y - s.main_top.center().y).abs() < 0.05);
        let arrows = arrow_selector::layout(b.trans);
        assert_eq!(b.trans_up, arrows.up);
        assert_eq!(b.trans_down, arrows.down);
        assert_eq!(b.trans_display, arrows.display);
        assert!(!b.patch.intersects(b.trans));
    }
}

#[test]
fn the_transpose_well_shows_the_signed_value_and_the_arrows_dispatch_requests() {
    let l = layout(design_screen());
    let b = device_box::layout(&l, DeviceKind::Acid);
    for kind in NON_DRUM {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.trans_display, "+0"),
            "{kind:?}: the well prints the signed value at zero"
        );
        assert!(
            centre_in(&placed, b.trans_display, "TR"),
            "{kind:?}: the well prints TR"
        );
        let colours = painted_text_colours(&output);
        assert!(
            colours
                .iter()
                .any(|(text, colour)| text == "+0" && *colour == theme::BLACK.silkscreen_dim),
            "{kind:?}: the zero value is dim"
        );
        assert!(
            colours
                .iter()
                .any(|(text, colour)| text == "TR" && *colour == theme::BLACK.silkscreen_dim),
            "{kind:?}: TR is dim"
        );

        shared.set_transpose(2);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.trans_display, "+2"),
            "{kind:?}: the well follows the device's transpose"
        );
        let colours = painted_text_colours(&output);
        assert!(
            colours
                .iter()
                .any(|(text, colour)| text == "+2" && *colour == theme::BLACK.led_accent),
            "{kind:?}: a non-zero transpose is in the accent ink"
        );
        shared.set_transpose(0);

        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.trans_up.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.transport_request,
            Some(transport::Request::Transpose(1)),
            "{kind:?}: the up arrow asks the rack for +1"
        );
        assert_eq!(
            shared.transpose(),
            0,
            "{kind:?}: the arrow is a request, not a direct write"
        );
        assert!(!panel.dirty, "{kind:?}: transpose is not saved");

        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.trans_down.center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.transport_request,
            Some(transport::Request::Transpose(-1)),
            "{kind:?}: the down arrow asks the rack for -1"
        );
    }
}

#[test]
fn the_transpose_arrows_learn_transpose_up_and_down_and_explain_themselves() {
    let l = layout(design_screen());
    let b = device_box::layout(&l, DeviceKind::Acid);
    let device = DeviceScope::Device(1);
    let (mut panel, shared) = face(DeviceKind::Acid);
    let ctx = Context::default();
    let _ = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);

    // Both arrows carry the pick outline while a learn is choosing.
    start_choosing(&ctx, &mut panel, &shared);
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let strokes = painted_strokes(&output);
    for rect in [b.trans_up, b.trans_down] {
        assert!(
            strokes.iter().any(|(outline, stroke)| {
                stroke.color == theme::BLACK.learn_target && outline.contains(rect.center())
            }),
            "the arrow at {rect:?} wears the learn outline"
        );
    }

    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.trans_up.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::TransposeUp { device })
    );
    assert_eq!(
        panel.transport_request, None,
        "picking does not step the transpose"
    );
    stop_learn(&ctx, &mut panel, &shared);

    start_choosing(&ctx, &mut panel, &shared);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.trans_down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::TransposeDown { device })
    );
    stop_learn(&ctx, &mut panel, &shared);

    // Each arrow explains what it does.
    let up = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        b.trans_up.center(),
    );
    assert!(
        up.iter()
            .any(|line| line.contains("Moves this device up a semitone")),
        "the up arrow has its transpose tip: {up:?}"
    );
    let down = hover(
        &ctx,
        &mut panel,
        &shared,
        design_screen(),
        b.trans_down.center(),
    );
    assert!(
        down.iter()
            .any(|line| line.contains("Moves this device down a semitone")),
        "the down arrow has its transpose tip: {down:?}"
    );
}

#[test]
fn the_device_box_fits_at_every_scale_and_clears_its_neighbours() {
    let ctx = Context::default();
    for window in [
        Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(700.0, 400.0)),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 0.65),
        design_screen(),
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * 1.6),
    ] {
        let l = layout(window);
        let band = l.perform_top.union(l.perform);
        let rows = acid_app::ui::layout::knob_rows(l.knobs.area);
        for kind in NON_DRUM {
            let b = device_box::layout(&l, kind);
            assert!(
                band.contains_rect(b.outer),
                "{kind:?} at {window:?}: the box escapes the performance band"
            );
            assert!(
                (b.outer.left() - rows.env.area.left()).abs() < 0.05
                    && (b.outer.width() - rows.env.area.width()).abs() < 0.05,
                "{kind:?} at {window:?}: the box does not sit under ADSR"
            );
            for rect in [
                b.heading,
                b.patch,
                b.main_top,
                b.main_bottom,
                b.trans,
                b.trans_up,
                b.trans_down,
                b.trans_display,
            ] {
                assert!(
                    b.outer.contains_rect(rect),
                    "{kind:?} at {window:?}: a control escapes the box: {rect:?}"
                );
            }
            assert!((b.patch.top() - b.main_top.top()).abs() < 0.05);
            assert!((b.trans.top() - b.main_top.top()).abs() < 0.05);
            assert!(!b.patch.intersects(b.trans));
            assert!(!b.trans_up.intersects(b.trans_down));
            assert!(!b.trans_up.intersects(b.trans_display));
            assert!(!b.outer.intersects(pattern_box::layout(&l, kind).outer));
            assert!(!b.outer.intersects(random_box::layout(&l, kind).outer));

            let (mut panel, shared) = face(kind);
            let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
            let placed = painted_text_rects(&output);
            for (cell, label) in [
                (b.heading, "DEVICE"),
                (b.trans_display, "TR"),
                (b.trans_display, "+0"),
            ] {
                assert!(
                    centre_in(&placed, cell, label),
                    "{kind:?} at {window:?}: {label} does not fit its cell {cell:?}: {placed:?}"
                );
            }
            match kind {
                DeviceKind::Sampler | DeviceKind::PolySampler => {
                    assert!(
                        placed
                            .iter()
                            .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
                        "{kind:?} at {window:?}: the patch heading does not fit its cell"
                    );
                    let cells = device_box::key_cells(&b, 2);
                    for (cell, label) in [(cells[0], "TAPE"), (cells[1], "LIVE")] {
                        assert!(
                            centre_in(&placed, cell, label),
                            "{kind:?} at {window:?}: {label} does not fit its key cell {cell:?}"
                        );
                    }
                }
                DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy => {
                    assert!(
                        placed
                            .iter()
                            .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
                        "{kind:?} at {window:?}: the patch heading does not fit its cell"
                    )
                }
                DeviceKind::Acid => assert!(
                    !placed.iter().any(|(rect, _)| b.patch.contains_rect(*rect)),
                    "the acid paints no heading in the DEVICE patch cell"
                ),
                DeviceKind::RePlayer => {
                    assert!(
                        placed
                            .iter()
                            .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
                        "RE-PLAYER at {window:?}: the sample heading does not fit its cell"
                    );
                    let cells = device_box::key_cells(&b, 4);
                    for (cell, label) in [
                        (cells[0], "REPITCH"),
                        (cells[1], "RESTART"),
                        (cells[2], "TAPE"),
                        (cells[3], "LIVE"),
                    ] {
                        assert!(
                            centre_in(&placed, cell, label),
                            "RE-PLAYER at {window:?}: {label} does not fit its key cell {cell:?}"
                        );
                    }
                }
                DeviceKind::Chopper => {
                    assert!(
                        placed
                            .iter()
                            .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
                        "CHOPPER at {window:?}: the break heading does not fit its cell"
                    );
                    let cells = device_box::key_cells(&b, 2);
                    for (cell, label) in [(cells[0], "SPEED"), (cells[1], "HI-Q")] {
                        assert!(
                            centre_in(&placed, cell, label),
                            "CHOPPER at {window:?}: {label} does not fit its key cell {cell:?}"
                        );
                    }
                }
                DeviceKind::Drums => unreachable!(),
            }
        }
    }
}

#[test]
fn sampler_and_poly_sampler_stretch_and_quality_work_and_learn_from_device_key_cells() {
    let l = layout(design_screen());
    let device = DeviceScope::Device(1);
    let ctx = Context::default();
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
        let b = device_box::layout(&l, kind);
        let cells = device_box::key_cells(&b, 2);
        assert_eq!(
            cells[0],
            acid_app::ui::sample_stretch::stretch_cell(&l, kind)
        );
        assert_eq!(
            cells[1],
            acid_app::ui::sample_stretch::quality_cell(&l, kind)
        );

        let (mut panel, shared) = face(kind);
        run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        assert!(!shared.stretch(), "{kind:?}: STRETCH starts off");
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells[0].center(),
            Modifiers::default(),
        );
        assert!(
            shared.stretch(),
            "{kind:?}: STRETCH toggles from its DEVICE cell"
        );
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells[0].center(),
            Modifiers::default(),
        );
        assert!(!shared.stretch(), "{kind:?}: STRETCH toggles back");

        let live = shared.stretch_live();
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells[1].center(),
            Modifiers::default(),
        );
        assert_eq!(
            shared.stretch_live(),
            !live,
            "{kind:?}: QUALITY toggles from its DEVICE cell"
        );

        start_choosing(&ctx, &mut panel, &shared);
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            cells[0].center(),
            Modifiers::default(),
        );
        assert_eq!(
            panel.learn,
            Step::Listening(PerformanceTarget::Stretch { device }),
            "{kind:?}: STRETCH learns its shared target from the DEVICE cell"
        );
        stop_learn(&ctx, &mut panel, &shared);
    }
}

#[test]
fn chopper_keys_work_and_learn_from_device_key_cells() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::ui::chopper_panel;

    let l = layout(design_screen());
    let device = DeviceScope::Device(1);
    let ctx = Context::default();
    let kind = DeviceKind::Chopper;
    let b = device_box::layout(&l, kind);
    let cells = device_box::key_cells(&b, 2);
    assert_eq!(cells[0], chopper_panel::stretch_cell(&l, kind));
    assert_eq!(cells[1], chopper_panel::quality_cell(&l, kind));

    let (mut panel, shared) = face(kind);
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(!shared.chopper_stretch(), "CHOPPER STRETCH starts off");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[0].center(),
        Modifiers::default(),
    );
    assert!(
        shared.chopper_stretch(),
        "STRETCH toggles from its DEVICE cell"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[0].center(),
        Modifiers::default(),
    );
    assert!(!shared.chopper_stretch(), "STRETCH toggles back");

    assert!(!shared.chopper_live(), "CHOPPER quality starts on HI-Q");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[1].center(),
        Modifiers::default(),
    );
    assert!(
        shared.chopper_live(),
        "QUALITY toggles from its DEVICE cell"
    );

    start_choosing(&ctx, &mut panel, &shared);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[0].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(ChopperControl::Stretch.learn_target(device)),
        "CHOPPER STRETCH learns its target from the DEVICE cell"
    );
    stop_learn(&ctx, &mut panel, &shared);
}

#[test]
fn replayer_keys_work_and_learn_from_device_key_cells() {
    use acid_app::replayer_control::RePlayerControl;
    use acid_app::ui::replayer_panel;

    let l = layout(design_screen());
    let device = DeviceScope::Device(1);
    let ctx = Context::default();
    let kind = DeviceKind::RePlayer;
    let b = device_box::layout(&l, kind);
    let cells = device_box::key_cells(&b, 4);
    assert_eq!(cells[0], replayer_panel::repitch_rect(&l, kind));
    assert_eq!(cells[1], replayer_panel::restart_rect(&l, kind));
    assert_eq!(cells[2], replayer_panel::stretch_rect(&l, kind));
    assert_eq!(cells[3], replayer_panel::quality_rect(&l, kind));

    let (mut panel, shared) = face(kind);
    run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    assert!(shared.replayer_repitch(), "REPITCH starts lit");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[0].center(),
        Modifiers::default(),
    );
    assert!(
        !shared.replayer_repitch(),
        "REPITCH toggles from its DEVICE cell"
    );
    assert!(shared.replayer_restart(), "RESTART starts lit");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[1].center(),
        Modifiers::default(),
    );
    assert!(
        !shared.replayer_restart(),
        "RESTART toggles from its DEVICE cell"
    );
    assert!(!shared.stretch(), "STRETCH starts off");
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[2].center(),
        Modifiers::default(),
    );
    assert!(shared.stretch(), "STRETCH toggles from its DEVICE cell");
    let live = shared.stretch_live();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[3].center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.stretch_live(),
        !live,
        "QUALITY toggles from its DEVICE cell"
    );

    for (cell, control) in [
        (cells[0], RePlayerControl::Repitch),
        (cells[1], RePlayerControl::Restart),
    ] {
        start_choosing(&ctx, &mut panel, &shared);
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
            Step::Listening(control.learn_target(device)),
            "RE-PLAYER {control:?} learns from its DEVICE cell"
        );
        stop_learn(&ctx, &mut panel, &shared);
    }
    start_choosing(&ctx, &mut panel, &shared);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cells[2].center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::Stretch { device }),
        "RE-PLAYER STRETCH learns the shared target"
    );
    stop_learn(&ctx, &mut panel, &shared);
}

#[test]
fn the_drum_device_box_carries_the_kit_picker_and_transpose_selector() {
    let l = layout(design_screen());
    let b = device_box::layout(&l, DeviceKind::Drums);
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    let name = shared.kit().name.clone();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let placed = painted_text_rects(&output);
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == &name && b.patch.expand(1.0).contains_rect(*rect)),
        "the kit picker shows the current kit {name:?}: {placed:?}"
    );
    assert!(
        placed
            .iter()
            .any(|(rect, text)| text == "TR" && b.trans_display.expand(1.0).contains_rect(*rect)),
        "the TR well is painted: {placed:?}"
    );

    // The kit picker opens the kit browser.
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.patch.center(),
        Modifiers::default(),
    );
    assert!(
        panel.kits.open,
        "clicking the kit picker opens the kit browser"
    );

    // It is not learnable: a click while choosing picks nothing.
    panel.kits.open = false;
    start_choosing(&ctx, &mut panel, &shared);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.patch.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Choosing,
        "the kit picker is not a learn target"
    );
    panel.kits.open = false;
    stop_learn(&ctx, &mut panel, &shared);

    // The transpose arrows work and still pick TransposeUp/Down in learn mode.
    panel.transport_request = None;
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.trans_up.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Transpose(1)),
        "the drum TR up arrow moves the device a semitone"
    );
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.trans_down.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.transport_request,
        Some(transport::Request::Transpose(-1)),
        "the drum TR down arrow moves the device down a semitone"
    );

    start_choosing(&ctx, &mut panel, &shared);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        b.trans_up.center(),
        Modifiers::default(),
    );
    assert_eq!(
        panel.learn,
        Step::Listening(PerformanceTarget::TransposeUp {
            device: DeviceScope::Device(1),
        }),
        "the drum TR up arrow teaches TransposeUp"
    );
    stop_learn(&ctx, &mut panel, &shared);
}

#[test]
fn the_device_face_keys_bottom_align_with_the_section_spares_and_the_bottom_row() {
    for factor in [0.65, 1.0, 1.6] {
        let screen = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
        let l = layout(screen);
        let band = acid_app::ui::layout::drum_boxes(&l);
        let unit = band.height() / acid_app::ui::layout::PERFORM_BAND_HEIGHT;
        let spare = section_box::section_in(band, Column::Pattern).spares[0];
        let lfo_extras =
            acid_app::ui::boxed::rects(acid_app::ui::layout::knob_rows(l.knobs.area).lfo[0].area)
                .extras[0];
        assert!(
            (lfo_extras.height() - 18.0 * unit).abs() < 0.05,
            "the LFO spare keeps its 18 design px height at {factor}x"
        );
        let lfo_box = acid_app::ui::layout::knob_rows(l.knobs.area).lfo[0].area;
        assert!(
            (lfo_box.bottom() - lfo_extras.bottom() - 4.0 * unit).abs() < 0.05,
            "the LFO spare keeps its 4 design px bottom inset at {factor}x"
        );
        assert!(
            (lfo_extras.height() - spare.height()).abs() < 0.05,
            "the section spare keeps the same 18 px height as the LFO spare at {factor}x"
        );
        for (kind, count) in [
            (DeviceKind::Sampler, 2),
            (DeviceKind::PolySampler, 2),
            (DeviceKind::RePlayer, 4),
            (DeviceKind::Chopper, 2),
        ] {
            let b = device_box::layout(&l, kind);
            for key in device_box::key_cells(&b, count) {
                assert!(
                    (key.bottom() - (b.outer.bottom() - 10.0 * unit)).abs() < 0.05,
                    "{kind:?} at {factor}x: device key bottom {} is not 10 design px above the outer bottom {}",
                    key.bottom(),
                    b.outer.bottom()
                );
                assert!(
                    (key.bottom() - spare.bottom()).abs() < 0.05,
                    "{kind:?} at {factor}x: device key bottom does not align with the section spare"
                );
            }
        }
    }
}
