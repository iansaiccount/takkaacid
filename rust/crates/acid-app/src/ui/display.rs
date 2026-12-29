//! The readout well: pattern id and tempo in the normal proportional face font.

use acid_core::pattern::PatternId;
use acid_core::timing::clamp_bpm;
use egui::{Align2, Painter, Rect};

use super::theme;

/// The pattern's name as the window shows it: `A1`..`H8`.
pub fn format_pattern(id: PatternId) -> String {
    id.to_string()
}

/// Three characters of tempo, clamped to the panel's range and rounded to whole BPM.
pub fn format_tempo(bpm: f32) -> String {
    let bpm = clamp_bpm(bpm).round() as i32;
    format!("{bpm:>3}")
}

/// The same digits, for call sites that want to reason about the label: the unit is *silkscreened beside*
/// the window, never squeezed into its three characters.
pub fn format_tempo_with_unit(bpm: f32) -> String {
    format_tempo(bpm)
}

/// Paint `text` centred in a recessed well, in the normal proportional legend font fitted to the well's width.
pub fn paint_display(painter: &Painter, rect: Rect, text: &str, scale: f32, p: &theme::Palette) {
    painter.rect_filled(rect, 3.0 * scale, p.well);
    painter.rect_stroke(
        rect,
        3.0 * scale,
        p.silkscreen_stroke(scale),
        egui::StrokeKind::Inside,
    );
    let value = text.trim();
    let base = theme::legend((rect.height() * 0.45).max(8.0 * scale));
    let pad = 4.0 * scale;
    let font = super::boxed::fitted_font(painter, value, base, rect.width() - 2.0 * pad);
    painter.text(rect.center(), Align2::CENTER_CENTER, value, font, p.text);
}
#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::timing::{MAX_BPM, MIN_BPM};
    use egui::Pos2;

    #[test]
    fn tempo_is_three_plain_digits_within_the_panel_range() {
        assert_eq!(format_tempo(130.0), "130");
        assert_eq!(format_tempo(99.4), " 99");
        assert_eq!(format_tempo(1000.0), "300");
        assert_eq!(format_tempo(10.0), " 40");
        assert_eq!(format_tempo(99.6), "100");
        assert_eq!(format_tempo(MIN_BPM), " 40");
        assert_eq!(format_tempo(MAX_BPM), "300");
    }

    #[test]
    fn pattern_ids_render_bank_and_number() {
        assert_eq!(format_pattern(PatternId { bank: 0, number: 0 }), "A1");
        assert_eq!(format_pattern(PatternId { bank: 7, number: 7 }), "H8");
    }

    /// The well paints its trimmed value once, as a proportional text shape centred in the well, with no bar shapes beyond
    /// the well's own fill and outline.
    #[test]
    fn paint_display_paints_the_trimmed_value_as_centred_proportional_text() {
        let well = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(90.0, 36.0));
        let palette = &theme::BLACK;
        let mut painted = Vec::new();
        // Two frames: the first warms egui's fonts, so the second has real glyph metrics for the fitted font.
        for _ in 0..2 {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 200.0))),
                    ..Default::default()
                },
                |ui| paint_display(ui.painter(), well, " 99", 1.0, palette),
            );
            output.textures_delta.clear();
            painted = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
        }
        let mut texts = Vec::new();
        let mut others = Vec::new();
        fn walk(
            shape: &egui::Shape,
            texts: &mut Vec<(String, egui::FontId, egui::Color32, Rect)>,
            others: &mut Vec<Rect>,
        ) {
            match shape {
                egui::Shape::Text(text) => texts.push((
                    text.galley.text().to_string(),
                    text.galley.job.sections[0].format.font_id.clone(),
                    text.fallback_color,
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::Shape::Rect(rect) => others.push(rect.rect),
                egui::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, texts, others))
                }
                _ => {}
            }
        }
        for shape in &painted {
            walk(shape, &mut texts, &mut others);
        }
        assert_eq!(texts.len(), 1, "one value is painted: {texts:?}");
        let (value, font, color, bounds) = &texts[0];
        assert_eq!(value, "99", "the tempo's padding is trimmed");
        assert_eq!(font.family, egui::FontFamily::Proportional);
        assert!(
            (font.size - well.height() * 0.45).abs() < 0.1,
            "legend size at 45 % of the well: {font:?}"
        );
        assert_eq!(*color, palette.text);
        assert!(
            (bounds.center() - well.center()).length() < 0.5,
            "the value is centred in the well: {bounds:?} vs {well:?}"
        );
        assert!(
            bounds.width() <= well.width(),
            "the fitted value stays inside the well: {bounds:?} vs {well:?}"
        );
        assert!(
            others.iter().all(|rect| *rect == well),
            "only the well's own fill and outline are rect shapes: {others:?}"
        );
    }
}
