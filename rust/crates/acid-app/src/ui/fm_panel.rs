//! The FM machine's face: the six tone dials and `ALGO`, the two LFOs' row, and the patch heading that opens the card.

use eframe::egui::{Rect, Ui};

use acid_core::lfo::{
    Dest, RETRIGGER_OFF, Setting, Shape, retrigger_from_position, retrigger_position,
};
use acid_core::sampler::LFOS;

use crate::fm_patches;
use crate::knobs::{Knob, snap_to_detent};
use crate::state::SharedState;

use super::sampler_panel::{
    LfoControl, card_rect, card_rows, dials, heading_cell, lfo_cell, page_count, page_of,
    page_readout, page_start, turn_page,
};
use super::{PanelState, knob, layout, row_perform, stepper, text, theme, tips, transport};

/// Number of DX7 algorithms the `ALGO` selector chooses.
pub const ALGO_COUNT: u8 = 32;

/// The `ALGO` selector's cell: the seventh knob cell, where the acid keeps its `ACCENT`.
pub fn algo_cell(l: &layout::PanelLayout) -> Rect {
    l.knobs.cells[Knob::ALL.len() - 1]
}

/// The detent position of algorithm 0..31 on the dial.
pub fn algo_position(algo: u8) -> f32 {
    f32::from(algo.min(ALGO_COUNT - 1)) / f32::from(ALGO_COUNT - 1)
}

/// The algorithm a dial position selects, clamped to the catalogue.
pub fn algo_from_position(position: f32) -> u8 {
    (position.clamp(0.0, 1.0) * f32::from(ALGO_COUNT - 1)).round() as u8
}

fn patch_name(shared: &SharedState) -> String {
    shared
        .fm_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fm_patches::first_name().to_string())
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
    for (slot, knob_of) in dials().enumerate() {
        let Some(cell) = l.knobs.cells.get(slot).copied() else {
            break;
        };
        let slot_index = knob_of.index();
        let before = state.knobs[slot_index];
        let diameter = cell.width().min(cell.height() * 0.78);
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(cell.shrink(2.0 * s)));
        cell_ui.set_clip_rect(cell);
        let response = knob::knob(
            &mut cell_ui,
            egui::Id::unique(("fm-knob", slot_index)),
            knob_of.label(shared),
            &mut state.knobs[slot_index],
            diameter,
            p,
        );
        tips::hover_value(
            &response,
            state.help(),
            tips::Control::for_knob(knob_of),
            || knob_of.value_text(knob_of.read(shared)),
        );
        knob_of.publish(shared, state.knobs[slot_index]);
        if state.knobs[slot_index] != before {
            state.dirty = true;
        }
    }
    draw_algo(state, shared, ui, l, s, p);

    let area = l.perform_top;
    let heading = heading_cell(area);
    draw_heading(state, shared, ui, heading, s, p);

    let mut chosen: Option<(usize, Setting)> = None;
    for lfo in 0..LFOS {
        let mut setting = shared.lfo(lfo);
        for which in LfoControl::ALL {
            let cell = lfo_cell(area, lfo, which);
            let id = format!("fm-lfo-{lfo}-{}", which as usize);
            if which.is_dial() {
                match which {
                    LfoControl::Rate => {
                        let before = setting.rate;
                        let mut value = setting.rate;
                        let response = row_knob(ui, cell, &id, which.label(), &mut value, p);
                        tips::hover_value(&response, state.help(), which.tip(), || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        setting.rate = value.clamp(0.0, 1.0);
                        if setting.rate != before {
                            chosen = Some((lfo, setting));
                        }
                    }
                    LfoControl::Depth => {
                        let before = setting.depth;
                        let mut value = setting.depth;
                        let response = row_knob(ui, cell, &id, which.label(), &mut value, p);
                        tips::hover_value(&response, state.help(), which.tip(), || {
                            format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
                        });
                        setting.depth = value.clamp(0.0, 1.0);
                        if setting.depth != before {
                            chosen = Some((lfo, setting));
                        }
                    }
                    LfoControl::Retrig => {
                        let current = retrigger_position(setting.retrigger);
                        if state.lfo_retrig_dragging != Some(lfo) {
                            state.lfo_retrig_knob[lfo] = current;
                        }
                        let mut position = state.lfo_retrig_knob[lfo];
                        let shown = retrigger_from_position(position);
                        let caption = if shown == RETRIGGER_OFF {
                            "RETRIG OFF".to_string()
                        } else {
                            format!("RETRIG {shown}")
                        };
                        let response = row_knob(ui, cell, &id, &caption, &mut position, p);
                        tips::hover_value(&response, state.help(), which.tip(), || {
                            if shown == RETRIGGER_OFF {
                                "Free".to_string()
                            } else {
                                format!("{shown} steps")
                            }
                        });
                        state.lfo_retrig_knob[lfo] = position;
                        if response.dragged() {
                            state.lfo_retrig_dragging = Some(lfo);
                            let next = retrigger_from_position(position);
                            if next != setting.retrigger {
                                setting.retrigger = next;
                                chosen = Some((lfo, setting));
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
                                setting.retrigger = next;
                                chosen = Some((lfo, setting));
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
                                setting.retrigger = next;
                                chosen = Some((lfo, setting));
                            }
                        } else {
                            state.lfo_retrig_knob[lfo] = current;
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
            if transport::transport_button_fitted(ui, &id, cell, caption, lit, p, None).clicked() {
                match which {
                    LfoControl::Dest => {
                        setting.dest = Dest::next_on(lfo, setting.dest);
                        chosen = Some((lfo, setting));
                    }
                    LfoControl::Shape => {
                        setting.shape = next(&Shape::ALL, setting.shape.index());
                        chosen = Some((lfo, setting));
                    }
                    LfoControl::Rate | LfoControl::Depth | LfoControl::Retrig => {}
                }
            }
            let response =
                ui.interact(cell, ui.scope_id().with((&id, "tip")), egui::Sense::hover());
            tips::hover(&response, state.help(), which.tip());
        }
    }
    if let Some((lfo, setting)) = chosen {
        shared.set_lfo(lfo, setting);
        state.dirty = true;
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
    let text = format!("{:02}", usize::from(before) + 1);
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            id: "fm-algo",
            caption: "ALGO",
            text: &text,
            control: tips::Control::FmAlgo,
        },
        || {
            format!(
                "Algorithm {} of {}",
                usize::from(before) + 1,
                usize::from(ALGO_COUNT)
            )
        },
    );
    if let Some(delta) = delta {
        let next = i16::from(before)
            .saturating_add(i16::from(delta))
            .clamp(0, i16::from(ALGO_COUNT - 1)) as u8;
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
    let diameter = cell.height() * 0.78;
    let square = Rect::from_center_size(cell.center(), egui::vec2(diameter, cell.height()));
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
    Play(String),
    ImportSysex,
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
    {
        let painter = ui.painter();
        theme::raised_face(painter, area, theme::CARD_CORNER, s);
        painter.text(
            egui::Pos2::new(area.left() + 12.0 * s, area.top() + 12.0 * s),
            egui::Align2::LEFT_TOP,
            "FM PATCH",
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }
    let current = patch_name(shared);
    let names = if state.fm_voices.is_empty() {
        fm_patches::all_names(&[])
    } else {
        state.fm_voices.clone()
    };
    let mut list: Vec<Option<String>> = Vec::with_capacity(names.len() + 1);
    list.push(None);
    list.extend(names.into_iter().map(Some));

    let fits = rows.visible();
    let pages = page_count(list.len(), fits);
    let last = page_start(pages - 1, fits, pages);
    state.fm_card_scroll = state.fm_card_scroll.min(last);
    if ui.rect_contains_pointer(area) {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel != 0.0 {
            let step: isize = if wheel > 0.0 { -1 } else { 1 };
            state.fm_card_scroll =
                (state.fm_card_scroll as isize + step).clamp(0, last as isize) as usize;
        }
    }
    let first = state.fm_card_scroll;
    let mut answer = None;
    for (slot, rect) in rows.rows.iter().enumerate() {
        let Some(row) = list.get(first + slot) else {
            break;
        };
        let (label, id, lit) = match row {
            Some(name) => (
                name.clone(),
                format!("fm-patch-voice-{name}"),
                current == *name,
            ),
            None => (
                "IMPORT SYSEX".to_string(),
                "fm-patch-import".to_string(),
                false,
            ),
        };
        let key = transport::card_button(ui, &id, *rect, &label, lit);
        let tip = if row.is_some() {
            tips::Control::FmPatch
        } else {
            tips::Control::FmImportSysex
        };
        tips::hover_with(&key, state.tooltips, tip, None);
        if key.clicked() {
            answer = Some(match row {
                Some(name) => CardAnswer::Play(name.clone()),
                None => CardAnswer::ImportSysex,
            });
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
        return None;
    }
    if answer.is_some() {
        state.fm_card = false;
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Kind;

    #[test]
    fn algo_round_trips_through_its_detents() {
        for algo in 0..ALGO_COUNT {
            assert_eq!(algo_from_position(algo_position(algo)), algo);
        }
        assert_eq!(algo_from_position(-3.0), 0);
        assert_eq!(algo_from_position(9.0), ALGO_COUNT - 1);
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
}
