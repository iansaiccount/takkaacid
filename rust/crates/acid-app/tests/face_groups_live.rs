//! Effect-box face rows (ADSR, LFO1, LFO2), the patch select and the moved SHUFFLE/RANDOM controls, driven through
//! `draw_panel`.

use acid_app::device::DeviceKind;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::{control_rect, knob_rows, layout, patch_cell};
use acid_app::ui::perform::{self, Perform};
use acid_app::ui::random_box;
use acid_app::ui::theme;
use eframe::egui::{Context, FullOutput, Modifiers};

mod common;
use common::*;

fn frame(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run_frame(ctx, design_screen(), panel, shared, vec![])
}

#[test]
fn the_adrs_and_lfo_groups_paint_their_legends_on_the_right_faces() {
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let output = frame(&Context::default(), &mut panel, &shared);
        let texts = painted_text(&output);
        let placed = painted_text_rects(&output);
        let l = layout(design_screen());
        let rows = knob_rows(l.knobs.area);
        let boxes = [
            ("ADSR", rows.env.area),
            ("LFO1", rows.lfo[0].area),
            ("LFO2", rows.lfo[1].area),
        ];
        for (legend, box_rect) in boxes {
            assert!(
                texts.iter().any(|text| text == legend),
                "{kind:?} should paint {legend}: {texts:?}"
            );
            let title_rect = placed
                .iter()
                .find(|(_, text)| text == legend)
                .map(|(rect, _)| *rect)
                .unwrap_or_else(|| panic!("{kind:?}: no placed title {legend}"));
            assert!(
                box_rect.contains_rect(title_rect),
                "{kind:?}: {legend} title {title_rect:?} should sit inside its box {box_rect:?}"
            );
            assert!(
                title_rect.center().x < box_rect.center().x,
                "{kind:?}: {legend} title should be in the box's left heading corner"
            );
        }
        assert!(
            !texts.iter().any(|text| text == "AUTO"),
            "{kind:?} should not paint the removed AUTO legend"
        );
    }

    for kind in [DeviceKind::Acid, DeviceKind::Drums] {
        let (mut panel, shared) = face(kind);
        let texts = painted_text(&frame(&Context::default(), &mut panel, &shared));
        for legend in ["ADSR", "LFO1", "LFO2", "AUTO"] {
            assert!(
                !texts.iter().any(|text| text == legend),
                "{kind:?} should not paint {legend}"
            );
        }
    }
}

#[test]
fn the_box_borders_are_drawn_at_their_layout_boxes() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let output = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let rows = knob_rows(l.knobs.area);
    let random_box_rect = random_box::layout(&l, DeviceKind::Sampler).outer;
    let expected = [
        rows.env.area,
        rows.lfo[0].area,
        rows.lfo[1].area,
        random_box_rect,
    ];
    let strokes = painted_strokes(&output);
    let border = theme::BLACK.silkscreen.gamma_multiply(0.7);
    for target in expected {
        assert!(
            strokes.iter().any(|(rect, stroke)| {
                stroke.color == border
                    && (rect.min - target.min).length() < 0.5
                    && (rect.max - target.max).length() < 0.5
            }),
            "no border painted at {target:?}"
        );
    }
    // The RANDOM box is the only bordered performance-band section now.
    let random_box_rect = random_box::layout(&l, DeviceKind::Sampler).outer;
    assert!(
        strokes.iter().any(|(rect, stroke)| {
            stroke.color == border
                && (rect.min - random_box_rect.min).length() < 0.5
                && (rect.max - random_box_rect.max).length() < 0.5
        }),
        "the RANDOM box border is painted at its outer rect"
    );
}

#[test]
fn shuffle_is_on_the_left_and_now_sits_in_the_random_box() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let _ = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let shuffle = perform::cell(l.perform.area, Perform::Shuffle);
    let b = random_box::layout(&l, DeviceKind::Sampler);
    let now = b.now;
    assert!(
        shuffle.right() < b.outer.left(),
        "SHUFFLE belongs to the left cluster and the RANDOM box to the right"
    );
    assert!(
        (now.height() - l.perform.area.height()).abs() < 0.01,
        "box controls share the row-height cell for the small face"
    );

    // The shuffle cell still writes the shared swing atomic.
    let before = shared.swing.get();
    wheel_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        shuffle.center(),
        100.0,
    );
    assert!((shared.swing.get() - before).abs() > 0.02);

    // The box's NOW key still rolls the pattern.
    let before = *shared.pattern();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        control_rect(now).center(),
        Modifiers::default(),
    );
    assert_ne!(
        *shared.pattern(),
        before,
        "NOW in the RANDOM box rolls the pattern"
    );
}

#[test]
fn rectangular_keys_are_44px_on_the_performance_and_switch_rows() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let _ = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    for which in Perform::ALL {
        let cell = perform::cell(l.perform.area, which);
        assert!(
            (control_rect(cell).height() - 44.0).abs() < 0.01,
            "{which:?} key height"
        );
    }
    let now = random_box::layout(&l, DeviceKind::Sampler).now;
    assert!(
        (control_rect(now).height() - 44.0).abs() < 0.01,
        "NOW key height"
    );
    for switch in acid_app::ui::switches::shown(DeviceKind::Sampler) {
        let rect = acid_app::ui::switches::cell(DeviceKind::Sampler, l.switches, switch);
        assert!((rect.height() - 44.0).abs() < 0.01, "{switch:?} key height");
    }
}

#[test]
fn the_patch_select_sits_between_the_performance_clusters_and_opens_the_card() {
    for kind in [DeviceKind::Sampler, DeviceKind::Fm, DeviceKind::Juno] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = frame(&ctx, &mut panel, &shared);
        let l = layout(design_screen());
        let patch = patch_cell(l.perform.area);
        let cells = acid_app::ui::layout::perform_cells(l.perform.area);
        let b = random_box::layout(&l, kind);
        assert!(
            cells.iter().all(|cell| !cell.intersects(patch)),
            "{kind:?}: patch select overlaps a performance control"
        );
        assert!(
            patch.right() < b.outer.left() && !patch.intersects(b.outer),
            "{kind:?}: patch select overlaps the RANDOM box"
        );
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            patch.center(),
            Modifiers::default(),
        );
        match kind {
            DeviceKind::Sampler => assert!(panel.sampler_card, "sampler patch card opens"),
            DeviceKind::Fm => assert!(panel.patch_card.open, "FM patch card opens"),
            DeviceKind::Juno => assert!(panel.patch_card.open, "Juno patch card opens"),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::PolySampler
            | DeviceKind::Tx81z
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => unreachable!(),
        }
    }
}

/// The Juno face draws the shared pitched shape with its own captions: the tone row and `WAVE`, the `ADSR` box, the
/// `LFO`/`VCF` boxes, and the patch heading showing `JUNO INIT` in the shared patch cell.
#[test]
fn the_juno_face_paints_its_patch_heading_and_the_performance_row() {
    let (mut panel, shared) = face(DeviceKind::Juno);
    let output = frame(&Context::default(), &mut panel, &shared);
    let texts = painted_text(&output);
    let placed = painted_text_rects(&output);
    let l = layout(design_screen());
    let patch = patch_cell(l.perform.area);
    let heading = placed
        .iter()
        .find(|(_, text)| text == "JUNO INIT")
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("the Juno patch heading is painted: {texts:?}"));
    assert!(
        patch.contains_rect(heading),
        "the Juno patch heading {heading:?} sits in the shared patch cell {patch:?}"
    );
    for label in ["OCT -", "OCT +", "CLEAR"] {
        assert!(
            texts.iter().any(|text| text == label),
            "the performance row paints {label}: {texts:?}"
        );
    }
    for legend in ["ADSR", "LFO", "VCF"] {
        assert!(
            texts.iter().any(|text| text == legend),
            "the Juno face paints the {legend} box: {texts:?}"
        );
    }
    for legend in ["LFO1", "LFO2"] {
        assert!(
            !texts.iter().any(|text| text == legend),
            "the Juno face names its boxes LFO and VCF, not {legend}"
        );
    }
}
