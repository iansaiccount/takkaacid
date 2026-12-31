//! The JUNIOR face, driven through `draw_panel`: its six tone dials, `WAVE`, the `LFO`/`VCF` box dials, the chorus
//! keys and the shared `ADSR` box.

use std::sync::Arc;

use acid_app::amp_env::AmpEnvControl;
use acid_app::device::{DeviceKind, Request};
use acid_app::junior_banks::{self, JuniorVoice};
use acid_app::junior_knobs::{self, Group, JuniorKnob};
use acid_app::junior_patches;
use acid_app::persist::SavedJunoBank;
use acid_app::state::SharedState;
use acid_app::ui::device_box;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::patch_card::{
    bank_menu_rect, bank_menu_rows, bank_option_rect, bank_rect, import_rect, patch_card_rows,
};
use acid_app::ui::sampler_panel::{card_rect, page_count};
use acid_app::ui::{PanelState, boxed, junior_panel, stepper};
use acid_core::junior::{Chorus, Wave};
use eframe::egui::{Context, Event, Key, Modifiers, Pos2};

mod common;
use common::*;

/// The centre of the patch heading in the `DEVICE` box.
fn heading_centre() -> eframe::egui::Pos2 {
    device_box::layout(&layout(screen())).patch.center()
}

fn a_junior() -> (PanelState, Arc<SharedState>) {
    face(DeviceKind::Junior)
}

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> eframe::egui::FullOutput {
    run_frame(ctx, screen(), panel, shared, vec![])
}

#[test]
fn the_six_tone_dials_write_their_patch_fields() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let tone_cells = knob_rows(l.knobs.area).tone.cells;
    let tone: Vec<JuniorKnob> = JuniorKnob::ALL
        .into_iter()
        .filter(|knob| matches!(knob.group(), Group::Tone))
        .collect();
    assert_eq!(tone.len(), 6, "six Junior tone dials");
    for (slot, knob) in tone.into_iter().enumerate() {
        let before = knob.read(&shared);
        wheel_at(&ctx, &mut panel, &shared, tone_cells[slot].center(), 100.0);
        assert!(
            (knob.read(&shared) - before).abs() > 0.05,
            "{knob:?} stuck at {before}"
        );
    }

    let face = painted_text(&paint(&ctx, &mut panel, &shared));
    for caption in [
        "PWM", "SUB", "NOISE", "CUT OFF", "RES", "ENV", "WAVE", "ADSR", "LFO", "VCF",
    ] {
        assert!(
            face.iter().any(|text| text == caption),
            "missing caption {caption}: {face:?}"
        );
    }
    assert!(
        !face.iter().any(|text| text == "ALGO"),
        "the Junior face must not wear ALGO"
    );
}

/// Press at `at`, drag `dy` pixels upward (negative raises the value) and let go.
fn drag_vertical(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2, dy: f32) {
    let end = at + eframe::egui::vec2(0.0, dy);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(at)]);
    run_on(ctx, panel, shared, vec![press(at, Modifiers::default())]);
    run_on(ctx, panel, shared, vec![Event::PointerMoved(end)]);
    run_on(ctx, panel, shared, vec![release(end)]);
}

#[test]
fn the_six_tone_dials_follow_a_drag() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let tone_cells = knob_rows(l.knobs.area).tone.cells;
    let tone: Vec<JuniorKnob> = JuniorKnob::ALL
        .into_iter()
        .filter(|knob| matches!(knob.group(), Group::Tone))
        .collect();
    for (slot, knob) in tone.into_iter().enumerate() {
        let before = knob.read(&shared);
        drag_vertical(&ctx, &mut panel, &shared, tone_cells[slot].center(), -20.0);
        assert!(
            knob.read(&shared) > before,
            "{knob:?} did not follow an upward drag: {before} -> {}",
            knob.read(&shared)
        );
    }
}

#[test]
fn junior_paints_its_own_lfo_box_without_shared_lfo_on_keys() {
    let (mut panel, shared) = face(DeviceKind::Junior);
    let ctx = Context::default();
    let output = run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]);
    let l = layout(design_screen());
    let rows = knob_rows(l.knobs.area);
    let placed = painted_text_rects(&output);
    for lfo in 0..acid_core::sampler::LFOS {
        let cell = rows.lfo[lfo].cells[acid_app::lfo_control::LfoControl::On.index()];
        assert!(
            !placed.iter().any(|(rect, text)| {
                (text == "ON" || text == "OFF") && cell.expand(1.0).contains_rect(*rect)
            }),
            "Junior's own LFO/VCF boxes paint no shared LFO ON/OFF key"
        );
    }
    let cell = rows.lfo[0].cells[acid_app::lfo_control::LfoControl::On.index()];
    let before_on = shared.lfo_on(0);
    let before = shared.lfo(0);
    click_in(
        &ctx,
        design_screen(),
        &mut panel,
        &shared,
        cell.center(),
        Modifiers::default(),
    );
    assert_eq!(
        shared.lfo_on(0),
        before_on,
        "Junior's box ignores the shared ON cell"
    );
    assert_eq!(
        shared.lfo(0),
        before,
        "Junior's box leaves the shared LFO alone"
    );
}

#[test]
fn the_lfo_and_vcf_box_dials_write_their_patch_fields() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = knob_rows(layout(screen()).knobs.area);
    let boxes = [
        (Group::Lfo, boxed::rects(rows.lfo[0].area).knobs),
        (Group::Vcf, boxed::rects(rows.lfo[1].area).knobs),
    ];
    for (group, cells) in boxes {
        let dials: Vec<JuniorKnob> = JuniorKnob::ALL
            .into_iter()
            .filter(|knob| {
                matches!(
                    (knob.group(), group),
                    (Group::Lfo, Group::Lfo) | (Group::Vcf, Group::Vcf)
                )
            })
            .collect();
        assert_eq!(dials.len(), 3);
        for (slot, knob) in dials.into_iter().enumerate() {
            let before = knob.read(&shared);
            wheel_at(&ctx, &mut panel, &shared, cells[slot].center(), 100.0);
            assert!(
                (knob.read(&shared) - before).abs() > 0.05,
                "{knob:?} stuck at {before}"
            );
        }
    }
}

#[test]
fn the_wave_selector_cycles_saw_and_pulse() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let cell = junior_panel::wave_cell(&l);
    let keys = stepper::layout_in(cell, l.knobs.area.height(), scale(screen()));
    assert_eq!(junior_knobs::wave(&shared), Wave::Saw);

    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(junior_knobs::wave(&shared), Wave::Pulse);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(junior_knobs::wave(&shared), Wave::Saw, "up wraps to SAW");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(
        junior_knobs::wave(&shared),
        Wave::Pulse,
        "down wraps to PULSE"
    );

    // The selector takes the arrow keys once its well is selected.
    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(junior_knobs::wave(&shared), Wave::Saw);

    let texts = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(
        texts.iter().any(|text| text == "WAVE"),
        "the selector paints its WAVE caption: {texts:?}"
    );
}

#[test]
fn the_chorus_keys_set_their_mode_and_unlight() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = knob_rows(layout(screen()).knobs.area);
    let keys = boxed::rects(rows.lfo[1].area).keys;
    assert_eq!(junior_knobs::chorus(&shared), Chorus::Off);

    let texts = painted_text(&paint(&ctx, &mut panel, &shared));
    for caption in ["CHORUS I", "CHORUS II"] {
        assert!(texts.iter().any(|text| text == caption), "{caption}");
    }

    click(&ctx, &mut panel, &shared, keys[0].center());
    assert_eq!(junior_knobs::chorus(&shared), Chorus::One);
    click(&ctx, &mut panel, &shared, keys[1].center());
    assert_eq!(junior_knobs::chorus(&shared), Chorus::Two);
    click(&ctx, &mut panel, &shared, keys[1].center());
    assert_eq!(junior_knobs::chorus(&shared), Chorus::Off);
    click(&ctx, &mut panel, &shared, keys[0].center());
    click(&ctx, &mut panel, &shared, keys[0].center());
    assert_eq!(junior_knobs::chorus(&shared), Chorus::Off);
}

#[test]
fn the_adsr_box_writes_the_shared_amp_env() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = knob_rows(layout(screen()).knobs.area);
    for control in AmpEnvControl::ALL {
        let cell = rows.env.cells[control.index()];
        let before = shared.amp_env_control(control);
        let dy = if before > 0.5 { -100.0 } else { 100.0 };
        wheel_at(&ctx, &mut panel, &shared, cell.center(), dy);
        assert!(
            (shared.amp_env_control(control) - before).abs() > 0.02,
            "{control:?} stuck at {before}"
        );
    }
}

#[test]
fn the_junior_heading_opens_the_card_and_its_rows_answer_requests() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    assert!(
        panel.patch_card.open,
        "the heading opens the Junior patch card"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "JUNIOR PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|t| t == "JUNIOR INIT"));
    assert!(rendered.iter().any(|t| t.contains("BANK: TakkaJunior")));

    let area = card_rect(common::panel(), scale_of());
    let rows = patch_card_rows(area, scale_of());
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.patch_card.open);
    assert!(matches!(
        panel.device_request,
        Some(Request::SetJuniorPatch(ref voice)) if voice == &JuniorVoice::takka("GLASS EP")
    ));

    panel.patch_card.open = true;
    panel.patch_card.bank = junior_banks::JUNIOR_BANK.to_string();
    panel.patch_card.bank_open = false;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(
        &ctx,
        &mut panel,
        &shared,
        import_rect(area, scale_of()).center(),
    );
    assert!(matches!(
        panel.device_request,
        Some(Request::ImportJunoSysex)
    ));
}

#[test]
fn an_imported_junior_bank_plays_its_voice() {
    let (mut panel, shared) = a_junior();
    let packed = junior_patches::takka_voice("CITY PLUCK")
        .unwrap()
        .to_packed();
    panel.patch_card.banks = junior_banks::banks(&[SavedJunoBank {
        name: "MY JUNIOR".to_string(),
        voices: vec![packed],
    }]);
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    let slot = panel
        .patch_card
        .banks
        .iter()
        .position(|bank| bank.key == "user:MY JUNIOR")
        .expect("the imported bank is listed");
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let menu = bank_menu_rect(area, s);
    assert!(
        slot < bank_menu_rows(menu, s),
        "the imported bank's menu row {slot} is inside the menu"
    );
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, slot).center(),
    );
    assert_eq!(panel.patch_card.bank, "user:MY JUNIOR");
    let rows = patch_card_rows(area, s);
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(matches!(
        panel.device_request,
        Some(Request::SetJuniorPatch(ref voice))
            if voice.bank == "user:MY JUNIOR" && voice.name == "VOICE 01"
    ));
}

#[test]
fn the_junior_factory_sections_fit_the_bank_menu_and_page_at_most_twice() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    let texts = painted_text(&paint(&ctx, &mut panel, &shared));
    for title in [
        "Factory Bass",
        "Factory Brass",
        "Factory Keys",
        "Factory Plucked",
        "Factory Organ",
        "Factory Strings",
        "Factory Winds",
        "Factory Percussion",
        "Factory Synth & Pads",
        "Factory Effects",
    ] {
        assert!(
            texts.iter().any(|text| text == title),
            "the bank menu is missing {title}: {texts:?}"
        );
    }
    let menu = bank_menu_rect(area, s);
    let starter_and_sections = panel.patch_card.banks.len();
    assert_eq!(starter_and_sections, 1 + 10);
    assert!(
        bank_menu_rows(menu, s) >= starter_and_sections,
        "the bank menu has room for the starter and ten factory sections"
    );
    let visible = patch_card_rows(area, s).visible();
    for bank in panel.patch_card.banks.iter().skip(1) {
        let pages = page_count(bank.voices.len(), visible);
        assert!(
            pages <= 2,
            "{} needs {pages} pages, more than the two the card allows",
            bank.title
        );
    }

    // Choosing `Factory Brass` and clicking its `Trumpet` row asks for the section-qualified voice.
    let brass_slot = panel
        .patch_card
        .banks
        .iter()
        .position(|bank| bank.key == "factory:brass")
        .expect("Factory Brass is listed");
    assert_eq!(
        panel.patch_card.banks[brass_slot].title, "Factory Brass",
        "the slot is found by key, not by a hard-coded position"
    );
    assert!(brass_slot > 0, "the factory sections follow the starter");
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, brass_slot).center(),
    );
    assert_eq!(panel.patch_card.bank, "factory:brass");
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = patch_card_rows(area, s);
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[10].center());
    assert!(matches!(
        panel.device_request,
        Some(Request::SetJuniorPatch(ref voice))
            if voice == &JuniorVoice {
                bank: "factory:brass".to_string(),
                name: "Trumpet".to_string(),
            }
    ));
}

#[test]
fn loading_a_voice_seeds_the_shared_adsr_from_its_envelope() {
    let (mut panel, shared) = a_junior();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let mut patch = acid_core::junior::default_patch();
    patch.attack = 25;
    patch.decay = 50;
    patch.sustain = 100;
    patch.release = 75;
    shared.set_junior_patch(
        Arc::new(patch),
        JuniorVoice {
            bank: junior_banks::JUNIOR_BANK.to_string(),
            name: "SEEDED".to_string(),
        },
    );
    assert_eq!(
        shared.amp_env_control(AmpEnvControl::Attack),
        25.0_f32 / 127.0
    );
    assert_eq!(
        shared.amp_env_control(AmpEnvControl::Decay),
        50.0_f32 / 127.0
    );
    assert_eq!(
        shared.amp_env_control(AmpEnvControl::Sustain),
        100.0_f32 / 127.0
    );
    assert_eq!(
        shared.amp_env_control(AmpEnvControl::Release),
        75.0_f32 / 127.0
    );
}
