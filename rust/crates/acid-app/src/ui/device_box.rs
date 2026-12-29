//! The bordered `DEVICE` section in the performance band.
//!
//! One knob-column wide and two LFO boxes tall, directly under `ADSR`: the heading column carries only the box title
//! and spares none of the main area. The top row holds, on the faces that have one, the patch/sample/break heading
//! button on the left and the BARS-style transpose selector right-aligned to the inner wall; on `DRUMS` the left cell is
//! the kit picker. The box lives in [`layout::drum_boxes`] on every face. The bottom row holds the face's own keys
//! (`STRETCH`/`QUALITY`, `REPITCH`/`RESTART`, ...) in equal cells; `DRUMS` has none.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, Rect, Ui, vec2};

use crate::device::DeviceKind;
use crate::midi;
use crate::state::SharedState;

use super::{
    PanelState, arrow_selector, boxed, kits, layout, learn, panel, section_box, text, theme, tips,
    transport,
};

/// The `DEVICE` box's geometry, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceBoxLayout {
    pub outer: Rect,
    pub heading: Rect,
    pub patch: Rect,
    pub main_top: Rect,
    pub main_bottom: Rect,
    pub trans: Rect,
    pub trans_up: Rect,
    pub trans_down: Rect,
    pub trans_display: Rect,
}

/// Lay the `DEVICE` section out.
///
/// The box is the left-hand column of the three sections (under `ADSR`), laid out in [`layout::drum_boxes`] on every
/// face. The top row carries the patch/sample/break/kit heading cell
/// left-aligned at [`Section::main_top`](section_box::Section::main_top)'s left edge, filling the space up to the
/// transpose selector, and the transpose selector at `layout::BARS_WIDTH` wide, right-aligned to the inner wall; both
/// are the top row's 42 design-px key height. The bottom row carries the face's own keys, which [`key_cells`] lays out.
pub fn layout(l: &layout::PanelLayout) -> DeviceBoxLayout {
    let band = layout::drum_boxes(l);
    let section = section_box::section_in(band, section_box::Column::Device);
    let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let key_height = section.main_top.height();
    let trans_width = layout::BARS_WIDTH * unit;
    let trans = Rect::from_min_size(
        Pos2::new(section.inner.right() - trans_width, section.main_top.top()),
        vec2(trans_width, key_height),
    );
    let patch = Rect::from_min_size(
        Pos2::new(section.main_top.left(), section.main_top.top()),
        vec2(
            (section.main_top.width() - trans_width - gap).max(0.0),
            key_height,
        ),
    );
    let arrows = arrow_selector::layout(trans);
    DeviceBoxLayout {
        outer: section.outer,
        heading: section.heading,
        patch,
        main_top: section.main_top,
        main_bottom: section.main_bottom,
        trans,
        trans_up: arrows.up,
        trans_down: arrows.down,
        trans_display: arrows.display,
    }
}

/// The rects of `count` face keys in the box's bottom row: equal cells split by [`section_box::cells`], each key the
/// cell's full width at the top row's 42 design-px key height and centred vertically in the row (the same key style as
/// `PATTERN`'s `REVERSE` and `RANDOM`'s `NOW`).
pub fn key_cells(b: &DeviceBoxLayout, count: usize) -> Vec<Rect> {
    let key_height = b.main_top.height();
    let centre = b.main_bottom.center().y;
    section_box::cells(b.main_bottom, count)
        .into_iter()
        .map(|cell| {
            Rect::from_min_max(
                Pos2::new(cell.left(), centre - key_height * 0.5),
                Pos2::new(cell.right(), centre + key_height * 0.5),
            )
        })
        .collect()
}

/// Draw the `DEVICE` box for the face on the panel: border, title, the transpose selector and, on `DRUMS`, the kit
/// picker in the top-left cell.
///
/// The face panels draw their own heading button and keys into [`layout`]'s `patch` and [`key_cells`]; on the acid,
/// which has no heading, only the frame and the transpose selector are drawn.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let b = layout(l);
    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "DEVICE", "", s, p);

    match kind {
        DeviceKind::Drums => draw_kit_picker(state, shared, ui, b.patch, s, p),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper
        | DeviceKind::Corgy => {}
    }

    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    for (rect, id, up, control, target, delta) in [
        (
            b.trans_up,
            "device-transpose-up",
            true,
            tips::Control::TransposeUp,
            midi::performance::PerformanceTarget::TransposeUp { device },
            1,
        ),
        (
            b.trans_down,
            "device-transpose-down",
            false,
            tips::Control::TransposeDown,
            midi::performance::PerformanceTarget::TransposeDown { device },
            -1,
        ),
    ] {
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, s, p, outline);
        }
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        let scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        learn::hover(&response, state, control, target);
        if response.clicked() {
            if learning {
                learn::pick(state, &performance, target);
            } else {
                state.transport_request = Some(transport::Request::Transpose(delta));
            }
        }
    }

    let semitones = shared.transpose();
    let colour = arrow_selector::value_ink(semitones != 0, p);
    arrow_selector::paint_well(
        ui.painter(),
        b.trans_display,
        &format!("{semitones:+}"),
        colour,
        "TR",
        s,
        p,
    );
}

/// The drum machine's kit picker in the top-left cell: the kit name, and a click that opens the kit browser. Like the
/// other faces' patch/sample/break heading buttons it is a door, not a learnable control.
fn draw_kit_picker(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    s: f32,
    p: &theme::Palette,
) {
    let name = shared.kit().name.clone();
    let font = theme::legend(11.0 * s);
    let name = text::fit(ui.painter(), &name, font.clone(), cell.width() - 12.0 * s);
    theme::key_face(ui.painter(), cell, transport::key_scale(cell), false, p);
    ui.painter().text(
        cell.center(),
        Align2::CENTER_CENTER,
        &name,
        font,
        p.silkscreen,
    );
    let clicked = ui
        .interact(
            cell,
            ui.scope_id().with("drum-kit-picker"),
            egui::Sense::click(),
        )
        .clicked();
    let response = ui.interact(
        cell,
        ui.scope_id().with("drum-kit-tip"),
        egui::Sense::hover(),
    );
    tips::hover(&response, state.help(), tips::Control::DeviceKit);
    if clicked {
        kits::open(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{layout, section_box, theme};
    use eframe::egui::{Pos2, Rect};

    fn window(factor: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor)
    }

    #[test]
    fn the_device_box_is_the_left_column_and_lives_in_the_boxes_band_on_every_face() {
        let l = layout::layout(window(1.0));
        let b = layout(&l);
        let s = section_box::section(&l, section_box::Column::Device);
        assert_eq!(b.outer, s.outer);
        assert_eq!(b.heading, s.heading);
        assert_eq!(b.main_top, s.main_top);
        assert_eq!(b.main_bottom, s.main_bottom);
        assert!((b.outer.width() - 312.0).abs() < 0.05);
        assert!((b.outer.height() - 112.0).abs() < 0.05);
        assert!((b.outer.top() - 499.0).abs() < 0.05);
        assert!((b.outer.bottom() - 611.0).abs() < 0.05);
        let drums = layout(&l);
        let drum_section =
            section_box::section_in(layout::drum_boxes(&l), section_box::Column::Device);
        assert_eq!(
            drums.outer, b.outer,
            "DRUMS shares the band with the other faces"
        );
        assert_eq!(drums.outer, drum_section.outer);
        assert!((drums.outer.left() - 16.0).abs() < 0.05);
        assert!((drums.outer.top() - 499.0).abs() < 0.05);
        assert!((drums.outer.bottom() - 611.0).abs() < 0.05);
        assert!((drums.outer.width() - 312.0).abs() < 0.05);
        assert!(drums.outer.contains_rect(drums.patch));
        assert!(drums.outer.contains_rect(drums.trans));
        assert!(!drums.patch.intersects(drums.trans));
    }

    #[test]
    fn the_patch_cell_and_transpose_selector_share_the_top_row_at_every_scale() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let b = layout(&l);
            let s = section_box::section(&l, section_box::Column::Device);
            let band = l.perform_top.union(l.perform);
            let unit = band.height() / layout::PERFORM_BAND_HEIGHT;
            let gap = theme::GAP * unit;
            assert!((b.patch.left() - s.main_top.left()).abs() < 0.05);
            assert!((b.patch.top() - s.main_top.top()).abs() < 0.05);
            assert!((b.patch.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.patch.center().y - s.main_top.center().y).abs() < 0.05);
            assert!(
                (b.patch.width() - (s.main_top.width() - layout::BARS_WIDTH * unit - gap)).abs()
                    < 0.05
            );
            assert!((b.trans.width() - layout::BARS_WIDTH * unit).abs() < 0.05);
            assert!((b.trans.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.trans.right() - s.inner.right()).abs() < 0.05);
            assert!((b.trans.top() - s.main_top.top()).abs() < 0.05);
            assert!((b.trans.left() - b.patch.right() - gap).abs() < 0.05);
            let arrows = arrow_selector::layout(b.trans);
            assert_eq!(b.trans_up, arrows.up);
            assert_eq!(b.trans_down, arrows.down);
            assert_eq!(b.trans_display, arrows.display);
            for rect in [b.patch, b.trans, b.trans_up, b.trans_down, b.trans_display] {
                assert!(
                    b.outer.contains_rect(rect),
                    "a DEVICE control escapes its box at {factor}x: {rect:?}"
                );
            }
            assert!(!b.patch.intersects(b.trans));
        }
    }

    #[test]
    fn key_cells_split_the_bottom_row_into_equal_42px_keys_centred_in_it() {
        let l = layout::layout(window(1.0));
        let b = layout(&l);
        assert!(key_cells(&b, 0).is_empty());
        for count in [2, 4] {
            let keys = key_cells(&b, count);
            let cells = section_box::cells(b.main_bottom, count);
            assert_eq!(keys.len(), count);
            for (key, cell) in keys.iter().zip(&cells) {
                assert!((key.left() - cell.left()).abs() < 0.05);
                assert!((key.right() - cell.right()).abs() < 0.05);
                assert!((key.height() - b.main_top.height()).abs() < 0.05);
                assert!((key.center().y - b.main_bottom.center().y).abs() < 0.05);
                assert!(b.main_bottom.contains_rect(*key));
                assert!(
                    (b.outer.bottom() - key.bottom() - section_box::SPARE_BOTTOM_INSET).abs()
                        < 0.05,
                    "the face keys bottom on the section spare line"
                );
            }
            assert!((keys[0].left() - b.main_bottom.left()).abs() < 0.05);
            assert!((keys[count - 1].right() - b.main_bottom.right()).abs() < 0.05);
            for pair in keys.windows(2) {
                assert!(!pair[0].intersects(pair[1]));
            }
        }
    }
}
