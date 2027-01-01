//! The device card: F3 and the caret open it, Escape and CLOSE close it, and every row is a request.

use acid_app::device::Request;
use acid_app::state::SharedState;
use acid_app::ui::layout::{layout, strip_cells};

mod common;
use acid_app::ui::strip::{StripCell, caret_rect};
use acid_app::ui::tips;
use acid_app::ui::{PanelState, device_card, dispatch};
use eframe::egui::{Context, Event, FullOutput, Key, Modifiers, Pos2, Rect, vec2};

use common::*;
// This file's window is the design size: the card is drawn at it.
use common::design_screen as screen;

/// One frame at this file's window, answering everything it painted: the card's colours are read back off the paint.
fn run(
    ctx: &Context,
    panel: &mut PanelState,
    shared: &SharedState,
    events: Vec<Event>,
) -> FullOutput {
    run_frame(ctx, screen(), panel, shared, events)
}

/// The fill of the smallest shape drawn that covers `bounds` — how a surface's colour is read back off the paint.
///
/// Smallest rather than first, because a card is laid over a scrim that covers the whole panel: asking for "the fill under
/// the card's own keys" has one answer, and it is the card.
fn fill_around(output: &FullOutput, bounds: Rect) -> Option<eframe::egui::Color32> {
    use eframe::egui::Shape;

    fn walk(shape: &Shape, bounds: Rect, best: &mut Option<(f32, eframe::egui::Color32)>) {
        match shape {
            Shape::Rect(rect)
                if rect.fill != eframe::egui::Color32::TRANSPARENT
                    && rect.rect.contains_rect(bounds) =>
            {
                let area = rect.rect.width() * rect.rect.height();
                if best.is_none_or(|(smallest, _)| area < smallest) {
                    *best = Some((area, rect.fill));
                }
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, bounds, best)),
            _ => {}
        }
    }

    let mut best = None;
    for clipped in &output.shapes {
        walk(&clipped.shape, bounds, &mut best);
    }
    best.map(|(_, fill)| fill)
}

/// Three frames, as `tests/devices_live.rs` does it: move, press, release. A click is never one frame in egui.
fn click(ctx: &Context, panel: &mut PanelState, shared: &SharedState, at: Pos2) {
    click_in(ctx, screen(), panel, shared, at, Modifiers::default());
}

fn two_device_panel() -> PanelState {
    let mut panel = PanelState::default();
    panel.strip.cells = vec![
        StripCell {
            name: "ACID 1".into(),
            kind: acid_app::device::DeviceKind::Acid,
            number: 1,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
        StripCell {
            name: "BASS".into(),
            kind: acid_app::device::DeviceKind::Acid,
            number: 2,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        },
    ];
    panel
}

#[test]
fn f3_opens_the_selected_devices_card_and_escape_closes_it() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 1;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let mut bank = acid_core::bank::PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: eframe::egui::Key::F3,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &state,
        &mut bank,
    );
    assert_eq!(
        panel.device_card.open,
        Some(1),
        "F3 opens the card of the device on the panel"
    );

    dispatch::escape(&mut panel, &state);
    assert_eq!(panel.device_card.open, None);
}

/// The caret is the other way in, and it is the one a hand finds first. It asks for the card of the cell it is drawn on,
/// which is the *selected* device — a cell click would ask to select, and the device is already on the panel.
#[test]
fn the_caret_on_the_selected_cell_asks_for_that_devices_card() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 0;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let cells = strip_cells(layout(screen()).strip);
    click(&ctx, &mut panel, &state, caret_rect(cells[0]).center());
    assert_eq!(panel.device_request, Some(Request::Open(0)));

    // The unselected cell draws no caret, so the pixels where one would be are the cell's own.
    panel.device_request = None;
    click(&ctx, &mut panel, &state, caret_rect(cells[1]).center());
    assert_eq!(panel.device_request, Some(Request::Select(1)));
}

/// One card at a time: opening the device card puts the settings card away, and Escape closes the device card first
/// because it is the one painted over everything.
#[test]
fn the_device_card_is_the_only_card_and_escape_takes_the_top_one() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.settings_open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let mut bank = acid_core::bank::PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::F3,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &state,
        &mut bank,
    );
    assert_eq!(panel.device_card.open, Some(0));
    assert!(!panel.settings_open, "the settings card went away");

    assert!(dispatch::escape(&mut panel, &state));
    assert_eq!(panel.device_card.open, None);
    assert!(
        !panel.settings_open,
        "and Escape closed the card it opened, not one under it"
    );
}

/// CLOSE is the card's own lifetime, and it is the one key on the card that answers in this commit: it asks `main` to put
/// the card away, which also drops the mirror the card was showing.
#[test]
fn the_close_key_asks_main_to_put_the_card_away() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 1;
    panel.device_card.open = Some(1);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    );
    click(&ctx, &mut panel, &state, rows.close.center());
    assert_eq!(panel.device_request, Some(Request::Close));
}

/// The card is painted over the panel, so a click meant for it never reaches the face underneath: the shade is a shield,
/// and the only thing a click outside the card can say is "put it away".
#[test]
fn a_click_outside_the_card_closes_it_rather_than_pressing_the_panel() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    // A step key, well outside the card, would select step 3 if the panel underneath were still listening.
    let steps = acid_app::ui::layout::step_cells(
        layout(screen()).steps,
        acid_core::pattern::Grid::Sixteenth.steps_per_bar(),
    );
    click(&ctx, &mut panel, &state, steps[3].center());
    assert_eq!(panel.device_request, Some(Request::Close));
    assert_eq!(panel.selected, 0, "the step under the shade was not edited");
}

/// The name row is a text field: the hand types, Enter asks the rack, and the card shows whatever the store answered — which
/// is why the answer is written back into the field rather than left as the typed string (`BASS` typed twice is `BASS (2)`).
#[test]
fn typing_a_name_and_confirming_asks_the_rack_to_rename_the_device() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 1;
    panel.device_card.open = Some(1);
    panel.device_card.name = "BASS".into();
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    );
    // Clicking the field, moving the caret to the end, typing, and pressing Enter: the card asks for the name it now holds.
    // The End key is the panel's business only through the field, which is why a text edit behind a card has to be modal.
    click(&ctx, &mut panel, &state, rows.name.center());
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::Key {
            key: Key::End,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    run(&ctx, &mut panel, &state, vec![Event::Text(" 2".into())]);
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    assert_eq!(
        panel.device_request,
        Some(Request::Rename(1, "BASS 2".into()))
    );
}

/// Confirming is Enter, and only Enter: a click that puts the card away is a dismissal, not a rename. The typed string stays
/// in the field while the card is open, so a hand that clicks the card's own face has lost nothing.
#[test]
fn a_click_away_from_the_field_does_not_rename_anything() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    panel.device_card.name = "BASS".into();
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    );
    click(&ctx, &mut panel, &state, rows.name.center());
    run(
        &ctx,
        &mut panel,
        &state,
        vec![Event::Key {
            key: Key::End,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    run(&ctx, &mut panel, &state, vec![Event::Text(" 2".into())]);
    panel.device_request = None;

    // Clicking another row takes the focus away — and that row answers for itself, which is the point: the focus loss
    // itself asks for nothing, so the rename has not happened and the field still holds what was typed.
    click(&ctx, &mut panel, &state, rows.role.center());
    assert!(
        !matches!(panel.device_request, Some(Request::Rename(..))),
        "a focus loss is not a rename: {:?}",
        panel.device_request
    );
    assert_eq!(
        panel.device_card.name, "BASS 2",
        "and the typed name remains"
    );
}

/// A card is dismissed by CLOSE, Escape or a click outside it, never by a click on one of its own rows: a row answers for
/// itself, and a player aiming at TYPE must not lose the card instead.
#[test]
fn a_click_on_one_of_the_cards_own_rows_answers_and_leaves_it_standing() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    );
    for at in [rows.kind.center(), rows.role.center(), rows.name.center()] {
        panel.device_request = None;
        click(&ctx, &mut panel, &state, at);
        assert_ne!(
            panel.device_request,
            Some(Request::Close),
            "a click on a row is the row's, not a dismissal: {at:?}"
        );
        assert_eq!(
            panel.device_card.open,
            Some(0),
            "and the card is still up: {at:?}"
        );
    }
}

/// One card at a time, both ways round: the device card puts the others away, and F2 or F1 puts the device card away.
/// A one-way rule is a state two keystrokes away — two shades over one face and a live card hidden under another.
#[test]
fn opening_another_card_puts_the_device_card_away() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let mut bank = acid_core::bank::PatternBank::new_empty();
    let mut press = |key: Key, panel: &mut PanelState| {
        dispatch::handle(
            dispatch::KeyPress {
                key,
                shift: false,
                ctrl: false,
            },
            panel,
            &state,
            &mut bank,
        );
    };

    press(Key::F3, &mut panel);
    assert_eq!(panel.device_card.open, Some(0));
    press(Key::F2, &mut panel);
    assert!(panel.settings_open);
    assert_eq!(panel.device_card.open, None, "F2 put the card away");

    press(Key::F1, &mut panel);
    assert!(panel.help_visible);
    assert_eq!(panel.device_card.open, None);
}

/// The card covers the panel, so it is modal for the keyboard too: Enter confirms the name field, and Enter is also the step
/// editor's key. Without the refusal a rename would toggle a step the player cannot see, and mark the session unsaved for it.
#[test]
fn enter_on_an_open_card_does_not_edit_the_step_behind_it() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let before = *state.pattern();
    let mut bank = acid_core::bank::PatternBank::new_empty();

    // The step editor's own keys, and the plain arrows: the selected step and the selection behind the card do not move.
    for (key, shift) in [
        (Key::Enter, false),
        (Key::ArrowRight, false),
        (Key::ArrowUp, false),
    ] {
        assert_eq!(
            dispatch::handle(
                dispatch::KeyPress {
                    key,
                    shift,
                    ctrl: false
                },
                &mut panel,
                &state,
                &mut bank
            ),
            dispatch::Handled::Refused,
            "{key:?} with shift {shift}"
        );
    }
    assert_eq!(
        *state.pattern(),
        before,
        "nothing behind the card was edited"
    );
    assert_eq!(panel.selected, 0, "and the selection did not move");
    assert!(!panel.dirty);

    // The rack is not behind the card: a shifted arrow nudges the tempo exactly as `space` stops the transport.
    assert_eq!(
        dispatch::handle(
            dispatch::KeyPress {
                key: Key::ArrowUp,
                shift: true,
                ctrl: false
            },
            &mut panel,
            &state,
            &mut bank
        ),
        dispatch::Handled::Shortcut(acid_app::ui::shortcuts::Shortcut::TempoUp),
        "shift+up is the tempo, and a card leaves the rack working"
    );

    // The shortcuts that stop the transport and close the card still reach them: refusing every key would trap a player
    // behind a card that the keyboard cannot dismiss.
    assert_eq!(
        dispatch::handle(
            dispatch::KeyPress {
                key: Key::Space,
                shift: false,
                ctrl: false
            },
            &mut panel,
            &state,
            &mut bank
        ),
        dispatch::Handled::Shortcut(acid_app::ui::shortcuts::Shortcut::PlayStop)
    );
}

/// A focused field owns the keyboard. A real keyboard sends the key *and* the text, so typing a capital into the name field
/// used to write a step (shift held), play a note, and mark the session unsaved — and with STEP mode on, Backspace emptied
/// the selected step instead of deleting a letter. The panel's key readers ask egui whether something is being typed into.
#[test]
fn typing_into_the_name_field_writes_no_step_and_stops_no_transport() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    // The worst case: every pitch key writes a step, and Backspace empties one.
    panel.step_mode = true;
    panel.dirty = false;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    );
    click(&ctx, &mut panel, &state, rows.name.center());
    let before = *state.pattern();
    panel.dirty = false;

    let key = |key: Key, shift: bool| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Modifiers::default()
        },
    };
    run(
        &ctx,
        &mut panel,
        &state,
        vec![key(Key::A, true), Event::Text("A".into())],
    );
    assert_eq!(*state.pattern(), before, "a letter is not a step");
    assert!(!panel.dirty, "and typing a name is not an unsaved edit");
    assert_eq!(panel.selected, 0, "and the border did not walk");
    assert!(
        panel.device_card.name.ends_with('A'),
        "the field took the letter: {:?}",
        panel.device_card.name
    );

    run(&ctx, &mut panel, &state, vec![key(Key::Backspace, false)]);
    assert_eq!(
        *state.pattern(),
        before,
        "backspace in a field deletes a letter, not a step"
    );
    assert_eq!(
        panel.transport_request, None,
        "and nothing here asked the rack to start or stop"
    );
}

fn open_card(panel: &mut PanelState, index: usize, ports: &[(&str, bool)]) {
    panel.device_card.open = Some(index);
    panel.device_card.ports = ports
        .iter()
        .map(|(name, heard)| ((*name).to_string(), *heard))
        .collect();
}

fn card_rows(panel: &PanelState) -> device_card::Rows {
    let s = acid_app::ui::layout::scale(screen());
    device_card::rows(
        device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind),
        s,
        &panel.device_card,
    )
}

/// Every row on the card is a request, and the port rows are a set: ticking one adds it to the ones the device already hears,
/// and the answer is in the machine's port order rather than the order they were ticked in.
#[test]
fn a_port_row_ticks_and_unticks_and_asks_for_the_new_set() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(
        &mut panel,
        1,
        &[("Launchkey MIDI", true), ("nanoKONTROL", false)],
    );
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.ports[1].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPorts(
            1,
            acid_app::midi::route::Ports::Named(vec![
                "Launchkey MIDI".into(),
                "nanoKONTROL".into()
            ])
        )),
        "ticking a port adds it to the set the device already hears"
    );

    // What `main`'s `route_from` writes back once the request lands: both ports ticked. The panel never applies a request
    // itself, so the mirror is what `main` would have made of it — and the next click must build on that, not on the click
    // before it.
    panel.device_card.ports[1].1 = true;
    panel.device_request = None;
    click(&ctx, &mut panel, &state, rows.ports[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPorts(
            1,
            acid_app::midi::route::Ports::Named(vec!["nanoKONTROL".into()])
        )),
        "unticking one leaves the other"
    );

    // Everything ticked, and one row clicked: the set is everything *but* that one, which is what "I do not want this one"
    // means when the device hears every port. This is the case `toggled`'s arithmetic exists for.
    open_card(
        &mut panel,
        1,
        &[("Launchkey MIDI", true), ("nanoKONTROL", true)],
    );
    panel.device_request = None;
    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.ports[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPorts(
            1,
            acid_app::midi::route::Ports::Named(vec!["nanoKONTROL".into()])
        )),
        "a row clicked from ALL PORTS leaves every other port"
    );
}

/// A device added by `+` arrives hearing nothing, and the first port it is given is exactly that one — never "all of them".
#[test]
fn a_device_that_hears_nothing_is_given_one_port_at_a_time() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(
        &mut panel,
        1,
        &[("Launchkey MIDI", false), ("nanoKONTROL", false)],
    );
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.ports[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPorts(
            1,
            acid_app::midi::route::Ports::Named(vec!["Launchkey MIDI".into()])
        )),
        "a new device hears one port because it was given one, not because it hears everything"
    );
}

/// `ALL PORTS` is the way back to the factory filter, so a player who has routed a device to one controller can undo it.
#[test]
fn the_all_ports_row_asks_for_every_port() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(&mut panel, 0, &[("Launchkey MIDI", false)]);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.all_ports.center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetPorts(0, acid_app::midi::route::Ports::All))
    );
}

/// The channel stepper walks the store's `0..=15`, and the card shows it as `1..=16`. Past `ANY` comes channel 1, and the
/// step past the last channel is `ANY` again, so leaving `ANY` is never a one-way door.
#[test]
fn the_channel_stepper_walks_from_any_channel_into_one_two_three() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    panel.device_card.channel = acid_app::midi::route::Channel::All;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.channel_up.center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetChannel(
            0,
            acid_app::midi::route::Channel::One(0)
        )),
        "past ANY comes channel 1, which the store calls 0"
    );

    // Up from the last channel is `ANY`, and down from channel 1 is `ANY` too: the stepper wraps through `ANY` rather than
    // around the sixteen channels, or a player who left `ANY` could never get back to it.
    use acid_app::midi::route::Channel;
    for (stored, up, down) in [
        (0u8, Some(Channel::One(1)), Some(Channel::All)),
        (7, Some(Channel::One(8)), Some(Channel::One(6))),
        (15, Some(Channel::All), Some(Channel::One(14))),
    ] {
        panel.device_card.channel = Channel::One(stored);
        panel.device_request = None;
        let rows = card_rows(&panel);
        click(&ctx, &mut panel, &state, rows.channel_up.center());
        assert_eq!(
            panel.device_request,
            up.map(|next| Request::SetChannel(0, next)),
            "up from channel {}",
            stored + 1
        );

        panel.device_request = None;
        click(&ctx, &mut panel, &state, rows.channel_down.center());
        assert_eq!(
            panel.device_request,
            down.map(|next| Request::SetChannel(0, next)),
            "down from channel {}",
            stored + 1
        );
    }
}

/// The role row switches between playing what the device hears and only answering controllers.
#[test]
fn the_role_row_switches_between_playing_and_controlling() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    panel.device_card.role = acid_app::midi::route::Role::PlayAndControl;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.role.center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetRole(
            0,
            acid_app::midi::route::Role::ControlOnly
        ))
    );

    panel.device_card.role = acid_app::midi::route::Role::ControlOnly;
    panel.device_request = None;
    click(&ctx, &mut panel, &state, rows.role.center());
    assert_eq!(
        panel.device_request,
        Some(Request::SetRole(
            0,
            acid_app::midi::route::Role::PlayAndControl
        )),
        "and back again"
    );
}

/// The card no longer has a MUTE key: mute lives on the strip cell and the mixer strip, so neither its key nor its
/// `MUTE OFF` / `MUTE ON` words are painted, muted or not.
#[test]
fn the_card_paints_no_mute_key_or_words() {
    let state = SharedState::new();
    let ctx = Context::default();
    for muted in [false, true] {
        let mut panel = two_device_panel();
        panel.strip.cells[0].muted = muted;
        panel.device_card.open = Some(0);
        let said = painted_text(&run(&ctx, &mut panel, &state, vec![])).join(" ");
        assert!(!said.contains("MUTE OFF"), "muted={muted}: {said}");
        assert!(!said.contains("MUTE ON"), "muted={muted}: {said}");
    }
}

/// Removing a device has no undo, so it takes two clicks the way CLEAR does: the first asks nothing of the rack, the second
/// asks for the removal.
#[test]
fn the_remove_key_asks_twice_before_it_asks_the_rack() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 1;
    panel.device_card.open = Some(1);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.remove.center());
    assert_eq!(panel.device_request, Some(Request::AskRemove(1)));
    assert!(
        panel.device_card.armed_remove.is_some(),
        "and the card says so"
    );

    panel.device_request = None;
    run(&ctx, &mut panel, &state, vec![]);
    click(&ctx, &mut panel, &state, rows.remove.center());
    assert_eq!(panel.device_request, Some(Request::ConfirmRemove(1)));
    assert_eq!(
        panel.device_card.armed_remove, None,
        "and the question is spent by its own answer"
    );
}

/// Any other key on the card answers a different question, so it puts the arming away: a hand that has moved on to the
/// channel stepper is not confirming a removal.
#[test]
fn any_other_key_on_the_card_disarms_the_removal() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.remove.center());
    assert!(panel.device_card.armed_remove.is_some());

    panel.device_request = None;
    click(&ctx, &mut panel, &state, rows.channel_up.center());
    assert_eq!(
        panel.device_card.armed_remove, None,
        "the arming is put away by the next key"
    );

    panel.device_request = None;
    click(&ctx, &mut panel, &state, rows.remove.center());
    assert_eq!(
        panel.device_request,
        Some(Request::AskRemove(0)),
        "so the next REMOVE asks again rather than removing"
    );
}

/// An arming is a question asked a moment ago, not a standing permission: one older than the two-click window is spent, so a
/// REMOVE clicked after a pause asks again.
#[test]
fn an_old_arming_is_spent_and_the_next_click_asks_again() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let stale = std::time::Instant::now().checked_sub(std::time::Duration::from_secs_f32(
        acid_app::ui::clear::ARM_SECONDS + 1.0,
    ));
    assert!(
        stale.is_some(),
        "the test needs an instant to look back from"
    );
    panel.device_card.armed_remove = stale;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.remove.center());
    assert_eq!(
        panel.device_request,
        Some(Request::AskRemove(0)),
        "a stale question is not an answer"
    );
}

/// The first click's only feedback is the key itself: `REMOVE` becomes `CONFIRM?`, in the accent colour, or a player cannot
/// tell a question from a key that did nothing.
#[test]
fn the_armed_remove_key_says_so() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    let before = painted_text(&run(&ctx, &mut panel, &state, vec![]));
    assert!(before.iter().any(|said| said == "REMOVE"), "{before:?}");
    assert!(!before.iter().any(|said| said == "CONFIRM?"), "{before:?}");

    let rows = card_rows(&panel);
    click(&ctx, &mut panel, &state, rows.remove.center());
    let armed = painted_text(&run(&ctx, &mut panel, &state, vec![]));
    assert!(armed.iter().any(|said| said == "CONFIRM?"), "{armed:?}");
}

/// The keyboard can still switch devices while the card is up, and a card about the device you just left is a card about
/// nothing: the switch puts it away.
#[test]
fn switching_device_from_the_keyboard_closes_the_card() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let mut bank = acid_core::bank::PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::Num2,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &state,
        &mut bank,
    );
    assert_eq!(panel.device_request, Some(Request::Select(1)));
    assert_eq!(
        panel.device_card.open, None,
        "the card went with the device"
    );
}

/// The picker offers every kind there is. It used to carry a footnote promising that names and extra devices would be saved
/// one day; the round that saves them took the sentence away, so what this asserts now is its absence — a card that still
/// apologised for the format would be describing a build that no longer exists.
#[test]
fn the_picker_offers_every_kind_and_no_longer_apologises() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    // The strip's cells are named without a kind's name, so the only place the word can come from is a picker row.
    for (index, cell) in panel.strip.cells.iter_mut().enumerate() {
        cell.name = format!("CELL {}", index + 1);
    }
    panel.device_picker.open = true;
    let ctx = Context::default();
    let output = run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = device_card::picker_rect(layout(screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    assert_eq!(
        rows.kinds.len(),
        acid_app::device::DeviceKind::ALL.len(),
        "one row per kind, derived from the catalogue"
    );

    let said = painted_text(&output).join(" ");
    for kind in acid_app::device::DeviceKind::ALL {
        assert!(
            said.contains(kind.name()),
            "every kind is named, including {}: {said}",
            kind.name()
        );
    }
    assert!(
        !said.contains("NOT SAVED"),
        "a song keeps every device and its name now, so the card must not claim otherwise: {said}"
    );
}

/// At the smallest window the panel draws, every kind's caption is painted inside its own picker row — the longest is
/// `POLYSAMPLER`.
#[test]
fn every_picker_caption_fits_its_row_at_the_smallest_window() {
    use acid_app::ui::theme;

    let window = Rect::from_min_size(
        Pos2::ZERO,
        vec2(theme::DESIGN_SIZE.x * 0.65, theme::DESIGN_SIZE.y * 0.65),
    );
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    panel.device_picker.open = true;
    let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);

    let s = acid_app::ui::layout::scale(window);
    let area = device_card::picker_rect(layout(window).panel, s);
    let rows = device_card::picker_rows(area, s);
    let texts = common::painted_text_rects(&output);
    for (index, kind) in acid_app::device::DeviceKind::ALL.iter().enumerate() {
        assert!(kind.name().is_ascii(), "{} is ASCII", kind.name());
        let rect = texts
            .iter()
            .find(|(_, text)| text == kind.name())
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("{} caption is painted", kind.name()));
        assert!(
            rows.kinds[index].contains_rect(rect),
            "{} caption escapes its row at 0.65x: {rect:?} outside {:?}",
            kind.name(),
            rows.kinds[index]
        );
    }
}

#[test]
fn a_picker_row_asks_for_that_kind() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = device_card::picker_rect(layout(screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    click(&ctx, &mut panel, &state, rows.kinds[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::Add(acid_app::device::DeviceKind::Acid))
    );
    assert!(
        !panel.device_picker.open,
        "and the picker closes on its answer"
    );
}

/// At the cap every row is greyed out — the same rule that greys the strip's `+` — but a click still asks, so the refusal is
/// `Rack::add`'s to say. A dead key would say nothing at all.
#[test]
fn at_the_cap_every_row_is_greyed_and_a_click_still_says_so() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.cells = (0..acid_app::device::MAX_DEVICES)
        .map(|index| StripCell {
            name: format!("ACID {}", index + 1),
            kind: acid_app::device::DeviceKind::Acid,
            number: index + 1,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        })
        .collect();
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = device_card::picker_rect(layout(screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    click(&ctx, &mut panel, &state, rows.kinds[0].center());
    assert_eq!(
        panel.device_request,
        Some(Request::Add(acid_app::device::DeviceKind::Acid)),
        "the key still answers, so the refusal is the rack's to say"
    );
}

/// The picker closes itself and says nothing to the rack: it has no mirror to drop, so it is the one card whose CLOSE is
/// panel state rather than a request.
#[test]
fn the_picker_close_key_puts_it_away() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let s = acid_app::ui::layout::scale(screen());
    let area = device_card::picker_rect(layout(screen()).panel, s);
    let rows = device_card::picker_rows(area, s);
    click(&ctx, &mut panel, &state, rows.close.center());
    assert!(!panel.device_picker.open);
    assert_eq!(panel.device_request, None);
}

/// One card at a time: the picker is a card, so Escape closes it first (it is painted last) and opening it puts the device
/// card away.
#[test]
fn the_picker_is_the_top_card_and_escape_takes_it() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    // Opening the picker is what puts the device card away, so the test opens it the way `main` does.
    panel.device_card.open = Some(0);
    panel.settings_open = true;
    panel.open_device_picker();
    assert_eq!(panel.device_card.open, None);
    assert!(!panel.settings_open);
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    assert!(dispatch::escape(&mut panel, &state));
    assert!(!panel.device_picker.open, "Escape closed the picker");
    assert_eq!(
        panel.device_card.open, None,
        "the card it replaced stayed closed"
    );
}

/// The rule the other cards already keep, both ways round: the picker puts the device card away, and F3 puts the picker away
/// — otherwise two cards stand at once and the picker paints over one that is live underneath.
#[test]
fn opening_a_card_puts_the_picker_away() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.open_device_picker();
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);

    let mut bank = acid_core::bank::PatternBank::new_empty();
    dispatch::handle(
        dispatch::KeyPress {
            key: Key::F3,
            shift: false,
            ctrl: false,
        },
        &mut panel,
        &state,
        &mut bank,
    );
    assert_eq!(panel.device_card.open, Some(0));
    assert!(!panel.device_picker.open, "F3 put the picker away");
}

/// The COLOUR key names the theme its device is on and, until the list lands, asks for the next one in the catalogue — so the
/// row both says where you are and moves you on.
#[test]
fn the_colour_key_names_the_theme_the_device_wears() {
    use acid_app::device::Scheme;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    panel.device_card.scheme = Scheme::Black;
    let ctx = Context::default();
    let said = painted_text(&run(&ctx, &mut panel, &state, vec![])).join(" ");
    assert!(said.contains("COLOUR"), "the row needs its caption: {said}");
    assert!(
        said.contains("BLACK"),
        "and shows the theme it is on: {said}"
    );

    // And the caption follows the device, not a fixed word.
    panel.device_request = None;
    panel.device_card.scheme = Scheme::AmbientMoss;
    let said = painted_text(&run(&ctx, &mut panel, &state, vec![])).join(" ");
    assert!(
        said.contains("AMBIENT MOSS"),
        "the key prints the theme the device is on: {said}"
    );
}

/// The conversation's decision, pinned: the face inverts but the cards do not. A card is an object laid over the
/// instrument rather than part of its face, so it stays black even when everything under it is amber.
#[test]
fn a_card_stays_black_over_a_themed_face() {
    use acid_app::device::Scheme;
    use acid_app::ui::theme;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.scheme = Scheme::AmbientMoss;
    panel.device_card.open = Some(0);
    let ctx = Context::default();
    let output = run(&ctx, &mut panel, &state, vec![]);

    assert_eq!(
        fill_around(&output, acid_app::ui::layout::layout(screen()).panel),
        Some(theme::palette(Scheme::AmbientMoss).panel),
        "the face behind the card is the theme's, or this proves nothing"
    );
    // The card's own surface: the smallest painted thing that covers its first row and its last key is the card itself, since
    // its keys are separate shapes and the scrim under it reaches to the panel's edges.
    let rows = card_rows(&panel);
    assert_eq!(
        fill_around(
            &output,
            Rect::from_two_pos(rows.name.center(), rows.close.center())
        ),
        Some(theme::BLACK.panel_raised),
        "and the card is the black furniture it has always been"
    );
}

// ---- the theme list ------------------------------------------------------------------------------------------------

/// The card's COLOUR key opens a list rather than cycling: twenty-two themes do not fit one key, and a cycling key is a
/// lottery with twenty-two tickets.
fn open_theme_list(panel: &mut PanelState, shared: &SharedState, ctx: &Context) {
    open_card(panel, 0, &[]);
    run(ctx, panel, shared, vec![]);
    let rect = card_rows(panel).scheme;
    click(ctx, panel, shared, rect.center());
    run(ctx, panel, shared, vec![]);
}

fn list_rows(panel: &PanelState) -> device_card::ThemeRows {
    let area = device_card::card_rect(screen(), 1.0, panel.device_card.kind);
    device_card::theme_rows(
        &device_card::rows(area, 1.0, &panel.device_card),
        screen(),
        1.0,
        panel.device_card.themes.top,
    )
}

#[test]
fn the_colour_key_opens_the_theme_list_and_asks_for_nothing() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    let rect = card_rows(&panel).scheme;
    click(&ctx, &mut panel, &state, rect.center());
    run(&ctx, &mut panel, &state, vec![]);

    assert!(
        panel.device_card.themes.open,
        "the COLOUR key opens the list"
    );
    assert_eq!(
        panel.device_request, None,
        "opening a list is not a choice, so it asks the rack for nothing"
    );
}

#[test]
fn the_list_offers_every_theme_and_a_pick_asks_for_that_theme() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    let rows = list_rows(&panel);
    assert!(
        rows.rows.len() >= 3 && rows.rows.len() < acid_app::device::Scheme::ALL.len(),
        "twenty-two rows do not fit the panel, so the list shows a window of them: {} shown",
        rows.rows.len()
    );

    // A row other than the device's own: the pick has to be able to differ from the state.
    let index = rows.top + rows.rows.len() - 1;
    let free = acid_app::device::Scheme::ALL[index];
    assert_ne!(free, panel.device_card.scheme);
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[rows.rows.len() - 1].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);

    assert_eq!(
        panel.device_request,
        Some(Request::SetScheme(0, free)),
        "a row asks for the theme it names, for the device the card is about"
    );
    assert!(
        !panel.device_card.themes.open,
        "a row answers the list's question, so the list goes"
    );
}

#[test]
fn the_list_stays_on_the_panel_and_never_covers_the_key_that_opened_it() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    let area = device_card::card_rect(screen(), 1.0, panel.device_card.kind);
    let card = device_card::rows(area, 1.0, &panel.device_card);
    let list = list_rows(&panel);
    assert!(
        screen().contains_rect(list.list),
        "the list is inside the panel: {:?} in {:?}",
        list.list,
        screen()
    );
    // A gap, not a touching edge: `intersects` did not pin the case where the two rects share an edge, so the rule is
    // written as what it is — two points of daylight between the list and the key.
    let gap = if list.list.bottom() <= card.scheme.top() {
        card.scheme.top() - list.list.bottom()
    } else {
        list.list.top() - card.scheme.bottom()
    };
    assert!(
        !list.list.intersects(card.scheme) && gap >= 2.0,
        "the list opens away from the key with a gap ({gap}), or the key would be buried under the row it shows"
    );
}

/// Both directions, because the card's own panel leaves room *below* the key and the app's does not: a test that only ever
/// sees one of them says nothing about the other, which is exactly how a mutation survived here once already.
#[test]
fn the_list_keeps_its_gap_whether_it_opens_up_or_down() {
    let mut panel = two_device_panel();
    panel.device_card.themes.top = 0;
    let area = device_card::card_rect(screen(), 1.0, panel.device_card.kind);
    let card = device_card::rows(area, 1.0, &panel.device_card);

    // A panel with its top far above the card: the list has room above and must take it, leaving the gap on that side.
    let tall = Rect::from_min_size(Pos2::new(0.0, -400.0), egui::vec2(980.0, 1070.0));
    let up = device_card::theme_rows(&card, tall, 1.0, 0);
    assert!(
        up.list.bottom() <= card.scheme.top(),
        "the list opens above the key"
    );
    assert!(
        card.scheme.top() - up.list.bottom() >= 2.0,
        "and leaves a gap under it: {} to {}",
        up.list.bottom(),
        card.scheme.top()
    );

    // The panel it is drawn in: the card sits low enough that the list opens downward instead.
    let down = device_card::theme_rows(&card, screen().shrink(40.0), 1.0, 0);
    if down.list.top() >= card.scheme.bottom() {
        assert!(
            down.list.top() - card.scheme.bottom() >= 2.0,
            "and the other way round"
        );
    }
}

#[test]
fn the_list_opens_with_the_theme_the_device_wears_in_view() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.scheme = acid_app::device::Scheme::RetroCassette;
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    let rows = list_rows(&panel);
    let current = acid_app::device::Scheme::RetroCassette.index();
    assert!(
        (rows.top..rows.top + rows.rows.len()).contains(&current),
        "the theme in use is in the window: {} not in {}..{}",
        current,
        rows.top,
        rows.top + rows.rows.len()
    );
}

#[test]
fn the_wheel_scrolls_the_list_and_stops_at_the_ends() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    let rows = list_rows(&panel);
    let inside = rows.rows[1].center();
    run(&ctx, &mut panel, &state, vec![Event::PointerMoved(inside)]);
    // One notch down is three rows: a wheel tick is a big step on a list this compact.
    let wheel = |dy: f32| Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::default(),
    };
    run(&ctx, &mut panel, &state, vec![wheel(-60.0)]);
    let after = panel.device_card.themes.top;
    assert!(after > 0, "the wheel moved the window: {after}");

    // Past the end it stops at the last window rather than running off it.
    for _ in 0..40 {
        run(&ctx, &mut panel, &state, vec![wheel(-120.0)]);
    }
    let count = acid_app::device::Scheme::ALL.len();
    assert_eq!(
        panel.device_card.themes.top,
        count - rows.rows.len(),
        "the last window ends on the last theme"
    );

    for _ in 0..40 {
        run(&ctx, &mut panel, &state, vec![wheel(120.0)]);
    }
    assert_eq!(
        panel.device_card.themes.top, 0,
        "and the first on the first"
    );
}

#[test]
fn escape_puts_the_list_away_before_the_card() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    assert!(
        dispatch::escape(&mut panel, &state),
        "Escape is used by the list"
    );
    assert!(!panel.device_card.themes.open, "the list goes first");
    assert_eq!(
        panel.device_card.open,
        Some(0),
        "the card it belongs to stays open"
    );
    assert!(
        dispatch::escape(&mut panel, &state),
        "the next Escape is the card's"
    );
    assert_eq!(panel.device_card.open, None);
}

#[test]
fn a_click_outside_the_list_puts_the_list_away_and_leaves_the_card() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_theme_list(&mut panel, &state, &ctx);

    click(&ctx, &mut panel, &state, Pos2::new(10.0, 10.0));
    run(&ctx, &mut panel, &state, vec![]);

    assert!(
        !panel.device_card.themes.open,
        "a click outside closes the list"
    );
    assert_eq!(
        panel.device_card.open,
        Some(0),
        "and is spent on the list, not on the card behind it"
    );
}

/// Hover a key of the card and read the words the frame painted. The card paints at the design size, so the screen it is told
/// about is this file's own — the shared helper takes it rather than assuming the card tests' 980 × 560.
fn hovered(panel: &mut PanelState, state: &SharedState, at: Pos2) -> Vec<String> {
    let ctx = Context::default();
    run(&ctx, panel, state, vec![]);
    common::hover(&ctx, panel, state, screen(), at)
}

#[test]
fn every_key_on_the_device_card_explains_itself() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(
        &mut panel,
        1,
        &[("Launchkey MIDI", true), ("nanoKONTROL", false)],
    );
    let rows = card_rows(&panel);

    for (at, sentence) in [
        (rows.kind.center(), tips::Control::DeviceKind.tip().what),
        (rows.role.center(), tips::Control::DeviceRole.tip().what),
        (
            rows.all_ports.center(),
            tips::Control::DevicePorts.tip().what,
        ),
        (
            rows.channel_down.center(),
            tips::Control::DeviceChannel.tip().what,
        ),
        (
            rows.channel_up.center(),
            tips::Control::DeviceChannel.tip().what,
        ),
        (rows.scheme.center(), tips::Control::DeviceColour.tip().what),
        (rows.remove.center(), tips::Control::DeviceRemove.tip().what),
        (
            rows.duplicate.center(),
            tips::Control::DeviceDuplicate.tip().what,
        ),
        (rows.close.center(), tips::Control::CardClose.tip().what),
    ] {
        let seen = hovered(&mut panel, &state, at);
        assert!(
            seen.iter().any(|text| text.contains(sentence)),
            "{sentence:?} was not painted at {at:?}: {seen:?}"
        );
    }
}

#[test]
fn every_port_row_answers_with_the_same_tip() {
    // One question — which ports does this machine listen on — asked at each place it can be asked.
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(
        &mut panel,
        1,
        &[("Launchkey MIDI", true), ("nanoKONTROL", false)],
    );
    let rows = card_rows(&panel);
    let sentence = tips::Control::DevicePorts.tip().what;

    for row in &rows.ports {
        let seen = hovered(&mut panel, &state, row.center());
        assert!(
            seen.iter().any(|text| text.contains(sentence)),
            "a port row says what ports are: {seen:?}"
        );
    }
}

#[test]
fn duplicate_names_the_device_it_would_copy() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(&mut panel, 1, &[]);
    let name = panel.device_card.name.clone();
    let rows = card_rows(&panel);

    let seen = hovered(&mut panel, &state, rows.duplicate.center());
    assert!(
        seen.iter()
            .any(|text| text.contains(tips::Control::DeviceDuplicate.tip().what)),
        "DUPLICATE says what a copy is: {seen:?}"
    );
    assert!(
        seen.iter()
            .any(|text| text.contains(&format!("Makes a second {name}, last in the rack."))),
        "and it names the machine it would copy: {seen:?}"
    );
}

#[test]
fn remove_names_the_device_it_would_take_out() {
    let state = SharedState::new();
    let mut panel = two_device_panel();
    open_card(&mut panel, 1, &[]);
    let name = panel.device_card.name.clone();
    let rows = card_rows(&panel);

    let seen = hovered(&mut panel, &state, rows.remove.center());
    assert!(
        seen.iter()
            .any(|text| text.contains(&format!("Takes {name} out of the rack."))),
        "REMOVE names the machine it would take out: {seen:?}"
    );
}

#[test]
fn a_picker_row_names_the_kind_it_adds() {
    // The picker's rows all do the same job, so one control carries the words and the resolved line names the kind. Its CLOSE
    // is the shared one.
    let state = SharedState::new();
    let mut panel = PanelState::default();
    panel.device_picker.open = true;
    let ctx = Context::default();
    run(&ctx, &mut panel, &state, vec![]);
    let s = acid_app::ui::layout::scale(screen());
    let rows = device_card::picker_rows(device_card::picker_rect(layout(screen()).panel, s), s);

    for (index, kind) in acid_app::device::DeviceKind::ALL.iter().enumerate() {
        let seen = common::hover(
            &ctx,
            &mut panel,
            &state,
            screen(),
            rows.kinds[index].center(),
        );
        assert!(
            seen.iter()
                .any(|text| text.contains(&format!("Adds {} to the rack.", kind.name()))),
            "{:?}'s row names its kind: {seen:?}",
            kind.name()
        );
    }

    let seen = common::hover(&ctx, &mut panel, &state, screen(), rows.close.center());
    assert!(
        seen.iter()
            .any(|text| text.contains(tips::Control::CardClose.tip().what)),
        "the picker's CLOSE explains itself: {seen:?}"
    );
}

// ---- the kind list and the warning confirmation ---------------------------------------------------------------

fn open_kind_list(panel: &mut PanelState, shared: &SharedState, ctx: &Context) {
    open_card(panel, 0, &[]);
    run(ctx, panel, shared, vec![]);
    let rect = card_rows(panel).kind;
    click(ctx, panel, shared, rect.center());
    run(ctx, panel, shared, vec![]);
}

fn kind_list_rows(panel: &PanelState) -> device_card::KindRows {
    let s = acid_app::ui::layout::scale(screen());
    let area = device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind);
    device_card::kind_rows(
        &device_card::rows(area, s, &panel.device_card),
        layout(screen()).panel,
        s,
        panel.device_card.kinds.top,
    )
}

fn kind_index(kind: acid_app::device::DeviceKind) -> usize {
    acid_app::device::DeviceKind::ALL
        .iter()
        .position(|candidate| *candidate == kind)
        .expect("the kind is in the catalogue")
}

fn painted_text_in(output: &FullOutput, bounds: Rect, text: &str) -> Option<Rect> {
    common::painted_text_rects(output)
        .into_iter()
        .find(|(rect, said)| said == text && bounds.contains_rect(*rect))
        .map(|(rect, _)| rect)
}

#[test]
fn the_type_key_names_the_kind_and_opens_the_list() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_card(&mut panel, 0, &[]);
    let output = run(&ctx, &mut panel, &state, vec![]);
    let said = painted_text(&output).join(" ");
    assert!(said.contains("TYPE"), "the row needs its caption: {said}");
    assert!(
        said.contains(DeviceKind::Acid.name()),
        "the key names the current kind: {said}"
    );

    let rect = card_rows(&panel).kind;
    click(&ctx, &mut panel, &state, rect.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert!(panel.device_card.kinds.open, "the TYPE key opens the list");
    assert!(
        !panel.device_card.themes.open,
        "one drop-down at a time: opening the kind list closes the theme list"
    );
    assert_eq!(panel.device_request, None, "opening a list asks nothing");

    let rows = kind_list_rows(&panel);
    assert_eq!(
        rows.rows.len(),
        DeviceKind::ALL.len(),
        "all eleven kinds fit the window at the design size"
    );
    assert!(
        screen().contains_rect(rows.list),
        "the list is on the panel"
    );
    let card = card_rows(&panel);
    assert!(
        !rows.list.intersects(card.kind),
        "the list opens away from the TYPE key"
    );
}

#[test]
fn the_current_kind_closes_the_list_without_asking() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    panel.device_card.kinds.top = 0;
    run(&ctx, &mut panel, &state, vec![]);

    let rows = kind_list_rows(&panel);
    let index = kind_index(DeviceKind::Acid);
    assert!(
        (rows.top..rows.top + rows.rows.len()).contains(&index),
        "the current kind is in the window"
    );
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[index - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert!(
        !panel.device_card.kinds.open,
        "picking the current kind closes the list"
    );
    assert_eq!(panel.device_request, None, "and changes nothing");
}

#[test]
fn a_compatible_or_convertible_kind_asks_for_set_kind_without_warning() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let ctx = Context::default();

    // Same language: ACID steps to SAMPLER steps, even with patterns, keeps them.
    let mut panel = two_device_panel();
    panel.device_card.nonempty_patterns = 5;
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    run(&ctx, &mut panel, &state, vec![]);
    let rows = kind_list_rows(&panel);
    let sampler = kind_index(DeviceKind::Sampler);
    assert!((rows.top..rows.top + rows.rows.len()).contains(&sampler));
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[sampler - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_request,
        Some(Request::SetKind(0, DeviceKind::Sampler))
    );
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);

    // Steps to Notes: conversion never warns, even with patterns.
    let mut panel = two_device_panel();
    panel.device_card.nonempty_patterns = 5;
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    run(&ctx, &mut panel, &state, vec![]);
    let rows = kind_list_rows(&panel);
    let fm = kind_index(DeviceKind::Fm);
    assert!((rows.top..rows.top + rows.rows.len()).contains(&fm));
    click(&ctx, &mut panel, &state, rows.rows[fm - rows.top].center());
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_request,
        Some(Request::SetKind(0, DeviceKind::Fm))
    );
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
}

#[test]
fn an_incompatible_kind_with_no_patterns_asks_without_a_warning() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    panel.device_card.nonempty_patterns = 0;
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    run(&ctx, &mut panel, &state, vec![]);
    let rows = kind_list_rows(&panel);
    let drums = kind_index(DeviceKind::Drums);
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[drums - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_request,
        Some(Request::SetKind(0, DeviceKind::Drums))
    );
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
}

#[test]
fn kind_change_warning_is_exact_and_singular_for_one() {
    use acid_app::device::DeviceKind;

    assert_eq!(
        device_card::kind_change_warning(DeviceKind::Drums, 1),
        "CHANGING TO DRUMS CLEARS 1 PATTERN"
    );
    assert_eq!(
        device_card::kind_change_warning(DeviceKind::PolySampler, 3),
        "CHANGING TO POLYSAMPLER CLEARS 3 PATTERNS"
    );
}

#[test]
fn an_incompatible_kind_with_patterns_warns_and_needs_change() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    panel.device_card.nonempty_patterns = 3;
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    run(&ctx, &mut panel, &state, vec![]);
    let rows = kind_list_rows(&panel);
    let drums = kind_index(DeviceKind::Drums);
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[drums - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_card.kinds.pending,
        Some(DeviceKind::Drums),
        "an incompatible kind with patterns waits for confirmation"
    );
    assert_eq!(panel.device_request, None, "the first click sends nothing");
    assert!(
        panel.device_card.kinds.open,
        "the warning lives in the list's popup"
    );

    let output = run(&ctx, &mut panel, &state, vec![]);
    let warning = device_card::kind_change_warning(DeviceKind::Drums, 3);
    let said = painted_text(&output);
    assert!(said.contains(&warning), "{said:?}");
    assert!(said.iter().any(|text| text == "CANCEL"), "{said:?}");
    assert!(said.iter().any(|text| text == "CHANGE"), "{said:?}");

    // CANCEL clears the pending warning without asking; the list stays open for another pick.
    let s = acid_app::ui::layout::scale(screen());
    let card_area = device_card::card_rect(layout(screen()).panel, s, panel.device_card.kind);
    let card_rows = device_card::rows(card_area, s, &panel.device_card);
    let confirm = device_card::kind_confirm_rows(&card_rows, layout(screen()).panel, s);
    click(&ctx, &mut panel, &state, confirm.cancel.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.device_card.kinds.pending, None);
    assert!(panel.device_card.kinds.open, "CANCEL returns to the list");
    assert_eq!(panel.device_request, None);

    // Pick the incompatible kind again and CHANGE: exactly one request, and the list closes.
    let rows = kind_list_rows(&panel);
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[drums - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.device_card.kinds.pending, Some(DeviceKind::Drums));
    click(&ctx, &mut panel, &state, confirm.change.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_request,
        Some(Request::SetKind(0, DeviceKind::Drums))
    );
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
}

#[test]
fn escape_gives_up_the_warning_then_the_lists_then_the_card() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.device_card.open = Some(0);
    panel.device_card.kinds.open = true;
    panel.device_card.kinds.pending = Some(DeviceKind::Drums);
    panel.device_card.themes.open = true;

    assert!(dispatch::escape(&mut panel, &state));
    assert_eq!(panel.device_card.kinds.pending, None);
    assert!(panel.device_card.kinds.open, "the warning goes first");
    assert!(panel.device_card.themes.open);

    assert!(dispatch::escape(&mut panel, &state));
    assert!(!panel.device_card.kinds.open, "then the kind list");
    assert!(
        panel.device_card.themes.open,
        "which is above the theme list"
    );

    assert!(dispatch::escape(&mut panel, &state));
    assert!(!panel.device_card.themes.open, "then the theme list");
    assert_eq!(panel.device_card.open, Some(0));

    assert!(dispatch::escape(&mut panel, &state));
    assert_eq!(panel.device_card.open, None, "and last the card");
}

#[test]
fn a_click_outside_the_kind_list_or_warning_puts_it_away_and_leaves_the_card() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_kind_list(&mut panel, &state, &ctx);
    assert!(panel.device_card.kinds.open);

    click(&ctx, &mut panel, &state, Pos2::new(10.0, 10.0));
    run(&ctx, &mut panel, &state, vec![]);
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.open, Some(0));
    assert_eq!(panel.device_request, None);

    panel.device_card.kinds.open = true;
    panel.device_card.kinds.pending = Some(DeviceKind::Drums);
    run(&ctx, &mut panel, &state, vec![]);
    click(&ctx, &mut panel, &state, Pos2::new(10.0, 10.0));
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.device_card.kinds.pending, None);
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.open, Some(0));
    assert_eq!(panel.device_request, None);
}

#[test]
fn any_other_card_key_clears_the_pending_warning_without_sending() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    let rows = card_rows(&panel);
    panel.device_card.kinds.open = true;
    panel.device_card.kinds.pending = Some(DeviceKind::Drums);
    run(&ctx, &mut panel, &state, vec![]);

    click(&ctx, &mut panel, &state, rows.close.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(panel.device_card.kinds.pending, None);
    assert!(!panel.device_card.kinds.open);
    assert_eq!(
        panel.device_request, None,
        "the click clears the warning and is spent on the popup, not sent to the rack"
    );
    assert_eq!(panel.device_card.open, Some(0), "and the card stays up");
}

#[test]
fn the_kind_list_caps_and_scrolls_when_the_panel_is_short() {
    use acid_app::device::DeviceKind;

    let s = 1.0;
    let area = device_card::card_rect(screen(), s, DeviceKind::Acid);
    let mut panel = PanelState::default();
    panel.device_card.open = Some(0);
    panel.device_card.offer(
        "ACID 1",
        DeviceKind::Acid,
        &acid_app::midi::route::InputFilter::everything(),
        Vec::new(),
    );
    let card_rows = device_card::rows(area, s, &panel.device_card);
    // A panel tall enough for a fraction of the catalogue: the list must cap and leave the rest to scrolling.
    let short = Rect::from_min_size(
        Pos2::new(0.0, card_rows.kind.bottom() + 2.0),
        egui::vec2(980.0, 200.0),
    );
    let window = device_card::kind_rows(&card_rows, short, s, 99);
    assert!(
        window.rows.len() < DeviceKind::ALL.len() && window.rows.len() >= 3,
        "the list caps to the room it has: {} rows",
        window.rows.len()
    );
    assert_eq!(
        window.top,
        DeviceKind::ALL.len() - window.rows.len(),
        "and a too-large top clamps to the last window"
    );
}

#[test]
fn the_kind_list_and_confirmation_fit_at_every_scale() {
    use acid_app::device::DeviceKind;
    use acid_app::ui::theme;

    let shared = SharedState::new();
    for multiplier in [0.65f32, 1.0, 1.6] {
        let window = Rect::from_min_size(Pos2::ZERO, theme::DESIGN_SIZE * multiplier);
        let s = acid_app::ui::layout::scale(window);
        let panel_rect = layout(window).panel;

        let mut panel = PanelState::default();
        panel.strip.cells = vec![StripCell {
            name: "ACID 1".into(),
            kind: DeviceKind::Acid,
            number: 1,
            scheme: acid_app::device::Scheme::Black,
            running: false,
            muted: false,
            key_locked: false,
            auto_locked: false,
        }];
        panel.device_card.open = Some(0);
        panel.device_card.offer(
            "ACID 1",
            DeviceKind::Acid,
            &acid_app::midi::route::InputFilter::everything(),
            Vec::new(),
        );
        panel.device_card.kinds.open = true;
        panel.device_card.kinds.top = 0;
        let ctx = Context::default();
        let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let area = device_card::card_rect(panel_rect, s, panel.device_card.kind);
        let card = device_card::rows(area, s, &panel.device_card);
        let list = device_card::kind_rows(&card, panel_rect, s, panel.device_card.kinds.top);
        assert!(
            panel_rect.contains_rect(list.list),
            "the kind list escapes the panel at {multiplier}x: {:?}",
            list.list
        );
        assert!(
            !list.list.intersects(card.kind),
            "the kind list covers the TYPE key at {multiplier}x"
        );
        for (offset, rect) in list.rows.iter().enumerate() {
            let kind = DeviceKind::ALL[list.top + offset];
            assert!(list.list.contains_rect(*rect));
            let drawn = painted_text_in(&output, *rect, kind.name()).unwrap_or_else(|| {
                panic!(
                    "{} label is not drawn inside its row at {multiplier}x",
                    kind.name()
                )
            });
            assert!(
                rect.contains_rect(drawn),
                "{} label escapes its row at {multiplier}x: {drawn:?} in {rect:?}",
                kind.name()
            );
        }

        // The confirmation panel, its warning sentence and both keys.
        panel.device_card.kinds.pending = Some(DeviceKind::PolySampler);
        panel.device_card.nonempty_patterns = 128;
        let output = run_frame(&ctx, window, &mut panel, &shared, vec![]);
        let confirm = device_card::kind_confirm_rows(&card, panel_rect, s);
        assert!(
            panel_rect.contains_rect(confirm.panel),
            "the confirmation panel escapes the panel at {multiplier}x: {:?}",
            confirm.panel
        );
        assert!(confirm.panel.contains_rect(confirm.cancel));
        assert!(confirm.panel.contains_rect(confirm.change));
        assert!(!confirm.panel.intersects(card.kind));
        let warning = device_card::kind_change_warning(DeviceKind::PolySampler, 128);
        assert!(
            painted_text_in(&output, confirm.panel, &warning).is_some(),
            "the warning is painted untruncated at {multiplier}x: {warning}"
        );
        for (label, rect) in [("CANCEL", confirm.cancel), ("CHANGE", confirm.change)] {
            let drawn = painted_text_in(&output, rect, label)
                .unwrap_or_else(|| panic!("{label} is not drawn inside its key at {multiplier}x"));
            assert!(rect.contains_rect(drawn));
        }
    }
}

/// The card carries the index it was opened for, not the strip's selected device: a pick on device 1's card asks for
/// device 1 even while the strip still has device 0 selected.
#[test]
fn a_kind_pick_carries_the_cards_index_not_the_strips_selection() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    panel.strip.selected = 0;
    let ctx = Context::default();
    open_card(&mut panel, 1, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    let rect = card_rows(&panel).kind;
    click(&ctx, &mut panel, &state, rect.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert!(panel.device_card.kinds.open, "the TYPE key opens the list");

    let rows = kind_list_rows(&panel);
    let sampler = kind_index(DeviceKind::Sampler);
    assert!((rows.top..rows.top + rows.rows.len()).contains(&sampler));
    click(
        &ctx,
        &mut panel,
        &state,
        rows.rows[sampler - rows.top].center(),
    );
    run(&ctx, &mut panel, &state, vec![]);
    assert_eq!(
        panel.device_request,
        Some(Request::SetKind(1, DeviceKind::Sampler)),
        "the request names the device the card is about, not the strip's selected one"
    );
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
}

/// Opening the COLOUR list puts the kind list and its warning away: the card has one drop-down at a time.
#[test]
fn opening_the_colour_list_clears_the_kind_list_and_its_pending_warning() {
    use acid_app::device::DeviceKind;

    let state = SharedState::new();
    let mut panel = two_device_panel();
    let ctx = Context::default();
    open_card(&mut panel, 0, &[]);
    run(&ctx, &mut panel, &state, vec![]);
    panel.device_card.kinds.open = true;
    panel.device_card.kinds.pending = Some(DeviceKind::Drums);
    run(&ctx, &mut panel, &state, vec![]);
    let scheme = card_rows(&panel).scheme;
    // The open kind list's own shield takes the first click and puts it away; the next one opens COLOUR.
    click(&ctx, &mut panel, &state, scheme.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
    click(&ctx, &mut panel, &state, scheme.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert!(panel.device_card.themes.open, "COLOUR opens the theme list");
    assert!(!panel.device_card.kinds.open, "the kind list is closed");
    assert_eq!(
        panel.device_card.kinds.pending, None,
        "a pending kind warning is dropped too"
    );

    // The COLOUR key's own click handler clears a pending warning left in the card state even with no list open.
    panel.device_card.themes.open = false;
    panel.device_card.kinds.open = false;
    panel.device_card.kinds.pending = Some(DeviceKind::Drums);
    run(&ctx, &mut panel, &state, vec![]);
    click(&ctx, &mut panel, &state, scheme.center());
    run(&ctx, &mut panel, &state, vec![]);
    assert!(panel.device_card.themes.open);
    assert!(!panel.device_card.kinds.open);
    assert_eq!(panel.device_card.kinds.pending, None);
}
