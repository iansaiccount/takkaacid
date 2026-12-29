//! Effect-box face rows (ADSR, LFO1, LFO2), the patch select and the moved SHUFFLE/RANDOM controls, driven through
//! `draw_panel`.

use acid_app::device::DeviceKind;
use acid_app::lfo_control::LfoControl;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::{knob_rows, layout};
use acid_app::ui::{bottom_row, device_box, pattern_box, random_box, theme};
use eframe::egui::{Context, FullOutput, Modifiers};

mod common;
use common::*;

fn frame(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run_frame(ctx, design_screen(), panel, shared, vec![])
}

const LFO_FACES: [DeviceKind; 6] = [
    DeviceKind::Sampler,
    DeviceKind::PolySampler,
    DeviceKind::RePlayer,
    DeviceKind::Chopper,
    DeviceKind::Fm,
    DeviceKind::Texzy,
];

#[test]
fn the_adrs_and_lfo_groups_paint_their_legends_on_the_right_faces() {
    for kind in LFO_FACES {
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
        let output = frame(&Context::default(), &mut panel, &shared);
        let texts = painted_text(&output);
        for legend in ["ADSR", "LFO1", "LFO2", "AUTO"] {
            assert!(
                !texts.iter().any(|text| text == legend),
                "{kind:?} should not paint {legend}"
            );
        }
        let l = layout(design_screen());
        let rows = knob_rows(l.knobs.area);
        let placed = painted_text_rects(&output);
        for row in &rows.lfo {
            assert!(
                !placed.iter().any(|(rect, text)| {
                    (text == "ON" || text == "OFF") && row.area.expand(1.0).contains_rect(*rect)
                }),
                "{kind:?} should paint no shared LFO ON/OFF key"
            );
        }
    }
}

#[test]
fn every_lfo_face_paints_the_on_key_and_toggles_it() {
    let l = layout(design_screen());
    let rows = knob_rows(l.knobs.area);
    for kind in LFO_FACES {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let first = frame(&ctx, &mut panel, &shared);
        for lfo in 0..acid_core::sampler::LFOS {
            let cell = rows.lfo[lfo].cells[LfoControl::On.index()];
            assert!(shared.lfo_on(lfo), "{kind:?}: LFO {lfo} starts on");
            assert!(
                painted_text_rects(&first)
                    .iter()
                    .any(|(rect, text)| { text == "ON" && cell.expand(1.0).contains_rect(*rect) }),
                "{kind:?}: LFO {lfo} key paints ON at launch"
            );
            assert!(
                painted_rects(&first).iter().any(|(rect, colour)| {
                    *colour == theme::BLACK.panel_raised
                        && (rect.center() - cell.center()).length() < 1.0
                        && (rect.width() - cell.width()).abs() < 1.0
                }),
                "{kind:?}: LFO {lfo} ON key is lit at launch"
            );
            assert!(
                painted_strokes(&first).iter().any(|(rect, stroke)| {
                    stroke.color == theme::BLACK.silkscreen_dim
                        && (rect.center() - cell.center()).length() < 1.0
                }),
                "{kind:?}: LFO {lfo} ON key is outlined"
            );

            panel.dirty = false;
            click_in(
                &ctx,
                design_screen(),
                &mut panel,
                &shared,
                cell.center(),
                Modifiers::default(),
            );
            assert!(
                !shared.lfo_on(lfo),
                "{kind:?}: clicking ON switches LFO {lfo} off"
            );
            assert!(
                panel.dirty,
                "{kind:?}: toggling LFO {lfo} marks the session dirty"
            );

            let off = frame(&ctx, &mut panel, &shared);
            assert!(
                painted_text_rects(&off)
                    .iter()
                    .any(|(rect, text)| { text == "OFF" && cell.expand(1.0).contains_rect(*rect) }),
                "{kind:?}: LFO {lfo} key paints OFF when off"
            );
            assert!(
                painted_rects(&off).iter().any(|(rect, colour)| {
                    *colour == theme::BLACK.key_face
                        && (rect.center() - cell.center()).length() < 1.0
                        && (rect.width() - cell.width()).abs() < 1.0
                }),
                "{kind:?}: LFO {lfo} OFF key is dark"
            );
            assert!(
                !painted_rects(&off).iter().any(|(rect, colour)| {
                    *colour == theme::BLACK.panel_raised
                        && (rect.center() - cell.center()).length() < 1.0
                }),
                "{kind:?}: LFO {lfo} OFF key is not lit"
            );

            click_in(
                &ctx,
                design_screen(),
                &mut panel,
                &shared,
                cell.center(),
                Modifiers::default(),
            );
            assert!(
                shared.lfo_on(lfo),
                "{kind:?}: clicking OFF switches LFO {lfo} back on"
            );
            let back = frame(&ctx, &mut panel, &shared);
            assert!(
                painted_text_rects(&back)
                    .iter()
                    .any(|(rect, text)| { text == "ON" && cell.expand(1.0).contains_rect(*rect) }),
                "{kind:?}: LFO {lfo} key paints ON again"
            );
        }
    }
}

#[test]
fn the_lfo_on_key_explains_off_and_the_running_phase_on_every_face() {
    let l = layout(design_screen());
    let cell = knob_rows(l.knobs.area).lfo[0].cells[LfoControl::On.index()];
    for kind in LFO_FACES {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = frame(&ctx, &mut panel, &shared);
        let seen = hover(&ctx, &mut panel, &shared, design_screen(), cell.center());
        let tip: Vec<&String> = seen.iter().filter(|text| text.contains("LFO ON")).collect();
        assert!(
            !tip.is_empty(),
            "{kind:?}: the ON key's tooltip title is missing: {seen:?}"
        );
        let words = tip
            .iter()
            .map(|text| text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            words.contains("off")
                && words.contains("modulation")
                && words.contains("phase")
                && words.contains("keeps running"),
            "{kind:?}: the ON key's tooltip describes on/off, zero modulation and the running phase: {words}"
        );
        for line in tip {
            assert!(line.is_ascii(), "{kind:?}: tooltip has non-ASCII: {line}");
        }
    }
}

#[test]
fn the_lfo_key_captions_fit_their_cells_at_every_scale() {
    for factor in [0.65, 1.0, 1.6] {
        let window = eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            theme::DESIGN_SIZE * factor,
        );
        let l = layout(window);
        let rows = knob_rows(l.knobs.area);
        let (mut panel, shared) = face(DeviceKind::Sampler);
        let ctx = Context::default();
        let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let painted = painted_text_rects(&output);
        for lfo in 0..acid_core::sampler::LFOS {
            for (which, caption) in [
                (LfoControl::Shape, shared.lfo(lfo).shape.name()),
                (LfoControl::Dest, shared.lfo(lfo).dest.name()),
                (LfoControl::On, "ON"),
            ] {
                let cell = rows.lfo[lfo].cells[which.index()];
                assert!(
                    painted.iter().any(|(rect, text)| {
                        text == caption && cell.expand(1.0).contains_rect(*rect)
                    }),
                    "{which:?} caption {caption:?} does not fit {cell:?} at {factor}x: {painted:?}"
                );
            }
            let retrig = rows.lfo[lfo].cells[LfoControl::Retrig.index()];
            assert!(
                painted.iter().any(|(rect, text)| {
                    text.starts_with("RETRIG") && retrig.expand(1.0).contains_rect(*rect)
                }),
                "the RETRIG caption does not fit {retrig:?} at {factor}x"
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
fn shuffle_is_in_the_pattern_box_and_now_sits_in_the_random_box() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let _ = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let shuffle = pattern_box::layout(&l, DeviceKind::Sampler).shuffle;
    let b = random_box::layout(&l, DeviceKind::Sampler);
    let now = b.now;
    assert!(
        shuffle.right() < b.outer.left(),
        "SHUFFLE belongs to the PATTERN box and the RANDOM box to the right"
    );
    assert!(
        (now.height() - b.repeat_random.height()).abs() < 0.01,
        "NOW is the same height as REPEAT RANDOM"
    );
    assert!(
        (now.center().y - l.perform.center().y).abs() < 0.01,
        "NOW is centred in the shared row"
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
        now.center(),
        Modifiers::default(),
    );
    assert_ne!(
        *shared.pattern(),
        before,
        "NOW in the RANDOM box rolls the pattern"
    );
}

#[test]
fn pattern_keys_are_42px_and_bottom_row_keys_are_32px() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let _ = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let pattern = pattern_box::layout(&l, DeviceKind::Sampler);
    for cell in [
        pattern.grid_selector,
        pattern.octave_selector,
        pattern.reverse,
    ] {
        assert!(
            (cell.height() - 42.0).abs() < 0.01,
            "PATTERN top-row key height: {}",
            cell.height()
        );
    }
    for cell in [pattern.grid_up, pattern.grid_down, pattern.grid_display] {
        assert!(
            pattern.grid_selector.contains_rect(cell),
            "a grid selector part sits inside the selector"
        );
    }
    for cell in [
        pattern.octave_up,
        pattern.octave_down,
        pattern.octave_display,
    ] {
        assert!(
            pattern.octave_selector.contains_rect(cell),
            "an octave selector part sits inside the selector"
        );
    }
    assert!(
        (pattern.clear.height() - 42.0).abs() < 0.01,
        "CLEAR is a bottom-row key"
    );
    let b = random_box::layout(&l, DeviceKind::Sampler);
    assert!(
        (b.now.height() - b.repeat_random.height()).abs() < 0.01,
        "NOW key matches REPEAT RANDOM's height"
    );
    for action in bottom_row::ALL {
        let rect = bottom_row::cell(l.actions, action);
        assert!((rect.height() - 32.0).abs() < 0.01, "{action:?} key height");
    }
}

#[test]
fn the_patch_select_sits_between_the_performance_clusters_and_opens_the_card() {
    for kind in [
        DeviceKind::Sampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
    ] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = frame(&ctx, &mut panel, &shared);
        let l = layout(design_screen());
        let b = device_box::layout(&l, kind);
        let patch = b.patch;
        let random = random_box::layout(&l, kind);
        let pattern = pattern_box::layout(&l, kind);
        assert!(
            b.outer.contains_rect(patch),
            "{kind:?}: patch select escapes the DEVICE box"
        );
        assert!(
            !patch.intersects(random.outer),
            "{kind:?}: patch select overlaps the RANDOM box"
        );
        assert!(
            !patch.intersects(pattern.outer),
            "{kind:?}: patch select overlaps the PATTERN box"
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
            DeviceKind::Junior => assert!(panel.patch_card.open, "Junior patch card opens"),
            DeviceKind::Ceazy => assert!(panel.patch_card.open, "CEAZY patch card opens"),
            DeviceKind::Corgy => assert!(panel.patch_card.open, "CORGY patch card opens"),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::PolySampler
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper => unreachable!(),
        }
    }
}

/// The Junior face draws the shared pitched shape with its own captions: the tone row and `WAVE`, the `ADSR` box, the
/// `LFO`/`VCF` boxes, and the patch heading showing `JUNIOR INIT` in the shared patch cell.
#[test]
fn the_junior_face_paints_its_patch_heading_and_the_performance_row() {
    let (mut panel, shared) = face(DeviceKind::Junior);
    let output = frame(&Context::default(), &mut panel, &shared);
    let texts = painted_text(&output);
    let placed = painted_text_rects(&output);
    let l = layout(design_screen());
    let patch = device_box::layout(&l, DeviceKind::Junior).patch;
    let heading = placed
        .iter()
        .find(|(_, text)| text == "JUNIOR INIT")
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("the Junior patch heading is painted: {texts:?}"));
    assert!(
        patch.contains_rect(heading),
        "the Junior patch heading {heading:?} sits in the shared patch cell {patch:?}"
    );
    for label in ["GRID", "OCT", "CLEAR"] {
        assert!(
            texts.iter().any(|text| text == label),
            "the performance row paints {label}: {texts:?}"
        );
    }
    for legend in ["ADSR", "LFO", "VCF"] {
        assert!(
            texts.iter().any(|text| text == legend),
            "the Junior face paints the {legend} box: {texts:?}"
        );
    }
    for legend in ["LFO1", "LFO2"] {
        assert!(
            !texts.iter().any(|text| text == legend),
            "the Junior face names its boxes LFO and VCF, not {legend}"
        );
    }
}
