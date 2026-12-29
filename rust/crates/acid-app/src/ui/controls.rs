//! Small controls two panel rows both draw: a teachable target, and a key that lights.

use std::borrow::Cow;

use eframe::egui;

use crate::midi::performance::{PerformanceState, PerformanceTarget};

use super::{PanelState, learn, shortcuts, theme, tips, transport};

/// A click on a control that can be taught, while the learn session is active (choosing or listening): clicking another
/// learnable control switches the pending target. Guarded on the session rather than on the click alone: outside a learn
/// these are the player's controls, and a stray click must not start a binding that then swallows the next controller.
pub(super) fn learn_pick(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    performance: &PerformanceState,
    id: &str,
    rect: egui::Rect,
    control: PerformanceTarget,
) {
    if !learn::active(state.learn) {
        return;
    }
    let hit = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    if hit.clicked() {
        learn::pick(state, performance, control);
    }
}
/// A panel key, as a row describes it: what it says, whether it is lit, and the help that follows it.
///
/// A value because the caller that draws a key already knows these six things together, and passing them one at a time made
/// this helper's signature longer than the row it serves.
pub(super) struct Key<'a> {
    pub id: &'a str,
    pub rect: egui::Rect,
    pub label: &'a str,
    pub lit: bool,
    pub control: tips::Control,
    /// The performance target this key teaches, when it is learnable; `None` keeps the ordinary hover help.
    pub target: Option<PerformanceTarget>,
}

/// As [`switch_key`], but a disabled key draws greyed out and cannot be pressed.
pub(super) fn switch_key_enabled(
    ui: &mut egui::Ui,
    state: &PanelState,
    key: Key<'_>,
    p: &theme::Palette,
    enabled: bool,
) -> bool {
    if !enabled {
        transport::transport_button_disabled(ui, key.rect, key.label, p);
        return false;
    }
    switch_key(ui, state, key, p)
}

/// A panel button with its hover help attached: draw it, explain it, and say whether it was clicked.
///
/// One helper for every button, so the tip follows the control that was actually drawn — the CLEAR key reads `CLEAR?`
/// while it is armed, and its help still describes CLEAR.
pub(super) fn switch_key(
    ui: &mut egui::Ui,
    state: &PanelState,
    key: Key<'_>,
    p: &theme::Palette,
) -> bool {
    let tip = key.control.tip();
    switch_key_tip(ui, state, key, tip, p)
}

/// The label and held-modifier mnemonic a key wears: while Shift or Ctrl is held, a shortcut letter the caption does not
/// already print is appended, and the letter to underline is the revealed one the label contains.
pub(super) fn held_label<'a>(
    ui: &egui::Ui,
    caption: &'a str,
    control: tips::Control,
) -> (Cow<'a, str>, Option<char>) {
    let (shift, ctrl) = ui.input(|input| (input.modifiers.shift, input.modifiers.ctrl));
    let revealed = shortcuts::mnemonic(control, shift, ctrl);
    let label = match revealed {
        Some(letter) if !caption.contains(letter) => Cow::Owned(format!("{caption} {letter}")),
        _ => Cow::Borrowed(caption),
    };
    let mnemonic = revealed.filter(|letter| label.as_ref().contains(*letter));
    (label, mnemonic)
}

/// As [`switch_key`], but with a computed tip instead of the catalogue's static one: for controls whose words follow
/// the device or a mode. The key still wears its mnemonic and learnable-target rules from `key`.
pub(super) fn switch_key_tip(
    ui: &mut egui::Ui,
    state: &PanelState,
    key: Key<'_>,
    tip: tips::Tip,
    p: &theme::Palette,
) -> bool {
    let (label, mnemonic) = held_label(ui, key.label, key.control);
    let response = transport::transport_button_revealed(
        ui,
        key.id,
        key.rect,
        label.as_ref(),
        key.lit,
        p,
        mnemonic,
    );
    let clicked = response.clicked();
    match key.target {
        Some(target) => {
            let detail = learn::mapped_detail(state, target);
            tips::hover_tip_with(&response, state.help(), tip, detail.as_deref());
        }
        None => tips::hover_tip(&response, state.help(), tip),
    }
    clicked
}

/// The picture a drawn icon key carries. Shapes, not glyphs: the face may not rely on a system font.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum IconGlyph {
    Note,
    Automation,
}

/// A key whose face is a drawn icon rather than a caption.
pub(super) struct IconKey<'a> {
    pub id: &'a str,
    pub rect: egui::Rect,
    pub icon: IconGlyph,
    pub lit: bool,
    pub control: tips::Control,
    pub target: PerformanceTarget,
}

/// Draw an icon key, attach its help and learn outline, and say whether it was clicked outside a learn session. While a
/// learn session is active a click picks the key's target instead of acting.
pub(super) fn icon_key(
    ui: &mut egui::Ui,
    state: &mut PanelState,
    key: IconKey<'_>,
    p: &theme::Palette,
) -> bool {
    let response = ui.interact(key.rect, ui.scope_id().with(key.id), egui::Sense::click());
    let scale = transport::key_scale(key.rect);
    let ink = if key.lit { p.lit_ink } else { p.silkscreen };
    {
        let painter = ui.painter();
        theme::key_face(painter, key.rect, scale, key.lit, p);
        paint_icon(painter, key.icon, key.rect, ink);
        if response.hovered() {
            theme::key_ring(painter, key.rect, scale, key.lit, p);
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    learn::hover(&response, state, key.control, key.target);
    if let Some(outline) = learn::outline(state.learn, &state.performance, key.target) {
        super::panel::learn_highlight(ui.painter(), key.rect, scale, p, outline);
    }
    if response.clicked() {
        if learn::active(state.learn) {
            let performance = std::sync::Arc::clone(&state.performance);
            learn::pick(state, &performance, key.target);
            return false;
        }
        return true;
    }
    false
}

fn paint_icon(painter: &egui::Painter, icon: IconGlyph, rect: egui::Rect, ink: egui::Color32) {
    let c = rect.center();
    let unit = rect.width() * 0.30;
    match icon {
        IconGlyph::Note => {
            let head = egui::Pos2::new(c.x - unit * 0.30, c.y + unit * 0.55);
            painter.circle_filled(head, unit * 0.48, ink);
            let stem_x = head.x + unit * 0.42;
            let stem_top = egui::Pos2::new(stem_x, c.y - unit * 0.95);
            painter.line_segment(
                [egui::Pos2::new(stem_x, head.y), stem_top],
                egui::Stroke::new((unit * 0.24).max(1.0), ink),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    stem_top,
                    egui::Pos2::new(stem_top.x + unit * 0.60, stem_top.y + unit * 0.28),
                    egui::Pos2::new(stem_x, stem_top.y + unit * 0.70),
                ],
                ink,
                egui::Stroke::NONE,
            ));
        }
        IconGlyph::Automation => {
            let points = [
                egui::Pos2::new(c.x - unit * 0.95, c.y + unit * 0.55),
                egui::Pos2::new(c.x - unit * 0.15, c.y - unit * 0.65),
                egui::Pos2::new(c.x + unit * 0.95, c.y + unit * 0.35),
            ];
            let stroke = egui::Stroke::new((unit * 0.25).max(1.0), ink);
            painter.add(egui::Shape::line(points.to_vec(), stroke));
            for point in points {
                painter.circle_filled(point, unit * 0.22, ink);
            }
        }
    }
}
