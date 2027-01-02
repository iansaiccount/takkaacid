//! The `MIX` face: `MAX_DEVICES` channel strips and a master, and the effects band under them.
//!
//! The strips are the same devices the knob row shows, seen from the bus end: each one is a fader (the machine's own `VOLUME`),
//! a pan, four sends, `PRE`/`POST`, a mute and a meter. The master column holds the output meter and the master fader — it
//! belongs to the rack, not to a device. The band under them is three columns, `REVERB` | `DELAY` | `EQ`, each with the selected
//! strip's row over the rack's.
//!
//! Everything here is `Rect` arithmetic plus interact calls, so a test can drive a fader with real egui frames and assert on the
//! atomics the audio thread reads. The geometry is published (`strip_rects`, `band_rects`) so the painter and the tests cannot
//! disagree about where a control is.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use eframe::egui::Painter;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::automation::{AutomationTarget, EqBand};
use crate::effects::{EffectKind, Routing};
use crate::state::SharedState;
use acid_core::mutator::{Destination, Waveform};
use acid_core::vocoder::ModSource;

use super::layout::{self, MixerAreas};
use super::theme::{self, Palette};
use super::tips;
use super::{EffectPageKey, PanelState, SlotTarget, boxed, face, learn, locks, panel, text};

/// The compact strip's design rows, in its 322 px height and relative to its own width.
const STRIP_INSET: f32 = 4.0;
const FADER_TOP: f32 = 26.0;
const FADER_BOTTOM: f32 = 182.0;
const FADER_WIDTH: f32 = 20.0;
/// The meter sits just right of the fader on the same row.
const METER_LEFT: f32 = STRIP_INSET + 22.0;
const METER_WIDTH: f32 = 10.0;

/// The fader and meter rects a channel strip and the master share: one design row (26..182) and the same insets.
fn column_fader_meter(column: Rect, unit: f32) -> (Rect, Rect) {
    let row = |left: f32, right: f32| {
        Rect::from_min_max(
            Pos2::new(column.left() + left * unit, column.top() + FADER_TOP * unit),
            Pos2::new(
                column.left() + right * unit,
                column.top() + FADER_BOTTOM * unit,
            ),
        )
    };
    (
        row(STRIP_INSET, STRIP_INSET + FADER_WIDTH),
        row(METER_LEFT, METER_LEFT + METER_WIDTH),
    )
}

/// One strip's furniture. Every rect is inside the strip it belongs to, so the painter and a click cannot disagree.
pub struct StripRects {
    pub strip: Rect,
    /// The fader's track: the whole travel, so a drag up is louder and a drag down is quieter.
    pub fader: Rect,
    /// The meter's column, beside the fader and on the same row.
    pub meter: Rect,
    /// The `PAN` knob's cell, beside the fader on the strip's right.
    pub pan: Rect,
    /// The four sends, two rows of two: this strip's own reverb and the rack's reverb, over its own delay and the rack's.
    pub verb: Rect,
    pub verb_global: Rect,
    pub delay: Rect,
    pub delay_global: Rect,
    /// The `PRE` key: every send taps before the fader and after the mute.
    pub pre: Rect,
    /// The `POST` key: every send taps after both.
    pub post: Rect,
    /// The `SOLO` key.
    pub solo: Rect,
    /// The `MUTE` key.
    pub mute: Rect,
    /// The keyboard-lock key beneath `SOLO`.
    pub key_lock: Rect,
    /// The automation-lock key beneath `MUTE`.
    pub auto_lock: Rect,
    /// The name the strip prints.
    pub name: Rect,
}

/// Each strip's furniture, left to right, one per device in the rack.
///
/// The master is not in this list: it is `layout::master_cell`, at the wall, and it has no pan, sends or mute of its own.
///
/// The column reads top to bottom as the signal does: name, fader and meter with `PAN` beside them, then the four sends as two
/// rows of two (`TRK1`/`GLB1` over `TRK2`/`GLB2`), the tap they are taken at, `SOLO`/`MUTE`, and the two lock keys at the foot.
pub fn strip_rects(area: Rect, count: usize) -> Vec<StripRects> {
    layout::mixer_strip_cells(area, count)
        .into_iter()
        .map(|strip| {
            let unit = strip.height() / layout::MIXER_STRIP_HEIGHT;
            // One measurement, in design pixels, turned into this strip's own: every row below is a pair of those numbers, so
            // the column cannot drift out of its 322 px as one rect is nudged.
            let row = |top: f32, bottom: f32, left: f32, right: f32| {
                Rect::from_min_max(
                    Pos2::new(strip.left() + left * unit, strip.top() + top * unit),
                    Pos2::new(strip.left() + right * unit, strip.top() + bottom * unit),
                )
            };
            let left = STRIP_INSET;
            let right = strip.width() / unit - STRIP_INSET;
            let name = row(4.0, 20.0, left, right);
            let (fader, meter) = column_fader_meter(strip, unit);
            // PAN sits beside the fader in the strip's right 42 px, clear of the meter.
            let pan = row(24.0, 84.0, right - 42.0, right);
            // Two equal cells per row, four design pixels apart, shared by the sends and every key row.
            let gap = 4.0;
            let cell = (right - left - gap) / 2.0;
            let half = |top: f32, bottom: f32, index: usize| {
                let cell_left = left + index as f32 * (cell + gap);
                row(top, bottom, cell_left, cell_left + cell)
            };
            let verb = half(188.0, 227.0, 0);
            let verb_global = half(188.0, 227.0, 1);
            let delay = half(227.0, 266.0, 0);
            let delay_global = half(227.0, 266.0, 1);
            let pre = half(270.0, 284.0, 0);
            let post = half(270.0, 284.0, 1);
            let solo = half(288.0, 302.0, 0);
            let mute = half(288.0, 302.0, 1);
            // The lock row's bottom edge keeps the same `SPARE_BOTTOM_INSET` as an effects box's spare keys.
            let lock_bottom = layout::MIXER_STRIP_HEIGHT - boxed::SPARE_BOTTOM_INSET;
            let key_lock = half(lock_bottom - 12.0, lock_bottom, 0);
            let auto_lock = half(lock_bottom - 12.0, lock_bottom, 1);
            StripRects {
                strip,
                fader,
                meter,
                pan,
                verb,
                verb_global,
                delay,
                delay_global,
                pre,
                post,
                solo,
                mute,
                key_lock,
                auto_lock,
                name,
            }
        })
        .collect()
}

/// The master fader's rect: the same 26..182 row and 4 px inset as a channel strip's fader.
pub fn master_fader_rect(master: Rect, scale: f32) -> Rect {
    column_fader_meter(master, scale).0
}

/// The master meter's rect: the same row and insets as a channel strip's meter, beside the master fader.
pub fn master_meter_rect(master: Rect, scale: f32) -> Rect {
    column_fader_meter(master, scale).1
}

/// What a column of the band shows: one of a strip's two effect slots, or the fixed EQ.
///
/// **One list of the band's columns.** The geometry walks it, the headings are read from it, and the panel's tests count it — so
/// a fourth column is an entry here and a rect, not a new set of rects beside the old ones. A slot's *kind* is not here: it is
/// state, and it decides the words and the controls, not where they sit.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Column {
    /// A slot of the strip's two, by index. `slots[0]` is the left column and `slots[1]` the middle one.
    Slot(usize),
    /// The strip's EQ, which is not a slot: it is always there, always the same three bands.
    Eq,
}

impl Column {
    /// Every column, in the order the band shows them.
    pub const ALL: [Column; 3] = [Column::Slot(0), Column::Slot(1), Column::Eq];

    /// Where this column sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|column| *column == self)
            .expect("every column is in ALL")
    }

    /// Which of the strip's slots this column draws, and `None` for the EQ — the one question the drawing loop asks.
    pub fn slot(self) -> Option<usize> {
        match self {
            Column::Slot(index) => Some(index),
            Column::Eq => None,
        }
    }
}

/// One column of the band, for one row: the heading that names it, the three knob cells it draws (one page of a kind's
/// nine, or fewer), its `ON` key, the routing toggle beneath `ON` where a track effect can choose `SEND`/`INSERT`, and three spare
/// keys — the delay's `FREE` and `PING`, the compressor's `FAST`, `SC` and `1/2`, which live under the heading so the three
/// knobs keep their width.
pub struct ColumnRects {
    /// The whole row of the column, for the line round it: a block is the column's width by its row's height.
    pub cell: Rect,
    pub heading: Rect,
    pub knobs: [Rect; 3],
    pub on: Rect,
    /// The `SEND`/`INSERT` toggle under `ON` on a slot column's track row. The geometry reserves it on every track slot row so
    /// `ON` can sit up and smaller there; only a kind that can choose both draws and hit-tests it.
    pub routing: Option<Rect>,
    pub extras: [Rect; 3],
}

/// The band's furniture: `columns[effect][row]`, row 0 the selected track's and row 1 the rack's.
pub struct BandRects {
    /// One entry per column, in `Column::ALL` order: the length is the catalogue's, so a fourth column is an entry there and a
    /// rect here rather than a line to remember.
    pub columns: [[ColumnRects; 2]; Column::ALL.len()],
}

/// The band's three columns, each with the track's row over the global's.
///
/// One function for all six rows: a column is a heading, three knob cells, three spare keys under the heading and an `ON` key at
/// its wall. Which column a rect belongs to is the only thing that varies, so a change to the shape of the band is one edit.
pub fn band_rects(area: Rect) -> BandRects {
    let unit = area.height() / layout::MIXER_BAND_HEIGHT;
    // **Flush with the strips above.** The first cell's left edge is the strip area's left edge and the last cell's right edge is the
    // master's right edge, so the band and the console share one rectangle instead of the band sitting inset inside another one.
    let width = boxed::column_width(area.width());
    // Eight design pixels of air above, between and below the two rows: 8 + 56 + 8 + 56 + 8 = 136, so the rows fill the band's height
    // evenly rather than leaving 14 above and 2 below.
    let air = 8.0 * unit;
    let height = (area.height() - 2.0 * air - air) / 2.0;
    let row = |column: usize, top: f32, split: bool| {
        let left = area.left() + column as f32 * (width + theme::GAP);
        let top = area.top() + top * unit;
        let cell = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + width, top + height));
        let laid_out = boxed::rects(cell);
        ColumnRects {
            cell: laid_out.cell,
            heading: laid_out.heading,
            knobs: laid_out.knobs,
            on: if split {
                laid_out.keys[0]
            } else {
                laid_out.key
            },
            routing: split.then_some(laid_out.keys[1]),
            extras: laid_out.extras,
        }
    };
    BandRects {
        columns: std::array::from_fn(|index| {
            let split = Column::ALL[index].slot().is_some();
            // `row`'s `top` is a design offset into the band: 8, then 8 + the row's height + the air between them.
            [
                row(index, air / unit, split),
                row(index, air / unit + height / unit + air / unit, false),
            ]
        }),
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
    // The lines round the blocks, last so nothing a block draws covers its neighbour's edge. The strips are one well painted in one
    // fill, so without these the four channels read as one field and the eight band cells as three. A strip the rack does not have yet
    // is drawn as its own box too: the console is `MAX_DEVICES` channels wide whether or not they are filled, and an empty box says where the
    // next machine goes.
    let painter = ui.painter();
    for cell in layout::mixer_strip_cells(areas.strips, crate::device::MAX_DEVICES) {
        block_outline(painter, cell, scale, palette);
    }
    block_outline(painter, layout::master_cell(areas.strips), scale, palette);
}

/// The thin line round a block of the console — a strip, the master, or a cell of the band.
///
/// `silkscreen` at 0.7 is the amber the mockup was chosen with: warm enough to read on the black face, dim enough that a lit key still
/// wins the eye, and the same line in the amber scheme because it is that palette's own ink. At 0.65x the width is floored at **one
/// device pixel**, or the line shimmers between frames and vanishes at some sizes.
fn block_outline(painter: &Painter, rect: Rect, scale: f32, palette: Palette) {
    boxed::outline(painter, rect, scale, &palette);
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
    let track_number = state
        .strip
        .cells
        .get(selected)
        .map(|cell| cell.number)
        .unwrap_or_else(|| state.performance.focus_device());
    let learning = learn::active(state.learn);
    let name = state
        .strip
        .cells
        .get(selected)
        .map(|cell| cell.name.clone())
        .unwrap_or_default();
    // The strip the band names is the strip whose effects the knobs shape, and it is the rack's mirror, not a copy: clicking a
    // strip above moves both. Cloned out of the panel before anything is drawn, so the rows can take `&mut PanelState` while
    // reading the strip.
    let strip = state.states.get(selected).cloned();
    // A band with no strip behind it is a band with no effects to shape: `main` fills the mirror before the first draw, and the
    // one frame that arrives without it shows the well rather than a row of dead knobs.
    let Some(track) = strip else {
        return;
    };
    let rack = Arc::clone(&state.global);
    for column in Column::ALL {
        let rects = &rects.columns[column.index()];
        match column.slot() {
            Some(slot) => {
                let track_slot = &track.slots[slot];
                let rack_slot = &rack.slots[slot];
                let track_kind = track_slot.kind();
                let rack_kind = rack_slot.kind();
                // The track row names its strip, and says when the slot it heads sits in the channel. Only a slot column asks:
                // the EQ's heading is handed the plain name and is not routed, so it never prints a marker.
                let track_named = if track_kind.is_midi() {
                    name.clone()
                } else {
                    headed_name(&name, track_slot.play_routing())
                };
                draw_row_heading(
                    ui,
                    Row::Track,
                    track_kind.label(),
                    &rects[0],
                    &track_named,
                    scale,
                    palette,
                );
                draw_row_heading(
                    ui,
                    Row::Global,
                    rack_kind.label(),
                    &rects[1],
                    "",
                    scale,
                    palette,
                );
                // The two headings are doors, and they are registered before the rows' own keys: a spare key sits under the
                // heading, and a later widget wins the hit-test, so the key takes a click meant for it and the heading takes
                // the rest. Registered after the keys, a heading would swallow `FREE` and `PING`.
                heading_door(ui, state, Row::Track, column, track_kind, rects[0].heading);
                heading_door(ui, state, Row::Global, column, rack_kind, rects[1].heading);
                draw_slot_row(
                    ui,
                    state,
                    slot,
                    &rects[0],
                    track_slot,
                    Row::Track,
                    effect_scope(Column::Slot(slot), Row::Track, track_number),
                    track_number,
                    scale,
                    palette,
                );
                draw_slot_row(
                    ui,
                    state,
                    slot,
                    &rects[1],
                    rack_slot,
                    Row::Global,
                    effect_scope(Column::Slot(slot), Row::Global, track_number),
                    track_number,
                    scale,
                    palette,
                );
            }
            None => {
                draw_row_heading(ui, Row::Track, "EQ", &rects[0], &name, scale, palette);
                draw_row_heading(ui, Row::Global, "EQ", &rects[1], "", scale, palette);
                draw_eq_row(
                    ui,
                    state,
                    &rects[0],
                    &*track,
                    Row::Track,
                    effect_scope(Column::Eq, Row::Track, track_number),
                    scale,
                    palette,
                );
                draw_eq_row(
                    ui,
                    state,
                    &rects[1],
                    &*rack,
                    Row::Global,
                    effect_scope(Column::Eq, Row::Global, track_number),
                    scale,
                    palette,
                );
            }
        }
    }
    // Clicking inside a band cell focuses that row, so the hardware's effect controls follow the control the hand touched.
    if ui.input(|input| input.pointer.any_pressed())
        && let Some(pos) = ui.input(|input| input.pointer.interact_pos())
    {
        for column in Column::ALL {
            for (row_index, row) in [Row::Track, Row::Global].into_iter().enumerate() {
                if rects.columns[column.index()][row_index].cell.contains(pos) {
                    state.performance.set_effect_focus(row_focus(row, column));
                }
            }
        }
    }
    // The line round each of the band's six cells, last for the reason the strips' are last: a block may not cover its neighbour's edge.
    // The focused row wears a ring, so the hardware's effect controls have a visible target.
    let focused = state.performance.effect_focus();
    for column in Column::ALL {
        for (row_index, row) in [Row::Track, Row::Global].into_iter().enumerate() {
            if row_focus(row, column).index() == focused.index() {
                let cell = rects.columns[column.index()][row_index].cell;
                ui.painter().rect_stroke(
                    cell.shrink(1.5 * scale),
                    theme::LIST_CORNER * scale,
                    Stroke::new(2.0 * scale, palette.led_accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
    // Every effect-band control is pickable while a learn session is active, with its explicit track/global scope; picking
    // one focuses the band row as well, so the hardware's focused template controls point at what was taught.
    if learning {
        let performance = Arc::clone(&state.performance);
        let pick = |ui: &mut egui::Ui,
                    state: &mut PanelState,
                    id: String,
                    rect: Rect,
                    target: crate::midi::performance::PerformanceTarget,
                    focus: crate::midi::performance::EffectFocus| {
            let response = ui.interact(rect, egui::Id::unique(id), Sense::click());
            if response.clicked() {
                state.performance.set_effect_focus(focus);
                learn::pick(state, &performance, target);
            }
        };
        for column in Column::ALL {
            let column_rects = &rects.columns[column.index()];
            for (row_index, row) in [Row::Track, Row::Global].into_iter().enumerate() {
                let focus = row_focus(row, column);
                let cell = &column_rects[row_index];
                let scope = effect_scope(column, row, track_number);
                // The visible three cells are one page of a slot's nine knobs: a learn pick on a page-2 cell must teach the
                // slot knob it shows, not the cell's own position. The vocoder's row rebinds both the cells and the pad: its
                // five dials are `MIX`/`SHIFT`/`RELEASE`/`RES`/`ATTACK` (knobs 1–5) across two pages, and its `SOURCE` key in
                // `extras[0]` is knob 0. The robot's one-page row shows `MIX`/`SHIFT` (knobs 1–2) in cells 0–1 and its
                // `SOURCE` key in `extras[0]` is knob 0; its `MOD` door is not a learn target.
                let kind = column.slot().map(|slot| match row {
                    Row::Track => track.slots[slot].kind(),
                    Row::Global => rack.slots[slot].kind(),
                });
                let base = match (column.slot(), kind) {
                    (Some(slot), Some(kind)) => {
                        (state.effect_page(slot_page_key(row, slot, track_number), kind) - 1) * 3
                    }
                    _ => 0,
                };
                for i in 0..3usize {
                    // A blank cell on the visible page (the compressor's and the vocoder's page 2 has one) is not a control:
                    // a learn pick there would teach a knob the face does not show.
                    let index = match kind {
                        Some(EffectKind::Vocoder) => VocoderKnob::ALL
                            .into_iter()
                            .filter(|knob| knob.is_dial())
                            .nth(base + i)
                            .map(VocoderKnob::index),
                        Some(EffectKind::Robot) => {
                            ROBOT_DIALS.get(base + i).map(|(knob, _)| knob.index())
                        }
                        Some(kind) => {
                            let caption = kind.knobs()[base + i];
                            (!caption.is_empty()).then_some(base + i)
                        }
                        None => Some(base + i),
                    };
                    let Some(index) = index else {
                        continue;
                    };
                    let target = crate::midi::performance::PerformanceTarget::EffectKnob {
                        scope,
                        index: index as u8,
                    };
                    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                        panel::learn_highlight(
                            ui.painter(),
                            cell.knobs[i],
                            scale,
                            &palette,
                            outline,
                        );
                    }
                    pick(
                        ui,
                        state,
                        format!("learn-mix-knob-{}-{row_index}-{i}", column.index()),
                        cell.knobs[i],
                        target,
                        focus,
                    );
                }
                match column {
                    Column::Eq => {}
                    Column::Slot(_) => {
                        for index in 0..2usize {
                            let Some(target) =
                                kind.and_then(|kind| extras_learn_target(kind, index, scope))
                            else {
                                continue;
                            };
                            if let Some(outline) =
                                learn::outline(state.learn, &state.performance, target)
                            {
                                panel::learn_highlight(
                                    ui.painter(),
                                    cell.extras[index],
                                    scale,
                                    &palette,
                                    outline,
                                );
                            }
                            pick(
                                ui,
                                state,
                                format!("learn-mix-switch-{}-{row_index}-{index}", column.index()),
                                cell.extras[index],
                                target,
                                focus,
                            );
                        }
                    }
                }
                let target = crate::midi::performance::PerformanceTarget::EffectOn { scope };
                if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                    panel::learn_highlight(ui.painter(), cell.on, scale, &palette, outline);
                }
                pick(
                    ui,
                    state,
                    format!("learn-mix-on-{}-{row_index}", column.index()),
                    cell.on,
                    target,
                    focus,
                );
            }
        }
    }
    for column in Column::ALL {
        for row in &rects.columns[column.index()] {
            block_outline(ui.painter(), row.cell, scale, palette);
        }
    }
}

/// One row of a slot's column, drawn as whatever kind the slot holds.
///
/// The kind decides the painter and the words; the *rects* do not move, because a slot always offers three knob cells on a
/// page, three spare keys and an `ON`. A two-page kind shows three cells plus a `1/2` page key and rebinds the cells to the
/// other three on a click. A kind that lands in a later round adds its arm here — and the match is written out in full, so it
/// cannot be forgotten.
#[allow(clippy::too_many_arguments)]
fn draw_slot_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    slot: usize,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    track_number: usize,
    scale: f32,
    palette: Palette,
) {
    // The tip is the section's, and the section is the column's: read here rather than in each painter, so a row cannot
    // explain itself as another column's.
    let control = row.tip(Column::Slot(slot));
    let params = SlotRow(effect);
    let key = slot_page_key(row, slot, track_number);
    let page = state.effect_page(key, effect.kind());
    match effect.kind() {
        crate::effects::EffectKind::Reverb => {
            draw_verb_row(
                ui, state, rects, &params, control, slot, row, scope, scale, palette,
            );
        }
        crate::effects::EffectKind::Delay => {
            draw_delay_row(
                ui, state, rects, &params, control, slot, row, scope, scale, palette,
            );
        }
        // Every kind that is three knobs and an `ON` — no mode, no routing key — shares one painter: the catalogue gives
        // their words, and there is nothing else about them a row needs to know.
        crate::effects::EffectKind::Chorus
        | crate::effects::EffectKind::Drive
        | crate::effects::EffectKind::Phaser
        | crate::effects::EffectKind::Crush
        | crate::effects::EffectKind::Pump
        | crate::effects::EffectKind::Amp => {
            draw_plain_row(
                ui,
                state,
                rects,
                effect,
                effect.kind(),
                slot,
                row,
                scope,
                control,
                page,
                key,
                scale,
                palette,
            );
        }
        crate::effects::EffectKind::Compressor => {
            draw_compressor_row(
                ui, state, rects, effect, slot, row, scope, control, page, key, scale, palette,
            );
        }
        crate::effects::EffectKind::Vocoder => {
            draw_vocoder_row(
                ui, state, rects, effect, slot, row, scope, control, page, key, scale, palette,
            );
        }
        crate::effects::EffectKind::Robot => {
            draw_robot_row(
                ui, state, rects, effect, slot, row, scope, control, scale, palette,
            );
        }
        crate::effects::EffectKind::Mutator => {
            draw_mutator_row(
                ui, state, rects, effect, slot, row, scope, control, page, key, scale, palette,
            );
        }
        EffectKind::MidiDelay | EffectKind::Chord | EffectKind::Arpeggiator => {
            draw_midi_row(
                ui,
                state,
                rects,
                effect,
                effect.kind(),
                slot,
                row,
                scope,
                control,
                page,
                scale,
                palette,
            );
        }
    }
    // The routing toggle lives under `ON` on a track slot that can choose both. `PUMP` is always inserted and a MIDI kind
    // has no audio path, so neither gets one; the global row is always a send.
    if row == Row::Track
        && effect.kind().routable()
        && let Some(rect) = rects.routing
    {
        let routing = effect.routing();
        let (caption, lit, next) = match routing {
            Routing::Send => (Routing::Send.label(), false, Routing::Insert),
            Routing::Insert => (Routing::Insert.label(), true, Routing::Send),
        };
        let response = ui.interact(
            rect,
            egui::Id::unique(("mix-routing", slot)),
            Sense::click(),
        );
        paint_key(ui.painter(), rect, caption, lit, scale, palette);
        let detail = match next {
            Routing::Send => {
                "Click: back beside the channel, where the strip's dry is its own. The send knob becomes this slot's level again."
            }
            Routing::Insert => {
                "Click: into the channel, after the EQ and before the mute. The send knob becomes this slot's wet/dry mix and the fader rides it."
            }
        };
        tips::hover_with(
            &response,
            state.help(),
            tips::Control::Routing,
            Some(detail),
        );
        if response.clicked() && !learn::active(state.learn) {
            effect.set_routing(next);
            state.dirty = true;
        }
    }
}

/// One slot, as the row painters ask for it: every question either painter has, answered from the same five cells.
///
/// This is why the two effects keep their own painters: a reverb and a delay differ in which switch means what, and the row that
/// knows is the row that draws them. What they share is where the numbers live.
struct SlotRow<'a>(&'a crate::state::EffectSlot);

impl VerbParams for SlotRow<'_> {
    fn get(&self, knob: VerbKnob) -> f32 {
        self.0.knob(
            VerbKnob::ALL
                .iter()
                .position(|each| *each == knob)
                .expect("knob in ALL"),
        )
    }
    fn set(&self, knob: VerbKnob, value: f32) {
        self.0.set_knob(
            VerbKnob::ALL
                .iter()
                .position(|each| *each == knob)
                .expect("knob in ALL"),
            value,
        );
    }
    fn on(&self) -> bool {
        self.0.is_on()
    }
    fn set_on(&self, on: bool) {
        self.0.set_on(on);
    }
}

impl DelayParams for SlotRow<'_> {
    fn get(&self, knob: DelayKnob) -> f32 {
        self.0.knob(
            DelayKnob::ALL
                .iter()
                .position(|each| *each == knob)
                .expect("knob in ALL"),
        )
    }
    fn set(&self, knob: DelayKnob, value: f32) {
        self.0.set_knob(
            DelayKnob::ALL
                .iter()
                .position(|each| *each == knob)
                .expect("knob in ALL"),
            value,
        );
    }
    fn on(&self) -> bool {
        self.0.is_on()
    }
    fn set_on(&self, on: bool) {
        self.0.set_on(on);
    }
    fn free(&self) -> bool {
        self.0.switch(0)
    }
    fn set_free(&self, free: bool) {
        self.0.set_switch(0, free);
    }
    fn ping(&self) -> bool {
        self.0.switch(1)
    }
    fn set_ping(&self, ping: bool) {
        self.0.set_switch(1, ping);
    }
}

/// The track row's second line where a slot's mode belongs: the strip's name while the slot sends, and `ACID 1 (INSERT)` while it
/// sits in the channel.
///
/// Only a slot column asks. The `EQ` column is handed the same name and is not routed, so it prints the name alone and can never
/// wear a mode it does not have — which is why the marker is decided here rather than read back off the name. `text::fit` still
/// guards a name plus marker that overruns the heading.
fn headed_name(name: &str, routing: Routing) -> String {
    match routing {
        Routing::Send => name.to_string(),
        Routing::Insert => format!("{name} (INSERT)"),
    }
}

/// One row's heading: `TRACK DELAY`, `GLOBAL EQ`, and the selected strip's name under the track's.
fn draw_row_heading(
    ui: &mut egui::Ui,
    row: Row,
    title: &str,
    rects: &ColumnRects,
    named: &str,
    scale: f32,
    palette: Palette,
) {
    let painter = ui.painter().clone();
    boxed::heading(
        &painter,
        rects.heading,
        &format!("{} {title}", row.prefix()),
        named,
        scale,
        &palette,
    );
}

/// The heading is the door: a click on it opens the picker on that row's slot, and the hover help is the section's own with the
/// kind's sentence under it.
///
/// One control per row, not per knob: the section tip already explains the whole row, and the computed line is the one fact the
/// catalogue can answer and the tip cannot — what *this* kind is. Registered before the row's keys so the keys win the rects
/// under the heading (see the caller).
fn heading_door(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    row: Row,
    column: Column,
    kind: crate::effects::EffectKind,
    rect: Rect,
) {
    let response = ui.interact(
        rect,
        egui::Id::unique(("mix-heading", column.index(), row == Row::Global)),
        Sense::click(),
    );
    if let Some(slot) = column.slot() {
        // The heading explains the door, and the computed line says what is behind it: the kind the slot holds now, in the
        // catalogue's own words. The section's explanation stays on the knobs beside it, which are what it is about.
        let detail = format!("Now {}. {}", kind.label(), kind.says());
        tips::hover_with(
            &response,
            state.help(),
            tips::Control::MixSlotPicker,
            Some(&detail),
        );
        if response.clicked() && !learn::active(state.learn) {
            state.performance.set_effect_focus(row_focus(row, column));
            // One card at a time, and the same spelling every other opener uses.
            state.put_cards_away();
            state.effect_picker = Some(SlotTarget {
                slot,
                global: row == Row::Global,
            });
        }
    } else {
        tips::hover(&response, state.help(), row.tip(column));
        if response.clicked() && !learn::active(state.learn) {
            state.performance.set_effect_focus(row_focus(row, column));
        }
    }
}

/// Which effect focus a band row and column name.
fn row_focus(row: Row, column: Column) -> crate::midi::performance::EffectFocus {
    use crate::midi::performance::EffectFocus;
    match column {
        Column::Slot(slot) => EffectFocus::for_slot(row == Row::Global, slot),
        Column::Eq => EffectFocus::for_eq(row == Row::Global),
    }
}
fn effect_knob_target(
    scope: crate::midi::performance::EffectScope,
    index: usize,
) -> crate::midi::performance::PerformanceTarget {
    crate::midi::performance::PerformanceTarget::EffectKnob {
        scope,
        index: index as u8,
    }
}

fn effect_switch_target(
    scope: crate::midi::performance::EffectScope,
    index: usize,
) -> crate::midi::performance::PerformanceTarget {
    crate::midi::performance::PerformanceTarget::EffectSwitch {
        scope,
        index: index as u8,
    }
}

fn effect_on_target(
    scope: crate::midi::performance::EffectScope,
) -> crate::midi::performance::PerformanceTarget {
    crate::midi::performance::PerformanceTarget::EffectOn { scope }
}

/// The learn target for one of a slot row's spare keys (`extras[0]`/`extras[1]`), or `None` when that rect is a door or
/// blank rather than a control a controller can be taught to drive.
///
/// The vocoder and robot share the `SOURCE` key in `extras[0]`, which teaches their knob 0; the vocoder's `MOD` door keeps
/// the generic switch target while the robot's door is a door like `SC`, not a learn target. The match is written out so a
/// new kind must decide here.
fn extras_learn_target(
    kind: EffectKind,
    index: usize,
    scope: crate::midi::performance::EffectScope,
) -> Option<crate::midi::performance::PerformanceTarget> {
    match kind {
        EffectKind::Vocoder if index == 0 => {
            Some(effect_knob_target(scope, VocoderKnob::Source.index()))
        }
        EffectKind::Vocoder => Some(effect_switch_target(scope, index)),
        EffectKind::Robot if index == 0 => {
            Some(effect_knob_target(scope, VocoderKnob::Source.index()))
        }
        EffectKind::Robot => None,
        EffectKind::Mutator => match index {
            0 => Some(effect_switch_target(scope, 0)),
            _ => None,
        },
        EffectKind::Reverb
        | EffectKind::Delay
        | EffectKind::Chorus
        | EffectKind::Drive
        | EffectKind::Phaser
        | EffectKind::Crush
        | EffectKind::Pump
        | EffectKind::Amp
        | EffectKind::Compressor
        | EffectKind::MidiDelay
        | EffectKind::Chord
        | EffectKind::Arpeggiator => Some(effect_switch_target(scope, index)),
    }
}

/// The explicit scope an effect-band row and column teach. Track rows name the selected strip's device number; global
/// rows name the rack's slot/EQ.
fn effect_scope(
    column: Column,
    row: Row,
    track_number: usize,
) -> crate::midi::performance::EffectScope {
    use crate::midi::performance::{DeviceScope, EffectScope};
    let device = DeviceScope::Device(track_number);
    match (column, row) {
        (Column::Slot(slot), Row::Track) => EffectScope::TrackFx {
            device,
            slot: slot as u8,
        },
        (Column::Slot(slot), Row::Global) => EffectScope::GlobalFx { slot: slot as u8 },
        (Column::Eq, Row::Track) => EffectScope::TrackEq { device },
        (Column::Eq, Row::Global) => EffectScope::GlobalEq,
    }
}

/// The rack automation target a global slot row's knob drives, derived from the row, slot and knob index.
///
/// The track row and strip controls stay manual this round, so they pass `None`.
fn global_effect_knob(row: Row, slot: usize, knob: usize) -> Option<AutomationTarget> {
    match row {
        Row::Track => None,
        Row::Global => Some(AutomationTarget::RackEffectKnob {
            slot: slot as u8,
            knob: knob as u8,
        }),
    }
}

/// The rack automation target a global slot row's switch drives.
fn global_effect_switch(row: Row, slot: usize, which: usize) -> Option<AutomationTarget> {
    match row {
        Row::Track => None,
        Row::Global => Some(AutomationTarget::RackEffectSwitch {
            slot: slot as u8,
            which: which as u8,
        }),
    }
}

/// The rack automation target a global slot row's `ON` key drives.
fn global_effect_on(row: Row, slot: usize) -> Option<AutomationTarget> {
    match row {
        Row::Track => None,
        Row::Global => Some(AutomationTarget::RackEffectOn { slot: slot as u8 }),
    }
}

/// The rack automation target a global EQ band dial drives.
fn global_eq_band(row: Row, band: EqBand) -> Option<AutomationTarget> {
    match row {
        Row::Track => None,
        Row::Global => Some(AutomationTarget::RackEqBand { band }),
    }
}

/// The rack automation target the global EQ's `ON` key drives.
fn global_eq_on(row: Row) -> Option<AutomationTarget> {
    match row {
        Row::Track => None,
        Row::Global => Some(AutomationTarget::RackEqOn),
    }
}

/// The page key for a slot column's row: the selected strip's slot, named by its device number so two machines' slots cannot
/// share a page, or the rack's slot.
fn slot_page_key(row: Row, slot: usize, track_number: usize) -> EffectPageKey {
    match row {
        Row::Global => EffectPageKey::Global { slot },
        Row::Track => EffectPageKey::Track {
            device: track_number,
            slot,
        },
    }
}

/// The page key a multi-page kind shows in one spare rect: a two-page kind shows `1/2` and flips, a three-page kind shows
/// `1/3`, `2/3` and `3/3` and wraps. A click moves the slot column to the next page. The page is view state, not a control to
/// teach — it is never learnable, and it never marks the session dirty.
#[allow(clippy::too_many_arguments)]
fn page_key(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rect: Rect,
    id: egui::Id,
    page: usize,
    kind: EffectKind,
    key: EffectPageKey,
    scale: f32,
    palette: Palette,
) {
    let pages = kind.pages().max(1);
    let caption = if pages == 2 {
        "1/2".to_string()
    } else {
        format!("{page}/{pages}")
    };
    let response = ui.interact(rect, id, Sense::click());
    paint_key(ui.painter(), rect, &caption, page > 1, scale, palette);
    tips::hover(&response, state.help(), tips::Control::MixEffectPage);
    if response.clicked() && !learn::active(state.learn) {
        let next = if page >= pages { 1 } else { page + 1 };
        state.set_effect_page(key, kind, next);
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
    ///
    /// Four sections and no more: the strip's two slots are one section (a slot's *words* move with its kind, its explanation
    /// does not), the rack's two are one, and the two EQs are one each.
    fn tip(self, column: Column) -> tips::Control {
        match column {
            Column::Slot(_) => match self {
                Row::Track => tips::Control::MixTrackSlots,
                Row::Global => tips::Control::MixGlobalSlots,
            },
            Column::Eq => match self {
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

/// One delay knob. `TIME` is a **switch** while synced — every value it is given lands on a detent — and a dial in `FREE`,
/// which is the same knob with two characters rather than two controls.
struct DelayCell<'a> {
    params: &'a dyn DelayParams,
    knob: DelayKnob,
    /// The divisions this console's lines can hold, which is fewer in eco.
    catalogue: &'a [acid_core::delay::Division],
}

/// One position of a slot, by index: a switchless kind has no knob names of its own to translate, because the catalogue's
/// captions are already in slot order.
struct SlotCell<'a> {
    slot: &'a crate::state::EffectSlot,
    index: usize,
}

impl KnobSource for SlotCell<'_> {
    fn get(&self) -> f32 {
        self.slot.knob(self.index)
    }
    fn set(&self, value: f32) {
        self.slot.set_knob(self.index, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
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
    fn value_text(&self, value: f32) -> String {
        format!("{:+.1} dB", acid_core::eq::gain_db(value))
    }
}

/// A key that shows whether something is on and says whether it was pressed. The captions are the caller's, because
/// `FREE`, `PING` and `ON` read differently on the face.
///
/// An automated key shows the lane's driven state and refuses clicks unless a capturing recording pass takes over; then a
/// click writes the manual base so the recorder captures the move.
#[allow(clippy::too_many_arguments)]
fn bool_key(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rect: Rect,
    id: egui::Id,
    off_caption: &str,
    on_caption: &str,
    base: bool,
    control: tips::Control,
    target: crate::midi::performance::PerformanceTarget,
    auto_target: Option<AutomationTarget>,
    scale: f32,
    palette: Palette,
) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    let learning = learn::active(state.learn);
    let base_value = if base { 1.0 } else { 0.0 };
    let hand = match auto_target {
        Some(target) => face::hand_begin(state, target, base_value, learning),
        None => face::AutoHand {
            value: base_value,
            automated: false,
            editable: !learning,
        },
    };
    let lit = hand.value >= 0.5;
    paint_key(
        ui.painter(),
        rect,
        if lit { on_caption } else { off_caption },
        lit,
        scale,
        palette,
    );
    if hand.automated {
        face::paint_automated_rect(ui.painter(), rect, scale, &palette);
    }
    learn::hover(&response, state, control, target);
    response.clicked() && hand.editable
}

/// One row of a slot whose kind is three knobs and an `ON` — `CHORUS`, the three characters after it and `PUMP` — and, in a
/// later round, a six-knob kind shown over two pages.
///
/// A three-knob kind leaves its spare rects under the heading unpainted and unhit-tested: a click there lands on the
/// heading's own door, which is where a player would expect it. A two-page kind puts a `1/2` page key in the first spare rect
/// and rebinds the three knob cells to the page's three. The captions come from the catalogue, so one painter draws every
/// switchless kind and a new one is a variant and a `match` arm rather than a copy of this function.
#[allow(clippy::too_many_arguments)]
fn draw_plain_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    kind: crate::effects::EffectKind,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    page: usize,
    key: EffectPageKey,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let captions = kind.knobs();
    let base = (page - 1) * 3;
    for (cell, caption) in captions[base..base + 3].iter().enumerate() {
        let index = base + cell;
        knob_cell(
            ui,
            state,
            rects.knobs[cell],
            egui::Id::unique(("mix-plain-knob", kind.label(), slot, index, global)),
            caption,
            &mut SlotCell {
                slot: effect,
                index,
            },
            control,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    if kind.pages() > 1 {
        page_key(
            ui,
            state,
            rects.extras[0],
            egui::Id::unique(("mix-plain-page", kind.label(), slot, global)),
            page,
            kind,
            key,
            scale,
            palette,
        );
    }
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-plain-on", kind.label(), slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// One row of a MIDI effect: three knobs from the catalogue, its spare switches where it has them, and `ON`.
#[allow(clippy::too_many_arguments)]
fn draw_midi_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    kind: EffectKind,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    page: usize,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let captions = kind.knobs();
    let base = (page - 1) * 3;
    for (cell, caption) in captions[base..base + 3].iter().enumerate() {
        let index = base + cell;
        knob_cell(
            ui,
            state,
            rects.knobs[cell],
            egui::Id::unique(("mix-midi-knob", kind.label(), slot, index, global)),
            caption,
            &mut MidiCell {
                effect,
                kind,
                index,
            },
            control,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    for (index, words) in kind.switches().into_iter().enumerate() {
        let Some(words) = words else {
            continue;
        };
        let lit = effect.switch(index);
        if bool_key(
            ui,
            state,
            rects.extras[index],
            egui::Id::unique(("mix-midi-switch", kind.label(), slot, index, global)),
            words.off,
            words.on,
            lit,
            control,
            effect_switch_target(scope, index),
            global_effect_switch(row, slot, index),
            scale,
            palette,
        ) {
            effect.set_switch(index, !lit);
            state.dirty = true;
        }
    }
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-midi-on", kind.label(), slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// A MIDI-effect knob: a slot position that snaps its discrete controls to whole catalogue entries.
struct MidiCell<'a> {
    effect: &'a crate::state::EffectSlot,
    kind: EffectKind,
    index: usize,
}

impl KnobSource for MidiCell<'_> {
    fn get(&self) -> f32 {
        self.effect.knob(self.index)
    }
    fn set(&self, value: f32) {
        self.effect.set_knob(self.index, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
    fn snap(&self, value: f32) -> f32 {
        self.kind.snap_knob(self.index, value)
    }
}
/// One row of the compressor's column: `THRESH`, `RATIO`, `RELEASE` on page 1 and `MAKEUP` alone on page 2, then the attack's
/// mode key, the sidechain's key, the `1/2` page key and `ON`.
///
/// The `SC` key is a **door and a light**: it is lit while a track keys this slot, and its click opens the sidechain card. It is not a
/// `KindSwitch`, because the source lives in the slot's own byte and a second flag would be a second answer to one question. The
/// `FAST`/`SC`/`ON` keys stay in their own rects with their own ids on both pages; only the three knob cells rebind.
#[allow(clippy::too_many_arguments)]
fn draw_compressor_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    page: usize,
    key: EffectPageKey,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let kind = crate::effects::EffectKind::Compressor;
    let captions = kind.knobs();
    let base = (page - 1) * 3;
    // Page 2 is the `MAKEUP` dial alone: its unused knob cells stay blank rather than drawing empty-captioned dials.
    let tip = if page == 2 {
        tips::Control::CompMakeup
    } else {
        control
    };
    for (cell, caption) in captions[base..base + 3].iter().enumerate() {
        if caption.is_empty() {
            continue;
        }
        let index = base + cell;
        knob_cell(
            ui,
            state,
            rects.knobs[cell],
            egui::Id::unique(("mix-compressor-knob", slot, index, global)),
            caption,
            &mut SlotCell {
                slot: effect,
                index,
            },
            tip,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    if kind.pages() > 1 {
        page_key(
            ui,
            state,
            rects.extras[2],
            egui::Id::unique(("mix-comp-page", slot, global)),
            page,
            kind,
            key,
            scale,
            palette,
        );
    }
    // The attack's two words come from the catalogue, where the kind states them.
    let attack = kind.switches()[0].expect("the compressor's first key is FAST/SLOW");
    let fast = effect.switch(0);
    if bool_key(
        ui,
        state,
        rects.extras[0],
        egui::Id::unique(("mix-comp-fast", slot, global)),
        attack.off,
        attack.on,
        fast,
        tips::Control::MixCompAttack,
        effect_switch_target(scope, 0),
        global_effect_switch(row, slot, 0),
        scale,
        palette,
    ) {
        effect.set_switch(0, !fast);
        state.dirty = true;
    }
    let keyed = effect.sidechain() != 0;
    let response = ui.interact(
        rects.extras[1],
        egui::Id::unique(("mix-comp-sidechain", slot, global)),
        egui::Sense::click(),
    );
    paint_key(ui.painter(), rects.extras[1], "SC", keyed, scale, palette);
    // The key is a door and a light: a click opens the sidechain card, and the tip names the track it is lit for.
    // The tip names the track the key is lit for **and** the tap: `pre-fader` is the whole difference between a fader that lets the duck
    // go and one that does not, so it belongs where the player looks.
    let tap = match effect.key_pre() {
        true => ", pre-fader",
        false => "",
    };
    let keyed_by = state
        .strip
        .cells
        .iter()
        .find(|cell| cell.number == effect.sidechain())
        .map(|cell| format!("Keyed from {}{tap}.", cell.name));
    learn::hover_with(
        &response,
        state,
        tips::Control::MixCompSidechain,
        effect_switch_target(scope, 1),
        keyed_by.as_deref(),
    );
    if response.clicked() && !learn::active(state.learn) {
        state.put_cards_away();
        state.sidechain_picker = Some(SlotTarget { slot, global });
    }
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-compressor-on", slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// One of the vocoder's six controls: `SOURCE` is the cycling key beside `MOD`, and `MIX`/`SHIFT`/`RELEASE` on page 1 and
/// `RES`/`ATTACK` on page 2 are the column's five dials. `ALL` is the saved order, so each control's [`Self::index`] is its
/// slot knob cell.
#[derive(Copy, Clone, PartialEq, Eq)]
enum VocoderKnob {
    Source,
    Mix,
    Shift,
    Release,
    Res,
    Attack,
}

impl VocoderKnob {
    const ALL: [VocoderKnob; 6] = [
        VocoderKnob::Source,
        VocoderKnob::Mix,
        VocoderKnob::Shift,
        VocoderKnob::Release,
        VocoderKnob::Res,
        VocoderKnob::Attack,
    ];

    /// Where this control's value sits in the slot's knob cells.
    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|knob| *knob == self)
            .expect("every knob is in ALL")
    }

    /// Whether this control is drawn as a dial rather than the `SOURCE` key. The five dials are the non-`Source`
    /// variants, derived here rather than listed again, so the drawn order cannot drift from the saved indices.
    fn is_dial(self) -> bool {
        match self {
            VocoderKnob::Source => false,
            VocoderKnob::Mix
            | VocoderKnob::Shift
            | VocoderKnob::Release
            | VocoderKnob::Res
            | VocoderKnob::Attack => true,
        }
    }

    /// The widget's own id stem: a drag in progress is routed by it, so each control keeps a distinct one.
    fn id(self) -> &'static str {
        match self {
            VocoderKnob::Source => "mix-vocoder-source",
            VocoderKnob::Mix => "mix-vocoder-mix",
            VocoderKnob::Shift => "mix-vocoder-shift",
            VocoderKnob::Release => "mix-vocoder-release",
            VocoderKnob::Res => "mix-vocoder-res",
            VocoderKnob::Attack => "mix-vocoder-attack",
        }
    }

    /// The hover help for this control: its own entry in the tip catalogue rather than the column's section tip, so the
    /// `SOURCE` key says what `DEVICE` and `SAMPLE` each listen to and where `SELF` is picked.
    fn control(self) -> tips::Control {
        match self {
            VocoderKnob::Source => tips::Control::VocoderSource,
            VocoderKnob::Mix => tips::Control::VocoderMix,
            VocoderKnob::Shift => tips::Control::VocoderShift,
            VocoderKnob::Release => tips::Control::VocoderRelease,
            VocoderKnob::Res => tips::Control::VocoderRes,
            VocoderKnob::Attack => tips::Control::VocoderAttack,
        }
    }
}

/// One vocoder dial, read from and written to the slot's own knob cell.
///
/// `MIX`, `SHIFT`, `RELEASE`, `RES` and `ATTACK` are plain 0...1 positions. `SOURCE` is no longer a dial — it is the cycling
/// key in [`draw_vocoder_row`] — but the cell keeps its arms so the match stays written out in full.
struct VocoderCell<'a> {
    slot: &'a crate::state::EffectSlot,
    knob: VocoderKnob,
}

impl KnobSource for VocoderCell<'_> {
    fn get(&self) -> f32 {
        self.slot.knob(self.knob.index())
    }
    fn set(&self, value: f32) {
        self.slot.set_knob(self.knob.index(), value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
    fn snap(&self, value: f32) -> f32 {
        match self.knob {
            VocoderKnob::Source => {
                ModSource::from_position(value).index() as f32 / (ModSource::ALL.len() - 1) as f32
            }
            VocoderKnob::Mix
            | VocoderKnob::Shift
            | VocoderKnob::Release
            | VocoderKnob::Res
            | VocoderKnob::Attack => value,
        }
    }
    fn value_text(&self, value: f32) -> String {
        match self.knob {
            VocoderKnob::Source => ModSource::from_position(value).label().to_string(),
            VocoderKnob::Mix
            | VocoderKnob::Shift
            | VocoderKnob::Release
            | VocoderKnob::Res
            | VocoderKnob::Attack => {
                format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
            }
        }
    }
}

/// The robot row's two dials in cell order, each with its own hover help: `SOURCE` is the `extras[0]` key, so `MIX` and
/// `SHIFT` occupy knob cells 0 and 1 and the third cell stays blank.
const ROBOT_DIALS: [(VocoderKnob, tips::Control); 2] = [
    (VocoderKnob::Mix, tips::Control::RobotMix),
    (VocoderKnob::Shift, tips::Control::RobotShift),
];

/// The `SOURCE` cycling key and `MOD` door the vocoder and robot rows share.
///
/// One place owns the source cycle order, the loaded/keyed detail and the door dispatch, so the two faces cannot drift.
/// The `MOD` door is a learn target only when `mod_target` is `Some` (the vocoder's); the robot's door is a door, not a
/// learn target.
#[allow(clippy::too_many_arguments)]
fn draw_source_and_door(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    slot: usize,
    global: bool,
    scope: crate::midi::performance::EffectScope,
    source_id: egui::Id,
    mod_id: egui::Id,
    noun: &'static str,
    source_tip: tips::Control,
    mod_tip: tips::Control,
    mod_target: Option<crate::midi::performance::PerformanceTarget>,
    scale: f32,
    palette: Palette,
) {
    let source = ModSource::from_position(effect.knob(VocoderKnob::Source.index()));
    let source_key = ui.interact(rects.extras[0], source_id, egui::Sense::click());
    // The key is always lit: it names a live source rather than an on/off state.
    paint_key(
        ui.painter(),
        rects.extras[0],
        source.label(),
        true,
        scale,
        palette,
    );
    learn::hover(
        &source_key,
        state,
        source_tip,
        effect_knob_target(scope, VocoderKnob::Source.index()),
    );
    if source_key.clicked() && !learn::active(state.learn) {
        let next = ModSource::from_index((source.index() + 1) % ModSource::ALL.len() as u8);
        let position = next.index() as f32 / (ModSource::ALL.len() - 1) as f32;
        effect.set_knob(VocoderKnob::Source.index(), position);
        state.dirty = true;
    }
    let tap = match effect.key_pre() {
        true => ", pre-fader",
        false => "",
    };
    let (lit, detail) = match source {
        ModSource::Sample => {
            let loaded = effect.sample().is_some();
            (
                loaded,
                match loaded {
                    true => "Sample loaded: click to choose another WAV.".to_string(),
                    false => "Click to choose a WAV: no sample loaded.".to_string(),
                },
            )
        }
        ModSource::Device => {
            let keyed = effect.sidechain() != 0;
            let track = state
                .strip
                .cells
                .iter()
                .find(|cell| cell.number == effect.sidechain())
                .map(|cell| format!("Keyed from {}{tap}.", cell.name));
            let detail = match (keyed, track) {
                (true, Some(track)) => format!("{track} Click to choose another track."),
                (true, None) => "Keyed by a track. Click to choose another track.".to_string(),
                (false, _) => {
                    format!("SELF: the {noun} listens to its own sound. Click to choose a track.")
                }
            };
            (keyed, detail)
        }
    };
    let response = ui.interact(rects.extras[1], mod_id, egui::Sense::click());
    paint_key(ui.painter(), rects.extras[1], "MOD", lit, scale, palette);
    match mod_target {
        Some(target) => learn::hover_with(&response, state, mod_tip, target, Some(&detail)),
        None => tips::hover_with(&response, state.help(), mod_tip, Some(&detail)),
    }
    if response.clicked() && !learn::active(state.learn) {
        super::open_vocoder_mod(state, SlotTarget { slot, global }, source);
    }
}

/// One row of the vocoder's column: the `SOURCE` cycling key, the current page's dials (`MIX`/`SHIFT`/`RELEASE` on page 1,
/// `RES`/`ATTACK` on page 2), the `MOD` door, the `1/2` page key and `ON`.
///
/// The `SOURCE` key sits in the spare rect beside `MOD`, shows the current source's label, and a press advances the saved
/// detent (`knobs[0]`) so the save file and the learn target stay the same. The `MOD` key is a **door and a light**, the
/// compressor's `SC` pattern: lit while `SAMPLE` has a loaded file or `DEVICE` is keyed, and a click routes through
/// `ui::open_vocoder_mod` to whatever that source opens. `DEVICE` with no key is `SELF`, and the door opens the sidechain
/// card whose `SELF` row selects that; its tip says so while `sidechain == 0`. The `SOURCE`/`MOD`/`ON` keys keep their rects
/// and ids on both pages; only the three knob cells rebind, and the `1/2` key sits in `extras[2]` as on the compressor.
#[allow(clippy::too_many_arguments)]
fn draw_vocoder_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    page: usize,
    key: EffectPageKey,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let kind = crate::effects::EffectKind::Vocoder;
    let captions = kind.knobs();
    let base = (page - 1) * 3;
    for (cell, rect) in rects.knobs.iter().enumerate() {
        let Some(knob) = VocoderKnob::ALL
            .into_iter()
            .filter(|knob| knob.is_dial())
            .nth(base + cell)
        else {
            continue;
        };
        let index = knob.index();
        knob_cell(
            ui,
            state,
            *rect,
            egui::Id::unique((knob.id(), slot, global)),
            captions[index],
            &mut VocoderCell { slot: effect, knob },
            knob.control(),
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    if kind.pages() > 1 {
        page_key(
            ui,
            state,
            rects.extras[2],
            egui::Id::unique(("mix-vocoder-page", slot, global)),
            page,
            kind,
            key,
            scale,
            palette,
        );
    }
    draw_source_and_door(
        ui,
        state,
        rects,
        effect,
        slot,
        global,
        scope,
        egui::Id::unique((VocoderKnob::Source.id(), slot, global)),
        egui::Id::unique(("mix-vocoder-mod", slot, global)),
        "vocoder",
        tips::Control::VocoderSource,
        tips::Control::VocoderMod,
        Some(effect_switch_target(scope, 1)),
        scale,
        palette,
    );
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-vocoder-on", slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// One row of the robot's column: the `SOURCE` key in `extras[0]`, `MIX` and `SHIFT` in knob cells 0 and 1, the `MOD` door
/// in `extras[1]` and `ON`.
///
/// The robot is the vocoder's one-page simplified voice: the `SOURCE` key and `MOD` door are the shared
/// [`draw_source_and_door`], the fixed robot tuning supplies `RELEASE`, `RES` and `ATTACK`, and the third knob cell stays
/// blank. There is no page key.
#[allow(clippy::too_many_arguments)]
fn draw_robot_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let captions = EffectKind::Robot.knobs();
    for (cell, (knob, tip)) in ROBOT_DIALS.into_iter().enumerate() {
        let index = knob.index();
        knob_cell(
            ui,
            state,
            rects.knobs[cell],
            egui::Id::unique(("mix-robot-knob", slot, index, global)),
            captions[index],
            &mut VocoderCell { slot: effect, knob },
            tip,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    draw_source_and_door(
        ui,
        state,
        rects,
        effect,
        slot,
        global,
        scope,
        egui::Id::unique(("mix-robot-source", slot, global)),
        egui::Id::unique(("mix-robot-mod", slot, global)),
        "robot",
        tips::Control::RobotSource,
        tips::Control::RobotMod,
        None,
        scale,
        palette,
    );
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-robot-on", slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// One mutator dial: `ENV SWP` is bipolar and read signed, and `WAVE` snaps to the four waveform detents and reads its
/// label.
struct MutatorCell<'a> {
    slot: &'a crate::state::EffectSlot,
    index: usize,
}

impl KnobSource for MutatorCell<'_> {
    fn get(&self) -> f32 {
        self.slot.knob(self.index)
    }
    fn set(&self, value: f32) {
        self.slot.set_knob(self.index, value);
    }
    fn range(&self) -> (f32, f32) {
        (0.0, 1.0)
    }
    fn snap(&self, value: f32) -> f32 {
        EffectKind::Mutator.snap_knob(self.index, value)
    }
    fn value_text(&self, value: f32) -> String {
        match self.index {
            2 => format!("{:+.0}%", (value * 2.0 - 1.0) * 100.0),
            8 => Waveform::from_position(value).label().to_string(),
            _ => format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0),
        }
    }
}

/// One row of the mutator's column: the current page's three dials, the `ENV`/`GATE` key, the LFO destination cycle key, the
/// page key and `ON`.
///
/// The nine knobs spread over three pages: `CUTOFF`/`RESO`/`ENV SWP`, `SENS`/`ATTACK`/`RELEASE` and
/// `RATE`/`LFO DEP`/`WAVE`. `ENV`/`GATE` is switch 0; the destination key is not learnable and cycles the slot's mode byte
/// through `VCF`, `BOTH` and `VCA`. The `ENV`/`GATE`, destination and `ON` keys keep their rects and ids on every page; only
/// the three knob cells rebind.
#[allow(clippy::too_many_arguments)]
fn draw_mutator_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    effect: &crate::state::EffectSlot,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    control: tips::Control,
    page: usize,
    key: EffectPageKey,
    scale: f32,
    palette: Palette,
) {
    let global = row == Row::Global;
    let kind = EffectKind::Mutator;
    let captions = kind.knobs();
    let base = (page - 1) * 3;
    for (cell, caption) in captions[base..base + 3].iter().enumerate() {
        let index = base + cell;
        knob_cell(
            ui,
            state,
            rects.knobs[cell],
            egui::Id::unique(("mix-mutator-knob", slot, index, global)),
            caption,
            &mut MutatorCell {
                slot: effect,
                index,
            },
            control,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    if kind.pages() > 1 {
        page_key(
            ui,
            state,
            rects.extras[2],
            egui::Id::unique(("mix-mutator-page", slot, global)),
            page,
            kind,
            key,
            scale,
            palette,
        );
    }
    let gate_words = kind.switches()[0].expect("the mutator's first key is GATE/ENV");
    let gate = effect.switch(0);
    if bool_key(
        ui,
        state,
        rects.extras[0],
        egui::Id::unique(("mix-mutator-gate", slot, global)),
        gate_words.off,
        gate_words.on,
        gate,
        tips::Control::MutatorEnvGate,
        effect_switch_target(scope, 0),
        global_effect_switch(row, slot, 0),
        scale,
        palette,
    ) {
        effect.set_switch(0, !gate);
        state.dirty = true;
    }
    let destination = Destination::from_index(usize::from(effect.mode()));
    let response = ui.interact(
        rects.extras[1],
        egui::Id::unique(("mix-mutator-dest", slot, global)),
        egui::Sense::click(),
    );
    paint_key(
        ui.painter(),
        rects.extras[1],
        destination.label(),
        true,
        scale,
        palette,
    );
    tips::hover(&response, state.help(), tips::Control::MutatorDest);
    if response.clicked() && !learn::active(state.learn) {
        let next = (destination.index() + 1) % Destination::ALL.len();
        effect.set_mode(next as u8);
        state.dirty = true;
    }
    let on = effect.is_on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-mutator-on", slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        effect.set_on(!on);
        state.dirty = true;
    }
}

/// One row of the delay column: `TIME`, `FDBK`, `TONE`, then `FREE`/`SYNC`, `PING` and `ON`.
#[allow(clippy::too_many_arguments)]
fn draw_delay_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn DelayParams,
    control: tips::Control,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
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
    for (index, knob) in DelayKnob::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
            egui::Id::unique(("mix-delay-knob", slot, index, row == Row::Global)),
            crate::effects::EffectKind::Delay.knobs()[index],
            &mut DelayCell {
                params,
                knob,
                catalogue,
            },
            control,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    let global = row == Row::Global;
    // The two keys' words come from the catalogue, where the kind states them.
    let switches = crate::effects::EffectKind::Delay.switches();
    let free_words = switches[0].expect("the delay's first key is FREE/SYNC");
    let ping_words = switches[1].expect("the delay's second key is PING");
    // `FREE` is the mode `TIME` is in, so the key prints the one it is on: lit and `FREE`, or plain and `SYNC`.
    let free = params.free();
    if bool_key(
        ui,
        state,
        rects.extras[0],
        egui::Id::unique(("mix-free", slot, global)),
        free_words.off,
        free_words.on,
        free,
        tips::Control::MixDelayFree,
        effect_switch_target(scope, 0),
        global_effect_switch(row, slot, 0),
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
        egui::Id::unique(("mix-ping", slot, global)),
        ping_words.off,
        ping_words.on,
        ping,
        tips::Control::MixDelayPing,
        effect_switch_target(scope, 1),
        global_effect_switch(row, slot, 1),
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
        egui::Id::unique(("mix-delay-on", slot, global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        params.set_on(!on);
        state.dirty = true;
    }
}

/// One row of the EQ column: `LOW`, `MID`, `HIGH` and `ON`. Each gain is centred at 0 dB.
#[allow(clippy::too_many_arguments)]
fn draw_eq_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn EqParams,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    scale: f32,
    palette: Palette,
) {
    let control = row.tip(Column::Eq);
    for (index, band) in EqBand::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
            egui::Id::unique(("mix-eq-knob", index, row == Row::Global)),
            band.label(),
            &mut EqCell { params, band },
            control,
            effect_knob_target(scope, index),
            None,
            global_eq_band(row, band),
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
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_eq_on(row),
        scale,
        palette,
    ) {
        params.set_on(!on);
        state.dirty = true;
    }
}

/// One row of a column: three knobs and an `ON` key, driving whichever effect `params` is. The heading was drawn with the
/// column's, so this is the controls alone.
/// One reverb knob, from whichever slot the row is drawing: the position comes from the params, the range is the knob's own.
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
fn draw_verb_row(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rects: &ColumnRects,
    params: &dyn VerbParams,
    control: tips::Control,
    slot: usize,
    row: Row,
    scope: crate::midi::performance::EffectScope,
    scale: f32,
    palette: Palette,
) {
    for (index, knob) in VerbKnob::ALL.into_iter().enumerate() {
        knob_cell(
            ui,
            state,
            rects.knobs[index],
            egui::Id::unique(("mix-verb-knob", slot, index, row == Row::Global)),
            crate::effects::EffectKind::Reverb.knobs()[index],
            &mut VerbCell { params, knob },
            control,
            effect_knob_target(scope, index),
            None,
            global_effect_knob(row, slot, index),
            scale,
            palette,
        );
    }
    let on = params.on();
    if bool_key(
        ui,
        state,
        rects.on,
        egui::Id::unique(("mix-verb-on", slot, row == Row::Global)),
        "OFF",
        "ON",
        on,
        control,
        effect_on_target(scope),
        global_effect_on(row, slot),
        scale,
        palette,
    ) {
        params.set_on(!on);
        state.dirty = true;
    }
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
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let device_number = state
        .strip
        .cells
        .get(index)
        .map(|cell| cell.number)
        .unwrap_or_else(|| state.performance.focus_device());
    let device = crate::midi::performance::DeviceScope::Device(device_number);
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
    if response.clicked() && !learning {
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
    if named.clicked() && !learning {
        state.device_request = Some(crate::device::Request::Select(index));
    }
    let detail = state.device_detail(index);
    tips::hover_with(
        &named,
        state.help(),
        tips::Control::DeviceCell,
        detail.as_deref(),
    );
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
    fader(
        ui,
        state,
        shared,
        rects.fader,
        index,
        crate::midi::performance::PerformanceTarget::Volume { device },
        scale,
        palette,
    );
    meter(&painter, rects.meter, shared.peak.get(), scale, palette);
    knob_cell(
        ui,
        state,
        rects.pan,
        egui::Id::unique(("mix-pan", index)),
        "PAN",
        &mut PanCell { shared },
        tips::Control::MixPan,
        crate::midi::performance::PerformanceTarget::Pan { device },
        None,
        None,
        scale,
        palette,
    );
    // The four sends, one narrow cell each: `TRK1` and `TRK2` go into the strip's own two slots, `GLB1` and `GLB2` into the
    // rack's. All four are taken at the strip's one `PRE`/`POST` pair, so a fader move can leave them where they are and a mute
    // always takes them. A caption names a slot, never a kind, so choosing a different effect never renames a send.
    // What a send means depends on its slot's routing, so the two track sends add a line when their slot is inserted: the same
    // knob is then the slot's wet/dry mix. `GLB1`/`GLB2` never do — the rack's two slots have no channel.
    let inserted_line = |routing: Routing, which: &str| -> Option<String> {
        match routing {
            // The tip's own sentence already says what a send is, so a sent slot leaves it alone.
            Routing::Send => None,
            Routing::Insert => Some(format!(
                "Inserted: the mix of this strip's {which} slot. Left is dry, right is the slot alone."
            )),
        }
    };
    let track_send_line = |slot_index: usize, routing: Routing, which: &str| -> Option<String> {
        if shared.slots[slot_index].kind().is_midi() {
            return Some(
                "MIDI effect slot: this send has no audio path while the slot is a MIDI effect."
                    .to_string(),
            );
        }
        inserted_line(routing, which)
    };
    let mut send_knob = |caption: &str,
                         id: &'static str,
                         cell: &crate::state::AtomicF32,
                         control: tips::Control,
                         target: crate::midi::performance::PerformanceTarget,
                         detail: Option<&str>,
                         rect: Rect| {
        knob_cell(
            ui,
            state,
            rect,
            egui::Id::unique((id, index)),
            caption,
            &mut SendCell { cell },
            control,
            target,
            detail,
            None,
            scale,
            palette,
        );
    };
    // The ids are the ones these knobs have always had, so a drag in progress survives the row splitting in two.
    send_knob(
        "TRK1",
        "mix-verb",
        &shared.sends[0],
        tips::Control::MixVerbSend,
        crate::midi::performance::PerformanceTarget::Send { device, slot: 0 },
        track_send_line(0, shared.slots[0].play_routing(), "first").as_deref(),
        rects.verb,
    );
    send_knob(
        "GLB1",
        "mix-global",
        &shared.global_sends[0],
        tips::Control::MixGlobalSend,
        crate::midi::performance::PerformanceTarget::GlobalSend { device, slot: 0 },
        None,
        rects.verb_global,
    );
    send_knob(
        "TRK2",
        "mix-delay",
        &shared.sends[1],
        tips::Control::MixSendDelay,
        crate::midi::performance::PerformanceTarget::Send { device, slot: 1 },
        track_send_line(1, shared.slots[1].play_routing(), "second").as_deref(),
        rects.delay,
    );
    send_knob(
        "GLB2",
        "mix-gdelay",
        &shared.global_sends[1],
        tips::Control::MixSendDelayGlobal,
        crate::midi::performance::PerformanceTarget::GlobalSend { device, slot: 1 },
        None,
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
        crate::midi::performance::PerformanceTarget::SendPre { device },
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
        crate::midi::performance::PerformanceTarget::SendPre { device },
        scale,
        palette,
    );
    let solo_target = crate::midi::performance::PerformanceTarget::Solo { device };
    let soloed = state.solo.contains(&device_number);
    let solo_key = ui.interact(
        rects.solo,
        ui.scope_id().with(("mix-solo", index)),
        Sense::click(),
    );
    paint_key(
        &painter,
        rects.solo,
        if soloed { "SOLO ON" } else { "SOLO OFF" },
        soloed,
        scale,
        palette,
    );
    if solo_key.clicked() && !learning {
        let chain = ui.input(|input| input.modifiers.shift);
        state.device_request = Some(crate::device::Request::ClickSolo { index, chain });
    }
    learn::hover(&solo_key, state, tips::Control::MixSolo, solo_target);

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
    if key.clicked() && !learning {
        let chain = ui.input(|input| input.modifiers.shift);
        state.device_request = Some(crate::device::Request::ClickMute { index, chain });
    }
    learn::hover(
        &key,
        state,
        tips::Control::MixMute,
        crate::midi::performance::PerformanceTarget::Mute { device },
    );

    let key_lock_target = crate::midi::performance::PerformanceTarget::KeyboardLock { device };
    let key_locked = state.performance.keyboard_locked(device_number);
    let key_lock = ui.interact(
        rects.key_lock,
        ui.scope_id().with(("mix-key-lock", index)),
        Sense::click(),
    );
    locks::paint_lock_key(
        &painter,
        rects.key_lock,
        locks::LockIcon::Keyboard,
        key_locked,
        scale,
        &palette,
    );
    if key_lock.clicked() && !learning {
        let chain = ui.input(|input| input.modifiers.shift);
        state.device_request = Some(crate::device::Request::ClickKeyboardLock { index, chain });
    }
    learn::hover(&key_lock, state, tips::Control::MixKeyLock, key_lock_target);

    let auto_lock_target = crate::midi::performance::PerformanceTarget::AutomationLock { device };
    let auto_locked = state.performance.automation_locked(device_number);
    let auto_lock = ui.interact(
        rects.auto_lock,
        ui.scope_id().with(("mix-auto-lock", index)),
        Sense::click(),
    );
    locks::paint_lock_key(
        &painter,
        rects.auto_lock,
        locks::LockIcon::Automation,
        auto_locked,
        scale,
        &palette,
    );
    if auto_lock.clicked() && !learning {
        let chain = ui.input(|input| input.modifiers.shift);
        state.device_request = Some(crate::device::Request::ClickAutomationLock { index, chain });
    }
    learn::hover(
        &auto_lock,
        state,
        tips::Control::MixAutoLock,
        auto_lock_target,
    );
    {
        let picks = [
            (
                format!("learn-mix-fader-{index}"),
                rects.fader,
                crate::midi::performance::PerformanceTarget::Volume { device },
            ),
            (
                format!("learn-mix-pan-{index}"),
                rects.pan,
                crate::midi::performance::PerformanceTarget::Pan { device },
            ),
            (
                format!("learn-mix-send0-{index}"),
                rects.verb,
                crate::midi::performance::PerformanceTarget::Send { device, slot: 0 },
            ),
            (
                format!("learn-mix-global0-{index}"),
                rects.verb_global,
                crate::midi::performance::PerformanceTarget::GlobalSend { device, slot: 0 },
            ),
            (
                format!("learn-mix-send1-{index}"),
                rects.delay,
                crate::midi::performance::PerformanceTarget::Send { device, slot: 1 },
            ),
            (
                format!("learn-mix-global1-{index}"),
                rects.delay_global,
                crate::midi::performance::PerformanceTarget::GlobalSend { device, slot: 1 },
            ),
            (
                format!("learn-mix-pre-{index}"),
                rects.pre,
                crate::midi::performance::PerformanceTarget::SendPre { device },
            ),
            (
                format!("learn-mix-post-{index}"),
                rects.post,
                crate::midi::performance::PerformanceTarget::SendPre { device },
            ),
            (format!("learn-mix-solo-{index}"), rects.solo, solo_target),
            (
                format!("learn-mix-mute-{index}"),
                rects.mute,
                crate::midi::performance::PerformanceTarget::Mute { device },
            ),
            (
                format!("learn-mix-key-lock-{index}"),
                rects.key_lock,
                key_lock_target,
            ),
            (
                format!("learn-mix-auto-lock-{index}"),
                rects.auto_lock,
                auto_lock_target,
            ),
        ];
        for (id, rect, target) in picks {
            if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
                panel::learn_highlight(ui.painter(), rect, scale, &palette, outline);
            }
            if learning
                && ui
                    .interact(rect, ui.scope_id().with(id), Sense::click())
                    .clicked()
            {
                learn::pick(state, &performance, target);
            }
        }
    }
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
    boxed::paint_key(painter, rect, caption, lit, scale, &palette);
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
    target: crate::midi::performance::PerformanceTarget,
    scale: f32,
    palette: Palette,
) {
    let response = ui.interact(rect, id, Sense::click());
    paint_key(ui.painter(), rect, caption, lit, scale, palette);
    if response.clicked() && !learn::active(state.learn) {
        shared.sends_pre.store(set_pre, Ordering::Relaxed);
        state.dirty = true;
    }
    learn::hover(&response, state, tips::Control::MixSendsPre, target);
}

/// A fader: a vertical track, a cap, and a relative drag on `SharedState::volume` — the same atomic the `VOLUME` knob writes.
///
/// The drag is relative because the value is read back from the atomic every frame: an absolute drag would jump the fader when
/// a learned controller moved the same level between two frames.
#[allow(clippy::too_many_arguments)]
fn fader(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    shared: &Arc<SharedState>,
    rect: Rect,
    index: usize,
    target: crate::midi::performance::PerformanceTarget,
    scale: f32,
    palette: Palette,
) {
    let id = egui::Id::unique(("mix-fader", index));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let choosing = learn::active(state.learn);
    let mut value = shared.volume.get();
    if response.dragged() && !choosing {
        // Up is louder. The whole travel is the full range, so the fader's own height sets its resolution.
        let travel = -response.drag_delta().y / rect.height().max(1.0);
        value = (value + travel).clamp(0.0, 1.0);
        shared.volume.set(value);
        state.volume = value;
        state.dirty = true;
    }
    learn::hover_value(&response, state, tips::Control::MixFader, target, || {
        format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
    });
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
    /// The knob's current value as its tooltip shows it; percentage unless a cell has a better unit.
    fn value_text(&self, value: f32) -> String {
        format!("{:.0}%", value.clamp(0.0, 1.0) * 100.0)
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
    fn value_text(&self, value: f32) -> String {
        format!("{:+.0}%", value.clamp(-1.0, 1.0) * 100.0)
    }
}

/// One of a strip's four send knobs: which cell of the two arrays it turns.
///
/// The four are one pair into the strip's own slots and one pair into the rack's, and all four are taken at the strip's one
/// `PRE`/`POST` pair. The cell is handed over directly rather than named by an enum: four variants over four fields would be a
/// second list of the four sends, and the knobs' captions already name them.
struct SendCell<'a> {
    cell: &'a crate::state::AtomicF32,
}

impl KnobSource for SendCell<'_> {
    fn get(&self) -> f32 {
        self.cell.get()
    }
    fn set(&self, value: f32) {
        self.cell.set(value);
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

#[allow(clippy::too_many_arguments)]
fn knob_cell(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    rect: Rect,
    id: egui::Id,
    label: &str,
    source: &mut dyn KnobSource,
    control: tips::Control,
    target: crate::midi::performance::PerformanceTarget,
    // One line the catalogue cannot write: what *this* knob does here, where the surface knows something the tip does not — a
    // send's second reading while its slot is inserted. `None` everywhere the `what` already says it.
    detail: Option<&str>,
    auto_target: Option<AutomationTarget>,
    scale: f32,
    palette: Palette,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let choosing = learn::active(state.learn);
    let (low, high) = source.range();
    let base = source.get();
    let hand = match auto_target {
        Some(target) => face::hand_begin(state, target, base, choosing),
        None => face::AutoHand {
            value: base,
            automated: false,
            editable: !choosing,
        },
    };
    let mut value = hand.value;
    if response.dragged() && hand.editable {
        value = (value
            + (response.drag_delta().x + -response.drag_delta().y) / rect.height().max(1.0))
        .clamp(low, high);
    }
    // The hand has let go: a switch lands on its detent here, and a dial is unchanged. Never mid-drag — see `KnobSource::snap`.
    if response.drag_stopped() && hand.editable {
        value = source.snap(value);
    }
    let published = match auto_target {
        Some(target) => face::hand_finish(state, target, &hand, &response, value),
        None if hand.editable && (response.dragged() || response.drag_stopped()) => Some(value),
        None => None,
    };
    if let Some(published) = published
        && published != base
    {
        source.set(published);
        state.dirty = true;
    }
    // The pointer turns from -135° (bottom left) to +135° (bottom right) across the knob's own range.
    let travel = if high > low {
        (value - low) / (high - low)
    } else {
        0.0
    };
    boxed::paint_knob(ui.painter(), rect, label, travel, scale, &palette);
    if hand.automated {
        face::paint_automated(ui.painter(), boxed::dial_face(rect, scale), scale, &palette);
    }
    let shown = if hand.editable { value } else { hand.value };
    learn::hover_with_value(&response, state, control, target, detail, || {
        format!(
            "{}{}",
            source.value_text(shown),
            if hand.automated { " (automated)" } else { "" }
        )
    });
}

/// The master column's clip lamp: a small circle in its top-right corner.
pub fn clip_lamp_rect(master: Rect, scale: f32) -> Rect {
    let radius = 4.0 * scale;
    let centre = Pos2::new(master.right() - 16.0 * scale, master.top() + 16.0 * scale);
    Rect::from_center_size(centre, Vec2::new(radius * 2.0, radius * 2.0))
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
        Pos2::new(rect.center().x, rect.top() + 12.0 * scale),
        Align2::CENTER_CENTER,
        "MASTER",
        FontId::monospace(10.0 * scale),
        palette.silkscreen,
    );
    let lamp = clip_lamp_rect(rect, scale);
    let lit = state.clip_lit();
    ui.painter().circle_filled(
        lamp.center(),
        lamp.width() * 0.5,
        if lit {
            palette.led_accent
        } else {
            palette.led_off
        },
    );
    let lamp_response = ui.interact(lamp, ui.scope_id().with("mix-clip"), Sense::hover());
    tips::hover(&lamp_response, state.help(), tips::Control::MixClip);
    let global = Arc::clone(&state.global);
    let meter_rect = master_meter_rect(rect, scale);
    meter(
        &painter,
        meter_rect,
        global.master_peak.get(),
        scale,
        palette,
    );

    let fader_rect = master_fader_rect(rect, scale);
    let response = ui.interact(
        fader_rect,
        egui::Id::unique("mix-master"),
        Sense::click_and_drag(),
    );
    let choosing = learn::active(state.learn);
    let target = crate::midi::performance::PerformanceTarget::MasterVolume;
    let auto_target = AutomationTarget::Master;
    let base = global.master.get();
    let hand = face::hand_begin(state, auto_target, base, choosing);
    let mut value = hand.value;
    if response.dragged() && hand.editable {
        let travel = -response.drag_delta().y / fader_rect.height().max(1.0);
        value = (value + travel).clamp(0.0, 1.0);
    }
    if hand.automated {
        face::paint_automated_rect(ui.painter(), fader_rect, scale, &palette);
    }
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), fader_rect, scale, &palette, outline);
    }
    if choosing {
        let performance = Arc::clone(&state.performance);
        if ui
            .interact(
                fader_rect,
                ui.scope_id().with("learn-mix-master"),
                Sense::click(),
            )
            .clicked()
        {
            learn::pick(state, &performance, target);
        }
    } else if let Some(published) = face::hand_finish(state, auto_target, &hand, &response, value)
        && published != base
    {
        global.master.set(published);
        state.dirty = true;
    }
    let shown = if hand.editable { value } else { hand.value };
    learn::hover_value(&response, state, tips::Control::MixMaster, target, || {
        format!(
            "{:.0}%{}",
            shown.clamp(0.0, 1.0) * 100.0,
            if hand.automated { " (automated)" } else { "" }
        )
    });
    let track = Rect::from_center_size(
        fader_rect.center(),
        Vec2::new(4.0 * scale, fader_rect.height()),
    );
    painter.rect_filled(track, 2.0 * scale, palette.well);
    // The cap sits where the fader is, as the strip faders' caps do: the position is the value, so the master reads on the same
    // scale as every strip beside it.
    let at = fader_rect.bottom() - fader_rect.height() * shown.clamp(0.0, 1.0);
    let cap = Rect::from_center_size(
        Pos2::new(fader_rect.center().x, at),
        Vec2::new(fader_rect.width() * 0.6, 10.0 * scale),
    );
    painter.rect_filled(cap, theme::KEY_CORNER * scale, palette.panel_raised);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Every row fits inside the 322 px strip, the meter shares the fader's 26..182 row, `PAN` sits beside the fader,
    /// the four sends are two rows of two with 39 px tall cells, the lock keys sit beneath SOLO/MUTE with the design 4 px
    /// gap and 4 px above the strip's bottom border, and the effects band stays below the strips.
    #[test]
    fn the_strip_rows_fit_the_compact_column_and_pan_sits_beside_the_fader() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let areas = layout::mixer_areas(&layout::layout(window));
            assert!(
                areas.band.top() > areas.strips.bottom(),
                "the effects band stays below the strips at {scale}x"
            );
            for count in 1..=crate::device::MAX_DEVICES {
                for r in strip_rects(areas.strips, count) {
                    let unit = r.strip.height() / layout::MIXER_STRIP_HEIGHT;
                    let near = |a: f32, b: f32| (a - b).abs() < 0.05;
                    for (name, rect) in [
                        ("name", r.name),
                        ("fader", r.fader),
                        ("meter", r.meter),
                        ("pan", r.pan),
                        ("TRK1", r.verb),
                        ("GLB1", r.verb_global),
                        ("TRK2", r.delay),
                        ("GLB2", r.delay_global),
                        ("PRE", r.pre),
                        ("POST", r.post),
                        ("SOLO", r.solo),
                        ("MUTE", r.mute),
                        ("KEY LOCK", r.key_lock),
                        ("AUTO LOCK", r.auto_lock),
                    ] {
                        assert!(
                            r.strip.contains_rect(rect),
                            "{name} escapes its strip at {scale}x, {count} devices: {rect:?}"
                        );
                    }
                    // The design table's rows, in order, with their gaps.
                    let rows = [
                        ("name", r.name, 4.0, 20.0),
                        ("fader", r.fader, 26.0, 182.0),
                        ("meter", r.meter, 26.0, 182.0),
                        ("pan", r.pan, 24.0, 84.0),
                        ("TRK1", r.verb, 188.0, 227.0),
                        ("GLB1", r.verb_global, 188.0, 227.0),
                        ("TRK2", r.delay, 227.0, 266.0),
                        ("GLB2", r.delay_global, 227.0, 266.0),
                        ("PRE", r.pre, 270.0, 284.0),
                        ("POST", r.post, 270.0, 284.0),
                        ("SOLO", r.solo, 288.0, 302.0),
                        ("MUTE", r.mute, 288.0, 302.0),
                        ("KEY LOCK", r.key_lock, 306.0, 318.0),
                        ("AUTO LOCK", r.auto_lock, 306.0, 318.0),
                    ];
                    for (name, rect, top, bottom) in rows {
                        assert!(
                            near(rect.top() - r.strip.top(), top * unit)
                                && near(rect.bottom() - r.strip.top(), bottom * unit),
                            "{name} row {top}..{bottom} moved at {scale}x, {count} devices: {rect:?}"
                        );
                    }
                    // Fader and meter share the 26..182 row, the meter just right of the fader.
                    assert!(near(r.fader.top(), r.meter.top()));
                    assert!(near(r.fader.bottom(), r.meter.bottom()));
                    assert!(r.fader.right() <= r.meter.left());
                    // PAN is the right 42 px of the strip beside the fader, clear of the meter.
                    assert!(
                        r.pan.left() >= r.meter.right() - 0.01,
                        "PAN overlaps the meter at {scale}x: {:?} {:?}",
                        r.pan,
                        r.meter
                    );
                    let inset = 4.0 * unit;
                    assert!(near(r.pan.right(), r.strip.right() - inset));
                    assert!(near(r.pan.width(), 42.0 * unit));
                    // The sends are two rows of two: TRK1/GLB1 over TRK2/GLB2, the columns aligned.
                    for (left, right) in [
                        (r.verb, r.verb_global),
                        (r.delay, r.delay_global),
                        (r.pre, r.post),
                        (r.solo, r.mute),
                        (r.key_lock, r.auto_lock),
                    ] {
                        assert!(left.right() <= right.left());
                        assert!(near(left.top(), right.top()));
                        assert!(near(left.height(), right.height()));
                    }
                    assert!(r.verb.bottom() <= r.delay.top() + 0.01);
                    assert!(near(r.verb.left(), r.delay.left()));
                    assert!(near(r.verb_global.left(), r.delay_global.left()));
                    // The lock row sits beneath SOLO/MUTE with the design 4 px gap, and its bottom edge keeps
                    // `boxed::SPARE_BOTTOM_INSET` above the strip's bottom border.
                    assert!(r.solo.bottom() <= r.key_lock.top());
                    assert!(near(r.key_lock.top() - r.solo.bottom(), 4.0 * unit));
                    assert!(near(
                        r.strip.bottom() - r.key_lock.bottom(),
                        boxed::SPARE_BOTTOM_INSET * unit
                    ));
                    // The sends are the taller two-row cells that enlarged the knob radius.
                    for send in [r.verb, r.verb_global, r.delay, r.delay_global] {
                        assert!(near(send.height(), 39.0 * unit));
                    }
                }
            }
        }
    }

    #[test]
    fn the_master_fader_and_meter_share_a_strips_rows() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let areas = layout::mixer_areas(&layout::layout(window));
            let master = layout::master_cell(areas.strips);
            let fader = master_fader_rect(master, scale);
            let meter = master_meter_rect(master, scale);
            let unit = master.height() / layout::MIXER_STRIP_HEIGHT;
            let near = |a: f32, b: f32| (a - b).abs() < 0.05;
            assert!(master.contains_rect(fader) && master.contains_rect(meter));
            assert!(near(fader.top() - master.top(), 26.0 * unit));
            assert!(near(fader.bottom() - master.top(), 182.0 * unit));
            assert!(near(fader.left() - master.left(), 4.0 * unit));
            assert!(near(fader.width(), 20.0 * unit));
            assert!(near(meter.top(), fader.top()) && near(meter.bottom(), fader.bottom()));
            assert!(near(meter.left() - master.left(), 26.0 * unit));
            assert!(near(meter.width(), 10.0 * unit));
            let strips = strip_rects(areas.strips, 1);
            let strip = &strips[0];
            assert!(near(fader.top(), strip.fader.top()));
            assert!(near(fader.bottom(), strip.fader.bottom()));
            assert!(near(meter.top(), strip.meter.top()));
            assert!(near(meter.bottom(), strip.meter.bottom()));
        }
    }

    #[test]
    fn pan_and_eq_value_text_use_their_own_ranges() {
        let shared = Arc::new(SharedState::new());
        shared.pan.set(-1.0);
        let pan = PanCell { shared: &shared };
        assert_eq!(pan.value_text(pan.get()), "-100%");
        assert_eq!(pan.value_text(0.0), "+0%");
        assert_eq!(pan.value_text(0.5), "+50%");
        let global = crate::device::GlobalMix::default();
        let eq = EqCell {
            params: &global,
            band: EqBand::Low,
        };
        assert_eq!(eq.value_text(0.5), "+0.0 dB");
        assert_eq!(
            eq.value_text(1.0),
            format!("{:+.1} dB", acid_core::eq::MAX_DB)
        );
    }

    /// The automated accent ring and the rectangular outlines fit the cells they mark at every scale.
    #[test]
    fn the_automated_ring_and_outline_fit_their_cells_at_every_scale() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let areas = layout::mixer_areas(&layout::layout(window));
            let band = band_rects(areas.band);
            for column in &band.columns {
                for row in column {
                    for knob in row.knobs {
                        let ring = boxed::dial_face(knob, scale).expand(2.0 * scale);
                        assert!(
                            row.cell.contains_rect(ring),
                            "the automated knob ring escapes its band cell at {scale}x: {ring:?} not in {:?}",
                            row.cell
                        );
                    }
                    for key in [row.on, row.extras[0], row.extras[1], row.extras[2]] {
                        let outline = panel::learn_highlight_bounds(key, scale);
                        assert!(
                            row.cell.contains_rect(outline),
                            "the automated key outline escapes its band cell at {scale}x: {outline:?} not in {:?}",
                            row.cell
                        );
                    }
                }
            }
            let master = layout::master_cell(areas.strips);
            let fader = master_fader_rect(master, scale);
            let outline = panel::learn_highlight_bounds(fader, scale);
            assert!(
                master.contains_rect(outline),
                "the automated master outline escapes the master column at {scale}x: {outline:?} not in {master:?}"
            );
        }
    }

    #[test]
    fn mutator_cell_value_text_reads_env_sweep_signed_and_wave_by_label() {
        let slot = crate::state::EffectSlot::new(EffectKind::Mutator);
        let env_sweep = MutatorCell {
            slot: &slot,
            index: 2,
        };
        assert_eq!(env_sweep.value_text(0.0), "-100%");
        assert_eq!(env_sweep.value_text(0.5), "+0%");
        assert_eq!(env_sweep.value_text(0.65), "+30%");
        assert_eq!(env_sweep.value_text(1.0), "+100%");
        let wave = MutatorCell {
            slot: &slot,
            index: 8,
        };
        assert_eq!(wave.value_text(0.0), "TRI");
        assert_eq!(wave.value_text(1.0 / 3.0), "SQR");
        assert_eq!(wave.value_text(2.0 / 3.0), "RAMP+");
        assert_eq!(wave.value_text(1.0), "RAMP-");
        let cutoff = MutatorCell {
            slot: &slot,
            index: 0,
        };
        assert_eq!(cutoff.value_text(0.45), "45%");
    }
}
