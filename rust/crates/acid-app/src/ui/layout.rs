//! Panel geometry as pure `Rect` arithmetic — no painting, so it is testable without a window.
//!
//! Six horizontal regions, in the order the sketch stacks them: title bar, knob row, performance row, sixteen step
//! keys, bank/pattern switches, transport. Every band is a fraction of the panel, so the whole face scales as one
//! piece and nothing is ever positioned in absolute pixels.

use egui::{Pos2, Rect};

use super::theme;

/// Knobs across the panel: the row is the catalogue, so a knob added there gets a cell instead of being dropped by the
/// drawing loop's `zip`.
pub const KNOB_COUNT: usize = crate::knobs::Knob::ALL.len();
/// Controls in the amp-envelope row under the tone row: the catalogue's length.
pub const AMP_ENV_COUNT: usize = crate::amp_env::AmpEnvControl::ALL.len();
/// Controls in the performance row: the played keys on the left, the dials on the right.
///
/// Both counts are the catalogue's (`ui::perform`), so a control added there widens its own cluster instead of quietly joining
/// the other one.
pub const PERFORM_COUNT: usize = super::perform::Perform::ALL.len();
/// Its left group: octave down, octave up, clear, randomise — the things played while the pattern runs.
pub const PERFORM_LEFT: usize = super::perform::Perform::LEFT.len();
/// Its right group: shuffle, density, scale — the things that shape the next roll. Shuffle sits here, next to the dials that
/// shape a roll, because it shapes the roll's timing in the same way.
pub const PERFORM_RIGHT: usize = super::perform::Perform::RIGHT.len();
/// How wide a left-cluster performance cell is, as a multiple of the row's height: enough for a knob and its caption,
/// tight enough that the cluster reads as one group. The right cluster takes its columns from the LFO row instead.
const PERFORM_CELL_WIDTH: f32 = 1.35;

/// One control row: the band it occupies and one cell per control.
pub struct Row {
    pub area: Rect,
    pub cells: Vec<Rect>,
}

/// The knob band split into its two rows on the sampler/poly/FM faces: the tone row keeps the seven tone/selector cells
/// moved up, and the amp-envelope row holds the four ADSR cells beneath it.
pub struct KnobRows {
    pub tone: Row,
    pub env: Row,
}

/// Design heights of the two split rows, in the knob band's 176 design pixels; the gap between them is `theme::GAP`.
const TONE_ROW_HEIGHT: f32 = 102.0;

/// Where every region of the panel sits, in window coordinates.
pub struct PanelLayout {
    pub panel: Rect,
    /// The strip band above the top strip: one cell per device and the add key.
    pub strip: Rect,
    pub top: Rect,
    pub knobs: Row,
    /// The **shared** performance row: octave down/up, clear, randomise, shuffle, density and scale — the same rects on every face, on
    /// the performance band's bottom row, so a shared button sits in the same place whichever machine is on the panel.
    pub perform: Row,
    /// The performance band's top row: the sampler's LFOs, and an empty row on a 303 (kept for a later round).
    pub perform_top: Rect,
    pub steps: Rect,
    pub switches: Rect,
    pub transport: Rect,
}

/// The six bands in **design pixels**, top to bottom: 46..102, 114..290, 302..432, 444..524, 536..590, 600..644 on a 670-tall panel.
///
/// Phase 15 doubled the performance band (62 → 130) so the shared performance row can sit on its **bottom** row on every face, with a
/// second row above it: the sampler's LFO row, and — on a 303 — a row kept empty for a later round. The height came from the knob band
/// (216 → 176, which now holds the 78 px tone faces shared with the selector) and from the step and switch bands (104 → 80, 58 → 54),
/// so the face's total did not move: the six bands and their gaps still run from 46 to 644.
///
/// Pixels, not fractions, because this is the source: [`BANDS`] is these over the panel's height, and the heights a face outside this
/// module scales from ([`KNOB_BAND_HEIGHT`], [`STEP_BAND_HEIGHT`]) are differences of these pairs. A hand-kept second copy of one of
/// them goes stale silently — the mixer had one, and the drum face's dial band was a *fraction* of the knob band's height, so shortening
/// the band shortened its dials by 18 %.
const BANDS_PX: [(f32, f32); 6] = [
    (46.0, 102.0),
    (114.0, 290.0),
    (302.0, 432.0),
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

/// The step band's design height: what a step key's own scale is a fraction of.
pub const STEP_BAND_HEIGHT: f32 = BANDS_PX[3].1 - BANDS_PX[3].0;

/// The switch band's design height, for the tests that build a band of their own to lay a key in.
pub const SWITCH_BAND_HEIGHT: f32 = BANDS_PX[4].1 - BANDS_PX[4].0;

/// The strip band, as fractions of the panel height: the 30 px above the top strip. Its own constant rather than a seventh
/// `BANDS` entry — `BANDS` is the six bands `paint_panel` walks, and a seventh would change what "every band" means to
/// every test that loops over it.
const STRIP_BAND: (f32, f32) = (16.0 / 670.0, 46.0 / 670.0);

/// The width of the `+` key at the strip's right wall, in design pixels: a square the height of the band.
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
    let rows = perform_rows(band(2));

    PanelLayout {
        panel,
        strip: band_of(&panel, STRIP_BAND),
        top: band(0),
        knobs: Row {
            area: knobs_area,
            cells: knob_cells(knobs_area, KNOB_COUNT),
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

/// Split the knob band into its tone row (top, seven cells) and amp-envelope row (bottom, four cells). Acid and drums
/// never call this: their seven-cell row is the whole band (`PanelLayout::knobs`).
pub fn knob_rows(area: Rect) -> KnobRows {
    let unit = area.height() / KNOB_BAND_HEIGHT;
    let gap = theme::GAP * unit;
    let tone_height = (TONE_ROW_HEIGHT * unit)
        .min((area.height() - gap).max(0.0))
        .max(0.0);
    let env_height = (area.height() - tone_height - gap).max(0.0);
    let tone_area = Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + tone_height));
    let env_area = Rect::from_min_max(
        Pos2::new(area.left(), tone_area.bottom() + gap),
        Pos2::new(area.right(), area.top() + tone_height + gap + env_height),
    );
    KnobRows {
        tone: Row {
            area: tone_area,
            cells: knob_cells(tone_area, KNOB_COUNT),
        },
        env: Row {
            area: env_area,
            cells: knob_cells(env_area, AMP_ENV_COUNT),
        },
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

/// One cell per device, `theme::GAP` apart, in the room the add key leaves. The count is the rack's, which the layout
/// cannot know, so this is a helper the strip calls rather than part of `layout`.
pub fn strip_cells(area: Rect, count: usize) -> Vec<Rect> {
    let right = (area.right() - STRIP_ADD_WIDTH - theme::GAP).max(area.left());
    let room = Rect::from_min_max(area.min, Pos2::new(right, area.bottom()));
    knob_cells(room, count)
}

/// The five middle bands the roll and the console both take over: from the top of the knob band to the bottom of the
/// step band, at the panel's inset width. No band moves; the top strip, switches and transport stay where they are.
pub fn roll_area(l: &PanelLayout) -> Rect {
    Rect::from_min_max(
        l.knobs.area.min,
        Pos2::new(l.knobs.area.right(), l.steps.bottom()),
    )
}

/// The mixer, in design pixels: four strips and a master across the face, and two rows of reverb controls under them. It keeps its
/// 406 px of design height; the three bands it replaces — knobs, performance, steps — are 410 px tall together now, so four pixels of
/// face show under its band rather than the band stretching to fill them.
pub const MIXER_STRIP_HEIGHT: f32 = 262.0;
/// The reverb band under the strips.
pub const MIXER_BAND_HEIGHT: f32 = 136.0;
/// The space between the strips and the band, so the two read as sections rather than one field.
const MIXER_GAP: f32 = 8.0;
/// One strip: what four devices need across the face, plus the master's own column at the wall.
pub const MIXER_STRIP_WIDTH: f32 = 183.0;
/// What the mixer scales with: the knob band's design height, derived rather than kept beside it. A stale copy here is invisible —
/// every mixer test derives its unit from the rect it is handed — so the one source is [`KNOB_BAND_HEIGHT`].
const MIXER_UNIT_HEIGHT: f32 = KNOB_BAND_HEIGHT;

/// The two regions of the mixer: the channel strips and the reverb band under them.
pub struct MixerAreas {
    pub strips: Rect,
    pub band: Rect,
}

/// The mixer's two regions, laid out from the band the knob row occupies — the top of the 410 px the mixer takes over.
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

/// One cell per device, 183 design px wide and left to right, **never stretched**.
///
/// A rack of one, two or three keeps the width four devices need and leaves the dark face at the right of the last strip: a
/// console with unused channels, which is what it is. A single strip stretched to the wall would be a different instrument.
pub fn mixer_strip_cells(area: Rect, count: usize) -> Vec<Rect> {
    let unit = area.height() / MIXER_STRIP_HEIGHT;
    (0..count)
        .map(|index| {
            let left = area.left() + index as f32 * (MIXER_STRIP_WIDTH + theme::GAP) * unit;
            Rect::from_min_max(
                Pos2::new(left, area.top()),
                Pos2::new(left + MIXER_STRIP_WIDTH * unit, area.bottom()),
            )
        })
        .collect()
}

/// The master's column, pinned to the panel's right wall whatever the rack holds.
pub fn master_cell(area: Rect) -> Rect {
    let unit = area.height() / MIXER_STRIP_HEIGHT;
    Rect::from_min_max(
        Pos2::new(area.right() - MIXER_STRIP_WIDTH * unit, area.top()),
        area.max,
    )
}

/// The `+` key at the strip's right wall.
pub fn strip_add_rect(area: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(area.right() - STRIP_ADD_WIDTH, area.top()),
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

/// Split `area` into `count` cells with `gap` between them; the first cell is `heading_weight` times as wide as the
/// rest. One implementation for the LFO row and the performance row's right cluster, so their columns cannot drift.
pub fn weighted_cells(area: Rect, count: usize, heading_weight: f32) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let gap = theme::GAP;
    let total_weight = heading_weight + (count - 1) as f32;
    let unit = (area.width() - gap * (count as f32 - 1.0)) / total_weight;
    let mut left = area.left();
    (0..count)
        .map(|index| {
            let width = if index == 0 {
                heading_weight * unit
            } else {
                unit
            };
            let right = if index + 1 == count {
                area.right()
            } else {
                left + width
            };
            let rect =
                Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(right, area.bottom()));
            left = right + gap;
            rect
        })
        .collect()
}

/// The performance band's two rows: the shared row on the **bottom**, and the row above it.
///
/// The shared row is the bottom one on every face, because the player reads a shared button by its place: `SHUFFLE` must be where
/// `SHUFFLE` was whichever machine is on the panel. The row above is the sampler's LFO row, and on a 303 it is empty — kept for a later
/// round rather than filled, so a placeholder control cannot become one nobody asked for.
pub struct PerformRows {
    pub top: Rect,
    pub shared: Rect,
}

/// Split the performance band into its two rows: 62, `theme::GAP`, 62, snapped to the band's own top and bottom so float rounding
/// cannot leave a row a fraction of a pixel outside it.
pub fn perform_rows(area: Rect) -> PerformRows {
    let height = ((area.height() - theme::GAP) / 2.0).max(0.0);
    PerformRows {
        top: Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + height)),
        shared: Rect::from_min_max(
            Pos2::new(area.left(), area.top() + height + theme::GAP),
            area.max,
        ),
    }
}

/// The performance row: two clusters, one against each wall, with open face between them.
///
/// Octave and shuffle are played while the pattern runs; randomise, density and scale shape the next roll. Spreading six
/// equal cells across the whole row would put a play control next to a dice dial and make the row read as one run, so
/// each group is a tight cluster: the left in its own button width, the right in the LFO row's last three columns so the
/// dials line up under the second LFO.
pub fn perform_cells(area: Rect) -> Vec<Rect> {
    // A cell wide enough for a knob and its caption, but never so wide that all of them plus the space between the two
    // clusters would not fit side by side.
    let roomy = area.height() * PERFORM_CELL_WIDTH;
    let squeeze = (area.width() - theme::GAP * (PERFORM_COUNT as f32 + 2.0)) / PERFORM_COUNT as f32;
    let width = roomy.min(squeeze).max(0.0);
    let stride = width + theme::GAP;

    let cell = |left: f32| {
        Rect::from_min_max(
            Pos2::new(left, area.top()),
            Pos2::new(left + width, area.bottom()),
        )
    };

    let mut cells = Vec::with_capacity(PERFORM_COUNT);
    for index in 0..PERFORM_LEFT {
        cells.push(cell(area.left() + index as f32 * stride));
    }
    // The right cluster sits in the LFO row's own last columns, so SHUFFLE aligns over the second LFO's RATE, DENSITY
    // over DEPTH and SCALE over RETRIG instead of forming a second, slightly shifted grid. One set of columns, derived
    // by `lfo_row_cells` from the same width and gap.
    let lfo_cells = super::sampler_panel::lfo_row_cells(area);
    let start = lfo_cells.len().saturating_sub(PERFORM_RIGHT);
    for rect in lfo_cells.into_iter().skip(start) {
        cells.push(Rect::from_min_max(
            Pos2::new(rect.left(), area.top()),
            Pos2::new(rect.right(), area.bottom()),
        ));
    }
    cells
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
    fn the_performance_row_is_two_clusters_against_each_wall() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        assert_eq!(l.perform.cells.len(), PERFORM_LEFT + PERFORM_RIGHT);

        let between = |a: Rect, b: Rect| b.left() - a.right();
        let inside = between(l.perform.cells[0], l.perform.cells[1]);
        let split = between(
            l.perform.cells[PERFORM_LEFT - 1],
            l.perform.cells[PERFORM_LEFT],
        );
        // Inside a cluster the cells sit one gap apart; between the clusters there is most of the row.
        assert!(
            (inside - theme::GAP).abs() < 0.01,
            "cells in a cluster should be one gap apart: {inside}"
        );
        assert!(
            split > l.perform.area.width() / 4.0 && split > inside * 4.0,
            "the clusters should be far apart: {split} of {}",
            l.perform.area.width()
        );

        // Each cluster hugs its own wall, so the clear face between them *is* the gap.
        assert!((l.perform.cells[0].left() - l.perform.area.left()).abs() < 0.01);
        assert!(
            (l.perform.cells[PERFORM_COUNT - 1].right() - l.perform.area.right()).abs() < 0.01,
            "the randomiser cluster should reach the right wall"
        );
        for cell in &l.perform.cells {
            assert!(l.perform.area.contains_rect(*cell));
        }
        for group in [
            &l.perform.cells[..PERFORM_LEFT],
            &l.perform.cells[PERFORM_LEFT..],
        ] {
            let width = group[0].width();
            assert!(group.iter().all(|cell| (cell.width() - width).abs() < 0.5));
        }
        // A cluster is a knob's worth of room, not a third of the panel each.
        assert!(l.perform.cells[0].width() < l.perform.area.width() / 4.0);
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
            (l.strip.height() - 30.0).abs() < 1.0,
            "the strip is 30 design px: {}",
            l.strip.height()
        );
        // The strip cost the panel 30 px, not the face, and the six bands are the heights phase 15 gave them: the performance
        // band doubled so the shared performance row can sit on its bottom row with a second row above it, funded by the knob band
        // and by the step and switch bands. The face still ends where it ended.
        for (band, height) in [
            (l.top, 56.0),
            (l.knobs.area, 176.0),
            (l.perform_top, 62.0),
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
    fn the_strip_has_one_cell_per_device_and_one_add_key() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(980.0, 670.0));
        let l = layout(window);
        let cells = strip_cells(l.strip, 3);
        assert_eq!(cells.len(), 3);
        assert!(
            cells[2].right() < strip_add_rect(l.strip).left(),
            "the add key is past the last cell"
        );
        assert!(
            cells
                .windows(2)
                .all(|pair| pair[0].right() < pair[1].left()),
            "cells do not overlap"
        );
        // Nothing to show means no cells, not a panic: the first frame of a session has no devices in the mirror yet.
        assert!(strip_cells(l.strip, 0).is_empty());
    }
}

#[cfg(test)]
mod alignment_tests {
    use super::*;
    use crate::ui::knob;
    use crate::ui::perform::{self, Perform};
    use crate::ui::sampler_panel::{self, LfoControl};

    #[test]
    fn the_performance_dials_align_with_the_second_lfos_dials() {
        let l = layout(Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE));
        for (perf, ctrl) in [
            (Perform::Shuffle, LfoControl::Rate),
            (Perform::Density, LfoControl::Depth),
            (Perform::Scale, LfoControl::Retrig),
        ] {
            let a = perform::cell(l.perform.area, perf);
            let b = sampler_panel::lfo_cell(l.perform_top, 1, ctrl);
            assert!(
                (a.center().x - b.center().x).abs() < 0.01,
                "{perf:?} is not over {ctrl:?}: {} vs {}",
                a.center().x,
                b.center().x
            );
            assert!((a.width() - b.width()).abs() < 0.01);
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
                let tone = knob::tone_face(*cell, s);
                assert!(cell.contains_rect(tone.rect), "{tone:?} escapes {cell:?}");
                assert!(tone.diameter < cell.width());
            }
        }
    }
}
