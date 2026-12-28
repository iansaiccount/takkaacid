//! The performance band's upper-row helpers: `STRETCH` and `QUALITY` at the left, and the CHOPPER's `RESET`
//! immediately left of the `RANDOM` box.
//!
//! The box's own cells (`REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, the scale/`AMOUNT` dial) are in
//! `ui::random_box`. The left side of the upper row stays open for the CHOPPER's and the pitched sample players'
//! `STRETCH` and `QUALITY` keys, and for RE-PLAYER's `REPITCH`/`RESTART` keys.

use eframe::egui::{Pos2, Rect, vec2};

use crate::device::DeviceKind;

use super::layout;

/// Design width of the `STRETCH` key at the left of the upper row, shared by the CHOPPER and the pitched sample players.
const STRETCH_KEY_WIDTH: f32 = 104.0;

/// Design width of the `QUALITY` key shared by the CHOPPER and the pitched sample players, immediately right of
/// `STRETCH`.
const QUALITY_KEY_WIDTH: f32 = 104.0;

/// The `STRETCH` key cell: the left side of the performance band's upper row, shared by the CHOPPER and the pitched
/// sample-player faces.
pub fn stretch_cell(l: &layout::PanelLayout, _s: f32) -> Rect {
    let row = l.perform_top;
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let width = (STRETCH_KEY_WIDTH * unit).min(row.width()).max(0.0);
    Rect::from_min_size(Pos2::new(row.left(), row.top()), vec2(width, row.height()))
}

/// The `QUALITY` key cell shared by the CHOPPER and the pitched sample players: immediately right of `STRETCH` in the
/// performance band's upper row, one `UPPER_GAP` away and clamped inside the row at small scales.
pub fn quality_cell(l: &layout::PanelLayout, s: f32) -> Rect {
    let row = l.perform_top;
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let left = stretch_cell(l, s).right() + layout::UPPER_GAP * unit;
    let width = (QUALITY_KEY_WIDTH * unit)
        .min((row.right() - left).max(0.0))
        .max(0.0);
    Rect::from_min_size(Pos2::new(left, row.top()), vec2(width, row.height()))
}

/// The CHOPPER's `RESET` key in the performance band's upper row, immediately left of the `RANDOM` box.
pub fn reset_cell(l: &layout::PanelLayout, _s: f32) -> Rect {
    let row = l.perform_top;
    let unit = (row.height() / layout::PERFORM_TOP_ROW_HEIGHT).max(0.0);
    let box_left = super::random_box::layout(l, DeviceKind::Chopper)
        .outer
        .left();
    let gap = layout::UPPER_GAP * unit;
    let width = (layout::RESET_WIDTH * unit).min(row.width()).max(0.0);
    let right = (box_left - gap).clamp(row.left(), row.right());
    let left = (right - width).max(row.left());
    Rect::from_min_max(Pos2::new(left, row.top()), Pos2::new(right, row.bottom()))
}
