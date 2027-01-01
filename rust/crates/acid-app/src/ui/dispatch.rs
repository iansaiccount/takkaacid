//! Keyboard dispatch: which presses the panel acts on, and how each one is resolved.
//!
//! The order is the point. A face sees a press first, so its own keys are decided before the transport's, and a press the
//! step editor refuses while a help card is up is spent, so a modal card cannot be edited behind — while the rack's keys,
//! `shift+arrows` among them, still act. Both rules live here rather than in `main.rs` because `main.rs` is a binary and
//! cannot be tested.

use acid_core::bank::PatternBank;
use acid_core::drums::Drum;

use eframe::egui::{Event, Key};

use super::{
    PanelState, actions, drum_panel, kits, learn, mapping_card, sample_browser, selection,
    shortcuts, transport,
};
use crate::device::{DeviceKind, MAX_DEVICES};
use crate::state::SharedState;

/// One press the panel handles: the key, and which of the modifiers it cares about were down.
///
/// Two flags rather than a modifier enum: shift and ctrl mean different things to different keys — shift+arrow moves
/// through the patterns, ctrl+digit picks a device — and a combination that means nothing today should not need a decision
/// until something asks for it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct KeyPress {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
}

/// What the panel did with a press.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Handled {
    /// The selection moved, or the face's current edit wrote — a step, or the selected voice's filter.
    Selection,
    /// A transport, tempo, pattern or help shortcut ran.
    Shortcut(shortcuts::Shortcut),
    /// A face's own key, refused because a card is modal: the step editor's, or the drum face's walk, step move, write and
    /// filter.
    /// The rack's keys are not a face's, so `shift+arrows` (the pattern and the tempo) and `space` still act behind a card.
    Refused,
    /// A drum voice was struck — `HIT`'s key. Nothing changed, and the press is spent.
    Hit,
    /// Nothing in the panel wanted this key.
    Nothing,
    /// The rack: `Ctrl` and a digit asked for one of the devices, and `main` answers it after the frame.
    Rack,
    /// A key that changed which face the panel shows — `Shift+Tab`, the console up or down. Nothing else moves: the key is the whole
    /// change, and `main` reads the panel's own `mixer` flag after the frame rather than acting on this value.
    Face,
}

/// Whether holding the key may repeat its action: only the arrows, which walk or sweep while held — plain ones move the face's
/// selection, `shift`ed ones nudge the tempo. A held Enter would flip a step at frame rate and a held `shift+left` would race
/// through the patterns.
fn repeats_allowed(key: Key) -> bool {
    matches!(key, Key::ArrowUp | Key::ArrowDown)
}

/// Whether the panel has anything to do with this key at all, **on the face it is showing**.
///
/// The face is asked because one key is two things: `h` is a note on the 303 and `HIT` on a drum machine, so a filter that
/// did not ask would either steal the note or leave the hit unrouted. What both faces share — a `Ctrl` digit, the transport
/// and the pattern keys — is answered first.
pub fn is_panel_key(key: Key, kind: DeviceKind, roll: bool, shift: bool, ctrl: bool) -> bool {
    is_panel_key_at(key, kind, roll, false, shift, ctrl)
}

fn is_panel_key_at(
    key: Key,
    kind: DeviceKind,
    roll: bool,
    timeline: bool,
    shift: bool,
    ctrl: bool,
) -> bool {
    // The timeline owns Delete while its face is open (clip, automation point or clip-envelope point).
    if timeline && matches!(key, Key::Delete) {
        return true;
    }
    // `Shift+Tab` is the console's own key and belongs to no face, so it is asked before either machine's list. It is claimed
    // here — out of the frame's events, by `take_presses` — so egui's focus traversal never sees it; there is no focusable widget
    // on the face outside the cards, and a card refuses the key, so a press can only swap the console. Plain `Tab` is free.
    if matches!(key, Key::Tab) && shift {
        return true;
    }
    let shortcut = shortcuts::shortcut_for(key, shift, ctrl);
    if (ctrl && device_key(key).is_some())
        || shortcut.is_some_and(|shortcut| timeline || !shortcut.needs_timeline())
    {
        return true;
    }
    // Each face chooses its own keys, written out so a third machine has to choose rather than inherit one of these. The
    // 303's letters are notes, and are read inside `draw_panel` rather than taken out of the frame.
    match kind {
        DeviceKind::Acid => selection::edit_key(key, shift).is_some(),
        DeviceKind::Drums => drum_panel::face_key(key, shift).is_some(),
        // The sampler's editor is the 303's step row, so it claims the 303's keys: the same step, the same border, the same
        // clipboard. What it does not claim is the drum face's, which belongs to a grid it does not have.
        DeviceKind::Sampler => selection::edit_key(key, shift).is_some(),
        // The poly sampler's roll claims its own keys only while the roll is open; the control face has no step keys.
        // Ctrl+Z joins them only there, so plain Z still reaches the keyboard's octave key and other faces never see it.
        DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            roll && (super::roll::edit_key(key, shift).is_some() || (ctrl && matches!(key, Key::Z)))
        }
    }
}

/// The keys `Ctrl` and a digit use, in device order.
///
/// `MAX_DEVICES` long, so a rack that grows past eight fails to compile here instead of leaving `Ctrl+9` silently dead and
/// the strip drawing a cell nothing can select.
const DEVICE_DIGITS: [Key; MAX_DEVICES] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
];

/// The device `Ctrl` and a digit names: the cell's index, and nothing else is a device key.
///
/// `Ctrl` is the modifier because `1..8` on their own must stay available to the instrument: a step shortcut that lands on
/// a digit later should not have to argue with this.
pub fn device_key(key: Key) -> Option<usize> {
    DEVICE_DIGITS.iter().position(|digit| *digit == key)
}

/// The presses in this frame's events, in the order egui saw them.
///
/// The modifiers come from the *event*, not from the frame's input state. The event carries the modifier that was down at
/// the moment of the press, so a key pressed in the same frame its modifier went down is still that key with that modifier;
/// filtering on `input.modifiers` dropped a ctrl+digit that arrived inside one frame, which made `Ctrl+1..8` dead for
/// anything faster than a hand (`ui::keys` documents the same rule for the audition keys). A headless run found it.
pub fn presses(events: &[Event], kind: DeviceKind, roll: bool) -> Vec<KeyPress> {
    events
        .iter()
        .filter_map(|event| as_press(event, kind, roll, false, false))
        .collect()
}

/// The press one event carries, if it is one the panel acts on: a key going down, that the panel has a use for, and
/// either the real press or a repeat the key is allowed.
fn as_press(
    event: &Event,
    kind: DeviceKind,
    roll: bool,
    timeline: bool,
    selector_focused: bool,
) -> Option<KeyPress> {
    match event {
        Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } => {
            // A key repeats only if it is one of the arrows; everything else acts once per real press.
            let allowed = !*repeat || repeats_allowed(*key);
            // A focused selector owns plain up/down; shift+up/down is still the tempo's.
            let selector_arrow = selector_focused
                && !modifiers.any()
                && matches!(key, Key::ArrowUp | Key::ArrowDown);
            (allowed
                && !selector_arrow
                && is_panel_key_at(*key, kind, roll, timeline, modifiers.shift, modifiers.ctrl))
            .then_some(KeyPress {
                key: *key,
                shift: modifiers.shift,
                ctrl: modifiers.ctrl,
            })
        }
        _ => None,
    }
}

/// Resolve one press: the step editor first, then the transport and pattern shortcuts.
pub fn handle(
    press: KeyPress,
    panel: &mut PanelState,
    shared: &SharedState,
    bank: &mut PatternBank,
) -> Handled {
    // A ctrl digit picks the device the panel shows, and is answered before the step editor: it is not a step edit. The
    // order is a decision, written down in the plan, so a step shortcut that ever lands on a digit has to argue with it.
    if press.ctrl
        && let Some(index) = device_key(press.key)
    {
        // A switch changes what the panel is showing, so a card about the device it was showing goes with it: the card is
        // a reading of one device, and a reading of the one you just left is a card about nothing. The effect picker names a
        // *row*, and a track row belongs to the selected strip, so it goes too — left up it would write the next strip's slot
        // while its title still named this one's.
        panel.close_device_card();
        panel.effect_picker = None;
        panel.device_request = Some(crate::device::Request::Select(index));
        return Handled::Rack;
    }
    // `Shift+Tab` swaps the console for the machine and back. It is a panel key rather than a `Shortcut` because `shortcuts::apply`
    // has no `PanelState` and this press changes which *face* is up; the `Escape` precedent, kept here so it is testable without
    // a window. A card takes it first, like every other key that would change what a player sees behind the card.
    if !panel.a_card_is_up() && panel.bar_edit.is_some() {
        if press.ctrl && matches!(press.key, Key::Z) {
            panel.timeline_request = Some(super::timeline::Request::UndoEdit);
            return Handled::Face;
        }
        if !press.shift && !press.ctrl {
            match press.key {
                Key::ArrowLeft => {
                    panel.timeline_request = Some(super::timeline::Request::NavigateBar(-1));
                    return Handled::Face;
                }
                Key::ArrowRight => {
                    panel.timeline_request = Some(super::timeline::Request::NavigateBar(1));
                    return Handled::Face;
                }
                _ => {}
            }
        }
    }
    if !panel.a_card_is_up() && panel.timeline {
        if press.ctrl && matches!(press.key, Key::Z) {
            panel.timeline_request = Some(super::timeline::Request::UndoEdit);
            return Handled::Face;
        }
        if matches!(press.key, Key::Enter) && !press.shift && !press.ctrl {
            let selected = panel.timeline_view.selected_device.or_else(|| {
                panel
                    .timeline_view
                    .selected_placement
                    .map(|(device, _)| device)
            });
            if let Some(device) = selected {
                let bar = panel.timeline_view.selected_bar;
                if panel
                    .timeline_view
                    .arrangement
                    .placement_at(device, bar)
                    .is_some()
                {
                    panel.timeline_request =
                        Some(super::timeline::Request::OpenBar { device, bar });
                    return Handled::Face;
                }
            }
        }
    }
    if panel.timeline && !panel.a_card_is_up() && matches!(press.key, Key::Delete) {
        if panel.timeline_view.env_view {
            if let (Some(point), Some(device)) = (
                panel.timeline_view.env_point,
                panel.timeline_view.selected_device,
            ) {
                panel.timeline_request = Some(super::timeline::Request::DeleteClipPoint {
                    device,
                    bar: panel.timeline_view.selected_bar,
                    lane: panel.timeline_view.env_lane,
                    point,
                });
            }
            return Handled::Face;
        } else if let Some(point) = panel.timeline_view.selected_point {
            let device = if panel.timeline_view.selected_rack {
                None
            } else {
                panel.timeline_view.selected_device.or_else(|| {
                    panel
                        .timeline_view
                        .selected_placement
                        .map(|(device, _)| device)
                })
            };
            panel.timeline_request = Some(super::timeline::Request::DeletePoint {
                device,
                lane: panel.timeline_view.selected_lane,
                point,
            });
        } else if let Some((device, index)) = panel.timeline_view.selected_placement {
            panel.timeline_request = Some(super::timeline::Request::Delete { device, index });
        }
        return Handled::Face;
    }

    if matches!(press.key, Key::Tab) && press.shift {
        if panel.a_card_is_up() {
            return Handled::Nothing;
        }
        actions::mix(panel);
        return Handled::Face;
    }
    // The drum face owns its own keys: plain `left`/`right` move the step and `up`/`down` walk the voice, `enter` writes the
    // selected voice into that step (`shift` accents it), `h` strikes it without writing, and `l`/`b`/`p` choose a side of the
    // selected voice's filter. The 303's step editor is not asked, because a drum face has no step row or note to edit. The
    // transport and pattern shortcuts below are both machines' — one drum voice does not make the deck another deck — so only a
    // face's own keys are decided here.
    match panel.showing_kind() {
        // The sampler's face has the 303's step editor, so it answers the same keys through the same dispatch: one editor,
        // not a second one that would drift. The drum machine's grid is the fourth kind's and belongs to it alone.
        DeviceKind::Acid | DeviceKind::Sampler => {
            if learn::active(panel.learn) && selection::edit_key(press.key, press.shift).is_some() {
                return Handled::Refused;
            }
            match selection::dispatch(press.key, press.shift, panel, shared) {
                selection::Press::Applied => {
                    // An edit makes a pending CLEAR stale: it was armed against a pattern that no longer exists.
                    super::clear::disarm(panel);
                    return Handled::Selection;
                }
                selection::Press::Refused => return Handled::Refused,
                selection::Press::NotOurs => {}
            }
        }
        DeviceKind::PolySampler
        | DeviceKind::Fm
        | DeviceKind::Junior
        | DeviceKind::Texzy
        | DeviceKind::Ceazy
        | DeviceKind::Corgy
        | DeviceKind::RePlayer
        | DeviceKind::Chopper => {
            if panel.roll && press.ctrl && matches!(press.key, Key::Z) {
                if panel.a_card_is_up() || learn::active(panel.learn) {
                    return Handled::Refused;
                }
                if super::roll::undo(panel, shared) {
                    bank.replace(bank.current(), *shared.pattern());
                }
                return Handled::Selection;
            }
            if panel.roll
                && let Some(action) = super::roll::edit_key(press.key, press.shift)
            {
                if panel.a_card_is_up() || learn::active(panel.learn) {
                    return Handled::Refused;
                }
                super::roll::apply_key(action, panel, shared);
                return Handled::Selection;
            }
        }
        DeviceKind::Drums => {
            if let Some(face) = drum_panel::face_key(press.key, press.shift) {
                if learn::active(panel.learn) {
                    return Handled::Refused;
                }
                // A card is modal for everything that moves a selection or writes a step; a hit is a sound, and the 303's
                // letters already audition through one. `HIT`'s button is unreachable behind a card; its key is not.
                if panel.a_card_is_up() && !matches!(face, drum_panel::FaceKey::Hit) {
                    return Handled::Refused;
                }
                match face {
                    drum_panel::FaceKey::MoveVoice(delta) => {
                        // `move_selection` clamps at both ends, so `up` on the first row stays on it rather than wrapping to
                        // the last — the same rule the 303's step border keeps.
                        let walked = selection::move_selection(
                            shared.drum_voice().index(),
                            delta,
                            Drum::ALL.len(),
                        );
                        shared.set_drum_voice(Drum::ALL[walked]);
                        panel.drum.selected = Drum::ALL[walked];
                        return Handled::Selection;
                    }
                    drum_panel::FaceKey::MoveStep(delta) => {
                        panel.selected = selection::move_selection(
                            panel.selected,
                            delta,
                            shared.pattern().len(),
                        );
                        return Handled::Selection;
                    }
                    drum_panel::FaceKey::Write { accented } => {
                        let step = panel.selected;
                        let drum = shared.drum_voice();
                        drum_panel::strike_step(panel, shared, step, drum, accented);
                        return Handled::Selection;
                    }
                    drum_panel::FaceKey::Hit => {
                        let selected = shared.drum_voice();
                        panel.drum.flash(selected, std::time::Instant::now());
                        shared.request_audition(selected);
                        return Handled::Hit;
                    }
                    drum_panel::FaceKey::Filter(kind) => {
                        // The filter's letters are the segment clicks: one writer, which keeps the click's `!choosing`
                        // guard, and silent — a filter choice is an edit, not an audition.
                        drum_panel::set_filter(panel, shared, kind);
                        return Handled::Selection;
                    }
                }
            }
        }
    }
    let Some(shortcut) = shortcuts::shortcut_for(press.key, press.shift, press.ctrl) else {
        return Handled::Nothing;
    };
    if shortcut.needs_timeline() && !panel.timeline {
        return Handled::Nothing;
    }
    // Face and navigation shortcuts are refused while a card is up or a learn session is active, matching the controls
    // they emulate. LEARN, Save and the global transport/pattern/card shortcuts keep their own rules.
    if (shortcut.needs_timeline()
        || matches!(
            shortcut,
            shortcuts::Shortcut::Clear
                | shortcuts::Shortcut::Randomise
                | shortcuts::Shortcut::Grid
                | shortcuts::Shortcut::Reverse
                | shortcuts::Shortcut::Step
                | shortcuts::Shortcut::Roll
                | shortcuts::Shortcut::Mix
                | shortcuts::Shortcut::Timeline
                | shortcuts::Shortcut::Banks
                | shortcuts::Shortcut::RepeatRandom
        ))
        && (panel.a_card_is_up() || learn::active(panel.learn))
    {
        return Handled::Refused;
    }
    match shortcut {
        // The transport belongs to the rack, so these are requests the panel records and `main` drains; nothing here may
        // write one device's atomic, or the next fan-out would undo it.
        shortcuts::Shortcut::PlayStop => {
            panel.transport_request = Some(if shared.is_playing() {
                transport::Request::Pause
            } else {
                transport::Request::Play
            });
        }
        shortcuts::Shortcut::TempoUp => {
            panel.transport_request = Some(transport::Request::NudgeTempo(1));
        }
        shortcuts::Shortcut::TempoDown => {
            panel.transport_request = Some(transport::Request::NudgeTempo(-1));
        }
        shortcuts::Shortcut::Record => {
            panel.transport_request = Some(transport::Request::Record);
        }
        shortcuts::Shortcut::ArmNote => toggle_arm(panel, true),
        shortcuts::Shortcut::ArmAuto => toggle_arm(panel, false),
        shortcuts::Shortcut::UndoRecord => {
            if panel.timeline {
                panel.timeline_request = Some(super::timeline::Request::UndoRecord);
            }
        }
        shortcuts::Shortcut::Timeline => actions::timeline(panel),
        shortcuts::Shortcut::TimelineSource => super::timeline::press_source(panel),
        shortcuts::Shortcut::TimelineLoop => super::timeline::press_loop(panel),
        shortcuts::Shortcut::RecordClip => super::timeline::press_clip_target(panel),
        shortcuts::Shortcut::RecordSong => super::timeline::press_song_target(panel),
        shortcuts::Shortcut::RecordMode => super::timeline::press_record_mode(panel),
        shortcuts::Shortcut::TimelineEdit => super::timeline::press_edit(panel),
        shortcuts::Shortcut::TimelineFollow => super::timeline::press_follow(panel),
        shortcuts::Shortcut::TimelineSnap => super::timeline::press_snap(panel),
        shortcuts::Shortcut::TimelineAutoMode => super::timeline::press_auto_mode(panel),
        shortcuts::Shortcut::TimelineLane => super::timeline::press_lane_picker(panel),
        shortcuts::Shortcut::TimelineClipEnv => super::timeline::press_env_view(panel),
        shortcuts::Shortcut::TimelineUndoEdit => super::timeline::press_undo_edit(panel),
        shortcuts::Shortcut::TimelineSplit => super::timeline::press_split(panel),
        shortcuts::Shortcut::TimelineDuplicate => super::timeline::press_duplicate(panel),
        shortcuts::Shortcut::TimelineMakeUnique => super::timeline::press_make_unique(panel),
        shortcuts::Shortcut::TimelineCapture => super::timeline::press_capture(panel),
        shortcuts::Shortcut::TimelinePlace => super::timeline::press_place(panel),
        shortcuts::Shortcut::TimelineDelete => super::timeline::press_delete(panel),
        shortcuts::Shortcut::SeekBack => {
            panel.transport_request = Some(transport::Request::StepBar(-1));
        }
        shortcuts::Shortcut::SeekForward => {
            panel.transport_request = Some(transport::Request::StepBar(1));
        }
        shortcuts::Shortcut::NextPattern | shortcuts::Shortcut::PrevPattern => {
            shortcuts::apply(shortcut, shared, bank);
            super::pattern_swap::adopt(panel, shared, bank);
        }
        shortcuts::Shortcut::ToggleSettings => {
            let opening = !panel.settings_open;
            panel.put_cards_away();
            panel.settings_open = opening;
        }
        shortcuts::Shortcut::ToggleHelp => {
            let opening = !panel.help_visible;
            panel.put_cards_away();
            panel.help_visible = opening;
        }
        shortcuts::Shortcut::ToggleDeviceCard => {
            if panel.device_card.open.is_some() {
                panel.close_device_card();
            } else {
                let selected = panel.strip.selected;
                panel.open_device_card(selected);
            }
        }
        shortcuts::Shortcut::Clear => actions::clear(panel, shared, std::time::Instant::now()),
        shortcuts::Shortcut::Randomise => actions::randomise(panel, shared),
        shortcuts::Shortcut::RepeatRandom => {
            actions::repeat_random(panel, shared);
        }
        shortcuts::Shortcut::Grid => actions::grid(panel, shared),
        shortcuts::Shortcut::Reverse => actions::reverse(panel, shared),
        shortcuts::Shortcut::Learn => actions::learn_toggle(panel),
        shortcuts::Shortcut::Banks => actions::banks(panel),
        shortcuts::Shortcut::Step => actions::step(panel),
        shortcuts::Shortcut::Roll => {
            if !panel.showing_kind().has_roll() {
                return Handled::Nothing;
            }
            actions::roll(panel);
        }
        shortcuts::Shortcut::Mix => actions::mix(panel),
        shortcuts::Shortcut::Save => actions::save(panel),
    }
    Handled::Shortcut(shortcut)
}

/// Toggle one record arm on the device the face shows, when that device is on the rack; with no device there is nothing to
/// latch.
fn toggle_arm(panel: &mut PanelState, note: bool) {
    let number = panel.face_device_number();
    if !panel.strip.cells.iter().any(|cell| cell.number == number) {
        return;
    }
    let arms = panel.record.arms_mut(number);
    if note {
        arms.note = !arms.note;
    } else {
        arms.auto = !arms.auto;
    }
}

/// Escape gives up on one thing at a time: the sample browser (a modal over everything), then the sidechain card (painted
/// over the band, and opened from a band row rather than the face), then the effect picker (over the band), then the edit
/// card (a rename field first), then the patch card, then the device picker, then the device card (and the pending kind
/// warning, kind list and theme list above it), then the kit browser, then the settings card, then help, then the songs card,
/// then a learn in progress, and last
/// the mixing console. Returns whether there was anything to close.
///
/// The topmost card first is the rule, and the songs card is the exception already — it is painted over help but closed after
/// it. The console is last because it is a face rather than a card: everything laid over it, and every gesture half-done in
/// front of it, goes before it (`plans/phase 10/01-the-track-mixer.md`, *The face* → Leaving). It lives here rather than in
/// `main` because the order is the behaviour, and `main` is a binary no test can call.
pub fn escape(panel: &mut PanelState, _shared: &SharedState) -> bool {
    // The sample browser is painted last over the whole panel, so it is the first rung: one Escape gives it up and its
    // preview with it.
    if panel.sample_browser.open {
        sample_browser::close(panel);
        return true;
    }
    // The effect picker is painted after even the device picker — the band is the bottom of the console and the card stands over
    // it — so it is the first rung: one Escape for it, the next for whatever it covered.
    // The sidechain card is painted over the band, like the effect picker, and it was opened from a row rather than the heading: it is
    // the first rung, so one Escape gives it up before the console.
    if panel.sidechain_picker.take().is_some() {
        return true;
    }
    if panel.effect_picker.take().is_some() {
        return true;
    }
    // The edit card's rename field is cancelled by the first Escape before the card itself goes; where the card is open,
    // the patch card under it is already closed (the pencil was its answer).
    if panel
        .sampler_edit
        .as_mut()
        .is_some_and(|edit| edit.renaming.take().is_some())
    {
        return true;
    }
    if panel.sampler_edit.is_some() {
        panel.close_edit_card();
        panel.device_request = Some(crate::device::Request::CancelPatch);
        return true;
    }
    // The patch card stands over the same band and was opened from a machine's heading: like the other two, one Escape puts
    // it away before the console it covers.
    if panel.replayer_card {
        panel.close_replayer_card();
        return true;
    }
    if panel.chopper_card {
        panel.close_chopper_card();
        return true;
    }
    if panel.patch_card.open {
        panel.close_sampler_card();
        panel.patch_card.open = false;
        return true;
    }
    // The picker is painted last of the console's cards, so it is the first thing Escape gives up on; then the device card
    // and the lists/
    // warning painted over it.
    if panel.device_picker.open {
        panel.device_picker.open = false;
        return true;
    }
    // A pending kind-change warning is the topmost rung of the device card: Escape cancels the question and leaves the kind
    // list open, so the next Escape closes the list and the one after closes the card.
    if panel.device_card.kinds.pending.take().is_some() {
        return true;
    }
    if panel.device_card.kinds.open {
        panel.device_card.kinds.open = false;
        return true;
    }
    if panel.device_card.themes.open {
        // The list is painted over the card, so it is what Escape gives up first: one Escape for the drop-down, the next for
        // the card under it.
        panel.device_card.themes.open = false;
        return true;
    }
    if panel.device_card.open.is_some() {
        panel.close_device_card();
        return true;
    }
    if panel.kits.open {
        // The kit browser is the device card's sibling, opened from it and painted over the panel: Escape puts it away
        // before the card that opened it, which is the same order they are painted in.
        kits::close(panel);
        return true;
    }
    // The mapping card owns two transient modes before its own close: a card-level listen cancels without closing,
    // and a face-pick CHANGE TARGET cancels and reopens the card unchanged.
    if panel.mapping_card.change.is_some() {
        mapping_card::cancel_change(panel);
        return true;
    }
    if panel.mapping_card.open {
        if panel.mapping_card.listen.is_some() {
            mapping_card::cancel_listen(panel);
        } else {
            mapping_card::close(panel);
        }
        return true;
    }
    if panel.settings_open {
        panel.settings_open = false;
        return true;
    }
    if panel.help_visible {
        panel.help_visible = false;
        return true;
    }
    if panel.songs.card.take().is_some() {
        return true;
    }
    if panel.learn != learn::Step::Idle {
        // Escape gives up on a learn in progress; the shared flag must fall with it, or the controller stays bound.
        panel.learn = learn::Step::Idle;
        learn::cancel(&panel.performance);
        return true;
    }
    // The mixer is the **last** thing Escape gives up, below a waiting learn: it is a face rather than a card, so everything laid
    // over it — and every gesture half-done in front of it — goes first, and only then does Escape take the player back to the
    // machine. The design pinned this rung (`plans/phase 10/01-the-track-mixer.md`, *The face* → Leaving).
    if panel.bar_edit.is_some() {
        panel.timeline_request = Some(super::timeline::Request::CloseBar);
        return true;
    }
    if panel.mixer {
        panel.mixer = false;
        return true;
    }
    false
}

/// Take this frame's key events out of the frame and turn them into presses, leaving every other event for the widgets
/// that follow. Taking rather than reading is what makes a press happen once: egui leaves the last pass's events in place
/// for a logic-only tick, so a reader would replay a Space or an Enter every 200 ms while the window is hidden.
pub fn take_presses(
    events: &mut Vec<Event>,
    kind: DeviceKind,
    roll: bool,
    typing: bool,
    selector_focused: bool,
) -> Vec<KeyPress> {
    take_presses_at(events, kind, roll, false, typing, selector_focused)
}

/// As [`take_presses`], with whether the timeline face is open so its Delete key is claimed there.
pub fn take_presses_at(
    events: &mut Vec<Event>,
    kind: DeviceKind,
    roll: bool,
    timeline: bool,
    typing: bool,
    selector_focused: bool,
) -> Vec<KeyPress> {
    // A focused text field's keys are the field's: its space bar is a space, not the transport.
    if typing {
        return Vec::new();
    }
    let mut taken = Vec::new();
    events.retain(
        |event| match as_press(event, kind, roll, timeline, selector_focused) {
            Some(press) => {
                taken.push(press);
                false
            }
            None => true,
        },
    );
    taken
}

/// Take this frame's Escape press out of the frame, if there is one and no text field has the keyboard.
///
/// Escape is *not* a panel key — it is not in `shortcuts`, because what it does depends on what is open rather than on the key
/// — so `take_presses` does not carry it. It needs taking all the same: `key_pressed` counts presses over the frame's event
/// buffer, and a logic-only tick is handed the last pass's buffer again, so reading it would close one card per 200 ms — help,
/// then songs, discarding a name being typed — where one Escape should close one thing and stop.
pub fn take_escape(events: &mut Vec<Event>, typing: bool) -> bool {
    // A focused text field uses Escape itself: it gives up the field's focus, and the card stays up.
    if typing {
        return false;
    }
    let mut pressed = false;
    events.retain(|event| match event {
        Event::Key {
            key: Key::Escape,
            pressed: true,
            ..
        } => {
            pressed = true;
            false
        }
        _ => true,
    });
    pressed
}

/// Whether an event is one the clipboard answers. The one list: `take_clipboard` takes exactly these, and `clipboard`'s match
/// holds the arm for each — a new clipboard event added to one and not the other would either be replayed or never answered.
fn is_clipboard_event(event: &Event) -> bool {
    matches!(event, Event::Copy | Event::Paste(_) | Event::PasteImage(_))
}

/// Take this frame's clipboard events out of the frame, leaving every other event for the widgets that follow.
///
/// Taking rather than reading is what makes a gesture happen once: egui leaves the last pass's events in place for a
/// logic-only tick (a minimised window), so a reader would re-dispatch the same paste every 200 ms.
pub fn take_clipboard(events: &mut Vec<Event>, typing: bool) -> Vec<Event> {
    // A focused text field reads `Event::Paste` itself, so nothing may be taken out from under it.
    if typing {
        return Vec::new();
    }
    let mut taken = Vec::new();
    events.retain(|event| {
        let clipboard = is_clipboard_event(event);
        if clipboard {
            taken.push(event.clone());
        }
        !clipboard
    });
    taken
}

/// Answer this frame's clipboard events, and hand back the text `main` should put on the operating system's clipboard.
///
/// Both gestures arrive as *events*, not keys: `egui-winit` intercepts `Ctrl+C` and `Ctrl+V`, pushes `Event::Copy` /
/// `Event::Paste(text)` and never delivers the key press, so `shortcuts` has nothing to say about them and this sits beside
/// `escape` for the same reason — `main` is a binary, and the behaviour has to be testable.
///
/// * **Copy** takes the pattern on the panel (the one the engine is playing) and the slot label with it, notices
///   `copied B2`, and returns the clipboard text.
/// * **Paste** puts a pattern from the clipboard into the slot on the panel: the bank first, then the engine's `Arc`, because a
///   pattern that reached one and not the other is the bug `shortcuts::select_pattern` exists to avoid in the other
///   direction. It disarms CLEAR — that arming was against the pattern that just went — marks the session dirty, and notices
///   `pasted A1 into B2`.
/// * **Silence, when there is nothing to answer.** Text that is not ours, and an image, notice `the clipboard has no
///   pattern`. An *empty* clipboard produces no event at all — `egui-winit` only sends `Paste` for non-empty text — so the
///   notice covers everything the event can carry, and a `Ctrl+V` on nothing stays silent.
///
/// `typing` is `ctx.text_edit_focused()`: with a text field's cursor in it — the device card's name — the clipboard belongs to
/// the field, and the pattern takes nothing.
pub fn clipboard(
    events: &[Event],
    typing: bool,
    panel: &mut PanelState,
    shared: &SharedState,
    bank: &mut PatternBank,
) -> Option<String> {
    if typing {
        return None;
    }
    let mut out = None;
    for event in events {
        match event {
            Event::Copy => {
                let slot = PatternBank::id_of(bank.current()).to_string();
                let clip = crate::clipboard::Clip::Pattern {
                    pattern: *shared.pattern(),
                    from: Some(slot.clone()),
                };
                panel.clipboard_has_pattern = true;
                panel.notice = Some((format!("copied {slot}"), std::time::Instant::now()));
                out = Some(crate::clipboard::encode(&clip));
            }
            Event::Paste(text) => {
                let slot = PatternBank::id_of(bank.current()).to_string();
                panel.clipboard_has_pattern = crate::clipboard::is_pastable(text);
                match crate::clipboard::decode(text) {
                    Some(crate::clipboard::Clip::Pattern { pattern, from }) => {
                        let before = *shared.pattern();
                        let roll_session = panel.roll && panel.showing_kind().has_roll();
                        // A mono pattern pasted onto a note face arrives as notes: the player copied a line from a
                        // machine that has only steps, and a PolySampler has no step row to play them from. A poly
                        // pattern already carries its notes and is pasted verbatim, and a mono machine keeps steps.
                        let pattern =
                            if panel.showing_kind().has_roll() && pattern.note_count() == 0 {
                                pattern.notes_from_steps()
                            } else {
                                pattern
                            };
                        bank.replace(bank.current(), pattern);
                        shared.set_pattern(std::sync::Arc::new(pattern));
                        // The border is clamped into the bar that just arrived: a twelve-step pattern pasted while the
                        // border sat on step 21 of a thirty-second one would leave no key outlined at all.
                        panel.selected = panel.selected.min(pattern.len() - 1);
                        // The arming was against the pattern that just went.
                        super::clear::disarm(panel);
                        panel.dirty = true;
                        if roll_session {
                            super::roll::remember_edit(panel, before, shared);
                        }
                        let from = from.unwrap_or_else(|| "a pattern".to_string());
                        panel.notice = Some((
                            format!("pasted {from} into {slot}"),
                            std::time::Instant::now(),
                        ));
                    }
                    None => {
                        panel.notice = Some((
                            "the clipboard has no pattern".to_string(),
                            std::time::Instant::now(),
                        ));
                    }
                }
            }
            // An image is a paste of something the instrument has no use for, so it says the same thing as text that is
            // not ours: silence would read as a broken app.
            Event::PasteImage(_) => {
                panel.clipboard_has_pattern = false;
                panel.notice = Some((
                    "the clipboard has no pattern".to_string(),
                    std::time::Instant::now(),
                ));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::pattern::{Grid, Step};
    use acid_core::pitch::Pitch;
    use eframe::egui::Modifiers;

    fn key_event(key: Key, shift: bool, repeat: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers {
                shift,
                ..Modifiers::default()
            },
        }
    }

    fn lit_shared() -> std::sync::Arc<SharedState> {
        let shared = SharedState::new();
        for index in 0..Grid::Sixteenth.steps_per_bar() {
            shared.set_step(index, Step::note(Pitch::C, 0));
        }
        shared
    }

    #[test]
    fn a_plain_arrow_moves_the_selection_and_leaves_the_pattern_alone() {
        // The plain arrows belong to the step sequencer: the same press must never also step the pattern.
        let shared = lit_shared();
        let before = *shared.pattern();
        let mut bank = PatternBank::factory();
        let current = bank.current();
        let mut panel = PanelState::default();
        let handled = handle(
            KeyPress {
                key: Key::ArrowRight,
                shift: false,
                ctrl: false,
            },
            &mut panel,
            &shared,
            &mut bank,
        );

        assert_eq!(handled, Handled::Selection);
        assert_eq!(panel.selected, 1);
        assert_eq!(*shared.pattern(), before, "a plain arrow must not edit");
        assert_eq!(
            bank.current(),
            current,
            "and must not switch pattern either"
        );
    }

    #[test]
    fn shift_right_steps_the_pattern_and_leaves_the_selection_alone() {
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        bank.select(0);
        let mut panel = PanelState {
            selected: 7,
            ..PanelState::default()
        };

        let handled = handle(
            KeyPress {
                key: Key::ArrowRight,
                shift: true,
                ctrl: false,
            },
            &mut panel,
            &shared,
            &mut bank,
        );

        assert_eq!(
            handled,
            Handled::Shortcut(shortcuts::Shortcut::NextPattern),
            "shift reaches past the step to the pattern"
        );
        assert_ne!(bank.current(), 0, "the bank moved on");
        assert_eq!(panel.selected, 0, "a new pattern starts at its first step");
    }

    #[test]
    fn the_pattern_display_follows_the_bank() {
        // The panel prints `pattern_id`, and nothing kept it up to date: the display stayed on A1 while the
        // arrows moved through the bank underneath it.
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        bank.select(0);
        let mut panel = PanelState::default();

        handle(
            KeyPress {
                key: Key::ArrowRight,
                shift: true,
                ctrl: false,
            },
            &mut panel,
            &shared,
            &mut bank,
        );

        assert_eq!(panel.pattern_id, PatternBank::id_of(bank.current()));
        assert_eq!(
            panel.pattern_id,
            acid_core::pattern::PatternId { bank: 0, number: 1 }
        );
    }

    #[test]
    fn the_card_is_modal_for_the_editing_keys_but_not_for_its_own() {
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        let before = *shared.pattern();
        let mut panel = PanelState {
            help_visible: true,
            ..PanelState::default()
        };

        assert_eq!(
            handle(
                KeyPress {
                    key: Key::Enter,
                    shift: false,
                    ctrl: false,
                },
                &mut panel,
                &shared,
                &mut bank,
            ),
            Handled::Refused
        );
        assert_eq!(
            *shared.pattern(),
            before,
            "enter must not edit behind the card"
        );

        // The keys that close the card and stop the transport must still reach their shortcuts.
        assert_eq!(
            handle(
                KeyPress {
                    key: Key::Space,
                    shift: false,
                    ctrl: false,
                },
                &mut panel,
                &shared,
                &mut bank,
            ),
            Handled::Shortcut(shortcuts::Shortcut::PlayStop)
        );
        assert_eq!(
            handle(
                KeyPress {
                    key: Key::Questionmark,
                    shift: true,
                    ctrl: false,
                },
                &mut panel,
                &shared,
                &mut bank,
            ),
            Handled::Shortcut(shortcuts::Shortcut::ToggleHelp)
        );
        assert!(!panel.help_visible, "the card must close from the keyboard");
    }

    #[test]
    fn tab_swaps_the_console_and_a_card_takes_the_key_first() {
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        let mut panel = PanelState::default();
        let tab = KeyPress {
            key: Key::Tab,
            shift: true,
            ctrl: false,
        };

        assert_eq!(handle(tab, &mut panel, &shared, &mut bank), Handled::Face);
        assert!(panel.mixer, "Shift+Tab puts the console up");
        assert_eq!(handle(tab, &mut panel, &shared, &mut bank), Handled::Face);
        assert!(!panel.mixer, "and takes it down");

        panel.open_device_card(0);
        assert_eq!(
            handle(tab, &mut panel, &shared, &mut bank),
            Handled::Nothing
        );
        assert!(!panel.mixer, "a card owns the key while it is up");
    }

    #[test]
    fn tab_is_a_panel_key_and_a_held_one_does_not_repeat() {
        // It is in `is_panel_key`, or the event never becomes a press; and it must not repeat, or a held Shift+Tab would strobe
        // the face. Plain `Tab` is free.
        assert!(is_panel_key(Key::Tab, DeviceKind::Acid, false, true, false));
        assert!(!is_panel_key(
            Key::Tab,
            DeviceKind::Acid,
            false,
            false,
            false
        ));
        let held = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers::SHIFT,
        };
        assert!(presses(&[held], DeviceKind::Acid, false).is_empty());
    }

    #[test]
    fn a_ctrl_digit_closes_the_effect_picker_rather_than_retargeting_it() {
        // The card names a *row* — and a `TRACK` row belongs to the selected strip. Leaving it up while the selection moves would
        // make the next click write another strip's slot while the title still says this one's.
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        let mut panel = PanelState {
            effect_picker: Some(super::super::SlotTarget {
                slot: 0,
                global: false,
            }),
            ..PanelState::default()
        };
        handle(
            KeyPress {
                key: Key::Num2,
                shift: false,
                ctrl: true,
            },
            &mut panel,
            &shared,
            &mut bank,
        );
        assert!(
            panel.effect_picker.is_none(),
            "the card goes with the selection it was opened on"
        );
    }
    #[test]
    fn a_key_with_no_meaning_does_nothing() {
        let shared = lit_shared();
        let mut bank = PatternBank::factory();
        let mut panel = PanelState::default();
        assert_eq!(
            handle(
                KeyPress {
                    key: Key::B,
                    shift: false,
                    ctrl: false,
                },
                &mut panel,
                &shared,
                &mut bank,
            ),
            Handled::Nothing
        );
    }

    #[test]
    fn only_the_arrows_repeat_out_of_the_frame() {
        // A held Enter would flip a step at frame rate and a held `shift+left` would race through the bank. The arrows are
        // the one pair that walks or sweeps while held, under either modifier: plain ones move the face's selection.
        let events = vec![
            key_event(Key::Enter, false, true),
            key_event(Key::ArrowUp, false, true),
            key_event(Key::ArrowDown, true, true),
            key_event(Key::ArrowRight, false, true),
            key_event(Key::ArrowRight, true, true),
        ];
        let pressed: Vec<(Key, bool)> = presses(&events, DeviceKind::Acid, false)
            .iter()
            .map(|p| (p.key, p.shift))
            .collect();
        assert_eq!(
            pressed,
            vec![(Key::ArrowUp, false), (Key::ArrowDown, true)],
            "only the arrows repeat, and the shift travels with the one that had it"
        );
    }

    #[test]
    fn only_the_panels_own_keys_are_collected() {
        let events = vec![
            key_event(Key::B, false, false),
            key_event(Key::Enter, false, false),
            key_event(Key::F1, false, false),
        ];
        let pressed: Vec<Key> = presses(&events, DeviceKind::Acid, false)
            .iter()
            .map(|p| p.key)
            .collect();
        assert_eq!(pressed, vec![Key::Enter, Key::F1], "B is an audition key");
    }

    #[test]
    fn shift_travels_with_the_press_it_arrived_on() {
        let events = vec![key_event(Key::ArrowUp, true, false)];
        assert_eq!(
            presses(&events, DeviceKind::Acid, false),
            vec![KeyPress {
                key: Key::ArrowUp,
                shift: true,
                ctrl: false
            }]
        );
        // `?` is only the help key with shift, so an unshifted one is not the panel's.
        let events = vec![key_event(Key::Questionmark, false, false)];
        assert!(presses(&events, DeviceKind::Acid, false).is_empty());
    }

    #[test]
    fn the_settings_card_refuses_the_editing_keys_too() {
        // The card is modal for the pointer, so it is modal for the keyboard as well: Enter behind it would edit a
        // step the player cannot see, and mark the session unsaved for it. Help's rule, applied to the other card.
        let shared = lit_shared();
        let before = *shared.pattern();
        let mut bank = PatternBank::factory();
        let mut panel = PanelState {
            settings_open: true,
            ..PanelState::default()
        };

        for (key, shift) in [
            (Key::Enter, false),
            (Key::ArrowRight, false),
            (Key::ArrowUp, false),
        ] {
            assert_eq!(
                handle(
                    KeyPress {
                        key,
                        shift,
                        ctrl: false
                    },
                    &mut panel,
                    &shared,
                    &mut bank
                ),
                Handled::Refused,
                "{key:?}"
            );
        }
        assert_eq!(*shared.pattern(), before, "nothing may be edited behind it");
        assert!(!panel.dirty, "and nothing new to save");

        // The keys that leave the card must still reach their shortcuts.
        assert_eq!(
            handle(
                KeyPress {
                    key: Key::Space,
                    shift: false,
                    ctrl: false
                },
                &mut panel,
                &shared,
                &mut bank
            ),
            Handled::Shortcut(shortcuts::Shortcut::PlayStop)
        );

        // The rack's keys are not the face's, so the card leaves them working: a shifted arrow nudges the tempo exactly as
        // `space` stops the transport.
        assert_eq!(
            handle(
                KeyPress {
                    key: Key::ArrowUp,
                    shift: true,
                    ctrl: false
                },
                &mut panel,
                &shared,
                &mut bank
            ),
            Handled::Shortcut(shortcuts::Shortcut::TempoUp)
        );
    }

    #[test]
    fn ctrl_and_a_digit_asks_for_a_device() {
        // The table is `MAX_DEVICES` long, so a rack that grows needs a digit named before it compiles.
        assert_eq!(device_key(DEVICE_DIGITS[0]), Some(0));
        assert_eq!(
            device_key(DEVICE_DIGITS[MAX_DEVICES - 1]),
            Some(MAX_DEVICES - 1)
        );
        assert_eq!(device_key(Key::Num5), Some(4), "a fifth device has a key");
        assert_eq!(device_key(Key::Num8), Some(7), "and an eighth");
        assert_eq!(device_key(Key::Num9), None, "not every key is a device");
        assert_eq!(device_key(Key::ArrowUp), None);
    }

    #[test]
    fn a_ctrl_digit_is_a_panel_key_and_a_bare_digit_is_not() {
        assert!(is_panel_key(
            Key::Num2,
            DeviceKind::Acid,
            false,
            false,
            true
        ));
        assert!(!is_panel_key(
            Key::Num2,
            DeviceKind::Acid,
            false,
            false,
            false
        ));
        assert!(
            !is_panel_key(Key::Num9, DeviceKind::Acid, false, false, true),
            "a digit past the last device is not the panel's"
        );
    }

    #[test]
    fn the_face_decides_whether_a_letter_is_the_panels() {
        // `h` is the 303's note and a drum machine's hit: one key, two faces, so the filter has to be told which is showing.
        assert!(is_panel_key(Key::H, DeviceKind::Drums, false, false, false));
        assert!(!is_panel_key(Key::H, DeviceKind::Acid, false, false, false));
        assert!(
            !is_panel_key(Key::H, DeviceKind::Drums, false, true, false),
            "shift+h is not the hit"
        );
        // A key every face shares needs no face to answer.
        assert!(is_panel_key(
            Key::Space,
            DeviceKind::Drums,
            false,
            false,
            false
        ));
        assert!(is_panel_key(
            Key::Space,
            DeviceKind::Acid,
            false,
            false,
            false
        ));
    }

    #[test]
    fn a_ctrl_digit_asks_the_rack_to_select_that_device() {
        // The whole path, not just the table: `presses` must collect the press and `handle` must answer it before the step
        // editor does. Delete the branch in `handle` and this fails while the two tests above still pass.
        let events = vec![Event::Key {
            key: Key::Num3,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            },
        }];
        let pressed = presses(&events, DeviceKind::Acid, false);
        assert_eq!(pressed.len(), 1, "a ctrl digit is the panel's");
        assert!(pressed[0].ctrl, "and the ctrl travels with the press");

        let mut panel = PanelState::default();
        assert_eq!(
            handle(
                pressed[0],
                &mut panel,
                &lit_shared(),
                &mut PatternBank::factory()
            ),
            Handled::Rack
        );
        assert_eq!(
            panel.device_request,
            Some(crate::device::Request::Select(2)),
            "the third digit is the third device"
        );
    }

    #[test]
    fn seek_back_and_forward_dispatch_bar_steps_without_a_notice() {
        let shared = lit_shared();
        for (key, direction) in [(Key::Comma, -1i8), (Key::Period, 1i8)] {
            let mut panel = PanelState::default();
            let handled = handle(
                KeyPress {
                    key,
                    shift: false,
                    ctrl: false,
                },
                &mut panel,
                &shared,
                &mut PatternBank::factory(),
            );
            assert!(matches!(handled, Handled::Shortcut(_)));
            assert_eq!(
                panel.transport_request,
                Some(transport::Request::StepBar(direction))
            );
            assert_eq!(panel.notice, None, "a wired key prints no notice");
        }
    }
}
