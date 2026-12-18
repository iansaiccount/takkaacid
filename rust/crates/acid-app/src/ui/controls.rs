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
    let (shift, ctrl) = ui.input(|input| (input.modifiers.shift, input.modifiers.ctrl));
    let revealed = shortcuts::mnemonic(key.control, shift, ctrl);
    let label = match revealed {
        Some(letter) if !key.label.contains(letter) => {
            Cow::Owned(format!("{} {}", key.label, letter))
        }
        _ => Cow::Borrowed(key.label),
    };
    let mnemonic = revealed.filter(|letter| label.as_ref().contains(*letter));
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
        Some(target) => learn::hover(&response, state, key.control, target),
        None => tips::hover(&response, state.help(), key.control),
    }
    clicked
}
