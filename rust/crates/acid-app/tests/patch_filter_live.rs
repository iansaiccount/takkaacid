//! The shared patch/bank card filter, driven through `draw_panel`: the FM card's voice narrowing, page reset, filtered
//! bank menu, the CHOPPER break picker sharing the same filter, the typing guard over panel shortcuts, and the sampler
//! card using the shared filter over its selected bank.

use acid_app::device::DeviceKind;
use acid_app::fm_banks;
use acid_app::sampler_patches;
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::break_card;
use acid_app::ui::device_box;
use acid_app::ui::dispatch;
use acid_app::ui::layout::{layout, scale};
use acid_app::ui::patch_card::{
    bank_menu_next_rect, bank_menu_rect, bank_menu_rows, bank_option_rect, bank_rect,
    filtered_banks, patch_card_rows,
};
use acid_app::ui::sampler_panel::{card_rect, page_count};
use eframe::egui::{Context, Event, Key, Modifiers, Pos2, Rect};

mod common;
use common::*;

fn paint(ctx: &Context, panel: &mut PanelState, shared: &SharedState) -> Vec<String> {
    painted_text(&run_frame(ctx, screen(), panel, shared, vec![]))
}

fn card_place() -> (Rect, f32) {
    let s = scale_of();
    (card_rect(common::panel(), s), s)
}

fn filter_centre(area: Rect, s: f32) -> Pos2 {
    patch_card_rows(area, s)
        .filter
        .expect("the shared patch card reserves a filter row")
        .center()
}

fn open_fm(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
    let heading = device_box::layout(&layout(screen())).patch;
    click(ctx, panel, shared, heading.center());
    assert!(panel.patch_card.open, "the heading opens the FM card");
    run_on(ctx, panel, shared, vec![]);
}

fn open_break_picker(ctx: &Context, panel: &mut PanelState, shared: &SharedState) {
    run_on(ctx, panel, shared, vec![]);
    let l = layout(screen());
    let s = scale(screen());
    click(ctx, panel, shared, break_card::heading_cell(&l).center());
    assert!(panel.chopper_card, "the heading opens the break card");
    run_on(ctx, panel, shared, vec![]);
    let card = break_card::break_card_layout(l.panel, s);
    click(ctx, panel, shared, card.banks.center());
    assert!(panel.patch_card.open, "BANKS opens the break picker");
    run_on(ctx, panel, shared, vec![]);
}

/// Focus the filter field, put the caret at its end, and type `text` into it.
fn type_into_filter(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    area: Rect,
    s: f32,
    text: &str,
) {
    click(ctx, panel, shared, filter_centre(area, s));
    run_on(
        ctx,
        panel,
        shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    run_on(ctx, panel, shared, vec![Event::Text(text.to_string())]);
}

/// Clear the focused filter field through the TextEdit itself, one letter at a time from the caret at the end.
fn clear_filter(ctx: &Context, panel: &mut PanelState, shared: &SharedState, area: Rect, s: f32) {
    click(ctx, panel, shared, filter_centre(area, s));
    run_on(
        ctx,
        panel,
        shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    while !panel.patch_card.filter.is_empty() {
        let before = panel.patch_card.filter.chars().count();
        run_on(
            ctx,
            panel,
            shared,
            vec![key_press(Key::Backspace, Modifiers::default())],
        );
        assert!(
            panel.patch_card.filter.chars().count() < before,
            "backspace edits the focused filter: {:?}",
            panel.patch_card.filter
        );
    }
}

fn nothing_matches_centres(frame: &eframe::egui::FullOutput) -> Vec<Pos2> {
    painted_text_rects(frame)
        .into_iter()
        .filter(|(_, text)| text == "NOTHING MATCHES")
        .map(|(rect, _)| rect.center())
        .collect()
}

#[test]
fn the_fm_filter_narrows_the_voices_and_clearing_restores_the_full_list() {
    let (mut panel, shared) = face(DeviceKind::Fm);
    let ctx = Context::default();
    let (area, s) = card_place();
    let rows = patch_card_rows(area, s);
    let total = fm_banks::banks(&[])[0].voices.len();
    let pages = page_count(total, rows.visible());
    assert!(pages > 1, "the Takka bank pages at this size");

    open_fm(&ctx, &mut panel, &shared);
    let first = paint(&ctx, &mut panel, &shared);
    assert!(first.iter().any(|line| line == "FM INIT"));
    assert!(first.iter().any(|line| line == "GLASS EP"));
    assert!(
        first
            .iter()
            .any(|line| line == &format!("PAGE 1 / {pages}")),
        "unfiltered page readout: {first:?}"
    );

    type_into_filter(&ctx, &mut panel, &shared, area, s, "init");
    assert_eq!(panel.patch_card.filter, "init");
    let filtered = paint(&ctx, &mut panel, &shared);
    assert!(filtered.iter().any(|line| line == "FM INIT"));
    assert!(!filtered.iter().any(|line| line == "GLASS EP"));
    assert!(!filtered.iter().any(|line| line == "TINE BELL"));
    assert!(
        filtered.iter().any(|line| line == "PAGE 1 / 1"),
        "one matching voice is one page: {filtered:?}"
    );

    clear_filter(&ctx, &mut panel, &shared, area, s);
    assert!(panel.patch_card.filter.is_empty());
    type_into_filter(&ctx, &mut panel, &shared, area, s, "zzz");
    assert_eq!(panel.patch_card.filter, "zzz");
    let empty = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&empty);
    assert!(text.iter().any(|line| line == "NOTHING MATCHES"));
    assert!(!text.iter().any(|line| line == "GLASS EP"));
    assert!(!nothing_matches_centres(&empty).is_empty());
    let heading = device_box::layout(&layout(screen())).patch;
    let init_paints: Vec<Rect> = painted_text_rects(&empty)
        .into_iter()
        .filter(|(_, painted)| painted == "FM INIT")
        .map(|(rect, _)| rect)
        .collect();
    assert!(
        !init_paints.is_empty(),
        "the face heading still names FM INIT"
    );
    assert!(
        init_paints.iter().all(|rect| heading.intersects(*rect)),
        "the only FM INIT left is the face heading, not a voice row: {init_paints:?}"
    );

    clear_filter(&ctx, &mut panel, &shared, area, s);
    assert!(panel.patch_card.filter.is_empty());
    let restored = paint(&ctx, &mut panel, &shared);
    assert!(restored.iter().any(|line| line == "FM INIT"));
    assert!(restored.iter().any(|line| line == "GLASS EP"));
    assert!(
        restored
            .iter()
            .any(|line| line == &format!("PAGE 1 / {pages}")),
        "clearing restores the full page count: {restored:?}"
    );
}

#[test]
fn changing_the_filter_resets_a_paged_voice_list_to_page_one() {
    let (mut panel, shared) = face(DeviceKind::Fm);
    let ctx = Context::default();
    let (area, s) = card_place();
    let rows = patch_card_rows(area, s);
    open_fm(&ctx, &mut panel, &shared);

    click(&ctx, &mut panel, &shared, rows.next.center());
    assert!(panel.patch_card.scroll > 0, "NEXT moves to page 2");
    let on_page_two = paint(&ctx, &mut panel, &shared);
    assert!(
        on_page_two.iter().any(|line| line.contains("PAGE 2 /")),
        "page 2 readout: {on_page_two:?}"
    );

    type_into_filter(&ctx, &mut panel, &shared, area, s, "init");
    assert_eq!(
        panel.patch_card.scroll, 0,
        "a new filter starts at the top of the list"
    );
    let reset = paint(&ctx, &mut panel, &shared);
    assert!(reset.iter().any(|line| line == "FM INIT"));
    assert!(
        reset.iter().any(|line| line == "PAGE 1 / 1"),
        "the one-page filter reads as page 1 of 1: {reset:?}"
    );
}

#[test]
fn the_bank_menu_filters_titles_chooses_a_match_and_keeps_the_field_usable() {
    let (mut panel, shared) = face(DeviceKind::Fm);
    let ctx = Context::default();
    let (area, s) = card_place();
    let menu = bank_menu_rect(area, s);
    let guitar = fm_banks::banks(&[])
        .into_iter()
        .find(|bank| bank.title == "Guitars & Basses")
        .expect("the factory bank table has Guitars & Basses");
    open_fm(&ctx, &mut panel, &shared);

    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(panel.patch_card.bank_open, "the selector opens the menu");
    click(&ctx, &mut panel, &shared, filter_centre(area, s));
    assert!(
        panel.patch_card.bank_open,
        "focusing the filter leaves the menu open"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("guitar".to_string())],
    );
    assert_eq!(panel.patch_card.filter, "guitar");
    assert!(
        panel.patch_card.bank_open,
        "typing in the filter leaves the menu open"
    );
    let listed = paint(&ctx, &mut panel, &shared);
    assert!(
        listed.iter().any(|line| line == "Guitars & Basses"),
        "the matching bank title is listed: {listed:?}"
    );
    assert!(
        !listed.iter().any(|line| line == "Pianos & Mallets"),
        "non-matching bank titles are gone: {listed:?}"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        bank_option_rect(menu, s, 0).center(),
    );
    assert_eq!(panel.patch_card.bank, guitar.key);
    assert!(!panel.patch_card.bank_open, "choosing closes the menu");
    assert_eq!(
        panel.patch_card.filter, "guitar",
        "choosing a bank keeps the filter text as typed"
    );

    // Reopen the menu and filter to a title no bank carries: the menu says so, and the field stays live.
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(panel.patch_card.bank_open);
    clear_filter(&ctx, &mut panel, &shared, area, s);
    assert!(panel.patch_card.bank_open, "clearing keeps the menu open");
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("zzz".to_string())],
    );
    assert_eq!(panel.patch_card.filter, "zzz");
    assert!(panel.patch_card.bank_open);
    let empty = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let positions = nothing_matches_centres(&empty);
    assert!(
        positions
            .iter()
            .any(|pos| pos.distance(menu.center()) < 1.0),
        "the empty menu paints NOTHING MATCHES at its centre {positions:?}, menu {menu:?}"
    );
    assert!(
        positions.len() >= 2,
        "both the empty voice list and the empty menu say NOTHING MATCHES: {positions:?}"
    );
}

#[test]
fn the_bank_menu_pages_its_filtered_titles_and_readout() {
    let (mut panel, shared) = face(DeviceKind::Fm);
    let ctx = Context::default();
    let (area, s) = card_place();
    let menu = bank_menu_rect(area, s);
    let menu_rows = bank_menu_rows(menu, s);
    let banks = fm_banks::banks(&[]);
    let matched = filtered_banks(&banks, "s");
    let pages = page_count(matched.len(), menu_rows);
    assert!(
        pages > 1,
        "the filter 's' spans more than one bank-menu page: {} matches in {menu_rows} rows",
        matched.len()
    );
    open_fm(&ctx, &mut panel, &shared);

    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    click(&ctx, &mut panel, &shared, filter_centre(area, s));
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("s".to_string())],
    );
    assert!(panel.patch_card.bank_open);
    let first = paint(&ctx, &mut panel, &shared);
    assert!(
        first.iter().any(|line| line == &matched[0].title),
        "the first filtered bank is listed: {} vs {first:?}",
        matched[0].title
    );
    assert!(
        first
            .iter()
            .any(|line| line == &format!("PAGE 1 / {pages}")),
        "menu readout uses the filtered page count: {first:?}"
    );

    click(
        &ctx,
        &mut panel,
        &shared,
        bank_menu_next_rect(menu, s, menu_rows).center(),
    );
    assert_eq!(
        panel.patch_card.bank_scroll, menu_rows,
        "the menu NEXT key turns one page of the filtered list"
    );
    let second = paint(&ctx, &mut panel, &shared);
    assert!(
        second.iter().any(|line| line == &matched[menu_rows].title),
        "the next filtered bank begins page 2: {} vs {second:?}",
        matched[menu_rows].title
    );
    assert!(
        second
            .iter()
            .any(|line| line == &format!("PAGE 2 / {pages}")),
        "page 2 readout: {second:?}"
    );
}

#[test]
fn the_break_picker_shares_the_filter_for_break_names_and_genres() {
    let (mut panel, shared) = face(DeviceKind::Chopper);
    let ctx = Context::default();
    let (area, s) = card_place();
    let menu = bank_menu_rect(area, s);
    open_break_picker(&ctx, &mut panel, &shared);

    let initial = paint(&ctx, &mut panel, &shared);
    assert!(initial.iter().any(|line| line == "BREAK BANKS"));
    assert!(initial.iter().any(|line| line == "IMPORT BREAK"));
    assert!(initial.iter().any(|line| line == "funky-drummer"));

    type_into_filter(&ctx, &mut panel, &shared, area, s, "hammerhead");
    assert_eq!(panel.patch_card.filter, "hammerhead");
    let breaks = paint(&ctx, &mut panel, &shared);
    assert!(breaks.iter().any(|line| line == "hammerhead-fd"));
    assert!(!breaks.iter().any(|line| line == "funky-drummer"));
    assert!(breaks.iter().any(|line| line == "BREAK BANKS"));
    assert!(breaks.iter().any(|line| line == "IMPORT BREAK"));
    assert!(breaks.iter().any(|line| line == "PAGE 1 / 1"));

    // Clear the break-name filter, then filter the genre titles in the open bank menu.
    clear_filter(&ctx, &mut panel, &shared, area, s);
    click(&ctx, &mut panel, &shared, bank_rect(area, s).center());
    assert!(panel.patch_card.bank_open);
    click(&ctx, &mut panel, &shared, filter_centre(area, s));
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::End, Modifiers::default())],
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("Jungle".to_string())],
    );
    assert_eq!(panel.patch_card.filter, "Jungle");
    assert!(panel.patch_card.bank_open);
    let genres = paint(&ctx, &mut panel, &shared);
    assert!(genres.iter().any(|line| line == "Jungle/DnB"));
    assert!(!genres.iter().any(|line| line == "Hip-Hop"));
    assert!(genres.iter().any(|line| line == "BREAK BANKS"));
    assert!(genres.iter().any(|line| line == "IMPORT BREAK"));

    // A filter matching neither a genre nor a break says so in both places and keeps the picker's title and import key.
    clear_filter(&ctx, &mut panel, &shared, area, s);
    assert!(panel.patch_card.bank_open);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![Event::Text("zzz".to_string())],
    );
    let empty = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let text = painted_text(&empty);
    assert!(text.iter().any(|line| line == "BREAK BANKS"));
    assert!(text.iter().any(|line| line == "IMPORT BREAK"));
    let positions = nothing_matches_centres(&empty);
    assert!(
        positions
            .iter()
            .any(|pos| pos.distance(menu.center()) < 1.0),
        "the empty genre menu paints NOTHING MATCHES at its centre: {positions:?}, menu {menu:?}"
    );
    assert!(
        positions.len() >= 2,
        "the empty break list and genre menu both say NOTHING MATCHES: {positions:?}"
    );
}

#[test]
fn typing_in_the_filter_does_not_trigger_panel_shortcuts() {
    let (mut panel, shared) = face(DeviceKind::Fm);
    let ctx = Context::default();
    let (area, s) = card_place();
    open_fm(&ctx, &mut panel, &shared);
    type_into_filter(&ctx, &mut panel, &shared, area, s, "init");
    assert_eq!(panel.patch_card.filter, "init");
    assert!(
        ctx.text_edit_focused(),
        "the filter owns the keyboard while focused"
    );

    let pattern_before = *shared.pattern();
    assert!(!shared.is_playing(), "transport starts stopped");
    assert!(panel.transport_request.is_none());

    // Space is the transport shortcut and `a` is a note key on this face; while typing, the field owns both.
    let typing = ctx.text_edit_focused();
    let mut guarded = vec![
        key_press(Key::Space, Modifiers::default()),
        key_press(Key::A, Modifiers::default()),
    ];
    let taken =
        dispatch::take_presses_at(&mut guarded, DeviceKind::Fm, false, false, typing, false);
    assert!(
        taken.is_empty(),
        "no panel press is taken while a text field has the keyboard: {taken:?}"
    );
    assert_eq!(
        guarded.len(),
        2,
        "the presses stay in the frame for the field"
    );
    let mut unguarded = vec![key_press(Key::Space, Modifiers::default())];
    assert_eq!(
        dispatch::take_presses_at(&mut unguarded, DeviceKind::Fm, false, false, false, false,)
            .len(),
        1,
        "the same Space would be the panel's without the typing guard"
    );

    run_on(&ctx, &mut panel, &shared, guarded);
    assert!(
        !shared.is_playing(),
        "Space in the filter does not start the transport"
    );
    assert!(
        panel.transport_request.is_none(),
        "no transport request leaves the panel"
    );
    assert_eq!(
        *shared.pattern(),
        pattern_before,
        "a letter in the filter writes no step"
    );
    assert!(
        panel.held_keys.is_empty(),
        "a letter in the filter auditions no note"
    );
    assert_eq!(
        panel.patch_card.filter, "init",
        "the keys went into the field, not the panel"
    );
}

#[test]
fn the_sampler_card_uses_the_shared_filter_and_clearing_restores_the_list() {
    let (mut panel, shared_state) = face(DeviceKind::Sampler);
    let ctx = Context::default();
    let (area, s) = card_place();
    let rows = patch_card_rows(area, s);
    let pages = page_count(sampler_patches::TAKKA_PATCHES.len(), rows.visible());
    assert!(pages > 1, "the TakkaSampler bank pages at this size");

    run_on(&ctx, &mut panel, &shared_state, vec![]);
    let heading = device_box::layout(&layout(screen())).patch;
    click(&ctx, &mut panel, &shared_state, heading.center());
    assert!(panel.patch_card.open, "the heading opens the shared card");
    assert_eq!(panel.patch_card.bank, "sampler");
    let first = paint(&ctx, &mut panel, &shared_state);
    assert!(first.iter().any(|line| line == "SAMPLER INIT"));
    assert!(first.iter().any(|line| line == "ORGAN PAD"));
    assert!(
        first
            .iter()
            .any(|line| line == &format!("PAGE 1 / {pages}")),
        "unfiltered page readout: {first:?}"
    );

    type_into_filter(&ctx, &mut panel, &shared_state, area, s, "MARIMBA");
    assert_eq!(panel.patch_card.filter, "MARIMBA");
    let filtered = paint(&ctx, &mut panel, &shared_state);
    assert!(filtered.iter().any(|line| line == "MARIMBA SOFT"));
    assert!(filtered.iter().any(|line| line == "MARIMBA HARD"));
    assert!(!filtered.iter().any(|line| line == "ORGAN PAD"));
    assert!(
        filtered.iter().any(|line| line == "PAGE 1 / 1"),
        "two matching voices fit on one page: {filtered:?}"
    );

    clear_filter(&ctx, &mut panel, &shared_state, area, s);
    assert!(panel.patch_card.filter.is_empty());
    let restored = paint(&ctx, &mut panel, &shared_state);
    assert!(restored.iter().any(|line| line == "SAMPLER INIT"));
    assert!(restored.iter().any(|line| line == "ORGAN PAD"));
    assert!(
        restored
            .iter()
            .any(|line| line == &format!("PAGE 1 / {pages}")),
        "clearing restores the full page count: {restored:?}"
    );
}
