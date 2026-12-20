//! Bordered face groups (ADSR, LFO1, LFO2, AUTO) and the moved SHUFFLE/RANDOM controls, driven through `draw_panel`.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::{control_rect, layout, lfo_row, perform_auto};
use acid_app::ui::perform::{self, Perform};
use acid_app::ui::strip::StripCell;
use acid_app::ui::theme;
use eframe::egui::FullOutput;
use eframe::egui::{Context, Modifiers};

mod common;
use common::*;

fn face(kind: DeviceKind) -> (PanelState, Arc<SharedState>) {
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
    panel.selected = 0;
    (panel, shared)
}

fn frame(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> FullOutput {
    run_frame(ctx, design_screen(), panel, shared, vec![])
}

#[test]
fn the_adrs_lfo_and_auto_groups_paint_their_legends_on_the_right_faces() {
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let output = frame(&Context::default(), &mut panel, &shared);
        let texts = painted_text(&output);
        for legend in ["ADSR", "LFO1", "LFO2", "AUTO"] {
            assert!(
                texts.iter().any(|text| text == legend),
                "{kind:?} should paint {legend}: {texts:?}"
            );
        }
    }

    let (mut panel, shared) = face(DeviceKind::Acid);
    let texts = painted_text(&frame(&Context::default(), &mut panel, &shared));
    assert!(texts.iter().any(|text| text == "AUTO"));
    for legend in ["ADSR", "LFO1", "LFO2"] {
        assert!(
            !texts.iter().any(|text| text == legend),
            "the acid face should not paint {legend}"
        );
    }

    let (mut panel, shared) = face(DeviceKind::Drums);
    let texts = painted_text(&frame(&Context::default(), &mut panel, &shared));
    for legend in ["ADSR", "LFO1", "LFO2", "AUTO"] {
        assert!(
            !texts.iter().any(|text| text == legend),
            "the drum face should not paint {legend}"
        );
    }
}

#[test]
fn the_group_borders_are_drawn_at_their_layout_boxes() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let output = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let mut expected = vec![
        acid_app::ui::layout::knob_rows(l.knobs.area).env.area,
        perform_auto(l.perform.area),
    ];
    expected.extend(lfo_row(l.perform_top).sections);
    let strokes = painted_strokes(&output);
    for target in expected {
        assert!(
            strokes.iter().any(|(rect, stroke)| {
                stroke.color == theme::BLACK.silkscreen_dim
                    && (rect.min - target.min).length() < 0.5
                    && (rect.max - target.max).length() < 0.5
            }),
            "no border painted at {target:?}"
        );
    }
}

#[test]
fn shuffle_is_on_the_left_and_randomise_in_the_auto_group() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let _ = frame(&ctx, &mut panel, &shared);
    let l = layout(design_screen());
    let auto = perform_auto(l.perform.area);
    let shuffle = perform::cell(l.perform.area, Perform::Shuffle);
    let randomise = perform::cell(l.perform.area, Perform::Randomise);
    assert!(
        shuffle.right() < auto.left(),
        "shuffle belongs to the left cluster"
    );
    assert!(auto.contains_rect(randomise), "RANDOM belongs in AUTO");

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

    // The RANDOM cell inside AUTO still rolls the pattern.
    let before = *shared.pattern();
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        control_rect(randomise).center(),
        Modifiers::default(),
    );
    assert_ne!(
        *shared.pattern(),
        before,
        "RANDOM inside AUTO rolls the pattern"
    );
}

#[test]
fn the_patch_select_sits_at_the_far_right_and_still_opens_the_card() {
    for kind in [DeviceKind::Sampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let _ = frame(&ctx, &mut panel, &shared);
        let l = layout(design_screen());
        let row = lfo_row(l.perform_top);
        assert!((row.heading.right() - l.perform_top.right()).abs() < 0.01);
        click_in(
            &ctx,
            design_screen(),
            &mut panel,
            &shared,
            row.heading.center(),
            Modifiers::default(),
        );
        match kind {
            DeviceKind::Sampler => assert!(panel.sampler_card, "sampler patch card opens"),
            DeviceKind::Fm => assert!(panel.fm_card, "FM patch card opens"),
            DeviceKind::Acid | DeviceKind::Drums | DeviceKind::PolySampler => unreachable!(),
        }
    }
}
