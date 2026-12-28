//! The `DEVICE` box and its BARS-style transpose selector, driven through `draw_panel` on the switched faces.
//!
//! The box sits under `ADSR`, holds the face's heading button in its left bottom corner (on the faces that have one)
//! and the transpose selector right-aligned in the bottom row; `DRUMS` has none and the transport row keeps its old
//! transpose and reverse cells.

use acid_app::device::DeviceKind;
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::layout::layout;
use acid_app::ui::learn::Step;
use acid_app::ui::section_box::{self, Column};
use acid_app::ui::{
    PanelState, arrow_selector, device_box, pattern_box, random_box, theme, transport,
};
use eframe::egui::{Context, Modifiers, Pos2, Rect};

mod common;
use common::*;

const SWITCHED: [DeviceKind; 4] = [
    DeviceKind::Acid,
    DeviceKind::Fm,
    DeviceKind::Juno,
    DeviceKind::Tx81z,
];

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
fn the_device_box_is_painted_in_the_left_column_and_absent_on_drums() {
    let l = layout(design_screen());
    let border = theme::BLACK.silkscreen.gamma_multiply(0.7);
    for kind in SWITCHED {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let b = device_box::layout(&l, kind);
        let s = section_box::section(&l, Column::Device);
        assert_eq!(b.outer, s.outer);
        assert!((b.outer.left() - 16.0).abs() < 0.05);
        assert!((b.outer.right() - 328.0).abs() < 0.05);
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
    assert_eq!(
        device_box::layout(&l, DeviceKind::Drums).outer,
        Rect::NOTHING
    );
    let s = section_box::section(&l, Column::Device);
    let placed = painted_text_rects(&output);
    assert!(
        !placed.iter().any(|(_, text)| text == "DEVICE"),
        "DRUMS paints no DEVICE title"
    );
    assert!(
        !painted_strokes(&output).iter().any(|(rect, stroke)| {
            stroke.color == border
                && (rect.min - s.outer.min).length() < 0.5
                && (rect.max - s.outer.max).length() < 0.5
        }),
        "DRUMS paints no DEVICE border"
    );
}

#[test]
fn the_patch_heading_sits_in_the_heading_column_and_opens_the_card() {
    let l = layout(design_screen());
    let s = section_box::section(&l, Column::Device);
    let b = device_box::layout(&l, DeviceKind::Fm);
    assert_eq!(b.patch.left(), s.inner.left());
    assert!((b.patch.width() - s.heading.width()).abs() < 0.05);
    assert!((b.patch.height() - s.main_top.height()).abs() < 0.05);
    assert!((b.patch.center().y - s.main_bottom.center().y).abs() < 0.05);

    for kind in [DeviceKind::Fm, DeviceKind::Juno, DeviceKind::Tx81z] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let b = device_box::layout(&l, kind);
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            placed
                .iter()
                .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
            "{kind:?}: the patch heading paints its name inside the patch cell"
        );
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            b.patch.center(),
            Modifiers::default(),
        );
        assert!(
            panel.patch_card.open,
            "{kind:?}: the DEVICE patch heading opens the patch card"
        );
        assert_eq!(panel.patch_card.scroll, 0);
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
fn the_transpose_selector_is_right_aligned_in_the_bottom_row() {
    let l = layout(design_screen());
    let s = section_box::section(&l, Column::Device);
    for kind in SWITCHED {
        let b = device_box::layout(&l, kind);
        assert!(
            (b.trans.width() - 100.0).abs() < 0.05,
            "{kind:?}: BARS selector width"
        );
        assert!((b.trans.height() - s.main_top.height()).abs() < 0.05);
        assert!((b.trans.right() - s.inner.right()).abs() < 0.05);
        assert!((b.trans.center().y - s.main_bottom.center().y).abs() < 0.05);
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
    for kind in SWITCHED {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        assert!(
            centre_in(&placed, b.trans_display, "+0"),
            "{kind:?}: the well prints the signed value at zero"
        );
        assert!(
            centre_in(&placed, b.trans_display, "TRANS"),
            "{kind:?}: the well prints TRANS"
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
                .any(|(text, colour)| text == "TRANS" && *colour == theme::BLACK.silkscreen_dim),
            "{kind:?}: TRANS is dim"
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
        let band = l.perform_top.union(l.perform.area);
        let rows = acid_app::ui::layout::knob_rows(l.knobs.area);
        for kind in SWITCHED {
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
                (b.trans_display, "TRANS"),
                (b.trans_display, "+0"),
            ] {
                assert!(
                    centre_in(&placed, cell, label),
                    "{kind:?} at {window:?}: {label} does not fit its cell {cell:?}: {placed:?}"
                );
            }
            match kind {
                DeviceKind::Fm | DeviceKind::Juno | DeviceKind::Tx81z => assert!(
                    placed
                        .iter()
                        .any(|(rect, _)| b.patch.expand(1.0).contains_rect(*rect)),
                    "{kind:?} at {window:?}: the patch heading does not fit its cell"
                ),
                DeviceKind::Acid => assert!(
                    !placed.iter().any(|(rect, _)| b.patch.contains_rect(*rect)),
                    "the acid paints no heading in the DEVICE patch cell"
                ),
                DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!(),
            }
        }
    }
}

#[test]
fn the_transport_row_keeps_its_old_cells_on_every_face() {
    let l = layout(design_screen());
    for kind in [
        DeviceKind::Acid,
        DeviceKind::Fm,
        DeviceKind::Juno,
        DeviceKind::Tx81z,
        DeviceKind::Drums,
    ] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
        let placed = painted_text_rects(&output);
        for (legend, which) in [
            ("REVERSE", transport::Cell::Reverse),
            ("TRANS -", transport::Cell::TransposeDown),
            ("+0", transport::Cell::Readout),
            ("TRANS +", transport::Cell::TransposeUp),
            ("GRID", transport::Cell::Grid),
            ("1/16", transport::Cell::GridWell),
            ("LEARN", transport::Cell::Learn),
        ] {
            let cell = transport::cell(l.transport, which);
            assert!(
                centre_in(&placed, cell, legend),
                "{kind:?}: the transport row still paints {legend} in {which:?}"
            );
        }
    }
}
