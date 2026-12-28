//! The bordered `DEVICE` section in the performance band.
//!
//! One knob-column wide and two LFO boxes tall, directly under `ADSR`: the heading column carries the box title and,
//! on the faces that have one, the patch/sample/break heading button in the bottom row; the top row is where the
//! face's own keys sit; the bottom row holds the BARS-style transpose selector, right-aligned to the inner wall. `DRUMS`
//! has no section.

use std::sync::Arc;

use eframe::egui::{self, Pos2, Rect, Ui, vec2};

use crate::device::DeviceKind;
use crate::midi;
use crate::state::SharedState;

use super::{
    PanelState, arrow_selector, boxed, layout, learn, panel, section_box, theme, tips, transport,
};

/// The `DEVICE` box's geometry, in window pixels. Every field is `Rect::NOTHING` on `DRUMS`.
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

fn empty() -> DeviceBoxLayout {
    DeviceBoxLayout {
        outer: Rect::NOTHING,
        heading: Rect::NOTHING,
        patch: Rect::NOTHING,
        main_top: Rect::NOTHING,
        main_bottom: Rect::NOTHING,
        trans: Rect::NOTHING,
        trans_up: Rect::NOTHING,
        trans_down: Rect::NOTHING,
        trans_display: Rect::NOTHING,
    }
}

/// Lay the `DEVICE` section out inside the performance band for `kind`.
///
/// The box is the left-hand column of the performance band's three sections (under `ADSR`). The patch/sample/break
/// heading cell is the heading column's width at the top row's 42 design-px key height, left at the inner wall and
/// centred in the bottom row; the transpose selector is `layout::BARS_WIDTH` wide at the same height, right-aligned to
/// the inner wall and centred in the bottom row. `DRUMS` gets an empty layout.
pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> DeviceBoxLayout {
    match kind {
        DeviceKind::Drums => empty(),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Juno
        | DeviceKind::Tx81z
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            let section = section_box::section(l, section_box::Column::Device);
            let band = l.perform_top.union(l.perform.area);
            let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
            let key_height = section.main_top.height();
            let row_center = section.main_bottom.center().y;
            let patch = Rect::from_min_size(
                Pos2::new(section.inner.left(), row_center - key_height * 0.5),
                vec2(section.heading.width(), key_height),
            );
            let trans_width = layout::BARS_WIDTH * unit;
            let trans = Rect::from_min_size(
                Pos2::new(
                    section.inner.right() - trans_width,
                    row_center - key_height * 0.5,
                ),
                vec2(trans_width, key_height),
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
    }
}

/// Split the box's top row into `count` equal cells for the face's own keys.
pub fn top_cells(b: &DeviceBoxLayout, count: usize) -> Vec<Rect> {
    section_box::cells(b.main_top, count)
}

/// Draw the `DEVICE` box for the face on the panel: border, title and the transpose selector.
///
/// The face panels draw their own heading button and keys into [`layout`]'s `patch` and [`top_cells`]; on the acid,
/// which has neither, only the frame and the transpose selector are drawn.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let b = layout(l, kind);
    if b.outer == Rect::NOTHING {
        return;
    }
    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "DEVICE", "", s, p);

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
    let colour = if semitones == 0 {
        p.silkscreen_dim
    } else {
        p.led_accent
    };
    arrow_selector::paint_well(
        ui.painter(),
        b.trans_display,
        &format!("{semitones:+}"),
        colour,
        "TRANS",
        s,
        p,
    );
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
    fn the_device_box_is_the_left_column_and_empty_on_drums() {
        let l = layout::layout(window(1.0));
        let b = layout(&l, DeviceKind::Acid);
        let s = section_box::section(&l, section_box::Column::Device);
        assert_eq!(b.outer, s.outer);
        assert_eq!(b.heading, s.heading);
        assert_eq!(b.main_top, s.main_top);
        assert_eq!(b.main_bottom, s.main_bottom);
        assert!((b.outer.width() - 312.0).abs() < 0.05);
        assert!((b.outer.height() - 112.0).abs() < 0.05);
        assert_eq!(layout(&l, DeviceKind::Drums).outer, Rect::NOTHING);
        assert_eq!(layout(&l, DeviceKind::Drums), empty());
    }

    #[test]
    fn the_patch_cell_and_transpose_selector_sit_in_the_bottom_row_at_every_scale() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let b = layout(&l, DeviceKind::Acid);
            let s = section_box::section(&l, section_box::Column::Device);
            let band = l.perform_top.union(l.perform.area);
            let unit = band.height() / layout::PERFORM_BAND_HEIGHT;
            assert!((b.patch.left() - s.inner.left()).abs() < 0.05);
            assert!((b.patch.width() - s.heading.width()).abs() < 0.05);
            assert!((b.patch.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.patch.center().y - s.main_bottom.center().y).abs() < 0.05);
            assert!((b.trans.width() - layout::BARS_WIDTH * unit).abs() < 0.05);
            assert!((b.trans.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.trans.right() - s.inner.right()).abs() < 0.05);
            assert!((b.trans.center().y - s.main_bottom.center().y).abs() < 0.05);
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
    fn top_cells_split_the_top_row_into_equal_cells() {
        let l = layout::layout(window(1.0));
        let b = layout(&l, DeviceKind::Acid);
        assert!(top_cells(&b, 0).is_empty());
        for count in [2, 4] {
            let cells = top_cells(&b, count);
            assert_eq!(cells.len(), count);
            assert_eq!(cells, section_box::cells(b.main_top, count));
            assert!((cells[0].left() - b.main_top.left()).abs() < 0.05);
            assert!((cells[count - 1].right() - b.main_top.right()).abs() < 0.05);
            for pair in cells.windows(2) {
                assert!(!pair[0].intersects(pair[1]));
            }
            for cell in cells {
                assert!(b.main_top.contains_rect(cell));
            }
        }
    }
}
