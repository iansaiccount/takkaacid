//! The FM face, driven through `draw_panel`: its six dials and `ALGO`, the patch heading and its card.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Request, Scheme};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::fm_panel;
use acid_app::ui::layout::layout;
use acid_app::ui::sampler_panel::{
    LfoControl, card_rect, card_rows, dials, heading_cell, lfo_cell,
};
use acid_app::ui::strip::StripCell;
use eframe::egui::Context;

mod common;
use common::*;

fn an_fm() -> (PanelState, Arc<SharedState>) {
    let shared = SharedState::for_kind(DeviceKind::Fm);
    let mut panel = PanelState::default();
    panel.strip.cells = vec![StripCell {
        name: "FM 1".to_string(),
        kind: DeviceKind::Fm,
        number: 1,
        scheme: Scheme::Black,
        running: false,
        muted: false,
    }];
    panel.strip.selected = 0;
    panel.selected = 0;
    (panel, shared)
}

#[test]
fn the_six_fm_dials_and_algo_write_their_atomics() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let l = layout(screen());

    let cells: Vec<_> = dials()
        .enumerate()
        .map(|(slot, knob)| (knob, l.knobs.cells[slot]))
        .collect();
    assert_eq!(cells.len(), 6);
    for (knob, cell) in cells {
        let before = knob.read(&shared);
        wheel_at(&ctx, &mut panel, &shared, cell.center(), 100.0);
        assert!((knob.read(&shared) - before).abs() > 0.05, "{knob:?} stuck");
    }

    let cell = fm_panel::algo_cell(&l);
    let face = painted_text(&run_frame(&ctx, &mut panel, &shared));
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
        "FM face must have no ZONE"
    );
    let before = shared.fm_algo();
    wheel_at(&ctx, &mut panel, &shared, cell.center(), 100.0);
    assert_ne!(shared.fm_algo(), before, "ALGO wheel moved nothing");
}

fn run_frame(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
) -> eframe::egui::FullOutput {
    let input = eframe::egui::RawInput {
        screen_rect: Some(screen()),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        acid_app::ui::draw_panel(panel, shared, ui);
    });
    out.textures_delta.clear();
    out
}

#[test]
fn the_fm_lfo_row_writes_shape_and_destination() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    let shape = lfo_cell(band, 0, LfoControl::Shape);
    let dest = lfo_cell(band, 0, LfoControl::Dest);
    let before = shared.lfo(0);
    click(&ctx, &mut panel, &shared, shape.center());
    assert_ne!(shared.lfo(0).shape, before.shape);
    let after_shape = shared.lfo(0);
    click(&ctx, &mut panel, &shared, dest.center());
    assert_ne!(shared.lfo(0).dest, after_shape.dest);
}

#[test]
fn the_fm_heading_opens_the_card_and_its_rows_answer_requests() {
    let (mut panel, shared) = an_fm();
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    click(&ctx, &mut panel, &shared, heading_cell(band).center());
    assert!(panel.fm_card, "the heading opens the FM patch card");
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rendered = painted_text(&run_frame(&ctx, &mut panel, &shared));
    assert!(rendered.iter().any(|t| t == "FM PATCH"));
    assert!(rendered.iter().any(|t| t == "IMPORT SYSEX"));
    assert!(rendered.iter().any(|t| t == "FM INIT"));

    let area = card_rect(common::panel(), scale_of());
    let rows = card_rows(area, scale_of());
    panel.device_request = None;
    click(&ctx, &mut panel, &shared, rows.rows[1].center());
    assert!(!panel.fm_card);
    assert!(matches!(
        panel.device_request,
        Some(Request::SetFmPatch(ref name)) if name == "FM INIT"
    ));

    panel.fm_card = true;
    panel.device_request = None;
    run_on(&ctx, &mut panel, &shared, vec![]);
    let rows = card_rows(card_rect(common::panel(), scale_of()), scale_of());
    click(&ctx, &mut panel, &shared, rows.rows[0].center());
    assert!(matches!(panel.device_request, Some(Request::ImportFmSysex)));
}
