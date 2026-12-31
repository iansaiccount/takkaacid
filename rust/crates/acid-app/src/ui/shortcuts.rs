//! Keyboard shortcuts: transport, tempo and pattern stepping, the face's Shift chords, and the way into the cards.
//!
//! Every shortcut is a pure mapping plus a function that changes shared state, so what a key does is testable
//! without a window. The letter-shortcut table also supplies each button's mnemonic underline while its modifier is held,
//! so the key handler, the Ctrl chords and the face cannot disagree about which letter presses which button.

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
    /// The deck's BACK key: step the song playhead back one bar.
    SeekBack,
    /// The deck's FORWARD key: step the song playhead forward one bar.
    SeekForward,
    /// The deck's RECORD key: arms, cancels or ends a record pass on the song timeline.
    Record,
    /// Toggle the selected device's note record arm.
    ArmNote,
    /// Toggle the selected device's automation record arm.
    ArmAuto,
    /// Pop the last recorded pass (or cancel the pass in flight) from the timeline face.
    UndoRecord,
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
    /// NOW's reroll (the old `RANDOM` button).
    Randomise,
    /// REPEAT RANDOM's live re-roll toggle.
    RepeatRandom,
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
    /// Toggle between the timeline view and the device view.
    Timeline,
    /// Toggle the timeline playback source between PATTERN and SONG.
    TimelineSource,
    /// Toggle the timeline loop region.
    TimelineLoop,
    /// Toggle the timeline's CLIP record target.
    RecordClip,
    /// Toggle the timeline's SONG record target.
    RecordSong,
    /// Cycle the timeline record mode between OVERDUB and REPLACE.
    RecordMode,
    /// Open the selected bar in the machine editor.
    TimelineEdit,
    /// Toggle the timeline's FOLLOW mode.
    TimelineFollow,
    /// Toggle the timeline automation snap.
    TimelineSnap,
    /// Switch the timeline automation record mode between TOUCH and LATCH.
    TimelineAutoMode,
    /// Open the timeline LANE picker.
    TimelineLane,
    /// Toggle the timeline clip-envelope view.
    TimelineClipEnv,
    /// Undo the last timeline or bar edit.
    TimelineUndoEdit,
    /// Split the selected timeline clip.
    TimelineSplit,
    /// Duplicate the selected timeline clip.
    TimelineDuplicate,
    /// Give the selected timeline clip its own copy.
    TimelineMakeUnique,
    /// Capture the selected bar's pattern into the selected device's bank slot.
    TimelineCapture,
    /// Place the selected device's current bank pattern at the selected bar.
    TimelinePlace,
    /// Delete the selected timeline clip.
    TimelineDelete,
}

impl Shortcut {
    /// The deck key this shortcut presses, or `None` for a shortcut the deck knows nothing about.
    ///
    /// The stepping keys are the deck's own: whether they are wired and what they ask for are `ui::tape`'s answers, so
    /// the shortcut says *which key* it is rather than keeping a second copy beside the key's. Space is not here — it
    /// toggles, and a deck key does not.
    pub fn tape_key(self) -> Option<TapeKey> {
        match self {
            Shortcut::SeekBack => Some(TapeKey::Back),
            Shortcut::SeekForward => Some(TapeKey::Forward),
            Shortcut::Record => Some(TapeKey::Record),
            Shortcut::PlayStop
            | Shortcut::UndoRecord
            | Shortcut::ArmNote
            | Shortcut::ArmAuto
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
            | Shortcut::RepeatRandom
            | Shortcut::Save
            | Shortcut::Timeline
            | Shortcut::TimelineSource
            | Shortcut::TimelineLoop
            | Shortcut::RecordClip
            | Shortcut::RecordSong
            | Shortcut::RecordMode
            | Shortcut::TimelineEdit
            | Shortcut::TimelineFollow
            | Shortcut::TimelineSnap
            | Shortcut::TimelineAutoMode
            | Shortcut::TimelineLane
            | Shortcut::TimelineClipEnv
            | Shortcut::TimelineUndoEdit
            | Shortcut::TimelineSplit
            | Shortcut::TimelineDuplicate
            | Shortcut::TimelineMakeUnique
            | Shortcut::TimelineCapture
            | Shortcut::TimelinePlace
            | Shortcut::TimelineDelete => None,
        }
    }
    /// Whether this shortcut belongs to the timeline view: `dispatch` claims these only while that view is open.
    pub fn needs_timeline(self) -> bool {
        matches!(
            self,
            Shortcut::TimelineSource
                | Shortcut::TimelineLoop
                | Shortcut::RecordClip
                | Shortcut::RecordSong
                | Shortcut::RecordMode
                | Shortcut::TimelineEdit
                | Shortcut::TimelineFollow
                | Shortcut::TimelineSnap
                | Shortcut::TimelineAutoMode
                | Shortcut::TimelineLane
                | Shortcut::TimelineClipEnv
                | Shortcut::TimelineUndoEdit
                | Shortcut::TimelineSplit
                | Shortcut::TimelineDuplicate
                | Shortcut::TimelineMakeUnique
                | Shortcut::TimelineCapture
                | Shortcut::TimelinePlace
                | Shortcut::TimelineDelete
        )
    }
}

/// Which modifier a face button's letter shortcut uses.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ShortcutModifier {
    Shift,
    Ctrl,
}

impl ShortcutModifier {
    /// Whether this modifier alone is held: holding both modifiers matches neither chord.
    fn held(self, shift: bool, ctrl: bool) -> bool {
        match self {
            ShortcutModifier::Shift => shift && !ctrl,
            ShortcutModifier::Ctrl => ctrl && !shift,
        }
    }
}

/// One face-button letter shortcut: the key handler and the held-modifier reveal both read this one table.
///
/// `shortcut` is `None` for chords `egui-winit` turns into clipboard events (`Ctrl+C`/`Ctrl+V`) rather than panel keys;
/// those entries still give their button a letter to reveal while Ctrl is held.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct LetterShortcut {
    pub modifier: ShortcutModifier,
    pub shortcut: Option<Shortcut>,
    pub control: Control,
    pub key: Key,
    pub letter: char,
}

/// Every face-button letter chord: the Shift shortcuts in the order the plan lists them, then the Ctrl shortcuts.
/// Every Shift letter is disjoint from the keyboard's note keys (`A W S E D F T G Y H U J K`) and octave keys (`Z`/`X`).
pub const LETTER_SHORTCUTS: [LetterShortcut; 33] = [
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Clear),
        control: Control::Clear,
        key: Key::C,
        letter: 'C',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Randomise),
        control: Control::Randomise,
        key: Key::R,
        letter: 'R',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Grid),
        control: Control::Grid,
        key: Key::I,
        letter: 'I',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Reverse),
        control: Control::Reverse,
        key: Key::V,
        letter: 'V',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Learn),
        control: Control::Learn,
        key: Key::L,
        letter: 'L',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Banks),
        control: Control::Banks,
        key: Key::B,
        letter: 'B',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Step),
        control: Control::Step,
        key: Key::P,
        letter: 'P',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Roll),
        control: Control::Roll,
        key: Key::O,
        letter: 'O',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Mix),
        control: Control::Mix,
        key: Key::M,
        letter: 'M',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::RepeatRandom),
        control: Control::RepeatRandom,
        key: Key::N,
        letter: 'N',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Shift,
        shortcut: Some(Shortcut::Timeline),
        control: Control::Timeline,
        key: Key::Q,
        letter: 'Q',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: None,
        control: Control::Copy,
        key: Key::C,
        letter: 'C',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: None,
        control: Control::Paste,
        key: Key::V,
        letter: 'V',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::Save),
        control: Control::Save,
        key: Key::S,
        letter: 'S',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineSource),
        control: Control::TimelineSource,
        key: Key::P,
        letter: 'P',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineLoop),
        control: Control::TimelineLoop,
        key: Key::L,
        letter: 'L',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::RecordClip),
        control: Control::RecordClip,
        key: Key::I,
        letter: 'I',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::RecordSong),
        control: Control::RecordSong,
        key: Key::O,
        letter: 'O',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::RecordMode),
        control: Control::RecordMode,
        key: Key::R,
        letter: 'R',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::UndoRecord),
        control: Control::UndoRecord,
        key: Key::U,
        letter: 'U',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineEdit),
        control: Control::TimelineEdit,
        key: Key::E,
        letter: 'E',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineFollow),
        control: Control::TimelineFollow,
        key: Key::F,
        letter: 'F',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineSnap),
        control: Control::TimelineSnap,
        key: Key::N,
        letter: 'N',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineAutoMode),
        control: Control::TimelineAutoMode,
        key: Key::H,
        letter: 'H',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineLane),
        control: Control::TimelineAutomation,
        key: Key::A,
        letter: 'A',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineClipEnv),
        control: Control::TimelineClipEnv,
        key: Key::J,
        letter: 'J',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineUndoEdit),
        control: Control::TimelineUndoEdit,
        key: Key::Z,
        letter: 'Z',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineSplit),
        control: Control::TimelineSplit,
        key: Key::T,
        letter: 'T',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineDuplicate),
        control: Control::TimelineDuplicate,
        key: Key::D,
        letter: 'D',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineMakeUnique),
        control: Control::TimelineMakeUnique,
        key: Key::M,
        letter: 'M',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineCapture),
        control: Control::TimelineCapture,
        key: Key::K,
        letter: 'K',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelinePlace),
        control: Control::TimelinePlace,
        key: Key::G,
        letter: 'G',
    },
    LetterShortcut {
        modifier: ShortcutModifier::Ctrl,
        shortcut: Some(Shortcut::TimelineDelete),
        control: Control::TimelineDelete,
        key: Key::B,
        letter: 'B',
    },
];

/// The letter a face button underlines while its shortcut modifier is held: Shift for the Shift chords, Ctrl for
/// `Ctrl+C`/`Ctrl+V`/`Ctrl+S`. Holding both modifiers reveals neither, matching the chords that fire.
pub fn mnemonic(control: Control, shift: bool, ctrl: bool) -> Option<char> {
    LETTER_SHORTCUTS
        .iter()
        .find(|entry| entry.control == control && entry.modifier.held(shift, ctrl))
        .map(|entry| entry.letter)
}

/// Which shortcut a key press means. The letter table carries the Shift chords and `Ctrl+S`; `Ctrl+C`/`Ctrl+V` are
/// clipboard events (`egui-winit` turns them into events, not panel keys). `Ctrl+digit` device keys are handled beside this.
/// The plain arrows are the face's — the step, the note, the voice — so they mean nothing to the transport.
pub fn shortcut_for(key: Key, shift: bool, ctrl: bool) -> Option<Shortcut> {
    for entry in &LETTER_SHORTCUTS {
        if entry.key == key
            && entry.modifier.held(shift, ctrl)
            && let Some(shortcut) = entry.shortcut
        {
            return Some(shortcut);
        }
    }
    match (key, shift, ctrl) {
        (Key::Space, _, _) => Some(Shortcut::PlayStop),
        // The deck's stepping keys step the song playhead by a bar.
        (Key::Comma, false, false) => Some(Shortcut::SeekBack),
        (Key::Period, false, false) => Some(Shortcut::SeekForward),
        (Key::R, false, false) => Some(Shortcut::Record),
        (Key::F9, false, false) => Some(Shortcut::Record),
        (Key::F9, true, false) => Some(Shortcut::ArmNote),
        (Key::F9, true, true) => Some(Shortcut::ArmAuto),
        (Key::Backspace, false, true) => Some(Shortcut::UndoRecord),
        (Key::ArrowUp, true, false) => Some(Shortcut::TempoUp),
        (Key::ArrowDown, true, false) => Some(Shortcut::TempoDown),
        (Key::ArrowRight, true, false) => Some(Shortcut::NextPattern),
        (Key::ArrowLeft, true, false) => Some(Shortcut::PrevPattern),
        (Key::F1, _, _) => Some(Shortcut::ToggleHelp),
        (Key::F2, _, _) => Some(Shortcut::ToggleSettings),
        (Key::F3, _, _) => Some(Shortcut::ToggleDeviceCard),
        (Key::Questionmark, true, false) => Some(Shortcut::ToggleHelp),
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
        | Shortcut::UndoRecord
        | Shortcut::ArmNote
        | Shortcut::ArmAuto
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
        | Shortcut::RepeatRandom
        | Shortcut::Save
        | Shortcut::Timeline
        | Shortcut::TimelineSource
        | Shortcut::TimelineLoop
        | Shortcut::RecordClip
        | Shortcut::RecordSong
        | Shortcut::RecordMode
        | Shortcut::TimelineEdit
        | Shortcut::TimelineFollow
        | Shortcut::TimelineSnap
        | Shortcut::TimelineAutoMode
        | Shortcut::TimelineLane
        | Shortcut::TimelineClipEnv
        | Shortcut::TimelineUndoEdit
        | Shortcut::TimelineSplit
        | Shortcut::TimelineDuplicate
        | Shortcut::TimelineMakeUnique
        | Shortcut::TimelineCapture
        | Shortcut::TimelinePlace
        | Shortcut::TimelineDelete => false,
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
        for entry in LETTER_SHORTCUTS
            .iter()
            .filter(|entry| matches!(entry.modifier, ShortcutModifier::Shift))
        {
            let Some(shortcut) = entry.shortcut else {
                panic!("every Shift chord fires a panel shortcut");
            };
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
                !shortcuts.contains(&shortcut),
                "one shortcut has two Shift chords"
            );
            keys.push(entry.key);
            letters.push(entry.letter);
            shortcuts.push(shortcut);
            assert_eq!(shortcut_for(entry.key, true, false), Some(shortcut));
            assert_eq!(mnemonic(entry.control, true, false), Some(entry.letter));
            // Most captions spell their shortcut letter; `NOW` does not contain `R`, so the face appends it
            // beside the caption while Shift is held (`NOW R`) and the tip title stays just the caption.
            assert!(
                entry.control.tip().title.contains(entry.letter)
                    || (entry.control.tip().title == "NOW" && entry.letter == 'R')
                    || (entry.control.tip().title == "TIMELINE" && entry.letter == 'Q'),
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
        assert_eq!(
            mnemonic(Control::Save, true, false),
            None,
            "SAVE has no Shift letter"
        );
    }

    #[test]
    fn the_ctrl_letters_reveal_only_under_ctrl_and_drive_their_shortcuts() {
        let ctrl: Vec<_> = LETTER_SHORTCUTS
            .iter()
            .filter(|entry| matches!(entry.modifier, ShortcutModifier::Ctrl))
            .collect();
        assert_eq!(
            ctrl.len(),
            22,
            "COPY, PASTE and SAVE plus the nineteen timeline-view chords carry Ctrl letters"
        );
        let mut keys = Vec::new();
        let mut letters = Vec::new();
        let mut shortcuts = Vec::new();
        for entry in ctrl {
            assert!(!keys.contains(&entry.key), "two Ctrl chords share a key");
            assert!(
                !letters.contains(&entry.letter),
                "two Ctrl chords share a letter"
            );
            keys.push(entry.key);
            letters.push(entry.letter);
            if let Some(shortcut) = entry.shortcut {
                assert!(
                    !shortcuts.contains(&shortcut),
                    "one shortcut has two Ctrl chords"
                );
                shortcuts.push(shortcut);
            }
            assert_eq!(mnemonic(entry.control, false, true), Some(entry.letter));
            assert_eq!(
                mnemonic(entry.control, true, false),
                None,
                "{:?} has no Shift letter",
                entry.control
            );
            assert_eq!(
                mnemonic(entry.control, true, true),
                None,
                "{:?} has no chord with both modifiers",
                entry.control
            );
            assert_eq!(shortcut_for(entry.key, false, true), entry.shortcut);
            assert_eq!(shortcut_for(entry.key, true, true), None);
        }
        assert_eq!(shortcut_for(Key::S, false, true), Some(Shortcut::Save));
        assert_eq!(shortcut_for(Key::S, false, false), None);
        assert_eq!(shortcut_for(Key::S, true, false), None);
        assert_eq!(
            shortcut_for(Key::C, false, true),
            None,
            "Ctrl+C is a clipboard event, not a panel key"
        );
        assert_eq!(
            shortcut_for(Key::V, false, true),
            None,
            "Ctrl+V is a clipboard event, not a panel key"
        );
    }
}
