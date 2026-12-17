//! Small controls two panel rows both draw: a teachable target, and a key that lights.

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
/// A value because the caller that draws a key already knows these five things together, and passing them one at a time made
/// this helper's signature longer than the row it serves.
pub(super) struct Key<'a> {
    pub id: &'a str,
    pub rect: egui::Rect,
    pub label: &'a str,
    pub lit: bool,
    pub control: tips::Control,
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
    let shift = ui.input(|input| input.modifiers.shift);
    let mnemonic = if shift {
        shortcuts::shift_mnemonic(key.control).filter(|letter| key.label.contains(*letter))
    } else {
        None
    };
    let response =
        transport::transport_button_shifted(ui, key.id, key.rect, key.label, key.lit, p, mnemonic);
    let clicked = response.clicked();
    tips::hover(&response, state.help(), key.control);
    clicked
}
