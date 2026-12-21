//! A digital selector: stacked up/down shape-drawn keys beside a seven-segment value well.
//!
//! Used by the seventh knob cell of the FM and sampler faces for `ALGO` and `ZONE`, sharing the tempo stepper's
//! language without depending on the top band's layout.

use eframe::egui::{self, Painter, Pos2, Rect, Shape, Stroke, Ui};

use super::{display, knob, theme, tips};

/// The rects of one selector inside its cell.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub caption: Rect,
    pub up: Rect,
    pub down: Rect,
    pub display: Rect,
}

/// Lay a selector into a knob cell: a centred feature, a stacked pair of keys on the left, the display on the right,
/// and the caption underneath like a dial's.
pub fn layout(cell: Rect, s: f32) -> Layout {
    layout_in(cell, cell.height(), s)
}

/// Lay a selector into a split tone-row cell while keeping its face at the tone dial's size.
pub fn layout_in(cell: Rect, band_height: f32, s: f32) -> Layout {
    // The selector block is exactly as tall as a tone dial and shares its face and caption lines (`knob::tone_face`).
    let tone = knob::tone_face_in(cell, band_height, s);
    let inner = cell.shrink(2.0 * s);
    let section_h = tone.diameter;
    let margin_x = (inner.width() * 0.05).max(4.0 * s);
    let section = Rect::from_min_max(
        Pos2::new(cell.left() + margin_x, tone.face.top()),
        Pos2::new(cell.right() - margin_x, tone.face.top() + section_h),
    );
    let key_w = (section_h * 0.38)
        .clamp(22.0 * s, 38.0 * s)
        .min(section.width() * 0.45);
    let gap = 4.0 * s;
    let key_h = ((section.height() - gap) / 2.0).max(1.0);
    let up = Rect::from_min_size(section.min, egui::vec2(key_w, key_h));
    let down = Rect::from_min_size(
        Pos2::new(section.left(), section.top() + key_h + gap),
        egui::vec2(key_w, key_h),
    );
    let display = Rect::from_min_max(
        Pos2::new(section.left() + key_w + gap, section.top()),
        section.max,
    );
    let caption = Rect::from_min_max(
        Pos2::new(cell.left(), tone.face.bottom()),
        Pos2::new(cell.right(), tone.face.bottom() + tone.label_height),
    );
    Layout {
        caption,
        up,
        down,
        display,
    }
}
/// The stable egui focus id for a selector's well; its two arrow keys request this same id.
pub fn focus_id(id: &str) -> egui::Id {
    egui::Id::unique(("stepper-focus", id))
}

/// The one-based two-digit text a selector well shows for a zero-based choice index.
pub fn number_text(index: usize) -> String {
    format!("{:02}", index + 1)
}

/// One step around a selector with `count` choices, wrapping in both directions.
pub fn stepped(index: usize, delta: i8, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        (index as isize + isize::from(delta)).rem_euclid(count as isize) as usize
    }
}

/// The caller-supplied identity and content of one selector.
pub struct Selector<'a> {
    pub cell: Rect,
    /// The whole knob band's height, so the selector face keeps the tone row's scale when the row is split.
    pub band_height: f32,
    pub id: &'a str,
    pub caption: &'a str,
    pub text: &'a str,
    pub control: tips::Control,
    /// The performance target this selector teaches, when it is learnable.
    pub target: Option<crate::midi::performance::PerformanceTarget>,
}

/// What a click asked for: `+1` or `-1`.
pub fn draw(
    ui: &mut Ui,
    state: &super::PanelState,
    s: f32,
    p: &theme::Palette,
    selector: Selector<'_>,
    value: impl Fn() -> String,
) -> Option<i8> {
    let l = layout_in(selector.cell, selector.band_height, s);
    let Selector {
        cell: _,
        band_height: _,
        id,
        caption,
        text,
        control,
        target,
    } = selector;
    let focus = focus_id(id);
    let focused = ui.memory(|memory| memory.has_focus(focus));
    let shown = state.help().then(&value);
    let hover = |response: &egui::Response| match target {
        Some(target) => super::learn::hover_value(response, state, control, target, || {
            shown.clone().unwrap_or_default()
        }),
        None => tips::hover_value(response, state.help(), control, || {
            shown.clone().unwrap_or_default()
        }),
    };
    let painter = ui.painter();
    display::paint_display(painter, l.display, text, s, p);
    if focused {
        theme::key_ring(painter, l.display, s, false, p);
    }
    painter.text(
        l.caption.center(),
        egui::Align2::CENTER_CENTER,
        caption,
        theme::legend(l.caption.height() * 0.8),
        p.silkscreen,
    );
    let mut answered = None;
    let mut selected = false;
    for (which, rect, up) in [(1i8, l.up, true), (-1i8, l.down, false)] {
        let key_id = format!("{id}-{}", if up { "up" } else { "down" });
        let response = ui.interact(rect, ui.scope_id().with(key_id), egui::Sense::CLICK);
        let scale = super::transport::key_scale(rect);
        theme::key_face(painter, rect, scale, false, p);
        paint_arrow(painter, rect, up, p.silkscreen);
        if response.hovered() {
            theme::key_ring(painter, rect, scale, false, p);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        hover(&response);
        if response.is_pointer_button_down_on()
            || (response.hovered() && ui.input(|input| input.pointer.any_pressed()))
        {
            selected = true;
        }
        if response.clicked() {
            answered = Some(which);
            selected = true;
        }
    }
    let display_response = ui.interact(l.display, focus, egui::Sense::click());
    hover(&display_response);
    if display_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if display_response.is_pointer_button_down_on()
        || display_response.clicked()
        || (display_response.hovered() && ui.input(|input| input.pointer.any_pressed()))
    {
        selected = true;
    }
    if selected {
        ui.memory_mut(|memory| {
            if !memory.has_focus(focus) {
                memory.request_focus(focus);
            }
        });
    }
    if ui.memory(|memory| memory.has_focus(focus)) {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                focus,
                egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
    }
    if ui.memory(|memory| memory.has_focus(focus)) && !state.a_card_is_up() && answered.is_none() {
        let (delta, consumed) = take_arrows(ui);
        if consumed {
            // An arrow that arrived on the frame focus was gained may already have set egui's focus direction; keep it
            // on the selector instead of letting end-pass walk to a neighbour.
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        if delta != 0 {
            answered = Some(delta);
        }
    }
    answered
}

/// Consume this frame's unmodified up/down arrow presses, returning their net delta and whether any was taken.
fn take_arrows(ui: &mut Ui) -> (i8, bool) {
    let mut delta = 0i32;
    let mut consumed = false;
    ui.input_mut(|input| {
        input.events.retain(|event| {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
                && modifiers.is_none()
            {
                match key {
                    egui::Key::ArrowUp => {
                        delta += 1;
                        consumed = true;
                        return false;
                    }
                    egui::Key::ArrowDown => {
                        delta -= 1;
                        consumed = true;
                        return false;
                    }
                    _ => {}
                }
            }
            true
        });
    });
    (
        delta.clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8,
        consumed,
    )
}

/// A small shape-drawn arrow, pointing up or down inside a key.
pub fn paint_arrow(painter: &Painter, rect: Rect, up: bool, ink: egui::Color32) {
    let c = rect.center();
    let unit = rect.width().min(rect.height()) * 0.24;
    let points = if up {
        vec![
            Pos2::new(c.x, c.y - unit),
            Pos2::new(c.x - unit, c.y + unit * 0.75),
            Pos2::new(c.x + unit, c.y + unit * 0.75),
        ]
    } else {
        vec![
            Pos2::new(c.x, c.y + unit),
            Pos2::new(c.x - unit, c.y - unit * 0.75),
            Pos2::new(c.x + unit, c.y - unit * 0.75),
        ]
    };
    painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selector_numbers_from_one() {
        assert_eq!(number_text(0), "01");
        assert_eq!(number_text(1), "02");
        assert_eq!(number_text(31), "32");
    }

    #[test]
    fn the_selector_and_a_tone_dial_share_a_height_and_label_line() {
        for window in [
            Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 340.0)),
            Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE),
            Rect::from_min_size(Pos2::ZERO, egui::vec2(1600.0, 1040.0)),
            Rect::from_min_size(Pos2::ZERO, egui::vec2(3840.0, 2160.0)),
        ] {
            let l = super::super::layout::layout(window);
            let s = super::super::layout::scale(window);
            for cell in &l.knobs.cells {
                let selector = layout(*cell, s);
                let tone = knob::tone_face(*cell, s);
                assert!((selector.display.height() - tone.diameter).abs() < 0.01);
                assert!((selector.display.top() - tone.face.top()).abs() < 0.01);
                assert!((selector.display.bottom() - tone.face.bottom()).abs() < 0.01);
                assert!(
                    (selector.caption.center().y - (tone.face.bottom() + tone.label_height / 2.0))
                        .abs()
                        < 0.01
                );
                assert!(
                    cell.contains_rect(tone.rect),
                    "tone face escapes its cell: {tone:?} in {cell:?}"
                );
                assert!(
                    cell.contains_rect(selector.display),
                    "selector escapes its cell"
                );
                assert!(
                    tone.diameter < cell.width(),
                    "tone dial touches its neighbour"
                );
            }
        }
    }

    #[test]
    fn stepping_wraps_at_both_ends() {
        assert_eq!(stepped(0, -1, 32), 31);
        assert_eq!(stepped(31, 1, 32), 0);
        assert_eq!(stepped(0, 1, 2), 1);
        assert_eq!(stepped(1, 1, 2), 0);
        assert_eq!(stepped(0, -1, 1), 0);
        assert_eq!(stepped(0, 1, 0), 0);
    }
    #[test]
    fn split_selector_uses_the_tone_row_band_height() {
        for window in [
            Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE * 0.65),
            Rect::from_min_size(Pos2::ZERO, crate::ui::theme::DESIGN_SIZE),
        ] {
            let l = super::super::layout::layout(window);
            let s = super::super::layout::scale(window);
            let rows = super::super::layout::knob_rows(l.knobs.area);
            let cell = rows.tone.cells[0];
            let acid = layout(cell, s);
            let delegated = layout_in(cell, cell.height(), s);
            assert!((acid.display.top() - delegated.display.top()).abs() < 0.01);
            assert!((acid.display.bottom() - delegated.display.bottom()).abs() < 0.01);
            assert!((acid.caption.top() - delegated.caption.top()).abs() < 0.01);

            let split = layout_in(cell, l.knobs.area.height(), s);
            let tone = knob::tone_face_in(cell, l.knobs.area.height(), s);
            assert!((split.display.height() - tone.diameter).abs() < 0.01);
            assert!((split.display.top() - tone.face.top()).abs() < 0.01);
            assert!((split.display.bottom() - tone.face.bottom()).abs() < 0.01);
            assert!(cell.contains_rect(split.display));
            assert!(cell.contains_rect(split.caption));
        }
    }
}
