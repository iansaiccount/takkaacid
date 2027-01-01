//! The TEXZY machine's face: the six tone dials and `ALGO` over eight, the ADSR/LFO box row, and the patch heading in
//! the DEVICE box that opens the card.
//!
//! This is the FM face with the selector clamped to the TEXZY's eight algorithms and its own patch-card adapter; see
//! `plans/phase 43/04-tx81z.md` (Option A). The six dials genuinely are the 303's filter/VCA controls — the output stage
//! is shared — so their captions, tips and learn targets come from the shared `Knob` catalogue.

use eframe::egui::{Rect, Ui};

use crate::knobs::Knob;
use crate::state::{SharedState, TEXZY_ALGO_COUNT};
use crate::texzy_banks;

use super::sampler_panel::dials;
use super::{
    PanelState, device_box, display, face, knob, layout, learn, panel, row_env, row_lfo,
    row_perform, stepper, text, theme, tips, transport,
};

/// The `ALGO` selector's stable interaction/focus id.
pub const ALGO_SELECTOR_ID: &str = "texzy-algo";

/// The `ALGO` selector's cell: the seventh knob cell, where the acid keeps its `ACCENT`.
pub fn algo_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[Knob::ALL.len() - 1]
}

fn patch_name(shared: &SharedState) -> String {
    shared
        .texzy_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| acid_core::texzy::default_patch().name)
}

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past the test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("texzy-knob", slot_index))
}

/// Draw the TEXZY face: six tone dials and `ALGO`, the ADSR/LFO box row, and the performance row with the patch heading
/// in the `DEVICE` box.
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
        let auto_target = crate::automation::AutomationTarget::Knob {
            device: state.face_device_number(),
            knob: knob_of,
        };
        let hand = face::hand_begin(state, auto_target, before, learning);
        let mut value = hand.value;
        let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let target = knob_of.learn_target(device);
        let response = knob::knob(
            &mut cell_ui,
            tone_knob_id(slot_index),
            knob_of.label(shared),
            &mut value,
            diameter,
            p,
        );
        if hand.automated {
            face::paint_automated(ui.painter(), tone.face, s, p);
        }
        let shown = if hand.editable { value } else { hand.value };
        learn::hover_value(
            &response,
            state,
            tips::Control::for_knob(knob_of),
            target,
            || {
                format!(
                    "{}{}",
                    knob_of.value_text(shown),
                    if hand.automated { " (automated)" } else { "" }
                )
            },
        );
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), cell, s, p, outline);
        }
        if learning {
            super::controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-texzy-knob-{slot_index}"),
                cell,
                target,
            );
            continue;
        }
        if let Some(published) = face::hand_finish(state, auto_target, &hand, &response, value) {
            state.knobs[slot_index] = published;
            knob_of.publish(shared, state.knobs[slot_index]);
            if state.knobs[slot_index] != before {
                state.dirty = true;
            }
        }
    }
    draw_algo(state, shared, ui, l, s, p);
    row_env::draw(state, shared, ui, l, s, p, "texzy-amp-knob");

    let heading = device_box::layout(l).patch;
    draw_heading(state, shared, ui, heading, s, p);
    row_lfo::draw(state, shared, ui, l, s, p, "texzy-lfo");
    row_perform::draw(state, shared, ui, l, s, p);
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
    let before = shared.texzy_algo();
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
            control: tips::Control::TexzyAlgo,
            target: Some(target),
        },
        || {
            format!(
                "Algorithm {} of {}",
                usize::from(before) + 1,
                TEXZY_ALGO_COUNT
            )
        },
        |painter, rect| display::paint_display(painter, rect, &text, "", s, p),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        let performance = std::sync::Arc::clone(&state.performance);
        super::controls::learn_pick(ui, state, &performance, "learn-texzy-algo", cell, target);
    } else if let Some(delta) = delta {
        let next = stepper::stepped(usize::from(before), delta, TEXZY_ALGO_COUNT) as u8;
        shared.set_texzy_algo(next);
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
            ui.scope_id().with("texzy-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("texzy-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::TexzyPatch);
    if clicked {
        state.put_cards_away();
        state.patch_card.open_on(
            shared
                .texzy_voice()
                .map(|voice| voice.bank)
                .unwrap_or_else(|| texzy_banks::TEXZY_BANK.to_string()),
        );
        state.patch_card.refresh = true;
    }
}

/// What a click on the TEXZY patch card asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(texzy_banks::TexzyVoice),
    ImportSysex,
}

/// Draw the TEXZY patch card, if it is open, and answer a click.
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
    // The card itself is synth-agnostic; the TEXZY adapter owns the fallback bank list and the vanished-bank reset. A
    // list another synth's adapter left behind is rebuilt from the starter bank (main refreshes it with imports next).
    let texzy_list = state
        .patch_card
        .banks
        .first()
        .is_some_and(|bank| bank.key == texzy_banks::TEXZY_BANK);
    if !texzy_list {
        state.patch_card.banks = texzy_banks::banks(&[]);
    } else if !state
        .patch_card
        .banks
        .iter()
        .any(|bank| bank.key == state.patch_card.bank)
    {
        state.patch_card.bank = texzy_banks::TEXZY_BANK.to_string();
    }
    let current = patch_name(shared);
    let voice = shared.texzy_voice();
    let playing = match &voice {
        Some(voice) => (voice.bank.as_str(), voice.name.as_str()),
        None => (texzy_banks::TEXZY_BANK, current.as_str()),
    };
    let tooltips = state.tooltips;
    let answer = super::patch_card::patch_card(
        ui,
        &mut state.patch_card,
        "TEXZY PATCH",
        Some(playing),
        super::patch_card::PatchTips {
            bank: tips::Control::TexzyBank,
            voice: tips::Control::TexzyPatch,
            import: tips::Control::TexzyImportSysex,
        },
        "IMPORT SYSEX",
        tooltips,
        panel,
        s,
    );
    answer.map(|answer| match answer {
        crate::patch::PatchAnswer::Play { bank, name } => {
            CardAnswer::Play(texzy_banks::TexzyVoice { bank, name })
        }
        crate::patch::PatchAnswer::Edit { .. } => {
            unreachable!("the TEXZY card passes no editable rows")
        }
        crate::patch::PatchAnswer::Import => CardAnswer::ImportSysex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Kind;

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
            assert_eq!(tone_knob_id(slot), egui::Id::unique(("texzy-knob", slot)));
        }
    }

    #[test]
    fn the_algo_selector_sits_in_the_last_tone_cell() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let cells = layout::knob_rows(l.knobs.area).tone.cells;
        assert_eq!(algo_cell(&l), cells[cells.len() - 1]);
        assert_eq!(ALGO_SELECTOR_ID, "texzy-algo");
    }
}
