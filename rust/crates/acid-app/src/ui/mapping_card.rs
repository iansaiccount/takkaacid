//! The performance mapping browser: the bindings of the active map, in layer then map order, filtered by the section
//! dropdown, with controller-only edits.
//!
//! The card is painted over the panel like the banks and kit cards. It is a pure painter plus a small action enum; the
//! mutations go through `PerformanceState` (`install` resets pickups and pressed state) and the panel marks the session
//! dirty. No text field lives here: an input is re-learned from a controller and a target is changed by picking a face or
//! mixer control.

use eframe::egui::{self, Align2, Pos2, Rect, Ui};

use crate::midi::performance::{
    Binding, MAX_BINDINGS, MappingSection, MidiInput, PerformanceTarget,
};

use super::banks::CARD_PADDING;
use super::{PanelState, learn, text, theme, transport};

/// The card's own row height and gap: a row holds its source/input/target words and three action keys, so it is a little
/// taller than a one-word list row. Twelve rows fit in the card at the design size; longer maps scroll.
const ROW: f32 = 36.0;
const GAP: f32 = 4.0;
const STATUS: f32 = 14.0;
const COLUMN_HEADER: f32 = 12.0;
const SECTION_HEIGHT: f32 = 22.0;
const SECTION_WIDTH: f32 = 210.0;
const SECTION_ROW: f32 = 28.0;
const SECTION_GAP: f32 = 2.0;
/// Source, input, target and the three action columns in design pixels.
const SOURCE_WIDTH: f32 = 130.0;
const INPUT_WIDTH: f32 = 106.0;
const RELEARN_WIDTH: f32 = 118.0;
const CHANGE_WIDTH: f32 = 106.0;
const DELETE_WIDTH: f32 = 64.0;
const ACTION_GAP: f32 = 4.0;
/// The scrollbar's track width in design pixels, and the air between it and a row's last key.
pub const SCROLL_TRACK: f32 = 12.0;
const TRACK_AIR: f32 = 4.0;
const TRACK_RESERVE: f32 = SCROLL_TRACK + TRACK_AIR;

/// The card's state: whether it is open, which row is at the top of the window, the chosen section and whether its menu
/// is open, and the two single-shot modes.
///
/// `listen` is the card's `RE-LEARN INPUT` mode: the card stays open while the next eligible controller input replaces the
/// target's input. `change` is the `CHANGE TARGET` mode: the card is closed and the face is picking a new target while the
/// row's input is retained. They are mutually exclusive.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub open: bool,
    pub top: usize,
    /// Fractional wheel/trackpad scroll carried between frames, in pixels: positive is an upward scroll (content moves
    /// down), so a trackpad's small deltas accumulate instead of rounding away. Reset when the scrollbar moves.
    pub scroll: f32,
    /// The selected section; `None` is `ALL MAPPINGS`.
    pub section: Option<MappingSection>,
    /// Whether the section dropdown menu is open.
    pub section_open: bool,
    pub listen: Option<PerformanceTarget>,
    pub listen_layer: Option<usize>,
    pub change: Option<MidiInput>,
    pub change_layer: Option<usize>,
}

/// What a click on the mapping card asked for. The caller applies it through the map helpers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Close,
    SelectSection(Option<MappingSection>),
    Relearn {
        target: PerformanceTarget,
        layer: usize,
    },
    ChangeTarget {
        input: MidiInput,
        layer: usize,
    },
    Delete(usize),
}

/// The card's rect inside `panel`: the whole panel less its margin, like the banks and kit cards.
pub fn card_rect(panel: Rect, scale: f32) -> Rect {
    panel.shrink(theme::MARGIN * scale)
}

/// Where the fixed parts of the card sit, in design pixels times `scale`.
pub struct Rects {
    pub card: Rect,
    /// The scrolling list band: rows live here and nothing outside it is drawn or hit-tested.
    pub band: Rect,
    pub section: Rect,
    pub close: Rect,
    scale: f32,
}

impl Rects {
    fn step(&self) -> f32 {
        (ROW + GAP) * self.scale
    }

    /// The full row rect of visible slot `n`, bounds reserved for the scroll track.
    pub fn row(&self, n: usize) -> Rect {
        let width = (self.band.width() - TRACK_RESERVE * self.scale).max(0.0);
        Rect::from_min_size(
            Pos2::new(self.band.left(), self.band.top() + n as f32 * self.step()),
            egui::vec2(width, ROW * self.scale),
        )
    }

    pub fn source(&self, n: usize) -> Rect {
        let row = self.row(n);
        Rect::from_min_size(row.min, egui::vec2(SOURCE_WIDTH * self.scale, row.height()))
    }

    pub fn input(&self, n: usize) -> Rect {
        let row = self.row(n);
        let source = self.source(n);
        Rect::from_min_size(
            egui::Pos2::new(source.right() + ACTION_GAP * self.scale, row.top()),
            egui::vec2(INPUT_WIDTH * self.scale, row.height()),
        )
    }

    pub fn target(&self, n: usize) -> Rect {
        let row = self.row(n);
        let input = self.input(n);
        let relearn = self.relearn(n);
        let left = input.right() + ACTION_GAP * self.scale;
        let right = relearn.left() - ACTION_GAP * self.scale;
        Rect::from_min_max(
            Pos2::new(left, row.top()),
            Pos2::new(right.max(left), row.bottom()),
        )
    }

    pub fn relearn(&self, n: usize) -> Rect {
        let row = self.row(n);
        let change = self.change(n);
        Rect::from_min_size(
            Pos2::new(
                change.left() - (RELEARN_WIDTH + ACTION_GAP) * self.scale,
                row.top(),
            ),
            egui::vec2(RELEARN_WIDTH * self.scale, row.height()),
        )
    }

    pub fn change(&self, n: usize) -> Rect {
        let row = self.row(n);
        let delete = self.delete(n);
        Rect::from_min_size(
            Pos2::new(
                delete.left() - (CHANGE_WIDTH + ACTION_GAP) * self.scale,
                row.top(),
            ),
            egui::vec2(CHANGE_WIDTH * self.scale, row.height()),
        )
    }

    pub fn delete(&self, n: usize) -> Rect {
        let row = self.row(n);
        Rect::from_min_size(
            Pos2::new(row.right() - DELETE_WIDTH * self.scale, row.top()),
            egui::vec2(DELETE_WIDTH * self.scale, row.height()),
        )
    }
}

/// Place every fixed rect of the card inside `panel`. Pure arithmetic, so tests click the same places the painter draws.
pub fn card_rects(panel: Rect, scale: f32) -> Rects {
    let card = card_rect(panel, scale);
    let padding = CARD_PADDING * scale;
    let left = card.left() + padding;
    let width = card.width() - padding * 2.0;
    let title_y = card.top() + padding;
    let section = Rect::from_min_size(
        Pos2::new(left + 88.0 * scale, title_y),
        egui::vec2(SECTION_WIDTH * scale, SECTION_HEIGHT * scale),
    );
    let status1_y = title_y + SECTION_HEIGHT * scale + 2.0 * scale;
    let status2_y = status1_y + STATUS * scale;
    let header_y = status2_y + STATUS * scale;
    let band_top = header_y + (COLUMN_HEADER + 2.0) * scale;
    let row_height = ROW * scale;
    let bottom = card.bottom() - padding - row_height;
    let close = Rect::from_min_size(
        Pos2::new(card.right() - padding - 90.0 * scale, bottom),
        egui::vec2(90.0 * scale, row_height),
    );
    let band_bottom = (bottom - padding).max(band_top);
    let band = Rect::from_min_size(
        Pos2::new(left, band_top),
        egui::vec2(width, band_bottom - band_top),
    );
    Rects {
        card,
        band,
        section,
        close,
        scale,
    }
}

/// The dropdown menu under the card's title row.
pub fn section_menu_rect(panel: Rect, scale: f32) -> Rect {
    let card = card_rect(panel, scale);
    let padding = CARD_PADDING * scale;
    let top = card.top() + padding + (SECTION_HEIGHT + 2.0) * scale;
    let height = (5.0 * SECTION_ROW + 4.0 * SECTION_GAP + 8.0) * scale;
    Rect::from_min_size(
        egui::Pos2::new(card.left() + padding, top),
        egui::vec2(card.width() - padding * 2.0, height),
    )
}

/// One option row in the section menu.
pub fn section_option_rect(menu: Rect, scale: f32, row: usize) -> Rect {
    let top = menu.top() + (4.0 + row as f32 * (SECTION_ROW + SECTION_GAP)) * scale;
    Rect::from_min_size(
        egui::Pos2::new(menu.left() + 4.0 * scale, top),
        egui::vec2(menu.width() - 8.0 * scale, SECTION_ROW * scale),
    )
}

/// The rows the band can show, and the window's first row after clamping `top` into it.
pub fn window(band: Rect, scale: f32, count: usize, top: usize) -> (usize, usize) {
    let step = (ROW + GAP) * scale;
    let visible = ((band.height() + GAP * scale) / step).floor().max(0.0) as usize;
    let visible = visible.min(count);
    (visible, top.min(count.saturating_sub(visible)))
}

pub struct Thumb {
    pub track: Rect,
    pub thumb: Rect,
}

/// The track and thumb, or `None` when the list fits and has nothing to scroll.
pub fn thumb(band: Rect, scale: f32, count: usize, visible: usize, top: usize) -> Option<Thumb> {
    if count <= visible {
        return None;
    }
    let width = SCROLL_TRACK * scale;
    let track = Rect::from_min_max(
        Pos2::new(band.right() - width, band.top()),
        band.right_bottom(),
    );
    let height = track.height() * (visible as f32 / count as f32);
    let travel = track.height() - height;
    let last = count.saturating_sub(visible) as f32;
    let at = if last == 0.0 { 0.0 } else { top as f32 / last };
    let thumb = Rect::from_min_size(
        Pos2::new(track.left(), track.top() + travel * at),
        egui::vec2(width, height),
    );
    Some(Thumb { track, thumb })
}

/// Apply `delta` pixels of wheel/trackpad scroll to `card`: whole rows move and the fractional remainder carries to the
/// next frame so a trackpad's small deltas are not rounded away. Positive `delta` scrolls up; negative scrolls down.
fn scroll_by(card: &mut Card, delta: f32, step: f32, max_top: usize) {
    let mut pending = card.scroll + delta;
    let rows = (-pending / step).trunc() as i64;
    if rows != 0 {
        let new_top = (card.top as i64 + rows).clamp(0, max_top as i64) as usize;
        let moved = new_top as i64 - card.top as i64;
        card.top = new_top;
        pending += moved as f32 * step;
    }
    // Do not bank scroll that can only unwind at an end.
    if (card.top == 0 && pending > 0.0) || (card.top == max_top && pending < 0.0) {
        pending = 0.0;
    }
    card.scroll = pending;
}

/// Open the mapping card: one card at a time, and an active face learn session ends when the browser takes over.
pub fn open(state: &mut PanelState) {
    state.learn = learn::Step::Idle;
    learn::cancel(&state.performance);
    state.put_cards_away();
    state.mapping_card = Card {
        open: true,
        ..Card::default()
    };
}

/// Close the card, cancelling any card-level listen or face-pick mode it owned.
pub fn close(state: &mut PanelState) {
    let listening = state.mapping_card.listen.is_some();
    let changing = state.mapping_card.change.is_some();
    state.mapping_card = Card::default();
    if listening || changing {
        learn::cancel(&state.performance);
    }
    if changing {
        state.learn = learn::Step::Idle;
    }
}

/// Cancel a card-level listen without closing the card.
pub fn cancel_listen(state: &mut PanelState) {
    if state.mapping_card.listen.take().is_some() {
        state.mapping_card.listen_layer = None;
        learn::cancel(&state.performance);
    }
}

/// Cancel the face-pick `CHANGE TARGET` mode and reopen the card unchanged.
pub fn cancel_change(state: &mut PanelState) {
    if state.mapping_card.change.take().is_some() {
        state.mapping_card.change_layer = None;
        state.learn = learn::Step::Idle;
        learn::cancel(&state.performance);
        state.mapping_card.open = true;
    }
}

/// Apply a row action through the map helpers, marking the session dirty when the map changed.
pub fn apply(state: &mut PanelState, action: Action) {
    let performance = std::sync::Arc::clone(&state.performance);
    match action {
        Action::Close => close(state),
        Action::SelectSection(section) => {
            state.mapping_card.section = section;
            state.mapping_card.section_open = false;
            state.mapping_card.top = 0;
            state.mapping_card.scroll = 0.0;
        }
        Action::Relearn { target, layer } => {
            state.learn = learn::Step::Idle;
            learn::cancel(&performance);
            state.mapping_card.change = None;
            state.mapping_card.change_layer = None;
            state.mapping_card.listen = Some(target);
            state.mapping_card.listen_layer = Some(layer);
            learn::start_listen(Some(layer), target, &performance);
        }
        Action::ChangeTarget { input, layer } => {
            learn::cancel(&performance);
            state.mapping_card.listen = None;
            state.mapping_card.listen_layer = None;
            state.mapping_card.open = false;
            state.mapping_card.change = Some(input);
            state.mapping_card.change_layer = Some(layer);
            state.learn = learn::Step::Choosing;
        }
        Action::Delete(index) => {
            cancel_listen(state);
            if performance.remove_binding(index) {
                state.dirty = true;
            }
        }
    }
}

/// Make the section containing `target` visible and put its row at the top of the band. Used after `CHANGE TARGET`
/// reopens the card: if the moved row left the selected section, the dropdown follows it; on `ALL MAPPINGS` it stays.
/// `layer` is the row's own controller layer, so a target another layer also binds does not scroll to the wrong row.
pub fn reveal_target(state: &mut PanelState, layer: Option<usize>, target: PerformanceTarget) {
    let target_section = target.section();
    let hidden = match state.mapping_card.section {
        Some(selected) => !selected.same(target_section),
        None => false,
    };
    if hidden {
        state.mapping_card.section = Some(target_section);
    }
    let selected = state.mapping_card.section;
    let set = state.performance.layers();
    let mut shown = 0usize;
    let mut flat = 0usize;
    let mut fallback = None;
    for (layer_index, controller) in set.layers.iter().enumerate() {
        for binding in &controller.bindings {
            if flat >= MAX_BINDINGS {
                break;
            }
            flat += 1;
            let visible = match selected {
                None => true,
                Some(section) => section.same(binding.target.section()),
            };
            if visible {
                if binding.target == target {
                    if layer.is_none_or(|wanted| wanted == layer_index) {
                        state.mapping_card.top = shown;
                        state.mapping_card.scroll = 0.0;
                        return;
                    }
                    fallback.get_or_insert(shown);
                }
                shown += 1;
            }
        }
    }
    if let Some(top) = fallback {
        state.mapping_card.top = top;
    } else {
        state.mapping_card.top = 0;
    }
    state.mapping_card.scroll = 0.0;
}

/// Paint the card and answer what was clicked, if anything.
pub fn paint(ui: &mut Ui, state: &mut PanelState, panel: Rect, scale: f32) -> Option<Action> {
    if !state.mapping_card.open {
        return None;
    }
    let rects = card_rects(panel, scale);
    theme::raised_face(ui.painter(), rects.card, theme::CARD_CORNER, scale);
    // The face is registered after the shade and swallows a click on it: a card is dismissed by CLOSE, Escape or a click
    // outside it, never by a click on one of its own blank areas.
    let _face = ui.interact(
        rects.card,
        ui.scope_id().with("mapping-card-face"),
        egui::Sense::click(),
    );

    let set = state.performance.layers();
    let section = state.mapping_card.section;
    let mut entries: Vec<(usize, usize, Binding)> = Vec::new();
    let mut flat = 0usize;
    for (layer_index, layer) in set.layers.iter().enumerate() {
        for binding in &layer.bindings {
            if flat >= MAX_BINDINGS {
                break;
            }
            let index = flat;
            flat += 1;
            let visible = match section {
                None => true,
                Some(selected) => selected.same(binding.target.section()),
            };
            if visible {
                entries.push((index, layer_index, binding.clone()));
            }
        }
    }
    let padding = CARD_PADDING * scale;
    let left = rects.card.left() + padding;
    let right = rects.card.right() - padding;
    let title_y = rects.card.top() + padding;
    let status1_y = title_y + SECTION_HEIGHT * scale + 2.0 * scale;
    let status2_y = status1_y + STATUS * scale;
    let header_y = status2_y + STATUS * scale;

    let painter = ui.painter();
    painter.text(
        Pos2::new(
            left,
            title_y + (SECTION_HEIGHT * scale - 13.0 * scale) * 0.5,
        ),
        Align2::LEFT_TOP,
        "MAPPINGS",
        theme::legend(13.0 * scale),
        theme::BLACK.silkscreen,
    );

    // The section selector in the title row, like the FM card's bank selector.
    let section_response = ui.interact(
        rects.section,
        ui.scope_id().with("mapping-section"),
        egui::Sense::click(),
    );
    let selected_label = section.map(MappingSection::label).unwrap_or("ALL MAPPINGS");
    theme::key_face(
        ui.painter(),
        rects.section,
        transport::key_scale(rects.section),
        state.mapping_card.section_open,
        &theme::BLACK,
    );
    let section_font = theme::legend(10.0 * scale);
    let section_text = Rect::from_min_max(
        Pos2::new(rects.section.left() + 6.0 * scale, rects.section.top()),
        Pos2::new(rects.section.right() - 14.0 * scale, rects.section.bottom()),
    );
    let fitted = text::fit(
        ui.painter(),
        selected_label,
        section_font.clone(),
        section_text.width(),
    );
    ui.painter().text(
        Pos2::new(section_text.left(), rects.section.center().y),
        Align2::LEFT_CENTER,
        fitted,
        section_font,
        theme::BLACK.silkscreen,
    );
    let arrow = Pos2::new(
        rects.section.right() - 8.0 * scale,
        rects.section.center().y,
    );
    let arrow_u = 3.0 * scale;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(arrow.x - arrow_u, arrow.y - arrow_u * 0.6),
            Pos2::new(arrow.x + arrow_u, arrow.y - arrow_u * 0.6),
            Pos2::new(arrow.x, arrow.y + arrow_u * 0.8),
        ],
        theme::BLACK.led_accent,
        egui::Stroke::NONE,
    ));
    if section_response.clicked() {
        state.mapping_card.section_open = !state.mapping_card.section_open;
    }
    let painter = ui.painter();
    painter.text(
        Pos2::new(left, status1_y),
        Align2::LEFT_TOP,
        super::performance::map_line(&state.performance),
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    let mut ports: Vec<&str> = Vec::new();
    for layer in &set.layers {
        let port = layer.port_match.as_deref().unwrap_or("ANY");
        if !ports.contains(&port) {
            ports.push(port);
        }
    }
    if ports.is_empty() {
        ports.push("ANY");
    }
    painter.text(
        Pos2::new(right, status1_y),
        Align2::RIGHT_TOP,
        format!("PORT MATCH: {}", ports.join(", ")),
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    painter.text(
        Pos2::new(left, status2_y),
        Align2::LEFT_TOP,
        format!(
            "NOTE FOCUS {}",
            if state.performance.note_focus() {
                "ON"
            } else {
                "OFF"
            }
        ),
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    painter.text(
        Pos2::new(right, status2_y),
        Align2::RIGHT_TOP,
        format!("bindings {} / {MAX_BINDINGS}", set.binding_count()),
        theme::legend(10.0 * scale),
        theme::BLACK.silkscreen_dim,
    );
    let header_font = theme::legend(9.0 * scale);
    for (rect, label) in [
        (rects.source(0), "SOURCE"),
        (rects.input(0), "INPUT"),
        (rects.target(0), "TARGET"),
    ] {
        let painter = ui.painter();
        painter.text(
            Pos2::new(rect.left() + 2.0 * scale, header_y),
            Align2::LEFT_TOP,
            label,
            header_font.clone(),
            theme::BLACK.silkscreen_dim,
        );
    }

    let count = entries.len();
    let (visible, _) = window(rects.band, scale, count, state.mapping_card.top);
    let max_top = count.saturating_sub(visible);
    // The wheel and trackpad scroll the list while the pointer is over the card; the footer and header stay put.
    let over = ui
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|at| rects.card.contains(at));
    if over {
        let scrolled = ui.input(|input| input.smooth_scroll_delta.y);
        if scrolled != 0.0 {
            scroll_by(
                &mut state.mapping_card,
                scrolled,
                (ROW + GAP) * scale,
                max_top,
            );
        }
    }
    let (visible, mut top) = window(rects.band, scale, count, state.mapping_card.top);
    state.mapping_card.top = top;

    if let Some(mark) = thumb(rects.band, scale, count, visible, top) {
        let response = ui.interact(
            mark.track,
            ui.scope_id().with("mapping-scrollbar"),
            egui::Sense::click_and_drag(),
        );
        if (response.clicked() || response.dragged())
            && let Some(at) = response.interact_pointer_pos()
        {
            let travel = (mark.track.height() - mark.thumb.height()).max(0.0);
            let fraction = if travel <= 0.0 {
                0.0
            } else {
                ((at.y - mark.track.top() - mark.thumb.height() * 0.5) / travel).clamp(0.0, 1.0)
            };
            let last = count.saturating_sub(visible) as f32;
            state.mapping_card.top = (fraction * last).round() as usize;
            state.mapping_card.scroll = 0.0;
            top = state.mapping_card.top;
        }
        let active = response.hovered() || response.dragged();
        if active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if let Some(mark) = thumb(rects.band, scale, count, visible, top) {
            let painter = ui.painter();
            let corner = (SCROLL_TRACK * 0.5 * scale).max(1.0);
            painter.rect_filled(mark.track, corner, theme::BLACK.well);
            painter.rect_filled(
                mark.thumb,
                corner,
                if active {
                    theme::BLACK.led_accent
                } else {
                    theme::BLACK.silkscreen_dim
                },
            );
        }
    }
    if count == 0 {
        ui.painter().text(
            rects.band.center(),
            Align2::CENTER_CENTER,
            "NO BINDINGS",
            theme::legend(10.0 * scale),
            theme::BLACK.silkscreen_dim,
        );
    }

    let names: Vec<(usize, String)> = state
        .strip
        .cells
        .iter()
        .map(|cell| (cell.number, cell.name.clone()))
        .collect();
    let font = theme::legend(10.0 * scale);
    let mut action = None;

    for slot in 0..visible {
        let entry = top + slot;
        let Some((index, layer, binding)) = entries.get(entry).cloned() else {
            break;
        };
        let source_rect = rects.source(slot);
        let source_label = text::fit(
            ui.painter(),
            &binding.source_label(&set.layers[layer]),
            font.clone(),
            (source_rect.width() - 4.0 * scale).max(0.0),
        );
        ui.painter().text(
            Pos2::new(source_rect.left() + 2.0 * scale, source_rect.center().y),
            Align2::LEFT_CENTER,
            source_label,
            font.clone(),
            theme::BLACK.silkscreen_dim,
        );
        let input_rect = rects.input(slot);
        let target_rect = rects.target(slot);
        let input_label = text::fit(
            ui.painter(),
            &binding.input.label(),
            font.clone(),
            (input_rect.width() - 4.0 * scale).max(0.0),
        );
        ui.painter().text(
            Pos2::new(input_rect.left() + 2.0 * scale, input_rect.center().y),
            Align2::LEFT_CENTER,
            input_label,
            font.clone(),
            theme::BLACK.silkscreen,
        );
        let target_label = binding.target.mapping_label(|number| {
            names
                .iter()
                .find(|(owned, _)| *owned == number)
                .map(|(_, name)| name.clone())
        });
        let target_label = text::fit(
            ui.painter(),
            &target_label,
            font.clone(),
            (target_rect.width() - 4.0 * scale).max(0.0),
        );
        ui.painter().text(
            Pos2::new(target_rect.left() + 2.0 * scale, target_rect.center().y),
            Align2::LEFT_CENTER,
            target_label,
            font.clone(),
            theme::BLACK.silkscreen,
        );

        let lit = state.mapping_card.listen == Some(binding.target)
            && state
                .mapping_card
                .listen_layer
                .is_none_or(|armed| armed == layer);
        let relearn = transport::transport_button_fitted(
            ui,
            &format!("mapping-relearn-{index}"),
            rects.relearn(slot),
            "RE-LEARN INPUT",
            lit,
            &theme::BLACK,
            None,
        );
        if relearn.clicked() {
            action = Some(Action::Relearn {
                target: binding.target,
                layer,
            });
        }
        let change = transport::transport_button_fitted(
            ui,
            &format!("mapping-change-{index}"),
            rects.change(slot),
            "CHANGE TARGET",
            false,
            &theme::BLACK,
            None,
        );
        if change.clicked() {
            action = Some(Action::ChangeTarget {
                input: binding.input,
                layer,
            });
        }
        let delete = transport::transport_button_fitted(
            ui,
            &format!("mapping-delete-{index}"),
            rects.delete(slot),
            "DELETE",
            false,
            &theme::BLACK,
            None,
        );
        if delete.clicked() {
            action = Some(Action::Delete(index));
        }
    }

    if transport::card_button(ui, "mapping-close", rects.close, "CLOSE", false).clicked() {
        action = Some(Action::Close);
    }
    if state.mapping_card.listen.is_some() {
        ui.painter().text(
            Pos2::new(rects.close.left() - padding, rects.close.center().y),
            Align2::RIGHT_CENTER,
            "MOVE A CONTROL",
            theme::legend(10.0 * scale),
            theme::BLACK.led_accent,
        );
    }

    // The section menu overlays the card and sits behind its own shield, like the FM bank menu.
    if state.mapping_card.section_open {
        let menu_shield = ui.interact(
            ui.max_rect(),
            ui.scope_id().with("mapping-section-shield"),
            egui::Sense::click(),
        );
        let menu = section_menu_rect(panel, scale);
        let _menu_hover = ui.interact(
            menu,
            ui.scope_id().with("mapping-section-menu"),
            egui::Sense::hover(),
        );
        theme::raised_face(ui.painter(), menu, theme::CARD_CORNER, scale);
        let mut options: Vec<Option<MappingSection>> = vec![None];
        options.extend(MappingSection::ALL.into_iter().map(Some));
        for (slot, option) in options.iter().enumerate() {
            let label = option.map(MappingSection::label).unwrap_or("ALL MAPPINGS");
            let lit = matches!((state.mapping_card.section, *option), (None, None))
                || state
                    .mapping_card
                    .section
                    .zip(*option)
                    .is_some_and(|(selected, candidate)| selected.same(candidate));
            let key = transport::card_button(
                ui,
                &format!("mapping-section-{slot}"),
                section_option_rect(menu, scale, slot),
                label,
                lit,
            );
            if key.clicked() {
                action = Some(Action::SelectSection(*option));
            }
        }
        if menu_shield.clicked() {
            state.mapping_card.section_open = false;
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_shows_twelve_rows_at_the_design_size_and_scrolls_beyond_them() {
        let panel = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE);
        let rects = card_rects(panel, 1.0);
        let (visible, top) = window(rects.band, 1.0, 30, 0);
        assert_eq!(visible, 12);
        assert_eq!(top, 0);
        let (visible, top) = window(rects.band, 1.0, 30, 100);
        assert_eq!(visible, 12);
        assert_eq!(top, 18);
    }

    #[test]
    fn the_row_actions_sit_inside_the_row_without_overlapping() {
        let panel = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE);
        let rects = card_rects(panel, 1.0);
        for n in 0..12 {
            let row = rects.row(n);
            let source = rects.source(n);
            let input = rects.input(n);
            let target = rects.target(n);
            let relearn = rects.relearn(n);
            let change = rects.change(n);
            let delete = rects.delete(n);
            assert!(source.left() >= row.left() - 0.01);
            assert!(source.right() <= input.left() + 0.01);
            assert!(input.left() >= row.left() - 0.01);
            assert!(input.right() <= target.left() + 0.01);
            assert!(target.right() <= relearn.left() + 0.01);
            assert!(relearn.right() <= change.left() + 0.01);
            assert!(change.right() <= delete.left() + 0.01);
            assert!(delete.right() <= row.right() + 0.01);
            assert!(row.bottom() <= rects.band.bottom() + 0.01);
        }
    }
}
