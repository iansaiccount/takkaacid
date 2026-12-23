//! The TX81Z face, driven through `draw_panel`: its six shared `Knob` dials, the `ALGO` selector over eight, and the
//! patch heading that opens the card.

use std::sync::Arc;

use acid_app::device::DeviceKind;
use acid_app::state::{SharedState, TX81Z_ALGO_COUNT};
use acid_app::tx81z_banks;
use acid_app::ui::layout::{knob_rows, layout, scale};
use acid_app::ui::patch_card::bank_rect;
use acid_app::ui::sampler_panel::{card_rect, dials, heading_cell};
use acid_app::ui::{PanelState, stepper, tx81z_panel};
use eframe::egui::{Context, Key, Modifiers};

mod common;
use common::*;

fn a_tx81z() -> (PanelState, Arc<SharedState>) {
    face(DeviceKind::Tx81z)
}

#[test]
fn the_six_tx81z_dials_and_algo_write_their_atomics() {
    let (mut panel, shared) = a_tx81z();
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
        "the TX81Z face must have no ZONE"
    );
}

#[test]
fn the_algo_selector_steps_the_eight_algorithms() {
    let (mut panel, shared) = a_tx81z();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());
    let cell = tx81z_panel::algo_cell(&l);
    let keys = stepper::layout_in(cell, l.knobs.area.height(), scale(screen()));
    assert_eq!(TX81Z_ALGO_COUNT, 8);

    assert_eq!(shared.tx81z_algo(), 0);
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.tx81z_algo(), 1, "ALGO up steps one algorithm");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.tx81z_algo(), 0, "ALGO down steps back");
    click(&ctx, &mut panel, &shared, keys.down.center());
    assert_eq!(shared.tx81z_algo(), 7, "ALGO down at 01 wraps to 08");
    click(&ctx, &mut panel, &shared, keys.up.center());
    assert_eq!(shared.tx81z_algo(), 0, "ALGO up at 08 wraps to 01");

    // The selector takes the arrow keys once its well is selected.
    click(&ctx, &mut panel, &shared, keys.display.center());
    tap_key(&ctx, &mut panel, &shared, Key::ArrowDown);
    assert_eq!(shared.tx81z_algo(), 7, "down at 01 wraps to 08");
    tap_key(&ctx, &mut panel, &shared, Key::ArrowUp);
    assert_eq!(shared.tx81z_algo(), 0, "up at 08 wraps to 01");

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
    assert_eq!(shared.tx81z_algo(), 0);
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
fn the_tx81z_heading_opens_the_card_and_shows_the_starter_bank() {
    let (mut panel, shared) = a_tx81z();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform.area;
    click(&ctx, &mut panel, &shared, heading_cell(band).center());
    assert!(
        panel.patch_card.open,
        "the heading opens the TX81Z patch card"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&paint(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "TX81Z PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(
        rendered.iter().any(|t| t.contains("BANK: TakkaTX81Z")),
        "the card names the starter bank: {rendered:?}"
    );
    assert_eq!(panel.patch_card.banks[0].key, tx81z_banks::TX81Z_BANK);

    // The bank selector opens its menu with the one starter bank.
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

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> eframe::egui::FullOutput {
    common::run_frame(ctx, screen(), panel, shared, vec![])
}
