//! Panel geometry as pure `Rect` arithmetic — no painting, so it is testable without a window.
//!
//! Six horizontal regions, in the order the sketch stacks them: title bar, knob row, performance row, sixteen step
//! keys, bank/pattern switches, transport. Every band is a fraction of the panel, so the whole face scales as one
//! piece and nothing is ever positioned in absolute pixels.

use acid_core::sampler::LFOS;
use egui::{Pos2, Rect};

use crate::lfo_control::LfoControl;

use super::{boxed, theme};

/// Knobs across the panel: the row is the catalogue, so a knob added there gets a cell instead of being dropped by the
/// drawing loop's `zip`.
pub const KNOB_COUNT: usize = crate::knobs::Knob::ALL.len();
/// Controls in the amp-envelope row under the tone row: the catalogue's length.
pub const AMP_ENV_COUNT: usize = crate::amp_env::AmpEnvControl::ALL.len();
/// Controls in the performance row's left cluster: the played keys, read from the catalogue (`ui::perform`).
pub const PERFORM_COUNT: usize = super::perform::Perform::ALL.len();
/// How wide a left-cluster performance cell is, as a multiple of the row's height: enough for a knob and its caption,
/// tight enough that the cluster reads as one group.
const PERFORM_CELL_WIDTH: f32 = 1.35;
/// Design height of the shared performance row, the bottom row of the band on every face.
pub const PERFORM_ROW_HEIGHT: f32 = 62.0;
/// Design widths of the upper-row cells and the gap between them, in design pixels. The `RANDOM` box derives its
/// top-row and bottom-row cells from these so `REPEAT RANDOM`, `BARS` and the three bottom cells fit the box.
pub const UPPER_GAP: f32 = theme::GAP;
pub const REPEAT_RANDOM_WIDTH: f32 = 132.0;
pub const BARS_WIDTH: f32 = 100.0;
pub const RESET_WIDTH: f32 = 104.0;
/// Design height of the upper row above the shared performance row.
pub const PERFORM_TOP_ROW_HEIGHT: f32 = PERFORM_BAND_HEIGHT - PERFORM_ROW_HEIGHT - theme::GAP;
/// Design height of a rectangular key: the same as the transport row's bottom keys.
pub const BUTTON_HEIGHT: f32 = 44.0;
/// Design width of the patch select button in the shared performance row's open middle.
const PATCH_WIDTH: f32 = 98.7;

/// One control row: the band it occupies and one cell per control.
pub struct Row {
    pub area: Rect,
    pub cells: Vec<Rect>,
}

/// The knob band split into its two rows on the sampler/poly/FM faces: the tone row keeps the seven tone/selector cells
/// moved up, and the row beneath holds the three effect boxes: `ADSR` first, then `LFO1` and `LFO2`.
pub struct KnobRows {
    pub tone: Row,
    pub env: Row,
    pub lfo: [Row; LFOS],
}

/// Design height of the tone row in the knob band's 164 design pixels: the band less the gap below it and the
/// effect-box row (`boxed::BOX_HEIGHT`).
const TONE_ROW_HEIGHT: f32 = KNOB_BAND_HEIGHT - theme::GAP - boxed::BOX_HEIGHT;

/// Where every region of the panel sits, in window coordinates.
pub struct PanelLayout {
    pub panel: Rect,
    /// The strip band above the top strip: one cell per device and the add key.
    pub strip: Rect,
    pub top: Rect,
    /// The knob band: `area` is the full band, and `cells` is its **top tone row** — the seven cells the acid's tone
    /// dials share with the other faces' tone rows.
    pub knobs: Row,
    /// The **shared** performance row: octave down/up, clear and shuffle — the same rects on every face, on the
    /// performance band's bottom row, so a shared button sits in the same place whichever machine is on the panel.
    pub perform: Row,
    /// The performance band's top row, carrying the faces' upper-row keys and the CHOPPER's `RESET`.
    pub perform_top: Rect,
    pub steps: Rect,
    pub switches: Rect,
    pub transport: Rect,
}

/// The six bands in **design pixels**, top to bottom: 78..134, 146..310, 322..434, 444..524, 536..590, 600..644 on a
/// 670-tall panel.
///
/// The strip band above them is 62 design px (two rows). The knob band is 164 (102 tone + 6 gap + 56 effect boxes) and
/// the performance band is 112 (44 upper row + 6 gap + 62 shared row) so the `RANDOM` box is exactly two LFO boxes tall
/// and flush with it. The steps, switches and transport bands are unchanged: the six bands and their gaps still end at
/// 644.
///
/// Pixels, not fractions, because this is the source: [`BANDS`] is these over the panel's height, and the heights a face
/// outside this module scales from ([`KNOB_BAND_HEIGHT`], [`PERFORM_BAND_HEIGHT`], [`STEP_BAND_HEIGHT`]) are differences
/// of these pairs. A hand-kept second copy of one of them goes stale silently — the mixer had one, and the drum face's
/// dial band was a *fraction* of the knob band's height, so shortening the band shortened its dials by 18 %.
const BANDS_PX: [(f32, f32); 6] = [
    (78.0, 134.0),
    (146.0, 310.0),
    (322.0, 434.0),
    (444.0, 524.0),
    (536.0, 590.0),
    (600.0, 644.0),
];

/// The panel's design height, which is what the bands are fractions of.
const DESIGN_HEIGHT: f32 = 670.0;

/// The six bands as fractions of the panel height.
const BANDS: [(f32, f32); 6] = [
    (BANDS_PX[0].0 / DESIGN_HEIGHT, BANDS_PX[0].1 / DESIGN_HEIGHT),
    (BANDS_PX[1].0 / DESIGN_HEIGHT, BANDS_PX[1].1 / DESIGN_HEIGHT),
    (BANDS_PX[2].0 / DESIGN_HEIGHT, BANDS_PX[2].1 / DESIGN_HEIGHT),
    (BANDS_PX[3].0 / DESIGN_HEIGHT, BANDS_PX[3].1 / DESIGN_HEIGHT),
    (BANDS_PX[4].0 / DESIGN_HEIGHT, BANDS_PX[4].1 / DESIGN_HEIGHT),
    (BANDS_PX[5].0 / DESIGN_HEIGHT, BANDS_PX[5].1 / DESIGN_HEIGHT),
];

/// The knob band's design height: what the mixer scales from, and what caps a dial's diameter at the design size.
pub const KNOB_BAND_HEIGHT: f32 = BANDS_PX[1].1 - BANDS_PX[1].0;

/// Design height of the performance band: a 44 px upper row, the 6 px gap and the 62 px shared row.
pub const PERFORM_BAND_HEIGHT: f32 = BANDS_PX[2].1 - BANDS_PX[2].0;

/// The step band's design height: what a step key's own scale is a fraction of.
pub const STEP_BAND_HEIGHT: f32 = BANDS_PX[3].1 - BANDS_PX[3].0;

/// The switch band's design height, for the tests that build a band of their own to lay a key in.
pub const SWITCH_BAND_HEIGHT: f32 = BANDS_PX[4].1 - BANDS_PX[4].0;

/// The strip band, as fractions of the panel height: the 62 px above the top strip, two 30 px rows and the 2 px gap
/// between them. Its own constant rather than a seventh `BANDS` entry — `BANDS` is the six bands `paint_panel` walks, and a
/// seventh would change what "every band" means to every test that loops over it.
const STRIP_BAND: (f32, f32) = (16.0 / 670.0, 78.0 / 670.0);

/// Design height of the strip band: the unit the two-row slot grid scales from.
pub const STRIP_BAND_HEIGHT: f32 = 62.0;
/// The strip's slot rows: two rows of `MAX_DEVICES / STRIP_ROWS` cells, filled row-major.
pub const STRIP_ROWS: usize = 2;
/// The vertical gap between the strip's two rows, in design pixels.
pub const STRIP_ROW_GAP: f32 = 2.0;

/// The width of the `+` key at the strip's right wall, in design pixels: a square the height of a row.
pub const STRIP_ADD_WIDTH: f32 = 30.0;

/// Side inset as a fraction of the panel width (16 of 980).
const INSET: f32 = 16.0 / 980.0;

/// How much bigger the panel is drawn than its design size, clamped so a tiny window stays readable and
/// a huge one does not turn the silkscreen into a wall of pixels.
pub fn scale(window: Rect) -> f32 {
    let fit = (window.width() / theme::DESIGN_SIZE.x).min(window.height() / theme::DESIGN_SIZE.y);
    fit.clamp(0.65, 1.6)
}

/// The panel rectangle: design aspect, centred, and as large as the window allows — but never larger.
///
/// This deliberately uses the *unclamped* fit rather than `scale`: the clamp exists to keep text legible,
/// and applying it here would let the panel overflow a window smaller than 65 % of the design size.
pub fn design_rect(window: Rect) -> Rect {
    let fit = (window.width() / theme::DESIGN_SIZE.x).min(window.height() / theme::DESIGN_SIZE.y);
    Rect::from_center_size(window.center(), theme::DESIGN_SIZE * fit)
}

/// Place every region inside `window`. Pure arithmetic: no painting, no egui context.
pub fn layout(window: Rect) -> PanelLayout {
    let panel = design_rect(window);
    let band = |i: usize| band_of(&panel, BANDS[i]);
    let knobs_area = band(1);
    let tone = knob_rows(knobs_area).tone;
    let rows = perform_rows(band(2));

    PanelLayout {
        panel,
        strip: band_of(&panel, STRIP_BAND),
        top: band(0),
        knobs: Row {
            area: knobs_area,
            cells: tone.cells,
        },
        perform: Row {
            area: rows.shared,
            cells: perform_cells(rows.shared),
        },
        perform_top: rows.top,
        steps: band(3),
        switches: band(4),
        transport: band(5),
    }
}

/// Split the knob band into its tone row (top, seven cells) and its one row of three effect boxes (bottom): `ADSR`
/// first, then `LFO1` and `LFO2`, full width like the mixer's effects band. `PanelLayout::knobs.cells` is this tone row
/// on every face, so the acid's seven controls sit where the other faces' tone cells sit; `PanelLayout::knobs.area` stays
/// the whole band for the faces that use all of it (drums, the mixer, and the row's own band height).
pub fn knob_rows(area: Rect) -> KnobRows {
    let unit = area.height() / KNOB_BAND_HEIGHT;
    let gap = theme::GAP * unit;
    let tone_height = (TONE_ROW_HEIGHT * unit)
        .min((area.height() - gap).max(0.0))
        .max(0.0);
    let tone_area = Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + tone_height));
    let env_band = Rect::from_min_max(Pos2::new(area.left(), tone_area.bottom() + gap), area.max);
    let box_height = (boxed::BOX_HEIGHT * unit).min(env_band.height());
    let box_top = env_band.top() + (env_band.height() - box_height) * 0.5;
    let columns = box_columns(env_band);
    let box_cell = |index: usize| {
        let column = columns[index];
        Rect::from_min_size(
            Pos2::new(column.left(), box_top),
            egui::vec2(column.width(), box_height),
        )
    };
    let env_group = box_cell(0);
    let laid_out = boxed::rects(env_group);
    let mut env_cells = Vec::with_capacity(AMP_ENV_COUNT);
    env_cells.extend([
        laid_out.knobs[0],
        laid_out.knobs[1],
        laid_out.knobs[2],
        laid_out.right,
    ]);
    KnobRows {
        tone: Row {
            area: tone_area,
            cells: knob_cells(tone_area, KNOB_COUNT),
        },
        env: Row {
            area: env_group,
            cells: env_cells,
        },
        lfo: std::array::from_fn(|lfo| {
            let cell = box_cell(1 + lfo);
            let box_rects = boxed::rects(cell);
            Row {
                area: cell,
                cells: LfoControl::ALL
                    .iter()
                    .map(|which| match which {
                        LfoControl::Shape => box_rects.extras[0],
                        LfoControl::Dest => box_rects.extras[1],
                        LfoControl::Rate => box_rects.knobs[0],
                        LfoControl::Depth => box_rects.knobs[1],
                        LfoControl::Retrig => box_rects.knobs[2],
                        LfoControl::On => box_rects.key,
                    })
                    .collect(),
            }
        }),
    }
}

/// A band as fractions of the panel: one place for "inset the sides, take the height band", so the strip and the six
/// below it cannot disagree about where the frame sits.
fn band_of(panel: &Rect, (top, bottom): (f32, f32)) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            panel.left() + panel.width() * INSET,
            panel.top() + panel.height() * top,
        ),
        Pos2::new(
            panel.right() - panel.width() * INSET,
            panel.top() + panel.height() * bottom,
        ),
    )
}

/// The strip's slot grid: `MAX_DEVICES` equal cells in two rows, filled row-major (slots 0–3 top, 4–7 bottom), with the
/// room the `+` key leaves on the right.
///
/// The grid is always eight slots wide whether the rack holds one device or eight: an empty slot is painted as an
/// `EMPTY SLOT` cell that opens the picker, so the layout asks no count of its caller. The unit is the band's own design
/// height, so the row gap, column gaps and the `+` key's width all scale with the strip.
pub fn strip_cells(area: Rect) -> Vec<Rect> {
    let unit = area.height() / STRIP_BAND_HEIGHT;
    let gap = theme::GAP * unit;
    let add_width = STRIP_ADD_WIDTH * unit;
    let right = (area.right() - add_width - gap).max(area.left());
    let row_gap = STRIP_ROW_GAP * unit;
    let row_height = ((area.height() - row_gap) / STRIP_ROWS as f32).max(0.0);
    let columns = crate::device::MAX_DEVICES.div_ceil(STRIP_ROWS);
    let cell_width = ((right - area.left()) - gap * (columns as f32 - 1.0)) / columns as f32;
    let stride = cell_width + gap;
    (0..crate::device::MAX_DEVICES)
        .map(|index| {
            let column = index % columns;
            let row = index / columns;
            let left = area.left() + column as f32 * stride;
            let top = area.top() + row as f32 * (row_height + row_gap);
            let cell_right = if column + 1 == columns {
                right
            } else {
                left + cell_width
            };
            Rect::from_min_max(
                Pos2::new(left, top),
                Pos2::new(cell_right, (top + row_height).min(area.bottom())),
            )
        })
        .collect()
}

/// The five middle bands the roll and the console both take over: from the top of the knob band to the bottom of the
/// step band, at the panel's inset width. No band moves; the top strip, switches and transport stay where they are.
pub fn roll_area(l: &PanelLayout) -> Rect {
    Rect::from_min_max(
        l.knobs.area.min,
        Pos2::new(l.knobs.area.right(), l.steps.bottom()),
    )
}

/// The mixer, in design pixels: one column per device plus a master across the face, and two rows of reverb controls under them.
/// The strips are 234 px tall and the band 136 px, eight pixels apart.
pub const MIXER_STRIP_HEIGHT: f32 = 234.0;
/// The reverb band under the strips.
pub const MIXER_BAND_HEIGHT: f32 = 136.0;
/// The space between the strips and the band, so the two read as sections rather than one field.
const MIXER_GAP: f32 = 8.0;
/// What the mixer scales with: the knob band's design height, derived rather than kept beside it. A stale copy here is invisible —
/// every mixer test derives its unit from the rect it is handed — so the one source is [`KNOB_BAND_HEIGHT`].
const MIXER_UNIT_HEIGHT: f32 = KNOB_BAND_HEIGHT;

/// The two regions of the mixer: the channel strips and the reverb band under them.
pub struct MixerAreas {
    pub strips: Rect,
    pub band: Rect,
}

/// The mixer's two regions, laid out from the band the knob row occupies — the top of the middle bands the mixer takes over.
pub fn mixer_areas(knobs: Rect) -> MixerAreas {
    // One design pixel in window pixels: the ratio of the knob band to its design height. Everything in the mixer is a design
    // measurement, so a window that halves the face halves the mixer with it.
    let unit = knobs.height() / MIXER_UNIT_HEIGHT;
    let strips = Rect::from_min_max(
        knobs.min,
        Pos2::new(knobs.right(), knobs.top() + MIXER_STRIP_HEIGHT * unit),
    );
    let band = Rect::from_min_max(
        Pos2::new(knobs.left(), strips.bottom() + MIXER_GAP * unit),
        Pos2::new(
            knobs.right(),
            strips.bottom() + (MIXER_GAP + MIXER_BAND_HEIGHT) * unit,
        ),
    );
    MixerAreas { strips, band }
}

/// One console column in window pixels: the strip area shared evenly between `MAX_DEVICES` channels and the master,
/// with `MAX_DEVICES` gaps between them — derived, so the column follows the rack's capacity.
///
/// At eight devices and the design width that is nine columns of 100 design px; a rack with fewer devices keeps the
/// same column boxes, so the console is always `MAX_DEVICES` channels wide and the master stays at the right wall.
pub fn mixer_column_width(area: Rect) -> f32 {
    let unit = area.height() / MIXER_STRIP_HEIGHT;
    let design_width = area.width() / unit;
    let column = (design_width - crate::device::MAX_DEVICES as f32 * theme::GAP)
        / (crate::device::MAX_DEVICES + 1) as f32;
    column * unit
}

/// One cell per device, left to right, each the derived column width — **never stretched**.
///
/// A rack of one, two or three keeps the width `MAX_DEVICES + 1` columns need and leaves the dark face at the right of the last
/// strip: a console with unused channels, which is what it is. A single strip stretched to the wall would be a different instrument.
pub fn mixer_strip_cells(area: Rect, count: usize) -> Vec<Rect> {
    let unit = area.height() / MIXER_STRIP_HEIGHT;
    let column = mixer_column_width(area);
    let gap = theme::GAP * unit;
    (0..count)
        .map(|index| {
            let left = area.left() + index as f32 * (column + gap);
            Rect::from_min_max(
                Pos2::new(left, area.top()),
                Pos2::new(left + column, area.bottom()),
            )
        })
        .collect()
}

/// The master's column, pinned to the panel's right wall whatever the rack holds.
pub fn master_cell(area: Rect) -> Rect {
    let column = mixer_column_width(area);
    Rect::from_min_max(Pos2::new(area.right() - column, area.top()), area.max)
}

/// The `+` key at the strip's right wall: full height and `STRIP_ADD_WIDTH` design pixels wide, scaled with the band.
pub fn strip_add_rect(area: Rect) -> Rect {
    let unit = area.height() / STRIP_BAND_HEIGHT;
    Rect::from_min_max(
        Pos2::new(area.right() - STRIP_ADD_WIDTH * unit, area.top()),
        Pos2::new(area.right(), area.bottom()),
    )
}

/// `count` equal cells across `area`, `theme::GAP` apart.
pub fn knob_cells(area: Rect, count: usize) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let gap = theme::GAP;
    let cell_width = (area.width() - gap * (count as f32 - 1.0)) / count as f32;
    let stride = cell_width + gap;
    (0..count)
        .map(|i| {
            let left = area.left() + i as f32 * stride;
            // The last cell snaps to the row's right edge: float rounding must never leave a cell a
            // fraction of a pixel outside the band it belongs to.
            let right = if i + 1 == count {
                area.right()
            } else {
                left + cell_width
            };
            Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(right, area.bottom()))
        })
        .collect()
}

/// The patch select's cell: the open middle of the shared performance row, between the left cluster and the
/// `RANDOM` box. Three full-width ADSR/LFO boxes leave no room for it in the box row, so it sits in the gap the
/// performance row already has; no shared control moves.
pub fn patch_cell(perform: Rect) -> Rect {
    let cells = perform_cells(perform);
    let left_end = cells[PERFORM_COUNT - 1].right();
    let box_left = perform.right() - boxed::column_width(perform.width());
    let right_start = box_left.max(left_end);
    let unit = (perform.height() / PERFORM_ROW_HEIGHT).max(0.0);
    let width = (PATCH_WIDTH * unit).min((right_start - left_end).max(0.0));
    let height = (BUTTON_HEIGHT * unit).min(perform.height());
    Rect::from_center_size(
        Pos2::new((left_end + right_start) * 0.5, perform.center().y),
        egui::vec2(width, height),
    )
}
/// A centred key rect inside a cell of a row whose design band is `design_band_height`: keys share the transport
/// row's 44 design-px height at every scale.
pub fn control_rect_in(cell: Rect, design_band_height: f32) -> Rect {
    let height = if design_band_height > 0.0 {
        (cell.height() * (BUTTON_HEIGHT / design_band_height)).min(cell.height())
    } else {
        cell.height()
    };
    Rect::from_center_size(cell.center(), egui::vec2(cell.width(), height))
}

/// The drawable/hit rect of a rectangular control inside a group or performance cell (44 of 62 design pixels).
/// Dial cells pass the full cell to [`super::knob::small_face`]; keys and outlines use this rect.
pub fn control_rect(cell: Rect) -> Rect {
    control_rect_in(cell, PERFORM_ROW_HEIGHT)
}

/// The performance band's two rows: the shared row on the **bottom**, and the row above it.
///
/// The shared row is the bottom one on every face, because the player reads a shared button by its place: `SHUFFLE` must be
/// where `SHUFFLE` was whichever machine is on the panel. The row above carries the faces' own keys and the CHOPPER's
/// `RESET`, left of the `RANDOM` box.
pub struct PerformRows {
    pub top: Rect,
    pub shared: Rect,
}

/// Split the performance band into its two rows: the shared row keeps its 62 design px at the bottom and the upper row
/// takes the remaining 44 px of the 112 px band above the gap.
///
/// Both vertical measurements are design pixels scaled by the band's own unit (`area.height() / PERFORM_BAND_HEIGHT`),
/// not raw window pixels, so the split holds at 0.65×, 1.0× and 1.6×. The shared row snaps to the band's own bottom so
/// float rounding cannot leave it a fraction of a pixel outside it.
pub fn perform_rows(area: Rect) -> PerformRows {
    let unit = (area.height() / PERFORM_BAND_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let shared_height = (PERFORM_ROW_HEIGHT * unit).min(area.height());
    let shared_top = (area.bottom() - shared_height).max(area.top());
    let top_bottom = (shared_top - gap).max(area.top());
    PerformRows {
        top: Rect::from_min_max(
            area.min,
            Pos2::new(area.right(), top_bottom.min(area.bottom())),
        ),
        shared: Rect::from_min_max(
            Pos2::new(area.left(), shared_top),
            Pos2::new(area.right(), area.bottom()),
        ),
    }
}

/// The three equal box columns across `area`, matching the knob band's `ADSR` / `LFO1` / `LFO2` placement.
pub fn box_columns(area: Rect) -> [Rect; 3] {
    let width = boxed::column_width(area.width()).min(area.width());
    std::array::from_fn(|index| {
        let left = area.left() + index as f32 * (width + theme::GAP);
        Rect::from_min_size(
            Pos2::new(left, area.top()),
            egui::vec2(width, area.height()),
        )
    })
}

/// The performance row's left cluster: octave down, readout, octave up, clear and shuffle, hung off the left wall.
///
/// Cells are full row height so the small face can centre its 42 px dial and 10 px caption; keys draw in
/// [`control_rect`]'s 44 px middle. The right side of the row is the face's own middle and the `RANDOM` box.
pub fn perform_cells(area: Rect) -> Vec<Rect> {
    let unit = (area.height() / PERFORM_ROW_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let roomy = area.height() * PERFORM_CELL_WIDTH;
    let squeeze = (area.width() - gap * (PERFORM_COUNT as f32 + 2.0)) / PERFORM_COUNT as f32;
    let width = roomy.min(squeeze).max(0.0);
    let stride = width + gap;

    (0..PERFORM_COUNT)
        .map(|index| {
            let left = area.left() + index as f32 * stride;
            Rect::from_min_max(
                Pos2::new(left, area.top()),
                Pos2::new(left + width, area.bottom()),
            )
        })
        .collect()
}

/// One keycap cell per step of the bar, across the step band: twelve keys at `1/8T`, sixteen at `1/16`, thirty-two at
/// `1/32`. The count is the pattern's, never a constant here — the row is the bar, whatever grid the bar is on.
pub fn step_cells(area: Rect, count: usize) -> Vec<Rect> {
    knob_cells(area, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::pattern::Grid;
    use egui::Vec2;

    /// The window grown by half a pixel: the tolerance for float error in a region that must merely *fit*.
    fn expand_rect(size: Vec2) -> Rect {
        Rect::from_min_size(Pos2::ZERO, size).expand(0.51)
    }

    #[test]
    fn regions_are_ordered_and_do_not_overlap() {
        for size in [
            egui::vec2(500.0, 300.0),
            theme::DESIGN_SIZE,
            egui::vec2(1600.0, 900.0),
        ] {
            let l = layout(Rect::from_min_size(Pos2::ZERO, size));
            assert!(l.top.bottom() <= l.knobs.area.top() + 0.01);
            assert!(l.knobs.area.bottom() <= l.perform.area.top() + 0.01);
            assert!(l.perform.area.bottom() <= l.steps.top() + 0.01);
            assert!(l.steps.bottom() <= l.switches.top() + 0.01);
            assert!(l.switches.bottom() <= l.transport.top() + 0.01);
            for r in [
                l.top,
                l.knobs.area,
                l.perform.area,
                l.steps,
                l.switches,
                l.transport,
            ] {
                assert!(
                    expand_rect(size).contains_rect(r),
                    "region escapes the window: {r:?}"
                );
            }
        }
    }

    #[test]
    fn every_band_sits_inside_the_frame_lines() {
        // The silkscreen frame is inset from the panel, and everything drawn on the face must stay inside it. The
        // transport row bled past the bottom line for a round because the panel grew for the performance row and the
        // last band was still measured against the old height; this is the guard that would have caught it.
        for size in [
            egui::vec2(500.0, 340.0),
            theme::DESIGN_SIZE,
            egui::vec2(1600.0, 1040.0),
        ] {
            let l = layout(Rect::from_min_size(Pos2::ZERO, size));
            let [_, inner] = crate::ui::panel::frame_lines(l.panel);
            for (name, band) in [
                ("top", l.top),
                ("knobs", l.knobs.area),
                ("perform", l.perform.area),
                ("steps", l.steps),
                ("switches", l.switches),
                ("transport", l.transport),
            ] {
                assert!(
                    inner.contains_rect(band),
                    "{name} bleeds past the frame: {band:?} vs {inner:?}"
                );
            }
        }
    }

    #[test]
    fn the_performance_row_sits_between_the_knobs_and_the_steps() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        assert_eq!(l.perform.cells.len(), PERFORM_COUNT);
        assert!(l.perform.area.top() >= l.knobs.area.bottom());
        assert!(l.perform.area.bottom() <= l.steps.top());
        for cell in &l.perform.cells {
            assert!(l.perform.area.contains_rect(*cell));
            // Tall enough to hold a knob and its caption at 1x.
            assert!(cell.height() >= 40.0, "row too shallow: {}", cell.height());
        }
        // The step keys are the step band's full height, and deep enough for a note and its number to read: phase 15 took 24 px from
        // them to pay for the performance band's second row (the player's call), so this is a floor rather than the old 104.
        let keys = step_cells(l.steps, Grid::Sixteenth.steps_per_bar());
        assert!((keys[0].height() - l.steps.height()).abs() < 0.01);
        assert!(
            keys[0].height() >= 70.0,
            "step keys too shallow to read: {}",
            keys[0].height()
        );
    }

    #[test]
    fn the_performance_row_is_a_five_cell_left_cluster_beside_the_random_box() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        assert_eq!(l.perform.cells.len(), PERFORM_COUNT);
        assert_eq!(PERFORM_COUNT, 5);

        for pair in l.perform.cells.windows(2) {
            assert!(
                (pair[1].left() - pair[0].right() - theme::GAP).abs() < 0.01,
                "left-cluster cells are one gap apart: {pair:?}"
            );
        }
        assert!((l.perform.cells[0].left() - l.perform.area.left()).abs() < 0.01);
        for cell in &l.perform.cells {
            assert!(l.perform.area.contains_rect(*cell));
        }
        let width = l.perform.cells[0].width();
        assert!(
            l.perform
                .cells
                .iter()
                .all(|cell| (cell.width() - width).abs() < 0.5)
        );
        // A cluster is a knob's worth of room, not a third of the panel each.
        assert!(width < l.perform.area.width() / 4.0);

        let box_rect = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
        assert!(
            (box_rect.outer.width() - 312.0).abs() < 0.01,
            "RANDOM box width at design: {}",
            box_rect.outer.width()
        );
        assert!(
            (box_rect.outer.height() - 112.0).abs() < 0.01,
            "RANDOM box height at design: {}",
            box_rect.outer.height()
        );
        assert!(
            (box_rect.outer.left() - 652.0).abs() < 0.01,
            "RANDOM box left edge at design: {}",
            box_rect.outer.left()
        );
        assert!((box_rect.outer.right() - l.perform.area.right()).abs() < 0.01);
        assert!((box_rect.outer.top() - l.perform_top.top()).abs() < 0.01);
        assert!((box_rect.outer.bottom() - l.perform.area.bottom()).abs() < 0.01);
        assert!(
            l.perform.cells[PERFORM_COUNT - 1].right() < box_rect.outer.left(),
            "the left cluster is clear of the RANDOM box"
        );

        let patch = patch_cell(l.perform.area);
        assert!((patch.height() - 44.0).abs() < 0.01);
        assert!((patch.center().y - l.perform.area.center().y).abs() < 0.01);
        assert!(patch.left() > l.perform.cells[PERFORM_COUNT - 1].right());
        assert!(patch.right() < box_rect.outer.left());
        assert!(l.perform.area.contains_rect(patch));
        for cell in &l.perform.cells {
            assert!(!cell.intersects(patch));
        }
        assert!(!box_rect.outer.intersects(patch));
    }
    #[test]
    fn seven_knobs_are_evenly_spaced_and_sixteen_keys_fit() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        assert_eq!(l.knobs.cells.len(), 7);
        let widths: Vec<f32> = l.knobs.cells.iter().map(|r| r.width()).collect();
        let first = widths[0];
        assert!(
            widths.iter().all(|w| (w - first).abs() < 0.5),
            "uneven knobs: {widths:?}"
        );
        for pair in l.knobs.cells.windows(2) {
            assert!(pair[0].right() <= pair[1].left());
        }
        let keys = step_cells(l.steps, Grid::Sixteenth.steps_per_bar());
        assert_eq!(keys.len(), 16);
        assert!(keys.iter().all(|k| k.width() > 12.0 && k.height() > 20.0));
        for pair in keys.windows(2) {
            assert!(
                (pair[1].left() - pair[0].left() - (keys[1].left() - keys[0].left())).abs() < 0.5
            );
        }
    }

    /// The row is the bar: whatever count the pattern says, the band is divided into that many keys — twelve for
    /// eighth-triplets, thirty-two for thirty-seconds. A count of zero is a bar with no steps, so no keys at all.
    #[test]
    fn the_step_row_is_as_long_as_the_bar_it_draws() {
        let area = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE)).steps;
        for count in [12, 16, 32] {
            let cells = step_cells(area, count);
            assert_eq!(cells.len(), count, "{count} steps");
            for (index, cell) in cells.iter().enumerate() {
                assert!(
                    area.contains_rect(*cell),
                    "cell {index} of {count} escapes the band: {cell:?}"
                );
                if index > 0 {
                    assert!(
                        cells[index - 1].right() <= cell.left(),
                        "cell {index} of {count} is out of order"
                    );
                }
            }
        }
        assert!(step_cells(area, 0).is_empty(), "no steps, no keys");
    }

    /// The console is `MAX_DEVICES + 1` columns with `MAX_DEVICES` gaps, derived across the strip area, and the master
    /// takes the last column pinned to the right wall.
    #[test]
    fn mixer_columns_are_derived_from_max_devices() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let l = layout(window);
            let areas = mixer_areas(l.knobs.area);
            let unit = areas.strips.height() / MIXER_STRIP_HEIGHT;
            let max = crate::device::MAX_DEVICES;
            let expected =
                (areas.strips.width() / unit - max as f32 * theme::GAP) / (max + 1) as f32;
            let column = mixer_column_width(areas.strips);
            assert!(
                (column - expected * unit).abs() < 0.01,
                "column {} is not the derived {expected} design px",
                column / unit
            );
            let cells = mixer_strip_cells(areas.strips, max);
            assert_eq!(cells.len(), max);
            assert!((cells[0].left() - areas.strips.left()).abs() < 0.01);
            for pair in cells.windows(2) {
                assert!(
                    (pair[1].left() - pair[0].right() - theme::GAP * unit).abs() < 0.01,
                    "columns are one gap apart: {pair:?}"
                );
            }
            let master = master_cell(areas.strips);
            assert!(
                (master.left() - cells[max - 1].right() - theme::GAP * unit).abs() < 0.01,
                "the master is one gap right of the last channel"
            );
            assert!((master.width() - column).abs() < 0.01);
            assert!((master.right() - areas.strips.right()).abs() < 0.01);
        }
    }

    #[test]
    fn the_panel_keeps_its_aspect_and_scales_within_bounds() {
        assert!((scale(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE)) - 1.0).abs() < 0.01);
        assert!(scale(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))) >= 0.65);
        assert!(scale(Rect::from_min_size(Pos2::ZERO, egui::vec2(4000.0, 3000.0))) <= 1.6);
        let r = design_rect(Rect::from_min_size(Pos2::ZERO, egui::vec2(1600.0, 900.0)));
        assert!((r.width() / r.height() - 980.0 / 670.0).abs() < 0.01);
    }
}

#[cfg(test)]
mod strip_tests {
    use super::*;

    #[test]
    fn the_strip_sits_above_the_top_strip_and_the_bands_still_end_at_644() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0));
        let l = layout(window);
        assert!(l.strip.top() < l.top.top(), "the strip is the first band");
        assert!(
            (l.strip.height() - 62.0).abs() < 1.0,
            "the strip is 62 design px: {}",
            l.strip.height()
        );
        // The strip grew to two 30 px rows, the knob band settled at 164 (102 tone + 6 gap + 56 boxes) and the
        // performance band at 112 (44 top + 6 gap + 62 shared). Steps, switches and transport are unchanged, and the
        // face still ends where it ended.
        for (band, height) in [
            (l.top, 56.0),
            (l.knobs.area, 164.0),
            (l.perform_top, 44.0),
            (l.perform.area, 62.0),
            (l.steps, 80.0),
            (l.switches, 54.0),
            (l.transport, 44.0),
        ] {
            assert!(
                (band.height() - height).abs() < 1.5,
                "a band changed height: {} vs {height}",
                band.height()
            );
        }
        assert!(
            (l.transport.bottom() - l.panel.top() - 644.0).abs() < 1.5,
            "the bands and their gaps still end at 644: {}",
            l.transport.bottom() - l.panel.top()
        );
        assert!(
            l.transport.bottom() < l.panel.bottom(),
            "the bottom margin survives"
        );
    }

    #[test]
    fn the_six_bands_sit_at_their_design_pixel_positions() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0));
        let l = layout(window);
        let top = l.panel.top();
        for (name, band, design_top, design_bottom) in [
            ("top", l.top, 78.0, 134.0),
            ("knobs", l.knobs.area, 146.0, 310.0),
            ("perform", l.perform_top.union(l.perform.area), 322.0, 434.0),
            ("steps", l.steps, 444.0, 524.0),
            ("switches", l.switches, 536.0, 590.0),
            ("transport", l.transport, 600.0, 644.0),
        ] {
            assert!(
                (band.top() - top - design_top).abs() < 0.01
                    && (band.bottom() - top - design_bottom).abs() < 0.01,
                "{name} band sits at {:.1}..{:.1}, not {design_top}..{design_bottom}",
                band.top() - top,
                band.bottom() - top
            );
        }
        assert!((KNOB_BAND_HEIGHT - 164.0).abs() < 0.01);
        assert!((PERFORM_BAND_HEIGHT - 112.0).abs() < 0.01);
        assert!((PERFORM_TOP_ROW_HEIGHT - 44.0).abs() < 0.01);
        assert!((PERFORM_ROW_HEIGHT - 62.0).abs() < 0.01);
    }

    #[test]
    fn the_strip_is_eight_slots_in_two_rows_and_one_add_key() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0) * scale);
            let l = layout(window);
            let cells = strip_cells(l.strip);
            assert_eq!(cells.len(), crate::device::MAX_DEVICES);
            let columns = crate::device::MAX_DEVICES.div_ceil(STRIP_ROWS);
            let add = strip_add_rect(l.strip);
            assert!(cells.iter().all(|cell| l.strip.contains_rect(*cell)));
            for (index, cell) in cells.iter().enumerate() {
                let column = index % columns;
                let row = index / columns;
                assert_eq!(column, index % columns);
                assert!(
                    (cell.width() - cells[0].width()).abs() < 0.01,
                    "uneven cells at {scale}x"
                );
                assert!(
                    (cell.height() - cells[0].height()).abs() < 0.01,
                    "uneven rows at {scale}x"
                );
                if column > 0 {
                    assert!(
                        cells[index - 1].right() < cell.left(),
                        "cells in a row do not overlap at {scale}x"
                    );
                }
                if row > 0 {
                    assert!(
                        cell.top() > cells[column].bottom(),
                        "the second row sits below the first at {scale}x"
                    );
                }
                assert!(
                    cell.right() <= add.left(),
                    "the add key is past every cell at {scale}x"
                );
            }
            assert!(
                cells[columns].top() > cells[0].bottom(),
                "slot {columns} starts the bottom row at {scale}x"
            );
            assert!(
                (add.height() - l.strip.height()).abs() < 0.01,
                "the add key is the band's full height"
            );
            assert!(
                (add.width() - STRIP_ADD_WIDTH * l.strip.height() / STRIP_BAND_HEIGHT).abs() < 0.01,
                "the add key scales with the band at {scale}x"
            );
        }
    }

    #[test]
    fn the_performance_band_keeps_its_shared_row_at_62_design_px() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0) * scale);
            let l = layout(window);
            let rows = perform_rows(l.perform_top.union(l.perform.area));
            assert!(
                (rows.shared.height() - PERFORM_ROW_HEIGHT * scale).abs() < 0.05,
                "shared row at {scale}x: {}",
                rows.shared.height()
            );
            assert!(
                (rows.top.height() - PERFORM_TOP_ROW_HEIGHT * scale).abs() < 0.05,
                "top row at {scale}x: {}",
                rows.top.height()
            );
            assert!(
                (rows.shared.top() - rows.top.bottom() - theme::GAP * scale).abs() < 0.05,
                "rows one gap apart at {scale}x"
            );
            assert!((rows.shared.bottom() - l.perform.area.bottom()).abs() < 0.01);
        }
    }
}

#[cfg(test)]
mod alignment_tests {
    use super::*;
    use crate::ui::knob;
    use crate::ui::perform::{self, Perform};
    use crate::ui::sampler_panel::LfoControl;

    #[test]
    fn the_patch_select_sits_between_the_performance_clusters() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let cells = perform_cells(l.perform.area);
        let left_end = cells[PERFORM_COUNT - 1].right();
        let box_rect = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
        let right_start = box_rect.outer.left();
        let patch = patch_cell(l.perform.area);
        assert!(
            patch.left() > left_end + 0.01,
            "patch select overlaps left cluster"
        );
        assert!(
            patch.right() < right_start - 0.01,
            "patch select overlaps the RANDOM box"
        );
        assert!(!patch.intersects(box_rect.outer));
        assert!((patch.height() - 44.0).abs() < 0.01);
        assert!((patch.center().y - l.perform.area.center().y).abs() < 0.01);
        assert!(l.perform.area.contains_rect(patch));
        // Every shared control keeps its cell; the patch select sits in the gap none of them occupy.
        assert!(
            cells.iter().all(|cell| !cell.intersects(patch)),
            "patch select overlaps a performance control"
        );
    }

    #[test]
    fn the_adsr_and_lfo_boxes_share_one_effect_sized_row() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let rows = knob_rows(l.knobs.area);
        let boxes = [rows.env.area, rows.lfo[0].area, rows.lfo[1].area];
        for (index, cell) in boxes.into_iter().enumerate() {
            assert!((cell.width() - 312.0).abs() < 0.01, "box {index} width");
            assert!((cell.height() - 56.0).abs() < 0.01, "box {index} height");
            assert!(
                (cell.top() - (rows.tone.area.bottom() + theme::GAP)).abs() < 0.01,
                "box row starts one gap under the tone row"
            );
            assert!(
                (l.knobs.area.bottom() - cell.bottom()).abs() < 0.01,
                "box row fills the knob band's bottom exactly"
            );
            assert!(l.knobs.area.contains_rect(cell));
        }
        assert!((boxes[0].left() - l.knobs.area.left()).abs() < 0.01);
        assert!((boxes[1].left() - boxes[0].right() - theme::GAP).abs() < 0.01);
        assert!((boxes[2].left() - boxes[1].right() - theme::GAP).abs() < 0.01);
        assert!((boxes[2].right() - l.knobs.area.right()).abs() < 0.01);
        // ADSR is the first box and keeps its four cells.
        let box_rects = crate::ui::boxed::rects(rows.env.area);
        assert_eq!(
            rows.env.cells,
            [
                box_rects.knobs[0],
                box_rects.knobs[1],
                box_rects.knobs[2],
                box_rects.right,
            ]
        );
        assert_eq!(
            rows.lfo[0].cells.len(),
            LfoControl::ALL.len(),
            "one LFO row's control list"
        );
    }

    #[test]
    fn the_lfo_cells_map_from_their_boxes() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let rows = knob_rows(l.knobs.area);
        for (lfo, row) in rows.lfo.iter().enumerate() {
            let box_rects = crate::ui::boxed::rects(row.area);
            let cell = |which: LfoControl| row.cells[which.index()];
            assert_eq!(cell(LfoControl::Shape), box_rects.extras[0], "LFO {lfo}");
            assert_eq!(cell(LfoControl::Dest), box_rects.extras[1], "LFO {lfo}");
            assert_eq!(cell(LfoControl::Rate), box_rects.knobs[0], "LFO {lfo}");
            assert_eq!(cell(LfoControl::Depth), box_rects.knobs[1], "LFO {lfo}");
            assert_eq!(cell(LfoControl::Retrig), box_rects.knobs[2], "LFO {lfo}");
            assert_eq!(cell(LfoControl::On), box_rects.key, "LFO {lfo}");
            assert!(
                cell(LfoControl::Shape) != box_rects.keys[0]
                    && cell(LfoControl::Dest) != box_rects.keys[1],
                "the LFO keys no longer use the stacked right column"
            );
            assert!(cell(LfoControl::Shape).center().x < cell(LfoControl::Dest).center().x);
            assert!(cell(LfoControl::Rate).center().x < cell(LfoControl::Depth).center().x);
            assert!(cell(LfoControl::Depth).center().x < cell(LfoControl::Retrig).center().x);
            assert!(cell(LfoControl::Retrig).right() < cell(LfoControl::On).left());
            for which in LfoControl::ALL {
                assert!(row.area.contains_rect(cell(which)));
                assert!(box_rects.inner.contains_rect(cell(which)));
                assert!(l.knobs.area.contains_rect(cell(which)));
            }
        }
    }

    #[test]
    fn the_lfo_cells_fit_their_box_at_every_scale() {
        for factor in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
            let l = layout(window);
            let rows = knob_rows(l.knobs.area);
            for row in &rows.lfo {
                let box_rects = crate::ui::boxed::rects(row.area);
                assert_eq!(row.cells.len(), LfoControl::ALL.len());
                for which in LfoControl::ALL {
                    let cell = row.cells[which.index()];
                    assert!(row.area.contains_rect(cell), "{which:?} at {factor}x");
                    assert!(
                        box_rects.inner.contains_rect(cell),
                        "{which:?} escapes the box at {factor}x: {cell:?} in {:?}",
                        box_rects.inner
                    );
                }
            }
        }
    }

    #[test]
    fn the_performance_keys_are_44px_and_dials_stay_42px() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let box_rect = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
        for cell in [
            perform::cell(l.perform.area, Perform::Shuffle),
            box_rect.density,
            box_rect.scale,
        ] {
            let face = knob::small_face(cell, l.knobs.area.height(), 1.0);
            assert!(
                (face.diameter - 42.0).abs() < 0.01,
                "small dial diameter: {}",
                face.diameter
            );
            assert!((control_rect(cell).height() - 44.0).abs() < 0.01);
        }
        for cell in [
            perform::cell(l.perform.area, Perform::OctaveDown),
            perform::cell(l.perform.area, Perform::OctaveReadout),
            perform::cell(l.perform.area, Perform::OctaveUp),
            perform::cell(l.perform.area, Perform::Clear),
        ] {
            assert!(
                (control_rect(cell).height() - 44.0).abs() < 0.01,
                "key height: {}",
                control_rect(cell).height()
            );
        }
        assert!(
            (box_rect.now.height() - box_rect.repeat_random.height()).abs() < 0.01,
            "NOW is the same height as REPEAT RANDOM: {} vs {}",
            box_rect.now.height(),
            box_rect.repeat_random.height()
        );
        assert_eq!(
            Perform::ALL,
            [
                Perform::OctaveDown,
                Perform::OctaveReadout,
                Perform::OctaveUp,
                Perform::Clear,
                Perform::Shuffle
            ]
        );
    }

    #[test]
    fn the_random_box_aligns_with_the_band_and_the_lfo_row_at_every_scale() {
        for factor in [0.5, 0.65, 1.0, 1.6, 2.0] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
            let l = layout(window);
            let b = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
            let rows = knob_rows(l.knobs.area);
            assert!(
                (b.outer.width() - rows.lfo[0].area.width()).abs() < 0.01,
                "RANDOM box is not one LFO box wide at {factor}x"
            );
            assert!((b.outer.right() - l.perform.area.right()).abs() < 0.01);
            assert!((b.outer.top() - l.perform_top.top()).abs() < 0.01);
            assert!((b.outer.bottom() - l.perform.area.bottom()).abs() < 0.01);
            for top_cell in [b.repeat_random, b.bars] {
                assert!(
                    l.perform_top.union(l.perform.area).contains_rect(top_cell),
                    "top-row cell escapes the performance band at {factor}x"
                );
                assert!(
                    (top_cell.top() - b.outer.top() - boxed::DIAL_INSET * factor).abs() < 0.01,
                    "top-row cell is not on the LFO dial inset at {factor}x"
                );
                assert!(
                    (top_cell.height() - boxed::DIAL_BAND_HEIGHT * factor).abs() < 0.01,
                    "top-row cell is not the LFO dial band height at {factor}x"
                );
                assert!(
                    top_cell.bottom() <= l.perform.area.top() + 0.01,
                    "top-row cell reaches the shared row at {factor}x"
                );
            }
            for cell in [b.now, b.density, b.scale] {
                assert!(
                    l.perform.area.contains_rect(cell),
                    "bottom row cell escapes the shared row at {factor}x: {cell:?}"
                );
            }
            let widths = [b.now.width(), b.density.width(), b.scale.width()];
            assert!(
                (widths[0] - widths[1]).abs() < 0.01 && (widths[1] - widths[2]).abs() < 0.01,
                "the bottom row cells are not equal width at {factor}x: {widths:?}"
            );
            let gaps = [
                b.density.left() - b.now.right(),
                b.scale.left() - b.density.right(),
            ];
            assert!(
                (gaps[0] - gaps[1]).abs() < 0.01,
                "bottom-row cells are not evenly spaced at {factor}x: {gaps:?}"
            );
            assert!(
                (b.now.left() - b.repeat_random.left()).abs() < 0.001,
                "the bottom row starts under REPEAT RANDOM at {factor}x: {} vs {}",
                b.now.left(),
                b.repeat_random.left()
            );
            assert!(
                (b.scale.right() - b.bars.right()).abs() < 0.01,
                "the bottom row ends at the BARS wall at {factor}x"
            );
            assert!(
                (b.now.height() - b.repeat_random.height()).abs() < 0.01,
                "NOW is the same height as REPEAT RANDOM at {factor}x"
            );
            assert!(
                (b.now.center().y - l.perform.area.center().y).abs() < 0.01,
                "NOW is centred in the bottom row at {factor}x"
            );
        }
    }

    #[test]
    fn tone_dials_fit_their_cells_at_every_scale() {
        for size in [
            egui::vec2(500.0, 340.0),
            theme::DESIGN_SIZE,
            egui::vec2(1600.0, 1040.0),
        ] {
            let l = layout(Rect::from_min_size(Pos2::ZERO, size));
            let s = scale(Rect::from_min_size(Pos2::ZERO, size));
            for cell in &l.knobs.cells {
                let tone = knob::tone_face_in(*cell, l.knobs.area.height(), s);
                assert!(cell.contains_rect(tone.rect), "{tone:?} escapes {cell:?}");
                assert!(tone.diameter < cell.width());
            }
        }
    }

    #[test]
    fn box_columns_place_three_boxes_under_the_knob_band_columns() {
        for factor in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
            let l = layout(window);
            let band = l.perform_top.union(l.perform.area);
            let columns = box_columns(band);
            let rows = knob_rows(l.knobs.area);
            let boxes = [rows.env.area, rows.lfo[0].area, rows.lfo[1].area];
            for (index, column) in columns.into_iter().enumerate() {
                assert!(
                    (column.left() - boxes[index].left()).abs() < 0.05,
                    "column {index} left at {factor}x"
                );
                assert!(
                    (column.width() - boxes[index].width()).abs() < 0.05,
                    "column {index} width at {factor}x"
                );
                assert!((column.top() - band.top()).abs() < 0.05);
                assert!((column.bottom() - band.bottom()).abs() < 0.05);
            }
            for pair in columns.windows(2) {
                assert!(
                    (pair[1].left() - pair[0].right() - theme::GAP).abs() < 0.05,
                    "columns one gap apart at {factor}x"
                );
                assert!(!pair[0].intersects(pair[1]));
            }
            assert!((columns[2].right() - band.right()).abs() < 0.05);
        }
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let band = l.perform_top.union(l.perform.area);
        let columns = box_columns(band);
        assert!((columns[0].left() - 16.0).abs() < 0.05);
        assert!((columns[1].left() - 334.0).abs() < 0.05);
        assert!((columns[2].left() - 652.0).abs() < 0.05);
        assert!(
            columns
                .iter()
                .all(|column| (column.width() - 312.0).abs() < 0.05)
        );
    }
}
