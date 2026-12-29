//! The CEAZY machine's face: three tone dials and the `VIB WAVE`, `DCA KEY`, `DCW KEY` and `LINE` selectors, the
//! shared `ADSR` box, the `WAVE` and `DETUNE` boxes, and the patch heading in the DEVICE box that opens the shared card.
//!
//! Every dial, key, caption and patch field comes from `crate::ceazy_knobs`, so the face cannot disagree with the patch;
//! the deep 8-step envelopes and the second waveform/window stay patch-only. The face borrows the shared pitched shape
//! (`layout::knob_rows`, `boxed`, `row_env`, `stepper`) and the shared card adapter, with no second browser.

use eframe::egui::{Rect, Ui};

use acid_core::ceazy::{LineSelect, VibratoWave};

use crate::ceazy_banks;
use crate::ceazy_knobs::{self, CeazyKey, CeazyKnob, Group, KEY_FOLLOW_MAX};
use crate::ceazy_patches;
use crate::device::DeviceKind;
use crate::state::SharedState;

use super::{
    PanelState, arrow_selector, boxed, device_box, knob, layout, learn, row_env, row_perform,
    stepper, text, theme, tips, transport,
};

/// The `VIB WAVE` selector's stable interaction/focus id.
pub const VIB_WAVE_SELECTOR_ID: &str = "ceazy-vib-wave";
/// The `DCA KEY` selector's stable interaction/focus id.
pub const DCA_KEY_SELECTOR_ID: &str = "ceazy-dca-key";
/// The `DCW KEY` selector's stable interaction/focus id.
pub const DCW_KEY_SELECTOR_ID: &str = "ceazy-dcw-key";
/// The `LINE` selector's stable interaction/focus id.
pub const LINE_SELECTOR_ID: &str = "ceazy-line";

/// The `VIB WAVE` selector's cell: the fourth tone cell.
pub fn vib_wave_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 4]
}

/// The `DCA KEY` selector's cell: the fifth tone cell, after `VIB WAVE`.
pub fn dca_key_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 3]
}

/// The `DCW KEY` selector's cell: the sixth tone cell, after `DCA KEY`.
pub fn dcw_key_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 2]
}

/// The `LINE` selector's cell: the seventh knob cell, where the acid keeps its `ACCENT`.
pub fn line_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 1]
}

/// The stable drag/interaction id of one CEAZY dial; kept here so a rename cannot slip past the test.
fn dial_id(slot: usize) -> egui::Id {
    egui::Id::unique(("ceazy-knob", slot))
}

/// The name the heading shows: the CEAZY patch playing, or the starter bank's first voice while none is resolved.
fn patch_name(shared: &SharedState) -> String {
    shared
        .ceazy_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| ceazy_patches::takka_first_name().to_string())
}

/// Draw the CEAZY face: the tone row, the four selectors, the shared `ADSR` box, the `WAVE` and `DETUNE` boxes, and
/// the performance row with the patch heading in the `DEVICE` box.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    draw_tone(state, shared, ui, l, s, p);
    draw_vib_wave(state, shared, ui, l, s, p);
    draw_key_follow(state, shared, ui, l, s, p, false);
    draw_key_follow(state, shared, ui, l, s, p, true);
    draw_line(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "ceazy-amp-knob");
    draw_box(state, shared, ui, l, Group::Wave, s, p);
    draw_box(state, shared, ui, l, Group::Detune, s, p);
    let heading = device_box::layout(l, DeviceKind::Ceazy).patch;
    draw_heading(state, shared, ui, heading, s, p);
    row_perform::draw(state, shared, ui, l, s, p);
}

fn draw_tone(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let rows = layout::knob_rows(l.knobs.area);
    let band_height = l.knobs.area.height();
    let learning = learn::active(state.learn);
    let mut cell_index = 0usize;
    for knob_of in CeazyKnob::ALL {
        match knob_of.group() {
            Group::Tone => {}
            Group::Wave | Group::Detune => continue,
        }
        let Some(cell) = rows.tone.cells.get(cell_index).copied() else {
            break;
        };
        cell_index += 1;
        let index = knob_of.index();
        let before = state.ceazy_knobs[index];
        let tone = knob::tone_face_in(cell, band_height, s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.ceazy_knobs[index]
        };
        let response = knob::knob(
            &mut cell_ui,
            dial_id(index),
            knob_of.caption(),
            value,
            diameter,
            p,
        );
        tips::hover_value(
            &response,
            state.help(),
            tips::Control::for_ceazy_knob(knob_of),
            || knob_of.value_text(knob_of.read(shared)),
        );
        if learning {
            continue;
        }
        knob_of.publish(shared, state.ceazy_knobs[index]);
        if state.ceazy_knobs[index] != before {
            state.dirty = true;
        }
    }
}

fn draw_vib_wave(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = vib_wave_cell(l);
    let learning = learn::active(state.learn);
    let before = shared
        .ceazy_patch()
        .map(|patch| patch.vibrato_wave())
        .unwrap_or_else(|| acid_core::ceazy::default_patch().vibrato_wave());
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: VIB_WAVE_SELECTOR_ID,
            caption: "VIB WAVE",
            control: tips::Control::CeazyVibWave,
            target: None,
        },
        || format!("Vibrato wave {}", before.name()),
        |painter, rect| {
            arrow_selector::paint_well(painter, rect, before.name(), p.text, "", s, p);
        },
    );
    if learning {
        return;
    }
    if let Some(delta) = delta {
        let next = VibratoWave::from_index(stepper::stepped(
            before.index(),
            delta,
            VibratoWave::ALL.len(),
        ));
        if next.index() != before.index() {
            shared.edit_ceazy(|patch| patch.set_vibrato_wave(next));
            state.dirty = true;
        }
    }
}

fn draw_key_follow(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
    dcw: bool,
) {
    let (cell, id, caption, control) = if dcw {
        (
            dcw_key_cell(l),
            DCW_KEY_SELECTOR_ID,
            "DCW KEY",
            tips::Control::CeazyDcwKey,
        )
    } else {
        (
            dca_key_cell(l),
            DCA_KEY_SELECTOR_ID,
            "DCA KEY",
            tips::Control::CeazyDcaKey,
        )
    };
    let learning = learn::active(state.learn);
    let before = if dcw {
        ceazy_knobs::dcw_key_follow(shared)
    } else {
        ceazy_knobs::dca_key_follow(shared)
    };
    let value_text = format!("{caption} {before}");
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id,
            caption,
            control,
            target: None,
        },
        || value_text.clone(),
        |painter, rect| {
            arrow_selector::paint_well(painter, rect, &before.to_string(), p.text, "", s, p);
        },
    );
    if learning {
        return;
    }
    if let Some(delta) = delta {
        let next =
            stepper::stepped(usize::from(before), delta, usize::from(KEY_FOLLOW_MAX) + 1) as u8;
        if next != before {
            let changed = if dcw {
                ceazy_knobs::publish_dcw_key_follow(shared, next)
            } else {
                ceazy_knobs::publish_dca_key_follow(shared, next)
            };
            if changed {
                state.dirty = true;
            }
        }
    }
}

fn draw_line(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = line_cell(l);
    let learning = learn::active(state.learn);
    let before = shared
        .ceazy_patch()
        .map(|patch| patch.line_select())
        .unwrap_or_else(|| acid_core::ceazy::default_patch().line_select());
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: LINE_SELECTOR_ID,
            caption: "LINE",
            control: tips::Control::CeazyLine,
            target: None,
        },
        || format!("Line {}", before.name()),
        |painter, rect| {
            arrow_selector::paint_well(painter, rect, before.name(), p.text, "", s, p);
        },
    );
    if learning {
        return;
    }
    if let Some(delta) = delta {
        let next = LineSelect::from_index(stepper::stepped(
            before.index(),
            delta,
            LineSelect::ALL.len(),
        ));
        if next.index() != before.index() {
            shared.edit_ceazy(|patch| patch.set_line_select(next));
            state.dirty = true;
        }
    }
}

/// One of the two CEAZY boxes: its title, the three dials of `group`, and its two stacked keys.
fn draw_box(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    group: Group,
    s: f32,
    p: &theme::Palette,
) {
    let rows = layout::knob_rows(l.knobs.area);
    let (section, title) = match group {
        Group::Wave => (rows.lfo[0].area, "WAVE"),
        Group::Detune => (rows.lfo[1].area, "DETUNE"),
        Group::Tone => return,
    };
    let box_rects = boxed::rects(section);
    boxed::outline(ui.painter(), section, s, p);
    boxed::heading(ui.painter(), box_rects.heading, title, "", s, p);
    let learning = learn::active(state.learn);
    let mut dial_index = 0usize;
    for knob_of in CeazyKnob::ALL {
        match (knob_of.group(), group) {
            (Group::Wave, Group::Wave) | (Group::Detune, Group::Detune) => {}
            (Group::Tone, Group::Tone | Group::Wave | Group::Detune)
            | (Group::Wave, Group::Tone | Group::Detune)
            | (Group::Detune, Group::Tone | Group::Wave) => continue,
        }
        let Some(cell) = box_rects.knobs.get(dial_index).copied() else {
            break;
        };
        dial_index += 1;
        let index = knob_of.index();
        let before = state.ceazy_knobs[index];
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.ceazy_knobs[index]
        };
        let response = boxed::dial(ui, cell, dial_id(index), knob_of.caption(), value, s, p);
        tips::hover_value(
            &response,
            state.help(),
            tips::Control::for_ceazy_knob(knob_of),
            || knob_of.value_text(knob_of.read(shared)),
        );
        if learning {
            continue;
        }
        knob_of.publish(shared, state.ceazy_knobs[index]);
        if state.ceazy_knobs[index] != before {
            state.dirty = true;
        }
    }
    draw_keys(state, shared, ui, &box_rects.keys, group, s, p);
}

fn draw_keys(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    keys: &[Rect; 2],
    group: Group,
    s: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let mut key_index = 0usize;
    for key_of in CeazyKey::ALL {
        match (key_of.group(), group) {
            (Group::Wave, Group::Wave) | (Group::Detune, Group::Detune) => {}
            (Group::Tone, Group::Tone | Group::Wave | Group::Detune)
            | (Group::Wave, Group::Tone | Group::Detune)
            | (Group::Detune, Group::Tone | Group::Wave) => continue,
        }
        let Some(cell) = keys.get(key_index).copied() else {
            break;
        };
        key_index += 1;
        let lit = key_of.read(shared);
        let response = ui.interact(
            cell,
            egui::Id::unique(("ceazy-key", key_of.index())),
            egui::Sense::click(),
        );
        boxed::paint_key(ui.painter(), cell, key_of.caption(), lit, s, p);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        tips::hover(
            &response,
            state.help(),
            tips::Control::for_ceazy_key(key_of),
        );
        if !learning && response.clicked() && key_of.publish(shared) {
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
    theme::key_face(
        painter,
        cell,
        transport::key_scale(cell),
        state.patch_card.open,
        p,
    );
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
            ui.scope_id().with("ceazy-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("ceazy-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::CeazyPatch);
    if clicked {
        state.put_cards_away();
        state.patch_card.open = true;
        state.patch_card.scroll = 0;
        state.patch_card.bank_open = false;
        state.patch_card.bank_scroll = 0;
        state.patch_card.bank = shared
            .ceazy_voice()
            .map(|voice| voice.bank)
            .unwrap_or_else(|| ceazy_banks::CEAZY_BANK.to_string());
        state.patch_card.refresh = true;
    }
}

/// What a click on the CEAZY patch card asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(ceazy_banks::CeazyVoice),
    ImportSysex,
}

/// Draw the CEAZY patch card, if it is open, and answer a click.
#[must_use]
pub fn patch_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel: Rect,
    s: f32,
) -> Option<CardAnswer> {
    if !state.patch_card.open {
        return None;
    }
    // The card itself is synth-agnostic; the CEAZY adapter owns the fallback bank list and the vanished-bank reset. A
    // list another synth's adapter left behind is rebuilt from the starter and bundled banks (main refreshes it with
    // imports next).
    let ceazy_list = state
        .patch_card
        .banks
        .first()
        .is_some_and(|bank| bank.key == ceazy_banks::CEAZY_BANK);
    if !ceazy_list {
        state.patch_card.banks = ceazy_banks::banks(&[]);
    } else if !state
        .patch_card
        .banks
        .iter()
        .any(|bank| bank.key == state.patch_card.bank)
    {
        state.patch_card.bank = ceazy_banks::CEAZY_BANK.to_string();
    }
    let current = patch_name(shared);
    let voice = shared.ceazy_voice();
    let playing = match &voice {
        Some(voice) => (voice.bank.as_str(), voice.name.as_str()),
        None => (ceazy_banks::CEAZY_BANK, current.as_str()),
    };
    let tooltips = state.tooltips;
    let answer = super::patch_card::patch_card(
        ui,
        &mut state.patch_card,
        "CEAZY PATCH",
        Some(playing),
        super::patch_card::PatchTips {
            bank: tips::Control::CeazyBank,
            voice: tips::Control::CeazyPatch,
            import: tips::Control::CeazyImportSysex,
        },
        "IMPORT SYSEX",
        tooltips,
        panel,
        s,
    );
    answer.map(|answer| match answer {
        crate::patch::PatchAnswer::Play { bank, name } => {
            CardAnswer::Play(ceazy_banks::CeazyVoice { bank, name })
        }
        crate::patch::PatchAnswer::Import => CardAnswer::ImportSysex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceazy_dials_keep_their_stable_egui_ids() {
        for slot in 0..CeazyKnob::ALL.len() {
            assert_eq!(dial_id(slot), egui::Id::unique(("ceazy-knob", slot)));
        }
        assert_eq!(VIB_WAVE_SELECTOR_ID, "ceazy-vib-wave");
        assert_eq!(DCA_KEY_SELECTOR_ID, "ceazy-dca-key");
        assert_eq!(DCW_KEY_SELECTOR_ID, "ceazy-dcw-key");
        assert_eq!(LINE_SELECTOR_ID, "ceazy-line");
    }

    #[test]
    fn the_four_selectors_take_the_last_four_tone_cells_in_order() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let cells = layout::knob_rows(l.knobs.area).tone.cells;
        assert_eq!(vib_wave_cell(&l), cells[cells.len() - 4]);
        assert_eq!(dca_key_cell(&l), cells[cells.len() - 3]);
        assert_eq!(dcw_key_cell(&l), cells[cells.len() - 2]);
        assert_eq!(line_cell(&l), cells[cells.len() - 1]);
    }
}
