//! Paging in the sampler and FM patch cards, driven through `draw_panel`.

use std::sync::Arc;

use acid_app::device::{DeviceKind, Scheme};
use acid_app::fm_patches;
use acid_app::sampler_patches;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::sampler_panel::{card_rect, card_rows, heading_cell, page_count};
use acid_app::ui::strip::StripCell;
use eframe::egui::Context;

mod common;
use common::*;

fn showing(kind: DeviceKind) -> (PanelState, Arc<SharedState>) {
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

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
    painted_text(&common::run_frame(ctx, screen(), panel, shared, vec![]))
}

#[test]
fn fm_card_pages_through_every_factory_voice_and_back() {
    let (mut panel, shared) = showing(DeviceKind::Fm);
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);
    let band = layout(screen()).perform_top;
    click(&ctx, &mut panel, &shared, heading_cell(band).center());
    assert!(panel.fm_card);

    let s = scale(screen());
    let rows = card_rows(card_rect(common::panel(), s), s);
    let pages = page_count(fm_patches::FACTORY_COUNT + 1, rows.visible());
    assert!(pages > 1, "the FM card needs multiple pages for this test");

    let first = paint(&ctx, &mut panel, &shared);
    assert!(first.iter().any(|t| t == "FM INIT"));
    assert!(
        first
            .iter()
            .any(|t| t.contains(&format!("PAGE 1 / {pages}"))),
        "page readout missing: {first:?}"
    );
    let last_name = fm_patches::factory_names().last().copied().unwrap();
    assert!(!first.iter().any(|t| t == last_name));

    for _ in 1..pages {
        click(&ctx, &mut panel, &shared, rows.next.center());
    }
    let last = paint(&ctx, &mut panel, &shared);
    assert!(
        last.iter().any(|t| t == last_name),
        "last page shows {last_name}: {last:?}"
    );
    assert!(
        last.iter()
            .any(|t| t.contains(&format!("PAGE {pages} / {pages}"))),
        "last page readout missing: {last:?}"
    );

    for _ in 1..pages {
        click(&ctx, &mut panel, &shared, rows.prev.center());
    }
    let back = paint(&ctx, &mut panel, &shared);
    assert!(back.iter().any(|t| t == "FM INIT"));
    assert!(
        back.iter()
            .any(|t| t.contains(&format!("PAGE 1 / {pages}")))
    );
}

#[test]
fn sampler_card_pages_through_all_factory_patches_and_back() {
    let (mut panel, shared) = showing(DeviceKind::Sampler);
    panel.sampler_card = true;
    let ctx = Context::default();
    run_on(&ctx, &mut panel, &shared, vec![]);

    let s = scale(screen());
    let rows = card_rows(card_rect(common::panel(), s), s);
    let total = sampler_patches::PATCHES.len() + 1; // NEW PATCH FROM A SAMPLE + sixteen
    let pages = page_count(total, rows.visible());
    assert!(
        pages > 1,
        "the sampler card needs multiple pages for this test"
    );

    let first = paint(&ctx, &mut panel, &shared);
    assert!(first.iter().any(|t| t.contains("SAMPLER INIT")));
    assert!(
        first
            .iter()
            .any(|t| t.contains(&format!("PAGE 1 / {pages}")))
    );
    let last_name = sampler_patches::PATCHES.last().unwrap().name;
    assert!(!first.iter().any(|t| t == last_name));

    for _ in 1..pages {
        click(&ctx, &mut panel, &shared, rows.next.center());
    }
    let last = paint(&ctx, &mut panel, &shared);
    assert!(
        last.iter().any(|t| t == last_name),
        "last patch visible: {last:?}"
    );
    assert!(
        last.iter()
            .any(|t| t.contains(&format!("PAGE {pages} / {pages}")))
    );

    for _ in 1..pages {
        click(&ctx, &mut panel, &shared, rows.prev.center());
    }
    let back = paint(&ctx, &mut panel, &shared);
    assert!(back.iter().any(|t| t.contains("SAMPLER INIT")));
    assert!(
        back.iter()
            .any(|t| t.contains(&format!("PAGE 1 / {pages}")))
    );
}
