//! A wave's shape drawn as a small polyline, for the `WAVEFORM` (acid) and `WAVE` (Junior) selectors.
//!
//! The picture is the wave's own shape as an egui polyline, never a font glyph. Each catalogue maps to its glyphs in
//! one `match` written out in full; the saw is the one shape both machines share, so its points are a single constant.

use acid_core::junior::Wave;
use acid_core::oscillator::Waveform;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

/// A rising saw: ramps up, then drops back to the bottom at the right edge.
const SAW: &[(f32, f32)] = &[(0.0, 0.10), (0.86, 0.90), (0.86, 0.10), (1.0, 0.10)];

/// A square: high for the first half, low for the second.
const SQUARE: &[(f32, f32)] = &[
    (0.0, 0.90),
    (0.50, 0.90),
    (0.50, 0.10),
    (1.0, 0.10),
    (1.0, 0.90),
];

/// A pulse: a narrow high duty, the Junior's square.
const PULSE: &[(f32, f32)] = &[
    (0.0, 0.90),
    (0.26, 0.90),
    (0.26, 0.10),
    (1.0, 0.10),
    (1.0, 0.90),
];

/// A triangle: ramps up, then down.
const TRIANGLE: &[(f32, f32)] = &[(0.0, 0.10), (0.50, 0.90), (1.0, 0.10)];

/// A sine, sampled as a polyline.
const SINE: &[(f32, f32)] = &[
    (0.00, 0.50),
    (0.08, 0.74),
    (0.17, 0.90),
    (0.25, 0.95),
    (0.33, 0.90),
    (0.42, 0.74),
    (0.50, 0.50),
    (0.58, 0.26),
    (0.67, 0.10),
    (0.75, 0.05),
    (0.83, 0.10),
    (0.92, 0.26),
    (1.00, 0.50),
];

/// Stroke a normalized polyline into `rect`. Points are `(x, y)` with `x` left-to-right `0..1` and `y` bottom-to-top
/// `0..1`.
fn stroke_points(painter: &Painter, rect: Rect, points: &[(f32, f32)], ink: Color32, width: f32) {
    // A little breathing room so the wave does not touch the well's edges.
    let rect = rect.shrink(rect.width().min(rect.height()) * 0.08);
    let line: Vec<Pos2> = points
        .iter()
        .map(|(x, y)| {
            Pos2::new(
                rect.left() + x * rect.width(),
                rect.bottom() - y * rect.height(),
            )
        })
        .collect();
    painter.add(Shape::line(line, Stroke::new(width, ink)));
}

/// Draw one acid oscillator wave's shape.
pub fn draw_waveform(painter: &Painter, rect: Rect, wave: Waveform, ink: Color32, width: f32) {
    let points = match wave {
        Waveform::Saw => SAW,
        Waveform::Square => SQUARE,
        Waveform::Sine => SINE,
        Waveform::Triangle => TRIANGLE,
    };
    stroke_points(painter, rect, points, ink, width);
}

/// Draw one Junior DCO wave's shape.
pub fn draw_wave(painter: &Painter, rect: Rect, wave: Wave, ink: Color32, width: f32) {
    let points = match wave {
        Wave::Saw => SAW,
        Wave::Pulse => PULSE,
    };
    stroke_points(painter, rect, points, ink, width);
}
