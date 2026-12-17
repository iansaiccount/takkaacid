//! Keyboard shortcuts: transport, tempo and pattern stepping, the face's Shift chords, and the way into the cards.
//!
//! Every shortcut is a pure mapping plus a function that changes shared state, so what a key does is testable
//! without a window. The Shift chord table also supplies the mnemonic letter the face underlines while Shift is held, so
//! the key handler and the face cannot disagree about which letter presses which button.

use std::sync::Arc;

use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
use eframe::egui::Key;

use crate::state::SharedState;

use super::tape::TapeKey;
use super::tips::Control;

/// A keyboard shortcut the panel understands.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Shortcut {
    /// Play or pause, whichever the transport is not. A stop is the STOP key's job: a deck's space bar does not rewind.
    PlayStop,
    /// The deck's BACK key: not wired, and says so.
    SeekBack,
    /// The deck's FORWARD key: not wired, and says so.
    SeekForward,
    /// The deck's RECORD key: nothing to record into yet.
    Record,
    TempoUp,
    TempoDown,
    NextPattern,
    PrevPattern,
    ToggleSettings,
    /// The device card for the device on the panel: its name, its route and its removal.
    ToggleDeviceCard,
    ToggleHelp,
    /// CLEAR's arm-then-clear path.
    Clear,
    /// RANDOM's reroll.
    Randomise,
    /// GRID's pattern-grid cycle.
    Grid,
    /// REVERSE's bar-line direction change on the displayed device.
    Reverse,
    /// Toggle the sticky MIDI-learn session.
    Learn,
    /// Toggle the bank browser.
    Banks,
    /// STEP's note-entry mode.
    Step,
    /// ROLL's face, on a machine that has one.
    Roll,
    /// MIX's console face.
    Mix,
    /// Write the session now.
    Save,
}

impl Shortcut {
    /// The deck key this shortcut presses, or `None` for a shortcut the deck knows nothing about.
    ///
    /// The three unwired keys are the deck's own: what they say, what their tip is and whether they are wired are
    /// `ui::tape`'s answers, so the shortcut says *which key* it is rather than keeping a sentence of its own beside the
    /// key's. Space is not here — it toggles, and a deck key does not.
    pub fn tape_key(self) -> Option<TapeKey> {
        match self {
            Shortcut::SeekBack => Some(TapeKey::Back),
            Shortcut::SeekForward => Some(TapeKey::Forward),
            Shortcut::Record => Some(TapeKey::Record),
            Shortcut::PlayStop
            | Shortcut::TempoUp
            | Shortcut::TempoDown
            | Shortcut::NextPattern
            | Shortcut::PrevPattern
            | Shortcut::ToggleSettings
            | Shortcut::ToggleDeviceCard
            | Shortcut::ToggleHelp
            | Shortcut::Clear
            | Shortcut::Randomise
            | Shortcut::Grid
            | Shortcut::Reverse
            | Shortcut::Learn
            | Shortcut::Banks
            | Shortcut::Step
            | Shortcut::Roll
            | Shortcut::Mix
            | Shortcut::Save => None,
        }
    }
}

/// One Shift-letter shortcut and the face button it belongs to: the one table the key handler and the Shift-held mnemonic
/// reveal both read.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct ShiftShortcut {
    pub shortcut: Shortcut,
    pub control: Control,
    pub key: Key,
    pub letter: char,
}

/// The accepted Shift chords, in the order the plan lists them. Every letter is disjoint from the keyboard's note keys
/// (`A W S E D F T G Y H U J K`) and its octave keys (`Z`/`X`).
pub const SHIFT_SHORTCUTS: [ShiftShortcut; 9] = [
    ShiftShortcut {
        shortcut: Shortcut::Clear,
        control: Control::Clear,
        key: Key::C,
        letter: 'C',
    },
    ShiftShortcut {
        shortcut: Shortcut::Randomise,
        control: Control::Randomise,
        key: Key::R,
        letter: 'R',
    },
    ShiftShortcut {
        shortcut: Shortcut::Grid,
        control: Control::Grid,
        key: Key::I,
        letter: 'I',
    },
    ShiftShortcut {
        shortcut: Shortcut::Reverse,
        control: Control::Reverse,
        key: Key::V,
        letter: 'V',
    },
    ShiftShortcut {
        shortcut: Shortcut::Learn,
        control: Control::Learn,
        key: Key::L,
        letter: 'L',
    },
    ShiftShortcut {
        shortcut: Shortcut::Banks,
        control: Control::Banks,
        key: Key::B,
        letter: 'B',
    },
    ShiftShortcut {
        shortcut: Shortcut::Step,
        control: Control::Step,
        key: Key::P,
        letter: 'P',
    },
    ShiftShortcut {
        shortcut: Shortcut::Roll,
        control: Control::Roll,
        key: Key::O,
        letter: 'O',
    },
    ShiftShortcut {
        shortcut: Shortcut::Mix,
        control: Control::Mix,
        key: Key::M,
        letter: 'M',
    },
];

/// The Shift-held letter for a face button, if the button has a Shift shortcut. Derived from [`SHIFT_SHORTCUTS`] so the
/// underline and the key handler cannot drift.
pub fn shift_mnemonic(control: Control) -> Option<char> {
    SHIFT_SHORTCUTS
        .iter()
        .find(|entry| entry.control == control)
        .map(|entry| entry.letter)
}

/// Which shortcut a key press means. `shift` is the rack's and the face's Shift chords; `ctrl` claims `Ctrl+S` and the
/// `Ctrl+digit` device keys are handled beside this. The plain arrows are the face's — the step, the note, the voice — so
/// they mean nothing to the transport.
pub fn shortcut_for(key: Key, shift: bool, ctrl: bool) -> Option<Shortcut> {
    if shift && !ctrl {
        if let Some(entry) = SHIFT_SHORTCUTS.iter().find(|entry| entry.key == key) {
            return Some(entry.shortcut);
        }
    }
    match (key, shift, ctrl) {
        (Key::Space, _, _) => Some(Shortcut::PlayStop),
        // The deck's three unwired keys still answer, because a key that does nothing reads as broken.
        (Key::Comma, false, false) => Some(Shortcut::SeekBack),
        (Key::Period, false, false) => Some(Shortcut::SeekForward),
        (Key::R, false, false) => Some(Shortcut::Record),
        (Key::ArrowUp, true, false) => Some(Shortcut::TempoUp),
        (Key::ArrowDown, true, false) => Some(Shortcut::TempoDown),
        (Key::ArrowRight, true, false) => Some(Shortcut::NextPattern),
        (Key::ArrowLeft, true, false) => Some(Shortcut::PrevPattern),
        (Key::F1, _, _) => Some(Shortcut::ToggleHelp),
        (Key::F2, _, _) => Some(Shortcut::ToggleSettings),
        (Key::F3, _, _) => Some(Shortcut::ToggleDeviceCard),
        (Key::Questionmark, true, false) => Some(Shortcut::ToggleHelp),
        (Key::S, false, true) => Some(Shortcut::Save),
        _ => None,
    }
}

/// Copy the live pattern back into the slot it came from. `SharedState` holds the pattern being edited and the
/// bank holds the saved copies, so without this a pattern loses every edit the moment the selection moves.
fn stash_current(state: &SharedState, bank: &mut PatternBank) {
    let current = bank.current();
    bank.replace(current, *state.pattern());
}

/// Carry out a shortcut. Returns true when shared state changed.
///
/// Pattern moves push the new pattern into `SharedState`, exactly as the panel's pattern switch does.
/// `ToggleHelp` changes no shared state — the panel owns whether the card is showing — so it reports false.
/// Move the bank to `index` and hand the engine that pattern.
///
/// One path for the keyboard, the panel and a learned controller: the slot being edited is copied back into the bank
/// first, so a controller cannot leave the bank and the engine disagreeing about what is playing.
pub fn select_pattern(state: &SharedState, bank: &mut PatternBank, index: usize) {
    stash_current(state, bank);
    bank.select(index % TOTAL_PATTERNS);
    state.set_pattern(Arc::new(*bank.current_pattern()));
    state.set_pattern_index(bank.current());
}

pub fn apply(shortcut: Shortcut, state: &SharedState, bank: &mut PatternBank) -> bool {
    match shortcut {
        // The transport belongs to the rack, so these are requests the panel records and `main` drains; nothing here
        // may write one device's atomic, or the next fan-out would undo it.
        Shortcut::PlayStop
        | Shortcut::SeekBack
        | Shortcut::SeekForward
        | Shortcut::Record
        | Shortcut::TempoUp
        | Shortcut::TempoDown => false,
        Shortcut::NextPattern => {
            select_pattern(state, bank, (bank.current() + 1) % TOTAL_PATTERNS);
            true
        }
        Shortcut::PrevPattern => {
            select_pattern(
                state,
                bank,
                (bank.current() + TOTAL_PATTERNS - 1) % TOTAL_PATTERNS,
            );
            true
        }
        // Panel-owned shortcuts are applied in `dispatch`; nothing here touches shared state.
        Shortcut::ToggleHelp
        | Shortcut::ToggleSettings
        | Shortcut::ToggleDeviceCard
        | Shortcut::Clear
        | Shortcut::Randomise
        | Shortcut::Grid
        | Shortcut::Reverse
        | Shortcut::Learn
        | Shortcut::Banks
        | Shortcut::Step
        | Shortcut::Roll
        | Shortcut::Mix
        | Shortcut::Save => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::pattern::Step;
    use acid_core::pitch::Pitch;

    #[test]
    fn the_transport_shortcuts_write_no_device_state() {
        // The rack owns the transport, and `dispatch` turns these three into requests. A `apply` that wrote one device's
        // atomic would be undone by the next fan-out, so it must not write anything at all.
        let s = SharedState::new();
        let mut bank = PatternBank::factory();
        let before = s.tempo_bpm.get();

        assert_eq!(
            shortcut_for(Key::Space, false, false),
            Some(Shortcut::PlayStop)
        );
        assert!(!apply(Shortcut::PlayStop, &s, &mut bank));
        assert!(!s.is_playing(), "apply must not start the transport");
        assert!(!apply(Shortcut::TempoUp, &s, &mut bank));
        assert!(!apply(Shortcut::TempoDown, &s, &mut bank));
        assert_eq!(s.tempo_bpm.get(), before, "apply must not move the tempo");
    }

    #[test]
    fn pattern_selection_wraps_at_both_ends() {
        let s = SharedState::new();
        let mut bank = PatternBank::factory();
        bank.select(0);
        apply(Shortcut::PrevPattern, &s, &mut bank);
        assert_eq!(bank.current(), 63);
        apply(Shortcut::NextPattern, &s, &mut bank);
        assert_eq!(bank.current(), 0);
    }

    #[test]
    fn switching_away_and_back_keeps_the_edits_you_made() {
        // The bank holds the saved copies; `SharedState` holds the live pattern. Moving the selection used to
        // re-publish the stale bank copy, so the pattern lost every edit on the way out.
        let s = SharedState::new();
        let mut bank = PatternBank::factory();
        bank.select(0);
        s.set_pattern(Arc::new(*bank.current_pattern()));
        s.set_step(0, Step::note(Pitch::E, 1));

        apply(Shortcut::NextPattern, &s, &mut bank);
        apply(Shortcut::PrevPattern, &s, &mut bank);

        let back = s.pattern();
        assert_eq!(
            (back.steps[0].pitch, back.steps[0].octave_offset),
            (Pitch::E, 1)
        );
    }

    #[test]
    fn a_pattern_you_switch_to_is_its_own_and_not_the_one_you_left() {
        let s = SharedState::new();
        let mut bank = PatternBank::factory();
        bank.select(0);
        s.set_pattern(Arc::new(*bank.current_pattern()));
        let untouched = *bank.get(1);
        s.set_step(0, Step::note(Pitch::E, 1));

        apply(Shortcut::NextPattern, &s, &mut bank);

        assert_eq!(
            *s.pattern(),
            untouched,
            "the edit must not leak into the pattern you moved to"
        );
        assert_eq!(
            bank.get(0).steps[0].pitch,
            Pitch::E,
            "and must be kept in the pattern you left"
        );
    }

    #[test]
    fn help_is_reachable_by_f1_and_by_question_mark() {
        assert_eq!(
            shortcut_for(Key::F1, false, false),
            Some(Shortcut::ToggleHelp)
        );
        assert_eq!(
            shortcut_for(Key::Questionmark, true, false),
            Some(Shortcut::ToggleHelp)
        );
        assert_eq!(shortcut_for(Key::B, false, false), None);
    }

    #[test]
    fn the_arrows_split_at_the_modifier() {
        // `shift` is the rack's: the pattern on `left` / `right` and the tempo on `up` / `down`. The plain arrows belong to the
        // face — the step, the note, the voice — so the transport never sees them.
        assert_eq!(
            shortcut_for(Key::ArrowUp, true, false),
            Some(Shortcut::TempoUp)
        );
        assert_eq!(
            shortcut_for(Key::ArrowDown, true, false),
            Some(Shortcut::TempoDown)
        );
        assert_eq!(shortcut_for(Key::ArrowUp, false, false), None);
        assert_eq!(shortcut_for(Key::ArrowDown, false, false), None);
        assert_eq!(
            shortcut_for(Key::ArrowRight, true, false),
            Some(Shortcut::NextPattern)
        );
        assert_eq!(
            shortcut_for(Key::ArrowLeft, true, false),
            Some(Shortcut::PrevPattern)
        );
        assert_eq!(shortcut_for(Key::ArrowRight, false, false), None);
        assert_eq!(shortcut_for(Key::ArrowLeft, false, false), None);
    }

    #[test]
    fn a_deck_shortcut_names_the_key_the_deck_draws() {
        // The press and the key are one thing: the shortcut carries no notice of its own, it asks the key the panel draws.
        // A sentence repeated per shortcut would be a second copy of what `ui::tape` already says.
        assert_eq!(Shortcut::SeekBack.tape_key(), Some(TapeKey::Back));
        assert_eq!(Shortcut::SeekForward.tape_key(), Some(TapeKey::Forward));
        assert_eq!(Shortcut::Record.tape_key(), Some(TapeKey::Record));
        assert_eq!(Shortcut::PlayStop.tape_key(), None);
        assert_eq!(Shortcut::ToggleHelp.tape_key(), None);
    }

    #[test]
    fn the_shift_letters_are_disjoint_from_the_note_and_octave_keys() {
        let notes = [
            Key::A,
            Key::W,
            Key::S,
            Key::E,
            Key::D,
            Key::F,
            Key::T,
            Key::G,
            Key::Y,
            Key::H,
            Key::U,
            Key::J,
            Key::K,
        ];
        let mut keys = Vec::new();
        let mut letters = Vec::new();
        let mut shortcuts = Vec::new();
        for entry in SHIFT_SHORTCUTS {
            assert!(
                !notes.contains(&entry.key),
                "{:?} is a musical note key",
                entry.key
            );
            assert!(
                !matches!(entry.key, Key::Z | Key::X),
                "{:?} is an octave key",
                entry.key
            );
            assert!(!keys.contains(&entry.key), "two shortcuts share a key");
            assert!(
                !letters.contains(&entry.letter),
                "two shortcuts share a letter"
            );
            assert!(
                !shortcuts.contains(&entry.shortcut),
                "one shortcut has two Shift chords"
            );
            keys.push(entry.key);
            letters.push(entry.letter);
            shortcuts.push(entry.shortcut);
            assert_eq!(shortcut_for(entry.key, true, false), Some(entry.shortcut));
            assert_eq!(shift_mnemonic(entry.control), Some(entry.letter));
            assert!(
                entry.control.tip().title.contains(entry.letter),
                "{:?} is not in the label {:?}",
                entry.letter,
                entry.control.tip().title
            );
            if entry.key == Key::R {
                assert_eq!(
                    shortcut_for(entry.key, false, false),
                    Some(Shortcut::Record),
                    "plain R is the deck's RECORD key"
                );
            } else {
                assert_eq!(
                    shortcut_for(entry.key, false, false),
                    None,
                    "plain {:?} must stay unclaimed",
                    entry.key
                );
            }
        }
        for key in notes {
            assert_eq!(
                shortcut_for(key, true, false),
                None,
                "{key:?} is a note key, not a shortcut"
            );
        }
        for key in [Key::Z, Key::X] {
            assert_eq!(
                shortcut_for(key, true, false),
                None,
                "{key:?} is an octave key, not a shortcut"
            );
        }
        assert_eq!(shortcut_for(Key::S, false, true), Some(Shortcut::Save));
        assert_eq!(shortcut_for(Key::S, false, false), None);
        assert_eq!(shortcut_for(Key::S, true, false), None);
        assert_eq!(
            shift_mnemonic(Control::Save),
            None,
            "SAVE has no Shift letter"
        );
    }
}
