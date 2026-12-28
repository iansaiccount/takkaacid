//! The RE-PLAYER's face: the six tone dials and `START`, `ADSR`, both LFO boxes, the shared performance row, the
//! sample heading and card, and the `REPITCH`/`RESTART`/`STRETCH`/`QUALITY` keys in the performance band's upper row.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::normalise::Normalise;
use crate::replayer_control::RePlayerControl;
use crate::state::SharedState;

use super::{
    PanelState, controls, knob, layout, learn, modal, panel, row_env, row_lfo, row_perform,
    sample_stretch, sampler_panel, text, theme, tips, transport,
};

/// The width of one `REPITCH`/`RESTART`/`STRETCH`/`QUALITY` key in design pixels, and the gap between them.
const KEY_WIDTH: f32 = 96.0;
const KEY_GAP: f32 = 6.0;

/// Sample card proportions, in design pixels: the patch card's corners and padding, with room for the waveform.
const CARD_WIDTH: f32 = 0.62;
const CARD_MIN_WIDTH: f32 = 420.0;
const CARD_MAX_HEIGHT: f32 = 340.0;
const CARD_MARGIN: f32 = 18.0;
const CARD_PADDING: f32 = 12.0;
const CARD_TITLE: f32 = 26.0;
const CARD_ROW: f32 = 26.0;
const CARD_GAP: f32 = 6.0;
/// How wide the start handle's grab zone is, in design pixels, with a small floor at the smallest window.
const HANDLE_GRAB: f32 = 12.0;

/// The stable drag/interaction id of one tone dial; kept here so a rename cannot slip past a test.
fn tone_knob_id(slot_index: usize) -> egui::Id {
    egui::Id::unique(("replayer-knob", slot_index))
}

/// The stable interaction id of one of the RE-PLAYER's own controls.
fn control_id(control: RePlayerControl) -> &'static str {
    match control {
        RePlayerControl::Start => "replayer-start",
        RePlayerControl::Repitch => "replayer-repitch",
        RePlayerControl::Restart => "replayer-restart",
    }
}

/// The sample heading's cell in the open middle of the shared performance row.
pub fn heading_cell(perform_area: Rect) -> Rect {
    sampler_panel::heading_cell(perform_area)
}

/// The shared `STRETCH` key's slot in the upper row: after the catalogue's switch controls.
fn stretch_slot() -> usize {
    RePlayerControl::ALL
        .iter()
        .filter(|control| !control.is_dial())
        .count()
}

/// The shared `QUALITY` key's slot in the upper row: the fourth switch, immediately after `STRETCH`.
fn quality_slot() -> usize {
    stretch_slot() + 1
}

/// How many switch keys share the performance band's upper row: the catalogue's switches, `STRETCH` and `QUALITY`.
fn switch_count() -> f32 {
    quality_slot() as f32 + 1.0
}

/// The rect of one fixed switch slot in the performance band's upper row.
fn switch_slot_rect(l: &layout::PanelLayout, s: f32, slot: usize) -> Rect {
    let row = l.perform_top;
    let gap = KEY_GAP * s;
    let count = switch_count();
    let width = (KEY_WIDTH * s)
        .min((row.width() - gap * (count - 1.0)) / count)
        .max(1.0);
    Rect::from_min_size(
        Pos2::new(row.left() + slot as f32 * (width + gap), row.top()),
        vec2(width, row.height()),
    )
}

/// Which switch slot a `RePlayerControl` occupies: the non-dial controls before it in `RePlayerControl::ALL`.
fn control_slot(control: RePlayerControl) -> usize {
    RePlayerControl::ALL[..control.index()]
        .iter()
        .filter(|control| !control.is_dial())
        .count()
}

/// The rect of one of the catalogue's switch keys in the performance band's upper row.
///
/// The shared `STRETCH` key occupies the slot after the catalogue's switches, so adding a fourth switch widens the row
/// rather than renumbering the keys already there.
fn key_rect(l: &layout::PanelLayout, s: f32, control: RePlayerControl) -> Rect {
    match control {
        RePlayerControl::Start => Rect::NOTHING,
        RePlayerControl::Repitch | RePlayerControl::Restart => {
            switch_slot_rect(l, s, control_slot(control))
        }
    }
}

/// The `REPITCH` key's rect in the performance band's upper row.
pub fn repitch_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    key_rect(l, s, RePlayerControl::Repitch)
}

/// The `RESTART` key's rect in the performance band's upper row.
pub fn restart_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    key_rect(l, s, RePlayerControl::Restart)
}

/// The shared `STRETCH` key's rect: the third switch slot after `REPITCH` and `RESTART` in the upper row.
pub fn stretch_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    switch_slot_rect(l, s, stretch_slot())
}

/// The shared `QUALITY` key's rect: the fourth switch slot, immediately right of `STRETCH` in the upper row.
pub fn quality_rect(l: &layout::PanelLayout, s: f32) -> Rect {
    switch_slot_rect(l, s, quality_slot())
}

/// The sample card's rect inside `panel`: centred, as wide as its waveform wants, and no taller than a card.
pub fn sample_card_rect(panel: Rect, s: f32) -> Rect {
    let width = panel
        .width()
        .mul_add(CARD_WIDTH, 0.0)
        .max(CARD_MIN_WIDTH * s);
    let height = (panel.height() - 2.0 * CARD_MARGIN * s).min(CARD_MAX_HEIGHT * s);
    Rect::from_center_size(panel.center(), vec2(width, height))
}

/// The sample card's geometry: the card, its waveform, the `START` field and the four bottom keys.
///
/// One layout function, so the face, the drag maths and the fit tests read the same arithmetic.
pub struct SampleCardLayout {
    pub area: Rect,
    pub wave: Rect,
    pub start_field: Rect,
    pub load: Rect,
    pub normalise_std: Rect,
    pub normalise_max: Rect,
    pub close: Rect,
}

impl SampleCardLayout {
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

/// Lay the sample card out inside `panel`: a title row, the waveform, the `START` row and the `LOAD`/`CLOSE` keys.
pub fn sample_card_layout(panel: Rect, s: f32) -> SampleCardLayout {
    let area = sample_card_rect(panel, s);
    let pad = CARD_PADDING * s;
    let gap = CARD_GAP * s;
    let row = CARD_ROW * s;
    let title = CARD_TITLE * s;
    let left = area.left() + pad;
    let right = area.right() - pad;
    let width = (right - left).max(1.0);
    let top = area.top() + pad;
    let keys_top = area.bottom() - pad - row;
    let start_top = keys_top - gap - row;
    let wave = Rect::from_min_max(
        Pos2::new(left, top + title + gap),
        Pos2::new(right, (start_top - gap).max(top + title + gap + 1.0)),
    );
    let start_caption = 56.0 * s;
    let field_width = (140.0 * s).min((width - start_caption - gap).max(1.0));
    let start_field = Rect::from_min_size(
        Pos2::new(right - field_width, start_top),
        vec2(field_width, row),
    );
    let key_width = (80.0 * s).min(((width - gap * 3.0) / 4.0).max(1.0));
    let load = Rect::from_min_size(Pos2::new(left, keys_top), vec2(key_width, row));
    let normalise_std = Rect::from_min_size(
        Pos2::new(load.right() + gap, keys_top),
        vec2(key_width, row),
    );
    let normalise_max = Rect::from_min_size(
        Pos2::new(normalise_std.right() + gap, keys_top),
        vec2(key_width, row),
    );
    let close = Rect::from_min_size(Pos2::new(right - key_width, keys_top), vec2(key_width, row));
    SampleCardLayout {
        area,
        wave,
        start_field,
        load,
        normalise_std,
        normalise_max,
        close,
    }
}

/// The dimmed palette for the `START` dial with no sample behind it.
fn dim_palette(p: &theme::Palette) -> theme::Palette {
    theme::Palette {
        panel: p.panel,
        panel_raised: p.panel_raised,
        key_face: p.key_face,
        raised_ink: p.silkscreen_dim,
        well: p.well,
        silkscreen: p.silkscreen_dim,
        silkscreen_dim: p.silkscreen_dim,
        led_on: p.led_off,
        led_off: p.led_off,
        led_accent: p.silkscreen_dim,
        lit_ink: p.silkscreen_dim,
        text: p.text,
        white_key: p.white_key,
        keycap_ink: p.keycap_ink,
        shade: p.shade,
        learn_target: p.learn_target,
        learn_mapped: p.learn_mapped,
    }
}

/// Draw the RE-PLAYER face: the six tone dials and `START`, the `ADSR` and LFO boxes, the sample heading and the shared
/// performance row, with `REPITCH`/`RESTART` and the shared `STRETCH`/`QUALITY` keys in the band's upper row.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let performance = Arc::clone(&state.performance);
    let device = state.face_device();
    let learning = learn::active(state.learn);
    let tone_cells = sampler_panel::tone_cells(l);
    for (slot, knob_of) in sampler_panel::dials().enumerate() {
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
            controls::learn_pick(
                ui,
                state,
                &performance,
                &format!("learn-replayer-knob-{slot_index}"),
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
    draw_start(state, shared, ui, l, s, p, device, learning, &performance);
    row_env::draw(state, shared, ui, l, s, p, "replayer-amp-knob");
    let heading = heading_cell(l.perform.area);
    draw_heading(state, shared, ui, heading, s, p);
    row_lfo::draw(state, shared, ui, l, s, p, "replayer-lfo");
    row_perform::draw(state, shared, ui, l, s, p);
    draw_keys(state, shared, ui, l, s, p, device, learning, &performance);
}

/// The `START` dial in the seventh tone cell: a `0..duration` position over the loaded sample, disabled and dim when
/// there is no sample to offset into.
#[allow(clippy::too_many_arguments)]
fn draw_start(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
    device: crate::midi::performance::DeviceScope,
    learning: bool,
    performance: &Arc<crate::midi::performance::PerformanceState>,
) {
    let Some(cell) = sampler_panel::tone_cells(l)
        .get(sampler_panel::dials().count())
        .copied()
    else {
        return;
    };
    let control = RePlayerControl::Start;
    let duration = shared
        .replayer_sound()
        .filter(|sound| !sound.sample.is_empty())
        .map(|sound| sound.duration_seconds.max(0.0))
        .unwrap_or(0.0);
    let has_sample = duration > 0.0;
    let start = shared.replayer_start().clamp(0.0, duration.max(0.0));
    let before = if has_sample {
        (start / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut value = before;
    let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
    let diameter = tone.diameter;
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(tone.rect));
    cell_ui.set_clip_rect(cell);
    let target = control.learn_target(device);
    let dim = dim_palette(p);
    let palette = if has_sample { p } else { &dim };
    let response = knob::knob(
        &mut cell_ui,
        egui::Id::unique(control_id(control)),
        control.label(),
        &mut value,
        diameter,
        palette,
    );
    let shown = if has_sample { value * duration } else { 0.0 };
    learn::hover_value(&response, state, control.tip(), target, || {
        format!("{shown:.2} s")
    });
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        controls::learn_pick(ui, state, performance, "learn-replayer-start", cell, target);
    } else if has_sample {
        let next = (value.clamp(0.0, 1.0) * duration).min(duration);
        if (next - start).abs() > 1e-6 {
            shared.set_replayer_start(next);
            state.dirty = true;
        }
    }
}

/// The `REPITCH` and `RESTART` switch keys, plus the shared `STRETCH` and `QUALITY` keys, in
/// the performance band's upper row.
#[allow(clippy::too_many_arguments)]
fn draw_keys(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
    device: crate::midi::performance::DeviceScope,
    learning: bool,
    performance: &Arc<crate::midi::performance::PerformanceState>,
) {
    for control in RePlayerControl::ALL
        .into_iter()
        .filter(|control| !control.is_dial())
    {
        let rect = key_rect(l, s, control);
        let target = control.learn_target(device);
        let lit = match control {
            RePlayerControl::Repitch => shared.replayer_repitch(),
            RePlayerControl::Restart => shared.replayer_restart(),
            RePlayerControl::Start => false,
        };
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, s, p, outline);
        }
        let clicked = controls::switch_key(
            ui,
            state,
            controls::Key {
                id: control_id(control),
                rect,
                label: control.label(),
                lit,
                control: control.tip(),
                target: Some(target),
            },
            p,
        );
        if !clicked {
            continue;
        }
        if learning {
            learn::pick(state, performance, target);
        } else {
            match control {
                RePlayerControl::Repitch => {
                    shared.set_replayer_repitch(!shared.replayer_repitch());
                    state.dirty = true;
                }
                RePlayerControl::Restart => {
                    shared.set_replayer_restart(!shared.replayer_restart());
                    state.dirty = true;
                }
                RePlayerControl::Start => {}
            }
        }
    }
    sample_stretch::draw(state, shared, ui, stretch_rect(l, s), s, p, learning);
    sample_stretch::draw_quality(state, shared, ui, quality_rect(l, s), s, p, learning);
}

/// What the sample heading says: the loaded sample's name, `MISSING` when a saved name has no audio behind it, and
/// `NO SAMPLE` when the machine has never held one.
fn heading_text(shared: &SharedState) -> String {
    match shared.replayer_sound() {
        None => "NO SAMPLE".to_string(),
        Some(sound) if sound.sample.is_empty() => "MISSING".to_string(),
        Some(sound) => sound.name.clone(),
    }
}

/// The sample heading in the open middle of the shared performance row: the name or state, and the door to the card.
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
        &heading_text(shared),
        font.clone(),
        (cell.width() - 12.0 * s).max(0.0),
    );
    let painter = ui.painter();
    theme::key_face(
        painter,
        cell,
        transport::key_scale(cell),
        state.replayer_card,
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
        ui.scope_id().with("replayer-sample"),
        egui::Sense::click(),
    );
    tips::hover(&response, state.help(), tips::Control::RePlayerSample);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if response.clicked() {
        if state.replayer_card {
            state.close_replayer_card();
        } else {
            state.put_cards_away();
            state.replayer_card = true;
            state.replayer_start_text.clear();
            state.replayer_start_editing = false;
        }
    }
}

/// The sample card's answer to the panel: the `LOAD` door, or one of the two in-place normalise actions.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SampleCardAnswer {
    /// `LOAD` asked for the sample browser on this device's door.
    Load,
    /// `NORM STD` / `NORM MAX` asked for the stored sound to be normalised in place.
    Normalise(Normalise),
}

/// Draw the RE-PLAYER sample card and answer its `LOAD` key. The card's edits apply live; there is no draft or save.
pub fn sample_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel_area: Rect,
    s: f32,
) -> Option<SampleCardAnswer> {
    if !state.replayer_card {
        return None;
    }
    let layout = sample_card_layout(panel_area, s);
    let p = &theme::BLACK;
    let tooltips = state.tooltips;
    let shield = modal::shield(ui, ui.max_rect(), "replayer-sample-shield");
    let _card_surface = ui.interact(
        layout.area,
        ui.scope_id().with("replayer-sample-card-surface"),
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
            "SAMPLE",
            theme::legend(13.0 * s),
            p.silkscreen,
        );
    }

    let sound = shared.replayer_sound();
    let sample = sound.as_ref().map(|sound| Arc::clone(&sound.sample));
    let duration = sound
        .as_ref()
        .filter(|sound| !sound.sample.is_empty())
        .map(|sound| sound.duration_seconds.max(0.0))
        .unwrap_or(0.0);
    let has_sample = duration > 0.0;
    let start = shared.replayer_start().clamp(0.0, duration.max(0.0));

    {
        let painter = ui.painter();
        painter.rect_filled(layout.wave, 2.0 * s, p.well);
        painter.rect_stroke(
            layout.wave,
            2.0 * s,
            p.silkscreen_stroke(s),
            egui::StrokeKind::Inside,
        );
        if let Some(sample) = &sample
            && !sample.is_empty()
        {
            let columns = ((layout.wave.width() / s).round() as usize).max(1);
            let half = (layout.wave.height() / 2.0 - 2.0 * s).max(0.0);
            let middle = layout.wave.center().y;
            let stroke = egui::Stroke::new(
                (layout.wave.width() / columns as f32).max(1.0),
                p.silkscreen,
            );
            let len = sample.len();
            for column in 0..columns {
                let from = column * len / columns;
                let to = ((column + 1) * len / columns).max(from + 1).min(len);
                if from >= to {
                    continue;
                }
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for value in &sample[from..to] {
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
        } else {
            painter.text(
                layout.wave.center(),
                Align2::CENTER_CENTER,
                "NO SAMPLE",
                theme::legend(10.0 * s),
                p.silkscreen_dim,
            );
        }
        if has_sample {
            let x = layout.x_of(start, duration);
            painter.add(egui::Shape::line_segment(
                [
                    Pos2::new(x, layout.wave.top()),
                    Pos2::new(x, layout.wave.bottom()),
                ],
                egui::Stroke::new((2.0 * s).max(1.5), p.led_accent),
            ));
        }
    }

    if has_sample {
        let x = layout.x_of(start, duration);
        let grab = Rect::from_center_size(
            Pos2::new(x, layout.wave.center().y),
            vec2((HANDLE_GRAB * s).max(8.0), layout.wave.height()),
        );
        let response = ui.interact(
            grab,
            ui.scope_id().with("replayer-start-handle"),
            egui::Sense::click_and_drag(),
        );
        tips::hover(&response, tooltips, tips::Control::RePlayerWave);
        if (response.dragged() || response.drag_stopped() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let seconds = layout.seconds_at(pointer.x, duration).clamp(0.0, duration);
            if (seconds - shared.replayer_start()).abs() > 1e-6 {
                shared.set_replayer_start(seconds);
                state.dirty = true;
            }
        }
    }

    {
        let painter = ui.painter();
        painter.text(
            Pos2::new(
                layout.start_field.left() - CARD_GAP * s,
                layout.start_field.center().y,
            ),
            Align2::RIGHT_CENTER,
            "START",
            theme::legend(10.0 * s),
            p.silkscreen_dim,
        );
        painter.rect_filled(layout.start_field, 3.0 * s, p.well);
        painter.rect_stroke(
            layout.start_field,
            3.0 * s,
            p.silkscreen_stroke(s),
            egui::StrokeKind::Inside,
        );
    }

    let mut answer = None;
    let mut close_requested = false;
    let mut notice: Option<String> = None;
    if has_sample {
        if !state.replayer_start_editing {
            state.replayer_start_text = format!("{:.3}", shared.replayer_start());
        }
        let field_id = ui.scope_id().with("replayer-start-field");
        let field = ui.put(
            layout.start_field,
            egui::TextEdit::singleline(&mut state.replayer_start_text)
                .id(field_id)
                .hint_text("0.000")
                .frame(egui::Frame::NONE)
                .text_color(p.text)
                .align(Align2::LEFT_CENTER)
                .font(theme::legend(11.0 * s))
                .margin(egui::Margin::symmetric(5, 2))
                .desired_width(layout.start_field.width()),
        );
        tips::hover(&field, tooltips, tips::Control::RePlayerStartField);
        if field.has_focus() && !state.replayer_start_editing {
            state.replayer_start_editing = true;
        }
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let commit = (field.has_focus() && enter) || field.lost_focus();
        if commit && state.replayer_start_editing {
            state.replayer_start_editing = false;
            match state.replayer_start_text.trim().parse::<f32>() {
                Ok(seconds) if seconds.is_finite() && seconds >= 0.0 && seconds <= duration => {
                    if (seconds - shared.replayer_start()).abs() > 1e-6 {
                        shared.set_replayer_start(seconds);
                        state.dirty = true;
                    }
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
            ui.scope_id().with("replayer-start-field-disabled"),
            egui::Sense::hover(),
        );
        tips::hover(&response, tooltips, tips::Control::RePlayerStartField);
    }

    let load = transport::transport_button_fitted(
        ui,
        "replayer-load",
        layout.load,
        "LOAD",
        false,
        p,
        None,
    );
    tips::hover(&load, tooltips, tips::Control::RePlayerLoad);
    if load.clicked() {
        answer = Some(SampleCardAnswer::Load);
    }
    let normalise_std = transport::transport_button_fitted(
        ui,
        "replayer-normalise-std",
        layout.normalise_std,
        "NORM STD",
        false,
        p,
        None,
    );
    tips::hover(&normalise_std, tooltips, tips::Control::NormaliseStd);
    if has_sample && normalise_std.clicked() {
        answer = Some(SampleCardAnswer::Normalise(Normalise::Standard));
    }
    let normalise_max = transport::transport_button_fitted(
        ui,
        "replayer-normalise-max",
        layout.normalise_max,
        "NORM MAX",
        false,
        p,
        None,
    );
    tips::hover(&normalise_max, tooltips, tips::Control::NormaliseMax);
    if has_sample && normalise_max.clicked() {
        answer = Some(SampleCardAnswer::Normalise(Normalise::Max));
    }
    let close = transport::transport_button_fitted(
        ui,
        "replayer-close",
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
    // LOAD leaves the card for the browser; normalise acts on the sound in place and leaves the card up to show its wave.
    let leaves_card = matches!(answer, Some(SampleCardAnswer::Load));
    if close_requested || leaves_card {
        state.close_replayer_card();
        if close_requested {
            return None;
        }
    }
    answer
}

/// Land a chosen sample file on a RE-PLAYER state: import it into the sounds store, publish the stored name with its
/// decoded samples and duration, keep `START` when it still fits or clamp it to the new duration, clear the wait and
/// mark the panel unsaved. A failed import leaves the old sample and the dirty flag alone.
///
/// `main`'s `land_replayer_sample` and the live test both call this one function, so the door's landing rules have one
/// spelling.
pub fn land_replayer_sample(
    panel: &mut PanelState,
    shared: &SharedState,
    path: &Path,
    rate: f32,
    data_dir: &Path,
) -> Result<String, crate::persist::SoundError> {
    let wanted = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (name, sample) = crate::persist::import_sound(path, &wanted, rate, data_dir)?;
    let duration = sample.len() as f32 / rate;
    let previous = shared.replayer_start();
    shared.set_replayer_sound(name.clone(), sample, duration);
    shared.set_replayer_start(previous.clamp(0.0, duration.max(0.0)));
    shared.set_want_replayer_sound(None);
    panel.replayer_card = true;
    panel.dirty = true;
    Ok(name)
}

/// Normalise one RE-PLAYER's stored sound in place through [`crate::persist::normalise_sound`] and republish it under
/// the same name, keeping `START` when it still fits or clamping it to the duration, marking the panel unsaved, and
/// answering the name. An error leaves the old sound and dirty flag alone.
pub fn normalise_replayer_sample(
    panel: &mut PanelState,
    shared: &SharedState,
    rate: f32,
    normalise: Normalise,
    data_dir: &Path,
) -> Result<String, crate::persist::SoundError> {
    let Some(sound) = shared.replayer_sound() else {
        return Err(crate::persist::SoundError::Empty);
    };
    let samples = crate::persist::normalise_sound(&sound.name, rate, data_dir, normalise)?;
    let duration = samples.len() as f32 / rate;
    let previous = shared.replayer_start();
    shared.set_replayer_sound(sound.name.clone(), samples, duration);
    shared.set_replayer_start(previous.clamp(0.0, duration.max(0.0)));
    panel.dirty = true;
    Ok(sound.name.clone())
}
