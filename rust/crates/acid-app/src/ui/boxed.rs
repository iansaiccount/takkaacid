//! The boxed-control language shared by the mixer's effect rows and the face's LFO/ADSR boxes.
//!
//! A box is a 56 design-px high rectangle with a title in its top-left corner, three small dials across the middle and
//! a right-hand column that holds either two stacked keys (like the reverb's `ON`/`SEND`), one centred key, or a fourth
//! dial. One geometry function and one painter set keep the mixer and the LFO/ADSR rows looking like one instrument.

use eframe::egui::{self, Align2, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

use super::{knob, text, theme, transport};

/// Design height of one boxed row; the mixer's band rows and the LFO/ADSR boxes share it.
pub const BOX_HEIGHT: f32 = 56.0;
/// Design inset of a box's content from its outline.
pub const PAD: f32 = 3.0;
/// The heading's share of the inner width.
const HEADING_FRACTION: f32 = 0.30;
/// Design width of the right-hand key/dial column.
const KEY_WIDTH: f32 = 38.0;
/// Design inset of the right-hand column from the inner edge.
const KEY_INSET: f32 = 2.0;
/// Design distance of a dial's circle below the top of its cell.
const KNOB_DROP: f32 = 4.0;
/// Design radius slack of a boxed dial inside its cell.
const KNOB_RADIUS_INSET: f32 = 10.0;
/// Design inset of a boxed row's dial visual band from its top and bottom outer edges: `PAD + KNOB_DROP` (7).
pub const DIAL_INSET: f32 = PAD + KNOB_DROP;
/// Design height of that visual band inside one boxed row: `BOX_HEIGHT - 2 * DIAL_INSET` (42).
pub const DIAL_BAND_HEIGHT: f32 = BOX_HEIGHT - 2.0 * DIAL_INSET;
/// Design gap between a dial's circle and its caption.
const LABEL_GAP: f32 = 8.0;
/// Design inset of the heading text from its rect.
const HEADING_INSET: f32 = 2.0;
/// Design height of the spare keys under the heading (delay/compressor/vocoder).
const SPARE_HEIGHT: f32 = 18.0;
/// Design inset of the spare keys' bottom edge from the box's outer bottom for a mixer effects row or an LFO/ADSR box:
/// `PAD + 1.0` (4), which keeps them inside the inner edge and clear of the heading text while the spare's height
/// grows upward. The performance band's section boxes align their spares to the bottom row instead (a 10 design px
/// inset), passing that to [`spare_key_at`]/[`spare_keys_at`].
pub const SPARE_BOTTOM_INSET: f32 = PAD + 1.0;
/// Design size of a boxed key's proportional legend.
const KEY_LEGEND_SIZE: f32 = 10.0;

/// The width of one of three equal columns across `area_width`, with the mixer's column gap.
pub fn column_width(area_width: f32) -> f32 {
    (area_width - 2.0 * theme::GAP) / 3.0
}

/// The width of a box's heading column inside an inner width.
pub fn heading_width(inner_width: f32) -> f32 {
    inner_width * HEADING_FRACTION
}

/// The width of one of the three spare keys under a heading column `heading_width` wide.
pub fn spare_width(heading_width: f32) -> f32 {
    ((heading_width - 2.0 * theme::GAP) / 3.0).max(0.0)
}

/// One spare key at `index` of three under a heading whose left edge is `left` and whose width is `heading_width`,
/// for a box whose outer rect is `outer` and whose design unit is `unit`, bottoming `bottom_inset` design px above
/// `outer.bottom()`.
///
/// [`spare_keys_at`] builds its three from this, and a box that draws only one spare key at the same size (the RANDOM
/// box's MONO/POLY key) calls it with the heading width it shares with an LFO box.
pub fn spare_key_at(
    outer: Rect,
    left: f32,
    heading_width: f32,
    unit: f32,
    index: usize,
    bottom_inset: f32,
) -> Rect {
    let height = SPARE_HEIGHT * unit;
    let width = spare_width(heading_width);
    let bottom = outer.bottom() - bottom_inset * unit;
    let top = bottom - height;
    let x = left + index as f32 * (width + theme::GAP);
    Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + width, bottom))
}

/// The three small spare keys at the bottom-left of a box's heading column, for a box whose outer rect is `outer`,
/// whose heading column is `heading` and whose design unit is `unit`, bottoming `bottom_inset` design px above
/// `outer.bottom()`.
pub fn spare_keys_at(outer: Rect, heading: Rect, unit: f32, bottom_inset: f32) -> [Rect; 3] {
    std::array::from_fn(|index| {
        spare_key_at(
            outer,
            heading.left(),
            heading.width(),
            unit,
            index,
            bottom_inset,
        )
    })
}

/// The three small spare keys of an effects row or an LFO/ADSR box, at [`SPARE_BOTTOM_INSET`].
fn spare_keys(outer: Rect, heading: Rect, unit: f32) -> [Rect; 3] {
    spare_keys_at(outer, heading, unit, SPARE_BOTTOM_INSET)
}

/// The furniture of one boxed control row.
pub struct Rects {
    /// The whole box, for the outline.
    pub cell: Rect,
    /// The content inside the outline.
    pub inner: Rect,
    /// The title's corner, top-left inside the box.
    pub heading: Rect,
    /// The three middle dial cells.
    pub knobs: [Rect; 3],
    /// The right column split into two stacked keys, like the reverb's `ON` over `SEND`.
    pub keys: [Rect; 2],
    /// One key centred vertically in the right column, like the plain rows' `ON`.
    pub key: Rect,
    /// The full inner-height right column, where a fourth dial can sit.
    pub right: Rect,
    /// The three small keys under the heading (delay's `FREE`/`PING`, compressor's `FAST`/`SC`/`1/2`,
    /// vocoder's `SOURCE`/`MOD`). Split three ways so a kind that needs a page key beside two keys still fits.
    pub extras: [Rect; 3],
}

/// The vertical visual band of a boxed row's dials inside `cell`, keeping its horizontal extent. `cell` is one box
/// tall (`BOX_HEIGHT` at design), so the [`DIAL_INSET`] margin scales with it.
pub fn dial_band(cell: Rect) -> Rect {
    let unit = cell.height() / BOX_HEIGHT;
    let inset = DIAL_INSET * unit;
    Rect::from_min_max(
        Pos2::new(cell.left(), cell.top() + inset),
        Pos2::new(cell.right(), cell.bottom() - inset),
    )
}

/// Lay out one boxed row inside `cell`. The arithmetic is the mixer effects band's own, so every box is the same size
/// and the controls share one baseline and one right-hand column.
pub fn rects(cell: Rect) -> Rects {
    let unit = cell.height() / BOX_HEIGHT;
    let inner = cell.shrink(PAD * unit);
    let content_right = inner.right() - KEY_INSET * unit;
    let heading_width = heading_width(inner.width());
    let key_width = KEY_WIDTH * unit;
    let heading = Rect::from_min_max(
        inner.min,
        Pos2::new(inner.left() + heading_width, inner.bottom()),
    );
    let key_height = (inner.height() - 5.0 * unit) / 2.0;
    let key_top = inner.top() + 2.0 * unit;
    let keys = [
        Rect::from_min_max(
            Pos2::new(content_right - key_width, key_top),
            Pos2::new(content_right, key_top + key_height),
        ),
        Rect::from_min_max(
            Pos2::new(content_right - key_width, key_top + key_height + 2.0 * unit),
            Pos2::new(content_right, key_top + 2.0 * key_height + 2.0 * unit),
        ),
    ];
    let key = Rect::from_min_max(
        Pos2::new(
            content_right - key_width,
            inner.top() + inner.height() * 0.25,
        ),
        Pos2::new(content_right, inner.top() + inner.height() * 0.75),
    );
    let right = Rect::from_min_max(
        Pos2::new(content_right - key_width, inner.top()),
        Pos2::new(content_right, inner.bottom()),
    );
    let knobs_left = inner.left() + heading_width + theme::GAP;
    let knobs_right = content_right - key_width - theme::GAP;
    let knob_width = (knobs_right - knobs_left - 2.0 * theme::GAP) / 3.0;
    let knob = |index: usize| {
        let x = knobs_left + index as f32 * (knob_width + theme::GAP);
        Rect::from_min_max(
            Pos2::new(x, inner.top()),
            Pos2::new(x + knob_width, inner.bottom()),
        )
    };
    Rects {
        cell,
        inner,
        heading,
        knobs: [knob(0), knob(1), knob(2)],
        keys,
        key,
        right,
        extras: spare_keys(cell, heading, unit),
    }
}

/// The thin line round a boxed row (strip, master, mixer band or LFO/ADSR box): 1 design px, floored at 1 px
/// at small scales.
pub fn outline(painter: &Painter, rect: Rect, scale: f32, palette: &theme::Palette) {
    let width = scale.max(1.0);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(width, palette.silkscreen.gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    );
}

/// The title (and optional dim subtitle) in a box's top-left heading corner.
pub fn heading(
    painter: &Painter,
    heading: Rect,
    title: &str,
    subtitle: &str,
    scale: f32,
    palette: &theme::Palette,
) {
    let title_font = FontId::monospace(10.0 * scale);
    painter.text(
        Pos2::new(
            heading.left() + HEADING_INSET * scale,
            heading.top() + 8.0 * scale,
        ),
        Align2::LEFT_CENTER,
        text::fit(
            painter,
            title,
            title_font.clone(),
            heading.width() - HEADING_INSET * scale,
        ),
        title_font,
        palette.silkscreen,
    );
    if !subtitle.is_empty() {
        let subtitle_font = FontId::proportional(10.0 * scale);
        painter.text(
            Pos2::new(
                heading.left() + HEADING_INSET * scale,
                heading.top() + 22.0 * scale,
            ),
            Align2::LEFT_CENTER,
            text::fit(
                painter,
                subtitle,
                subtitle_font.clone(),
                heading.width() - HEADING_INSET * scale,
            ),
            subtitle_font,
            palette.silkscreen_dim,
        );
    }
}

/// Shrink a caption's font just enough to fit `max_width`, never cutting it with an ellipsis: an LFO key such as
/// `ENV MOD` and an effect caption such as `PRE-DLY` stay whole words at any narrow box.
pub(super) fn fitted_font(painter: &Painter, label: &str, font: FontId, max_width: f32) -> FontId {
    if max_width <= 0.0 {
        return font;
    }
    let width = painter
        .layout_no_wrap(label.to_string(), font.clone(), egui::Color32::PLACEHOLDER)
        .rect
        .width();
    if width <= max_width || width <= 0.0 {
        font
    } else {
        FontId::new((font.size * max_width / width).max(1.0), font.family)
    }
}

/// The circle a boxed dial's face occupies inside its cell, where [`paint_knob`] draws it.
///
/// One geometry for the dial face and anything drawn around it, such as the automated accent ring.
pub fn dial_face(rect: Rect, scale: f32) -> Rect {
    let radius = (rect.height() * 0.5 - KNOB_RADIUS_INSET * scale).max(4.0);
    let centre = Pos2::new(rect.center().x, rect.top() + KNOB_DROP * scale + radius);
    Rect::from_center_size(centre, Vec2::splat(radius * 2.0))
}

/// Paint a boxed dial: a circle, pointer and caption on one baseline, as the effects rows draw them.
pub fn paint_knob(
    painter: &Painter,
    rect: Rect,
    label: &str,
    value: f32,
    scale: f32,
    palette: &theme::Palette,
) {
    let face = dial_face(rect, scale);
    let radius = face.width() * 0.5;
    let centre = face.center();
    painter.circle_filled(centre, radius, palette.panel_raised);
    painter.circle_stroke(centre, radius, Stroke::new(1.0, palette.silkscreen_dim));
    let travel = value.clamp(0.0, 1.0);
    let angle = std::f32::consts::FRAC_PI_4 * 3.0 * (travel * 2.0 - 1.0);
    let tip = centre + Vec2::new(angle.sin(), -angle.cos()) * radius;
    painter.line_segment([centre, tip], Stroke::new(1.5 * scale, palette.raised_ink));
    let font = fitted_font(
        painter,
        label,
        FontId::monospace(9.0 * scale),
        rect.width().max(0.0),
    );
    painter.text(
        Pos2::new(rect.center().x, centre.y + radius + LABEL_GAP * scale),
        Align2::CENTER_CENTER,
        label,
        font,
        palette.silkscreen,
    );
}

/// A boxed key's caption font: the proportional legend at [`KEY_LEGEND_SIZE`] design px, shrunk just enough to fit
/// the key's width exactly as the transport keys fit theirs.
pub fn key_caption_font(painter: &Painter, rect: Rect, caption: &str, scale: f32) -> FontId {
    transport::key_caption_font(
        painter,
        rect,
        caption,
        theme::legend(KEY_LEGEND_SIZE * scale),
    )
}

/// Paint one boxed key, lit or unlit: the outlined key face with its caption fitted to the key's width.
pub fn paint_key(
    painter: &Painter,
    rect: Rect,
    caption: &str,
    lit: bool,
    scale: f32,
    palette: &theme::Palette,
) {
    paint_key_revealed(painter, rect, caption, lit, scale, palette, None);
}

/// The same key with its held-modifier mnemonic underline when a shortcut letter is revealed.
pub fn paint_key_revealed(
    painter: &Painter,
    rect: Rect,
    caption: &str,
    lit: bool,
    scale: f32,
    palette: &theme::Palette,
    mnemonic: Option<char>,
) {
    theme::key_face(painter, rect, transport::key_scale(rect), lit, palette);
    let font = key_caption_font(painter, rect, caption, scale);
    let colour = if lit {
        palette.lit_ink
    } else {
        palette.silkscreen
    };
    match mnemonic {
        Some(letter) if caption.contains(letter) => super::text::with_mnemonic(
            painter,
            rect,
            caption,
            font,
            colour,
            letter,
            if lit {
                palette.lit_ink
            } else {
                palette.led_accent
            },
        ),
        _ => {
            painter.text(rect.center(), Align2::CENTER_CENTER, caption, font, colour);
        }
    }
}

/// Paint a boxed key as unavailable: the unlit key face with its fitted legend greyed to `silkscreen_dim`.
pub fn paint_key_disabled(
    painter: &Painter,
    rect: Rect,
    caption: &str,
    scale: f32,
    palette: &theme::Palette,
) {
    theme::key_face(painter, rect, transport::key_scale(rect), false, palette);
    let font = key_caption_font(painter, rect, caption, scale);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        caption,
        font,
        palette.silkscreen_dim,
    );
}

/// A boxed dial with the face's ordinary dial gestures: vertical drag (shift = fine), wheel, double-click to centre.
/// The caller attaches its own tooltip and learn handling to the returned response.
pub fn dial(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    label: &str,
    value: &mut f32,
    scale: f32,
    palette: &theme::Palette,
) -> Response {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if response.dragged() {
        let fine = ui.input(|input| input.modifiers.shift);
        *value = knob::value_from_drag(*value, response.drag_delta().y, fine);
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            *value = (*value + scroll * 0.002).clamp(0.0, 1.0);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if response.double_clicked() {
        *value = 0.5;
    }
    paint_knob(ui.painter(), rect, label, *value, scale, palette);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::transport;
    use eframe::egui::{self, Color32, Shape};

    fn rect_shapes(shapes: &[Shape]) -> Vec<(Rect, Color32, Stroke)> {
        fn walk(shape: &Shape, out: &mut Vec<(Rect, Color32, Stroke)>) {
            match shape {
                Shape::Rect(rect) => out.push((rect.rect, rect.fill, rect.stroke)),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|shape| walk(shape, &mut out));
        out
    }

    fn text_shapes(shapes: &[Shape]) -> Vec<(String, egui::FontId, Color32, Rect)> {
        fn walk(shape: &Shape, out: &mut Vec<(String, egui::FontId, Color32, Rect)>) {
            match shape {
                Shape::Text(text) => out.push((
                    text.galley.text().to_string(),
                    text.galley.job.sections[0].format.font_id.clone(),
                    text.fallback_color,
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|shape| walk(shape, &mut out));
        out
    }

    fn line_shapes(shapes: &[Shape]) -> Vec<(Pos2, Pos2, Stroke)> {
        fn walk(shape: &Shape, out: &mut Vec<(Pos2, Pos2, Stroke)>) {
            match shape {
                Shape::LineSegment { points, stroke } => out.push((points[0], points[1], *stroke)),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|shape| walk(shape, &mut out));
        out
    }

    /// Paint one boxed key and return every shape it drew. Two frames, because egui's first frame warms the fonts
    /// before layout measures a caption.
    fn painted(run: impl Fn(&Painter)) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 200.0))),
                    ..Default::default()
                },
                |ui| run(ui.painter()),
            );
            output.textures_delta.clear();
            shapes = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
        }
        shapes
    }

    #[test]
    fn a_box_has_the_effect_row_geometry() {
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(312.0, BOX_HEIGHT));
        let r = rects(cell);
        assert_eq!(r.cell, cell);
        assert!((r.inner.left() - PAD).abs() < 0.01);
        assert!((r.inner.top() - PAD).abs() < 0.01);
        assert!((r.heading.width() - r.inner.width() * HEADING_FRACTION).abs() < 0.01);
        assert!((r.right.width() - KEY_WIDTH).abs() < 0.01);
        assert_eq!(r.keys.len(), 2);
        assert!(r.keys[0].bottom() <= r.keys[1].top());
        assert!(r.keys[1].bottom() <= r.inner.bottom() + 0.01);
        assert!(
            r.knobs
                .windows(2)
                .all(|pair| pair[0].right() < pair[1].left())
        );
        assert!(r.knobs.iter().all(|knob| r.inner.contains_rect(*knob)));
        assert!(r.extras.iter().all(|extra| r.inner.contains_rect(*extra)));
        assert!(r.right.contains_rect(r.key));
        assert!(r.right.contains_rect(r.keys[0]) && r.right.contains_rect(r.keys[1]));
    }

    #[test]
    fn the_dial_visual_band_is_inset_from_the_box_top_and_bottom() {
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(312.0, BOX_HEIGHT));
        let band = dial_band(cell);
        assert!((DIAL_INSET - 7.0).abs() < 0.01);
        assert!((DIAL_BAND_HEIGHT - 42.0).abs() < 0.01);
        assert!((band.top() - DIAL_INSET).abs() < 0.01);
        assert!((band.bottom() - (BOX_HEIGHT - DIAL_INSET)).abs() < 0.01);
        assert!((band.height() - DIAL_BAND_HEIGHT).abs() < 0.01);
        assert!((band.width() - cell.width()).abs() < 0.01);
    }

    #[test]
    fn a_box_heading_is_the_same_size_for_the_mixer_and_the_lfo_boxes() {
        assert!((column_width(948.0) - 312.0).abs() < 0.01);
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(312.0, 56.0));
        let lfo = rects(cell);
        assert!((lfo.knobs[0].width() - lfo.knobs[2].width()).abs() < 0.01);
        // A 312 x 56 box is exactly the mixer's column by row height.
        assert!((column_width(948.0) - cell.width()).abs() < 0.01);
        assert!((cell.height() - BOX_HEIGHT).abs() < 0.01);
    }

    #[test]
    fn the_spare_keys_are_18_design_px_high_four_above_the_box_bottom() {
        assert!((SPARE_HEIGHT - 18.0).abs() < 0.01);
        for unit in [0.65, 1.0, 1.6] {
            let outer = Rect::from_min_size(
                Pos2::new(10.0, 20.0),
                egui::vec2(312.0 * unit, BOX_HEIGHT * unit),
            );
            let heading = rects(outer).heading;
            for index in 0..3 {
                let key = spare_key_at(
                    outer,
                    heading.left(),
                    heading.width(),
                    unit,
                    index,
                    SPARE_BOTTOM_INSET,
                );
                assert!((key.height() - SPARE_HEIGHT * unit).abs() < 0.01);
                assert!(
                    (outer.bottom() - key.bottom() - 4.0 * unit).abs() < 0.01,
                    "the spare keeps a 4 design px bottom inset at {unit}x"
                );
                assert!(
                    (key.top() - (outer.bottom() - 22.0 * unit)).abs() < 0.01,
                    "the extra height grows upward, to 34 design px from the box top at {unit}x"
                );
            }
            if (unit - 1.0).abs() < 0.001 {
                let width = spare_width(heading.width());
                assert!((width - 26.6).abs() < 0.05, "spare width {width}");
            }
        }
    }

    #[test]
    fn a_spare_key_bottoms_the_requested_design_inset_above_the_box() {
        for unit in [0.65, 1.0, 1.6] {
            let outer = Rect::from_min_size(
                Pos2::new(10.0, 20.0),
                egui::vec2(312.0 * unit, BOX_HEIGHT * unit),
            );
            let heading = rects(outer).heading;
            for inset in [4.0, 10.0] {
                for key in spare_keys_at(outer, heading, unit, inset) {
                    assert!((key.height() - SPARE_HEIGHT * unit).abs() < 0.01);
                    assert!(
                        (outer.bottom() - key.bottom() - inset * unit).abs() < 0.01,
                        "the spare bottoms {inset} design px above the box at {unit}x"
                    );
                }
            }
        }
    }

    #[test]
    fn a_boxed_key_paints_the_outlined_key_face_and_a_proportional_ten_px_legend() {
        let palette = &theme::BLACK;
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(80.0, 18.0));
        let key_scale = transport::key_scale(rect);
        for lit in [false, true] {
            let shapes = painted(|painter| paint_key(painter, rect, "COPY", lit, 1.0, palette));
            let drawn = rect_shapes(&shapes);
            let fill = drawn
                .iter()
                .find(|(shape, fill, _)| *shape == rect && *fill != Color32::TRANSPARENT)
                .map(|(_, fill, _)| *fill)
                .expect("the boxed key face");
            let stroke = drawn
                .iter()
                .find(|(shape, _, stroke)| *shape == rect && stroke.width > 0.0)
                .map(|(_, _, stroke)| *stroke)
                .expect("the boxed key outline");
            assert_eq!(
                fill,
                if lit {
                    palette.panel_raised
                } else {
                    palette.key_face
                },
                "the outlined key face: lit is panel_raised, unlit is key_face"
            );
            assert_eq!(stroke.color, palette.silkscreen_dim, "silkscreen outline");
            assert!((stroke.width - key_scale).abs() < 0.01);
            let (_, font, colour, _) = text_shapes(&shapes)
                .into_iter()
                .find(|(text, ..)| text == "COPY")
                .expect("COPY legend");
            assert_eq!(font.family, egui::FontFamily::Proportional);
            assert!(
                (font.size - 10.0).abs() < 0.01,
                "the legend is 10 design px when it fits: {}",
                font.size
            );
            assert_eq!(
                colour,
                if lit {
                    palette.lit_ink
                } else {
                    palette.silkscreen
                }
            );
        }

        // A caption wider than its key shrinks to fit, never spills past the face.
        let narrow = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(26.6, 18.0));
        let shapes = painted(|painter| paint_key(painter, narrow, "REVERSE", false, 1.0, palette));
        let (_, font, _, drawn) = text_shapes(&shapes)
            .into_iter()
            .find(|(text, ..)| text == "REVERSE")
            .expect("REVERSE legend");
        assert!(
            font.size < 10.0,
            "a long caption shrinks to fit: {}",
            font.size
        );
        assert!(
            drawn.width() <= narrow.width() - 2.0 * transport::key_scale(narrow) + 0.05,
            "the fitted legend stays inside the key: {} in {}",
            drawn.width(),
            narrow.width()
        );
    }

    #[test]
    fn a_disabled_boxed_key_paints_silkscreen_dim_on_the_unlit_face() {
        let palette = &theme::BLACK;
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(80.0, 18.0));
        let shapes = painted(|painter| paint_key_disabled(painter, rect, "PASTE", 1.0, palette));
        let drawn = rect_shapes(&shapes);
        let fill = drawn
            .iter()
            .find(|(shape, fill, _)| *shape == rect && *fill != Color32::TRANSPARENT)
            .map(|(_, fill, _)| *fill)
            .expect("the disabled key face");
        let stroke = drawn
            .iter()
            .find(|(shape, _, stroke)| *shape == rect && stroke.width > 0.0)
            .map(|(_, _, stroke)| *stroke)
            .expect("the disabled key outline");
        assert_eq!(fill, palette.key_face, "a disabled key stays unlit");
        assert_eq!(stroke.color, palette.silkscreen_dim, "and outlined");
        let (_, font, colour, _) = text_shapes(&shapes)
            .into_iter()
            .find(|(text, ..)| text == "PASTE")
            .expect("PASTE legend");
        assert_eq!(colour, palette.silkscreen_dim);
        assert_eq!(font.family, egui::FontFamily::Proportional);
        assert!((font.size - 10.0).abs() < 0.01);
    }

    #[test]
    fn a_revealed_mnemonic_underlines_in_the_key_ink_on_a_boxed_key() {
        let palette = &theme::BLACK;
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(80.0, 18.0));
        for lit in [false, true] {
            let shapes = painted(|painter| {
                paint_key_revealed(painter, rect, "COPY", lit, 1.0, palette, Some('C'))
            });
            assert!(
                text_shapes(&shapes).iter().any(|(text, ..)| text == "COPY"),
                "the revealed caption still prints"
            );
            let ink = if lit {
                palette.lit_ink
            } else {
                palette.led_accent
            };
            assert!(
                line_shapes(&shapes).iter().any(|(start, end, stroke)| {
                    stroke.color == ink
                        && rect.contains(*start)
                        && rect.contains(*end)
                        && (start.y - end.y).abs() < 0.01
                }),
                "the mnemonic underline uses the key ink"
            );
        }
    }
}
