//! Turning MIDI bytes into events, and events into shared state.
//!
//! Parsing is total: any byte sequence yields an event or `None`, never a panic. Handling only ever writes
//! atomics, because it runs on the MIDI thread.

use std::sync::atomic::Ordering;

use acid_core::pitch::midi_to_hz;

use crate::state::SharedState;

/// Velocity at or above this counts as an accent.
pub const ACCENT_VELOCITY: u8 = 100;

/// What an incoming MIDI message means.
///
/// The channel travels with every channel message, because routing is per device: a device may be told to listen to one
/// channel and not the others, so the channel is part of what the message *is*, not something the reader can throw away.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum MidiEvent {
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8 },
    ControlChange { channel: u8, cc: u8, value: u8 },
    Clock,
    Start,
    Stop,
    Continue,
}

impl MidiEvent {
    /// The channel this arrived on, `0..=15`, or `None` for the four real-time bytes.
    pub fn channel(&self) -> Option<u8> {
        match *self {
            MidiEvent::NoteOn { channel, .. }
            | MidiEvent::NoteOff { channel, .. }
            | MidiEvent::ControlChange { channel, .. } => Some(channel),
            MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => None,
        }
    }

    /// Whether this message can start or stop a note. The routing asks this, because a device may be told to answer
    /// controllers and not to play.
    pub fn carries_notes(&self) -> bool {
        match *self {
            MidiEvent::NoteOn { .. } | MidiEvent::NoteOff { .. } => true,
            MidiEvent::ControlChange { .. }
            | MidiEvent::Clock
            | MidiEvent::Start
            | MidiEvent::Stop
            | MidiEvent::Continue => false,
        }
    }

    /// Whether this message should wake an idle panel: notes and controllers can sound or move a face control (a mapped
    /// trigger or audition), while the clock and transport bytes stay silent so a steady MIDI clock does not repaint.
    pub fn wakes_panel(&self) -> bool {
        match *self {
            MidiEvent::NoteOn { .. }
            | MidiEvent::NoteOff { .. }
            | MidiEvent::ControlChange { .. } => true,
            MidiEvent::Clock | MidiEvent::Start | MidiEvent::Stop | MidiEvent::Continue => false,
        }
    }
}

/// Decode one MIDI message. Anything that is not a channel message we act on, or one of the four transport
/// bytes, is `None` — including running status, sysex and the other real-time bytes.
pub fn parse(bytes: &[u8]) -> Option<MidiEvent> {
    match *bytes {
        [0xF8] => Some(MidiEvent::Clock),
        [0xFA] => Some(MidiEvent::Start),
        [0xFB] => Some(MidiEvent::Continue),
        [0xFC] => Some(MidiEvent::Stop),
        [status, note, velocity] if status & 0xF0 == 0x90 => Some(MidiEvent::NoteOn {
            channel: status & 0x0F,
            note,
            velocity,
        }),
        [status, note, _] if status & 0xF0 == 0x80 => Some(MidiEvent::NoteOff {
            channel: status & 0x0F,
            note,
        }),
        [status, cc, value] if status & 0xF0 == 0xB0 => Some(MidiEvent::ControlChange {
            channel: status & 0x0F,
            cc,
            value,
        }),
        _ => None,
    }
}

/// A hard hit: velocity at or above [`ACCENT_VELOCITY`].
pub fn is_accent(velocity: u8) -> bool {
    velocity >= ACCENT_VELOCITY
}

/// The frequency a keyboard note plays.
///
/// Exactly the note's own frequency, so the audition and the step it writes agree: the panel stores a note as the pair
/// whose frequency is the same, so playing a key and hearing it back from the sequencer must not differ by an octave.
/// (This used to transpose down by one, which made the audition disagree with the step it was about to write.)
pub fn note_hz(note: u8) -> f32 {
    midi_to_hz(f32::from(note))
}

/// The concert name of a MIDI note, `C4` for 60.
///
/// This is what a keyboard's own labels mean, so it is what a player compares against: the app's own names come from its
/// instrument register (`--midi-map` prints both side by side).
pub fn concert_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(note) / 12 - 1;
    format!("{}{octave}", NAMES[usize::from(note) % 12])
}

/// Apply an event to one device's shared state. Returns true when something changed, so callers can skip work.
///
/// Only atomics are written: this runs on the MIDI thread. The channel is not this function's business — the routing has
/// already decided that this device is the one being addressed.
pub fn handle(event: MidiEvent, state: &SharedState) -> bool {
    match event {
        // A note-on with zero velocity is the running-status way of saying note off.
        MidiEvent::NoteOff { note, .. }
        | MidiEvent::NoteOn {
            note, velocity: 0, ..
        } => {
            state.mark_midi_input();
            // The raw note is the origin: look up what it actually played before clearing the slot, so a song key
            // changed (or KEY turned off) while the note was held still releases it and records the played note.
            let played = state
                .notes
                .played_for_origin(note)
                .unwrap_or_else(|| state.snap_note(note));
            state.notes.release(note);
            state.waiting.push_release(note);
            state.record_events.push(crate::notes::RecordEvent {
                note: played,
                velocity: 0,
                on: false,
                tick: state.record_tick(),
            });
            true
        }
        MidiEvent::NoteOn { note, velocity, .. } => {
            state.mark_midi_input();
            let played = state.snap_note(note);
            crate::trace::note("midi in", || {
                format!("note {note} velocity {velocity} -> played {played}")
            });
            state
                .midi_velocity
                .store(u32::from(velocity), Ordering::Relaxed);
            state
                .midi_accent
                .store(is_accent(velocity), Ordering::Relaxed);
            // `Release` inside `press` and `Acquire` on the audio thread's read: the velocity and accent written above must
            // be visible before the note that says "play this one". Without it the audio thread can start the previous
            // note's pitch.
            // The panel decides whether this is an audition or a note for the selected step (step mode, or shift
            // held): the MIDI thread only says that a note arrived, which one, and how hard it was struck.
            state
                .notes
                .press_with_velocity_mapped(note, played, velocity);
            state.waiting.push_mapped(note, played, velocity);
            state.record_events.push(crate::notes::RecordEvent {
                note: played,
                velocity,
                on: true,
                tick: state.record_tick(),
            });
            true
        }
        MidiEvent::ControlChange { .. }
        | MidiEvent::Clock
        | MidiEvent::Start
        | MidiEvent::Stop
        | MidiEvent::Continue => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_key::{KeyMode, SongKey};
    use acid_core::pitch::Pitch;

    fn c_major() -> SongKey {
        SongKey {
            root: Pitch::C,
            mode: KeyMode::Major,
        }
    }

    fn d_major() -> SongKey {
        SongKey {
            root: Pitch::D,
            mode: KeyMode::Major,
        }
    }

    #[test]
    fn concert_names_are_the_ones_printed_on_a_keyboard() {
        assert_eq!(concert_name(60), "C4", "middle C");
        assert_eq!(concert_name(69), "A4", "the tuning reference");
        assert_eq!(concert_name(36), "C2");
        assert_eq!(concert_name(61), "C#4");
        assert_eq!(concert_name(72), "C5");
        assert_eq!(concert_name(0), "C-1");
    }

    #[test]
    fn a_message_carries_the_channel_it_arrived_on() {
        assert_eq!(
            parse(&[0x92, 60, 100]),
            Some(MidiEvent::NoteOn {
                channel: 2,
                note: 60,
                velocity: 100
            })
        );
        assert_eq!(
            parse(&[0x8F, 36, 0]),
            Some(MidiEvent::NoteOff {
                channel: 15,
                note: 36
            })
        );
        assert_eq!(
            parse(&[0xB0, 74, 127]),
            Some(MidiEvent::ControlChange {
                channel: 0,
                cc: 74,
                value: 127
            })
        );
        assert_eq!(
            parse(&[0xF8]).and_then(|event| event.channel()),
            None,
            "clock has no channel"
        );
    }

    #[test]
    fn only_the_two_note_messages_can_carry_notes() {
        assert!(
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 1
            }
            .carries_notes()
        );
        assert!(
            MidiEvent::NoteOff {
                channel: 0,
                note: 60
            }
            .carries_notes()
        );
        assert!(
            !MidiEvent::ControlChange {
                channel: 0,
                cc: 1,
                value: 1
            }
            .carries_notes()
        );
        assert!(!MidiEvent::Clock.carries_notes());
    }

    #[test]
    fn notes_and_controllers_wake_the_panel_while_clock_and_transport_do_not() {
        for event in [
            MidiEvent::NoteOn {
                channel: 0,
                note: 36,
                velocity: 100,
            },
            MidiEvent::NoteOff {
                channel: 0,
                note: 36,
            },
            MidiEvent::ControlChange {
                channel: 0,
                cc: 74,
                value: 127,
            },
        ] {
            assert!(event.wakes_panel(), "{event:?} wakes the panel");
        }
        for event in [
            MidiEvent::Clock,
            MidiEvent::Start,
            MidiEvent::Stop,
            MidiEvent::Continue,
        ] {
            assert!(!event.wakes_panel(), "{event:?} stays silent");
        }
    }

    #[test]
    fn note_on_and_off_parse_on_any_channel() {
        assert_eq!(
            parse(&[0x90, 60, 100]),
            Some(MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100
            })
        );
        assert_eq!(
            parse(&[0x9F, 36, 1]),
            Some(MidiEvent::NoteOn {
                channel: 15,
                note: 36,
                velocity: 1
            })
        );
        assert_eq!(
            parse(&[0x80, 60, 0]),
            Some(MidiEvent::NoteOff {
                channel: 0,
                note: 60
            })
        );
        assert_eq!(
            parse(&[0x8A, 61, 64]),
            Some(MidiEvent::NoteOff {
                channel: 10,
                note: 61
            })
        );
    }

    #[test]
    fn control_clock_and_transport_parse() {
        assert_eq!(
            parse(&[0xB0, 74, 127]),
            Some(MidiEvent::ControlChange {
                channel: 0,
                cc: 74,
                value: 127
            })
        );
        assert_eq!(parse(&[0xF8]), Some(MidiEvent::Clock));
        assert_eq!(parse(&[0xFA]), Some(MidiEvent::Start));
        assert_eq!(parse(&[0xFC]), Some(MidiEvent::Stop));
        assert_eq!(parse(&[0xFE]), None, "active sensing is not interesting");
    }

    #[test]
    fn garbage_never_panics() {
        for a in 0u8..=255 {
            for b in 0u8..=255 {
                let _ = parse(&[a]);
                let _ = parse(&[a, b]);
                let _ = parse(&[a, b, 64]);
                let _ = parse(&[a, 0x90, b, 64]);
            }
        }
    }

    #[test]
    fn velocity_accent_threshold_and_note_mapping() {
        assert!(!is_accent(99));
        assert!(is_accent(100));
        assert!(is_accent(127));
        assert!((note_hz(69) - 440.0).abs() < 0.5, "A4 plays A4");

        // What you hear is what gets written: inside the panel's own range, a note auditions at exactly the frequency of
        // the step it writes (outside it the octave clamps, which is the panel's 3-octave window, not a tone shift).
        // The panel carries three octaves, MIDI 21..=56; above that the octave folds, so the fold is asserted separately.
        for note in 21..=56u8 {
            let (pitch, octave) = crate::ui::edit::from_midi_note(note);
            let step = acid_core::pitch::step_hz(pitch, octave);
            assert!(
                (step - note_hz(note)).abs() < 0.5,
                "note {note} auditions at {} Hz but writes {} Hz",
                note_hz(note),
                step
            );
        }
    }

    #[test]
    fn a_note_event_reaches_the_shared_state() {
        let s = SharedState::new();
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 3,
                note: 45,
                velocity: 120
            },
            &s
        ));
        assert_eq!(s.notes.last(), Some(45));
        assert!(s.midi_accent.load(Ordering::Relaxed));

        assert!(handle(
            MidiEvent::NoteOff {
                channel: 3,
                note: 45
            },
            &s
        ));
        assert!(s.notes.is_empty());
    }

    #[test]
    fn a_midi_note_keeps_its_own_velocity_on_the_note_set() {
        let s = SharedState::new();
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 30
            },
            &s
        ));
        assert_eq!(s.notes.last_with_velocity(), Some((60, 30)));
        assert_eq!(s.notes.velocity(60), Some(30));
        assert!(!s.midi_accent.load(Ordering::Relaxed));

        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 64,
                velocity: 110
            },
            &s
        ));
        assert_eq!(s.notes.last_with_velocity(), Some((64, 110)));
        assert_eq!(
            s.notes.velocity(60),
            Some(30),
            "the first note kept its own"
        );
        assert!(s.midi_accent.load(Ordering::Relaxed));

        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 64
            },
            &s
        ));
        assert_eq!(s.notes.last_with_velocity(), Some((60, 30)));
    }

    #[test]
    fn the_channel_does_not_change_what_a_note_does_to_one_device() {
        let s = SharedState::new();
        // A device has already been told this message is for it, so the channel is not its business.
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 15,
                note: 50,
                velocity: 100
            },
            &s
        ));
        assert_eq!(s.notes.last(), Some(50));
    }

    #[test]
    fn note_on_and_note_off_mark_midi_activity_but_cc_and_clock_do_not() {
        let s = SharedState::new();
        assert_eq!(s.midi_activity(), 0);

        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100
            },
            &s
        ));
        assert_eq!(s.midi_activity(), 1, "note-on marks");

        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 60
            },
            &s
        ));
        assert_eq!(s.midi_activity(), 2, "note-off marks");

        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 62,
                velocity: 0
            },
            &s
        ));
        assert_eq!(
            s.midi_activity(),
            3,
            "zero-velocity note-on marks as an off"
        );

        assert!(!handle(
            MidiEvent::ControlChange {
                channel: 0,
                cc: 74,
                value: 127
            },
            &s
        ));
        assert!(!handle(MidiEvent::Clock, &s));
        assert!(!handle(MidiEvent::Start, &s));
        assert!(!handle(MidiEvent::Stop, &s));
        assert!(!handle(MidiEvent::Continue, &s));
        assert_eq!(s.midi_activity(), 3, "controllers and clock never mark");
    }

    #[test]
    fn a_note_on_and_note_off_both_reach_the_panel_in_order_with_their_kind() {
        let s = SharedState::new();
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 45,
                velocity: 90
            },
            &s
        ));
        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 45
            },
            &s
        ));
        assert_eq!(
            s.waiting.pop(),
            Some(crate::notes::WaitingNote {
                note: 45,
                played: 45,
                velocity: 90,
                on: true
            })
        );
        assert_eq!(
            s.waiting.pop(),
            Some(crate::notes::WaitingNote {
                note: 45,
                played: 45,
                velocity: 0,
                on: false
            })
        );
        assert_eq!(s.waiting.pop(), None);

        // The running-status form reaches the panel the same way.
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 50,
                velocity: 80
            },
            &s
        ));
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 50,
                velocity: 0
            },
            &s
        ));
        assert_eq!(s.waiting.pop().map(|w| (w.note, w.on)), Some((50, true)));
        assert_eq!(s.waiting.pop().map(|w| (w.note, w.on)), Some((50, false)));
    }

    #[test]
    fn note_on_with_zero_velocity_is_a_note_off() {
        let s = SharedState::new();
        handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 50,
                velocity: 100,
            },
            &s,
        );
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 50,
                velocity: 0
            },
            &s
        ));
        assert!(s.notes.is_empty());
    }

    #[test]
    fn a_note_on_snaps_to_the_song_key_and_records_the_played_note() {
        let s = SharedState::new();
        s.set_song_key(Some(c_major()));
        s.set_force_key(true);

        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 61,
                velocity: 100,
            },
            &s
        ));
        assert_eq!(s.notes.last_with_velocity(), Some((60, 100)));
        assert!(
            s.notes.accent(60),
            "the accent is preserved on the played note"
        );
        assert_eq!(s.notes.played_for_origin(61), Some(60));
        assert_eq!(
            s.waiting.pop(),
            Some(crate::notes::WaitingNote {
                note: 61,
                played: 60,
                velocity: 100,
                on: true
            }),
            "the waiting queue keeps the raw note and carries the played pitch"
        );
        let event = s.record_events.pop().expect("a note-on record event");
        assert_eq!((event.note, event.velocity, event.on), (60, 100, true));

        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 61,
            },
            &s
        ));
        assert!(s.notes.is_empty());
        assert_eq!(
            s.waiting.pop(),
            Some(crate::notes::WaitingNote {
                note: 61,
                played: 61,
                velocity: 0,
                on: false
            }),
            "the waiting release keeps the raw note"
        );
        let event = s.record_events.pop().expect("a note-off record event");
        assert_eq!((event.note, event.on), (60, false));
    }

    #[test]
    fn a_mapped_note_off_releases_by_origin_even_if_the_key_changed_or_was_disabled() {
        // The song key moves between note-on and note-off: D major puts raw 61 in key, so looking the note up
        // again would record 61 and strand the played 60.
        let s = SharedState::new();
        s.set_song_key(Some(c_major()));
        s.set_force_key(true);
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 61,
                velocity: 90,
            },
            &s
        ));
        s.record_events.pop();
        s.set_song_key(Some(d_major()));
        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 61,
            },
            &s
        ));
        assert!(s.notes.is_empty(), "the mapped note was released by origin");
        let event = s.record_events.pop().expect("a note-off record event");
        assert_eq!((event.note, event.on), (60, false));

        // KEY toggled off while the note is held: the played note still releases by origin.
        let s = SharedState::new();
        s.set_song_key(Some(c_major()));
        s.set_force_key(true);
        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 61,
                velocity: 90,
            },
            &s
        ));
        s.record_events.pop();
        s.set_force_key(false);
        assert!(handle(
            MidiEvent::NoteOff {
                channel: 0,
                note: 61,
            },
            &s
        ));
        assert!(s.notes.is_empty(), "the mapped note was released by origin");
        let event = s.record_events.pop().expect("a note-off record event");
        assert_eq!((event.note, event.on), (60, false));
    }

    #[test]
    fn with_force_key_off_a_midi_note_stays_unsnapped() {
        let s = SharedState::new();
        s.set_song_key(Some(c_major()));
        assert!(!s.force_key_active());

        assert!(handle(
            MidiEvent::NoteOn {
                channel: 0,
                note: 61,
                velocity: 80,
            },
            &s
        ));
        assert_eq!(s.notes.last(), Some(61));
        assert_eq!(s.notes.played_for_origin(61), Some(61));
        let event = s.record_events.pop().expect("a note-on record event");
        assert_eq!((event.note, event.on), (61, true));
    }
}
