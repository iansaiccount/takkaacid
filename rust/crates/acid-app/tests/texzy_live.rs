//! The TEXZY face, driven through `draw_panel`: its six shared `Knob` dials, the `ALGO` selector over eight, and the
//! patch heading that opens the card.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Request};
use acid_app::state::{SharedState, TEXZY_ALGO_COUNT};
use acid_app::texzy_banks;
use acid_app::texzy_patches;
use acid_app::ui::device_box;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::patch_card::patch_card_rows;
use acid_app::ui::patch_card::{bank_rect, import_rect};
use acid_app::ui::sampler_panel::{card_rect, dials};
use acid_app::ui::{PanelState, stepper, texzy_panel};
use eframe::egui::{Context, Key, Modifiers};

mod common;
use common::*;

/// The centre of the patch heading in the `DEVICE` box.
fn heading_centre() -> eframe::egui::Pos2 {
    device_box::layout(&layout(screen())).patch.center()
}

fn a_texzy() -> (PanelState, Arc<SharedState>) {
    face(DeviceKind::Texzy)
}

#[test]
fn the_six_texzy_dials_and_algo_write_their_atomics() {
    let (mut panel, shared) = a_texzy();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());

    let tone_cells = knob_rows(l.knobs.area).tone.cells;
    let cells: Vec<_> = dials()
        .enumerate()
        .map(|(slot, knob)| (knob, tone_cells[slot]))
        .collect();
    assert_eq!(cells.len(), 6, "six shared Knob dials");
    for (knob, cell) in cells {
        let before = knob.read(&shared);
        wheel_at(&ctx, &mut panel, &shared, cell.center(), 100.0);
        assert!(
            (knob.read(&shared) - before).abs() > 0.05,
            "{knob:?} stuck at {before}"
        );
    }

    let face = painted_text(&paint(&ctx, &mut panel, &shared));
    for caption in [
        "TUNING",
        "CUT OFF",
        "RESONANCE",
        "ENV MOD",
        "DECAY",
        "ACCENT",
        "ALGO",
    ] {
        assert!(
            face.iter().any(|t| t == caption),
            "missing caption {caption}: {face:?}"
        );
    }
    assert!(
        !face.iter().any(|t| t == "ZONE"),
        "the TEXZY face must have no ZONE"
    );
}

#[test]
fn the_algo_selector_steps_the_eight_algorithms() {
    let (mut panel, shared) = a_texzy();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let cell = texzy_panel::algo_cell(&l);
    let keys = stepper::layout_in(cell, l.knobs.area.height(), scale(screen()));
    assert_eq!(TEXZY_ALGO_COUNT, 8);

    assert_eq!(shared.texzy_algo(), 0);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.texzy_algo(), 1, "ALGO up steps one algorithm");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.texzy_algo(), 0, "ALGO down steps back");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.texzy_algo(), 7, "ALGO down at 01 wraps to 08");
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.texzy_algo(), 0, "ALGO up at 08 wraps to 01");

    // The selector takes the arrow keys once its well is selected.
    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.texzy_algo(), 7, "down at 01 wraps to 08");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.texzy_algo(), 0, "up at 08 wraps to 01");

    // Shift+arrow stays the tempo shortcut, not the selector.
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(
            Key::ArrowUp,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )],
    );
    assert_eq!(shared.texzy_algo(), 0);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(
            Key::ArrowUp,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        )],
    );
}

#[test]
fn the_texzy_heading_opens_the_card_and_shows_the_starter_bank() {
    let (mut panel, shared) = a_texzy();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    assert!(
        panel.patch_card.open,
        "the heading opens the TEXZY patch card"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "TEXZY PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(
        rendered.iter().any(|t| t.contains("BANK: TakkaTexzy")),
        "the card names the starter bank: {rendered:?}"
    );
    assert_eq!(panel.patch_card.banks[0].key, texzy_banks::TEXZY_BANK);

    // The bank selector opens its menu with the bank list.
    let area = card_rect(common::panel(), scale_of());
    click(
        &ctx,
        &mut panel,
        &shared,
        bank_rect(area, scale_of()).center(),
    );
    assert!(
        panel.patch_card.bank_open,
        "the bank selector opens the menu"
    );
}

#[test]
fn the_texzy_card_rows_answer_play_and_import() {
    let (mut panel, shared) = a_texzy();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, heading_centre());
    assert!(panel.patch_card.open);
    let area = card_rect(common::panel(), scale_of());
    let s = scale_of();
    let rows = patch_card_rows(area, s);

    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.patch_card.open);
    let voice = match panel.device_request.clone() {
        Some(Request::SetTexzyPatch(voice)) => voice,
        other => panic!("a card row asks to play its voice: {other:?}"),
    };
    assert_eq!(voice.bank, texzy_banks::TEXZY_BANK);
    assert_eq!(voice.name, texzy_patches::takka_names()[1]);

    // `main`'s half of the answer: resolve the voice and publish its patch.
    let (identity, patch) = texzy_banks::resolve(Some(&voice), &[]);
    shared.set_texzy_patch(patch, identity);
    assert_eq!(shared.texzy_patch().unwrap().name, voice.name);

    panel.patch_card.open = true;
    panel.patch_card.bank = texzy_banks::TEXZY_BANK.to_string();
    panel.patch_card.bank_open = false;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    click(&ctx, &mut panel, &shared, import_rect(area, s).center());
    assert!(matches!(
        panel.device_request,
        Some(Request::ImportTx81zSysex)
    ));
}

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> eframe::egui::FullOutput {
    common::run_frame(ctx, screen(), panel, shared, vec![])
}
