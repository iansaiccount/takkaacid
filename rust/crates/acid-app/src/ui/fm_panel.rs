//! The FM machine's face: the six tone dials and `ALGO`, the two LFOs' row, and the patch heading that opens the card.

use eframe::egui::{Rect, Ui};

use acid_core::lfo::{Dest, RETRIGGER_OFF, Shape, retrigger_from_position, retrigger_position};
use acid_core::sampler::LFOS;

use crate::fm_banks;
use crate::fm_patches;
use crate::knobs::{Knob, snap_to_detent};
use crate::state::{ALGO_COUNT, SharedState};

use super::sampler_panel::{
    LfoControl, PADDING as CARD_PADDING, ROW as CARD_ROW, TITLE as CARD_TITLE, card_rect,
    card_rows, dials, heading_cell, lfo_cell, page_count, page_of, page_readout, page_start,
    turn_page,
};
use super::{
    PanelState, knob, layout, learn, panel, row_env, row_perform, stepper, text, theme, tips,
    transport,
};

/// The `ALGO` selector's stable interaction/focus id.
pub const ALGO_SELECTOR_ID: &str = "fm-algo";

/// The `ALGO` selector's cell: the seventh knob cell, where the acid keeps its `ACCENT`.
pub fn algo_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[Knob::ALL.len() - 1]
}

fn patch_name(shared: &SharedState) -> String {
    shared
        .fm_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fm_patches::takka_first_name().to_string())
}

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past the test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("fm-knob", slot_index))
}
/// Draw the FM face: six tone dials and `ALGO`, the patch heading and the two LFOs, and the shared performance row.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let performance = std::sync::Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let tone_cells = layout::knob_rows(l.knobs.area).tone.cells;
    for (slot, knob_of) in dials().enumerate() {
        let Some(cell) = tone_cells.get(slot).copied() else {
            break;
        };
        let slot_index = knob_of.index();
        let before = state.knobs[slot_index];
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.knobs[slot_index]
        };
        let response = knob::knob(
            &mut cell_ui,
            tone_knob_id(slot_index),
            knob_of.label(shared),
            value,
            diameter,
            p,
        );
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob_of),
            target,
            || knob_of.value_text(knob_of.read(shared)),
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-fm-knob-{slot_index}"),
                cell,
                target,
            );
            continue;
        }
        knob_of.publish(shared, state.knobs[slot_index]);
        if state.knobs[slot_index] != before {
            state.dirty = true;
        }
    }
    draw_algo(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "fm-amp-knob");

    let area = l.perform_top;
    let heading = heading_cell(area);
    draw_heading(state, shared, ui, heading, s, p);

    for lfo in 0..LFOS {
        let setting = shared.lfo(lfo);
        for which in LfoControl::ALL {
            let cell = lfo_cell(area, lfo, which);
            let id = format!("fm-lfo-{lfo}-{}", which as usize);
            let target = crate::midi::performance::PerformanceTarget::Lfo {
                device,
                lfo: lfo as u8,
                control: which,
            };
            if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                panel::learn_highlight(ui.painter(), cell, s, p, outline);
            }
            if which.is_dial() {
                match which {
                    LfoControl::Rate => {
                        let before = setting.rate;
                        let mut value = setting.rate;
                        let response = row_knob(ui, cell, &id, which.label(), &mut value, p);
                        learn::hover_value(&response, state, which.tip(), target, || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-fm-lfo-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            let next = value.clamp(0.0, 1.0);
                            if (next - before).abs() > 1e-6 {
                                shared.set_lfo_rate(lfo, next);
                                state.dirty = true;
                            }
                        }
                    }
                    LfoControl::Depth => {
                        let before = setting.depth;
                        let mut value = setting.depth;
                        let response = row_knob(ui, cell, &id, which.label(), &mut value, p);
                        learn::hover_value(&response, state, which.tip(), target, || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-fm-lfo-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            let next = value.clamp(0.0, 1.0);
                            if (next - before).abs() > 1e-6 {
                                shared.set_lfo_depth(lfo, next);
                                state.dirty = true;
                            }
                        }
                    }
                    LfoControl::Retrig => {
                        let current = retrigger_position(setting.retrigger);
                        let mut position = if state.lfo_retrig_dragging != Some(lfo) || learning {
                            current
                        } else {
                            state.lfo_retrig_knob[lfo]
                        };
                        let shown = retrigger_from_position(position);
                        let caption = if shown == RETRIGGER_OFF {
                            "RETRIG OFF".to_string()
                        } else {
                            format!("RETRIG {shown}")
                        };
                        let response = row_knob(ui, cell, &id, &caption, &mut position, p);
                        learn::hover_value(&response, state, which.tip(), target, || {
                            if shown == RETRIGGER_OFF {
                                "Free".to_string()
                            } else {
                                format!("{shown} steps")
                            }
                        });
                        if learning {
                            super::controls::learn_pick(
                                ui,
                                state,
                                &performance,
                                &format!("learn-fm-lfo-{lfo}-{}", which.index()),
                                cell,
                                target,
                            );
                        } else {
                            state.lfo_retrig_knob[lfo] = position;
                            if response.dragged() {
                                state.lfo_retrig_dragging = Some(lfo);
                                let next = retrigger_from_position(position);
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else if state.lfo_retrig_dragging == Some(lfo) {
                                state.lfo_retrig_dragging = None;
                                let snapped = snap_to_detent(
                                    position,
                                    retrigger_from_position,
                                    retrigger_position,
                                );
                                let next = retrigger_from_position(snapped);
                                state.lfo_retrig_knob[lfo] = snapped;
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else if (position - current).abs() > 1e-6 {
                                let snapped = snap_to_detent(
                                    position,
                                    retrigger_from_position,
                                    retrigger_position,
                                );
                                let next = retrigger_from_position(snapped);
                                state.lfo_retrig_knob[lfo] = snapped;
                                if next != setting.retrigger {
                                    shared.set_lfo_retrigger(lfo, next);
                                    state.dirty = true;
                                }
                            } else {
                                state.lfo_retrig_knob[lfo] = current;
                            }
                        }
                    }
                    LfoControl::Dest | LfoControl::Shape => continue,
                }
                continue;
            }
            let (caption, lit) = match which {
                LfoControl::Dest => (
                    setting.dest.name(),
                    setting.dest.index() != Dest::ALL[0].index(),
                ),
                LfoControl::Shape => (
                    setting.shape.name(),
                    setting.shape.index() != Shape::ALL[0].index(),
                ),
                LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => continue,
            };
            let response = transport::transport_button_fitted(ui, &id, cell, caption, lit, p, None);
            if response.clicked() {
                if learning {
                    learn::pick(state, &performance, target);
                } else {
                    match which {
                        LfoControl::Dest => {
                            shared.set_lfo_dest(lfo, Dest::next_on(lfo, setting.dest));
                            state.dirty = true;
                        }
                        LfoControl::Shape => {
                            shared.set_lfo_shape(lfo, next(&Shape::ALL, setting.shape.index()));
                            state.dirty = true;
                        }
                        LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => {}
                    }
                }
            }
            learn::hover(&response, state, which.tip(), target);
        }
    }

    row_perform::draw(state, shared, ui, l, s, p);
}

fn next<T: Copy>(all: &[T], now: usize) -> T {
    all[(now + 1) % all.len()]
}

fn draw_algo(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = algo_cell(l);
    let before = shared.fm_algo();
    let text = stepper::number_text(usize::from(before));
    let learning = learn::active(state.learn);
    let device = state.face_device();
    let target = crate::midi::performance::PerformanceTarget::Algo { device };
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: ALGO_SELECTOR_ID,
            caption: "ALGO",
            text: &text,
            control: tips::Control::FmAlgo,
            target: Some(target),
        },
        || format!("Algorithm {} of {}", usize::from(before) + 1, ALGO_COUNT),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = std::sync::Arc::clone(&state.performance);
        super::controls::learn_pick(ui, state, &performance, "learn-fm-algo", cell, target);
    } else if let Some(delta) = delta {
        let next = stepper::stepped(usize::from(before), delta, ALGO_COUNT) as u8;
        shared.set_fm_algo(next);
        if next != before {
            state.dirty = true;
        }
    }
}

fn draw_heading(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let font = theme::legend(11.0 * s);
    let name = text::fit(
        ui.painter(),
        &patch_name(shared),
        font.clone(),
        cell.width() - 12.0 * s,
    );
    let painter = ui.painter();
    theme::key_face(painter, cell, transport::key_scale(cell), state.fm_card, p);
    painter.text(
        cell.center(),
        egui::Align2::CENTER_CENTER,
        &name,
        font,
        p.silkscreen,
    );
    let clicked = ui
        .interact(
            cell,
            ui.scope_id().with("fm-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("fm-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::FmPatch);
    if clicked {
        state.put_cards_away();
        state.fm_card = true;
        state.fm_card_scroll = 0;
        state.fm_bank_open = false;
        state.fm_bank_scroll = 0;
        state.fm_card_bank = shared
            .fm_voice()
            .map(|voice| voice.bank)
            .unwrap_or_else(|| fm_banks::TAKKA_BANK.to_string());
        state.fm_refresh = true;
    }
}

fn row_knob(
    ui: &mut Ui,
    cell: Rect,
    id: &str,
    label: &str,
    value: &mut f32,
    p: &theme::Palette,
) -> egui::Response {
    let (square, diameter) = knob::row_dial(cell);
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(square));
    cell_ui.set_clip_rect(cell);
    knob::knob(
        &mut cell_ui,
        egui::Id::unique(id),
        label,
        value,
        diameter,
        p,
    )
}

/// What a click on the FM patch card asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(fm_banks::FmVoice),
    ImportSysex,
}

const CARD_HEADER_HEIGHT: f32 = CARD_TITLE - 4.0;
const CARD_TITLE_RESERVE: f32 = 78.0;
const CARD_IMPORT_WIDTH: f32 = 108.0;
const BANK_MENU_ROW: f32 = 24.0;
const BANK_MENU_GAP: f32 = 2.0;
const BANK_PAGE_KEY: f32 = 56.0;

/// The `IMPORT SYSEX` key in the FM card's title row.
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

/// The bank selector in the FM card's title row.
pub fn bank_rect(area: Rect, s: f32) -> Rect {
    let top = area.top() + CARD_PADDING * s;
    let left = area.left() + (CARD_PADDING + CARD_TITLE_RESERVE) * s;
    let right = (import_rect(area, s).left() - 6.0 * s).max(left);
    Rect::from_min_max(
        egui::Pos2::new(left, top),
        egui::Pos2::new(right, top + CARD_HEADER_HEIGHT * s),
    )
}

/// The area the bank menu may occupy under the FM card's title row.
pub fn bank_menu_rect(area: Rect, s: f32) -> Rect {
    let top = area.top() + (CARD_PADDING + CARD_HEADER_HEIGHT + 2.0) * s;
    let bottom = area.top() + area.height() - CARD_PADDING * s - CARD_ROW * s;
    Rect::from_min_max(
        egui::Pos2::new(area.left() + CARD_PADDING * s, top),
        egui::Pos2::new(area.right() - CARD_PADDING * s, bottom.max(top + 1.0)),
    )
}

/// One bank menu row in the FM card's dropdown.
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

/// Draw the FM patch card, if it is open, and answer a click.
#[must_use]
pub fn patch_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel: Rect,
    s: f32,
) -> Option<CardAnswer> {
    if !state.fm_card {
        return None;
    }
    let area = card_rect(panel, s);
    let rows = card_rows(area, s);
    let p = &theme::BLACK;
    let shield = super::modal::shield(ui, ui.max_rect(), "fm-patch-shield");
    let title_y = area.top() + (CARD_PADDING + CARD_HEADER_HEIGHT * 0.5) * s;
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            egui::Pos2::new(area.left() + CARD_PADDING * s, title_y),
            egui::Align2::LEFT_CENTER,
            "FM PATCH",
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }

    let banks = if state.fm_banks.is_empty() {
        fm_banks::banks(&[])
    } else {
        state.fm_banks.clone()
    };
    if !state.fm_banks.is_empty() && !banks.iter().any(|bank| bank.key == state.fm_card_bank) {
        state.fm_card_bank = fm_banks::TAKKA_BANK.to_string();
    }
    let selected_bank = banks
        .iter()
        .position(|bank| bank.key == state.fm_card_bank)
        .unwrap_or(0);
    let selected = &banks[selected_bank];

    // The title row: bank selector on the left after the heading, and IMPORT SYSEX against the right wall.
    let bank_space = bank_rect(area, s);
    let bank_response = ui.interact(
        bank_space,
        ui.scope_id().with("fm-bank"),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        bank_space,
        transport::key_scale(bank_space),
        state.fm_bank_open,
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
    tips::hover(&bank_response, state.tooltips, tips::Control::FmBank);
    if bank_response.clicked() {
        state.fm_bank_open = !state.fm_bank_open;
        if state.fm_bank_open {
            let menu = bank_menu_rect(area, s);
            let rows = bank_menu_rows(menu, s);
            let pages = page_count(banks.len(), rows);
            state.fm_bank_scroll = page_start(page_of(selected_bank, rows), rows, pages);
        }
    }

    let import = transport::card_button(
        ui,
        "fm-patch-import",
        import_rect(area, s),
        "IMPORT SYSEX",
        false,
    );
    tips::hover_with(&import, state.tooltips, tips::Control::FmImportSysex, None);
    let mut answer = if import.clicked() {
        Some(CardAnswer::ImportSysex)
    } else {
        None
    };

    let current = patch_name(shared);
    let playing = shared.fm_voice();
    let voices = &selected.voices;
    let fits = rows.visible();
    let pages = page_count(voices.len(), fits);
    let last = page_start(pages - 1, fits, pages);
    state.fm_card_scroll = state.fm_card_scroll.min(last);
    if ui.rect_contains_pointer(area) && !state.fm_bank_open {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let step: isize = if wheel > 0.0 { -1 } else { 1 };
            state.fm_card_scroll =
                (state.fm_card_scroll as isize + step).clamp(0, last as isize) as usize;
        }
    }
    let first = state.fm_card_scroll;
    for (slot, rect) in rows.rows.iter().enumerate() {
        let Some(name) = voices.get(first + slot) else {
            break;
        };
        let lit = playing
            .as_ref()
            .is_some_and(|voice| voice.bank == state.fm_card_bank && voice.name == *name)
            || (playing.is_none()
                && state.fm_card_bank == fm_banks::TAKKA_BANK
                && current == *name);
        let id = format!("fm-patch-voice-{}-{name}", state.fm_card_bank);
        let key = transport::card_button(ui, &id, *rect, name, lit);
        tips::hover_with(&key, state.tooltips, tips::Control::FmPatch, None);
        if key.clicked() {
            answer = Some(CardAnswer::Play(fm_banks::FmVoice {
                bank: state.fm_card_bank.clone(),
                name: name.clone(),
            }));
        }
    }
    let prev = transport::card_button(ui, "fm-patch-prev", rows.prev, "PREV", false);
    tips::hover(&prev, state.tooltips, tips::Control::CardPrev);
    let next = transport::card_button(ui, "fm-patch-next", rows.next, "NEXT", false);
    tips::hover(&next, state.tooltips, tips::Control::CardNext);
    let page_label = Rect::from_min_max(
        egui::Pos2::new(rows.next.right() + 4.0 * s, rows.next.top()),
        egui::Pos2::new(rows.close.left() - 4.0 * s, rows.next.bottom()),
    );
    page_readout(
        ui,
        page_label,
        page_of(state.fm_card_scroll, fits),
        pages,
        s,
    );
    if prev.clicked() {
        state.fm_card_scroll = turn_page(state.fm_card_scroll, fits, pages, false);
    }
    if next.clicked() {
        state.fm_card_scroll = turn_page(state.fm_card_scroll, fits, pages, true);
    }
    let close = transport::card_button(ui, "fm-patch-close", rows.close, "CLOSE", false);
    tips::hover(&close, state.tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        state.fm_card = false;
        state.fm_bank_open = false;
        state.fm_bank_scroll = 0;
        return None;
    }

    // The bank menu overlays the voice rows and sits on its own transparent shield so a click outside it closes the
    // menu without reaching the card underneath. Registering these widgets last lets them win the hit-test tie.
    if state.fm_bank_open {
        let menu_shield = ui.interact(
            ui.max_rect(),
            ui.scope_id().with("fm-bank-shield"),
            egui::Sense::click(),
        );
        let menu = bank_menu_rect(area, s);
        let _bank_menu_hover = ui.interact(
            menu,
            ui.scope_id().with("fm-bank-menu"),
            egui::Sense::hover(),
        );
        let menu_rows = bank_menu_rows(menu, s);
        let pages = page_count(banks.len(), menu_rows);
        let last = page_start(pages - 1, menu_rows, pages);
        state.fm_bank_scroll = state.fm_bank_scroll.min(last);
        if ui.rect_contains_pointer(menu) {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel != 0.0 {
                let step: isize = if wheel > 0.0 { -1 } else { 1 };
                state.fm_bank_scroll =
                    (state.fm_bank_scroll as isize + step).clamp(0, last as isize) as usize;
            }
        }
        // Cover the whole voice list while the menu is open: an option list floating over still-readable voice rows
        // below it reads as one confusing list.
        theme::raised_face(ui.painter(), menu, theme::CARD_CORNER, s);
        let mut chosen = None;
        let first_bank = state.fm_bank_scroll;
        for (slot, bank) in banks.iter().skip(first_bank).take(menu_rows).enumerate() {
            let rect = bank_option_rect(menu, s, slot);
            let lit = bank.key == state.fm_card_bank;
            let key = transport::card_button(
                ui,
                &format!("fm-bank-{}", bank.key),
                rect,
                &bank.title,
                lit,
            );
            tips::hover(&key, state.tooltips, tips::Control::FmBank);
            if key.clicked() {
                chosen = Some(bank.key.clone());
            }
        }
        if pages > 1 {
            let prev = transport::card_button(
                ui,
                "fm-bank-prev",
                bank_menu_prev_rect(menu, s, menu_rows),
                "PREV",
                false,
            );
            tips::hover(&prev, state.tooltips, tips::Control::CardPrev);
            let next = transport::card_button(
                ui,
                "fm-bank-next",
                bank_menu_next_rect(menu, s, menu_rows),
                "NEXT",
                false,
            );
            tips::hover(&next, state.tooltips, tips::Control::CardNext);
            let next_rect = bank_menu_next_rect(menu, s, menu_rows);
            let label = Rect::from_min_max(
                egui::Pos2::new(next_rect.right() + 4.0 * s, next_rect.top()),
                egui::Pos2::new(menu.right() - 4.0 * s, next_rect.bottom()),
            );
            page_readout(
                ui,
                label,
                page_of(state.fm_bank_scroll, menu_rows),
                pages,
                s,
            );
            if prev.clicked() {
                state.fm_bank_scroll = turn_page(state.fm_bank_scroll, menu_rows, pages, false);
            }
            if next.clicked() {
                state.fm_bank_scroll = turn_page(state.fm_bank_scroll, menu_rows, pages, true);
            }
        }
        if menu_shield.clicked() {
            state.fm_bank_open = false;
        }
        if let Some(key) = chosen {
            state.fm_card_bank = key;
            state.fm_card_scroll = 0;
            state.fm_bank_scroll = 0;
            state.fm_bank_open = false;
        }
    }

    if answer.is_some() {
        state.fm_card = false;
        state.fm_bank_open = false;
        state.fm_bank_scroll = 0;
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Kind;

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

    #[test]
    fn every_dial_is_one_of_the_catalogues_tone_dials() {
        assert_eq!(
            dials().count(),
            Knob::ALL.iter().filter(|k| k.kind() == Kind::Dial).count()
        );
        assert_eq!(
            super::super::sampler_panel::dials().count(),
            dials().count()
        );
    }
    #[test]
    fn tone_knobs_keep_their_stable_egui_ids() {
        for slot in 0..Knob::ALL.len() {
            assert_eq!(tone_knob_id(slot), egui::Id::unique(("fm-knob", slot)));
        }
    }
}
