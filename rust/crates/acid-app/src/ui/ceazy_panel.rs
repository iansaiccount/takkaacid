//! The CEAZY machine's face: three tone dials and the `VIB WAVE`, `DCA KEY`, `DCW KEY` and `LINE` pickers, the shared
//! `ADSR` box, the `WAVE` box with `WAVE 1`, `WAVE 2` and `OCTAVE` pickers, the `DETUNE` box with `OCT` and `NOTE`
//! pickers and the `FINE` dial, and the patch heading in the DEVICE box that opens the shared card.
//!
//! Every dial, picker, key, caption and patch field comes from `crate::ceazy_knobs`, so the face cannot disagree with
//! the patch; the deep 8-step envelopes and the second waveform/window stay patch-only. The face borrows the shared
//! pitched shape (`layout::knob_rows`, `boxed`, `row_env`, `stepper`) and the shared card adapter, with no second browser.

use eframe::egui::{Rect, Ui};

use crate::ceazy_banks;
use crate::ceazy_knobs::{CeazyKey, CeazyKnob, CeazyPicker, Group};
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

/// The stable interaction/focus id of one CEAZY picker. The tone-row ids are the public constants; box pickers are
/// not keyboard-focusable, but their ids still keep their click state stable.
fn picker_id(picker: CeazyPicker) -> &'static str {
    match picker {
        CeazyPicker::VibWave => VIB_WAVE_SELECTOR_ID,
        CeazyPicker::DcaKey => DCA_KEY_SELECTOR_ID,
        CeazyPicker::DcwKey => DCW_KEY_SELECTOR_ID,
        CeazyPicker::Line => LINE_SELECTOR_ID,
        CeazyPicker::Wave1 => "ceazy-wave-1",
        CeazyPicker::Wave2 => "ceazy-wave-2",
        CeazyPicker::Octave => "ceazy-octave",
        CeazyPicker::DetuneOct => "ceazy-detune-oct",
        CeazyPicker::DetuneNote => "ceazy-detune-note",
    }
}

/// The cell a box picker occupies inside its box's knob band.
fn box_picker_cell(l: &layout::PanelLayout, picker: CeazyPicker) -> Rect {
    let rows = layout::knob_rows(l.knobs.area);
    let area = match picker.group() {
        Group::Wave => rows.lfo[0].area,
        Group::Detune => rows.lfo[1].area,
        Group::Tone => unreachable!("tone-row pickers are not drawn in a box"),
    };
    let rects = boxed::rects(area);
    rects.knobs[picker.slot()]
}

/// The interactive area of a box picker: the cell above its caption row.
fn box_picker_area(cell: Rect, s: f32) -> Rect {
    let bottom = (cell.bottom() - 16.0 * s).max(cell.top() + 1.0);
    Rect::from_min_max(cell.min, egui::pos2(cell.max.x, bottom))
}

/// The arrow/well layout of one box picker, for the live tests to click its arrows and well.
pub fn box_picker_layout(
    l: &layout::PanelLayout,
    picker: CeazyPicker,
    s: f32,
) -> arrow_selector::ArrowLayout {
    arrow_selector::layout(box_picker_area(box_picker_cell(l, picker), s))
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
    draw_tone_pickers(state, shared, ui, l, s, p);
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

/// The four tone-row pickers, after the three tone dials.
fn draw_tone_pickers(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    for picker in CeazyPicker::ALL {
        if !matches!(picker.group(), Group::Tone) {
            continue;
        }
        draw_tone_picker(state, shared, ui, l, picker, s, p);
    }
}

fn draw_tone_picker(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    picker: CeazyPicker,
    s: f32,
    p: &theme::Palette,
) {
    let rows = layout::knob_rows(l.knobs.area);
    let tone_dials = CeazyKnob::ALL
        .iter()
        .filter(|knob| matches!(knob.group(), Group::Tone))
        .count();
    let cell = rows.tone.cells[tone_dials + picker.slot()];
    let band_height = l.knobs.area.height();
    let learning = learn::active(state.learn);
    let shown = picker.well_text(shared);
    let delta = stepper::draw(
        ui,
        state,
        s,
        p,
        stepper::Selector {
            cell,
            band_height,
            id: picker_id(picker),
            caption: picker.caption(),
            control: tips::Control::for_ceazy_picker(picker),
            target: None,
        },
        || format!("{} {}", picker.caption(), picker.value_text(shared)),
        |painter, rect| {
            arrow_selector::paint_well(
                painter,
                rect,
                &shown,
                arrow_selector::value_ink(true, p),
                "",
                s,
                p,
            );
        },
    );
    if learning {
        return;
    }
    if let Some(delta) = delta
        && picker.step(shared, delta)
    {
        state.dirty = true;
    }
}

/// One compact box picker: the same stacked arrow keys and recessed well as the tone-row selectors, fitted into a
/// box knob cell with its caption on the box's caption baseline.
fn draw_box_picker(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    picker: CeazyPicker,
    s: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let selector = arrow_selector::layout(box_picker_area(cell, s));
    let control = tips::Control::for_ceazy_picker(picker);
    let shown = picker.well_text(shared);
    let detail = picker.value_text(shared);
    let id = picker_id(picker);
    let mut delta = None;
    for (which, rect, up) in [(1i8, selector.up, true), (-1i8, selector.down, false)] {
        let response = ui.interact(
            rect,
            egui::Id::unique((id, if up { "up" } else { "down" })),
            egui::Sense::click(),
        );
        arrow_selector::paint_arrow(
            ui.painter(),
            rect,
            up,
            response.hovered(),
            transport::key_scale(rect),
            p,
        );
        tips::hover_value(&response, state.help(), control, || detail.clone());
        if response.clicked() && !learning {
            delta = Some(which);
        }
    }
    let display_response = ui.interact(
        selector.display,
        egui::Id::unique((id, "display")),
        egui::Sense::hover(),
    );
    tips::hover_value(&display_response, state.help(), control, || detail.clone());
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    arrow_selector::paint_well(
        ui.painter(),
        selector.display,
        &shown,
        arrow_selector::value_ink(true, p),
        "",
        s,
        p,
    );
    let caption = picker.caption();
    let font = boxed::fitted_font(
        ui.painter(),
        caption,
        egui::FontId::monospace(9.0 * s),
        cell.width(),
    );
    ui.painter().text(
        egui::pos2(cell.center().x, cell.bottom() - 8.0 * s),
        egui::Align2::CENTER_CENTER,
        caption,
        font,
        p.silkscreen,
    );
    if learning {
        return;
    }
    if let Some(delta) = delta
        && picker.step(shared, delta)
    {
        state.dirty = true;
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
    let mut slot = 0usize;
    for picker in CeazyPicker::ALL {
        let belongs = match (picker.group(), group) {
            (Group::Wave, Group::Wave) | (Group::Detune, Group::Detune) => true,
            (Group::Tone, Group::Tone | Group::Wave | Group::Detune)
            | (Group::Wave, Group::Tone | Group::Detune)
            | (Group::Detune, Group::Tone | Group::Wave) => false,
        };
        if !belongs {
            continue;
        }
        let Some(cell) = box_rects.knobs.get(slot).copied() else {
            break;
        };
        slot += 1;
        draw_box_picker(state, shared, ui, cell, picker, s, p);
    }
    for knob_of in CeazyKnob::ALL {
        let belongs = match (knob_of.group(), group) {
            (Group::Wave, Group::Wave) | (Group::Detune, Group::Detune) => true,
            (Group::Tone, Group::Tone | Group::Wave | Group::Detune)
            | (Group::Wave, Group::Tone | Group::Detune)
            | (Group::Detune, Group::Tone | Group::Wave) => false,
        };
        if !belongs {
            continue;
        }
        let Some(cell) = box_rects.knobs.get(slot).copied() else {
            break;
        };
        slot += 1;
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

    #[test]
    fn the_box_pickers_sit_in_their_boxes_with_stable_ids() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let rows = layout::knob_rows(l.knobs.area);
        let wave = boxed::rects(rows.lfo[0].area).knobs;
        for (picker, slot) in [
            (CeazyPicker::Wave1, 0),
            (CeazyPicker::Wave2, 1),
            (CeazyPicker::Octave, 2),
        ] {
            assert_eq!(box_picker_cell(&l, picker), wave[slot]);
        }
        let detune = boxed::rects(rows.lfo[1].area).knobs;
        for (picker, slot) in [(CeazyPicker::DetuneOct, 0), (CeazyPicker::DetuneNote, 1)] {
            assert_eq!(box_picker_cell(&l, picker), detune[slot]);
        }
        assert_eq!(picker_id(CeazyPicker::Wave1), "ceazy-wave-1");
        assert_eq!(picker_id(CeazyPicker::Wave2), "ceazy-wave-2");
        assert_eq!(picker_id(CeazyPicker::Octave), "ceazy-octave");
        assert_eq!(picker_id(CeazyPicker::DetuneOct), "ceazy-detune-oct");
        assert_eq!(picker_id(CeazyPicker::DetuneNote), "ceazy-detune-note");
    }
}
