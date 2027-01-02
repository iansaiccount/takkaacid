//! The bordered `PATTERN` section in the performance band.
//!
//! One knob-column wide and two LFO boxes tall, directly under `LFO1`: the heading column carries the title, `COPY` and
//! `PASTE` in the spare slots the LFO boxes keep `SHAPE` and `DEST` in, and the CHOPPER's `RESET` in the third spare;
//! the top row holds the BARS-style grid selector (`GRID` arrows and value well) beside the octave selector (`OCT`),
//! and the bottom row holds the `SHUFFLE` strip aligned to the grid selector's left edge beside the `CLEAR` and
//! `REVERSE` keys. The box lives in [`layout::drum_boxes`] on every face; on `DRUMS` the grid selector spans the whole
//! top row and there is no octave selector, and `SHUFFLE`, `CLEAR`, `REVERSE`, `COPY` and `PASTE` work on the hit
//! masks.

use std::sync::Arc;

use eframe::egui::{self, Pos2, Rect, Ui};

use acid_core::pattern::Grid;

use crate::device::DeviceKind;
use crate::midi;
use crate::state::SharedState;

use super::controls::{Key, held_label, learn_pick, switch_key};
use super::{
    PanelState, actions, arrow_selector, boxed, clear, display, face, layout, learn, panel,
    random_box, section_box, theme, tips, transport,
};

/// The `PATTERN` box's geometry, in window pixels. On `DRUMS` the octave selector's fields are `Rect::NOTHING` and the
/// grid selector spans the top row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatternBoxLayout {
    pub outer: Rect,
    pub heading: Rect,
    pub copy: Rect,
    pub paste: Rect,
    pub clear: Rect,
    pub reset: Rect,
    pub grid_selector: Rect,
    pub grid_down: Rect,
    pub grid_display: Rect,
    pub grid_up: Rect,
    pub octave_selector: Rect,
    pub octave_down: Rect,
    pub octave_display: Rect,
    pub octave_up: Rect,
    pub shuffle: Rect,
    pub reverse: Rect,
}

/// Lay the `PATTERN` section out for `kind`.
///
/// The box is the middle column of the three sections (under `LFO1`), laid out in [`layout::drum_boxes`] on every
/// face. The top row holds the grid selector and the octave selector, each
/// two stacked arrow keys and a value well, split from the main area into two equal cells; on `DRUMS` the grid selector
/// takes the whole row and the octave selector is `Rect::NOTHING`. The bottom row holds the 42 design-px-wide `SHUFFLE`
/// strip at the main area's left edge — its dial face shares the `GRID` selector's left edge — and `CLEAR` and
/// `REVERSE` share the remaining width in two equal 42 design-px tall keys. `COPY` and `PASTE` sit in the heading
/// column's first two spare keys, and the CHOPPER's `RESET` in the third.
pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> PatternBoxLayout {
    let band = layout::drum_boxes(l);
    let section = section_box::section_in(band, section_box::Column::Pattern);
    let (grid_selector, octave_selector) = match kind {
        DeviceKind::Drums => (section.main_top, Rect::NOTHING),
        DeviceKind::Acid
        | DeviceKind::Sampler
        | DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            let top = section_box::cells(section.main_top, 2);
            (top[0], top[1])
        }
    };
    let key_height = section.main_top.height();
    let unit = (band.height() / layout::PERFORM_BAND_HEIGHT).max(0.0);
    let gap = theme::GAP * unit;
    let shuffle = Rect::from_min_max(
        section.main_bottom.min,
        Pos2::new(
            section.main_bottom.left() + key_height,
            section.main_bottom.bottom(),
        ),
    );
    let key_width = ((section.main_bottom.width() - key_height - 2.0 * gap) / 2.0).max(0.0);
    let key = |index: usize| {
        let left = shuffle.right() + gap + index as f32 * (key_width + gap);
        Rect::from_min_max(
            Pos2::new(left, section.main_bottom.center().y - key_height * 0.5),
            Pos2::new(
                left + key_width,
                section.main_bottom.center().y + key_height * 0.5,
            ),
        )
    };
    let grid_arrows = arrow_selector::layout(grid_selector);
    let (octave_up, octave_down, octave_display) = if octave_selector == Rect::NOTHING {
        (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING)
    } else {
        let arrows = arrow_selector::layout(octave_selector);
        (arrows.up, arrows.down, arrows.display)
    };
    PatternBoxLayout {
        outer: section.outer,
        heading: section.heading,
        copy: section.spares[0],
        paste: section.spares[1],
        clear: key(0),
        reset: section.spares[2],
        grid_selector,
        grid_down: grid_arrows.down,
        grid_display: grid_arrows.display,
        grid_up: grid_arrows.up,
        octave_selector,
        octave_down,
        octave_display,
        octave_up,
        shuffle,
        reverse: key(1),
    }
}

/// Draw the `PATTERN` box for the face on the panel: border, title, the spare key, both rows and their controls.
pub(super) fn draw(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    l: &layout::PanelLayout,
    s: f32,
    p: &theme::Palette,
) {
    let kind = state.showing_kind();
    let b = layout(l, kind);
    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "PATTERN", "", s, p);

    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let now = std::time::Instant::now();

    draw_copy(state, shared, ui, &b, s, p, learning);
    draw_paste(state, ui, &b, s, p, learning);
    if matches!(kind, DeviceKind::Chopper) {
        draw_reset(state, shared, ui, b.reset, s, p, learning);
    }
    draw_clear(state, shared, ui, b.clear, p, learning, now);

    draw_grid_selector(state, shared, ui, &b, s, p, learning);
    if b.octave_selector != Rect::NOTHING {
        draw_octave_selector(state, shared, ui, &b, s, p, device, learning, &performance);
    }

    draw_shuffle(
        state,
        shared,
        ui,
        b.shuffle,
        l.knobs.area.height(),
        s,
        p,
        device,
        learning,
        &performance,
    );
    draw_reverse(
        state,
        shared,
        ui,
        b.reverse,
        s,
        p,
        device,
        learning,
        &performance,
    );
}

/// The pattern on the panel, as the clipboard's text — the same text, `from` included, that `Ctrl+C` writes.
fn pattern_text(shared: &SharedState, slot: &str) -> String {
    crate::clipboard::encode(&crate::clipboard::Clip::Pattern {
        pattern: *shared.pattern(),
        from: Some(slot.to_string()),
    })
}

/// `COPY` in the first heading spare: writes the same text `Ctrl+C` writes, with an inner collar while the clipboard
/// still holds the pattern on screen.
#[allow(clippy::too_many_arguments)]
fn draw_copy(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    b: &PatternBoxLayout,
    s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    let slot = display::format_pattern(state.pattern_id);
    // Encoded once per pattern rather than once per frame: the key only asks whether the clipboard still holds what is on
    // screen, and the encoding is a `String` of sixteen steps.
    if !state.copy_text.as_ref().is_some_and(|(pattern, id, _)| {
        Arc::ptr_eq(pattern, &state.pattern) && *id == state.pattern_id
    }) {
        state.copy_text = Some((
            Arc::clone(&state.pattern),
            state.pattern_id,
            pattern_text(shared, &slot),
        ));
    }
    let current = state.copy_text.as_ref().map(|(_, _, text)| text.as_str());
    let holding = current.is_some() && state.copied.as_deref() == current;
    let (label, mnemonic) = held_label(ui, "COPY", tips::Control::Copy);
    let response = ui.interact(
        b.copy,
        ui.scope_id().with("copy-pattern"),
        egui::Sense::click(),
    );
    boxed::paint_key_revealed(ui.painter(), b.copy, label.as_ref(), false, s, p, mnemonic);
    if holding {
        // Indented while the clipboard holds the pattern on screen: a second border inside the key, the way a pressed
        // collar sits inside a real switch. It is the only feedback that says "this is already copied".
        ui.painter().rect_stroke(
            b.copy.shrink(2.0 * s),
            2.0 * s,
            p.silkscreen_stroke(1.0 * s),
            egui::StrokeKind::Inside,
        );
    }
    if response.hovered() {
        theme::key_ring(ui.painter(), b.copy, transport::key_scale(b.copy), false, p);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    tips::hover(&response, state.help(), tips::Control::Copy);
    if response.clicked() && !learning {
        let text = state
            .copy_text
            .as_ref()
            .map(|(_, _, text)| text.clone())
            .unwrap_or_else(|| pattern_text(shared, &slot));
        ui.ctx().copy_text(text.clone());
        state.copied = Some(text);
        state.clipboard_has_pattern = true;
        state.notify(format!("copied {slot}"));
    }
}

/// `PASTE` in the second heading spare: asks egui for a paste, so the `Ctrl+V` event path does the work, and is greyed
/// out and unclickable while the clipboard holds no pattern.
#[allow(clippy::too_many_arguments)]
fn draw_paste(
    state: &mut PanelState,
    ui: &mut Ui,
    b: &PatternBoxLayout,
    s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    if !state.clipboard_has_pattern {
        boxed::paint_key_disabled(ui.painter(), b.paste, "PASTE", s, p);
        return;
    }
    let (label, mnemonic) = held_label(ui, "PASTE", tips::Control::Paste);
    let response = ui.interact(
        b.paste,
        ui.scope_id().with("paste-pattern"),
        egui::Sense::click(),
    );
    boxed::paint_key_revealed(ui.painter(), b.paste, label.as_ref(), true, s, p, mnemonic);
    if response.hovered() {
        theme::key_ring(
            ui.painter(),
            b.paste,
            transport::key_scale(b.paste),
            true,
            p,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    tips::hover(&response, state.help(), tips::Control::Paste);
    if response.clicked() && !learning {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }
}

/// `CLEAR` beside `REVERSE` in the bottom row: still two clicks to empty the pattern.
#[allow(clippy::too_many_arguments)]
fn draw_clear(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    p: &theme::Palette,
    learning: bool,
    now: std::time::Instant,
) {
    let armed = clear::is_armed(state.clear_armed_at, now);
    if switch_key(
        ui,
        state,
        Key {
            id: "clear-pattern",
            rect,
            label: if armed { "CLEAR?" } else { "CLEAR" },
            lit: armed,
            control: tips::Control::Clear,
            target: None,
        },
        p,
    ) && !learning
    {
        actions::clear(state, shared, now);
    }
}

/// The CHOPPER's `RESET` in the heading column's third spare slot.
fn draw_reset(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    let response = ui.interact(
        rect,
        ui.scope_id().with("reset-pattern"),
        egui::Sense::click(),
    );
    boxed::paint_key(ui.painter(), rect, "RESET", false, s, p);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    tips::hover(&response, state.help(), tips::Control::ChopperReset);
    if response.clicked() && !learning {
        let reset = Arc::new(acid_core::chopper::play_in_order(shared.pattern().grid));
        shared.set_pattern(Arc::clone(&reset));
        state.pattern = reset;
        state.dirty = true;
        clear::disarm(state);
    }
}

/// The pattern's current octave, as the octave selector's value well shows it: the octave of the median sounding
/// note (the live notes on a roll face, the sounding steps on a step face), or `None` for silence.
pub fn octave_value(pattern: &acid_core::pattern::Pattern, note_face: bool) -> Option<i8> {
    let mut midis: Vec<i32> = if note_face {
        pattern
            .notes()
            .filter(|note| usize::from(note.start) < pattern.len())
            .map(acid_core::pattern::Note::midi)
            .collect()
    } else {
        pattern
            .steps
            .iter()
            .take(pattern.len())
            .filter(|step| step.on)
            .map(|step| step.midi())
            .collect()
    };
    if midis.is_empty() {
        return None;
    }
    midis.sort_unstable();
    let middle = midis[midis.len() / 2];
    Some(((middle - 12).div_euclid(12)).clamp(i32::from(i8::MIN), i32::from(i8::MAX)) as i8)
}

/// The BARS-style grid selector: two stacked arrow keys (`GRID` forward/back, not learnable) and the value well.
fn draw_grid_selector(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    b: &PatternBoxLayout,
    s: f32,
    p: &theme::Palette,
    learning: bool,
) {
    for (rect, id, up, forward) in [
        (b.grid_up, "pattern-grid-up", true, true),
        (b.grid_down, "pattern-grid-down", false, false),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        let scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        tips::hover(&response, state.help(), tips::Control::Grid);
        if response.clicked() && !learning {
            if forward {
                actions::grid(state, shared);
            } else {
                actions::grid_previous(state, shared);
            }
        }
    }

    let grid = state.pattern.grid;
    let colour = match grid {
        Grid::Sixteenth => arrow_selector::value_ink(false, p),
        Grid::ThirtySecond | Grid::EighthTriplet => arrow_selector::value_ink(true, p),
    };
    let display = ui.interact(
        b.grid_display,
        ui.scope_id().with("pattern-grid-display"),
        egui::Sense::hover(),
    );
    tips::hover(&display, state.help(), tips::Control::Grid);
    arrow_selector::paint_well(
        ui.painter(),
        b.grid_display,
        grid.name(),
        colour,
        "GRID",
        s,
        p,
    );
}

/// The BARS-style octave selector: two stacked arrow keys (`OCT +`/`OCT -`, learnable) and the value well.
#[allow(clippy::too_many_arguments)]
fn draw_octave_selector(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    b: &PatternBoxLayout,
    s: f32,
    p: &theme::Palette,
    device: midi::performance::DeviceScope,
    learning: bool,
    performance: &midi::performance::PerformanceState,
) {
    for (rect, id, up, control, target, octaves) in [
        (
            b.octave_up,
            "octave-up",
            true,
            tips::Control::OctaveUp,
            midi::performance::PerformanceTarget::OctaveUp { device },
            1,
        ),
        (
            b.octave_down,
            "octave-down",
            false,
            tips::Control::OctaveDown,
            midi::performance::PerformanceTarget::OctaveDown { device },
            -1,
        ),
    ] {
        if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
            panel::learn_highlight(ui.painter(), rect, s, p, outline);
        }
        let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
        let scale = transport::key_scale(rect);
        arrow_selector::paint_arrow(ui.painter(), rect, up, response.hovered(), scale, p);
        learn::hover(&response, state, control, target);
        if response.clicked() {
            if learning {
                learn::pick(state, performance, target);
            } else {
                let moved = state.pattern.transposed(12 * octaves);
                state.pattern = Arc::new(moved);
                shared.set_pattern(Arc::clone(&state.pattern));
                state.dirty = true;
                // An octave move changes the pattern, so an armed CLEAR is stale: the second click would empty the line
                // the player has just transposed rather than the one they armed it against.
                clear::disarm(state);
            }
        }
    }

    let octave = octave_value(&state.pattern, state.showing_kind().has_roll());
    let colour = arrow_selector::value_ink(octave.is_some_and(|value| value != 0), p);
    arrow_selector::paint_well(
        ui.painter(),
        b.octave_display,
        &octave.map_or_else(|| "+0".to_string(), |value| format!("{value:+}")),
        colour,
        "OCT",
        s,
        p,
    );
}

/// `SHUFFLE`: the `swing` value the clock has always used, with the same learn target and scratch-value behaviour as
/// the old left cluster.
#[allow(clippy::too_many_arguments)]
fn draw_shuffle(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    cell: Rect,
    band_height: f32,
    s: f32,
    p: &theme::Palette,
    device: midi::performance::DeviceScope,
    learning: bool,
    performance: &midi::performance::PerformanceState,
) {
    let before_swing = shared.swing.get();
    let auto_target = crate::automation::AutomationTarget::Swing {
        device: state.face_device_number(),
    };
    let hand = face::hand_begin(state, auto_target, before_swing, learning);
    let mut value = hand.value;
    let swing_target = midi::performance::PerformanceTarget::Swing { device };
    let response = random_box::perform_knob(
        ui,
        cell,
        band_height,
        s,
        "shuffle",
        "SHUFFLE",
        &mut value,
        p,
    );
    let shown = if hand.editable { value } else { hand.value };
    learn::hover_value(
        &response,
        state,
        tips::Control::Shuffle,
        swing_target,
        || {
            format!(
                "{:.0}%{}",
                shown.clamp(0.0, 1.0) * 100.0,
                if hand.automated { " (automated)" } else { "" }
            )
        },
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, swing_target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        learn_pick(ui, state, performance, "learn-shuffle", cell, swing_target);
    } else if let Some(published) = face::hand_finish(state, auto_target, &hand, &response, value)
        && published != before_swing
    {
        shared.swing.set(published.clamp(0.0, 1.0));
        state.dirty = true;
    }
}

/// `REVERSE`: asks the rack to run this device backwards from the next bar, exactly as the transport-row copy does.
#[allow(clippy::too_many_arguments)]
fn draw_reverse(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
    device: midi::performance::DeviceScope,
    learning: bool,
    performance: &midi::performance::PerformanceState,
) {
    let reversed = shared.is_reversed();
    let target = midi::performance::PerformanceTarget::Reverse { device };
    if let Some(outline) = learn::outline(state.learn, &state.performance, target) {
        panel::learn_highlight(ui.painter(), rect, s, p, outline);
    }
    if switch_key(
        ui,
        state,
        Key {
            id: "pattern-reverse",
            rect,
            label: "REVERSE",
            lit: reversed,
            control: tips::Control::Reverse,
            target: Some(target),
        },
        p,
    ) {
        if learning {
            learn::pick(state, performance, target);
        } else {
            actions::reverse(state, shared);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{arrow_selector, layout, section_box, theme};
    use eframe::egui::{Pos2, Rect};

    fn window(factor: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * factor)
    }

    #[test]
    fn the_pattern_box_is_the_middle_column_and_lives_in_the_boxes_band_on_every_face() {
        let l = layout::layout(window(1.0));
        let b = layout(&l, DeviceKind::Acid);
        let s = section_box::section(&l, section_box::Column::Pattern);
        assert_eq!(b.outer, s.outer);
        assert_eq!(b.heading, s.heading);
        assert_eq!(b.copy, s.spares[0]);
        assert_eq!(b.paste, s.spares[1]);
        assert_eq!(b.reset, s.spares[2]);
        assert!((b.clear.height() - s.main_top.height()).abs() < 0.05);
        assert!((b.reverse.height() - s.main_top.height()).abs() < 0.05);
        assert!((b.outer.width() - 312.0).abs() < 0.05);
        assert!((b.outer.height() - 112.0).abs() < 0.05);
        assert!((b.outer.top() - 499.0).abs() < 0.05);
        assert!((b.outer.bottom() - 611.0).abs() < 0.05);
        let drums = layout(&l, DeviceKind::Drums);
        let drum_section =
            section_box::section_in(layout::drum_boxes(&l), section_box::Column::Pattern);
        assert_eq!(
            drums.outer, b.outer,
            "DRUMS shares the band with the other faces"
        );
        assert_eq!(drums.outer, drum_section.outer);
        assert!((drums.outer.left() - 334.0).abs() < 0.05);
        assert!((drums.outer.top() - 499.0).abs() < 0.05);
        assert!((drums.outer.bottom() - 611.0).abs() < 0.05);
        assert_eq!(drums.grid_selector, drum_section.main_top);
        assert_eq!(drums.octave_selector, Rect::NOTHING);
        assert_eq!(drums.octave_up, Rect::NOTHING);
        assert_eq!(drums.octave_down, Rect::NOTHING);
        assert_eq!(drums.octave_display, Rect::NOTHING);
        assert!((drums.shuffle.left() - drums.grid_selector.left()).abs() < 0.05);
        assert_eq!(drums.copy, drum_section.spares[0]);
        assert_eq!(drums.paste, drum_section.spares[1]);
        assert!(drums.outer.contains_rect(drums.grid_selector));
        assert!(drums.outer.contains_rect(drums.shuffle));
        assert!(drums.outer.contains_rect(drums.clear));
        assert!(drums.outer.contains_rect(drums.reverse));
    }

    #[test]
    fn grid_and_octave_selectors_are_the_top_row_and_shuffle_and_reverse_the_bottom_row() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let b = layout(&l, DeviceKind::Acid);
            let s = section_box::section(&l, section_box::Column::Pattern);
            let top = section_box::cells(s.main_top, 2);
            assert_eq!(b.grid_selector, top[0]);
            assert_eq!(b.octave_selector, top[1]);
            let grid_arrows = arrow_selector::layout(b.grid_selector);
            assert_eq!(b.grid_up, grid_arrows.up);
            assert_eq!(b.grid_down, grid_arrows.down);
            assert_eq!(b.grid_display, grid_arrows.display);
            assert!(b.grid_selector.contains_rect(b.grid_up));
            assert!(b.grid_selector.contains_rect(b.grid_down));
            assert!(b.grid_selector.contains_rect(b.grid_display));
            let arrows = arrow_selector::layout(b.octave_selector);
            assert_eq!(b.octave_up, arrows.up);
            assert_eq!(b.octave_down, arrows.down);
            assert_eq!(b.octave_display, arrows.display);
            assert!(b.octave_selector.contains_rect(b.octave_up));
            assert!(b.octave_selector.contains_rect(b.octave_down));
            assert!(b.octave_selector.contains_rect(b.octave_display));
            assert!((b.shuffle.left() - s.main_bottom.left()).abs() < 0.05);
            assert!((b.shuffle.left() - b.grid_selector.left()).abs() < 0.05);
            assert!((b.shuffle.width() - s.main_top.height()).abs() < 0.05);
            assert!((b.grid_selector.width() - b.octave_selector.width()).abs() < 0.05);
            assert!((b.reverse.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.clear.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.reverse.center().y - s.main_bottom.center().y).abs() < 0.05);
            assert!((b.clear.center().y - s.main_bottom.center().y).abs() < 0.05);
            assert!((b.clear.width() - b.reverse.width()).abs() < 0.05);
            assert!(s.heading.expand(0.05).contains_rect(b.copy));
            assert!(s.heading.expand(0.05).contains_rect(b.paste));
            assert!(s.heading.expand(0.05).contains_rect(b.reset));
            assert_eq!(b.reset, s.spares[2]);
            for rect in [
                b.copy,
                b.paste,
                b.clear,
                b.reset,
                b.grid_selector,
                b.grid_down,
                b.grid_display,
                b.grid_up,
                b.octave_selector,
                b.octave_down,
                b.octave_display,
                b.octave_up,
                b.shuffle,
                b.reverse,
            ] {
                assert!(
                    b.outer.contains_rect(rect),
                    "a PATTERN control escapes its box at {factor}x: {rect:?}"
                );
            }
            assert!(!b.clear.intersects(b.grid_selector));
            assert!(!b.grid_selector.intersects(b.octave_selector));
            assert!(!b.shuffle.intersects(b.clear));
            assert!(!b.clear.intersects(b.reverse));
            assert!(!b.copy.intersects(b.paste));
        }
    }

    #[test]
    fn copy_and_paste_are_the_first_two_spares_and_clear_and_reverse_share_the_bottom_row() {
        for factor in [0.65, 1.0, 1.6] {
            let l = layout::layout(window(factor));
            let b = layout(&l, DeviceKind::Acid);
            let s = section_box::section(&l, section_box::Column::Pattern);
            let unit =
                (l.perform_top.union(l.perform).height() / layout::PERFORM_BAND_HEIGHT).max(0.01);
            let gap = theme::GAP * unit;
            assert_eq!(b.copy, s.spares[0]);
            assert_eq!(b.paste, s.spares[1]);
            assert_eq!(b.reset, s.spares[2]);
            assert!((b.shuffle.left() - s.main_bottom.left()).abs() < 0.05);
            assert!(
                (b.shuffle.width()
                    - section_box::section(&l, section_box::Column::Pattern)
                        .main_top
                        .height())
                .abs()
                    < 0.05
            );
            assert!((b.shuffle.width() - 42.0 * unit).abs() < 0.05);
            let expected_key = (s.main_bottom.width() - b.shuffle.width() - 2.0 * gap) / 2.0;
            assert!(
                (b.clear.width() - expected_key).abs() < 0.05,
                "clear width at {factor}x"
            );
            assert!(
                (b.reverse.width() - expected_key).abs() < 0.05,
                "reverse width at {factor}x"
            );
            if (factor - 1.0).abs() < 0.001 {
                assert!((expected_key - 77.1).abs() < 0.05, "~77.1 design px at 1x");
            }
            assert!((b.clear.left() - b.shuffle.right() - gap).abs() < 0.05);
            assert!((b.reverse.left() - b.clear.right() - gap).abs() < 0.05);
            assert!((b.reverse.right() - s.main_bottom.right()).abs() < 0.05);
            for key in [b.clear, b.reverse] {
                assert!((key.height() - 42.0 * unit).abs() < 0.05);
                assert!((key.center().y - s.main_bottom.center().y).abs() < 0.05);
            }
            assert_eq!(b.shuffle.left(), b.grid_selector.left());
            assert!(!b.shuffle.intersects(b.clear));
            assert!(!b.clear.intersects(b.reverse));
        }
    }

    #[test]
    fn octave_value_reads_the_median_sounding_note_and_ignores_held_notes() {
        use acid_core::pattern::{Grid, Note, Pattern};
        use acid_core::pitch::Pitch;
        let mut notes = Pattern::empty_in(Grid::Sixteenth);
        notes
            .add_note(Note::new(Pitch::C, 2, 100, false, 0, 4))
            .unwrap();
        notes
            .add_note(Note::new(Pitch::E, 2, 100, false, 0, 4))
            .unwrap();
        notes
            .add_note(Note::new(Pitch::G, 2, 100, false, 0, 4))
            .unwrap();
        assert_eq!(octave_value(&notes, true), Some(2));
        assert_eq!(octave_value(&Pattern::empty(), true), None);
        // A note held outside the bar does not affect the readout.
        let mut narrow = Pattern::empty_in(Grid::EighthTriplet);
        narrow
            .add_note(Note::new(Pitch::C, 2, 100, false, 0, 3))
            .unwrap();
        narrow
            .add_note(Note::new(Pitch::C, 5, 100, false, 20, 2))
            .unwrap();
        assert_eq!(octave_value(&narrow, true), Some(2));
    }
}
