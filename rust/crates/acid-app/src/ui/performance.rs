//! The PERFORMANCE section of the settings card: the active template, note focus, focus readback, one row per action
//! target with its bound input, and the template chooser.

use eframe::egui::{self, Align2, Pos2, Rect, Ui, UiBuilder};

use crate::midi::performance::{PerformanceState, PerformanceTarget};
use crate::midi::templates;
use crate::ui::learn::Step;

use super::{theme, tips, transport};

/// The row height and gap, matching the settings card's lists.
const ROW: f32 = 22.0;
const GAP: f32 = 2.0;
/// How many performance rows fit before the section scrolls.
pub const VISIBLE_ROWS: usize = 12;

/// What a click inside the PERFORMANCE section asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Fold or unfold the section.
    ToggleFold,
    /// Toggle the live keyboard-focus mode.
    ToggleNoteFocus,
    /// Arm learn for one action target.
    Learn(PerformanceTarget),
    /// Apply the named shipped template.
    ApplyTemplate(String),
    /// Clear the map back to a custom, unbound state.
    Clear,
    /// Open the full mapping browser card.
    OpenMappings,
}

/// One row of the section, in order. Used by painting and by the live geometry tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    NoteFocus,
    Target(PerformanceTarget),
    Template(&'static str),
    Clear,
    Mappings,
}

/// Every row the open section scrolls through.
pub fn rows() -> Vec<Row> {
    let mut rows = vec![Row::NoteFocus, Row::Mappings];
    // The template chooser comes first: a player opening PERFORMANCE is looking for a controller, and the action rows
    // (which are long) scroll below it.
    rows.extend(templates::templates().iter().map(|t| Row::Template(t.name)));
    rows.push(Row::Clear);
    rows.extend(
        PerformanceTarget::action_targets()
            .into_iter()
            .map(Row::Target),
    );
    rows
}

/// One row's rect before scrolling: `area` is the performance panel, `index` the row in `rows()`.
pub fn row_rect(area: Rect, scale: f32, index: usize) -> Rect {
    Rect::from_min_size(
        Pos2::new(area.left(), area.top() + index as f32 * (ROW + GAP) * scale),
        egui::vec2(area.width(), ROW * scale),
    )
}

/// The status line beside the fold: the active template name or `CUSTOM`.
pub fn map_line(state: &PerformanceState) -> String {
    let set = state.layers();
    let mut names: Vec<&str> = set
        .layers
        .iter()
        .filter_map(|layer| layer.template.as_deref())
        .collect();
    let has_custom = set
        .layers
        .iter()
        .any(|layer| layer.template.is_none() && !layer.bindings.is_empty());
    if names.is_empty() {
        return "MAP: CUSTOM".to_string();
    }
    if has_custom {
        names.push("CUSTOM");
    }
    format!("MAP: {}", names.join(" + "))
}

/// The focus readback: `DEVICE <name> / EFFECT <label>`.
pub fn focus_line(device_name: &str, state: &PerformanceState) -> String {
    format!(
        "FOCUS: DEVICE {device_name} / EFFECT {}",
        state.effect_focus().label()
    )
}

/// Paint the open section and return what was clicked, if anything.
pub fn paint(
    ui: &mut Ui,
    area: Rect,
    scale: f32,
    state: &PerformanceState,
    learn_step: Step,
    tooltips: bool,
) -> Option<Action> {
    let map = state.map();
    let all = rows();
    let count = all.len();
    let mut action = None;
    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
    child.style_mut().spacing.scroll.floating = false;
    child.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let bar = if count > VISIBLE_ROWS {
        child.style().spacing.scroll.allocated_width()
    } else {
        0.0
    };
    let row_width = (area.width() - bar).max(0.0);
    egui::ScrollArea::vertical()
        .animated(false)
        .max_height(area.height())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            for (index, row) in all.iter().enumerate() {
                let top_left = ui.cursor().min;
                let rect = Rect::from_min_size(top_left, egui::vec2(row_width, ROW * scale));
                ui.allocate_space(egui::vec2(row_width, (ROW + GAP) * scale));
                let (label, lit, ask) = match row {
                    Row::NoteFocus => (
                        format!(
                            "NOTE FOCUS {}",
                            if state.note_focus() { "ON" } else { "OFF" }
                        ),
                        state.note_focus(),
                        Action::ToggleNoteFocus,
                    ),
                    Row::Target(target) => {
                        let bound = map
                            .input_for_target(*target)
                            .map(|input| input.label())
                            .unwrap_or_else(|| "--".to_string());
                        let lit =
                            matches!(learn_step, Step::Listening(active) if active == *target);
                        (
                            format!("{}  {}", target.label(), bound),
                            lit,
                            Action::Learn(*target),
                        )
                    }
                    Row::Template(name) => {
                        let active = state.template_active(name);
                        (
                            format!("[{}] {name}", if active { "x" } else { " " }),
                            active,
                            Action::ApplyTemplate((*name).to_string()),
                        )
                    }
                    Row::Clear => ("CLEAR".to_string(), false, Action::Clear),
                    Row::Mappings => ("MAPPINGS".to_string(), false, Action::OpenMappings),
                };
                let response = transport::card_button(
                    ui,
                    &format!("performance-row-{index}"),
                    rect,
                    &label,
                    lit,
                );
                let tip = match row {
                    Row::NoteFocus => tips::Control::PerformanceNoteFocus,
                    Row::Target(_) => tips::Control::PerformanceRow,
                    Row::Template(_) => tips::Control::PerformanceTemplate,
                    Row::Clear => tips::Control::PerformanceClear,
                    Row::Mappings => tips::Control::PerformanceMappings,
                };
                let detail = match row {
                    Row::Target(target) if crate::ui::learn::active(learn_step) && tooltips => {
                        state.mapped_detail(*target)
                    }
                    Row::NoteFocus
                    | Row::Target(_)
                    | Row::Template(_)
                    | Row::Clear
                    | Row::Mappings => None,
                };
                tips::hover_with(&response, tooltips, tip, detail.as_deref());
                if response.clicked() {
                    action = Some(ask);
                }
            }
        });
    action
}

/// Paint the section's fold heading and its status line, and when open its rows.
#[allow(clippy::too_many_arguments)]
pub fn section(
    ui: &mut Ui,
    header: Rect,
    panel: Rect,
    scale: f32,
    open: bool,
    state: &PerformanceState,
    learn_step: Step,
    focus: &str,
    tooltips: bool,
) -> Option<Action> {
    let mut action = None;
    if transport::card_button(
        ui,
        "settings-performance-fold",
        header,
        &format!("PERFORMANCE  [{}]", if open { "-" } else { "+" }),
        open,
    )
    .clicked()
    {
        action = Some(Action::ToggleFold);
    }
    let painter = ui.painter();
    painter.text(
        Pos2::new(header.left(), header.bottom()),
        Align2::LEFT_TOP,
        map_line(state),
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    painter.text(
        Pos2::new(header.right(), header.bottom()),
        Align2::RIGHT_TOP,
        focus,
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    if open && let Some(clicked) = paint(ui, panel, scale, state, learn_step, tooltips) {
        action = Some(clicked);
    }
    action
}
