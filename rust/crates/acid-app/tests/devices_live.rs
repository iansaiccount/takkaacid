//! The strip: one cell per device, a click to select, a click on MUTE for that device, the external MIDI activity
//! lamp, and `+`.

use acid_app::device::Request;
use acid_app::midi::performance::{DeviceScope, PerformanceTarget};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;
use acid_app::ui::layout::{layout, strip_add_rect, strip_cells};
use acid_app::ui::strip::{
    StripCell, StripDrag, auto_lock_rect, caret_rect, key_lock_rect, lamp_rect, mute_rect,
    name_rect, solo_rect,
};
use eframe::egui::{Context, Event, FullOutput, Modifiers, PointerButton, Pos2, Rect, vec2};

mod common;
use common::*;
// This file's window is the design size: the strip is drawn at it.
use common::design_screen as screen;

/// One frame at this file's window, answering everything it painted: a strip's fills are read back off the paint.
fn run(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> FullOutput {
    run_frame(ctx, screen(), panel, shared, events)
}

fn panel_of(names: &[(&str, bool)]) -> PanelState {
    let mut panel = PanelState::default();
    panel.strip.cells = names
        .iter()
        .enumerate()
        .map(|(index, (name, muted))| StripCell {
            name: (*name).to_string(),
            kind: acid_app::device::DeviceKind::Acid,
            // Numbers are stable for a device's life and are not the cell's position: `panel_of` hands them out in order.
            number: index + 1,
            scheme: acid_app::device::Scheme::Black,
            muted: *muted,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    // One shared state per cell, in cell order, the way `main` fills `PanelState::states` from the rack.
    panel.states = names.iter().map(|_| SharedState::new()).collect();
    panel
}

fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

/// A drag on the strip, in the frames egui needs: the pointer at the cell, the press, the pointer at the target, the release.
/// egui decides "drag" by movement, so a press and release in one place is a click and not a drag.
fn drag(ctx: &Context, panel: &mut PanelState, shared: &SharedState, from: Pos2, to: Pos2) {
    drop(run(ctx, panel, shared, vec![Event::PointerMoved(from)]));
    drop(run(
        ctx,
        panel,
        shared,
        vec![press(from, Modifiers::default())],
    ));
    drop(run(ctx, panel, shared, vec![Event::PointerMoved(to)]));
    drop(run(ctx, panel, shared, vec![release(to)]));
}

#[test]
fn the_add_key_opens_the_picker() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false)]);
    panel.strip.selected = 0;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let add = strip_add_rect(layout(screen()).strip);
    click(&ctx, &mut panel, &state, add.center());
    assert_eq!(
        panel.device_request,
        Some(Request::OpenPicker),
        "the add key opens the picker, which offers the kinds there are"
    );
}

/// Every slot the rack does not fill is painted as an `EMPTY SLOT` cell that opens the picker (unless a learn is
/// choosing), and answers the pointer with the add key's own help.
#[test]
fn an_empty_slot_is_painted_and_opens_the_picker() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false)]);
    let ctx = Context::default();
    let cells = strip_cells(layout(screen()).strip);
    let output = run(&ctx, &mut panel, &state, vec![]);
    assert!(
        painted_text(&output)
            .iter()
            .any(|line| line == "EMPTY SLOT"),
        "the unfilled shell paints its caption"
    );

    let tip = hover(&ctx, &mut panel, &state, screen(), cells[1].center())
        .into_iter()
        .rfind(|text| text.contains('\n'))
        .unwrap_or_default();
    assert!(
        tip.starts_with("ADD DEVICE") && tip.contains("up to eight"),
        "an empty slot wears the add key's help: {tip:?}"
    );

    click(&ctx, &mut panel, &state, cells[1].center());
    assert_eq!(
        panel.device_request,
        Some(Request::OpenPicker),
        "an empty slot opens the add-device picker"
    );

    // A learn is choosing a target: clicking the empty slot must not open the picker over it.
    panel.device_request = None;
    panel.learn = acid_app::ui::learn::Step::Choosing;
    click(&ctx, &mut panel, &state, cells[1].center());
    assert_eq!(panel.device_request, None);
}

/// A drag lifted from the bottom row lands on a top-row slot by number, and an empty slot is never a drop target: the
/// drag is looked up among the filled cells only, so a release over an empty slot never asks for an out-of-range move.
#[test]
fn a_drag_crosses_rows_and_empty_slots_are_not_drop_targets() {
    let state = SharedState::new();
    let mut panel = panel_of(&[
        ("FIRST", false),
        ("SECOND", false),
        ("THIRD", false),
        ("FOURTH", false),
        ("FIFTH", false),
    ]);
    let ctx = Context::default();
    let cells = strip_cells(layout(screen()).strip);
    run(&ctx, &mut panel, &state, vec![]);

    // The fifth device is the first slot of the bottom row; the second slot is on the top row.
    drag(
        &ctx,
        &mut panel,
        &state,
        name_rect(cells[4]).center(),
        name_rect(cells[1]).center(),
    );
    assert_eq!(
        panel.device_request,
        Some(Request::MoveDevice { number: 5, to: 1 }),
        "a drag across the two rows moves the machine by number"
    );

    // Drag the second device (top row) over the first empty bottom-row slot and release there: the empty slot is not a
    // target, and the drag never left the filled cells, so nothing is asked.
    panel.device_request = None;
    let empty = cells[6];
    drag(
        &ctx,
        &mut panel,
        &state,
        name_rect(cells[1]).center(),
        empty.center(),
    );
    assert_eq!(
        panel.device_request, None,
        "a release on an empty slot asks for no move"
    );
    assert_eq!(panel.strip_drag, None);

    // Crossing a filled cell first and then an empty one keeps the last filled cell as the landing slot.
    panel.device_request = None;
    drop(run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[4]).center())],
    ));
    drop(run(
        &ctx,
        &mut panel,
        &state,
        vec![press(name_rect(cells[4]).center(), Modifiers::default())],
    ));
    drop(run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[2]).center())],
    ));
    drop(run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(empty.center())],
    ));
    assert_eq!(
        panel.strip_drag,
        Some(StripDrag { number: 5, over: 2 }),
        "the empty slot does not take the drag's `over`"
    );
    drop(run(&ctx, &mut panel, &state, vec![release(empty.center())]));
    assert_eq!(
        panel.device_request,
        Some(Request::MoveDevice { number: 5, to: 2 }),
        "the last filled cell stays the landing slot"
    );
}

#[test]
fn clicking_the_second_cell_selects_the_second_device() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let cells = strip_cells(layout(screen()).strip);
    click(&ctx, &mut panel, &state, name_rect(cells[1]).center());
    assert_eq!(panel.device_request, Some(Request::Select(1)));
}

#[test]
fn the_mute_key_carries_the_cell_it_was_drawn_for() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", true)]);
    panel.strip.selected = 0; // device 1 is on the panel; the click is on device 2's key
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let cells = strip_cells(layout(screen()).strip);
    click(&ctx, &mut panel, &state, mute_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickMute {
            index: 1,
            chain: false
        }),
        "muting a device that is already muted must ask to unmute that device"
    );
}

#[test]
fn the_solo_key_carries_the_cell_it_was_drawn_for_and_is_learnable() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    panel.strip.selected = 0;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    click(&ctx, &mut panel, &state, solo_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickSolo {
            index: 1,
            chain: false
        }),
        "SOLO asks the rack to toggle that cell's device"
    );

    panel.device_request = None;
    panel.learn = acid_app::ui::learn::Step::Choosing;
    click(&ctx, &mut panel, &state, solo_rect(cells[0]).center());
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(
            acid_app::midi::performance::PerformanceTarget::Solo {
                device: acid_app::midi::performance::DeviceScope::Device(1),
            }
        )
    );
    assert_eq!(
        panel.device_request, None,
        "picking S learns the solo target without toggling it"
    );
}

#[test]
fn the_lock_keys_send_a_normal_strip_click_and_a_shift_chain_click() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    panel.strip.selected = 0;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    click(&ctx, &mut panel, &state, key_lock_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickKeyboardLock {
            index: 1,
            chain: false
        }),
        "a normal click on the keyboard lock key asks to isolate that cell's device"
    );
    panel.device_request = None;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        key_lock_rect(cells[1]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickKeyboardLock {
            index: 1,
            chain: true
        }),
        "a Shift-click asks to add or remove that cell's device in the keyboard chain"
    );
    panel.device_request = None;
    click(&ctx, &mut panel, &state, auto_lock_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickAutomationLock {
            index: 1,
            chain: false
        }),
        "a normal click on the automation lock key asks to isolate that cell's device"
    );
    panel.device_request = None;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        auto_lock_rect(cells[1]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickAutomationLock {
            index: 1,
            chain: true
        }),
        "a Shift-click asks to add or remove that cell's device in the automation chain"
    );

    panel.device_request = None;
    panel.learn = acid_app::ui::learn::Step::Choosing;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        key_lock_rect(cells[0]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(PerformanceTarget::KeyboardLock {
            device: DeviceScope::Device(1),
        })
    );
    assert_eq!(
        panel.device_request, None,
        "picking KEY LOCK learns it without toggling the lock or selecting the cell, even with Shift"
    );

    panel.learn = acid_app::ui::learn::Step::Choosing;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        auto_lock_rect(cells[0]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.learn,
        acid_app::ui::learn::Step::Listening(PerformanceTarget::AutomationLock {
            device: DeviceScope::Device(1),
        })
    );
    assert_eq!(panel.device_request, None);
}

#[test]
fn the_lock_keys_light_for_every_member_of_a_chain() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("ACID 2", false), ("ACID 3", false)]);
    panel.performance.set_keyboard_locks(vec![2, 3]);
    panel.performance.set_automation_locks(vec![1, 3]);
    let performance = std::sync::Arc::clone(&panel.performance);
    for cell in &mut panel.strip.cells {
        cell.key_locked = performance.keyboard_locked(cell.number);
        cell.auto_locked = performance.automation_locked(cell.number);
    }
    let ctx = Context::default();
    let cells = strip_cells(layout(screen()).strip);
    let accent = acid_app::ui::theme::palette(panel.strip.cells[0].scheme).led_accent;
    let stroke_at = |output: &FullOutput, target: Rect| {
        painted_strokes(output)
            .into_iter()
            .find(|(rect, _)| {
                (rect.left() - target.left()).abs() < 1.0
                    && (rect.top() - target.top()).abs() < 1.0
                    && (rect.width() - target.width()).abs() < 1.0
                    && (rect.height() - target.height()).abs() < 1.0
            })
            .map(|(_, stroke)| stroke.color)
    };

    let output = run(&ctx, &mut panel, &state, vec![]);
    for (index, cell) in cells.iter().enumerate() {
        let number = index + 1;
        assert_eq!(
            stroke_at(&output, key_lock_rect(*cell)) == Some(accent),
            matches!(number, 2 | 3),
            "device {number}'s keyboard lock key lights exactly when it is in the chain"
        );
        assert_eq!(
            stroke_at(&output, auto_lock_rect(*cell)) == Some(accent),
            matches!(number, 1 | 3),
            "device {number}'s automation lock key lights exactly when it is in the chain"
        );
    }
}

#[test]
fn the_lock_keys_light_in_the_accent_colour_when_that_cell_is_locked() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    let cells = strip_cells(layout(screen()).strip);
    let accent = acid_app::ui::theme::palette(panel.strip.cells[0].scheme).led_accent;
    let stroke_at = |output: &FullOutput, target: Rect| {
        painted_strokes(output)
            .into_iter()
            .find(|(rect, _)| {
                (rect.left() - target.left()).abs() < 1.0
                    && (rect.top() - target.top()).abs() < 1.0
                    && (rect.width() - target.width()).abs() < 1.0
                    && (rect.height() - target.height()).abs() < 1.0
            })
            .map(|(_, stroke)| stroke.color)
    };

    let output = run(&ctx, &mut panel, &state, vec![]);
    let key_unlit = stroke_at(&output, key_lock_rect(cells[0])).expect("the key lock face");
    let auto_unlit = stroke_at(&output, auto_lock_rect(cells[0])).expect("the auto lock face");
    assert_ne!(key_unlit, accent);
    assert_ne!(auto_unlit, accent);

    panel.strip.cells[0].key_locked = true;
    panel.strip.cells[0].auto_locked = true;
    let output = run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        stroke_at(&output, key_lock_rect(cells[0])),
        Some(accent),
        "the locked cell's keyboard key lights in the accent colour"
    );
    assert_eq!(
        stroke_at(&output, auto_lock_rect(cells[0])),
        Some(accent),
        "the locked cell's automation key lights in the accent colour"
    );
}

#[test]
fn a_drag_that_starts_on_a_lock_key_moves_nothing() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    for start in [
        key_lock_rect(cells[1]).center(),
        auto_lock_rect(cells[1]).center(),
    ] {
        panel.device_request = None;
        drag(&ctx, &mut panel, &state, start, cells[0].center());
        assert_eq!(
            panel.device_request, None,
            "nothing was dragged from {start:?}"
        );
        assert_eq!(panel.strip_drag, None);
    }
}

#[test]
fn shift_click_on_a_cells_solo_or_mute_asks_for_the_chain() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        solo_rect(cells[1]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickSolo {
            index: 1,
            chain: true
        }),
        "Shift-click on S asks for the solo chain"
    );

    panel.device_request = None;
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &state,
        mute_rect(cells[1]).center(),
        Modifiers::SHIFT,
    );
    assert_eq!(
        panel.device_request,
        Some(Request::ClickMute {
            index: 1,
            chain: true
        }),
        "Shift-click on M asks for the mute chain"
    );

    panel.device_request = None;
    click(&ctx, &mut panel, &state, solo_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickSolo {
            index: 1,
            chain: false
        }),
        "a plain click on S still asks for a normal click"
    );

    panel.device_request = None;
    click(&ctx, &mut panel, &state, mute_rect(cells[1]).center());
    assert_eq!(
        panel.device_request,
        Some(Request::ClickMute {
            index: 1,
            chain: false
        }),
        "a plain click on M still asks for a normal click"
    );
}

#[test]
fn the_solo_key_lights_when_that_cell_is_soloed() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    let cells = strip_cells(layout(screen()).strip);
    let fill_of = |output: &FullOutput, key_rect: Rect| {
        let (filled, _) = painted(output);
        filled
            .iter()
            .find(|(rect, _)| {
                (rect.left() - key_rect.left()).abs() < 2.0
                    && (rect.top() - key_rect.top()).abs() < 2.0
                    && (rect.width() - key_rect.width()).abs() < 2.0
                    && (rect.height() - key_rect.height()).abs() < 2.0
            })
            .map(|(_, colour)| *colour)
    };

    panel.solo = Vec::new();
    let output = run(&ctx, &mut panel, &state, vec![]);
    let dark = fill_of(&output, solo_rect(cells[0])).expect("the unlit SOLO key face is painted");
    let dark_second =
        fill_of(&output, solo_rect(cells[1])).expect("the second unlit SOLO key face is painted");
    panel.solo = vec![1];
    let output = run(&ctx, &mut panel, &state, vec![]);
    let lit = fill_of(&output, solo_rect(cells[0])).expect("the lit SOLO key face is painted");
    assert_ne!(lit, dark, "the soloed device's S key lights");

    panel.solo = vec![1, 2];
    let output = run(&ctx, &mut panel, &state, vec![]);
    let first = fill_of(&output, solo_rect(cells[0])).expect("the first lit S key is painted");
    let second = fill_of(&output, solo_rect(cells[1])).expect("the second lit S key is painted");
    assert_ne!(first, dark, "every device in the solo chain lights");
    assert_ne!(
        second, dark_second,
        "every device in the solo chain lights, not only the first"
    );
}

/// The panel may see a removal one frame after `main` made it, so the mirror it was handed is clamped before anything
/// draws: a selection pointing past the end must not index out of bounds.
#[test]
fn a_selection_past_the_end_is_clamped_rather_than_panicking() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false)]);
    panel.strip.selected = 3;
    let ctx = Context::default();

    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.strip.selected, 0);

    // And a strip with no cells at all is a first frame, not a crash.
    panel.strip.cells.clear();
    panel.strip.selected = 2;
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.strip.selected, 0);
}

/// The plan's headline: the editor is not a mirror, so looking at the other device and back must keep the step the hand was
/// on, the step mode and the roll state — and a device the panel has never shown starts on its own first step.
#[test]
fn looking_at_the_other_device_and_back_keeps_the_step_you_were_on() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    // One frame with nothing on it yet: the panel's first switch is from no device to device 1, which lays that
    // device's editor down from a default. The hand's work starts after it, as it does in the app.
    run(&ctx, &mut panel, &state, vec![]);
    panel.selected = 4;
    panel.step_mode = true;
    panel.roll = true;
    panel.roll_low = 36;
    panel.roll_selected = Some(2);

    // The rack has moved the selection; the panel has not caught up yet.
    panel.strip.selected = 1;
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.focused, Some(2), "the panel is on BASS's editor");
    assert_eq!(
        panel.selected, 0,
        "a device the panel has never edited starts on step 1"
    );
    assert!(!panel.step_mode);
    assert!(!panel.roll, "the arriving device's roll starts closed");
    assert_eq!(
        panel.roll_low,
        acid_app::ui::roll::DEFAULT_ROLL_LOW,
        "and on the default pitch window"
    );
    assert_eq!(panel.roll_selected, None);

    panel.strip.selected = 0;
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.focused, Some(1), "and back on ACID 1's");
    assert_eq!(panel.selected, 4, "the step the hand was on came back");
    assert!(panel.step_mode);
    assert!(panel.roll);
    assert_eq!(panel.roll_low, 36);
    assert_eq!(panel.roll_selected, Some(2));
}

/// Every filled rectangle and every stroked one egui drew: a cell's face, its lamp, its border. A circle counts as filled,
/// because that is how the lamp is drawn — the face may not use a font glyph for it.
fn painted(output: &FullOutput) -> (Vec<(Rect, eframe::egui::Color32)>, Vec<Rect>) {
    use eframe::egui::Shape;

    fn walk(
        shape: &Shape,
        filled: &mut Vec<(Rect, eframe::egui::Color32)>,
        stroked: &mut Vec<Rect>,
    ) {
        match shape {
            Shape::Rect(rect) if rect.fill != eframe::egui::Color32::TRANSPARENT => {
                filled.push((rect.rect, rect.fill))
            }
            Shape::Rect(rect) => stroked.push(rect.rect),
            Shape::Circle(circle) => filled.push((
                Rect::from_center_size(
                    circle.center,
                    vec2(circle.radius * 2.0, circle.radius * 2.0),
                ),
                circle.fill,
            )),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, filled, stroked)),
            _ => {}
        }
    }

    let mut filled = Vec::new();
    let mut stroked = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut filled, &mut stroked);
    }
    (filled, stroked)
}

/// Every line the frame drew, with its stroke: the strip's drop marker is a stroke, and no fill would say it was there.
fn lines(output: &FullOutput) -> Vec<([Pos2; 2], eframe::egui::Stroke)> {
    use eframe::egui::Shape;

    fn walk(shape: &Shape, found: &mut Vec<([Pos2; 2], eframe::egui::Stroke)>) {
        match shape {
            Shape::LineSegment { points, stroke } => found.push((*points, *stroke)),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

/// The selected cell wears the accent border and its neighbour does not; the lamp lights only for a device that received
/// external MIDI, and a playing transport without MIDI leaves it dark. Both are painter shapes, so both are read back from
/// what was drawn rather than from any private state.
#[test]
fn the_selected_cell_wears_the_accent_and_midi_activity_lights_its_lamp() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    panel.strip.selected = 1;
    // Device 1 is playing its transport but received no external MIDI; device 2 received a message.
    panel.states[0].set_transport(acid_app::device::Transport::Playing);
    panel.states[1].mark_midi_input();
    assert!(panel.states[0].is_playing(), "device 1 is playing");

    let ctx = Context::default();
    let output = run(&ctx, &mut panel, &state, vec![]);

    let cells = strip_cells(layout(screen()).strip);
    let (filled, stroked) = painted(&output);

    // The border is stroked inside the cell, so it is a rect within a pixel of the cell's own bounds.
    let outlined = |cell: Rect| {
        stroked.iter().any(|rect| {
            (rect.left() - cell.left()).abs() < 2.0
                && (rect.top() - cell.top()).abs() < 2.0
                && (rect.width() - cell.width()).abs() < 2.0
                && (rect.height() - cell.height()).abs() < 2.0
        })
    };
    assert!(outlined(cells[1]), "the selected cell's border is drawn");
    assert!(!outlined(cells[0]), "and its neighbour's is not");

    // The lamp is drawn either way — it is the *colour* that says whether that device received MIDI — and it is the only
    // small filled shape inside a cell: the face and the MUTE key are much wider.
    let lamp = |cell: Rect| {
        filled
            .iter()
            .find(|(rect, _)| {
                rect.width() < 20.0 && rect.width() > 2.0 && cell.contains_rect(*rect)
            })
            .map(|(rect, colour)| (*rect, *colour))
    };
    let (rect, colour) = lamp(cells[1]).expect("the lit cell's lamp circle");
    let want = lamp_rect(cells[1]);
    assert!(
        (rect.center() - want.center()).length() < 1.0 && (rect.width() - want.width()).abs() < 1.0,
        "the lamp keeps its circle geometry and position"
    );
    assert_eq!(
        colour,
        acid_app::ui::theme::BLACK.led_on,
        "a device that received external MIDI lights its lamp"
    );
    assert_eq!(
        lamp(cells[0]).map(|(_, colour)| colour),
        Some(acid_app::ui::theme::BLACK.led_off),
        "a playing device with no external MIDI stays dark"
    );
}

/// Removing a device is `main`'s, and the panel learns of it only through the mirror shrinking by one. The editor slots
/// are per device, so the survivor must not inherit the removed device's step and step mode: identity is the device's
/// number, which never moves, not the cell's position, which does.
#[test]
fn removing_the_first_device_does_not_hand_its_editor_to_the_survivor() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    // The first frame settles device 1's editor from a default; what the hand does comes after it.
    run(&ctx, &mut panel, &state, vec![]);
    // Device 1's editor, made distinguishable from a fresh one in every field it keeps.
    panel.selected = 4;
    panel.step_mode = true;
    // Visit device 2, so that its editor is a slot of its own rather than a default worked out on arrival, then come back.
    panel.strip.selected = 1;
    run(&ctx, &mut panel, &state, vec![]);
    panel.strip.selected = 0;
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.selected, 4, "device 1 kept the step it was on");

    // `main` removes the device on the panel and refills the mirror with what is left; `BASS` is now the only cell.
    panel.strip.cells.remove(0);
    panel.strip.selected = 0;
    run(&ctx, &mut panel, &state, vec![]);

    assert_eq!(panel.selected, 0, "the survivor starts on its own step");
    assert!(!panel.step_mode, "and its own step mode");
}

/// The face is the selected device's, read back off the paint: an amber slab when it asks for yellow, the near-black one when
/// it does not. This is the test task 2 could not write — nothing proved a painter *used* the palette it was handed.
#[test]
fn the_face_follows_the_device_it_shows() {
    use acid_app::device::Scheme;
    use acid_app::ui::{layout::layout, theme};

    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    let ctx = Context::default();
    let face = layout(screen()).panel;
    let face_fill = |output: &FullOutput| {
        painted(output)
            .0
            .into_iter()
            .find(|(rect, _)| {
                (rect.left() - face.left()).abs() < 1.0 && (rect.width() - face.width()).abs() < 1.0
            })
            .map(|(_, colour)| colour)
    };

    panel.scheme = Scheme::Black;
    let output = run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        face_fill(&output),
        Some(theme::BLACK.panel),
        "a black device paints the face it has always had"
    );

    panel.scheme = Scheme::AmbientMoss;
    let output = run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        face_fill(&output),
        Some(theme::palette(Scheme::AmbientMoss).panel),
        "and a themed one paints its own face"
    );
    assert_ne!(
        theme::palette(Scheme::AmbientMoss).panel,
        theme::BLACK.panel,
        "or this would pass without the theme reaching the face at all"
    );
}

/// Each strip cell wears its own device's colours, so the strip says which machine is which before a hand clicks one.
#[test]
fn the_strip_cell_wears_its_own_devices_colours() {
    use acid_app::device::Scheme;
    use acid_app::ui::{layout, theme};

    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false), ("BASS", false)]);
    panel.scheme = Scheme::Black;
    panel.strip.cells[1].scheme = Scheme::AmbientMoss;
    let ctx = Context::default();
    let output = run(&ctx, &mut panel, &state, vec![]);

    let cells = layout::strip_cells(layout::layout(screen()).strip);
    let (filled, _) = painted(&output);
    let cell_fill = |cell: Rect| {
        filled
            .iter()
            .find(|(rect, _)| {
                (rect.left() - cell.left()).abs() < 1.0 && (rect.width() - cell.width()).abs() < 1.0
            })
            .map(|(_, colour)| *colour)
    };
    assert_eq!(
        cell_fill(cells[0]),
        Some(theme::BLACK.panel),
        "the black device's cell is a miniature of the face it has always had"
    );
    assert_eq!(
        cell_fill(cells[1]),
        Some(theme::palette(Scheme::AmbientMoss).panel),
        "and a themed device's cell wears that theme, whatever the panel is showing"
    );
}

/// The drag carries the machine's **number**: the cell is keyed by its index, which a removal moves, and the number is what
/// `main` can still find when the hand lets go.
#[test]
fn dragging_a_cell_to_the_front_asks_to_move_that_device() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false), ("THIRD", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    drag(
        &ctx,
        &mut panel,
        &state,
        name_rect(cells[2]).center(),
        name_rect(cells[0]).center(),
    );
    assert_eq!(
        panel.device_request,
        Some(Request::MoveDevice { number: 3, to: 0 }),
        "the third machine, by number, to the first slot"
    );
    assert_eq!(panel.strip_drag, None, "the release ends the drag");
}

/// The drag is readable while it is up: the machine it carries and the cell it is over, and nothing is asked until it lands.
#[test]
fn the_drag_holds_the_devices_number_and_the_cell_it_is_over() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false), ("THIRD", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);
    let button = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };

    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[1]).center())],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![button(name_rect(cells[1]).center(), true)],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[0]).center())],
    );

    assert_eq!(
        panel.strip_drag,
        Some(StripDrag { number: 2, over: 0 }),
        "the second cell's number, over the first cell — a number, not the index the cell is keyed by"
    );
    assert_eq!(
        panel.device_request, None,
        "nothing is asked until the hand lets go"
    );
}

/// A press that does not move is still a click, and a drag released where it started is not a move.
#[test]
fn a_press_that_does_not_move_is_a_click_and_a_drag_that_lands_where_it_started_asks_nothing() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    click(&ctx, &mut panel, &state, name_rect(cells[1]).center());
    assert_eq!(panel.device_request, Some(Request::Select(1)));
    assert_eq!(panel.strip_drag, None, "a click is not a drag");

    panel.device_request = None;
    // A drag that moves away and comes back: the release lands on the machine's own slot, so there is nothing to ask. A press
    // and release in one place never moves, so egui answers it as the click above rather than as this.
    let button = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[1]).center())],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![button(name_rect(cells[1]).center(), true)],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[0]).center())],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::PointerMoved(name_rect(cells[1]).center())],
    );
    run(
        &ctx,
        &mut panel,
        &state,
        vec![button(name_rect(cells[1]).center(), false)],
    );
    assert_eq!(
        panel.device_request, None,
        "a drag that lands on its own cell asks nothing"
    );
    assert_eq!(panel.strip_drag, None);
}

/// `MUTE` and the caret are click-only and registered after the cell, so a press on one is theirs and moves no machine.
#[test]
fn a_drag_that_starts_on_the_mute_key_or_the_caret_moves_nothing() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);

    for start in [mute_rect(cells[1]).center(), caret_rect(cells[0]).center()] {
        panel.device_request = None;
        drag(&ctx, &mut panel, &state, start, cells[0].center());
        assert_eq!(
            panel.device_request, None,
            "nothing was dragged from {start:?}"
        );
        assert_eq!(panel.strip_drag, None);
    }
}

/// While a drag is up, a line names the slot the machine would land in — read back from the paint, because the marker is a
/// stroke and nothing else about the frame says it is there.
#[test]
fn a_drag_paints_a_marker_where_the_machine_would_land() {
    use acid_app::ui::layout::scale;
    use acid_app::ui::strip::drop_marker;
    use acid_app::ui::theme;

    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false), ("THIRD", false)]);
    // SECOND, the second cell, is being carried over the first.
    panel.strip_drag = Some(StripDrag { number: 2, over: 0 });

    let ctx = Context::default();
    let output = run(&ctx, &mut panel, &state, vec![]);
    let cells = strip_cells(layout(screen()).strip);
    let s = scale(screen());
    let want = drop_marker(&cells, 1, 0, s).expect("a marker toward the front");
    let landing = theme::palette(panel.strip.cells[0].scheme).led_accent;

    let drawn = lines(&output);
    assert!(
        drawn.iter().any(|(points, stroke)| {
            (points[0].x - want[0].x).abs() < 0.5
                && (points[0].y - want[0].y).abs() < 0.5
                && (points[1].y - want[1].y).abs() < 0.5
                && stroke.color == landing
                && (stroke.width - 2.0 * s).abs() < 0.01
        }),
        "the marker the helper names is drawn: {drawn:?}"
    );
}

/// A card is modal by design, and the drag has to respect it: a press-and-move over the dimmed strip behind an open card moves
/// nothing, so a card can never describe one machine while a gesture changes the list under it.
#[test]
fn a_drag_behind_an_open_card_moves_nothing() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    assert!(panel.a_card_is_up(), "the device card is up");
    let cells = strip_cells(layout(screen()).strip);

    drag(
        &ctx,
        &mut panel,
        &state,
        name_rect(cells[1]).center(),
        name_rect(cells[0]).center(),
    );
    assert_eq!(
        panel.device_request, None,
        "the card swallows the gesture, as it swallows a click"
    );
    assert_eq!(panel.strip_drag, None);
}

/// The tooltip a player sees after their hand crosses the cell and settles on `at`.
///
/// The crossing is the test: egui allows one tooltip per layer, and only a widget that is a *descendant* of the holder may take
/// it over. The cell's own widget covers its `M` and its caret, so a cell tip opened anywhere on the cell blocks both — the same
/// defect the mixer's strips had. A test that hovered `at` from outside the cell would open the key's tip first and pass.
fn tip_after_crossing(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    across: Pos2,
    at: Pos2,
) -> String {
    let _ = hover(ctx, panel, shared, screen(), across);
    hover(ctx, panel, shared, screen(), at)
        .into_iter()
        .rfind(|text| text.contains('\n'))
        .unwrap_or_default()
}

#[test]
fn a_cells_keys_explain_themselves_after_the_pointer_crossed_the_cell() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    let cells = strip_cells(layout(screen()).strip);
    let across = name_rect(cells[0]).center();

    let mute = tip_after_crossing(
        &ctx,
        &mut panel,
        &shared,
        across,
        mute_rect(cells[0]).center(),
    );
    assert!(
        mute.starts_with("MUTE"),
        "the M key says what it does, not what the cell does: {mute:?}"
    );

    let solo = tip_after_crossing(
        &ctx,
        &mut panel,
        &shared,
        across,
        solo_rect(cells[0]).center(),
    );
    assert!(
        solo.starts_with("SOLO"),
        "the S key says what it does: {solo:?}"
    );

    let key_lock = tip_after_crossing(
        &ctx,
        &mut panel,
        &shared,
        across,
        key_lock_rect(cells[0]).center(),
    );
    assert!(
        key_lock.starts_with("KEY LOCK"),
        "the keyboard lock key says what it does: {key_lock:?}"
    );

    let auto_lock = tip_after_crossing(
        &ctx,
        &mut panel,
        &shared,
        across,
        auto_lock_rect(cells[0]).center(),
    );
    assert!(
        auto_lock.starts_with("AUTO LOCK"),
        "the automation lock key says what it does: {auto_lock:?}"
    );

    // The caret belongs to the cell on the panel: the first cell is the selected one, so it is the one that has one.
    let caret = tip_after_crossing(
        &ctx,
        &mut panel,
        &shared,
        across,
        caret_rect(cells[0]).center(),
    );
    assert!(
        caret.starts_with("DEVICE CARD"),
        "the caret says where it leads: {caret:?}"
    );
}

#[test]
fn a_cells_name_explains_the_cell() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = panel_of(&[("FIRST", false), ("SECOND", false)]);
    let cells = strip_cells(layout(screen()).strip);
    let tip = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        name_rect(cells[0]).center(),
    )
    .into_iter()
    .rfind(|text| text.contains('\n'))
    .unwrap_or_default();
    assert!(
        tip.starts_with("DEVICE"),
        "a cell's name says what a cell is: {tip:?}"
    );
}

/// A drum device's cell-name hover carries the kit it plays; an acid device's does not, and a drum device whose kit
/// `main` has not named yet adds no line rather than an empty one.
#[test]
fn a_drum_cells_name_shows_its_kit_and_an_acid_cells_does_not() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = panel_of(&[("DRUMS 1", false), ("ACID 2", false)]);
    panel.strip.cells[0].kind = acid_app::device::DeviceKind::Drums;
    panel.kit_names.insert(1, "808".to_string());
    panel.kit_names.insert(2, "808".to_string());
    let cells = strip_cells(layout(screen()).strip);

    let drum_tip = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        name_rect(cells[0]).center(),
    )
    .into_iter()
    .rfind(|text| text.contains('\n'))
    .unwrap_or_default();
    assert!(
        drum_tip.contains("Kit: 808"),
        "a drum cell's name tells the kit it plays: {drum_tip:?}"
    );

    let acid_tip = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        name_rect(cells[1]).center(),
    )
    .into_iter()
    .rfind(|text| text.contains('\n'))
    .unwrap_or_default();
    assert!(
        acid_tip.starts_with("DEVICE") && !acid_tip.contains("Kit:"),
        "an acid device has no kit line: {acid_tip:?}"
    );

    panel.kit_names.remove(&1);
    let unnamed_tip = hover(
        &ctx,
        &mut panel,
        &shared,
        screen(),
        name_rect(cells[0]).center(),
    )
    .into_iter()
    .rfind(|text| text.contains('\n'))
    .unwrap_or_default();
    assert!(
        unnamed_tip.starts_with("DEVICE") && !unnamed_tip.contains("Kit:"),
        "a drum device with no known kit name adds no line: {unnamed_tip:?}"
    );
}

/// The third kind is reachable from the strip: the `+` key's picker offers a row for the sampler, and that row asks the rack
/// for one. The row's position is the catalogue's, never a literal — a kind added or moved must not need a test edited.
#[test]
fn the_picker_offers_the_sampler_and_its_row_asks_for_one() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false)]);
    panel.strip.selected = 0;
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = acid_app::ui::device_card::picker_rect(layout(screen()).panel, s);
    let rows = acid_app::ui::device_card::picker_rows(area, s);
    let row = acid_app::device::DeviceKind::ALL
        .iter()
        .position(|kind| matches!(kind, acid_app::device::DeviceKind::Sampler))
        .expect("the picker offers a sampler");
    click(&ctx, &mut panel, &state, rows.kinds[row].center());
    assert_eq!(
        panel.device_request,
        Some(Request::Add(acid_app::device::DeviceKind::Sampler)),
        "the sampler's row asks the rack for a sampler"
    );
}

#[test]
fn the_picker_offers_ten_kinds_and_the_poly_sampler_row_asks_for_one() {
    let state = SharedState::new();
    let mut panel = panel_of(&[("ACID 1", false)]);
    panel.strip.selected = 0;
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = acid_app::ui::device_card::picker_rect(layout(screen()).panel, s);
    let rows = acid_app::ui::device_card::picker_rows(area, s);
    assert_eq!(rows.kinds.len(), 11, "the picker offers eleven kinds");
    assert_eq!(
        acid_app::device::DeviceKind::ALL.len(),
        11,
        "one row per kind, derived from the catalogue"
    );
    let row = acid_app::device::DeviceKind::ALL
        .iter()
        .position(|kind| matches!(kind, acid_app::device::DeviceKind::PolySampler))
        .expect("the picker offers a poly sampler");
    click(&ctx, &mut panel, &state, rows.kinds[row].center());
    assert_eq!(
        panel.device_request,
        Some(Request::Add(acid_app::device::DeviceKind::PolySampler)),
        "the poly sampler's row asks the rack for one"
    );
}

#[test]
fn a_new_poly_sampler_is_named_and_its_roll_opens_on_the_starter_phrase() {
    use acid_app::device::{Device, DeviceKind};

    let device = Device::new(DeviceKind::PolySampler, 3);
    assert_eq!(device.name, "POLYSAMPLER 3");
    assert_eq!(device.kind(), DeviceKind::PolySampler);
    let pattern = device.bank.current_pattern();
    let sounding = pattern
        .iter()
        .filter(|step| step.on && step.audible())
        .count();
    assert!(sounding > 0, "the starter phrase has notes");
    assert_eq!(
        pattern.notes().count(),
        sounding,
        "the roll opens on the starter phrase converted to notes"
    );
}

#[test]
fn a_new_chopper_opens_on_every_slice_in_order() {
    use acid_app::device::{Device, DeviceKind};

    let device = Device::new(DeviceKind::Chopper, 3);
    assert_eq!(device.name, "CHOPPER 3");
    assert_eq!(device.kind(), DeviceKind::Chopper);
    assert_eq!(
        *device.bank.current_pattern(),
        acid_core::chopper::play_in_order(acid_core::pattern::Grid::Sixteenth),
        "a new chopper opens on the whole break playing in order"
    );
}

#[test]
fn a_poly_sampler_is_renamed_duplicated_coloured_routed_and_removed() {
    use acid_app::device::{DeviceKind, Rack, Scheme};
    use acid_app::midi::route::{Channel, InputFilter, Ports, Role};
    use acid_app::persist::SavedState;

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::PolySampler).expect("room");
    assert_eq!(rack.devices()[index].name, "POLYSAMPLER 2");
    assert_eq!(rack.rename(index, "PADS"), "PADS");
    rack.set_scheme(index, Scheme::AmbientMoss);
    assert_eq!(rack.devices()[index].scheme, Scheme::AmbientMoss);
    rack.set_inputs(
        index,
        InputFilter {
            ports: Ports::Named(vec!["Keystation".into()]),
            channel: Channel::One(2),
            role: Role::PlayAndControl,
        },
    );
    let inputs = rack.inputs(index).expect("the poly sampler's route");
    assert_eq!(inputs.channel, Channel::One(2));
    assert_eq!(inputs.role, Role::PlayAndControl);

    let copy = rack.duplicate(index).expect("room for a copy");
    assert_eq!(rack.devices()[copy].kind(), DeviceKind::PolySampler);
    assert_eq!(rack.devices()[copy].name, "PADS (2)");
    assert_eq!(rack.devices()[copy].scheme, Scheme::AmbientMoss);

    rack.remove(copy).expect("the copy may go");
    assert_eq!(rack.devices().len(), 2);
}

/// The Junior kind's predicates and its seeded init voice. A new Junior device is audible at once on `JUNIOR INIT`, reads
/// notes like the other roll faces, and has neither a kit nor a sample patch nor the two rack LFOs.
#[test]
fn a_junior_device_is_a_poly_roll_face_on_its_init_voice() {
    use acid_app::device::{Device, DeviceKind};

    assert_eq!(DeviceKind::Junior.name(), "JUNIOR");
    assert!(DeviceKind::Junior.has_roll());
    assert!(DeviceKind::Junior.accepts_midi_fx());
    assert!(!DeviceKind::Junior.has_lfos());
    assert!(!DeviceKind::Junior.has_patch());
    assert!(!DeviceKind::Junior.has_kit());

    let device = Device::new(DeviceKind::Junior, 3);
    assert_eq!(device.name, "JUNIOR 3");
    assert_eq!(device.kind(), DeviceKind::Junior);
    assert_eq!(
        device.state.junior_patch().expect("seeded").name,
        "JUNIOR INIT"
    );
    assert_eq!(
        device.state.junior_voice().map(|voice| voice.name),
        Some("JUNIOR INIT".to_string())
    );
    assert!(
        device.state.pattern().notes().next().is_some(),
        "Junior opens on roll notes"
    );
}

/// The TEXZY kind's predicates and its seeded init voice. A new TEXZY device is audible at once on `TEXZY INIT`, reads
/// notes like the other roll faces, carries the FM output stage's two rack LFOs, and has neither a kit nor a sample patch.
#[test]
fn a_texzy_device_is_a_poly_roll_face_on_its_init_voice() {
    use acid_app::device::{Device, DeviceKind};

    assert_eq!(DeviceKind::Texzy.name(), "TEXZY");
    assert!(DeviceKind::Texzy.has_roll());
    assert!(DeviceKind::Texzy.accepts_midi_fx());
    assert!(DeviceKind::Texzy.has_lfos());
    assert!(!DeviceKind::Texzy.has_patch());
    assert!(!DeviceKind::Texzy.has_kit());
    assert!(DeviceKind::Texzy.enabled(0));
    assert!(!DeviceKind::Texzy.enabled(acid_app::device::MAX_DEVICES));

    let device = Device::new(DeviceKind::Texzy, 3);
    assert_eq!(device.name, "TEXZY 3");
    assert_eq!(device.kind(), DeviceKind::Texzy);
    assert_eq!(
        device.state.texzy_patch().expect("seeded").name,
        "TEXZY INIT"
    );
    assert_eq!(
        device.state.texzy_voice().map(|voice| voice.name),
        Some("TEXZY INIT".to_string())
    );
    assert!(
        device.state.pattern().notes().next().is_some(),
        "TEXZY opens on roll notes"
    );
}

/// The RE-PLAYER is the eighth kind: last in picker order, with its own capabilities and a silent default machine.
#[test]
fn the_eighth_device_kind_is_the_re_player() {
    use acid_app::device::{Device, DeviceKind, Rack};
    use acid_app::persist::SavedState;

    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(
        DeviceKind::ALL[DeviceKind::ALL.len() - 4],
        DeviceKind::RePlayer,
        "RE-PLAYER sits before the CHOPPER, CEAZY and CORGY, in picker order"
    );
    assert_eq!(DeviceKind::RePlayer.name(), "RE-PLAYER");
    assert_eq!(
        DeviceKind::from_name("RE-PLAYER"),
        Some(DeviceKind::RePlayer)
    );
    assert!(!DeviceKind::RePlayer.has_kit());
    assert!(!DeviceKind::RePlayer.has_patch());
    assert!(DeviceKind::RePlayer.has_roll());
    assert!(DeviceKind::RePlayer.has_lfos());
    assert!(DeviceKind::RePlayer.accepts_midi_fx());
    assert!(DeviceKind::RePlayer.has_sample());
    for kind in DeviceKind::ALL {
        match kind {
            DeviceKind::RePlayer | DeviceKind::Chopper => assert!(kind.has_sample()),
            DeviceKind::Acid
            | DeviceKind::Drums
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => {
                assert!(!kind.has_sample(), "{kind:?} has no stored sample reload");
            }
        }
    }
    assert!(DeviceKind::RePlayer.enabled(0));
    assert!(!DeviceKind::RePlayer.enabled(acid_app::device::MAX_DEVICES));

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    assert_eq!(rack.devices()[index].name, "RE-PLAYER 2");
    assert_eq!(rack.devices()[index].kind(), DeviceKind::RePlayer);
    assert!(
        rack.devices()[index].state.replayer_sound().is_none(),
        "a new RE-PLAYER has no factory sample"
    );

    let device = Device::new(DeviceKind::RePlayer, 3);
    assert_eq!(device.name, "RE-PLAYER 3");
    assert_eq!(device.kind(), DeviceKind::RePlayer);
}

/// The CHOPPER is the ninth kind: with a roll, two LFOs and a sample reload, and no kit, patch or MIDI-effect
/// transforms.
#[test]
fn the_ninth_device_kind_is_the_chopper() {
    use acid_app::device::{Device, DeviceKind, Rack};
    use acid_app::persist::SavedState;

    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(
        DeviceKind::ALL[DeviceKind::ALL.len() - 3],
        DeviceKind::Chopper,
        "CHOPPER sits before CEAZY and CORGY in picker order"
    );
    assert_eq!(DeviceKind::Chopper.name(), "CHOPPER");
    assert_eq!(DeviceKind::from_name("CHOPPER"), Some(DeviceKind::Chopper));
    assert!(!DeviceKind::Chopper.has_kit());
    assert!(!DeviceKind::Chopper.has_patch());
    assert_eq!(DeviceKind::Chopper.patch_folder(), None);
    assert!(DeviceKind::Chopper.has_roll());
    assert!(DeviceKind::Chopper.has_lfos());
    assert!(!DeviceKind::Chopper.accepts_midi_fx());
    assert!(DeviceKind::Chopper.has_sample());
    assert!(DeviceKind::Chopper.enabled(0));
    assert!(!DeviceKind::Chopper.enabled(acid_app::device::MAX_DEVICES));

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    assert_eq!(rack.devices()[index].name, "CHOPPER 2");
    assert_eq!(rack.devices()[index].kind(), DeviceKind::Chopper);

    let device = Device::new(DeviceKind::Chopper, 3);
    assert_eq!(device.name, "CHOPPER 3");
    assert_eq!(device.kind(), DeviceKind::Chopper);
}

/// The CEAZY is the tenth kind: sits before CORGY in picker order, a chord-roll face seeded on `CEAZY INIT` with the
/// shared `ADSR` box equal to its DCA seed, no rack LFOs, no kit/patch/sample, and MIDI-effect transforms accepted.
#[test]
fn the_tenth_device_kind_is_the_ceazy() {
    use acid_app::device::{Device, DeviceKind, Rack};
    use acid_app::persist::SavedState;

    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(
        DeviceKind::ALL[DeviceKind::ALL.len() - 2],
        DeviceKind::Ceazy,
        "CEAZY sits just before CORGY in picker order"
    );
    assert_eq!(DeviceKind::Ceazy.name(), "CEAZY");
    assert_eq!(DeviceKind::from_name("CEAZY"), Some(DeviceKind::Ceazy));
    assert!(!DeviceKind::Ceazy.has_kit());
    assert!(!DeviceKind::Ceazy.has_patch());
    assert!(!DeviceKind::Ceazy.has_sample());
    assert_eq!(DeviceKind::Ceazy.patch_folder(), None);
    assert!(DeviceKind::Ceazy.has_roll());
    assert_eq!(
        DeviceKind::Ceazy.pattern_language(),
        acid_app::device::PatternLanguage::Notes
    );
    assert!(!DeviceKind::Ceazy.has_lfos());
    assert!(DeviceKind::Ceazy.accepts_midi_fx());
    assert!(DeviceKind::Ceazy.enabled(0));
    assert!(!DeviceKind::Ceazy.enabled(acid_app::device::MAX_DEVICES));

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Ceazy).expect("room for CEAZY");
    assert_eq!(rack.devices()[index].name, "CEAZY 2");
    assert_eq!(rack.devices()[index].kind(), DeviceKind::Ceazy);

    let device = Device::new(DeviceKind::Ceazy, 3);
    assert_eq!(device.name, "CEAZY 3");
    assert_eq!(device.kind(), DeviceKind::Ceazy);
    assert_eq!(
        device.state.ceazy_patch().expect("seeded").name,
        "CEAZY INIT"
    );
    assert_eq!(
        device.state.ceazy_voice().map(|voice| voice.name),
        Some("CEAZY INIT".to_string())
    );
    assert_eq!(
        device.state.amp_env(),
        acid_app::ceazy_patches::takka_first().amp_env(),
        "a fresh CEAZY seeds the shared ADSR box from CEAZY INIT"
    );
    assert!(
        device.state.pattern().notes().next().is_some(),
        "CEAZY opens on roll notes"
    );
}

/// The CORGY is the eleventh kind: last in picker order, a chord-roll face seeded on `CORGY INIT` with the shared
/// `ADSR` box equal to its OSC1 VDA seed, no rack LFOs, no kit/patch/sample, and MIDI-effect transforms accepted.
#[test]
fn the_eleventh_device_kind_is_the_corgy() {
    use acid_app::device::{Device, DeviceKind, Rack};
    use acid_app::persist::SavedState;

    assert_eq!(DeviceKind::ALL.len(), 11, "eleven kinds in the picker");
    assert_eq!(
        DeviceKind::ALL.last(),
        Some(&DeviceKind::Corgy),
        "CORGY is last in picker order"
    );
    assert_eq!(DeviceKind::Corgy.name(), "CORGY");
    assert_eq!(DeviceKind::from_name("CORGY"), Some(DeviceKind::Corgy));
    assert!(!DeviceKind::Corgy.has_kit());
    assert!(!DeviceKind::Corgy.has_patch());
    assert!(!DeviceKind::Corgy.has_sample());
    assert_eq!(DeviceKind::Corgy.patch_folder(), None);
    assert!(DeviceKind::Corgy.has_roll());
    assert_eq!(
        DeviceKind::Corgy.pattern_language(),
        acid_app::device::PatternLanguage::Notes
    );
    assert!(!DeviceKind::Corgy.has_lfos());
    assert!(DeviceKind::Corgy.accepts_midi_fx());
    assert!(DeviceKind::Corgy.enabled(0));
    assert!(!DeviceKind::Corgy.enabled(acid_app::device::MAX_DEVICES));

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Corgy).expect("room for CORGY");
    assert_eq!(rack.devices()[index].name, "CORGY 2");
    assert_eq!(rack.devices()[index].kind(), DeviceKind::Corgy);
    assert_eq!(
        rack.devices()[index]
            .state
            .corgy_patch()
            .expect("seeded")
            .name,
        "CORGY INIT"
    );
    assert_eq!(
        rack.devices()[index]
            .state
            .corgy_voice()
            .map(|voice| voice.name),
        Some("CORGY INIT".to_string())
    );
    assert!(
        rack.devices()[index]
            .state
            .pattern()
            .notes()
            .next()
            .is_some(),
        "CORGY opens on roll notes"
    );
    assert_eq!(
        rack.devices()[index].state.amp_env(),
        acid_app::corgy_patches::takka_first().amp_env(),
        "a fresh CORGY seeds its shared ADSR box from CORGY INIT"
    );
    assert!(rack.devices()[index].state.corgy_bank().is_none());

    let device = Device::new(DeviceKind::Corgy, 3);
    assert_eq!(device.name, "CORGY 3");
    assert_eq!(device.kind(), DeviceKind::Corgy);
}
