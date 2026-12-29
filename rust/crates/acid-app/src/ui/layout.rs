//! Panel geometry as pure `Rect` arithmetic — no painting, so it is testable without a window.
//!
//! Five horizontal regions, in the order the sketch stacks them: title bar, knob row, sixteen step keys, performance
//! row, action row. Every band is a fraction of the panel, so the whole face scales as one piece and nothing is ever
//! positioned in absolute pixels.

use acid_core::sampler::LFOS;
use egui::{Pos2, Rect};

use crate::lfo_control::LfoControl;

use super::{boxed, theme};

/// Knobs across the panel: the row is the catalogue, so a knob added there gets a cell instead of being dropped by the
/// drawing loop's `zip`.
pub const KNOB_COUNT: usize = crate::knobs::Knob::ALL.len();
/// Controls in the amp-envelope row under the tone row: the catalogue's length.
pub const AMP_ENV_COUNT: usize = crate::amp_env::AmpEnvControl::ALL.len();
/// Design height of the shared performance row, the bottom row of the band on every face.
pub const PERFORM_ROW_HEIGHT: f32 = 62.0;
/// Design widths of the upper-row cells, in design pixels. The `RANDOM` box derives its top-row cells from these so
/// `REPEAT RANDOM` and `BARS` fit the box.
pub const REPEAT_RANDOM_WIDTH: f32 = 132.0;
pub const BARS_WIDTH: f32 = 100.0;
/// Design height of the upper row above the shared performance row.
pub const PERFORM_TOP_ROW_HEIGHT: f32 = PERFORM_BAND_HEIGHT - PERFORM_ROW_HEIGHT - theme::GAP;
/// Design height of a rectangular key used by [`control_rect_in`].
const BUTTON_HEIGHT: f32 = 44.0;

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
    /// The performance band's bottom row, shared by the three section boxes' main area.
    pub perform: Rect,
    /// The performance band's top row, carrying the faces' upper-row keys and the CHOPPER's `RESET`.
    pub perform_top: Rect,
    pub steps: Rect,
    pub actions: Rect,
}

/// The five bands in **design pixels**, top to bottom: 87..143, 151..315, 409..489, 499..611, 617..649 on a 670-tall
/// panel.
///
/// The strip band above them is 62 design px (two rows) at 21..83. The whole content is inset 10 design px inside the
/// engraved frame and clear of the corner screws: 5 px lower than the original layout, plus 2 px more on the top row.
/// The knob band is 164 (102 tone + 6 gap + 56 effect boxes), the step band is 80 so the keyboard/mini roll ends 10
/// design px above the performance band, the performance band is 112 (44 upper row + 6 gap + 62 shared row) so the
/// `RANDOM` box is exactly two LFO boxes tall and flush with it, and the action band is the 32 px bottom row. The five
/// bands and their gaps end at 649.
///
/// Pixels, not fractions, because this is the source: [`BANDS`] is these over the panel's height, and the heights a face
/// outside this module scales from ([`KNOB_BAND_HEIGHT`], [`PERFORM_BAND_HEIGHT`], [`STEP_BAND_HEIGHT`]) are differences
/// of these pairs. A hand-kept second copy of one of them goes stale silently — the mixer had one, and the drum face's
/// dial band was a *fraction* of the knob band's height, so shortening the band shortened its dials by 18 %.
const BANDS_PX: [(f32, f32); 5] = [
    (87.0, 143.0),
    (151.0, 315.0),
    (409.0, 489.0),
    (499.0, 611.0),
    (617.0, 649.0),
];

/// The panel's design height, which is what the bands are fractions of.
const DESIGN_HEIGHT: f32 = 670.0;

/// The five bands as fractions of the panel height.
const BANDS: [(f32, f32); 5] = [
    (BANDS_PX[0].0 / DESIGN_HEIGHT, BANDS_PX[0].1 / DESIGN_HEIGHT),
    (BANDS_PX[1].0 / DESIGN_HEIGHT, BANDS_PX[1].1 / DESIGN_HEIGHT),
    (BANDS_PX[2].0 / DESIGN_HEIGHT, BANDS_PX[2].1 / DESIGN_HEIGHT),
    (BANDS_PX[3].0 / DESIGN_HEIGHT, BANDS_PX[3].1 / DESIGN_HEIGHT),
    (BANDS_PX[4].0 / DESIGN_HEIGHT, BANDS_PX[4].1 / DESIGN_HEIGHT),
];

/// The knob band's design height: what the mixer scales from, and what caps a dial's diameter at the design size.
pub const KNOB_BAND_HEIGHT: f32 = BANDS_PX[1].1 - BANDS_PX[1].0;

/// Design height of the performance band: a 44 px upper row, the 6 px gap and the 62 px shared row.
pub const PERFORM_BAND_HEIGHT: f32 = BANDS_PX[3].1 - BANDS_PX[3].0;

/// The step band's design height: what a step key's own scale is a fraction of.
pub const STEP_BAND_HEIGHT: f32 = BANDS_PX[2].1 - BANDS_PX[2].0;

/// The action band's design height: the bottom row of seven actions.
pub const ACTION_BAND_HEIGHT: f32 = BANDS_PX[4].1 - BANDS_PX[4].0;

/// The strip band, as fractions of the panel height: the 62 px above the top strip, two 30 px rows and the 2 px gap
/// between them. Its own constant rather than a sixth `BANDS` entry — `BANDS` is the five bands `paint_panel` walks, and a
/// sixth would change what "every band" means to every test that loops over it.
const STRIP_BAND: (f32, f32) = (21.0 / 670.0, 83.0 / 670.0);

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
    let rows = perform_rows(band(3));

    PanelLayout {
        panel,
        strip: band_of(&panel, STRIP_BAND),
        top: band(0),
        knobs: Row {
            area: knobs_area,
            cells: tone.cells,
        },
        perform: rows.shared,
        perform_top: rows.top,
        steps: band(2),
        actions: band(4),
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

/// The three-box band every face shares: the performance band, content width, sitting the gap above the action row
/// and ending six design px above it (y `499..611` at the design size).
///
/// The drum grid and the keyboard/mini roll both end ten design px above this band.
pub fn drum_boxes(l: &PanelLayout) -> Rect {
    l.perform_top.union(l.perform)
}

/// The bands the roll and the timeline take over: from the top of the knob band to the bottom of the step band, at the
/// panel's inset width. It stops above the performance band, so the three boxes stay visible and interactive while the
/// roll is open.
pub fn roll_area(l: &PanelLayout) -> Rect {
    Rect::from_min_max(
        l.knobs.area.min,
        Pos2::new(l.knobs.area.right(), l.steps.bottom()),
    )
}

/// The song face's area: the knob, step and performance bands at the panel inset, ending six design px above the action row.
pub fn timeline_area(l: &PanelLayout) -> Rect {
    Rect::from_min_max(
        l.knobs.area.min,
        Pos2::new(l.knobs.area.right(), drum_boxes(l).bottom()),
    )
}

/// The mini piano roll preview on the roll faces: full content width, from one gap below the knob band to the bottom of
/// the step band (y `325..489` at the design size, 164 design px tall), so its top gap to the effect-box row and its
/// bottom gap to the three performance boxes are the same ten design px. The monophonic step keyboard keeps the shorter
/// [`PanelLayout::steps`] band (`409..489`).
pub fn roll_preview_band(l: &PanelLayout) -> Rect {
    let gap = drum_boxes(l).top() - l.steps.bottom();
    Rect::from_min_max(
        Pos2::new(l.knobs.area.left(), l.knobs.area.bottom() + gap),
        Pos2::new(l.knobs.area.right(), l.steps.bottom()),
    )
}

/// The mixer, in design pixels: one column per device plus a master across the face, and two rows of reverb controls under them.
/// The strips are 322 px tall and the band 136 px, four pixels apart, with the band ending four pixels above the action row.
pub const MIXER_STRIP_HEIGHT: f32 =
    BANDS_PX[4].0 - BANDS_PX[1].0 - MIXER_BAND_HEIGHT - 2.0 * MIXER_GAP;
/// The reverb band under the strips.
pub const MIXER_BAND_HEIGHT: f32 = 136.0;
/// The space between the strips and the band, so the two read as sections rather than one field.
const MIXER_GAP: f32 = 4.0;
/// What the mixer scales with: the knob band's design height, derived rather than kept beside it. A stale copy here is invisible —
/// every mixer test derives its unit from the rect it is handed — so the one source is [`KNOB_BAND_HEIGHT`].
const MIXER_UNIT_HEIGHT: f32 = KNOB_BAND_HEIGHT;

/// The two regions of the mixer: the channel strips and the reverb band under them.
pub struct MixerAreas {
    pub strips: Rect,
    pub band: Rect,
}

impl MixerAreas {
    /// The area the modal effect picker and sidechain card anchor to: the console's strips and band together, so a card is
    /// centred on the console and still fits the smallest window after the band sits above the action row.
    pub fn card_panel(&self) -> Rect {
        self.strips.union(self.band)
    }
}

/// The mixer's two regions, laid out from the panel's bands: the strips start at the knob band's top and end four design px
/// above the band, and the band ends four design px above the action row.
pub fn mixer_areas(l: &PanelLayout) -> MixerAreas {
    let knobs = l.knobs.area;
    // One design pixel in window pixels: the ratio of the knob band to its design height. Everything in the mixer is a design
    // measurement, so a window that halves the face halves the mixer with it.
    let unit = knobs.height() / MIXER_UNIT_HEIGHT;
    let band_bottom = l.actions.top() - MIXER_GAP * unit;
    let band_top = band_bottom - MIXER_BAND_HEIGHT * unit;
    let strips = Rect::from_min_max(
        knobs.min,
        Pos2::new(knobs.right(), band_top - MIXER_GAP * unit),
    );
    let band = Rect::from_min_max(
        Pos2::new(knobs.left(), band_top),
        Pos2::new(knobs.right(), band_bottom),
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

/// A centred key rect inside a cell of a row whose design band is `design_band_height`: keys share the transport
/// row's 44 design-px height at every scale.
fn control_rect_in(cell: Rect, design_band_height: f32) -> Rect {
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
/// The shared row is the bottom one on every face, because the player reads a shared button by its place: the section
/// boxes' bottom rows all sit on it. The row above carries the boxes' dial band and the faces' own keys.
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
            assert!(l.knobs.area.bottom() <= l.steps.top() + 0.01);
            assert!(l.steps.bottom() <= l.perform_top.top() + 0.01);
            assert!(l.perform_top.bottom() <= l.perform.top() + 0.01);
            assert!(l.perform.bottom() <= l.actions.top() + 0.01);
            for r in [l.top, l.knobs.area, l.steps, l.perform, l.actions] {
                assert!(
                    expand_rect(size).contains_rect(r),
                    "region escapes the window: {r:?}"
                );
            }
        }
    }

    #[test]
    fn every_band_sits_inside_the_frame_lines() {
        // The silkscreen frame is inset from the panel, and everything drawn on the face must stay inside it. A bottom
        // band once bled past the bottom line because the panel grew for the performance row and the last band was still
        // measured against the old height; this is the guard that would have caught it.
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
                ("steps", l.steps),
                ("perform", l.perform),
                ("actions", l.actions),
            ] {
                assert!(
                    inner.contains_rect(band),
                    "{name} bleeds past the frame: {band:?} vs {inner:?}"
                );
            }
        }
    }

    #[test]
    fn the_performance_row_sits_between_the_steps_and_the_actions() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        assert!((l.perform.height() - PERFORM_ROW_HEIGHT).abs() < 0.01);
        assert!(l.perform.top() >= l.steps.bottom());
        assert!(l.perform.bottom() <= l.actions.top());
        // The step keys are the step band's full height, and deep enough for a note and its number to read.
        let keys = step_cells(l.steps, Grid::Sixteenth.steps_per_bar());
        assert!((keys[0].height() - l.steps.height()).abs() < 0.01);
        assert!(
            keys[0].height() >= 70.0,
            "step keys too shallow to read: {}",
            keys[0].height()
        );
        assert!(
            (l.steps.bottom() - drum_boxes(&l).top() + 10.0).abs() < 0.01,
            "the step band ends 10 design px above the three boxes: {} vs {}",
            l.steps.bottom(),
            drum_boxes(&l).top()
        );
    }

    #[test]
    fn the_performance_row_is_the_shared_bottom_row_of_the_three_sections() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let band = l.perform_top.union(l.perform);
        assert_eq!(band, drum_boxes(&l), "the boxes share the performance band");
        let rows = perform_rows(band);
        assert_eq!(l.perform, rows.shared);
        assert!(
            (rows.shared.top() - l.perform_top.bottom() - theme::GAP).abs() < 0.01,
            "the top and shared rows are one gap apart"
        );
        let columns = box_columns(band);
        let sections = [
            crate::ui::device_box::layout(&l).outer,
            crate::ui::pattern_box::layout(&l, crate::device::DeviceKind::Acid).outer,
            crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid).outer,
        ];
        for (column, section) in columns.into_iter().zip(sections) {
            assert!(
                column.contains_rect(section),
                "a section escapes its column: {section:?} vs {column:?}"
            );
        }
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
        assert!((box_rect.outer.right() - l.perform.right()).abs() < 0.01);
        assert!((box_rect.outer.top() - l.perform_top.top()).abs() < 0.01);
        assert!((box_rect.outer.bottom() - l.perform.bottom()).abs() < 0.01);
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
            let areas = mixer_areas(&l);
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
    fn the_drum_boxes_band_is_112_high_at_499_to_611_and_clears_the_action_row() {
        for factor in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
            let l = layout(window);
            let band = drum_boxes(&l);
            assert_eq!(
                band,
                l.perform_top.union(l.perform),
                "the boxes band is the performance band at {factor}x"
            );
            assert!(
                (band.height() - PERFORM_BAND_HEIGHT * factor).abs() < 0.05,
                "drum boxes height at {factor}x: {}",
                band.height()
            );
            assert!(
                (band.top() - l.steps.bottom() - 10.0 * factor).abs() < 0.05,
                "the boxes sit 10 design px under the steps at {factor}x"
            );
            assert!(
                ((band.top() - l.panel.top()) / factor - 499.0).abs() < 0.5,
                "drum boxes top at {factor}x: {}",
                (band.top() - l.panel.top()) / factor
            );
            assert!(
                ((band.bottom() - l.panel.top()) / factor - 611.0).abs() < 0.5,
                "drum boxes bottom at {factor}x: {}",
                (band.bottom() - l.panel.top()) / factor
            );
            assert!((band.left() - l.actions.left()).abs() < 0.01);
            assert!((band.right() - l.actions.right()).abs() < 0.01);
            assert!(!band.intersects(l.actions));
            assert!(band.top() > l.steps.top());
            let columns = box_columns(band);
            assert!(
                columns
                    .iter()
                    .all(|column| (column.width() - columns[0].width()).abs() < 0.01),
                "drum columns are equal width at {factor}x"
            );
            if (factor - 1.0).abs() < 0.001 {
                assert!(
                    columns
                        .iter()
                        .all(|column| (column.width() - 312.0).abs() < 0.05),
                    "drum columns are 312 design px wide at the design size"
                );
            }
        }
    }

    #[test]
    fn the_actions_band_is_32px_high_and_ends_at_649_at_every_scale() {
        for scale in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * scale);
            let l = layout(window);
            assert!(
                (l.actions.height() - ACTION_BAND_HEIGHT * scale).abs() < 0.05,
                "actions band at {scale}x: {}",
                l.actions.height()
            );
            assert!(
                ((l.actions.bottom() - l.panel.top()) / scale - 649.0).abs() < 0.5,
                "actions band ends at 649 at {scale}x: {}",
                (l.actions.bottom() - l.panel.top()) / scale
            );
            assert!((l.actions.left() - l.panel.left() - 16.0 * scale).abs() < 0.5);
            assert!((l.actions.right() - l.panel.right() + 16.0 * scale).abs() < 0.5);
            assert!((ACTION_BAND_HEIGHT - 32.0).abs() < 0.01);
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
    fn the_strip_sits_above_the_top_strip_and_the_bands_still_end_at_649() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0));
        let l = layout(window);
        assert!(l.strip.top() < l.top.top(), "the strip is the first band");
        assert!(
            (l.strip.height() - 62.0).abs() < 1.0,
            "the strip is 62 design px: {}",
            l.strip.height()
        );
        // The strip grew to two 30 px rows, the knob band settled at 164 (102 tone + 6 gap + 56 boxes), the step band
        // at 80, the performance band at 112 (44 top + 6 gap + 62 shared) and the action band at 32; the face still
        // ends where it ended.
        for (band, height) in [
            (l.top, 56.0),
            (l.knobs.area, 164.0),
            (l.steps, 80.0),
            (l.perform_top, 44.0),
            (l.perform, 62.0),
            (l.actions, 32.0),
        ] {
            assert!(
                (band.height() - height).abs() < 1.5,
                "a band changed height: {} vs {height}",
                band.height()
            );
        }
        assert!(
            (l.actions.bottom() - l.panel.top() - 649.0).abs() < 1.5,
            "the bands and their gaps still end at 649: {}",
            l.actions.bottom() - l.panel.top()
        );
        assert!(
            l.actions.bottom() < l.panel.bottom(),
            "the bottom margin survives"
        );
    }

    #[test]
    fn the_five_bands_sit_at_their_design_pixel_positions() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0));
        let l = layout(window);
        let top = l.panel.top();
        for (name, band, design_top, design_bottom) in [
            ("top", l.top, 87.0, 143.0),
            ("knobs", l.knobs.area, 151.0, 315.0),
            ("steps", l.steps, 409.0, 489.0),
            ("perform", l.perform_top.union(l.perform), 499.0, 611.0),
            ("actions", l.actions, 617.0, 649.0),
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
        assert!((STEP_BAND_HEIGHT - 80.0).abs() < 0.01);
        assert!((PERFORM_BAND_HEIGHT - 112.0).abs() < 0.01);
        assert!((PERFORM_TOP_ROW_HEIGHT - 44.0).abs() < 0.01);
        assert!((PERFORM_ROW_HEIGHT - 62.0).abs() < 0.01);
        assert!((ACTION_BAND_HEIGHT - 32.0).abs() < 0.01);
    }

    #[test]
    fn the_roll_preview_band_sits_ten_design_px_below_the_knobs_and_above_the_boxes() {
        for factor in [0.65, 1.0, 1.6] {
            let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor);
            let l = layout(window);
            let preview = roll_preview_band(&l);
            assert!((preview.left() - l.knobs.area.left()).abs() < 0.01);
            assert!((preview.right() - l.knobs.area.right()).abs() < 0.01);
            assert!(preview.contains_rect(l.steps));
            assert!((preview.top() - l.knobs.area.bottom() - 10.0 * factor).abs() < 0.05);
            assert!((drum_boxes(&l).top() - preview.bottom() - 10.0 * factor).abs() < 0.05);
            assert!(
                (preview.height() - 164.0 * factor).abs() < 0.05,
                "preview height at {factor}x: {}",
                preview.height()
            );
            let top = (preview.top() - l.panel.top()) / factor;
            let bottom = (preview.bottom() - l.panel.top()) / factor;
            assert!((top - 325.0).abs() < 0.5, "preview top at {factor}x: {top}");
            assert!(
                (bottom - 489.0).abs() < 0.5,
                "preview bottom at {factor}x: {bottom}"
            );
            assert!((l.steps.height() - 80.0 * factor).abs() < 0.05);
            assert!(!preview.intersects(drum_boxes(&l)));
            assert!(!preview.intersects(l.actions));
        }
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
            let rows = perform_rows(l.perform_top.union(l.perform));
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
            assert!((rows.shared.bottom() - l.perform.bottom()).abs() < 0.01);
        }
    }
}

#[cfg(test)]
mod alignment_tests {
    use super::*;
    use crate::ui::knob;
    use crate::ui::sampler_panel::LfoControl;

    #[test]
    fn the_patch_cell_shares_the_device_box_top_row_with_the_transpose_selector() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        for kind in crate::device::DeviceKind::ALL {
            let device = crate::ui::device_box::layout(&l);
            let pattern = crate::ui::pattern_box::layout(&l, kind);
            let random = crate::ui::random_box::layout(&l, kind);
            let patch = device.patch;
            assert!(device.outer.contains_rect(patch), "{kind:?}");
            assert!(patch.left() >= device.main_top.left());
            assert!((patch.top() - device.main_top.top()).abs() < 0.01);
            assert!((patch.height() - device.main_top.height()).abs() < 0.01);
            assert!((device.trans.left() - patch.right() - theme::GAP).abs() < 0.01);
            assert!(!patch.intersects(device.trans));
            assert!(!patch.intersects(pattern.outer));
            assert!(!patch.intersects(random.outer));
            assert!((patch.center().y - device.main_top.center().y).abs() < 0.01);
        }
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
    fn the_pattern_dials_stay_42px_and_its_top_keys_are_the_dial_band() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        let box_rect = crate::ui::random_box::layout(&l, crate::device::DeviceKind::Acid);
        let pattern = crate::ui::pattern_box::layout(&l, crate::device::DeviceKind::Acid);
        for cell in [pattern.shuffle, box_rect.density, box_rect.scale] {
            let face = knob::small_face(cell, l.knobs.area.height(), 1.0);
            assert!(
                (face.diameter - 42.0).abs() < 0.01,
                "small dial diameter: {}",
                face.diameter
            );
        }
        for cell in [
            pattern.grid_selector,
            pattern.octave_selector,
            pattern.reverse,
        ] {
            assert!(
                (cell.height() - 42.0).abs() < 0.01,
                "PATTERN key height: {}",
                cell.height()
            );
            assert!(
                pattern.outer.contains_rect(cell),
                "a PATTERN key escapes the box: {cell:?}"
            );
        }
        for cell in [pattern.grid_up, pattern.grid_down, pattern.grid_display] {
            assert!(
                pattern.grid_selector.contains_rect(cell),
                "a grid selector part escapes its cell: {cell:?}"
            );
        }
        for cell in [
            pattern.octave_up,
            pattern.octave_down,
            pattern.octave_display,
        ] {
            assert!(
                pattern.octave_selector.contains_rect(cell),
                "an octave selector part escapes its cell: {cell:?}"
            );
        }
        assert!(
            (pattern.clear.height() - 42.0).abs() < 0.01,
            "CLEAR is a bottom-row key: {}",
            pattern.clear.height()
        );
        assert!(
            (box_rect.now.height() - box_rect.repeat_random.height()).abs() < 0.01,
            "NOW is the same height as REPEAT RANDOM: {} vs {}",
            box_rect.now.height(),
            box_rect.repeat_random.height()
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
            assert!((b.outer.right() - l.perform.right()).abs() < 0.01);
            assert!((b.outer.top() - l.perform_top.top()).abs() < 0.01);
            assert!((b.outer.bottom() - l.perform.bottom()).abs() < 0.01);
            for top_cell in [b.repeat_random, b.bars] {
                assert!(
                    l.perform_top.union(l.perform).contains_rect(top_cell),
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
                    top_cell.bottom() <= l.perform.top() + 0.01,
                    "top-row cell reaches the shared row at {factor}x"
                );
            }
            for cell in [b.now, b.density, b.scale] {
                assert!(
                    l.perform.contains_rect(cell),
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
                (b.now.center().y - l.perform.center().y).abs() < 0.01,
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
            let band = l.perform_top.union(l.perform);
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
        let band = l.perform_top.union(l.perform);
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
