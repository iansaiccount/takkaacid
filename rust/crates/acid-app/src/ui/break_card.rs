//! The CHOPPER's break heading and bar-marker break card: the whole break drawn with two drag
//! handles (`START` and `END`), the two marker times in seconds, and the `LOAD`/`CLOSE` keys.
//!
//! The card is the RE-PLAYER's sample card adapted for a bar: every edit applies live and re-slices the
//! break at once, there is no draft or save, and a break imported through the `LOAD` door is decoded
//! whole, normalised to [`CEILING`](crate::normalise::CEILING), and written under `<data>/breaks/`.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::device::DeviceKind;
use crate::persist::SoundError;
use crate::state::{AudioStatus, SharedState};

use super::{PanelState, modal, sampler_panel, text, theme, tips, transport};

/// The break card's proportions, in design pixels: the sample card's corners and padding, with room
/// for the waveform and two marker rows.
const CARD_WIDTH: f32 = 0.62;
const CARD_MIN_WIDTH: f32 = 420.0;
const CARD_MAX_HEIGHT: f32 = 340.0;
const CARD_MARGIN: f32 = 18.0;
const CARD_PADDING: f32 = 12.0;
const CARD_TITLE: f32 = 26.0;
const CARD_ROW: f32 = 26.0;
const CARD_GAP: f32 = 6.0;
/// How wide a marker handle's grab zone is, in design pixels, with a small floor at the smallest window.
const HANDLE_GRAB: f32 = 12.0;
/// The rate the waveform maths falls back on when the audio stream has not published one yet.
const FALLBACK_RATE: f32 = 48_000.0;

/// The break heading's cell: the DEVICE box's heading-column button.
pub fn heading_cell(l: &super::layout::PanelLayout, kind: DeviceKind) -> Rect {
    sampler_panel::heading_cell(l, kind)
}

/// The rate the card maps samples to seconds with: the running stream's, or the usual engine rate
/// before the stream opens.
fn rate_of(shared: &SharedState) -> f32 {
    match shared.status() {
        AudioStatus::Running { sample_rate, .. } => sample_rate as f32,
        AudioStatus::Starting | AudioStatus::Failed { .. } => FALLBACK_RATE,
    }
}

/// A break's length in seconds at `rate`; zero when there is no sample or no usable rate.
fn duration_of(sample: &[f32], rate: f32) -> f32 {
    if rate.is_finite() && rate > 0.0 {
        sample.len() as f32 / rate
    } else {
        0.0
    }
}

/// Which of the two bar markers a gesture or field is editing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Marker {
    Start,
    End,
}

/// What the break heading says: the loaded break's name, `MISSING` when a saved name has no audio
/// behind it, and `NO BREAK` when the machine has never held one.
fn heading_text(shared: &SharedState) -> String {
    let brk = shared.chopper_break();
    if brk.name.is_empty() {
        "NO BREAK".to_string()
    } else if brk.sample.is_empty() {
        "MISSING".to_string()
    } else {
        brk.name.clone()
    }
}

/// Draw the CHOPPER's break heading in the open middle of the shared performance row: the break's name
/// or state, and the door to the break card.
pub(super) fn draw_heading(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &super::layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let cell = heading_cell(l, state.showing_kind());
    draw_heading_cell(state, shared, ui, cell, s, p);
}

/// The break heading in its cell: the name or state, and the door to the break card.
fn draw_heading_cell(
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
        &heading_text(shared),
        font.clone(),
        (cell.width() - 12.0 * s).max(0.0),
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        cell,
        transport::key_scale(cell),
        state.chopper_card,
        p,
    );
    painter.text(
        cell.center(),
        Align2::CENTER_CENTER,
        &name,
        font,
        p.silkscreen,
    );
    let response = ui.interact(
        cell,
        ui.scope_id().with("chopper-break"),
        egui::Sense::click(),
    );
    tips::hover(&response, state.help(), tips::Control::ChopperBreak);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        if state.chopper_card {
            state.close_chopper_card();
        } else {
            state.put_cards_away();
            state.chopper_card = true;
            state.chopper_start_text.clear();
            state.chopper_end_text.clear();
            state.chopper_start_editing = false;
            state.chopper_end_editing = false;
        }
    }
}

/// The break card's rect inside `panel`: centred, as wide as its waveform wants, and no taller than a
/// card.
pub fn break_card_rect(panel: Rect, s: f32) -> Rect {
    let width = panel
        .width()
        .mul_add(CARD_WIDTH, 0.0)
        .max(CARD_MIN_WIDTH * s);
    let height = (panel.height() - 2.0 * CARD_MARGIN * s).min(CARD_MAX_HEIGHT * s);
    Rect::from_center_size(panel.center(), vec2(width, height))
}

/// The break card's geometry: the card, its waveform, the two marker fields and the three bottom keys.
///
/// One layout function, so the face, the drag maths and the fit tests read the same arithmetic.
pub struct BreakCardLayout {
    pub area: Rect,
    pub wave: Rect,
    pub start_field: Rect,
    pub end_field: Rect,
    pub load: Rect,
    pub banks: Rect,
    pub close: Rect,
}

impl BreakCardLayout {
    /// The x coordinate in the waveform for a time in seconds.
    pub fn x_of(&self, seconds: f32, duration: f32) -> f32 {
        if duration <= 0.0 {
            return self.wave.left();
        }
        let fraction = (seconds / duration).clamp(0.0, 1.0);
        self.wave.left() + fraction * self.wave.width()
    }

    /// The time in seconds under an x coordinate in the waveform.
    pub fn seconds_at(&self, x: f32, duration: f32) -> f32 {
        if duration <= 0.0 {
            return 0.0;
        }
        let fraction = ((x - self.wave.left()) / self.wave.width().max(1.0)).clamp(0.0, 1.0);
        fraction * duration
    }
}

/// Lay the break card out inside `panel`: a title row, the waveform, the `START` and `END` rows and
/// the `LOAD`/`BANKS`/`CLOSE` keys.
pub fn break_card_layout(panel: Rect, s: f32) -> BreakCardLayout {
    let area = break_card_rect(panel, s);
    let pad = CARD_PADDING * s;
    let gap = CARD_GAP * s;
    let row = CARD_ROW * s;
    let title = CARD_TITLE * s;
    let left = area.left() + pad;
    let right = area.right() - pad;
    let width = (right - left).max(1.0);
    let top = area.top() + pad;
    let keys_top = area.bottom() - pad - row;
    let end_top = keys_top - gap - row;
    let start_top = end_top - gap - row;
    let wave = Rect::from_min_max(
        Pos2::new(left, top + title + gap),
        Pos2::new(right, (start_top - gap).max(top + title + gap + 1.0)),
    );
    let caption = 56.0 * s;
    let field_width = (140.0 * s).min((width - caption - gap).max(1.0));
    let start_field = Rect::from_min_size(
        Pos2::new(right - field_width, start_top),
        vec2(field_width, row),
    );
    let end_field = Rect::from_min_size(
        Pos2::new(right - field_width, end_top),
        vec2(field_width, row),
    );
    let key_width = (80.0 * s).min(((width - gap * 2.0) / 3.0).max(1.0));
    let load = Rect::from_min_size(Pos2::new(left, keys_top), vec2(key_width, row));
    let banks = Rect::from_min_size(
        Pos2::new((left + right - key_width) * 0.5, keys_top),
        vec2(key_width, row),
    );
    let close = Rect::from_min_size(Pos2::new(right - key_width, keys_top), vec2(key_width, row));
    BreakCardLayout {
        area,
        wave,
        start_field,
        end_field,
        load,
        banks,
        close,
    }
}

/// The break card's answer to the panel: the `LOAD` and `BANKS` doors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BreakCardAnswer {
    /// `LOAD` asked for the sample browser on this device's door.
    Load,
    /// `BANKS` asked for the break-bank picker over the chopper's shared card state.
    Banks,
}

/// Publish `seconds` on `marker`, clamped into the break and to the other marker, marking the session
/// unsaved when anything moved.
fn set_marker(
    shared: &SharedState,
    state: &mut PanelState,
    marker: Marker,
    seconds: f32,
    duration: f32,
) {
    let brk = shared.chopper_break();
    let (start, end) = crate::persist::move_chopper_marker(
        brk.bar_start,
        brk.bar_end,
        matches!(marker, Marker::Start),
        seconds,
        duration,
    );
    if (start - brk.bar_start).abs() <= 1e-6 && (end - brk.bar_end).abs() <= 1e-6 {
        return;
    }
    shared.set_chopper_break(brk.name.clone(), Arc::clone(&brk.sample), start, end);
    state.dirty = true;
}

/// Draw the CHOPPER's break card and answer its `LOAD` key. The card's edits apply live; there is no
/// draft or save.
pub fn card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel_area: Rect,
    s: f32,
) -> Option<BreakCardAnswer> {
    if !state.chopper_card {
        return None;
    }
    let layout = break_card_layout(panel_area, s);
    let p = &theme::BLACK;
    let tooltips = state.tooltips;
    let shield = modal::shield(ui, ui.max_rect(), "chopper-break-shield");
    let _card_surface = ui.interact(
        layout.area,
        ui.scope_id().with("chopper-break-card-surface"),
        egui::Sense::click(),
    );
    {
        let painter = ui.painter();
        theme::raised_face(painter, layout.area, theme::CARD_CORNER, s);
        painter.text(
            Pos2::new(
                layout.area.left() + CARD_PADDING * s,
                layout.area.top() + CARD_PADDING * s,
            ),
            Align2::LEFT_TOP,
            "BREAK",
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }

    let brk = shared.chopper_break();
    let rate = rate_of(shared);
    let duration = duration_of(&brk.sample, rate);
    let has_sample = duration > 0.0;
    let (start, end) =
        crate::persist::resolve_chopper_markers(brk.bar_start, brk.bar_end, duration);

    {
        let painter = ui.painter();
        painter.rect_filled(layout.wave, 2.0 * s, p.well);
        painter.rect_stroke(
            layout.wave,
            2.0 * s,
            p.silkscreen_stroke(s),
            egui::StrokeKind::Inside,
        );
        if has_sample {
            let columns = ((layout.wave.width() / s).round() as usize).max(1);
            let half = (layout.wave.height() / 2.0 - 2.0 * s).max(0.0);
            let middle = layout.wave.center().y;
            let stroke = egui::Stroke::new(
                (layout.wave.width() / columns as f32).max(1.0),
                p.silkscreen,
            );
            let len = brk.sample.len();
            for column in 0..columns {
                let from = column * len / columns;
                let to = ((column + 1) * len / columns).max(from + 1).min(len);
                if from >= to {
                    continue;
                }
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for value in &brk.sample[from..to] {
                    low = low.min(*value);
                    high = high.max(*value);
                }
                let x = layout.wave.left()
                    + (column as f32 + 0.5) / columns as f32 * layout.wave.width();
                let top = middle - high.clamp(-1.0, 1.0) * half;
                let bottom = middle - low.clamp(-1.0, 1.0) * half;
                painter.add(egui::Shape::line_segment(
                    [Pos2::new(x, top), Pos2::new(x, bottom)],
                    stroke,
                ));
            }
            let start_x = layout.x_of(start, duration);
            painter.add(egui::Shape::line_segment(
                [
                    Pos2::new(start_x, layout.wave.top()),
                    Pos2::new(start_x, layout.wave.bottom()),
                ],
                egui::Stroke::new((2.0 * s).max(1.5), p.led_accent),
            ));
            let end_x = layout.x_of(end, duration);
            painter.add(egui::Shape::line_segment(
                [
                    Pos2::new(end_x, layout.wave.top()),
                    Pos2::new(end_x, layout.wave.bottom()),
                ],
                egui::Stroke::new((2.0 * s).max(1.5), p.led_on),
            ));
        } else {
            painter.text(
                layout.wave.center(),
                Align2::CENTER_CENTER,
                if brk.name.is_empty() {
                    "NO BREAK"
                } else {
                    "MISSING"
                },
                theme::legend(10.0 * s),
                p.silkscreen_dim,
            );
        }
    }

    if has_sample {
        let grab_width = (HANDLE_GRAB * s).max(8.0);
        let start_grab = Rect::from_center_size(
            Pos2::new(layout.x_of(start, duration), layout.wave.center().y),
            vec2(grab_width, layout.wave.height()),
        );
        let start_response = ui.interact(
            start_grab,
            ui.scope_id().with("chopper-start-handle"),
            egui::Sense::click_and_drag(),
        );
        tips::hover(&start_response, tooltips, tips::Control::ChopperWave);
        let end_grab = Rect::from_center_size(
            Pos2::new(layout.x_of(end, duration), layout.wave.center().y),
            vec2(grab_width, layout.wave.height()),
        );
        let end_response = ui.interact(
            end_grab,
            ui.scope_id().with("chopper-end-handle"),
            egui::Sense::click_and_drag(),
        );
        tips::hover(&end_response, tooltips, tips::Control::ChopperWave);
        // A drag is applied on every frame the pointer moves; the release frame adds nothing new, and its press
        // origin is already gone, so `drag_stopped` must not re-pick a marker from the release position.
        let dragged_or_clicked =
            |response: &egui::Response| response.dragged() || response.clicked();
        if (dragged_or_clicked(&start_response) || dragged_or_clicked(&end_response))
            && let Some(pointer) = start_response
                .interact_pointer_pos()
                .or_else(|| end_response.interact_pointer_pos())
        {
            // When the two handles sit on top of each other, the one whose line the press began on wins.
            let origin = ui
                .input(|input| input.pointer.press_origin())
                .unwrap_or(pointer);
            let start_x = layout.x_of(start, duration);
            let end_x = layout.x_of(end, duration);
            let marker = if (origin.x - start_x).abs() <= (origin.x - end_x).abs() {
                Marker::Start
            } else {
                Marker::End
            };
            let seconds = layout.seconds_at(pointer.x, duration).clamp(0.0, duration);
            set_marker(shared, state, marker, seconds, duration);
        }
    }

    {
        let painter = ui.painter();
        for (field, caption) in [(layout.start_field, "START"), (layout.end_field, "END")] {
            painter.text(
                Pos2::new(field.left() - CARD_GAP * s, field.center().y),
                Align2::RIGHT_CENTER,
                caption,
                theme::legend(10.0 * s),
                p.silkscreen_dim,
            );
            painter.rect_filled(field, 3.0 * s, p.well);
            painter.rect_stroke(
                field,
                3.0 * s,
                p.silkscreen_stroke(s),
                egui::StrokeKind::Inside,
            );
        }
    }

    let mut answer = None;
    let mut close_requested = false;
    let mut notice: Option<String> = None;

    // START field.
    if has_sample {
        if !state.chopper_start_editing {
            state.chopper_start_text = format!("{start:.3}");
        }
        let field_id = ui.scope_id().with("chopper-start-field");
        let field = ui.put(
            layout.start_field,
            egui::TextEdit::singleline(&mut state.chopper_start_text)
                .id(field_id)
                .hint_text("0.000")
                .frame(egui::Frame::NONE)
                .text_color(p.text)
                .align(Align2::LEFT_CENTER)
                .font(theme::legend(11.0 * s))
                .margin(egui::Margin::symmetric(5, 2))
                .desired_width(layout.start_field.width()),
        );
        tips::hover(&field, tooltips, tips::Control::ChopperStartField);
        if field.has_focus() && !state.chopper_start_editing {
            state.chopper_start_editing = true;
        }
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let commit = (field.has_focus() && enter) || field.lost_focus();
        if commit && state.chopper_start_editing {
            state.chopper_start_editing = false;
            match state.chopper_start_text.trim().parse::<f32>() {
                Ok(seconds) if seconds.is_finite() && seconds >= 0.0 && seconds <= duration => {
                    set_marker(shared, state, Marker::Start, seconds, duration);
                }
                _ => notice = Some("that is not a time in seconds".to_string()),
            }
        }
    } else {
        ui.painter().text(
            Pos2::new(
                layout.start_field.left() + 6.0 * s,
                layout.start_field.center().y,
            ),
            Align2::LEFT_CENTER,
            "0.000",
            theme::legend(11.0 * s),
            p.silkscreen_dim,
        );
        let response = ui.interact(
            layout.start_field,
            ui.scope_id().with("chopper-start-field-disabled"),
            egui::Sense::hover(),
        );
        tips::hover(&response, tooltips, tips::Control::ChopperStartField);
    }

    // END field.
    if has_sample {
        if !state.chopper_end_editing {
            state.chopper_end_text = format!("{end:.3}");
        }
        let field_id = ui.scope_id().with("chopper-end-field");
        let field = ui.put(
            layout.end_field,
            egui::TextEdit::singleline(&mut state.chopper_end_text)
                .id(field_id)
                .hint_text("0.000")
                .frame(egui::Frame::NONE)
                .text_color(p.text)
                .align(Align2::LEFT_CENTER)
                .font(theme::legend(11.0 * s))
                .margin(egui::Margin::symmetric(5, 2))
                .desired_width(layout.end_field.width()),
        );
        tips::hover(&field, tooltips, tips::Control::ChopperEndField);
        if field.has_focus() && !state.chopper_end_editing {
            state.chopper_end_editing = true;
        }
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let commit = (field.has_focus() && enter) || field.lost_focus();
        if commit && state.chopper_end_editing {
            state.chopper_end_editing = false;
            match state.chopper_end_text.trim().parse::<f32>() {
                Ok(seconds) if seconds.is_finite() && seconds >= 0.0 && seconds <= duration => {
                    set_marker(shared, state, Marker::End, seconds, duration);
                }
                _ => notice = Some("that is not a time in seconds".to_string()),
            }
        }
    } else {
        ui.painter().text(
            Pos2::new(
                layout.end_field.left() + 6.0 * s,
                layout.end_field.center().y,
            ),
            Align2::LEFT_CENTER,
            "0.000",
            theme::legend(11.0 * s),
            p.silkscreen_dim,
        );
        let response = ui.interact(
            layout.end_field,
            ui.scope_id().with("chopper-end-field-disabled"),
            egui::Sense::hover(),
        );
        tips::hover(&response, tooltips, tips::Control::ChopperEndField);
    }

    let load =
        transport::transport_button_fitted(ui, "chopper-load", layout.load, "LOAD", false, p, None);
    tips::hover(&load, tooltips, tips::Control::ChopperLoad);
    if load.clicked() {
        answer = Some(BreakCardAnswer::Load);
    }
    let banks = transport::transport_button_fitted(
        ui,
        "chopper-banks",
        layout.banks,
        "BANKS",
        false,
        p,
        None,
    );
    tips::hover(&banks, tooltips, tips::Control::ChopperBanks);
    if banks.clicked() {
        answer = Some(BreakCardAnswer::Banks);
    }
    let close = transport::transport_button_fitted(
        ui,
        "chopper-close",
        layout.close,
        "CLOSE",
        false,
        p,
        None,
    );
    tips::hover(&close, tooltips, tips::Control::CardClose);
    if close.clicked() || shield.clicked() {
        close_requested = true;
    }
    if let Some(words) = notice {
        state.notify(words);
    }
    let leaves_card = matches!(answer, Some(BreakCardAnswer::Load | BreakCardAnswer::Banks));
    if close_requested || leaves_card {
        state.close_chopper_card();
        if close_requested {
            return None;
        }
    }
    answer
}

/// Land a chosen break file on a CHOPPER state: decode it whole to mono at `rate`, normalise it to
/// `CEILING`, store the WAV under `<data>/breaks/`, publish the stored name with its samples and
/// markers, clear the wait, open the card and mark the panel unsaved. A failed import leaves the old
/// break and the dirty flag alone.
///
/// `main`'s `land_chopper_break` and the live test both call this one function, so the door's landing
/// rules have one spelling.
pub fn land_break(
    panel: &mut PanelState,
    shared: &SharedState,
    path: &Path,
    rate: f32,
    data_dir: &Path,
) -> Result<String, SoundError> {
    let wanted = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (name, sample) = crate::persist::import_break(path, &wanted, rate, data_dir)?;
    let duration = duration_of(&sample, rate);
    let previous = shared.chopper_break();
    let (start, end) =
        crate::persist::resolve_chopper_markers(previous.bar_start, previous.bar_end, duration);
    shared.set_chopper_break(name.clone(), sample, start, end);
    shared.set_want_chopper_break(None);
    panel.chopper_card = true;
    panel.chopper_start_editing = false;
    panel.chopper_end_editing = false;
    panel.dirty = true;
    Ok(name)
}
