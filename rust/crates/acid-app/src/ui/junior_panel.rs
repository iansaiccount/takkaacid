//! The JUNIOR machine's face: the six JUNIOR tone dials and `WAVE`, the shared `ADSR` box, the JUNIOR-captioned `LFO`
//! and `VCF` boxes, and the patch heading in the DEVICE box.
//!
//! The layout is the shared pitched shape (`layout::knob_rows`, `boxed` and `row_env`), but every dial's identity,
//! caption, tooltip, learn target and patch field comes from `crate::junior_knobs`, so the face cannot disagree with the
//! learn map or the engine's patch.

use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use acid_core::junior::{Chorus, Wave};

use crate::device::DeviceKind;

use crate::junior_banks;
use crate::junior_knobs::{self, Group, JuniorKnob};
use crate::junior_patches;
use crate::midi::performance::PerformanceTarget;
use crate::state::SharedState;

use super::{
    PanelState, boxed, device_box, knob, layout, learn, panel, row_env, row_perform, stepper, text,
    theme, tips, transport, wave_picture,
};

/// The `WAVE` selector's stable interaction/focus id.
pub const WAVE_SELECTOR_ID: &str = "junior-wave";

/// The `WAVE` selector's cell: the seventh knob cell, where the acid keeps its `ACCENT`.
pub fn wave_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 1]
}

/// The stable drag/interaction id of one Junior dial; kept here so a rename cannot slip past the test.
fn dial_id(slot: usize) -> egui::Id {
    egui::Id::unique(("junior-knob", slot))
}

/// The name the heading shows: the Junior patch playing, or the starter bank's first voice while none is resolved.
fn patch_name(shared: &SharedState) -> String {
    shared
        .junior_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| junior_patches::takka_first_name().to_string())
}

/// Draw the Junior face: the tone row, the two boxes and the performance row with the patch heading in the `DEVICE`
/// box.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let rows = layout::knob_rows(l.knobs.area);
    draw_tone(state, shared, ui, &rows, l.knobs.area.height(), s, p);
    draw_wave(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "junior-amp-knob");
    draw_box(state, shared, ui, l, Group::Lfo, s, p);
    draw_box(state, shared, ui, l, Group::Vcf, s, p);
    let heading = device_box::layout(l, DeviceKind::Junior).patch;
    draw_heading(state, shared, ui, heading, s, p);
    row_perform::draw(state, shared, ui, l, s, p);
}

fn draw_tone(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rows: &layout::KnobRows,
    band_height: f32,
    s: f32,
    p: &theme::Palette,
) {
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let mut cell_index = 0usize;
    for knob_of in JuniorKnob::ALL {
        match knob_of.group() {
            Group::Tone => {}
            Group::Lfo | Group::Vcf => continue,
        }
        let Some(cell) = rows.tone.cells.get(cell_index).copied() else {
            break;
        };
        cell_index += 1;
        let index = knob_of.index();
        let before = state.junior_knobs[index];
        let tone = knob::tone_face_in(cell, band_height, s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.junior_knobs[index]
        };
        let response = knob::knob(
            &mut cell_ui,
            dial_id(index),
            knob_of.caption(),
            value,
            diameter,
            p,
        );
        learn::hover_value(
            &response,
            state,
            tips::Control::for_junior_knob(knob_of),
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
                &format!("learn-junior-knob-{index}"),
                cell,
                target,
            );
            continue;
        }
        knob_of.publish(shared, state.junior_knobs[index]);
        if state.junior_knobs[index] != before {
            state.dirty = true;
        }
    }
}

fn draw_wave(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = wave_cell(l);
    let before = junior_knobs::wave(shared);
    let learning = learn::active(state.learn);
    let device = state.face_device();
    let target = PerformanceTarget::JuniorWave { device };
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height: l.knobs.area.height(),
            id: WAVE_SELECTOR_ID,
            caption: "WAVE",
            control: tips::Control::JuniorWave,
            target: Some(target),
        },
        || format!("Wave {}", before.name()),
        |painter, rect| wave_picture::draw_wave(painter, rect, before, p.silkscreen, 2.0 * s),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = Arc::clone(&state.performance);
        super::controls::learn_pick(ui, state, &performance, "learn-junior-wave", cell, target);
    } else if let Some(delta) = delta {
        let next = Wave::from_index(stepper::stepped(before.index(), delta, Wave::ALL.len()));
        junior_knobs::set_wave(shared, next);
        if next.index() != before.index() {
            state.dirty = true;
        }
    }
}

/// One of the two Junior boxes: its title, the three dials of `group`, and — on the `VCF` box — the chorus keys.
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
        Group::Lfo => (rows.lfo[0].area, "LFO"),
        Group::Vcf => (rows.lfo[1].area, "VCF"),
        Group::Tone => return,
    };
    let box_rects = boxed::rects(section);
    boxed::outline(ui.painter(), section, s, p);
    boxed::heading(ui.painter(), box_rects.heading, title, "", s, p);
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let mut dial_index = 0usize;
    for knob_of in JuniorKnob::ALL {
        match (knob_of.group(), group) {
            (Group::Lfo, Group::Lfo) | (Group::Vcf, Group::Vcf) => {}
            (Group::Tone, Group::Tone | Group::Lfo | Group::Vcf)
            | (Group::Lfo, Group::Tone | Group::Vcf)
            | (Group::Vcf, Group::Tone | Group::Lfo) => continue,
        }
        let Some(cell) = box_rects.knobs.get(dial_index).copied() else {
            break;
        };
        dial_index += 1;
        let index = knob_of.index();
        let before = state.junior_knobs[index];
        let target = knob_of.learn_target(device);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.junior_knobs[index]
        };
        let response = boxed::dial(ui, cell, dial_id(index), knob_of.caption(), value, s, p);
        learn::hover_value(
            &response,
            state,
            tips::Control::for_junior_knob(knob_of),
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
                &format!("learn-junior-knob-{index}"),
                cell,
                target,
            );
            continue;
        }
        knob_of.publish(shared, state.junior_knobs[index]);
        if state.junior_knobs[index] != before {
            state.dirty = true;
        }
    }
    match group {
        Group::Vcf => draw_chorus_keys(state, shared, ui, &box_rects.keys, s, p),
        Group::Tone | Group::Lfo => {}
    }
}

fn draw_chorus_keys(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    keys: &[Rect; 2],
    s: f32,
    p: &theme::Palette,
) {
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let current = junior_knobs::chorus(shared);
    let target = PerformanceTarget::JuniorChorus { device };
    let mut key_index = 0usize;
    for mode in Chorus::ALL {
        let Some(caption) = junior_knobs::chorus_key_caption(mode) else {
            continue;
        };
        let Some(cell) = keys.get(key_index).copied() else {
            break;
        };
        let lit = current.index() == mode.index();
        let response = ui.interact(
            cell,
            egui::Id::unique(("junior-chorus", key_index)),
            egui::Sense::click(),
        );
        boxed::paint_key(ui.painter(), cell, caption, lit, s, p);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if response.clicked() {
            if learning {
                learn::pick(state, &performance, target);
            } else {
                let next = junior_knobs::chorus_after_click(current, mode);
                junior_knobs::set_chorus(shared, next);
                if next.index() != current.index() {
                    state.dirty = true;
                }
            }
        }
        learn::hover(&response, state, tips::Control::JuniorChorus, target);
        key_index += 1;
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
            ui.scope_id().with("junior-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("junior-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::JuniorPatch);
    if clicked {
        state.put_cards_away();
        state.patch_card.open = true;
        state.patch_card.scroll = 0;
        state.patch_card.bank_open = false;
        state.patch_card.bank_scroll = 0;
        // The default bank key and the `JUNIOR PATCH` card adapter live in `junior_banks`/`patch_card` above.
        state.patch_card.bank = shared
            .junior_voice()
            .map(|voice| voice.bank)
            .unwrap_or_else(|| junior_banks::JUNIOR_BANK.to_string());
        state.patch_card.refresh = true;
    }
}

/// What a click on the Junior patch card asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(junior_banks::JuniorVoice),
    ImportSysex,
}

/// Draw the Junior patch card, if it is open, and answer a click.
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
    // The card itself is synth-agnostic; the Junior adapter owns the fallback bank list and the vanished-bank reset. A
    // list another synth's adapter left behind is rebuilt from the starter bank (main refreshes it with imports next).
    let junior_list = state
        .patch_card
        .banks
        .first()
        .is_some_and(|bank| bank.key == junior_banks::JUNIOR_BANK);
    if !junior_list {
        state.patch_card.banks = junior_banks::banks(&[]);
    } else if !state
        .patch_card
        .banks
        .iter()
        .any(|bank| bank.key == state.patch_card.bank)
    {
        state.patch_card.bank = junior_banks::JUNIOR_BANK.to_string();
    }
    let current = patch_name(shared);
    let voice = shared.junior_voice();
    let playing = match &voice {
        Some(voice) => (voice.bank.as_str(), voice.name.as_str()),
        None => (junior_banks::JUNIOR_BANK, current.as_str()),
    };
    let tooltips = state.tooltips;
    let answer = super::patch_card::patch_card(
        ui,
        &mut state.patch_card,
        "JUNIOR PATCH",
        Some(playing),
        super::patch_card::PatchTips {
            bank: tips::Control::JuniorBank,
            voice: tips::Control::JuniorPatch,
            import: tips::Control::JuniorImportSysex,
        },
        "IMPORT SYSEX",
        tooltips,
        panel,
        s,
    );
    answer.map(|answer| match answer {
        crate::patch::PatchAnswer::Play { bank, name } => {
            CardAnswer::Play(junior_banks::JuniorVoice { bank, name })
        }
        crate::patch::PatchAnswer::Import => CardAnswer::ImportSysex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_knobs_keep_their_stable_egui_ids() {
        for slot in 0..JuniorKnob::ALL.len() {
            assert_eq!(dial_id(slot), egui::Id::unique(("junior-knob", slot)));
        }
        assert_eq!(WAVE_SELECTOR_ID, "junior-wave");
    }

    #[test]
    fn the_wave_selector_sits_in_the_last_tone_cell() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let cells = layout::knob_rows(l.knobs.area).tone.cells;
        assert_eq!(wave_cell(&l), cells[cells.len() - 1]);
    }
}
