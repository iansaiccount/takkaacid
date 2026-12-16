//! A digital selector: stacked up/down shape-drawn keys beside a seven-segment value well.
//!
//! Used by the seventh knob cell of the FM and sampler faces for `ALGO` and `ZONE`, sharing the tempo stepper's
//! language without depending on the top band's layout.

use eframe::egui::{self, Painter, Pos2, Rect, Shape, Stroke, Ui};

use super::{display, theme, tips};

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
    // Mirror `knob::knob`'s own geometry so the value well sits where a dial face sits and the caption on its label line.
    let inner = cell.shrink(2.0 * s);
    let diameter = inner.width().min(inner.height() * 0.78);
    let label_h = (diameter * 0.22).max(10.0);
    let face = Rect::from_min_size(inner.min, egui::vec2(inner.width(), diameter));
    let section_h = (diameter * 0.62)
        .clamp(48.0 * s, 78.0 * s)
        .min(face.height().max(1.0));
    let margin_x = (inner.width() * 0.05).max(4.0 * s);
    let section = Rect::from_center_size(
        face.center(),
        egui::vec2((inner.width() - 2.0 * margin_x).max(1.0), section_h),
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
        Pos2::new(cell.left(), inner.top() + diameter),
        Pos2::new(cell.right(), inner.top() + diameter + label_h),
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
    pub id: &'a str,
    pub caption: &'a str,
    pub text: &'a str,
    pub control: tips::Control,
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
    let l = layout(selector.cell, s);
    let Selector {
        cell: _,
        id,
        caption,
        text,
        control,
    } = selector;
    let focus = focus_id(id);
    let focused = ui.memory(|memory| memory.has_focus(focus));
    let shown = state.help().then(&value);
    let hover = |response: &egui::Response| {
        tips::hover_value(response, state.help(), control, || {
            shown.clone().unwrap_or_default()
        });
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
fn paint_arrow(painter: &Painter, rect: Rect, up: bool, ink: egui::Color32) {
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
    fn stepping_wraps_at_both_ends() {
        assert_eq!(stepped(0, -1, 32), 31);
        assert_eq!(stepped(31, 1, 32), 0);
        assert_eq!(stepped(0, 1, 2), 1);
        assert_eq!(stepped(1, 1, 2), 0);
        assert_eq!(stepped(0, -1, 1), 0);
        assert_eq!(stepped(0, 1, 0), 0);
    }
}
