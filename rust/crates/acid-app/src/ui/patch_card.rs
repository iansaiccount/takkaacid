//! The shared patch browser card: a bank selector over a paged voice list, `IMPORT SYSEX`, `PREV`/`NEXT`, and `CLOSE`.
//!
//! The card knows no synth: its banks arrive in [`PatchCardState::banks`], its playing voice and title are arguments, and
//! its per-synth hover help arrives in [`PatchTips`]. Each synth's panel adapts its own types to this card.

use eframe::egui::{Rect, Ui};

use crate::patch::{PatchAnswer, PatchBank};

use super::sampler_panel::{
    CardRows, PADDING as CARD_PADDING, ROW as CARD_ROW, TITLE as CARD_TITLE, card_rect,
    card_rows_with_filter, page_count, page_of, page_readout, page_start, turn_page,
};
use super::{modal, text, theme, tips, transport};

/// The shared patch card's open state, scroll window, bank list, bank menu and filter state.
pub struct PatchCardState {
    pub open: bool,
    pub scroll: usize,
    pub bank_open: bool,
    pub bank_scroll: usize,
    pub bank: String,
    pub banks: Vec<PatchBank>,
    pub refresh: bool,
    /// The text filter over the selected bank's voices and the bank-menu titles.
    pub filter: String,
}

impl PatchCardState {
    /// Open the card on `bank`, clearing the filter and both scroll windows.
    pub fn open_on(&mut self, bank: String) {
        self.open = true;
        self.bank = bank;
        self.scroll = 0;
        self.bank_open = false;
        self.bank_scroll = 0;
        self.filter.clear();
    }
}

/// Whether `text` contains `filter`, case-insensitively. An empty filter matches everything.
pub fn matches_text(text: &str, filter: &str) -> bool {
    filter.is_empty() || text.to_lowercase().contains(&filter.to_lowercase())
}

/// The voices whose names match `filter`, in order.
pub fn filtered_voices<'a>(voices: &'a [String], filter: &str) -> Vec<&'a str> {
    voices
        .iter()
        .filter(|voice| matches_text(voice, filter))
        .map(String::as_str)
        .collect()
}

/// The banks whose titles match `filter`, in order.
pub fn filtered_banks<'a>(banks: &'a [PatchBank], filter: &str) -> Vec<&'a PatchBank> {
    banks
        .iter()
        .filter(|bank| matches_text(&bank.title, filter))
        .collect()
}

/// The shared patch/bank card's geometry: `card_rows` with the filter row reserved above the list.
pub fn patch_card_rows(area: Rect, s: f32) -> CardRows {
    card_rows_with_filter(area, s, true)
}

/// The per-synth hover help controls the card wears.
pub struct PatchTips {
    pub bank: tips::Control,
    pub voice: tips::Control,
    pub import: tips::Control,
}

const CARD_HEADER_HEIGHT: f32 = CARD_TITLE - 4.0;
const CARD_TITLE_RESERVE: f32 = 78.0;
const CARD_IMPORT_WIDTH: f32 = 108.0;
const BANK_MENU_ROW: f32 = 24.0;
const BANK_MENU_GAP: f32 = 2.0;
const BANK_PAGE_KEY: f32 = 56.0;

/// The `IMPORT SYSEX` key in the card's title row.
pub fn import_rect(area: Rect, s: f32) -> Rect {
    let width = CARD_IMPORT_WIDTH * s;
    Rect::from_min_size(
        egui::Pos2::new(
            area.right() - CARD_PADDING * s - width,
            area.top() + CARD_PADDING * s,
        ),
        egui::vec2(width, CARD_HEADER_HEIGHT * s),
    )
}

/// The bank selector in the card's title row.
pub fn bank_rect(area: Rect, s: f32) -> Rect {
    let top = area.top() + CARD_PADDING * s;
    let left = area.left() + (CARD_PADDING + CARD_TITLE_RESERVE) * s;
    let right = (import_rect(area, s).left() - 6.0 * s).max(left);
    Rect::from_min_max(
        egui::Pos2::new(left, top),
        egui::Pos2::new(right, top + CARD_HEADER_HEIGHT * s),
    )
}

/// The area the bank menu may occupy under the card's title and filter rows.
pub fn bank_menu_rect(area: Rect, s: f32) -> Rect {
    let filter = patch_card_rows(area, s)
        .filter
        .expect("the shared patch card reserves a filter row");
    let top = filter.bottom() + 2.0 * s;
    let bottom = area.top() + area.height() - CARD_PADDING * s - CARD_ROW * s;
    Rect::from_min_max(
        egui::Pos2::new(area.left() + CARD_PADDING * s, top),
        egui::Pos2::new(area.right() - CARD_PADDING * s, bottom.max(top + 1.0)),
    )
}

/// One bank menu row in the card's dropdown.
pub fn bank_option_rect(menu: Rect, s: f32, row: usize) -> Rect {
    let top = menu.top() + row as f32 * (BANK_MENU_ROW + BANK_MENU_GAP) * s;
    Rect::from_min_size(
        egui::Pos2::new(menu.left(), top),
        egui::vec2(menu.width(), BANK_MENU_ROW * s),
    )
}

/// How many bank rows fit in the menu, leaving the last row for paging keys when needed.
pub fn bank_menu_rows(menu: Rect, s: f32) -> usize {
    let stride = (BANK_MENU_ROW + BANK_MENU_GAP) * s;
    if stride <= 0.0 {
        1
    } else {
        (((menu.height() / stride).floor() as usize).saturating_sub(1)).max(1)
    }
}

/// The bank menu's `PREV` key, on the footer row under the visible options.
pub fn bank_menu_prev_rect(menu: Rect, s: f32, rows: usize) -> Rect {
    let row = bank_option_rect(menu, s, rows);
    Rect::from_min_size(row.min, egui::vec2(BANK_PAGE_KEY * s, row.height()))
}

/// The bank menu's `NEXT` key, beside `PREV`.
pub fn bank_menu_next_rect(menu: Rect, s: f32, rows: usize) -> Rect {
    let prev = bank_menu_prev_rect(menu, s, rows);
    Rect::from_min_size(
        egui::Pos2::new(prev.right() + 6.0 * s, prev.top()),
        egui::vec2(BANK_PAGE_KEY * s, prev.height()),
    )
}

/// Draw the shared patch card, if it is open, and answer a click.
///
/// `import_label` is the title-row import key's caption: each synth names its own import (`IMPORT SYSEX`), and the
/// CHOPPER's break picker names the break door (`IMPORT BREAK`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn patch_card(
    ui: &mut Ui,
    state: &mut PatchCardState,
    title: &str,
    playing: Option<(&str, &str)>,
    tips: PatchTips,
    import_label: &str,
    tooltips: bool,
    panel: Rect,
    s: f32,
) -> Option<PatchAnswer> {
    if !state.open {
        return None;
    }
    let area = card_rect(panel, s);
    let rows = patch_card_rows(area, s);
    let p = &theme::BLACK;
    let shield = modal::shield(ui, ui.max_rect(), "patch-shield");
    let title_y = area.top() + (CARD_PADDING + CARD_HEADER_HEIGHT * 0.5) * s;
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            egui::Pos2::new(area.left() + CARD_PADDING * s, title_y),
            egui::Align2::LEFT_CENTER,
            title,
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }

    // The filter narrows the selected bank's voices and the bank-menu titles, case-insensitively, as it is typed.
    // The hint is the plain word: `…` belongs to `ui::text::fit` and `settings::shorten` and to nothing else.
    let filter_rect = rows
        .filter
        .expect("the shared patch card reserves a filter row");
    let filter_before = state.filter.clone();
    ui.put(
        filter_rect,
        egui::TextEdit::singleline(&mut state.filter)
            .id(ui.scope_id().with("patch-filter"))
            .hint_text("search")
            .desired_width(filter_rect.width()),
    );
    // A different list starts at the top of both scroll windows: a clamped old position would leave the player's match
    // scrolled off it.
    if state.filter != filter_before {
        state.scroll = 0;
        state.bank_scroll = 0;
    }

    let banks = &state.banks;
    let selected_bank = banks
        .iter()
        .position(|bank| bank.key == state.bank)
        .unwrap_or(0);
    let selected = &banks[selected_bank];

    // The title row: bank selector on the left after the heading, and IMPORT SYSEX against the right wall.
    let bank_space = bank_rect(area, s);
    let bank_response = ui.interact(
        bank_space,
        ui.scope_id().with("patch-bank"),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        bank_space,
        transport::key_scale(bank_space),
        state.bank_open,
        p,
    );
    let bank_label = format!("BANK: {}", selected.title);
    let bank_font = theme::legend(11.0 * s);
    let bank_text = Rect::from_min_max(
        egui::Pos2::new(bank_space.left() + 6.0 * s, bank_space.top()),
        egui::Pos2::new(bank_space.right() - 14.0 * s, bank_space.bottom()),
    );
    let fitted = text::fit(painter, &bank_label, bank_font.clone(), bank_text.width());
    painter.text(
        egui::Pos2::new(bank_text.left(), bank_space.center().y),
        egui::Align2::LEFT_CENTER,
        fitted,
        bank_font,
        p.silkscreen,
    );
    let arrow_c = egui::Pos2::new(bank_space.right() - 8.0 * s, bank_space.center().y);
    let arrow_u = 3.0 * s;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::Pos2::new(arrow_c.x - arrow_u, arrow_c.y - arrow_u * 0.6),
            egui::Pos2::new(arrow_c.x + arrow_u, arrow_c.y - arrow_u * 0.6),
            egui::Pos2::new(arrow_c.x, arrow_c.y + arrow_u * 0.8),
        ],
        p.led_accent,
        egui::Stroke::NONE,
    ));
    if bank_response.hovered() {
        theme::key_ring(
            painter,
            bank_space,
            transport::key_scale(bank_space),
            false,
            p,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    tips::hover(&bank_response, tooltips, tips.bank);
    if bank_response.clicked() {
        state.bank_open = !state.bank_open;
        if state.bank_open {
            let menu = bank_menu_rect(area, s);
            let rows = bank_menu_rows(menu, s);
            let listed = filtered_banks(&state.banks, &state.filter);
            let focus = listed
                .iter()
                .position(|bank| bank.key == state.bank)
                .unwrap_or(0);
            let pages = page_count(listed.len(), rows);
            state.bank_scroll = page_start(page_of(focus, rows), rows, pages);
        }
    }

    let import = transport::card_button(
        ui,
        "patch-import",
        import_rect(area, s),
        import_label,
        false,
    );
    tips::hover_with(&import, tooltips, tips.import, None);
    let mut answer = if import.clicked() {
        Some(PatchAnswer::Import)
    } else {
        None
    };

    let voices = filtered_voices(&selected.voices, &state.filter);
    let fits = rows.visible();
    let pages = page_count(voices.len(), fits);
    let last = page_start(pages - 1, fits, pages);
    state.scroll = state.scroll.min(last);
    if ui.rect_contains_pointer(area) && !state.bank_open {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let step: isize = if wheel > 0.0 { -1 } else { 1 };
            state.scroll = (state.scroll as isize + step).clamp(0, last as isize) as usize;
        }
    }
    let first = state.scroll;
    if voices.is_empty() {
        let top = rows.rows.first().map_or(area.top(), |row| row.top());
        let bottom = rows.rows.last().map_or(area.bottom(), |row| row.bottom());
        ui.painter().text(
            egui::Pos2::new(area.center().x, (top + bottom) * 0.5),
            egui::Align2::CENTER_CENTER,
            "NOTHING MATCHES",
            theme::legend(10.0 * s),
            theme::BLACK.silkscreen_dim,
        );
    }
    for (slot, rect) in rows.rows.iter().enumerate() {
        let Some(name) = voices.get(first + slot).copied() else {
            break;
        };
        let lit =
            playing.is_some_and(|(bank, voice_name)| bank == state.bank && voice_name == name);
        let id = format!("patch-voice-{}-{name}", state.bank);
        let key = transport::card_button(ui, &id, *rect, name, lit);
        tips::hover_with(&key, tooltips, tips.voice, None);
        if key.clicked() {
            answer = Some(PatchAnswer::Play {
                bank: state.bank.clone(),
                name: name.to_string(),
            });
        }
    }
    let prev = transport::card_button(ui, "patch-prev", rows.prev, "PREV", false);
    tips::hover(&prev, tooltips, tips::Control::CardPrev);
    let next = transport::card_button(ui, "patch-next", rows.next, "NEXT", false);
    tips::hover(&next, tooltips, tips::Control::CardNext);
    let page_label = Rect::from_min_max(
        egui::Pos2::new(rows.next.right() + 4.0 * s, rows.next.top()),
        egui::Pos2::new(rows.close.left() - 4.0 * s, rows.next.bottom()),
    );
    page_readout(ui, page_label, page_of(state.scroll, fits), pages, s);
    if prev.clicked() {
        state.scroll = turn_page(state.scroll, fits, pages, false);
    }
    if next.clicked() {
        state.scroll = turn_page(state.scroll, fits, pages, true);
    }
    let close = transport::card_button(ui, "patch-close", rows.close, "CLOSE", false);
    tips::hover(&close, tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        state.open = false;
        state.bank_open = false;
        state.bank_scroll = 0;
        return None;
    }

    // The bank menu overlays the voice rows and sits on its own transparent shields so a click outside it closes the
    // menu without reaching the card underneath. Registering these widgets last lets them win the hit-test tie. The
    // shields leave the filter row uncovered, so the field stays usable while the menu is open.
    if state.bank_open {
        let window = ui.max_rect();
        let above =
            Rect::from_min_max(window.min, egui::Pos2::new(window.max.x, filter_rect.top()));
        let below = Rect::from_min_max(
            egui::Pos2::new(window.min.x, filter_rect.bottom()),
            window.max,
        );
        let menu_shield_above = ui.interact(
            above,
            ui.scope_id().with("patch-bank-shield"),
            egui::Sense::click(),
        );
        let menu_shield_below = ui.interact(
            below,
            ui.scope_id().with("patch-bank-shield-below"),
            egui::Sense::click(),
        );
        let menu = bank_menu_rect(area, s);
        let _bank_menu_hover = ui.interact(
            menu,
            ui.scope_id().with("patch-bank-menu"),
            egui::Sense::hover(),
        );
        let menu_rows = bank_menu_rows(menu, s);
        let menu_banks = filtered_banks(&state.banks, &state.filter);
        let pages = page_count(menu_banks.len(), menu_rows);
        let last = page_start(pages - 1, menu_rows, pages);
        state.bank_scroll = state.bank_scroll.min(last);
        if ui.rect_contains_pointer(menu) {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel != 0.0 {
                let step: isize = if wheel > 0.0 { -1 } else { 1 };
                state.bank_scroll =
                    (state.bank_scroll as isize + step).clamp(0, last as isize) as usize;
            }
        }
        // Cover the whole voice list while the menu is open: an option list floating over still-readable voice rows
        // below it reads as one confusing list.
        theme::raised_face(ui.painter(), menu, theme::CARD_CORNER, s);
        if menu_banks.is_empty() {
            ui.painter().text(
                menu.center(),
                egui::Align2::CENTER_CENTER,
                "NOTHING MATCHES",
                theme::legend(10.0 * s),
                theme::BLACK.silkscreen_dim,
            );
        }
        let mut chosen = None;
        let first_bank = state.bank_scroll;
        for (slot, bank) in menu_banks
            .iter()
            .skip(first_bank)
            .take(menu_rows)
            .enumerate()
        {
            let rect = bank_option_rect(menu, s, slot);
            let lit = bank.key == state.bank;
            let key = transport::card_button(
                ui,
                &format!("patch-bank-{}", bank.key),
                rect,
                &bank.title,
                lit,
            );
            tips::hover(&key, tooltips, tips.bank);
            if key.clicked() {
                chosen = Some(bank.key.clone());
            }
        }
        if pages > 1 {
            let prev = transport::card_button(
                ui,
                "patch-bank-prev",
                bank_menu_prev_rect(menu, s, menu_rows),
                "PREV",
                false,
            );
            tips::hover(&prev, tooltips, tips::Control::CardPrev);
            let next = transport::card_button(
                ui,
                "patch-bank-next",
                bank_menu_next_rect(menu, s, menu_rows),
                "NEXT",
                false,
            );
            tips::hover(&next, tooltips, tips::Control::CardNext);
            let next_rect = bank_menu_next_rect(menu, s, menu_rows);
            let label = Rect::from_min_max(
                egui::Pos2::new(next_rect.right() + 4.0 * s, next_rect.top()),
                egui::Pos2::new(menu.right() - 4.0 * s, next_rect.bottom()),
            );
            page_readout(ui, label, page_of(state.bank_scroll, menu_rows), pages, s);
            if prev.clicked() {
                state.bank_scroll = turn_page(state.bank_scroll, menu_rows, pages, false);
            }
            if next.clicked() {
                state.bank_scroll = turn_page(state.bank_scroll, menu_rows, pages, true);
            }
        }
        if menu_shield_above.clicked() || menu_shield_below.clicked() {
            state.bank_open = false;
        }
        if let Some(key) = chosen {
            state.bank = key;
            state.scroll = 0;
            state.bank_scroll = 0;
            state.bank_open = false;
        }
    }

    if answer.is_some() {
        state.open = false;
        state.bank_open = false;
        state.bank_scroll = 0;
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_text_is_case_insensitive_and_empty_matches_everything() {
        assert!(matches_text("FM INIT", "init"));
        assert!(matches_text("FM INIT", "INIT"));
        assert!(matches_text("FM INIT", ""));
        assert!(matches_text("", ""));
        assert!(matches_text("Guitars & Basses", "GUITAR"));
        assert!(!matches_text("Guitars & Basses", "piano"));
        assert!(!matches_text("FM INIT", "zzz"));
    }

    #[test]
    fn filtered_voices_narrow_by_substring_and_clearing_restores_the_list() {
        let voices = vec![
            "FM INIT".to_string(),
            "PIANO 1".to_string(),
            "Glass EP".to_string(),
        ];
        assert_eq!(filtered_voices(&voices, "init"), vec!["FM INIT"]);
        assert_eq!(filtered_voices(&voices, "EP"), vec!["Glass EP"]);
        assert_eq!(
            filtered_voices(&voices, ""),
            vec!["FM INIT", "PIANO 1", "Glass EP"]
        );
        assert!(filtered_voices(&voices, "zzz").is_empty());
        assert_eq!(page_count(filtered_voices(&voices, "").len(), 2), 2);
        assert_eq!(page_count(filtered_voices(&voices, "INIT").len(), 2), 1);
    }

    #[test]
    fn filtered_banks_narrow_by_title_case_insensitively() {
        let bank = |key: &str, title: &str| PatchBank {
            key: key.to_string(),
            title: title.to_string(),
            voices: Vec::new(),
        };
        let banks = vec![
            bank("takka", "TakkaAcid"),
            bank("rom1a", "Guitars & Basses"),
            bank("rom2a", "Flutes & Leads"),
        ];
        let matched = filtered_banks(&banks, "GUITAR");
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].key, "rom1a");
        assert_eq!(filtered_banks(&banks, "leads")[0].key, "rom2a");
        assert!(filtered_banks(&banks, "zzz").is_empty());
        assert_eq!(filtered_banks(&banks, "").len(), 3);
    }

    #[test]
    fn open_on_clears_the_filter_and_both_scroll_windows() {
        let mut state = PatchCardState {
            open: false,
            scroll: 4,
            bank_open: true,
            bank_scroll: 2,
            bank: "old".to_string(),
            banks: Vec::new(),
            refresh: false,
            filter: "typed".to_string(),
        };
        state.open_on("rom1a".to_string());
        assert!(state.open);
        assert_eq!(state.bank, "rom1a");
        assert_eq!(state.scroll, 0);
        assert!(!state.bank_open);
        assert_eq!(state.bank_scroll, 0);
        assert!(state.filter.is_empty());
    }

    #[test]
    fn the_filter_row_sits_under_the_title_and_above_rows_and_menu() {
        for s in [0.65, 1.0, 1.6] {
            let panel = Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE * s);
            let card = card_rect(panel, s);
            let shared = patch_card_rows(card, s);
            let sampler = super::super::sampler_panel::card_rows(card, s);
            let filter = shared
                .filter
                .expect("the shared patch card reserves a filter row");
            assert!(card.contains_rect(filter));
            assert!(filter.top() >= bank_rect(card, s).bottom());
            assert!(shared.rows.iter().all(|row| row.top() >= filter.bottom()));
            let menu = bank_menu_rect(card, s);
            assert!(menu.top() >= filter.bottom());
            assert!(!menu.intersects(filter));
            assert!(sampler.filter.is_none());
            assert!(sampler.visible() >= shared.visible());
            for rect in shared.all() {
                assert!(card.contains_rect(rect));
            }
        }
        let s = 1.0;
        let panel = Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE);
        let card = card_rect(panel, s);
        let shared = patch_card_rows(card, s);
        let sampler = super::super::sampler_panel::card_rows(card, s);
        assert_eq!(
            shared.visible() + 1,
            sampler.visible(),
            "the shared card gives up exactly one row to the filter at design size"
        );
    }

    #[test]
    fn the_bank_header_and_menu_fit_the_card_at_both_scale_ends() {
        for s in [0.65, 1.0, 1.6] {
            let panel = Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE * s);
            let card = card_rect(panel, s);
            let bank = bank_rect(card, s);
            let import = import_rect(card, s);
            assert!(card.contains_rect(bank));
            assert!(card.contains_rect(import));
            assert!(bank.right() < import.left());
            let menu = bank_menu_rect(card, s);
            assert!(card.contains_rect(menu));
            let rows = bank_menu_rows(menu, s);
            assert!(rows >= 1);
            assert!(menu.contains_rect(bank_option_rect(menu, s, rows - 1)));
            assert!(menu.contains_rect(bank_menu_prev_rect(menu, s, rows)));
            assert!(menu.contains_rect(bank_menu_next_rect(menu, s, rows)));
        }
    }
}
