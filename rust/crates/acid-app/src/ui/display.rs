//! The readout well: pattern id and tempo in the normal proportional face font, with an optional dim caption.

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

/// The same digits, for call sites that want to reason about the label: the unit is silkscreened inside the well as its
/// dim caption, never squeezed into its three characters.
pub fn format_tempo_with_unit(bpm: f32) -> String {
    format_tempo(bpm)
}

/// Seconds at `tick` in 4/4 at `bpm`: 96 ticks per bar, four quarter notes per bar.
pub fn song_seconds(tick: u64, bpm: f32) -> f32 {
    let bars = tick as f64 / f64::from(crate::arrangement::TICKS_PER_BAR);
    (bars * 240.0 / f64::from(bpm.max(1.0))) as f32
}

/// Whole seconds as `M:SS`, truncated.
pub fn format_clock(seconds: f32) -> String {
    let whole = seconds.max(0.0) as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// Paint `text` in a recessed well, in the normal proportional legend font fitted to the well's width. A non-empty
/// `caption` is painted right-aligned in the dim silk, with the value left-aligned beside it through
/// [`super::arrow_selector::paint_well`]; an empty caption keeps the value centred in the same well.
pub fn paint_display(
    painter: &Painter,
    rect: Rect,
    text: &str,
    caption: &str,
    scale: f32,
    p: &theme::Palette,
) {
    let value = text.trim();
    if !caption.is_empty() {
        super::arrow_selector::paint_well(
            painter,
            rect,
            value,
            super::arrow_selector::value_ink(true, p),
            caption,
            scale,
            p,
        );
        return;
    }
    painter.rect_filled(rect, 3.0 * scale, p.well);
    painter.rect_stroke(
        rect,
        3.0 * scale,
        p.silkscreen_stroke(scale),
        egui::StrokeKind::Inside,
    );
    let base = theme::legend((rect.height() * 0.60).max(8.0 * scale));
    let pad = 4.0 * scale;
    let font = super::boxed::fitted_font(painter, value, base, rect.width() - 2.0 * pad);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        value,
        font,
        super::arrow_selector::value_ink(true, p),
    );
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
    fn song_seconds_uses_the_tempo_and_96_ticks_per_bar() {
        assert!((song_seconds(0, 120.0) - 0.0).abs() < 1e-4);
        assert!(
            (song_seconds(96, 120.0) - 2.0).abs() < 1e-4,
            "one 120 BPM bar is 2 s"
        );
        assert!((song_seconds(4 * 96, 60.0) - 16.0).abs() < 1e-4);
    }

    #[test]
    fn format_clock_prints_whole_seconds_as_m_ss() {
        assert_eq!(format_clock(0.0), "0:00");
        assert_eq!(format_clock(65.9), "1:05");
        assert_eq!(format_clock(310.0), "5:10");
    }

    #[test]
    fn pattern_ids_render_bank_and_number() {
        assert_eq!(format_pattern(PatternId { bank: 0, number: 0 }), "A1");
        assert_eq!(format_pattern(PatternId { bank: 7, number: 7 }), "H8");
    }

    type PaintedText = (String, egui::FontId, egui::Color32, Rect);

    /// Paint `text`/`caption` through a fresh egui context twice, so the second frame has real glyph metrics, and return
    /// every text shape as `(text, font, colour, bounds)` plus every rect shape's rect.
    fn paint(well: Rect, text: &str, caption: &str) -> (Vec<PaintedText>, Vec<Rect>) {
        let palette = &theme::BLACK;
        let mut painted = Vec::new();
        for _ in 0..2 {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| paint_display(ui.painter(), well, text, caption, 1.0, palette),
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
        fn walk(shape: &egui::Shape, texts: &mut Vec<PaintedText>, others: &mut Vec<Rect>) {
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
        (texts, others)
    }

    /// With no caption the well paints its trimmed value centred, as one proportional text shape, with no bar shapes
    /// beyond the well's own fill and outline.
    #[test]
    fn paint_display_paints_the_trimmed_value_as_centred_proportional_text() {
        let well = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(90.0, 36.0));
        let palette = &theme::BLACK;
        let (texts, others) = paint(well, " 99", "");
        assert_eq!(texts.len(), 1, "one value is painted: {texts:?}");
        let (value, font, color, bounds) = &texts[0];
        assert_eq!(value, "99", "the tempo's padding is trimmed");
        assert_eq!(font.family, egui::FontFamily::Proportional);
        assert!(
            (font.size - well.height() * 0.60).abs() < 0.1,
            "legend size at 60 % of the well: {font:?}"
        );
        assert_eq!(*color, palette.led_accent);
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

    /// A captioned well delegates to the arrow selector's well painter: the trimmed value sits left in the value ink and
    /// the caption sits right in the dim silk, both at the same 60 % legend size.
    #[test]
    fn paint_display_with_a_caption_paints_value_left_and_dim_caption_right() {
        let well = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(140.0, 36.0));
        let palette = &theme::BLACK;
        let (texts, others) = paint(well, " A1", "PTN");
        assert_eq!(
            texts.len(),
            2,
            "a value and a caption are painted: {texts:?}"
        );
        let (value, value_font, value_color, value_bounds) = &texts[0];
        let (caption, caption_font, caption_color, caption_bounds) = &texts[1];
        assert_eq!(value, "A1");
        assert_eq!(caption, "PTN");
        assert_eq!(value_font.family, egui::FontFamily::Proportional);
        assert!(
            (value_font.size - well.height() * 0.60).abs() < 0.1,
            "legend size at 60 % of the well: {value_font:?}"
        );
        assert_eq!(caption_font.size, value_font.size, "the pair shares a font");
        assert_eq!(*value_color, palette.led_accent);
        assert_eq!(*caption_color, palette.silkscreen_dim);
        assert!(
            value_bounds.left() >= well.left() && value_bounds.right() < caption_bounds.left(),
            "the value is left of the caption: {value_bounds:?} vs {caption_bounds:?}"
        );
        assert!(
            caption_bounds.right() <= well.right(),
            "the caption stays inside the well: {caption_bounds:?} vs {well:?}"
        );
        assert!(
            (value_bounds.left() - well.left()).abs() > 1.0
                && (well.right() - caption_bounds.right()).abs() > 1.0,
            "both leave the well's padding: {value_bounds:?}, {caption_bounds:?} vs {well:?}"
        );
        assert!(
            others.iter().all(|rect| *rect == well),
            "only the well's own fill and outline are rect shapes: {others:?}"
        );
    }
}
