//! The `MIX` face: four channel strips and a master, and the two reverb sections under them.
//!
//! The strips are the same devices the knob row shows, seen from the bus end: each one is a fader (the machine's own `VOLUME`),
//! a pan, two sends, `PRE`/`POST`, a mute and a meter. The master column holds the output meter, the master fader and nothing
//! else — it belongs to the rack, not to a device.
//!
//! Everything here is `Rect` arithmetic plus interact calls, so a test can drive a fader with real egui frames and assert on the
//! atomics the audio thread reads. The geometry is published (`strip_rects`, `band_rects`) so the painter and the tests cannot
//! disagree about where a control is.

use std::sync::Arc;

use eframe::egui::Painter;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use acid_core::param::master_volume;

use crate::state::SharedState;

use super::layout::{self, MixerAreas};
use super::theme::{self, Palette};
use super::{PanelState, text};

/// One strip's furniture. Every rect is inside the strip it belongs to, so the painter and a click cannot disagree.
///
/// The sends and the reverb controls arrive with task 9; this is what task 8 draws.
pub struct StripRects {
    pub strip: Rect,
    /// The fader's track: the whole travel, so a drag up is louder and a drag down is quieter.
    pub fader: Rect,
    /// The meter's column, beside the fader.
    pub meter: Rect,
    /// The `PAN` knob's cell.
    pub pan: Rect,
    /// The `MUTE` key.
    pub mute: Rect,
    /// The name the strip prints.
    pub name: Rect,
}

/// Each strip's furniture, left to right, one per device in the rack.
///
/// The master is not in this list: it is `layout::master_cell`, at the wall, and it has no pan, sends or mute of its own.
pub fn strip_rects(area: Rect, count: usize) -> Vec<StripRects> {
    layout::mixer_strip_cells(area, count)
        .into_iter()
        .map(|strip| {
            let unit = strip.height() / layout::MIXER_STRIP_HEIGHT;
            let inset = 8.0 * unit;
            let name = Rect::from_min_max(
                Pos2::new(strip.left() + inset, strip.top() + 8.0 * unit),
                Pos2::new(strip.right() - inset, strip.top() + 24.0 * unit),
            );
            // The fader is a vertical track on the left third, with the meter's column beside it.
            let fader = Rect::from_min_max(
                Pos2::new(strip.left() + inset, name.bottom() + 10.0 * unit),
                Pos2::new(
                    strip.left() + inset + 26.0 * unit,
                    strip.top() + 190.0 * unit,
                ),
            );
            let meter = Rect::from_min_max(
                Pos2::new(fader.right() + 10.0 * unit, fader.top()),
                Pos2::new(fader.right() + 26.0 * unit, fader.bottom()),
            );
            let pan = Rect::from_min_max(
                Pos2::new(strip.left() + inset, fader.bottom() + 10.0 * unit),
                Pos2::new(strip.right() - inset, fader.bottom() + 44.0 * unit),
            );
            let mute = Rect::from_min_max(
                Pos2::new(strip.left() + inset, strip.bottom() - 40.0 * unit),
                Pos2::new(strip.right() - inset, strip.bottom() - 10.0 * unit),
            );
            StripRects {
                strip,
                fader,
                meter,
                pan,
                mute,
                name,
            }
        })
        .collect()
}

/// Draw the whole mixer, and write what the player did into the atomics.
///
/// `states` is the rack's mirror, one `Arc` per strip, in rack order; `global` is the rack's one mix. Both are filled by `main`
/// once a frame, so a strip the panel draws is a strip that exists.
pub fn draw(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    areas: MixerAreas,
    scale: f32,
    palette: Palette,
) {
    ui.painter()
        .rect_filled(areas.strips, 0.0, palette.well.gamma_multiply(0.6));
    let strips = strip_rects(areas.strips, state.states.len());
    for (index, rects) in strips.iter().enumerate() {
        let Some(shared) = state.states.get(index).cloned() else {
            continue;
        };
        draw_strip(ui, state, &shared, rects, index, scale, palette);
    }
    draw_master(ui, state, &areas, scale, palette);
    // The reverb band's two rows are task 9's; until then the band is drawn empty so the face does not change shape when it
    // arrives.
    ui.painter()
        .rect_filled(areas.band, 0.0, palette.well.gamma_multiply(0.6));
}

/// One channel strip: name, fader, meter, pan, mute.
fn draw_strip(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    shared: &Arc<SharedState>,
    rects: &StripRects,
    index: usize,
    scale: f32,
    palette: Palette,
) {
    let painter = ui.painter().clone();
    // Clicking anywhere on a strip selects that device for the panel, which is the strip band's own `Select` request: the lit
    // cell above and the mixer cannot disagree about which device is showing.
    let response = ui.interact(
        rects.strip,
        ui.scope_id().with(("mix-strip", index)),
        Sense::click(),
    );
    if response.clicked() {
        state.device_request = Some(crate::device::Request::Select(index));
    }
    let name = state
        .strip
        .cells
        .get(index)
        .map(|cell| cell.name.clone())
        .unwrap_or_default();
    painter.text(
        rects.name.center(),
        Align2::CENTER_CENTER,
        text::fit(
            &painter,
            &name,
            FontId::proportional(11.0 * scale),
            rects.name.width(),
        ),
        FontId::proportional(11.0 * scale),
        palette.silkscreen,
    );
    fader(ui, state, shared, rects.fader, index, scale, palette);
    meter(&painter, rects.meter, shared.peak.get(), scale, palette);
    knob_cell(
        ui,
        state,
        shared,
        rects.pan,
        egui::Id::unique(("mix-pan", index)),
        "PAN",
        &mut PanCell { shared },
        scale,
        palette,
    );
    let muted = shared.is_muted();
    let key = ui.interact(
        rects.mute,
        ui.scope_id().with(("mix-mute", index)),
        Sense::click(),
    );
    painter.rect_filled(
        rects.mute,
        theme::KEY_CORNER * scale,
        if muted {
            palette.led_on
        } else {
            palette.key_face
        },
    );
    painter.text(
        rects.mute.center(),
        Align2::CENTER_CENTER,
        if muted { "MUTE ON" } else { "MUTE OFF" },
        FontId::monospace(9.0 * scale),
        if muted {
            palette.lit_ink
        } else {
            palette.raised_ink
        },
    );
    if key.clicked() {
        state.device_request = Some(crate::device::Request::SetMute(index, !muted));
    }
}

/// A fader: a vertical track, a cap, and a relative drag on `SharedState::volume` — the same atomic the `VOLUME` knob writes.
///
/// The drag is relative because the value is read back from the atomic every frame: an absolute drag would jump the fader when
/// a learned controller moved the same level between two frames.
fn fader(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    shared: &Arc<SharedState>,
    rect: Rect,
    index: usize,
    scale: f32,
    palette: Palette,
) {
    let id = egui::Id::unique(("mix-fader", index));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let mut value = shared.volume.get();
    if response.dragged() {
        // Up is louder. The whole travel is the full range, so the fader's own height sets its resolution.
        let travel = -response.drag_delta().y / rect.height().max(1.0);
        value = (value + travel).clamp(0.0, 1.0);
        shared.volume.set(value);
        state.volume = value;
        state.dirty = true;
    }
    let painter = ui.painter();
    let track = Rect::from_center_size(rect.center(), Vec2::new(4.0 * scale, rect.height()));
    painter.rect_filled(track, 2.0 * scale, palette.well);
    // The cap sits where the fader is, not where the hand is: the atomic is the truth, so a learned controller moves it too.
    let at = rect.bottom() - rect.height() * value.clamp(0.0, 1.0);
    let cap = Rect::from_center_size(
        Pos2::new(rect.center().x, at),
        Vec2::new(rect.width(), 10.0 * scale),
    );
    painter.rect_filled(cap, theme::KEY_CORNER * scale, palette.panel_raised);
    painter.rect_stroke(
        cap,
        theme::KEY_CORNER * scale,
        Stroke::new(1.0, palette.silkscreen_dim),
        egui::StrokeKind::Inside,
    );
}

/// A meter: a column of segments, filled from the bottom by the strip's published peak.
///
/// The fall-off is the panel's: the audio thread publishes one peak per block and this draws it, so the ballistics cost the
/// callback nothing.
fn meter(painter: &Painter, rect: Rect, peak: f32, scale: f32, palette: Palette) {
    const SEGMENTS: usize = 16;
    painter.rect_filled(rect, 1.0, palette.well);
    let step = rect.height() / SEGMENTS as f32;
    let lit = (peak.clamp(0.0, 1.0) * SEGMENTS as f32).ceil() as usize;
    for segment in 0..SEGMENTS {
        let bottom = rect.bottom() - segment as f32 * step;
        let cell = Rect::from_min_max(
            Pos2::new(rect.left() + scale, bottom - step + scale),
            Pos2::new(rect.right() - scale, bottom - scale),
        );
        let colour = if segment >= SEGMENTS - 2 {
            palette.led_accent
        } else {
            palette.led_on
        };
        painter.rect_filled(
            cell,
            0.0,
            if segment < lit {
                colour
            } else {
                palette.led_off.gamma_multiply(0.4)
            },
        );
    }
}

/// A knob in a strip: a relative drag on one atomic, drawn as a ring with a pointer.
///
/// The sends and `PAN` share it. The value is read from the atomic each frame, so a learned controller and the hand are one
/// control, not two.
trait KnobSource {
    fn get(&self) -> f32;
    fn set(&self, value: f32);
}

struct PanCell<'a> {
    shared: &'a Arc<SharedState>,
}

impl KnobSource for PanCell<'_> {
    fn get(&self) -> f32 {
        self.shared.pan.get()
    }
    fn set(&self, value: f32) {
        self.shared.pan.set(value);
    }
}

#[allow(clippy::too_many_arguments)]
fn knob_cell(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    _shared: &Arc<SharedState>,
    rect: Rect,
    id: egui::Id,
    label: &str,
    source: &mut dyn KnobSource,
    scale: f32,
    palette: Palette,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let mut value = source.get();
    if response.dragged() {
        value = (value
            + (response.drag_delta().x + -response.drag_delta().y) / rect.height().max(1.0))
        .clamp(if label == "PAN" { -1.0 } else { 0.0 }, 1.0);
        source.set(value);
        state.dirty = true;
    }
    let painter = ui.painter();
    let radius = (rect.height() * 0.5 - 10.0 * scale).max(4.0);
    let centre = Pos2::new(rect.center().x, rect.top() + radius + 2.0 * scale);
    painter.circle_filled(centre, radius, palette.panel_raised);
    painter.circle_stroke(centre, radius, Stroke::new(1.0, palette.silkscreen_dim));
    // The pointer turns from -135° (bottom left) to +135° (bottom right).
    let angle = std::f32::consts::FRAC_PI_4 * 3.0 * value.clamp(-1.0, 1.0);
    let tip = centre + Vec2::new(angle.sin(), -angle.cos()) * radius;
    painter.line_segment([centre, tip], Stroke::new(1.5 * scale, palette.raised_ink));
    painter.text(
        Pos2::new(rect.center().x, centre.y + radius + 8.0 * scale),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(9.0 * scale),
        palette.silkscreen,
    );
}

/// The master column: the output meter and the master fader — the control the wishlist had been holding a place for.
fn draw_master(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    areas: &MixerAreas,
    scale: f32,
    palette: Palette,
) {
    let rect = layout::master_cell(areas.strips);
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0.0, palette.panel_raised.gamma_multiply(0.5));
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 16.0 * scale),
        Align2::CENTER_CENTER,
        "MASTER",
        FontId::monospace(10.0 * scale),
        palette.silkscreen,
    );
    let global = Arc::clone(&state.global);
    let meter_rect = Rect::from_min_max(
        Pos2::new(rect.center().x - 8.0 * scale, rect.top() + 34.0 * scale),
        Pos2::new(rect.center().x + 8.0 * scale, rect.top() + 170.0 * scale),
    );
    meter(
        &painter,
        meter_rect,
        global.master_peak.get(),
        scale,
        palette,
    );

    let fader_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 40.0 * scale, rect.top() + 34.0 * scale),
        Pos2::new(rect.right() - 40.0 * scale, rect.top() + 170.0 * scale),
    );
    let response = ui.interact(
        fader_rect,
        egui::Id::unique("mix-master"),
        Sense::click_and_drag(),
    );
    if response.dragged() {
        let travel = -response.drag_delta().y / fader_rect.height().max(1.0);
        global
            .master
            .set((global.master.get() + travel).clamp(0.0, 1.0));
        state.dirty = true;
    }
    let track = Rect::from_center_size(
        fader_rect.center(),
        Vec2::new(4.0 * scale, fader_rect.height()),
    );
    painter.rect_filled(track, 2.0 * scale, palette.well);
    let at = fader_rect.bottom() - fader_rect.height() * master_volume(global.master.get()).sqrt();
    let cap = Rect::from_center_size(
        Pos2::new(fader_rect.center().x, at),
        Vec2::new(fader_rect.width() * 0.6, 10.0 * scale),
    );
    painter.rect_filled(cap, theme::KEY_CORNER * scale, palette.panel_raised);
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 184.0 * scale),
        Align2::CENTER_CENTER,
        "MASTER",
        FontId::monospace(9.0 * scale),
        palette.silkscreen_dim,
    );
}
