//! Thin border and legend for a group of face controls (ADSR, LFO1, LFO2, AUTO).
//!
//! One painter for all four groups so their box height, corner radius, legend font, inset and vertical placement cannot
//! drift apart. The legend sits on the top border with a panel-coloured gap behind it, like a fieldset.

use eframe::egui::{Painter, Pos2, Rect};

use super::theme;

/// Design size of a group legend, matching the face's small silkscreen labels.
const LEGEND_SIZE: f32 = 9.0;
/// Design distance from the group's left edge to the legend text.
const LEGEND_INSET: f32 = 10.0;
/// Horizontal padding around the legend text that masks the border beneath it.
const LEGEND_PAD: f32 = 4.0;
/// Design corner radius of a group border.
const CORNER: f32 = 4.0;

/// Draw a thin rounded border around `rect` with `legend` centred on its top edge.
pub fn frame(painter: &Painter, rect: Rect, legend: &str, scale: f32, p: &theme::Palette) {
    painter.rect_stroke(
        rect,
        CORNER * scale,
        p.silkscreen_stroke(scale),
        eframe::egui::StrokeKind::Inside,
    );
    let font = theme::legend(LEGEND_SIZE * scale);
    let galley = painter.layout_no_wrap(legend.to_string(), font, p.silkscreen);
    let text_pos = Pos2::new(
        rect.left() + LEGEND_INSET * scale,
        rect.top() - galley.size().y * 0.5,
    );
    let mask = Rect::from_min_size(
        Pos2::new(text_pos.x - LEGEND_PAD * scale, text_pos.y),
        eframe::egui::vec2(galley.size().x + 2.0 * LEGEND_PAD * scale, galley.size().y),
    );
    painter.rect_filled(mask, 0.0, p.panel);
    painter.galley(text_pos, galley, p.silkscreen);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput, Shape, Stroke};

    fn walk(
        shape: &Shape,
        texts: &mut Vec<String>,
        strokes: &mut Vec<(Rect, Stroke)>,
        fills: &mut Vec<Rect>,
    ) {
        match shape {
            Shape::Text(text) => texts.push(text.galley.text().to_string()),
            Shape::Rect(rect) => {
                if rect.stroke.width > 0.0 {
                    strokes.push((rect.rect, rect.stroke));
                } else {
                    fills.push(rect.rect);
                }
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, texts, strokes, fills);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn a_group_frame_paints_one_border_and_its_legend_on_the_top_edge() {
        let ctx = Context::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                eframe::egui::vec2(400.0, 200.0),
            )),
            ..Default::default()
        };
        let target = Rect::from_min_size(Pos2::new(20.0, 20.0), eframe::egui::vec2(160.0, 62.0));
        let mut output = ctx.run_ui(input, |ui| {
            frame(ui.painter(), target, "ADSR", 1.0, &theme::BLACK);
        });
        output.textures_delta.clear();
        let mut texts = Vec::new();
        let mut strokes = Vec::new();
        let mut fills = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts, &mut strokes, &mut fills);
        }
        assert_eq!(texts, vec!["ADSR".to_string()]);
        assert!(texts.iter().all(|text| text.is_ascii()));
        assert!(strokes.iter().any(|(rect, stroke)| {
            stroke.color == theme::BLACK.silkscreen_dim
                && (rect.min - target.min).length() < 0.01
                && (rect.max - target.max).length() < 0.01
        }));
        // The legend has a panel-coloured gap behind it so the top border does not run through the letters.
        assert!(fills.iter().any(|rect| {
            (rect.top() - target.top()).abs() < 8.0
                && rect.left() >= target.left()
                && rect.right() <= target.right()
        }));
    }
}
