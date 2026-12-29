//! The shared geometry of the performance band's three bordered sections: `DEVICE`, `PATTERN` and `RANDOM`.
//!
//! Each section is one knob-column wide and two LFO boxes tall (312 × 112 design px), aligned under `ADSR` / `LFO1` /
//! `LFO2` through [`layout::box_columns`]. Every face lays the row out in [`layout::drum_boxes`], the performance band
//! above the action row.

use eframe::egui::{Pos2, Rect, vec2};

use super::{boxed, layout, theme};

/// The three columns of the performance band's section row, left to right: `DEVICE` under `ADSR`, `PATTERN` under
/// `LFO1` and `RANDOM` under `LFO2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Device,
    Pattern,
    Random,
}

impl Column {
    /// Every column in left-to-right order.
    pub const ALL: [Column; 3] = [Column::Device, Column::Pattern, Column::Random];

    /// Where this column sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|column| *column == self)
            .expect("every column is in ALL")
    }
}

/// Design inset of a section's spare keys from its outer bottom: the bottom row's large keys are 42 design px tall
/// centred in the 62 px shared row, so their bottom sits `(PERFORM_ROW_HEIGHT - DIAL_BAND_HEIGHT) / 2` (10) above the
/// outer bottom, and the heading spares share that line.
pub const SPARE_BOTTOM_INSET: f32 = (layout::PERFORM_ROW_HEIGHT - boxed::DIAL_BAND_HEIGHT) / 2.0;

/// The furniture of one section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// The whole section, for the outline.
    pub outer: Rect,
    /// The content inside the outline.
    pub inner: Rect,
    /// The heading column, full inner height.
    pub heading: Rect,
    /// The three spare keys at the bottom-left of the heading column.
    pub spares: [Rect; 3],
    /// The top row of the main area, on the LFO dial visual band.
    pub main_top: Rect,
    /// The bottom row of the main area, on the shared performance row.
    pub main_bottom: Rect,
}

/// Lay out one section inside [`layout::drum_boxes`], the band every face shares.
pub fn section(l: &layout::PanelLayout, column: Column) -> Section {
    section_in(layout::drum_boxes(l), column)
}

/// Lay out one section inside `band`, a rectangle one performance band tall: the three columns derive their widths and
/// rows from the band's own height, so the drum face's band can hand the same geometry to the three boxes.
pub fn section_in(band: Rect, column: Column) -> Section {
    let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let columns = layout::box_columns(band);
    let column_rect = columns[column.index()];
    let height = (2.0 * boxed::BOX_HEIGHT * unit).min(band.height());
    let outer = Rect::from_min_size(
        Pos2::new(column_rect.left(), band.top()),
        vec2(column_rect.width(), height),
    );
    let inner = outer.shrink(boxed::PAD * unit);
    let heading_width = match column {
        Column::Device | Column::Pattern => boxed::heading_width(inner.width()),
        Column::Random => (inner.width()
            - layout::REPEAT_RANDOM_WIDTH * unit
            - layout::BARS_WIDTH * unit
            - 2.0 * gap)
            .max(0.0),
    };
    let heading = Rect::from_min_max(
        inner.min,
        Pos2::new(inner.left() + heading_width, inner.bottom()),
    );
    let spares = boxed::spare_keys_at(outer, heading, unit, SPARE_BOTTOM_INSET);
    let box_unit = (outer.height() / (2.0 * boxed::BOX_HEIGHT)).max(0.0);
    let top_band = boxed::dial_band(Rect::from_min_size(
        outer.min,
        vec2(outer.width(), boxed::BOX_HEIGHT * box_unit),
    ));
    let main_left = heading.right() + gap;
    let main_right = inner.right();
    let main_top = Rect::from_min_max(
        Pos2::new(main_left, top_band.top()),
        Pos2::new(main_right, top_band.bottom()),
    );
    let rows = layout::perform_rows(band);
    let main_bottom = Rect::from_min_max(
        Pos2::new(main_left, rows.shared.top()),
        Pos2::new(main_right, rows.shared.bottom()),
    );
    Section {
        outer,
        inner,
        heading,
        spares,
        main_top,
        main_bottom,
    }
}

/// Split an area into `count` equal cells with `theme::GAP` between them.
pub fn cells(area: Rect, count: usize) -> Vec<Rect> {
    layout::knob_cells(area, count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{boxed, layout, theme};
    use eframe::egui::{Pos2, Rect, vec2};

    fn window(factor: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor)
    }

    #[test]
    fn the_three_boxes_are_312_by_112_aligned_under_adsr_lfo1_and_lfo2() {
        let l = layout::layout(window(1.0));
        let rows = layout::knob_rows(l.knobs.area);
        let columns = [rows.env.area, rows.lfo[0].area, rows.lfo[1].area];
        let expected = [(16.0, 328.0), (334.0, 646.0), (652.0, 964.0)];
        for (index, column) in Column::ALL.into_iter().enumerate() {
            let s = section(&l, column);
            let (left, right) = expected[index];
            assert!((s.outer.left() - left).abs() < 0.05, "{column:?} left");
            assert!((s.outer.right() - right).abs() < 0.05, "{column:?} right");
            assert!((s.outer.width() - 312.0).abs() < 0.05, "{column:?} width");
            assert!((s.outer.top() - 499.0).abs() < 0.05, "{column:?} top");
            assert!((s.outer.bottom() - 611.0).abs() < 0.05, "{column:?} bottom");
            assert!((s.outer.height() - 112.0).abs() < 0.05, "{column:?} height");
            assert!(
                (s.outer.left() - columns[index].left()).abs() < 0.05
                    && (s.outer.width() - columns[index].width()).abs() < 0.05,
                "{column:?} does not align with its knob-band box"
            );
        }
    }

    #[test]
    fn every_section_uses_the_drum_boxes_band() {
        let l = layout::layout(window(1.0));
        for column in Column::ALL {
            let s = section(&l, column);
            let in_drum_band = section_in(layout::drum_boxes(&l), column);
            assert_eq!(s, in_drum_band, "{column:?}");
        }
    }

    #[test]
    fn the_boxes_hold_the_knob_column_alignment_at_every_scale() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let rows = layout::knob_rows(l.knobs.area);
            let boxes = [rows.env.area, rows.lfo[0].area, rows.lfo[1].area];
            for (index, column) in Column::ALL.into_iter().enumerate() {
                let s = section(&l, column);
                let unit = s.outer.height() / layout::PERFORM_BAND_HEIGHT;
                assert!(
                    (s.outer.left() - boxes[index].left()).abs() < 0.05,
                    "{column:?} at {factor}x"
                );
                assert!(
                    (s.outer.width() - boxes[index].width()).abs() < 0.05,
                    "{column:?} at {factor}x"
                );
                assert!(
                    (s.outer.top() - l.perform_top.top()).abs() < 0.05,
                    "{column:?} at {factor}x"
                );
                assert!(
                    (s.outer.bottom() - l.perform.bottom()).abs() < 0.05,
                    "{column:?} at {factor}x"
                );
                let pad = boxed::PAD * unit;
                assert!(
                    (s.inner.left() - s.outer.left() - pad).abs() < 0.05,
                    "{column:?} inner left at {factor}x"
                );
                assert!(
                    (s.inner.top() - s.outer.top() - pad).abs() < 0.05,
                    "{column:?} inner top at {factor}x"
                );
                assert!(
                    (s.outer.right() - s.inner.right() - pad).abs() < 0.05,
                    "{column:?} inner right at {factor}x"
                );
                assert!(
                    (s.outer.bottom() - s.inner.bottom() - pad).abs() < 0.05,
                    "{column:?} inner bottom at {factor}x"
                );
                assert!(
                    s.outer.contains_rect(s.inner),
                    "{column:?} inner escapes outer at {factor}x"
                );
            }
        }
    }

    #[test]
    fn the_spares_are_three_small_keys_at_the_heading_column_bottom() {
        let l = layout::layout(window(1.0));
        let rows = layout::knob_rows(l.knobs.area);
        for column in Column::ALL {
            let s = section(&l, column);
            assert!(s.spares.iter().all(|spare| s.outer.contains_rect(*spare)));
            assert!(s.spares.iter().all(|spare| s.inner.contains_rect(*spare)));
            for spare in s.spares {
                assert!(
                    (spare.height() - 18.0).abs() < 0.05,
                    "{column:?}: spare height"
                );
                assert!(
                    (s.outer.bottom() - spare.bottom() - SPARE_BOTTOM_INSET).abs() < 0.05,
                    "{column:?}: spare bottom inset is 10 design px"
                );
                // The bottom row's 42 px keys are centred in the 62 px shared row, so the spares bottom on their line.
                let key_bottom = s.main_bottom.center().y + s.main_top.height() * 0.5;
                assert!(
                    (spare.bottom() - key_bottom).abs() < 0.05,
                    "{column:?}: spare bottom aligns with the bottom-row key"
                );
            }
            let width = (s.heading.width() - 2.0 * theme::GAP) / 3.0;
            assert!(
                (s.spares[0].width() - width).abs() < 0.05,
                "{column:?}: spare width"
            );
            assert!(
                (s.spares[0].left() - s.inner.left()).abs() < 0.05,
                "{column:?}: first spare left"
            );
            assert!(
                (s.spares[1].left() - s.spares[0].right() - theme::GAP).abs() < 0.05,
                "{column:?}: spares one gap apart"
            );
            if let Column::Device | Column::Pattern = column {
                let lfo_extras = boxed::rects(rows.lfo[0].area).extras;
                for (spare, extra) in s.spares.iter().zip(lfo_extras) {
                    assert!(
                        (spare.width() - extra.width()).abs() < 0.05,
                        "{column:?}: spare width vs LFO"
                    );
                    assert!(
                        (spare.height() - extra.height()).abs() < 0.05,
                        "{column:?}: spare height vs LFO"
                    );
                    assert!(
                        (rows.lfo[0].area.bottom() - extra.bottom() - boxed::SPARE_BOTTOM_INSET)
                            .abs()
                            < 0.05,
                        "{column:?}: the LFO spare keeps its 4 design px bottom inset"
                    );
                    assert!(
                        (s.outer.bottom()
                            - spare.bottom()
                            - (rows.lfo[0].area.bottom() - extra.bottom()))
                        .abs()
                            > 1.5,
                        "{column:?}: the section spare no longer shares the LFO's inset"
                    );
                }
                assert!(
                    (s.heading.width() - boxed::rects(rows.lfo[0].area).heading.width()).abs()
                        < 0.05,
                    "{column:?}: heading column matches the LFO heading"
                );
            }
        }
    }

    #[test]
    fn the_spares_align_with_the_bottom_row_keys_at_every_scale() {
        assert!((SPARE_BOTTOM_INSET - 10.0).abs() < 0.01);
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let band = l.perform_top.union(l.perform);
            let rows = layout::perform_rows(band);
            for column in Column::ALL {
                let s = section(&l, column);
                let unit = band.height() / layout::PERFORM_BAND_HEIGHT;
                let key_height = boxed::DIAL_BAND_HEIGHT * unit;
                let key_bottom = rows.shared.center().y + key_height * 0.5;
                for spare in s.spares {
                    assert!(
                        (spare.bottom() - key_bottom).abs() < 0.05,
                        "{column:?} at {factor}x: spare bottom vs bottom-row key"
                    );
                }
            }
        }
    }

    #[test]
    fn the_main_top_is_the_lfo_dial_band_and_the_main_bottom_is_the_shared_row() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let band = l.perform_top.union(l.perform);
            let rows = layout::perform_rows(band);
            for column in Column::ALL {
                let s = section(&l, column);
                let unit = s.outer.height() / layout::PERFORM_BAND_HEIGHT;
                assert!(
                    (s.main_top.top() - s.outer.top() - boxed::DIAL_INSET * unit).abs() < 0.05,
                    "{column:?} main_top top at {factor}x"
                );
                assert!(
                    (s.main_top.height() - boxed::DIAL_BAND_HEIGHT * unit).abs() < 0.05,
                    "{column:?} main_top height at {factor}x"
                );
                assert!(
                    (s.main_top.left() - s.heading.right() - theme::GAP * unit).abs() < 0.05,
                    "{column:?} main_top left at {factor}x"
                );
                assert!(
                    (s.main_top.right() - s.inner.right()).abs() < 0.05,
                    "{column:?} main_top right at {factor}x"
                );
                assert!(
                    (s.main_bottom.top() - rows.shared.top()).abs() < 0.05,
                    "{column:?} main_bottom top at {factor}x"
                );
                assert!(
                    (s.main_bottom.bottom() - s.outer.bottom()).abs() < 0.05,
                    "{column:?} main_bottom bottom at {factor}x"
                );
                assert!(
                    (s.main_bottom.height() - layout::PERFORM_ROW_HEIGHT * unit).abs() < 0.05,
                    "{column:?} main_bottom height at {factor}x"
                );
                assert!(
                    (s.main_bottom.left() - s.main_top.left()).abs() < 0.05,
                    "{column:?} main left at {factor}x"
                );
                assert!(
                    (s.main_bottom.right() - s.inner.right()).abs() < 0.05,
                    "{column:?} main right at {factor}x"
                );
                assert!(s.outer.contains_rect(s.main_top));
                assert!(s.outer.contains_rect(s.main_bottom));
                assert!(!s.main_top.intersects(s.main_bottom));
            }
        }
    }

    #[test]
    fn section_in_lays_the_boxes_out_in_the_drum_band() {
        let l = layout::layout(window(1.0));
        let band = layout::drum_boxes(&l);
        let expected = [(16.0, 328.0), (334.0, 646.0), (652.0, 964.0)];
        for (index, column) in Column::ALL.into_iter().enumerate() {
            let s = section_in(band, column);
            let (left, right) = expected[index];
            assert!((s.outer.left() - left).abs() < 0.05, "{column:?} left");
            assert!((s.outer.right() - right).abs() < 0.05, "{column:?} right");
            assert!((s.outer.width() - 312.0).abs() < 0.05, "{column:?} width");
            assert!((s.outer.top() - 499.0).abs() < 0.05, "{column:?} top");
            assert!((s.outer.bottom() - 611.0).abs() < 0.05, "{column:?} bottom");
            assert!((s.outer.height() - 112.0).abs() < 0.05, "{column:?} height");
            assert!(s.outer.contains_rect(s.main_top));
            assert!(s.outer.contains_rect(s.main_bottom));
            assert!(!s.main_top.intersects(s.main_bottom));
        }
    }

    #[test]
    fn cells_split_an_area_equally_with_the_gap_and_do_not_overlap() {
        let area = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(300.0, 42.0));
        for count in [2, 3, 4] {
            let cells = cells(area, count);
            assert_eq!(cells.len(), count);
            assert!((cells[0].left() - area.left()).abs() < 0.01);
            assert!((cells[count - 1].right() - area.right()).abs() < 0.01);
            for cell in &cells {
                assert!(area.contains_rect(*cell));
                assert!((cell.top() - area.top()).abs() < 0.01);
                assert!((cell.bottom() - area.bottom()).abs() < 0.01);
                assert!((cell.width() - cells[0].width()).abs() < 0.01);
            }
            for pair in cells.windows(2) {
                assert!(
                    (pair[1].left() - pair[0].right() - theme::GAP).abs() < 0.01,
                    "cells one gap apart: {pair:?}"
                );
                assert!(!pair[0].intersects(pair[1]));
            }
        }
        assert!(cells(area, 0).is_empty());
    }
}
