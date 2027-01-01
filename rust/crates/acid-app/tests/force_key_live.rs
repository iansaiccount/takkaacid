//! Played-note snapping with KEY on: live notes, step and roll entry, release by raw origin, and the drums/CHOPPER
//! exceptions.

use std::sync::Arc;

use acid_app::device::DeviceKind;
use acid_app::midi::message::{MidiEvent, handle};
use acid_app::song_key::{KeyMode, SongKey};
use acid_core::drums::Drum;
use acid_core::pattern::Pattern;
use acid_core::pitch::Pitch;
use eframe::egui::{Context, Key, Modifiers};

mod common;
use common::*;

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

fn note_on(shared: &acid_app::state::SharedState, note: u8, velocity: u8) {
    assert!(handle(
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity,
        },
        shared
    ));
}

fn note_off(shared: &acid_app::state::SharedState, note: u8) {
    assert!(handle(MidiEvent::NoteOff { channel: 0, note }, shared));
}

#[test]
fn the_computer_keyboard_auditions_the_snapped_note_and_releases_it() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::W, Modifiers::default())],
    );
    assert_eq!(
        shared.notes.last(),
        Some(33),
        "W is C# (MIDI 34), snapped to the C key's MIDI 33"
    );
    let event = shared.record_events.pop().expect("the press is recorded");
    assert_eq!(
        (event.note, event.on),
        (33, true),
        "the record event carries the played note"
    );

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::W, Modifiers::default())],
    );
    assert!(
        shared.notes.is_empty(),
        "releasing the raw key releases the snapped note"
    );
    let event = shared.record_events.pop().expect("the release is recorded");
    assert_eq!((event.note, event.on), (33, false));

    shared.set_force_key(false);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_press(Key::W, Modifiers::default())],
    );
    assert_eq!(
        shared.notes.last(),
        Some(34),
        "with KEY off W plays its unsnapped MIDI 34"
    );
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::W, Modifiers::default())],
    );
    assert!(shared.notes.is_empty());
}

#[test]
fn mono_step_entry_writes_the_snapped_note() {
    for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
        let ctx = Context::default();
        let (mut panel, shared) = face(kind);
        shared.set_song_key(Some(c_major()));
        shared.set_force_key(true);
        run_on(&ctx, &mut panel, &shared, vec![]);
        panel.step_mode = true;

        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::W, Modifiers::default())],
        );
        assert!(
            shared.notes.is_empty(),
            "{kind:?}: a step edit does not audition"
        );
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::W, Modifiers::default())],
        );

        let step = shared.pattern().steps[0];
        assert!(step.on, "{kind:?}: the note landed on step 1");
        assert_eq!(
            step.midi(),
            33,
            "{kind:?}: W (C#) is written as the snapped C"
        );
    }
}

#[test]
fn roll_step_entry_writes_the_snapped_note_and_commits_on_raw_key_release() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::PolySampler);
    shared.set_pattern(Arc::new(Pattern::empty()));
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.roll = true;
    panel.step_mode = true;
    panel.selected = 1;
    run_on(&ctx, &mut panel, &shared, vec![]);

    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::W, shift)]);
    assert!(panel.roll_entry.is_some(), "the chord is pending");
    assert_eq!(
        shared.pattern().note_count(),
        0,
        "the roll writes only after the last release"
    );

    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::W, Modifiers::default())],
    );
    let note = *shared
        .pattern()
        .notes()
        .next()
        .expect("the raw release commits the chord");
    assert_eq!(
        (note.start, note.midi()),
        (1, 33),
        "the pending note is the snapped C"
    );
}

#[test]
fn a_midi_waiting_note_writes_the_snapped_pitch_in_step_mode() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.step_mode = true;

    note_on(&shared, 61, 100);
    assert_eq!(shared.notes.last(), Some(60), "the live note snapped");
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[0];
    assert!(step.on);
    assert_eq!(step.midi(), 60, "MIDI 61 (C#) writes the snapped C, not 61");
    assert_eq!(step.velocity, 100, "the velocity is preserved");
    assert_eq!(panel.selected, 1, "step mode walked on");

    note_off(&shared, 61);
    assert!(shared.notes.is_empty());
}

#[test]
fn a_key_change_between_queue_push_and_panel_drain_still_places_the_played_pitch() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Acid);
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.step_mode = true;

    // The MIDI thread snaps C#4 to C4 under C MAJ and queues both pitches.
    note_on(&shared, 61, 100);
    assert_eq!(
        shared.waiting.len(),
        1,
        "the note waits for the panel drain"
    );
    // The song key moves to D MAJ — where raw 61 is in key — before the panel drains. The queued played pitch is what
    // lands, not a fresh snap at drain time.
    shared.set_song_key(Some(d_major()));
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[0];
    assert!(step.on);
    assert_eq!(
        step.midi(),
        60,
        "the queued played note C4 is placed, not D MAJ's 61"
    );
    note_off(&shared, 61);
    assert!(shared.notes.is_empty());
}

#[test]
fn changing_key_or_disabling_key_releases_a_held_computer_note_cleanly() {
    let ctx = Context::default();
    for change_key in [true, false] {
        let (mut panel, shared) = face(DeviceKind::Acid);
        shared.set_song_key(Some(c_major()));
        shared.set_force_key(true);
        run_on(&ctx, &mut panel, &shared, vec![]);
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_press(Key::W, Modifiers::default())],
        );
        assert_eq!(shared.notes.last(), Some(33));
        shared.record_events.clear();

        if change_key {
            shared.set_song_key(Some(d_major()));
        } else {
            shared.set_force_key(false);
        }
        run_on(
            &ctx,
            &mut panel,
            &shared,
            vec![key_release(Key::W, Modifiers::default())],
        );
        assert!(
            shared.notes.is_empty(),
            "change_key={change_key}: releasing the raw key clears the played note"
        );
        let event = shared.record_events.pop().expect("the release is recorded");
        assert_eq!(
            (event.note, event.on),
            (33, false),
            "change_key={change_key}: the release records the played note"
        );
    }
}

#[test]
fn the_preview_audition_snaps_and_releases_by_its_raw_note() {
    let (mut panel, shared) = face(DeviceKind::Acid);
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);

    panel.play_preview(&shared, "C#4");
    assert_eq!(
        shared.notes.last(),
        Some(60),
        "previewing C#4 plays the snapped C4"
    );
    panel.release_preview(&shared);
    assert!(shared.notes.is_empty(), "the raw note releases the slot");

    panel.play_preview_midi(&shared, 66);
    assert_eq!(shared.notes.last(), Some(65), "F#4 snaps to F4");
    panel.release_preview(&shared);
    assert!(shared.notes.is_empty());
}

#[test]
fn a_drum_gm_step_entry_is_not_snapped() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Drums);
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.step_mode = true;
    panel.selected = 2;

    // 39 is Clap; C Major would snap an out-of-key 39 down to 38 (Snare).
    note_on(&shared, 39, 110);
    assert_eq!(
        shared.notes.last(),
        Some(39),
        "a GM drum note keeps its own number"
    );
    run_on(&ctx, &mut panel, &shared, vec![]);

    let step = shared.pattern().steps[2];
    assert!(step.is_hit(Drum::Clap), "39 writes Clap");
    assert!(!step.is_hit(Drum::Snare), "39 was not snapped to 38");

    note_off(&shared, 39);
}

#[test]
fn chopper_slices_are_not_snapped() {
    let ctx = Context::default();
    let (mut panel, shared) = face(DeviceKind::Chopper);
    shared.set_pattern(Arc::new(Pattern::empty()));
    shared.set_song_key(Some(c_major()));
    shared.set_force_key(true);
    run_on(&ctx, &mut panel, &shared, vec![]);
    panel.roll = true;
    panel.step_mode = true;
    panel.selected = 0;
    run_on(&ctx, &mut panel, &shared, vec![]);

    // A live slice note stays raw: 37 is slice 1, while C Major would snap it to 36 (slice 0).
    note_on(&shared, 37, 100);
    assert_eq!(
        shared.notes.last(),
        Some(37),
        "CHOPPER live slice 1 is not snapped"
    );
    note_off(&shared, 37);
    assert!(shared.notes.is_empty());

    // MIDI roll step entry writes slice 1 (MIDI 37).
    note_on(&shared, 37, 100);
    run_on(&ctx, &mut panel, &shared, vec![]);
    note_off(&shared, 37);
    run_on(&ctx, &mut panel, &shared, vec![]);
    let notes: Vec<_> = shared.pattern().notes().copied().collect();
    let note = notes
        .iter()
        .find(|note| note.start == 0)
        .expect("the slice note lands on column 0");
    assert_eq!(note.midi(), 37, "MIDI 37 stays slice 1");
    assert_eq!(panel.selected, 1, "step mode walks after the release");

    // Computer-keyboard roll entry also writes the raw slice: D is MIDI 37 at octave 0.
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    run_on(&ctx, &mut panel, &shared, vec![key_press(Key::D, shift)]);
    run_on(
        &ctx,
        &mut panel,
        &shared,
        vec![key_release(Key::D, Modifiers::default())],
    );
    let notes: Vec<_> = shared.pattern().notes().copied().collect();
    let note = notes
        .iter()
        .find(|note| note.start == 1)
        .expect("the keyboard slice note lands on column 1");
    assert_eq!(note.midi(), 37, "keyboard D writes slice 1, not slice 0");
}

/// A locked keyboard chain maps each device by its own `KEY` flag: the device with KEY on plays the snapped note and
/// the device with KEY off plays the raw one, and releasing the raw key clears both origins.
#[test]
fn a_locked_keyboard_chain_maps_each_device_by_its_own_key_flag() {
    use acid_app::device::Scheme;
    use acid_app::song::SongRuntime;
    use acid_app::state::AtomicF32;
    use acid_app::state::SharedState;
    use acid_app::ui::PanelState;
    use acid_app::ui::strip::StripCell;

    let song = SongRuntime::new();
    let tempo = Arc::new(AtomicF32::new(130.0));
    let first =
        SharedState::with_tempo_song_for(DeviceKind::Acid, Arc::clone(&tempo), Arc::clone(&song));
    let second = SharedState::with_tempo_song_for(DeviceKind::Acid, Arc::clone(&tempo), song);
    first.set_song_key(Some(c_major()));
    first.set_force_key(true);
    assert!(first.force_key_active(), "the first device follows the key");
    assert!(
        !second.force_key_active(),
        "the second device has its own KEY toggle off"
    );

    let cell = |number: usize| StripCell {
        name: format!("ACID {number}"),
        kind: DeviceKind::Acid,
        number,
        scheme: Scheme::Black,
        running: false,
        muted: false,
        key_locked: true,
        auto_locked: false,
    };
    let mut panel = PanelState {
        strip: acid_app::ui::strip::Strip {
            cells: vec![cell(1), cell(2)],
            selected: 0,
        },
        states: vec![Arc::clone(&first), Arc::clone(&second)],
        ..PanelState::default()
    };
    panel.performance.set_keyboard_locks(vec![1, 2]);

    let ctx = Context::default();
    run_on(&ctx, &mut panel, &first, vec![]);
    run_on(
        &ctx,
        &mut panel,
        &first,
        vec![key_press(Key::W, Modifiers::default())],
    );
    assert_eq!(
        first.notes.last(),
        Some(33),
        "KEY on: W (C#) plays the snapped C"
    );
    assert_eq!(second.notes.last(), Some(34), "KEY off: W plays the raw C#");
    let event = first
        .record_events
        .pop()
        .expect("the KEY-on device records its press");
    assert_eq!((event.note, event.on), (33, true));
    let event = second
        .record_events
        .pop()
        .expect("the KEY-off device records its press");
    assert_eq!((event.note, event.on), (34, true));

    run_on(
        &ctx,
        &mut panel,
        &first,
        vec![key_release(Key::W, Modifiers::default())],
    );
    assert!(
        first.notes.is_empty(),
        "the raw W release clears the snapped note by its origin"
    );
    assert!(
        second.notes.is_empty(),
        "the raw W release clears the unsnapped note too"
    );
    let event = first
        .record_events
        .pop()
        .expect("the KEY-on device records its release");
    assert_eq!((event.note, event.on), (33, false));
    let event = second
        .record_events
        .pop()
        .expect("the KEY-off device records its release");
    assert_eq!((event.note, event.on), (34, false));
}
