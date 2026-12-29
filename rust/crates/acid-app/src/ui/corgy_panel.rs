//! The CORGY machine's face: six tone dials and the `MODE` selector, the shared `ADSR` box, the
//! `OSC` box with `OSC 1`, `OSC 2`, `INTERVAL`, `MONO` and `HOLD`, the `MOD` box with `OCT 1`,
//! `OCT 2`, `DETUNE`, `P SYNC` and `V SYNC`, and the patch heading in the DEVICE box that opens
//! the shared card.
//!
//! Every dial, picker, key, caption and patch field comes from `crate::corgy_knobs`, so the face
//! cannot disagree with the patch; the deep envelopes, MG waveforms/frequencies/delays, EG
//! switches, OSC2 delay, aftertouch/joystick and effects stay patch-only. The face borrows the
//! shared pitched shape (`layout::knob_rows`, `boxed`, `row_env`, `stepper`) and the shared card
//! adapter, with no second browser.

use eframe::egui::{Rect, Ui};

use crate::corgy_banks;
use crate::corgy_knobs::{CorgyKey, CorgyKnob, CorgyPicker, Group};
use crate::corgy_patches;
use crate::device::DeviceKind;
use crate::state::SharedState;

use super::{
    PanelState, arrow_selector, boxed, device_box, knob, layout, learn, row_env, row_perform,
    stepper, text, theme, tips, transport,
};

/// The `MODE` selector's stable interaction/focus id.
pub const MODE_SELECTOR_ID: &str = "corgy-mode";
/// The `OSC 1` selector's stable interaction/focus id.
pub const OSC_1_SELECTOR_ID: &str = "corgy-osc-1";
/// The `OSC 2` selector's stable interaction/focus id.
pub const OSC_2_SELECTOR_ID: &str = "corgy-osc-2";
/// The `INTERVAL` selector's stable interaction/focus id.
pub const INTERVAL_SELECTOR_ID: &str = "corgy-interval";
/// The `OCT 1` selector's stable interaction/focus id.
pub const OCT_1_SELECTOR_ID: &str = "corgy-oct-1";
/// The `OCT 2` selector's stable interaction/focus id.
pub const OCT_2_SELECTOR_ID: &str = "corgy-oct-2";

/// The `MODE` selector's cell: the seventh and last tone cell, after the six tone dials.
pub fn mode_cell(l: &layout::PanelLayout) -> Rect {
    layout::knob_rows(l.knobs.area).tone.cells[layout::KNOB_COUNT - 1]
}

/// The stable drag/interaction id of one CORGY dial; kept here so a rename cannot slip past the test.
fn dial_id(slot: usize) -> egui::Id {
    egui::Id::unique(("corgy-knob", slot))
}

/// The stable interaction/focus id of one CORGY picker. The tone-row id is the public constant; box
/// pickers are not keyboard-focusable, but their ids still keep their click state stable.
fn picker_id(picker: CorgyPicker) -> &'static str {
    match picker {
        CorgyPicker::Mode => MODE_SELECTOR_ID,
        CorgyPicker::Osc1 => OSC_1_SELECTOR_ID,
        CorgyPicker::Osc2 => OSC_2_SELECTOR_ID,
        CorgyPicker::Interval => INTERVAL_SELECTOR_ID,
        CorgyPicker::Oct1 => OCT_1_SELECTOR_ID,
        CorgyPicker::Oct2 => OCT_2_SELECTOR_ID,
    }
}

/// Whether two face groups are the same box.
fn belongs(a: Group, b: Group) -> bool {
    match (a, b) {
        (Group::Tone, Group::Tone) | (Group::Osc, Group::Osc) | (Group::Mod, Group::Mod) => true,
        (Group::Tone, Group::Osc | Group::Mod)
        | (Group::Osc, Group::Tone | Group::Mod)
        | (Group::Mod, Group::Tone | Group::Osc) => false,
    }
}

/// The cell a box picker occupies inside its box's knob band.
pub fn box_picker_cell(l: &layout::PanelLayout, picker: CorgyPicker) -> Rect {
    let rows = layout::knob_rows(l.knobs.area);
    let area = match picker.group() {
        Group::Osc => rows.lfo[0].area,
        Group::Mod => rows.lfo[1].area,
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
    picker: CorgyPicker,
    s: f32,
) -> arrow_selector::ArrowLayout {
    arrow_selector::layout(box_picker_area(box_picker_cell(l, picker), s))
}

/// The cell a CORGY dial occupies: a tone cell for the six tone dials, and the last `MOD` knob cell
/// for `DETUNE`.
pub fn dial_cell(l: &layout::PanelLayout, knob: CorgyKnob) -> Rect {
    let rows = layout::knob_rows(l.knobs.area);
    match knob.group() {
        Group::Tone => {
            let slot = CorgyKnob::ALL
                .iter()
                .filter(|other| belongs(other.group(), Group::Tone))
                .position(|other| *other == knob)
                .expect("every tone dial is in its group");
            rows.tone.cells[slot]
        }
        Group::Mod => {
            let pickers = CorgyPicker::ALL
                .iter()
                .filter(|other| belongs(other.group(), Group::Mod))
                .count();
            let slot = CorgyKnob::ALL
                .iter()
                .filter(|other| belongs(other.group(), Group::Mod))
                .position(|other| *other == knob)
                .expect("every MOD dial is in its group");
            boxed::rects(rows.lfo[1].area).knobs[pickers + slot]
        }
        Group::Osc => unreachable!("no CORGY dial is in the OSC box"),
    }
}

/// The cell one CORGY box key occupies in its box's right-hand column.
pub fn key_cell(l: &layout::PanelLayout, key: CorgyKey) -> Rect {
    let rows = layout::knob_rows(l.knobs.area);
    let group = key.group();
    let slot = CorgyKey::ALL
        .iter()
        .filter(|other| belongs(other.group(), group))
        .position(|other| *other == key)
        .expect("every key is in its group");
    let rects = match group {
        Group::Osc => boxed::rects(rows.lfo[0].area),
        Group::Mod => boxed::rects(rows.lfo[1].area),
        Group::Tone => unreachable!("no CORGY key is in the tone row"),
    };
    rects.keys[slot]
}

/// The name the heading shows: the CORGY patch playing, or the starter bank's first voice while
/// none is resolved.
fn patch_name(shared: &SharedState) -> String {
    shared
        .corgy_patch()
        .map(|patch| patch.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| corgy_patches::takka_first_name().to_string())
}

/// Draw the CORGY face: the tone row, the `MODE` selector, the shared `ADSR` box, the `OSC` and
/// `MOD` boxes, and the performance row with the patch heading in the `DEVICE` box.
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
    row_env::draw(state, shared, ui, l, s, p, "corgy-amp-knob");
    draw_box(state, shared, ui, l, Group::Osc, s, p);
    draw_box(state, shared, ui, l, Group::Mod, s, p);
    let heading = device_box::layout(l, DeviceKind::Corgy).patch;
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
    for knob_of in CorgyKnob::ALL {
        if !belongs(knob_of.group(), Group::Tone) {
            continue;
        }
        let Some(cell) = rows.tone.cells.get(cell_index).copied() else {
            break;
        };
        cell_index += 1;
        let index = knob_of.index();
        let before = state.corgy_knobs[index];
        let tone = knob::tone_face_in(cell, band_height, s);
        let diameter = tone.diameter;
        let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
        cell_ui.set_clip_rect(cell);
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.corgy_knobs[index]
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
            tips::Control::for_corgy_knob(knob_of),
            || knob_of.value_text(knob_of.read(shared)),
        );
        if learning {
            continue;
        }
        knob_of.publish(shared, state.corgy_knobs[index]);
        if state.corgy_knobs[index] != before {
            state.dirty = true;
        }
    }
}

/// The tone-row `MODE` picker, after the six tone dials.
fn draw_tone_pickers(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    for picker in CorgyPicker::ALL {
        if !belongs(picker.group(), Group::Tone) {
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
    picker: CorgyPicker,
    s: f32,
    p: &theme::Palette,
) {
    let rows = layout::knob_rows(l.knobs.area);
    let tone_dials = CorgyKnob::ALL
        .iter()
        .filter(|knob| belongs(knob.group(), Group::Tone))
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
            control: tips::Control::for_corgy_picker(picker),
            target: None,
        },
        || format!("{} {}", picker.caption(), picker.value_text(shared)),
        |painter, rect| {
            arrow_selector::paint_well(painter, rect, &shown, p.text, "", s, p);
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

/// One compact box picker: the same stacked arrow keys and recessed well as the tone-row `MODE`
/// selector, fitted into a box knob cell with its caption on the box's caption baseline.
fn draw_box_picker(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    picker: CorgyPicker,
    s: f32,
    p: &theme::Palette,
) {
    let learning = learn::active(state.learn);
    let selector = arrow_selector::layout(box_picker_area(cell, s));
    let control = tips::Control::for_corgy_picker(picker);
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
    arrow_selector::paint_well(ui.painter(), selector.display, &shown, p.text, "", s, p);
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

/// One of the two CORGY boxes: its title, its pickers, its `DETUNE` or no dial, and its two stacked
/// keys.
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
        Group::Osc => (rows.lfo[0].area, "OSC"),
        Group::Mod => (rows.lfo[1].area, "MOD"),
        Group::Tone => return,
    };
    let box_rects = boxed::rects(section);
    boxed::outline(ui.painter(), section, s, p);
    boxed::heading(ui.painter(), box_rects.heading, title, "", s, p);
    let learning = learn::active(state.learn);
    let mut slot = 0usize;
    for picker in CorgyPicker::ALL {
        if !belongs(picker.group(), group) {
            continue;
        }
        let Some(cell) = box_rects.knobs.get(slot).copied() else {
            break;
        };
        slot += 1;
        draw_box_picker(state, shared, ui, cell, picker, s, p);
    }
    for knob_of in CorgyKnob::ALL {
        if !belongs(knob_of.group(), group) {
            continue;
        }
        let Some(cell) = box_rects.knobs.get(slot).copied() else {
            break;
        };
        slot += 1;
        let index = knob_of.index();
        let before = state.corgy_knobs[index];
        let mut scratch = before;
        let value = if learning {
            &mut scratch
        } else {
            &mut state.corgy_knobs[index]
        };
        let response = boxed::dial(ui, cell, dial_id(index), knob_of.caption(), value, s, p);
        tips::hover_value(
            &response,
            state.help(),
            tips::Control::for_corgy_knob(knob_of),
            || knob_of.value_text(knob_of.read(shared)),
        );
        if learning {
            continue;
        }
        knob_of.publish(shared, state.corgy_knobs[index]);
        if state.corgy_knobs[index] != before {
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
    for key_of in CorgyKey::ALL {
        if !belongs(key_of.group(), group) {
            continue;
        }
        let Some(cell) = keys.get(key_index).copied() else {
            break;
        };
        key_index += 1;
        let lit = key_of.read(shared);
        let response = ui.interact(
            cell,
            egui::Id::unique(("corgy-key", key_of.index())),
            egui::Sense::click(),
        );
        boxed::paint_key(ui.painter(), cell, key_of.caption(), lit, s, p);
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        tips::hover(
            &response,
            state.help(),
            tips::Control::for_corgy_key(key_of),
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
            ui.scope_id().with("corgy-patch-heading"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("corgy-patch-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::CorgyPatch);
    if clicked {
        state.put_cards_away();
        state.patch_card.open = true;
        state.patch_card.scroll = 0;
        state.patch_card.bank_open = false;
        state.patch_card.bank_scroll = 0;
        state.patch_card.bank = shared
            .corgy_voice()
            .map(|voice| voice.bank)
            .unwrap_or_else(|| corgy_banks::CORGY_BANK.to_string());
        state.patch_card.refresh = true;
    }
}

/// What a click on the CORGY patch card asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    Play(corgy_banks::CorgyVoice),
    ImportSysex,
}

/// Draw the CORGY patch card, if it is open, and answer a click.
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
    // The card itself is synth-agnostic; the CORGY adapter owns the fallback bank list and the
    // vanished-bank reset. A list another synth's adapter left behind is rebuilt from the starter
    // bank (main refreshes it with imports next).
    let corgy_list = state
        .patch_card
        .banks
        .first()
        .is_some_and(|bank| bank.key == corgy_banks::CORGY_BANK);
    if !corgy_list {
        state.patch_card.banks = corgy_banks::banks(&[]);
    }
    if !state
        .patch_card
        .banks
        .iter()
        .any(|bank| bank.key == state.patch_card.bank)
    {
        state.patch_card.bank = corgy_banks::CORGY_BANK.to_string();
    }
    let current = patch_name(shared);
    let voice = shared.corgy_voice();
    let playing = match &voice {
        Some(voice) => (voice.bank.as_str(), voice.name.as_str()),
        None => (corgy_banks::CORGY_BANK, current.as_str()),
    };
    let tooltips = state.tooltips;
    let answer = super::patch_card::patch_card(
        ui,
        &mut state.patch_card,
        "CORGY PATCH",
        Some(playing),
        super::patch_card::PatchTips {
            bank: tips::Control::CorgyBank,
            voice: tips::Control::CorgyPatch,
            import: tips::Control::CorgyImportSysex,
        },
        "IMPORT SYSEX",
        tooltips,
        panel,
        s,
    );
    answer.map(|answer| match answer {
        crate::patch::PatchAnswer::Play { bank, name } => {
            CardAnswer::Play(corgy_banks::CorgyVoice { bank, name })
        }
        crate::patch::PatchAnswer::Import => CardAnswer::ImportSysex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corgy_dials_keep_their_stable_egui_ids() {
        for slot in 0..CorgyKnob::ALL.len() {
            assert_eq!(dial_id(slot), egui::Id::unique(("corgy-knob", slot)));
        }
        assert_eq!(MODE_SELECTOR_ID, "corgy-mode");
        assert_eq!(OSC_1_SELECTOR_ID, "corgy-osc-1");
        assert_eq!(OSC_2_SELECTOR_ID, "corgy-osc-2");
        assert_eq!(INTERVAL_SELECTOR_ID, "corgy-interval");
        assert_eq!(OCT_1_SELECTOR_ID, "corgy-oct-1");
        assert_eq!(OCT_2_SELECTOR_ID, "corgy-oct-2");
    }

    #[test]
    fn the_mode_selector_takes_the_last_tone_cell() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let cells = layout::knob_rows(l.knobs.area).tone.cells;
        assert_eq!(mode_cell(&l), cells[cells.len() - 1]);
        for (slot, knob) in CorgyKnob::ALL
            .iter()
            .filter(|knob| belongs(knob.group(), Group::Tone))
            .enumerate()
        {
            assert_eq!(dial_cell(&l, *knob), cells[slot]);
        }
    }

    #[test]
    fn the_box_controls_sit_in_their_boxes_with_stable_ids() {
        let l = layout::layout(Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE));
        let rows = layout::knob_rows(l.knobs.area);
        let osc = boxed::rects(rows.lfo[0].area).knobs;
        for (picker, slot) in [
            (CorgyPicker::Osc1, 0),
            (CorgyPicker::Osc2, 1),
            (CorgyPicker::Interval, 2),
        ] {
            assert_eq!(box_picker_cell(&l, picker), osc[slot]);
        }
        let module = boxed::rects(rows.lfo[1].area).knobs;
        assert_eq!(box_picker_cell(&l, CorgyPicker::Oct1), module[0]);
        assert_eq!(box_picker_cell(&l, CorgyPicker::Oct2), module[1]);
        assert_eq!(dial_cell(&l, CorgyKnob::Detune), module[2]);
        assert_eq!(picker_id(CorgyPicker::Osc1), "corgy-osc-1");
        assert_eq!(picker_id(CorgyPicker::Osc2), "corgy-osc-2");
        assert_eq!(picker_id(CorgyPicker::Interval), "corgy-interval");
        assert_eq!(picker_id(CorgyPicker::Oct1), "corgy-oct-1");
        assert_eq!(picker_id(CorgyPicker::Oct2), "corgy-oct-2");
    }
}
