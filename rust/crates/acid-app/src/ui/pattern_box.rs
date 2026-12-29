//! The bordered `PATTERN` section in the performance band.
//!
//! One knob-column wide and two LFO boxes tall, directly under `LFO1`: the heading column carries the title, `CLEAR` in
//! the spare slot the LFO boxes keep `SHAPE` in and the CHOPPER's `RESET` in `DEST`'s; the top row holds the BARS-style
//! grid selector (`GRID` arrows and value well) beside the octave selector (`OCT`), and the bottom row holds the
//! `SHUFFLE` dial and the `REVERSE` key. `DRUMS` has no section.

use std::sync::Arc;

use eframe::egui::{self, Pos2, Rect, Ui, vec2};

use acid_core::pattern::Grid;

use crate::device::DeviceKind;
use crate::midi;
use crate::state::SharedState;

use super::controls::{Key, learn_pick, switch_key};
use super::{
    PanelState, actions, arrow_selector, boxed, clear, layout, learn, panel, random_box,
    section_box, shortcuts, theme, tips, transport,
};

/// The `PATTERN` box's geometry, in window pixels. Every field is `Rect::NOTHING` on `DRUMS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatternBoxLayout {
    pub outer: Rect,
    pub heading: Rect,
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

fn empty() -> PatternBoxLayout {
    PatternBoxLayout {
        outer: Rect::NOTHING,
        heading: Rect::NOTHING,
        clear: Rect::NOTHING,
        reset: Rect::NOTHING,
        grid_selector: Rect::NOTHING,
        grid_down: Rect::NOTHING,
        grid_display: Rect::NOTHING,
        grid_up: Rect::NOTHING,
        octave_selector: Rect::NOTHING,
        octave_down: Rect::NOTHING,
        octave_display: Rect::NOTHING,
        octave_up: Rect::NOTHING,
        shuffle: Rect::NOTHING,
        reverse: Rect::NOTHING,
    }
}

/// Lay the `PATTERN` section out inside the performance band for `kind`.
///
/// The box is the middle column of the performance band's three sections (under `LFO1`). Both rows split the main area
/// into two equal cells: the top row holds the grid selector under `SHUFFLE` and the octave selector under `REVERSE`,
/// each two stacked arrow keys and a value well; the bottom row holds the `SHUFFLE` dial cell and `REVERSE` at the top
/// row's 42 design-px key height, centred. `CLEAR` sits in the heading column's first spare key and the CHOPPER's
/// `RESET` in the second. `DRUMS` gets an empty layout.
pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> PatternBoxLayout {
    match kind {
        DeviceKind::Drums => empty(),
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
            let section = section_box::section(l, section_box::Column::Pattern);
            let top = section_box::cells(section.main_top, 2);
            let bottom = section_box::cells(section.main_bottom, 2);
            let key_height = section.main_top.height();
            let reverse = Rect::from_min_size(
                Pos2::new(
                    bottom[1].left(),
                    section.main_bottom.center().y - key_height * 0.5,
                ),
                vec2(bottom[1].width(), key_height),
            );
            let grid_arrows = arrow_selector::layout(top[0]);
            let octave_arrows = arrow_selector::layout(top[1]);
            PatternBoxLayout {
                outer: section.outer,
                heading: section.heading,
                clear: section.spares[0],
                reset: section.spares[1],
                grid_selector: top[0],
                grid_down: grid_arrows.down,
                grid_display: grid_arrows.display,
                grid_up: grid_arrows.up,
                octave_selector: top[1],
                octave_down: octave_arrows.down,
                octave_display: octave_arrows.display,
                octave_up: octave_arrows.up,
                shuffle: bottom[0],
                reverse,
            }
        }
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
    if b.outer == Rect::NOTHING {
        return;
    }
    boxed::outline(ui.painter(), b.outer, s, p);
    boxed::heading(ui.painter(), b.heading, "PATTERN", "", s, p);

    let device = state.face_device();
    let learning = learn::active(state.learn);
    let performance = Arc::clone(&state.performance);
    let now = std::time::Instant::now();

    draw_clear(state, shared, ui, b.clear, s, p, learning, now);
    if matches!(kind, DeviceKind::Chopper) {
        draw_reset(state, shared, ui, b.reset, s, p, learning);
    }

    draw_grid_selector(state, shared, ui, &b, s, p, learning);
    draw_octave_selector(state, shared, ui, &b, s, p, device, learning, &performance);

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

/// `CLEAR` in the heading column's first spare slot: a small key like an LFO's `SHAPE`, still two clicks to empty.
#[allow(clippy::too_many_arguments)]
fn draw_clear(
    state: &mut PanelState,
    shared: &SharedState,
    ui: &mut Ui,
    rect: Rect,
    s: f32,
    p: &theme::Palette,
    learning: bool,
    now: std::time::Instant,
) {
    let armed = clear::is_armed(state.clear_armed_at, now);
    let response = ui.interact(
        rect,
        ui.scope_id().with("clear-pattern"),
        egui::Sense::click(),
    );
    let (shift, ctrl) = ui.input(|input| (input.modifiers.shift, input.modifiers.ctrl));
    boxed::paint_key_revealed(
        ui.painter(),
        rect,
        if armed { "CLEAR?" } else { "CLEAR" },
        armed,
        s,
        p,
        shortcuts::mnemonic(tips::Control::Clear, shift, ctrl),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    tips::hover(&response, state.help(), tips::Control::Clear);
    if response.clicked() && !learning {
        actions::clear(state, shared, now);
    }
}

/// The CHOPPER's `RESET` in the heading column's second spare slot.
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
        Grid::Sixteenth => p.silkscreen_dim,
        Grid::ThirtySecond | Grid::EighthTriplet => p.led_accent,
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
    let colour = if octave.is_none() {
        p.silkscreen_dim
    } else {
        p.led_accent
    };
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
    let mut swing = before_swing;
    let mut scratch = before_swing;
    let swing_target = midi::performance::PerformanceTarget::Swing { device };
    let response = {
        let value = if learning { &mut scratch } else { &mut swing };
        random_box::perform_knob(ui, cell, band_height, s, "shuffle", "SHUFFLE", value, p)
    };
    learn::hover_value(
        &response,
        state,
        tips::Control::Shuffle,
        swing_target,
        || format!("{:.0}%", swing.clamp(0.0, 1.0) * 100.0),
    );
    if let Some(outline) = learn::outline(state.learn, &state.performance, swing_target) {
        panel::learn_highlight(ui.painter(), cell, s, p, outline);
    }
    if learning {
        learn_pick(ui, state, performance, "learn-shuffle", cell, swing_target);
    } else if swing != before_swing {
        shared.swing.set(swing.clamp(0.0, 1.0));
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
    fn the_pattern_box_is_the_middle_column_and_empty_on_drums() {
        let l = layout::layout(window(1.0));
        let b = layout(&l, DeviceKind::Acid);
        let s = section_box::section(&l, section_box::Column::Pattern);
        assert_eq!(b.outer, s.outer);
        assert_eq!(b.heading, s.heading);
        assert_eq!(b.clear, s.spares[0]);
        assert_eq!(b.reset, s.spares[1]);
        assert!((b.outer.width() - 312.0).abs() < 0.05);
        assert!((b.outer.height() - 112.0).abs() < 0.05);
        assert_eq!(layout(&l, DeviceKind::Drums).outer, Rect::NOTHING);
        assert_eq!(layout(&l, DeviceKind::Drums), empty());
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
            let bottom = section_box::cells(s.main_bottom, 2);
            assert_eq!(b.shuffle, bottom[0]);
            assert!((b.reverse.left() - bottom[1].left()).abs() < 0.05);
            assert!((b.reverse.width() - bottom[1].width()).abs() < 0.05);
            assert!((b.reverse.height() - s.main_top.height()).abs() < 0.05);
            assert!((b.reverse.center().y - s.main_bottom.center().y).abs() < 0.05);
            // Both rows split the same x range into equal cells: REVERSE, OCT and GRID are all exactly as wide as each
            // other, and SHUFFLE sits directly under the GRID selector.
            assert!((b.reverse.width() - b.octave_selector.width()).abs() < 0.05);
            assert!((b.grid_selector.width() - b.octave_selector.width()).abs() < 0.05);
            assert!((b.grid_selector.left() - b.shuffle.left()).abs() < 0.05);
            assert!((b.grid_selector.right() - b.shuffle.right()).abs() < 0.05);
            assert!((b.clear.height() - s.spares[0].height()).abs() < 0.05);
            assert!((b.clear.height() - 14.0 * factor).abs() < 0.05);
            assert!(s.heading.contains_rect(b.clear));
            assert!(s.heading.contains_rect(b.reset));
            assert_eq!(b.reset, s.spares[1]);
            for rect in [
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
            assert!(!b.shuffle.intersects(b.reverse));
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
