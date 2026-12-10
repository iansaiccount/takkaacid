//! The `MIX` face: four channel strips and a master, and the effects band under them.
//!
//! The strips are the same devices the knob row shows, seen from the bus end: each one is a fader (the machine's own `VOLUME`),
//! a pan, four sends, `PRE`/`POST`, a mute and a meter. The master column holds the output meter and the master fader — it
//! belongs to the rack, not to a device. The band under them is three columns, `REVERB` | `DELAY` | `EQ`, each with the selected
//! strip's row over the rack's.
//!
//! Everything here is `Rect` arithmetic plus interact calls, so a test can drive a fader with real egui frames and assert on the
//! atomics the audio thread reads. The geometry is published (`strip_rects`, `band_rects`) so the painter and the tests cannot
//! disagree about where a control is.

/// How many sends a strip has: its own reverb, the rack's reverb, its own delay, the rack's delay.
const SENDS: usize = 4;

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
    /// The four sends, one narrow cell each: this strip's own reverb, the rack's reverb, its own delay, the rack's delay.
    /// The row kept its height when it split in two, so the knobs are the size they were and only narrower.
    pub verb: Rect,
    pub verb_global: Rect,
    pub delay: Rect,
    pub delay_global: Rect,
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
            let name = row(6.0, 22.0, left, right);
            let fader = row(30.0, 140.0, left, left + 26.0);
            let meter = row(30.0, 140.0, left + 36.0, left + 52.0);
            let pan = row(144.0, 180.0, left, right);
            // The send row is four cells where it was two. The row keeps its 34 px, and the knob's diameter follows the
            // cell's *height*, which has not changed — so the sends are the size they were and only narrower.
            let cell = (right - left - (SENDS - 1) as f32 * theme::GAP) / SENDS as f32;
            let send = |index: usize| {
                let cell_left = left + index as f32 * (cell + theme::GAP);
                row(184.0, 218.0, cell_left, cell_left + cell)
            };
            let pre = row(222.0, 238.0, left, left + cell);
            let post = row(222.0, 238.0, left + cell + theme::GAP, right);
            let mute = row(242.0, 258.0, left, right);
            StripRects {
                strip,
                fader,
                meter,
                pan,
                verb: send(0),
                verb_global: send(1),
                delay: send(2),
                delay_global: send(3),
                pre,
                post,
                mute,
                name,
            }
        })
        .collect()
}

/// The effects the band has a column for, left to right.
///
/// **One list of the band's columns.** The geometry walks it, the headings are read from it, and the panel's tests count it —
/// so a fourth effect is a variant and a column rather than a new set of rects beside the old ones. The picker round that
/// chooses which two a track runs replaces the *drawing* loop, not this list.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    Verb,
    Delay,
    Eq,
}

impl Effect {
    /// Every column, in the order the band shows them.
    pub const ALL: [Effect; 3] = [Effect::Verb, Effect::Delay, Effect::Eq];

    /// Where this column sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|effect| *effect == self)
            .expect("every effect is in ALL")
    }

    /// The word at the top of its column, after `TRACK` or `GLOBAL`.
    pub fn title(self) -> &'static str {
        match self {
            Effect::Verb => "REVERB",
            Effect::Delay => "DELAY",
            Effect::Eq => "EQ",
        }
    }
}

/// One column of the band, for one row: the heading that names it, the three knobs it draws, its `ON` key, and two spare keys
/// — the delay's `FREE` and `PING`, which live under the heading so the three knobs keep their width.
pub struct ColumnRects {
    pub heading: Rect,
    pub knobs: [Rect; 3],
    pub on: Rect,
    pub extras: [Rect; 2],
}

/// The band's furniture: `columns[effect][row]`, row 0 the selected track's and row 1 the rack's.
pub struct BandRects {
    pub columns: [[ColumnRects; 2]; 3],
}

/// The band's three columns, each with the track's row over the global's.
///
/// One function for all six rows: a column is a heading, three knob cells, two spare keys under the heading and an `ON` key at
/// its wall. Which column a rect belongs to is the only thing that varies, so a change to the shape of the band is one edit.
pub fn band_rects(area: Rect) -> BandRects {
    let unit = area.height() / layout::MIXER_BAND_HEIGHT;
    let inset = 10.0 * unit;
    let columns = Effect::ALL.len() as f32;
    let width = (area.width() - 2.0 * inset - (columns - 1.0) * theme::GAP) / columns;
    let row = |column: usize, top: f32| {
        // Two design pixels short of half the band: the rows are 14 and 78 down and 56 tall, so the second row's foot sits
        // inside the band rather than exactly on its edge, where scaling to 0.65x rounds it a fraction of a pixel outside.
        let height = (56.0 * unit).min(area.height() / 2.0 - inset);
        let left = area.left() + inset + column as f32 * (width + theme::GAP);
        let right = left + width;
        let top = area.top() + top * unit;
        // The heading names the column; the spare keys sit under its name, and the three knobs and `ON` share what is left.
        let heading_width = width * 0.30;
        let key_width = 34.0 * unit;
        let heading = Rect::from_min_max(
            Pos2::new(left, top),
            Pos2::new(left + heading_width, top + height),
        );
        let spare_height = 14.0 * unit;
        let spare = |index: usize| {
            let y = top + height - (2.0 - index as f32) * (spare_height + 2.0 * unit);
            Rect::from_min_max(
                Pos2::new(left, y),
                Pos2::new(left + heading_width - theme::GAP, y + spare_height),
            )
        };
        let on = Rect::from_min_max(
            Pos2::new(right - key_width, top + height * 0.25),
            Pos2::new(right, top + height * 0.75),
        );
        let knobs_left = left + heading_width + theme::GAP;
        // Three cells and three gaps from the heading to the key: the two between the knobs and the one before the key. One
        // gap short and the third knob's right edge sits over the key's left edge, where the key — hit-tested last — would take
        // a click meant for the knob.
        let cell = (right - key_width - 3.0 * theme::GAP - knobs_left) / 3.0;
        let knob = |index: usize| {
            let x = knobs_left + index as f32 * (cell + theme::GAP);
            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + cell, top + height))
        };
        ColumnRects {
            heading,
            knobs: [knob(0), knob(1), knob(2)],
            on,
            extras: [spare(0), spare(1)],
        }
    };
    BandRects {
        columns: [
            [row(0, 14.0), row(0, 78.0)],
            [row(1, 14.0), row(1, 78.0)],
            [row(2, 14.0), row(2, 78.0)],
        ],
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

/// The effects band: three columns, `REVERB` | `DELAY` | `EQ`, each with the selected track's row over the rack's.
///
/// The track row is the **selected** strip's own effect — the strip the strip band lights — and its heading carries that strip's
/// name, so the knobs and the strip they are shaping cannot be in doubt. The global row is the rack's, which belongs to no
/// device. The columns are drawn from one geometry (`band_rects`) and named from one catalogue (`Effect`).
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
    // The strip the band names is the strip whose effects the knobs shape, and it is the rack's mirror, not a copy: clicking a
    // strip above moves both.
    // Cloned out of the panel before anything is drawn, so the rows can take `&mut PanelState` while reading the strip.
    let strip = state.states.get(selected).cloned();
    let track: &dyn VerbParams = match strip.as_ref() {
        Some(shared) => &**shared,
        None => &NoVerb,
    };
    // The same strip as the delay's and the EQ's controls see it: one device, three views, chosen once here.
    let track_fx: &dyn DelayParams = match strip.as_ref() {
        Some(shared) => &**shared,
        None => &NoEffect,
    };
    let track_eq: &dyn EqParams = match strip.as_ref() {
        Some(shared) => &**shared,
        None => &NoEffect,
    };
    let global = Arc::clone(&state.global);
    for effect in Effect::ALL {
        let column = &rects.columns[effect.index()];
        draw_row_heading(ui, Row::Track, effect, &column[0], &name, scale, palette);
        draw_row_heading(ui, Row::Global, effect, &column[1], "", scale, palette);
        match effect {
            Effect::Verb => {
                draw_verb_row(ui, state, &column[0], track, Row::Track, scale, palette);
                draw_verb_row(ui, state, &column[1], &*global, Row::Global, scale, palette);
            }
            Effect::Delay => {
                draw_delay_row(ui, state, &column[0], track_fx, Row::Track, scale, palette);
                draw_delay_row(ui, state, &column[1], &*global, Row::Global, scale, palette);
            }
            Effect::Eq => {
                draw_eq_row(ui, state, &column[0], track_eq, Row::Track, scale, palette);
                draw_eq_row(ui, state, &column[1], &*global, Row::Global, scale, palette);
            }
        }
    }
}

/// One row's heading: `TRACK DELAY`, `GLOBAL EQ`, and the selected strip's name under the track's.
fn draw_row_heading(
    ui: &mut egui::Ui,
    row: Row,
    effect: Effect,
    rects: &ColumnRects,
    named: &str,
    scale: f32,
    palette: Palette,
) {
    let painter = ui.painter().clone();
    let heading = rects.heading;
    painter.text(
        Pos2::new(heading.left(), heading.top() + 8.0 * scale),
        Align2::LEFT_CENTER,
        text::fit(
            &painter,
            &format!("{} {}", row.prefix(), effect.title()),
            FontId::monospace(10.0 * scale),
            heading.width(),
        ),
        FontId::monospace(10.0 * scale),
        palette.silkscreen,
    );
    // The strip's own name under the section, at half the weight: the section is what the row is, the name is whose it is.
    if !named.is_empty() {
        painter.text(
            Pos2::new(heading.left(), heading.top() + 22.0 * scale),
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
}
/// Which of the band's two rows a control belongs to.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Row {
    Track,
    Global,
}

impl Row {
    /// The word the heading starts with: whose row of a column this is.
    fn prefix(self) -> &'static str {
        match self {
            Row::Track => "TRACK",
            Row::Global => "GLOBAL",
        }
    }

    /// The row's tip: a column's three knobs and its keys are one section, and one entry explains the section.
    fn tip(self, effect: Effect) -> tips::Control {
        match effect {
            Effect::Verb => match self {
                Row::Track => tips::Control::MixTrackReverb,
                Row::Global => tips::Control::MixGlobalReverb,
            },
            Effect::Delay => match self {
                Row::Track => tips::Control::MixTrackDelay,
                Row::Global => tips::Control::MixGlobalDelay,
            },
            Effect::Eq => match self {
                Row::Track => tips::Control::MixTrackEq,
                Row::Global => tips::Control::MixGlobalEq,
            },
        }
    }
}

/// One of a delay's three knobs, in the order the column draws them.
#[derive(Copy, Clone, PartialEq, Eq)]
enum DelayKnob {
    Time,
    Feedback,
    Tone,
}

impl DelayKnob {
    const ALL: [DelayKnob; 3] = [DelayKnob::Time, DelayKnob::Feedback, DelayKnob::Tone];

    fn label(self) -> &'static str {
        match self {
            DelayKnob::Time => "TIME",
            DelayKnob::Feedback => "FDBK",
            DelayKnob::Tone => "TONE",
        }
    }
}

/// One of the EQ's three bands, in the order the column draws them — and the order `acid_core::eq` filters them in.
#[derive(Copy, Clone, PartialEq, Eq)]
enum EqBand {
    Low,
    Mid,
    High,
}

impl EqBand {
    const ALL: [EqBand; 3] = [EqBand::Low, EqBand::Mid, EqBand::High];

    fn label(self) -> &'static str {
        match self {
            EqBand::Low => "LOW",
            EqBand::Mid => "MID",
            EqBand::High => "HIGH",
        }
    }
}

/// A delay's controls, whichever delay it is: a strip's own lives on its `SharedState`, the rack's on `GlobalMix`.
trait DelayParams {
    fn get(&self, knob: DelayKnob) -> f32;
    fn set(&self, knob: DelayKnob, value: f32);
    fn on(&self) -> bool;
    fn set_on(&self, on: bool);
    /// Whether `TIME` is a free time rather than a division of the tempo.
    fn free(&self) -> bool;
    fn set_free(&self, free: bool);
    fn ping(&self) -> bool;
    fn set_ping(&self, ping: bool);
}

/// An EQ's controls, likewise: three gains as knob positions (`0.5` is 0 dB) and an `ON`.
trait EqParams {
    fn get(&self, band: EqBand) -> f32;
    fn set(&self, band: EqBand, value: f32);
    fn on(&self) -> bool;
    fn set_on(&self, on: bool);
}

/// The two implementations, from one body: a strip and the rack carry the same fields on purpose, so the band paints either
/// without a second painter and neither can be wired to the other's atomic.
macro_rules! effect_params {
    ($carrier:ty) => {
        impl DelayParams for $carrier {
            fn get(&self, knob: DelayKnob) -> f32 {
                match knob {
                    DelayKnob::Time => self.delay_time.get(),
                    DelayKnob::Feedback => self.delay_feedback.get(),
                    DelayKnob::Tone => self.delay_tone.get(),
                }
            }
            fn set(&self, knob: DelayKnob, value: f32) {
                let cell = match knob {
                    DelayKnob::Time => &self.delay_time,
                    DelayKnob::Feedback => &self.delay_feedback,
                    DelayKnob::Tone => &self.delay_tone,
                };
                cell.set(value);
            }
            fn on(&self) -> bool {
                self.delay_on.load(Ordering::Relaxed)
            }
            fn set_on(&self, on: bool) {
                self.delay_on.store(on, Ordering::Relaxed);
            }
            fn free(&self) -> bool {
                self.delay_free.load(Ordering::Relaxed)
            }
            fn set_free(&self, free: bool) {
                self.delay_free.store(free, Ordering::Relaxed);
            }
            fn ping(&self) -> bool {
                self.delay_pingpong.load(Ordering::Relaxed)
            }
            fn set_ping(&self, ping: bool) {
                self.delay_pingpong.store(ping, Ordering::Relaxed);
            }
        }

        impl EqParams for $carrier {
            fn get(&self, band: EqBand) -> f32 {
                match band {
                    EqBand::Low => self.eq_low.get(),
                    EqBand::Mid => self.eq_mid.get(),
                    EqBand::High => self.eq_high.get(),
                }
            }
            fn set(&self, band: EqBand, value: f32) {
                let cell = match band {
                    EqBand::Low => &self.eq_low,
                    EqBand::Mid => &self.eq_mid,
                    EqBand::High => &self.eq_high,
                };
                cell.set(value);
            }
            fn on(&self) -> bool {
                self.eq_on.load(Ordering::Relaxed)
            }
            fn set_on(&self, on: bool) {
                self.eq_on.store(on, Ordering::Relaxed);
            }
        }
    };
}

effect_params!(SharedState);
effect_params!(crate::device::GlobalMix);

/// A delay or EQ row with nothing behind it: the panel's first frame, before `main` has filled the rack's mirror. The columns
/// keep their shape for that frame instead of flickering a hole in the middle of the band.
struct NoEffect;

impl DelayParams for NoEffect {
    fn get(&self, _knob: DelayKnob) -> f32 {
        0.0
    }
    fn set(&self, _knob: DelayKnob, _value: f32) {}
    fn on(&self) -> bool {
        false
    }
    fn set_on(&self, _on: bool) {}
    fn free(&self) -> bool {
        false
    }
    fn set_free(&self, _free: bool) {}
    fn ping(&self) -> bool {
        false
    }
    fn set_ping(&self, _ping: bool) {}
}

impl EqParams for NoEffect {
    /// A flat EQ, which is what an absent one is: the knobs sit at the centre, where a band is a bypass.
    fn get(&self, _band: EqBand) -> f32 {
        0.5
    }
    fn set(&self, _band: EqBand, _value: f32) {}
    fn on(&self) -> bool {
        false
    }
    fn set_on(&self, _on: bool) {}
}

/// One delay knob. `TIME` is a **switch** while synced — every value it is given lands on a detent — and a dial in `FREE`,
/// which is the same knob with two characters rather than two controls.
struct DelayCell<'a> {
    params: &'a dyn DelayParams,
    knob: DelayKnob,
    /// The divisions this console's lines can hold, which is fewer in eco.
    catalogue: &'a [acid_core::delay::Division],
}

impl KnobSource for DelayCell<'_> {
    fn get(&self) -> f32 {
        self.params.get(self.knob)
    }
    fn set(&self, value: f32) {
        self.params.set(self.knob, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
    /// While synced, `TIME` rests on a division: the knob is a switch in that mode and a dial in `FREE`.
    fn snap(&self, value: f32) -> f32 {
        match self.knob {
            DelayKnob::Time if !self.params.free() => acid_core::delay::position_of(
                acid_core::delay::nearest(value, self.catalogue),
                self.catalogue,
            ),
            DelayKnob::Time | DelayKnob::Feedback | DelayKnob::Tone => value,
        }
    }
}

/// One EQ gain: a knob whose centre is 0 dB and whose ends are ±15.
struct EqCell<'a> {
    params: &'a dyn EqParams,
    band: EqBand,
}

impl KnobSource for EqCell<'_> {
    fn get(&self) -> f32 {
        self.params.get(self.band)
    }
    fn set(&self, value: f32) {
        self.params.set(self.band, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
}

/// A key that shows whether something is on and says whether it was pressed. The caption is the caller's, because `FREE`,
/// `PING` and `ON` read differently on the face.
#[allow(clippy::too_many_arguments)]
fn bool_key(
    ui: &mut egui::Ui,
    state: &PanelState,
    rect: Rect,
    id: egui::Id,
    caption: &str,
    lit: bool,
    control: tips::Control,
    scale: f32,
    palette: Palette,
) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    paint_key(ui.painter(), rect, caption, lit, scale, palette);
    tips::hover(&response, state.help(), control);
    response.clicked()
}

/// One row of the delay column: `TIME`, `FDBK`, `TONE`, then `FREE`/`SYNC`, `PING` and `ON`.
#[allow(clippy::too_many_arguments)]
fn draw_delay_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn DelayParams,
    row: Row,
    scale: f32,
    palette: Palette,
) {
    // The detents are the divisions this console's lines can actually play: eco's shorter line offers fewer, so the knob
    // cannot promise one it cannot give. `state.eco` is the same switch that sized them.
    let line_seconds = if state.eco {
        super::super::audio::mixer::ECO_DELAY_SECONDS
    } else {
        super::super::audio::mixer::DELAY_SECONDS
    };
    let catalogue = acid_core::delay::affordable(line_seconds);
    let control = row.tip(Effect::Delay);
    for (index, knob) in DelayKnob::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
            egui::Id::unique(("mix-delay-knob", index, row == Row::Global)),
            knob.label(),
            &mut DelayCell {
                params,
                knob,
                catalogue,
            },
            control,
            scale,
            palette,
        );
    }
    let global = row == Row::Global;
    // `FREE` is the mode `TIME` is in, so the key prints the one it is on: lit and `FREE`, or plain and `SYNC`.
    let free = params.free();
    if bool_key(
        ui,
        state,
        rects.extras[0],
        egui::Id::unique(("mix-free", global)),
        if free { "FREE" } else { "SYNC" },
        free,
        tips::Control::MixDelayFree,
        scale,
        palette,
    ) {
        params.set_free(!free);
        state.dirty = true;
    }
    let ping = params.ping();
    if bool_key(
        ui,
        state,
        rects.extras[1],
        egui::Id::unique(("mix-ping", global)),
        "PING",
        ping,
        tips::Control::MixDelayPing,
        scale,
        palette,
    ) {
        params.set_ping(!ping);
        state.dirty = true;
    }
    let on = params.on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-delay-on", global)),
        if on { "ON" } else { "OFF" },
        on,
        control,
        scale,
        palette,
    ) {
        params.set_on(!on);
        state.dirty = true;
    }
}

/// One row of the EQ column: `LOW`, `MID`, `HIGH` and `ON`. Each gain is centred at 0 dB.
fn draw_eq_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn EqParams,
    row: Row,
    scale: f32,
    palette: Palette,
) {
    let control = row.tip(Effect::Eq);
    for (index, band) in EqBand::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
            egui::Id::unique(("mix-eq-knob", index, row == Row::Global)),
            band.label(),
            &mut EqCell { params, band },
            control,
            scale,
            palette,
        );
    }
    let on = params.on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-eq-on", row == Row::Global)),
        if on { "ON" } else { "OFF" },
        on,
        control,
        scale,
        palette,
    ) {
        params.set_on(!on);
        state.dirty = true;
    }
}

/// One row of a column: three knobs and an `ON` key, driving whichever effect `params` is. The heading was drawn with the
/// column's, so this is the controls alone.
#[allow(clippy::too_many_arguments)]
fn draw_verb_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn VerbParams,
    row: Row,
    scale: f32,
    palette: Palette,
) {
    let painter = ui.painter().clone();
    let on_rect = rects.on;
    let control = row.tip(Effect::Verb);
    for (index, knob) in VerbKnob::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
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
    // The four sends, one narrow cell each: `VERB` and `GLB` are the two reverbs, `DLY` and `GDL` the two delays. Both delay
    // sends are always post-fader and post-mute, so the `PRE`/`POST` pair below governs the track reverb alone — a dub echo
    // follows the fader, and a muted strip throws nothing.
    let mut send_knob =
        |caption: &str, id: &'static str, send: Send, control: tips::Control, rect: Rect| {
            knob_cell(
                ui,
                state,
                rect,
                egui::Id::unique((id, index)),
                caption,
                &mut SendCell { shared, send },
                control,
                scale,
                palette,
            );
        };
    // The ids are the ones these knobs have always had, so a drag in progress survives the row splitting in two.
    send_knob(
        "VERB",
        "mix-verb",
        Send::Track,
        tips::Control::MixVerbSend,
        rects.verb,
    );
    send_knob(
        "GLB",
        "mix-global",
        Send::Global,
        tips::Control::MixGlobalSend,
        rects.verb_global,
    );
    send_knob(
        "DLY",
        "mix-delay",
        Send::Delay,
        tips::Control::MixSendDelay,
        rects.delay,
    );
    send_knob(
        "GDL",
        "mix-gdelay",
        Send::DelayGlobal,
        tips::Control::MixSendDelayGlobal,
        rects.delay_global,
    );
    // `PRE` and `POST` are one switch drawn twice: clicking either writes `sends_pre`, and the pair lights the one this
    // strip's sends are taken at. One pair for all four sends, because the strip has room for one pair of keys — the
    // wishlist's "a pre/post switch per send" is the round that gives each send its own.
    let pre = shared.sends_pre.load(Ordering::Relaxed);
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
        shared.sends_pre.store(set_pre, Ordering::Relaxed);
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
    /// Where the knob comes to rest when the hand lets go. A **switch** — the synced `TIME` — lands on a detent here; a dial
    /// returns the value unchanged, which is what the default does.
    ///
    /// Snapping on release and not mid-drag is the whole point: a frame-by-frame snap pulls the position back onto the detent it
    /// started from, so a slow turn could never cross a midpoint. `row_knobs` learned this on the waveform knob.
    fn snap(&self, value: f32) -> f32 {
        value
    }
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

/// Which of a strip's four sends a knob is: its own reverb, the rack's reverb, its own delay, the rack's delay.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Send {
    Track,
    Global,
    Delay,
    DelayGlobal,
}

impl Send {
    fn atomic(self, shared: &SharedState) -> &crate::state::AtomicF32 {
        match self {
            Send::Track => &shared.verb_send,
            Send::Global => &shared.global_send,
            Send::Delay => &shared.delay_send,
            Send::DelayGlobal => &shared.global_delay_send,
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
    // The hand has let go: a switch lands on its detent here, and a dial is unchanged. Never mid-drag — see `KnobSource::snap`.
    if response.drag_stopped() {
        let rest = source.snap(value);
        if rest != value {
            source.set(rest);
            state.dirty = true;
        }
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
