//! The two lock keys: the keyboard lock and the automation lock.
//!
//! Both surfaces — a strip cell and a mixer strip — draw the same two keys from here, so the icons cannot drift apart. The
//! icons are shapes, never font glyphs: a rounded keycap with three key ticks for the keyboard lock and a frame with a
//! stepped envelope line for the automation lock. A lit key is drawn in the palette's accent colour.
//!
//! The keys ask; they never change the lock. The click and learn wiring lives in `strip` and `mixer_panel`.

use eframe::egui::{self, Painter, Pos2, Rect, Shape, Stroke};

use super::theme::{self, Palette};

/// The two locks a strip carries.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum LockIcon {
    /// Keyboard lock: controller and computer-keyboard notes play only the locked device.
    Keyboard,
    /// Automation lock: focused controller mappings resolve to the locked device.
    Automation,
}

/// Paint one lock key in `rect`: a keycap face, its icon, and the accent colour while the lock is lit.
pub fn paint_lock_key(
    painter: &Painter,
    rect: Rect,
    icon: LockIcon,
    lit: bool,
    scale: f32,
    palette: &Palette,
) {
    let face = if lit {
        palette.panel_raised
    } else {
        palette.key_face
    };
    painter.rect_filled(rect, theme::KEY_CORNER * scale, face);
    let ink = if lit {
        palette.led_accent
    } else {
        palette.silkscreen
    };
    let outline = if lit {
        palette.led_accent
    } else {
        palette.silkscreen_dim
    };
    painter.rect_stroke(
        rect,
        theme::KEY_CORNER * scale,
        Stroke::new(scale.max(1.0), outline),
        egui::StrokeKind::Inside,
    );
    match icon {
        LockIcon::Keyboard => paint_keyboard(painter, rect, ink, scale),
        LockIcon::Automation => paint_automation(painter, rect, ink, scale),
    }
}

/// A small rounded keycap with three key ticks.
fn paint_keyboard(painter: &Painter, rect: Rect, ink: egui::Color32, scale: f32) {
    let side = (rect.height() * 0.56).min(rect.width() * 0.56);
    let cap = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    let stroke = Stroke::new(scale.max(1.0), ink);
    painter.rect_stroke(
        cap,
        (side * 0.18).max(1.0),
        stroke,
        egui::StrokeKind::Inside,
    );
    let top = cap.top() + side * 0.34;
    let bottom = cap.bottom() - side * 0.18;
    for tick in 1..=3 {
        let x = cap.left() + side * (0.18 + 0.22 * tick as f32);
        painter.line_segment([Pos2::new(x, top), Pos2::new(x, bottom)], stroke);
    }
}

/// A small frame with a stepped envelope line.
fn paint_automation(painter: &Painter, rect: Rect, ink: egui::Color32, scale: f32) {
    let height = rect.height() * 0.56;
    let width = (rect.width() * 0.6).min(height * 1.45);
    let frame = Rect::from_center_size(rect.center(), egui::vec2(width, height));
    let stroke = Stroke::new(scale.max(1.0), ink);
    painter.rect_stroke(
        frame,
        (height * 0.18).max(1.0),
        stroke,
        egui::StrokeKind::Inside,
    );
    let left = frame.left() + width * 0.12;
    let right = frame.right() - width * 0.12;
    let span = right - left;
    let low = frame.bottom() - height * 0.22;
    let mid = frame.top() + height * 0.5;
    let high = frame.top() + height * 0.22;
    painter.add(Shape::line(
        vec![
            Pos2::new(left, low),
            Pos2::new(left + span * 0.22, low),
            Pos2::new(left + span * 0.22, high),
            Pos2::new(left + span * 0.44, high),
            Pos2::new(left + span * 0.44, mid),
            Pos2::new(left + span * 0.64, mid),
            Pos2::new(left + span * 0.64, low),
            Pos2::new(right, low),
        ],
        stroke,
    ));
}
