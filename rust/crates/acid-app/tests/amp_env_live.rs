//! The amp-envelope row on the sampler, poly-sampler and FM faces, driven through `draw_panel`.

use std::sync::Arc;

use acid_app::amp_env::AmpEnvControl;
use acid_app::device::{DeviceKind, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::{PanelState, boxed, knob};
use acid_core::adsr::AmpEnvSettings;
use eframe::egui::{Context, Pos2, Rect, vec2};

mod common;
use common::*;

fn face(kind: DeviceKind) -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(kind);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![acid_app::ui::strip::StripCell {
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

fn run(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
}

fn field(settings: AmpEnvSettings, control: AmpEnvControl) -> f32 {
    match control {
        AmpEnvControl::Attack => settings.attack,
        AmpEnvControl::Decay => settings.decay,
        AmpEnvControl::Sustain => settings.sustain,
        AmpEnvControl::Release => settings.release,
    }
}

#[test]
fn the_amp_env_row_sits_under_the_tone_row_on_all_three_faces() {
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        run(&ctx, &mut panel, &shared);
        let l = layout(design_screen());
        let rows = knob_rows(l.knobs.area);
        assert_eq!(rows.tone.cells.len(), 7, "{kind:?}");
        assert_eq!(rows.env.cells.len(), AmpEnvControl::ALL.len(), "{kind:?}");
        assert!(!rows.tone.area.intersects(rows.env.area), "{kind:?}");
        assert!(l.knobs.area.contains_rect(rows.tone.area));
        assert!(l.knobs.area.contains_rect(rows.env.area));
        assert!(
            rows.tone.cells[0].center().y < l.knobs.area.center().y,
            "{kind:?}: the tone row moves up"
        );
        assert!(
            rows.env.cells[0].center().y > l.knobs.area.center().y,
            "{kind:?}: the amp row is below"
        );
        assert!((rows.env.area.width() - boxed::column_width(l.knobs.area.width())).abs() < 0.01);
        assert!((rows.env.area.width() - 312.0).abs() < 0.01, "{kind:?}");
        assert!((rows.env.area.height() - 56.0).abs() < 0.01, "{kind:?}");
        assert!((rows.env.area.left() - l.knobs.area.left()).abs() < 0.01);
        let box_rects = boxed::rects(rows.env.area);
        assert_eq!(
            rows.env.cells[3], box_rects.right,
            "{kind:?}: RELEASE takes the right-hand column where the keys sit on an effect box"
        );
        assert!(
            rows.env.cells[3].left() > rows.env.cells[2].right(),
            "{kind:?}: RELEASE is to the right of SUSTAIN"
        );
        let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let painted = painted_text(&output);
        for caption in ["ADSR", "ATTACK", "DECAY", "SUSTAIN", "RELEASE"] {
            assert!(
                painted.iter().any(|text| text == caption),
                "{kind:?}: missing caption {caption}: {painted:?}"
            );
        }
        assert!(
            painted.iter().filter(|text| *text == "DECAY").count() >= 2,
            "{kind:?}: the tone DECAY and amp DECAY both stay on the face"
        );
    }
}

#[test]
fn the_four_amp_env_knobs_write_their_atomics_on_each_face() {
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        run(&ctx, &mut panel, &shared);
        let l = layout(screen());
        let tone_before = [
            shared.tuning.get(),
            shared.cutoff.get(),
            shared.resonance.get(),
            shared.env_mod.get(),
            shared.decay.get(),
            shared.accent.get(),
        ];
        for control in AmpEnvControl::ALL {
            let before = shared.amp_env();
            let cell = knob_rows(l.knobs.area).env.cells[control.index()];
            let wheel = if field(before, control) > 0.5 {
                -100.0
            } else {
                100.0
            };
            wheel_at(&ctx, &mut panel, &shared, cell.center(), wheel * 3.0);
            let after = shared.amp_env();
            let moved = field(after, control);
            assert!(
                (moved - field(before, control)).abs() > 0.05,
                "{kind:?} {control:?} did not move via its cell at {:?}",
                cell.center()
            );
            for other in AmpEnvControl::ALL {
                if other != control {
                    assert!(
                        (field(after, other) - field(before, other)).abs() < 1e-6,
                        "{kind:?} {control:?} moved {other:?}"
                    );
                }
            }
        }
        assert_eq!(
            [
                shared.tuning.get(),
                shared.cutoff.get(),
                shared.resonance.get(),
                shared.env_mod.get(),
                shared.decay.get(),
                shared.accent.get(),
            ],
            tone_before,
            "{kind:?}: moving the amp row must not move the tone knobs"
        );
    }
}

#[test]
fn the_tone_row_still_answers_after_the_move() {
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler, DeviceKind::Fm] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        run(&ctx, &mut panel, &shared);
        let l = layout(screen());
        let cells = knob_rows(l.knobs.area).tone.cells;
        let cutoff = shared.cutoff.get();
        let cutoff_slot = acid_app::ui::sampler_panel::dials()
            .position(|knob| knob == acid_app::knobs::Knob::Cutoff)
            .unwrap();
        wheel_at(
            &ctx,
            &mut panel,
            &shared,
            cells[cutoff_slot].center(),
            100.0,
        );
        assert!(
            (shared.cutoff.get() - cutoff).abs() > 0.05,
            "{kind:?}: CUT OFF still answers in the moved tone row"
        );
    }
}

#[test]
fn the_amp_env_row_fits_and_is_hit_testable_at_the_smallest_size() {
    for window in [
        Rect::from_min_size(Pos2::ZERO, vec2(980.0, 670.0) * 0.65),
        Rect::from_min_size(Pos2::ZERO, vec2(500.0, 340.0)),
    ] {
        let l = layout(window);
        let s = scale(window);
        let rows = knob_rows(l.knobs.area);
        assert!(l.knobs.area.contains_rect(rows.tone.area));
        assert!(l.knobs.area.contains_rect(rows.env.area));
        assert!(!rows.tone.area.intersects(rows.env.area));
        assert!(
            l.knobs.area.contains_rect(rows.env.area),
            "ADSR box escapes the knob band"
        );
        let box_rects = boxed::rects(rows.env.area);
        for cell in &rows.env.cells {
            assert!(rows.env.area.contains_rect(*cell));
            assert!(cell.width() > 0.0 && cell.height() > 0.0);
            let radius = (cell.height() * 0.5 - 10.0 * s).max(4.0);
            assert!(radius > 0.0 && radius * 2.0 <= cell.width() + 0.01);
        }
        assert_eq!(rows.env.cells[3], box_rects.right);
        for cell in &rows.tone.cells {
            let face = knob::tone_face_in(*cell, l.knobs.area.height(), s);
            assert!(cell.contains_rect(face.rect));
        }
    }

    // A real frame at 0.65x paints the captions and answers a wheel on an amp knob.
    let window = Rect::from_min_size(Pos2::ZERO, vec2(980.0, 670.0) * 0.65);
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
    let painted = painted_text(&output);
    for caption in ["ATTACK", "DECAY", "SUSTAIN", "RELEASE"] {
        assert!(painted.iter().any(|text| text == caption), "{caption}");
    }
    let cell = knob_rows(layout(window).knobs.area).env.cells[AmpEnvControl::Attack.index()];
    let before = shared.amp_env().attack;
    wheel_in(&ctx, window, &mut panel, &shared, cell.center(), 100.0);
    assert!((shared.amp_env().attack - before).abs() > 0.05);
}

#[test]
fn the_amp_env_knobs_hover_with_their_own_titles_and_values() {
    let (mut panel, shared) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    run(&ctx, &mut panel, &shared);
    let l = layout(screen());
    for (control, title) in [
        (AmpEnvControl::Attack, "AMP ATTACK"),
        (AmpEnvControl::Decay, "AMP DECAY"),
        (AmpEnvControl::Sustain, "AMP SUSTAIN"),
        (AmpEnvControl::Release, "AMP RELEASE"),
    ] {
        let at = knob_rows(l.knobs.area).env.cells[control.index()].center();
        let words = hover(&ctx, &mut panel, &shared, screen(), at).join("\n");
        assert!(
            words.contains(title),
            "{control:?} hover missing {title}: {words}"
        );
        assert!(
            words.contains("Value:"),
            "{control:?} hover missing value: {words}"
        );
        assert!(
            words.is_ascii(),
            "{control:?} hover has a non-ASCII glyph: {words}"
        );
    }
}

#[test]
fn acid_and_drum_faces_have_no_amp_env_row() {
    // The acid has none of the amp-envelope captions; the drum face already has one ADSR set of its own, so a new
    // amp row would double those captions.
    for kind in [DeviceKind::Acid, DeviceKind::Drums] {
        let (mut panel, shared) = face(kind);
        let ctx = Context::default();
        let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
        let painted = painted_text(&output);
        match kind {
            DeviceKind::Acid => {
                for caption in ["ATTACK", "SUSTAIN", "RELEASE"] {
                    assert!(
                        !painted.iter().any(|text| text == caption),
                        "the acid face should not paint {caption}"
                    );
                }
            }
            DeviceKind::Drums => {
                for caption in ["ATTACK", "SUSTAIN", "RELEASE"] {
                    assert_eq!(
                        painted.iter().filter(|text| *text == caption).count(),
                        1,
                        "the drum face should keep exactly its own {caption} dial"
                    );
                }
            }
            DeviceKind::Sampler | DeviceKind::PolySampler | DeviceKind::Fm => unreachable!(),
        }
    }
}
