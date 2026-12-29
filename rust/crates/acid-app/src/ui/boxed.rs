//! The boxed-control language shared by the mixer's effect rows and the face's LFO/ADSR boxes.
//!
//! A box is a 56 design-px high rectangle with a title in its top-left corner, three small dials across the middle and
//! a right-hand column that holds either two stacked keys (like the reverb's `ON`/`SEND`), one centred key, or a fourth
//! dial. One geometry function and one painter set keep the mixer and the LFO/ADSR rows looking like one instrument.

use eframe::egui::{self, Align2, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

use super::{knob, text, theme};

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
const SPARE_HEIGHT: f32 = 14.0;
/// Design inset of the spare keys' bottom edge from the box's outer bottom, derived from the dial baseline the
/// mixer and LFO boxes place their spares on.
const SPARE_BOTTOM_INSET: f32 =
    PAD - KNOB_DROP + 2.0 * KNOB_RADIUS_INSET - LABEL_GAP - SPARE_HEIGHT / 2.0;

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
/// for a box whose outer rect is `outer` and whose design unit is `unit`.
///
/// [`spare_keys`] builds its three from this, and a box that draws only one spare key at the same size and inset (the
/// RANDOM box's MONO/POLY key) calls it with the heading width it shares with an LFO box.
pub fn spare_key(outer: Rect, left: f32, heading_width: f32, unit: f32, index: usize) -> Rect {
    let height = SPARE_HEIGHT * unit;
    let width = spare_width(heading_width);
    let bottom = outer.bottom() - SPARE_BOTTOM_INSET * unit;
    let top = bottom - height;
    let x = left + index as f32 * (width + theme::GAP);
    Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + width, bottom))
}

/// The three small spare keys at the bottom-left of a box's heading column, for a box whose outer rect is `outer`,
/// whose heading column is `heading` and whose design unit is `unit`.
pub fn spare_keys(outer: Rect, heading: Rect, unit: f32) -> [Rect; 3] {
    std::array::from_fn(|index| spare_key(outer, heading.left(), heading.width(), unit, index))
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

/// Paint a boxed dial: a circle, pointer and caption on one baseline, as the effects rows draw them.
pub fn paint_knob(
    painter: &Painter,
    rect: Rect,
    label: &str,
    value: f32,
    scale: f32,
    palette: &theme::Palette,
) {
    let radius = (rect.height() * 0.5 - KNOB_RADIUS_INSET * scale).max(4.0);
    let centre = Pos2::new(rect.center().x, rect.top() + KNOB_DROP * scale + radius);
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

/// Paint one boxed key, lit or unlit, with its caption fitted to the key's width.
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
    painter.rect_filled(
        rect,
        theme::KEY_CORNER * scale,
        if lit {
            palette.led_on
        } else {
            palette.key_face
        },
    );
    let font = fitted_font(
        painter,
        caption,
        FontId::monospace(9.0 * scale),
        rect.width().max(0.0),
    );
    let colour = if lit {
        palette.lit_ink
    } else {
        palette.raised_ink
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
}
