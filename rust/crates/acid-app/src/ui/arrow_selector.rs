//! The BARS-style arrow selector shared by `RANDOM`'s `BARS` cadence picker and `DEVICE`'s transpose selector:
//! two stacked arrow keys on the left and a recessed value well on the right, all the cell's height.

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, vec2};

use super::{boxed, stepper, theme};

/// The three parts of a selector cell: the up and down arrow keys and the value well.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowLayout {
    pub up: Rect,
    pub down: Rect,
    pub display: Rect,
}

/// Lay the two stacked arrow keys and the value well out across `cell`'s full height.
pub fn layout(cell: Rect) -> ArrowLayout {
    let unit = (cell.height() / boxed::DIAL_BAND_HEIGHT).max(0.0);
    let key_w = (24.0 * unit).min(cell.width() * 0.35).max(1.0);
    let gap = 2.0 * unit;
    let half = ((cell.height() - gap) / 2.0).max(1.0);
    let up = Rect::from_min_size(Pos2::new(cell.left(), cell.top()), vec2(key_w, half));
    let down_top = cell.top() + half + gap;
    let down = Rect::from_min_size(
        Pos2::new(cell.left(), down_top),
        vec2(key_w, (cell.bottom() - down_top).max(1.0)),
    );
    let display_left = (cell.left() + key_w + gap).min(cell.right());
    let display = Rect::from_min_max(Pos2::new(display_left, cell.top()), cell.max);
    ArrowLayout { up, down, display }
}

/// Paint one stacked arrow key: its face and arrow, with the hover ring and pointing-hand cursor when `hovered`.
pub fn paint_arrow(
    painter: &Painter,
    rect: Rect,
    up: bool,
    hovered: bool,
    scale: f32,
    p: &theme::Palette,
) {
    theme::key_face(painter, rect, scale, false, p);
    stepper::paint_arrow(painter, rect, up, p.silkscreen);
    if hovered {
        theme::key_ring(painter, rect, scale, false, p);
        painter
            .ctx()
            .set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// The ink a well prints its value in: the accent while the control is changed or active, the dim silk at neutral.
pub fn value_ink(changed: bool, p: &theme::Palette) -> Color32 {
    if changed {
        p.led_accent
    } else {
        p.silkscreen_dim
    }
}

/// The width the painter gives `text` at `font`.
fn advance(painter: &Painter, text: &str, font: &FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font.clone(), Color32::PLACEHOLDER)
        .rect
        .width()
}

/// The font that fits `value` and `caption` side by side across `available`, shrinking both together only when the base
/// font would make them collide. One font keeps the pair on the same baseline and weight, and a pair that already fits
/// keeps the base font untouched.
fn well_font(
    painter: &Painter,
    value: &str,
    caption: &str,
    base: FontId,
    available: f32,
    gap: f32,
) -> FontId {
    let width = advance(painter, value, &base) + advance(painter, caption, &base);
    if width <= available || width <= 0.0 || available <= 0.0 {
        return base;
    }
    let room = (available - gap).max(0.0);
    let mut size = (base.size * room / width).max(1.0);
    let mut font = FontId::new(size, base.family.clone());
    // The proportional advance is not exactly linear in size, so re-measure once and settle the residual.
    let measured = advance(painter, value, &font) + advance(painter, caption, &font);
    if measured > room && measured > 0.0 {
        size = (size * room / measured).max(1.0);
        font = FontId::new(size, base.family);
    }
    font
}

/// Paint the selector's recessed value well: `value` left-aligned in `value_color`, `caption` right-aligned dim. Both
/// shrink together when a long pair (like `1/16` and `GRID`) would otherwise overlap across the well.
#[allow(clippy::too_many_arguments)]
pub fn paint_well(
    painter: &Painter,
    rect: Rect,
    value: &str,
    value_color: Color32,
    caption: &str,
    scale: f32,
    p: &theme::Palette,
) {
    painter.rect_filled(rect, 3.0 * scale, p.well);
    painter.rect_stroke(
        rect,
        3.0 * scale,
        p.silkscreen_stroke(scale),
        egui::StrokeKind::Inside,
    );
    let base = theme::legend((rect.height() * 0.60).max(8.0 * scale));
    let unit = (rect.height() / boxed::DIAL_BAND_HEIGHT).max(0.0);
    let pad = 6.0 * unit;
    let font = well_font(
        painter,
        value,
        caption,
        base,
        rect.width() - 2.0 * pad,
        2.0 * unit,
    );
    painter.text(
        Pos2::new(rect.left() + pad, rect.center().y),
        Align2::LEFT_CENTER,
        value,
        font.clone(),
        value_color,
    );
    painter.text(
        Pos2::new(rect.right() - pad, rect.center().y),
        Align2::RIGHT_CENTER,
        caption,
        font,
        p.silkscreen_dim,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::boxed;
    use eframe::egui::{Pos2, Rect, vec2};

    #[test]
    fn value_ink_is_the_accent_when_changed_and_the_dim_silk_at_neutral() {
        let p = &theme::BLACK;
        assert_eq!(value_ink(true, p), p.led_accent);
        assert_eq!(value_ink(false, p), p.silkscreen_dim);
    }

    #[test]
    fn the_selector_is_two_stacked_arrows_and_a_value_well_at_every_scale() {
        for factor in [0.65, 1.0, 1.6] {
            let cell = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(100.0, 42.0) * factor);
            let a = layout(cell);
            let unit = cell.height() / boxed::DIAL_BAND_HEIGHT;
            assert!(
                (a.up.width() - 24.0 * unit).abs() < 0.05,
                "up width at {factor}x"
            );
            assert!(
                (a.down.width() - 24.0 * unit).abs() < 0.05,
                "down width at {factor}x"
            );
            assert!(
                (a.up.height() - 20.0 * unit).abs() < 0.05,
                "up height at {factor}x"
            );
            assert!(
                (a.down.height() - 20.0 * unit).abs() < 0.05,
                "down height at {factor}x"
            );
            assert!((a.up.left() - cell.left()).abs() < 0.05);
            assert!((a.down.left() - cell.left()).abs() < 0.05);
            assert!((a.up.top() - cell.top()).abs() < 0.05);
            assert!((a.down.bottom() - cell.bottom()).abs() < 0.05);
            assert!(
                (a.down.top() - a.up.bottom() - 2.0 * unit).abs() < 0.05,
                "arrow gap at {factor}x"
            );
            assert!(
                (a.display.left() - cell.left() - 26.0 * unit).abs() < 0.05,
                "well left at {factor}x"
            );
            assert!(
                (a.display.right() - cell.right()).abs() < 0.05,
                "well right at {factor}x"
            );
            assert!((a.display.top() - cell.top()).abs() < 0.05);
            assert!((a.display.bottom() - cell.bottom()).abs() < 0.05);
            assert!(
                (a.display.width() - 74.0 * unit).abs() < 0.05,
                "well width at {factor}x"
            );
            for piece in [a.up, a.down, a.display] {
                assert!(
                    cell.contains_rect(piece),
                    "piece escapes cell at {factor}x: {piece:?}"
                );
            }
            assert!(!a.up.intersects(a.down));
            assert!(!a.up.intersects(a.display));
            assert!(!a.down.intersects(a.display));
        }
    }
}
