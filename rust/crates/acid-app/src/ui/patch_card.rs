//! The shared patch browser card: a bank selector over a paged voice list, `IMPORT SYSEX`, `PREV`/`NEXT`, and `CLOSE`.
//!
//! The card knows no synth: its banks arrive in [`PatchCardState::banks`], its playing voice and title are arguments, and
//! its per-synth hover help arrives in [`PatchTips`]. Each synth's panel adapts its own types to this card.

use eframe::egui::{Rect, Ui};

use crate::patch::{PatchAnswer, PatchBank};

use super::sampler_panel::{
    PADDING as CARD_PADDING, ROW as CARD_ROW, TITLE as CARD_TITLE, card_rect, card_rows,
    page_count, page_of, page_readout, page_start, turn_page,
};
use super::{modal, text, theme, tips, transport};

/// The shared patch card's open state, scroll window, bank list and bank menu state.
pub struct PatchCardState {
    pub open: bool,
    pub scroll: usize,
    pub bank_open: bool,
    pub bank_scroll: usize,
    pub bank: String,
    pub banks: Vec<PatchBank>,
    pub refresh: bool,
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

/// The area the bank menu may occupy under the card's title row.
pub fn bank_menu_rect(area: Rect, s: f32) -> Rect {
    let top = area.top() + (CARD_PADDING + CARD_HEADER_HEIGHT + 2.0) * s;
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
    let rows = card_rows(area, s);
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
            let pages = page_count(banks.len(), rows);
            state.bank_scroll = page_start(page_of(selected_bank, rows), rows, pages);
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

    let voices = &selected.voices;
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
    for (slot, rect) in rows.rows.iter().enumerate() {
        let Some(name) = voices.get(first + slot) else {
            break;
        };
        let lit = playing
            .is_some_and(|(bank, voice_name)| bank == state.bank && voice_name == name.as_str());
        let id = format!("patch-voice-{}-{name}", state.bank);
        let key = transport::card_button(ui, &id, *rect, name, lit);
        tips::hover_with(&key, tooltips, tips.voice, None);
        if key.clicked() {
            answer = Some(PatchAnswer::Play {
                bank: state.bank.clone(),
                name: name.clone(),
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

    // The bank menu overlays the voice rows and sits on its own transparent shield so a click outside it closes the
    // menu without reaching the card underneath. Registering these widgets last lets them win the hit-test tie.
    if state.bank_open {
        let menu_shield = ui.interact(
            ui.max_rect(),
            ui.scope_id().with("patch-bank-shield"),
            egui::Sense::click(),
        );
        let menu = bank_menu_rect(area, s);
        let _bank_menu_hover = ui.interact(
            menu,
            ui.scope_id().with("patch-bank-menu"),
            egui::Sense::hover(),
        );
        let menu_rows = bank_menu_rows(menu, s);
        let pages = page_count(banks.len(), menu_rows);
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
        let mut chosen = None;
        let first_bank = state.bank_scroll;
        for (slot, bank) in banks.iter().skip(first_bank).take(menu_rows).enumerate() {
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
        if menu_shield.clicked() {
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
