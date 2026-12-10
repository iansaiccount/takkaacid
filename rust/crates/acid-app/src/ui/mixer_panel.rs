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
use std::sync::atomic::Ordering;

use eframe::egui::Painter;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::state::SharedState;

use super::layout::{self, MixerAreas};
use super::theme::{self, Palette};
use super::tips;
use super::{PanelState, text};

/// One strip's furniture. Every rect is inside the strip it belongs to, so the painter and a click cannot disagree.
pub struct StripRects {
    pub strip: Rect,
    /// The fader's track: the whole travel, so a drag up is louder and a drag down is quieter.
    pub fader: Rect,
    /// The meter's column, beside the fader.
    pub meter: Rect,
    /// The `PAN` knob's cell.
    pub pan: Rect,
    /// The `VERB` send knob's cell: how much of this strip goes into **its own** reverb.
    pub verb: Rect,
    /// The `GLB` send knob's cell: how much of it goes into the one **global** reverb.
    pub global: Rect,
    /// The `PRE` key: the track send taps before the fader and the mute.
    pub pre: Rect,
    /// The `POST` key: the track send taps after them.
    pub post: Rect,
    /// The `MUTE` key.
    pub mute: Rect,
    /// The name the strip prints.
    pub name: Rect,
}

/// Each strip's furniture, left to right, one per device in the rack.
///
/// The master is not in this list: it is `layout::master_cell`, at the wall, and it has no pan, sends or mute of its own.
///
/// The column reads top to bottom as the signal does: name, fader and meter, `PAN`, the two sends, the tap they are taken at, and
/// the mute at the foot. The sends and the `PRE`/`POST` pair split the strip into the same two halves, so `VERB` sits over `PRE`
/// and `GLB` over `POST` — the top half is one send with its tap, the bottom half the other.
pub fn strip_rects(area: Rect, count: usize) -> Vec<StripRects> {
    layout::mixer_strip_cells(area, count)
        .into_iter()
        .map(|strip| {
            let unit = strip.height() / layout::MIXER_STRIP_HEIGHT;
            let inset = 8.0 * unit;
            // One measurement, in design pixels, turned into this strip's own: every row below is a pair of those numbers, so
            // the column cannot drift out of its 262 px as one rect is nudged.
            let row = |top: f32, bottom: f32, left: f32, right: f32| {
                Rect::from_min_max(
                    Pos2::new(strip.left() + left * unit, strip.top() + top * unit),
                    Pos2::new(strip.left() + right * unit, strip.top() + bottom * unit),
                )
            };
            let left = inset;
            let right = strip.width() / unit - inset;
            // The two halves the sends and the keys share, less the gap between them.
            let half = (right - left - theme::GAP) / 2.0;
            let name = row(6.0, 22.0, left, right);
            let fader = row(30.0, 140.0, left, left + 26.0);
            let meter = row(30.0, 140.0, left + 36.0, left + 52.0);
            let pan = row(144.0, 180.0, left, right);
            let verb = row(184.0, 218.0, left, left + half);
            let global = row(184.0, 218.0, left + half + theme::GAP, right);
            let pre = row(222.0, 238.0, left, left + half);
            let post = row(222.0, 238.0, left + half + theme::GAP, right);
            let mute = row(242.0, 258.0, left, right);
            StripRects {
                strip,
                fader,
                meter,
                pan,
                verb,
                global,
                pre,
                post,
                mute,
                name,
            }
        })
        .collect()
}

/// The reverb band's furniture: two rows of the same three knobs, an `ON` key and a heading each, the track's over the
/// global's.
pub struct BandRects {
    pub track_heading: Rect,
    pub track_on: Rect,
    pub track_size: Rect,
    pub track_damp: Rect,
    pub track_predelay: Rect,
    pub global_heading: Rect,
    pub global_on: Rect,
    pub global_size: Rect,
    pub global_damp: Rect,
    pub global_predelay: Rect,
}

/// The reverb band's furniture: a row per reverb, each row the heading and then `SIZE`, `DAMP`, `PRE-DELAY` and `ON`.
///
/// The two rows are the same row, so one function draws both and a change to the shape of the band is one edit. The `ON` key is
/// at the wall rather than beside the heading: it is the switch for the row it ends, and a row is read left to right.
pub fn band_rects(area: Rect) -> BandRects {
    let unit = area.height() / layout::MIXER_BAND_HEIGHT;
    let inset = 10.0 * unit;
    // A row is a heading, three knob cells and a key, inside the band's own inset.
    let row = |top: f32| {
        let height = (58.0 * unit).min(area.height() / 2.0 - inset);
        let top = area.top() + top * unit;
        let left = area.left() + inset;
        let right = area.right() - inset;
        // The heading takes the first third; the three knobs and the key share the rest.
        let knobs_left = left + (area.width() - 2.0 * inset) * 0.34;
        let key_width = 46.0 * unit;
        let cell = (right - key_width - theme::GAP - knobs_left) / 3.0;
        let at = |column: usize| {
            let x = knobs_left + column as f32 * (cell + theme::GAP);
            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + cell, top + height))
        };
        let key = Rect::from_min_max(
            Pos2::new(right - key_width, top + height * 0.25),
            Pos2::new(right, top + height * 0.75),
        );
        let heading = Rect::from_min_max(
            Pos2::new(left, top),
            Pos2::new(knobs_left - theme::GAP, top + height),
        );
        (heading, at(0), at(1), at(2), key)
    };
    let (track_heading, track_size, track_damp, track_predelay, track_on) = row(14.0);
    let (global_heading, global_size, global_damp, global_predelay, global_on) = row(78.0);
    BandRects {
        track_heading,
        track_on,
        track_size,
        track_damp,
        track_predelay,
        global_heading,
        global_on,
        global_size,
        global_damp,
        global_predelay,
    }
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
    draw_band(ui, state, areas.band, scale, palette);
}

/// The reverb band: two rows, each a heading, `SIZE`, `DAMP`, `PRE-DELAY` and `ON`.
///
/// The track row is the **selected** strip's own reverb — the strip the strip band lights — and its heading carries that strip's
/// name, so the knobs and the strip they are shaping cannot be in doubt. The global row is the rack's one reverb, which belongs to
/// no device.
fn draw_band(ui: &mut egui::Ui, state: &mut PanelState, area: Rect, scale: f32, palette: Palette) {
    ui.painter()
        .rect_filled(area, 0.0, palette.well.gamma_multiply(0.6));
    let rects = band_rects(area);
    let selected = state.strip.selected;
    let name = state
        .strip
        .cells
        .get(selected)
        .map(|cell| cell.name.clone())
        .unwrap_or_default();
    // The strip the band names is the strip whose reverb the knobs shape, and it is the rack's mirror, not a copy: clicking a
    // strip above moves both.
    let track = state.states.get(selected).cloned();
    let track: &dyn VerbParams = match track.as_ref() {
        Some(shared) => &**shared,
        None => &NoVerb,
    };
    draw_verb_row(ui, state, &rects, track, Row::Track, &name, scale, palette);
    let global = Arc::clone(&state.global);
    draw_verb_row(ui, state, &rects, &*global, Row::Global, "", scale, palette);
}

/// Which of the band's two rows a control belongs to.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Row {
    Track,
    Global,
}

impl Row {
    /// The row's four rectangles, from the one geometry: the knob cells and the key, in the order `VerbKnob::ALL` draws them.
    fn cells(self, rects: &BandRects) -> ([Rect; 3], Rect, Rect) {
        match self {
            Row::Track => (
                [rects.track_size, rects.track_damp, rects.track_predelay],
                rects.track_on,
                rects.track_heading,
            ),
            Row::Global => (
                [rects.global_size, rects.global_damp, rects.global_predelay],
                rects.global_on,
                rects.global_heading,
            ),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Row::Track => "TRACK REVERB",
            Row::Global => "GLOBAL REVERB",
        }
    }

    /// The row's tip: its three knobs and its `ON` key are one section, and one entry explains the section.
    fn tip(self) -> tips::Control {
        match self {
            Row::Track => tips::Control::MixTrackReverb,
            Row::Global => tips::Control::MixGlobalReverb,
        }
    }
}

/// One row of the reverb band: its heading, three knobs and its `ON` key, driving whichever reverb `params` is.
#[allow(clippy::too_many_arguments)]
fn draw_verb_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &BandRects,
    params: &dyn VerbParams,
    row: Row,
    named: &str,
    scale: f32,
    palette: Palette,
) {
    let (cells, on_rect, heading) = row.cells(rects);
    let painter = ui.painter().clone();
    painter.text(
        Pos2::new(heading.left(), heading.center().y),
        Align2::LEFT_CENTER,
        row.title(),
        FontId::monospace(10.0 * scale),
        palette.silkscreen,
    );
    // The strip's own name under the section, at half the weight: the section is what the row is, the name is whose it is.
    if !named.is_empty() {
        painter.text(
            Pos2::new(heading.left(), heading.center().y + 14.0 * scale),
            Align2::LEFT_CENTER,
            text::fit(
                &painter,
                named,
                FontId::proportional(10.0 * scale),
                heading.width(),
            ),
            FontId::proportional(10.0 * scale),
            palette.silkscreen_dim,
        );
    }
    let control = row.tip();
    for (index, knob) in VerbKnob::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            cells[index],
            egui::Id::unique(("mix-verb-knob", index, row == Row::Global)),
            knob.label(),
            &mut VerbCell { params, knob },
            control,
            scale,
            palette,
        );
    }
    let on = params.on();
    let response = ui.interact(
        on_rect,
        egui::Id::unique(("mix-verb-on", row == Row::Global)),
        Sense::click(),
    );
    paint_key(
        &painter,
        on_rect,
        if on { "ON" } else { "OFF" },
        on,
        scale,
        palette,
    );
    if response.clicked() {
        params.set_on(!on);
        state.dirty = true;
    }
    tips::hover(&response, state.help(), control);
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
    //
    // **No tip on this widget.** It covers every control on the strip, and egui allows one tooltip per layer which only a widget
    // that is a descendant of the holder may take over: a tip asked for here opens while the pointer is anywhere on the strip and
    // then blocks `PAN`, `VERB`, `GLB`, `PRE`, `POST`, `MUTE` and the fader — which is exactly what a player reported. The words
    // are on the name below, the one rect on a strip that contains no other control.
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
    // The name says which machine the column is, and clicks select it like the rest of the strip: the strip band's own tip,
    // one control, one explanation.
    let named = ui.interact(
        rects.name,
        ui.scope_id().with(("mix-name", index)),
        Sense::click(),
    );
    if named.clicked() {
        state.device_request = Some(crate::device::Request::Select(index));
    }
    tips::hover(&named, state.help(), tips::Control::DeviceCell);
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
        rects.pan,
        egui::Id::unique(("mix-pan", index)),
        "PAN",
        &mut PanCell { shared },
        tips::Control::MixPan,
        scale,
        palette,
    );
    // The two sends, over the two halves their taps share: the strip's top half is the track reverb, the bottom half the one
    // every strip sends into.
    knob_cell(
        ui,
        state,
        rects.verb,
        egui::Id::unique(("mix-verb", index)),
        "VERB",
        &mut SendCell {
            shared,
            send: Send::Track,
        },
        tips::Control::MixVerbSend,
        scale,
        palette,
    );
    knob_cell(
        ui,
        state,
        rects.global,
        egui::Id::unique(("mix-global", index)),
        "GLB",
        &mut SendCell {
            shared,
            send: Send::Global,
        },
        tips::Control::MixGlobalSend,
        scale,
        palette,
    );
    // `PRE` and `POST` are one switch drawn twice: clicking either writes `verb_pre`, and the pair lights the one the send is
    // taken at. A pair rather than one key that cycles, because a player reaching for "pre" should not have to find out what it
    // was set to first.
    let pre = shared.verb_pre.load(Ordering::Relaxed);
    tap_key(
        ui,
        state,
        shared,
        rects.pre,
        egui::Id::unique(("mix-pre", index)),
        "PRE",
        pre,
        true,
        scale,
        palette,
    );
    tap_key(
        ui,
        state,
        shared,
        rects.post,
        egui::Id::unique(("mix-post", index)),
        "POST",
        !pre,
        false,
        scale,
        palette,
    );
    let muted = shared.is_muted();
    let key = ui.interact(
        rects.mute,
        ui.scope_id().with(("mix-mute", index)),
        Sense::click(),
    );
    paint_key(
        &painter,
        rects.mute,
        if muted { "MUTE ON" } else { "MUTE OFF" },
        muted,
        scale,
        palette,
    );
    if key.clicked() {
        state.device_request = Some(crate::device::Request::SetMute(index, !muted));
    }
    tips::hover(&key, state.help(), tips::Control::MixMute);
}

/// A key the strip paints: the face's own keycap, lit when the state it shows is on.
///
/// One painter for `PRE`, `POST`, `MUTE` and the reverbs' `ON`, so four keys cannot drift apart in corner, weight or ink.
fn paint_key(
    painter: &Painter,
    rect: Rect,
    caption: &str,
    lit: bool,
    scale: f32,
    palette: Palette,
) {
    painter.rect_filled(
        rect,
        theme::KEY_CORNER * scale,
        if lit {
            palette.led_on
        } else {
            palette.key_face
        },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        caption,
        FontId::monospace(9.0 * scale),
        if lit {
            palette.lit_ink
        } else {
            palette.raised_ink
        },
    );
}

/// One of the strip's two tap keys. `set_pre` is the value the key writes, so the call site reads as the pair it is: `PRE`
/// lights and writes `true`, `POST` lights and writes `false`.
#[allow(clippy::too_many_arguments)]
fn tap_key(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    shared: &Arc<SharedState>,
    rect: Rect,
    id: egui::Id,
    caption: &str,
    lit: bool,
    set_pre: bool,
    scale: f32,
    palette: Palette,
) {
    let response = ui.interact(rect, id, Sense::click());
    paint_key(ui.painter(), rect, caption, lit, scale, palette);
    if response.clicked() {
        shared.verb_pre.store(set_pre, Ordering::Relaxed);
        state.dirty = true;
    }
    tips::hover(&response, state.help(), tips::Control::MixVerbPre);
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
    tips::hover(&response, state.help(), tips::Control::MixFader);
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

/// A knob in a strip or in the reverb band: a relative drag on one atomic, drawn as a ring with a pointer.
///
/// The value is read from the atomic each frame, so a learned controller and the hand are one control, not two.
trait KnobSource {
    fn get(&self) -> f32;
    fn set(&self, value: f32);
    /// The ends the knob's travel reaches. `PAN` is the only bipolar control on the face, and the range belongs to the atomic it
    /// drives rather than to the caption drawn under it: a knob is clamped by what it writes, not by what it is called.
    fn range(&self) -> (f32, f32);
}

/// `PAN`: one strip's position in the image, −1 hard left to +1 hard right.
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
    fn range(&self) -> (f32, f32) {
        (-1.0, 1.0)
    }
}

/// Which of a strip's two sends a knob is: its own reverb, or the one every strip shares.
///
/// One enum and one match, so the two knobs cannot be wired to each other's atomic by a copy.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Send {
    Track,
    Global,
}

impl Send {
    fn atomic(self, shared: &SharedState) -> &crate::state::AtomicF32 {
        match self {
            Send::Track => &shared.verb_send,
            Send::Global => &shared.global_send,
        }
    }
}

/// One of a strip's two send knobs.
struct SendCell<'a> {
    shared: &'a Arc<SharedState>,
    send: Send,
}

impl KnobSource for SendCell<'_> {
    fn get(&self) -> f32 {
        self.send.atomic(self.shared).get()
    }
    fn set(&self, value: f32) {
        self.send.atomic(self.shared).set(value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
}

/// One of a reverb's three controls, in the order the band draws them.
#[derive(Copy, Clone, PartialEq, Eq)]
enum VerbKnob {
    Size,
    Damp,
    Predelay,
}

impl VerbKnob {
    /// The three, left to right. The band's row and its rectangles both walk this, so a control added here is drawn and
    /// hit-tested without a second list.
    const ALL: [VerbKnob; 3] = [VerbKnob::Size, VerbKnob::Damp, VerbKnob::Predelay];

    fn label(self) -> &'static str {
        match self {
            VerbKnob::Size => "SIZE",
            VerbKnob::Damp => "DAMP",
            VerbKnob::Predelay => "PRE-DELAY",
        }
    }
}

/// A reverb's four controls, whichever reverb it is: the track's lives on a device's `SharedState`, the global one on the rack's
/// `GlobalMix`. The band draws both rows with one painter, so the two types answer the same four questions.
///
/// Values rather than atomics: the row is the same picture whether it is driving a device, the rack, or nothing at all, and the
/// panel's first frame — before `main` has filled the rack's mirror — is one row with nothing behind it.
trait VerbParams {
    fn get(&self, knob: VerbKnob) -> f32;
    fn set(&self, knob: VerbKnob, value: f32);
    fn on(&self) -> bool;
    fn set_on(&self, on: bool);
}

impl VerbParams for SharedState {
    /// Which number a reverb knob drives — the one mapping, per type, in the module that draws it.
    fn get(&self, knob: VerbKnob) -> f32 {
        match knob {
            VerbKnob::Size => self.reverb_size.get(),
            VerbKnob::Damp => self.reverb_damp.get(),
            VerbKnob::Predelay => self.reverb_predelay.get(),
        }
    }
    fn set(&self, knob: VerbKnob, value: f32) {
        let cell = match knob {
            VerbKnob::Size => &self.reverb_size,
            VerbKnob::Damp => &self.reverb_damp,
            VerbKnob::Predelay => &self.reverb_predelay,
        };
        cell.set(value);
    }
    fn on(&self) -> bool {
        self.reverb_on.load(Ordering::Relaxed)
    }
    fn set_on(&self, on: bool) {
        self.reverb_on.store(on, Ordering::Relaxed);
    }
}

impl VerbParams for crate::device::GlobalMix {
    fn get(&self, knob: VerbKnob) -> f32 {
        match knob {
            VerbKnob::Size => self.reverb_size.get(),
            VerbKnob::Damp => self.reverb_damp.get(),
            VerbKnob::Predelay => self.reverb_predelay.get(),
        }
    }
    fn set(&self, knob: VerbKnob, value: f32) {
        let cell = match knob {
            VerbKnob::Size => &self.reverb_size,
            VerbKnob::Damp => &self.reverb_damp,
            VerbKnob::Predelay => &self.reverb_predelay,
        };
        cell.set(value);
    }
    fn on(&self) -> bool {
        self.reverb_on.load(Ordering::Relaxed)
    }
    fn set_on(&self, on: bool) {
        self.reverb_on.store(on, Ordering::Relaxed);
    }
}

/// A reverb row with nothing behind it: the panel's first frame, before `main` has filled the rack's mirror. The knobs are drawn
/// and inert, so the band keeps its shape for that frame instead of flickering a hole in the middle of the mixer.
struct NoVerb;

impl VerbParams for NoVerb {
    fn get(&self, _knob: VerbKnob) -> f32 {
        0.0
    }
    fn set(&self, _knob: VerbKnob, _value: f32) {}
    fn on(&self) -> bool {
        false
    }
    fn set_on(&self, _on: bool) {}
}

/// One knob in the reverb band.
struct VerbCell<'a> {
    params: &'a dyn VerbParams,
    knob: VerbKnob,
}

impl KnobSource for VerbCell<'_> {
    fn get(&self) -> f32 {
        self.params.get(self.knob)
    }
    fn set(&self, value: f32) {
        self.params.set(self.knob, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn knob_cell(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rect: Rect,
    id: egui::Id,
    label: &str,
    source: &mut dyn KnobSource,
    control: tips::Control,
    scale: f32,
    palette: Palette,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let (low, high) = source.range();
    let mut value = source.get();
    if response.dragged() {
        value = (value
            + (response.drag_delta().x + -response.drag_delta().y) / rect.height().max(1.0))
        .clamp(low, high);
        source.set(value);
        state.dirty = true;
    }
    let painter = ui.painter();
    let radius = (rect.height() * 0.5 - 10.0 * scale).max(4.0);
    let centre = Pos2::new(rect.center().x, rect.top() + radius + 2.0 * scale);
    painter.circle_filled(centre, radius, palette.panel_raised);
    painter.circle_stroke(centre, radius, Stroke::new(1.0, palette.silkscreen_dim));
    // The pointer turns from -135° (bottom left) to +135° (bottom right) across the knob's own range.
    let travel = if high > low {
        (value - low) / (high - low)
    } else {
        0.0
    };
    let angle = std::f32::consts::FRAC_PI_4 * 3.0 * (travel * 2.0 - 1.0).clamp(-1.0, 1.0);
    let tip = centre + Vec2::new(angle.sin(), -angle.cos()) * radius;
    painter.line_segment([centre, tip], Stroke::new(1.5 * scale, palette.raised_ink));
    painter.text(
        Pos2::new(rect.center().x, centre.y + radius + 8.0 * scale),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(9.0 * scale),
        palette.silkscreen,
    );
    tips::hover(&response, state.help(), control);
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
    tips::hover(&response, state.help(), tips::Control::MixMaster);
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
    // The cap sits where the fader is, as the strip faders' caps do: the position is the value, so the master reads on the same
    // scale as every strip beside it.
    let at = fader_rect.bottom() - fader_rect.height() * global.master.get().clamp(0.0, 1.0);
    let cap = Rect::from_center_size(
        Pos2::new(fader_rect.center().x, at),
        Vec2::new(fader_rect.width() * 0.6, 10.0 * scale),
    );
    painter.rect_filled(cap, theme::KEY_CORNER * scale, palette.panel_raised);
}
