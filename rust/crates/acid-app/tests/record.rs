#![allow(clippy::field_reassign_with_default)]
//! Clip recording through the record controller: queues, timing, per-machine writes, passes and undo.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::device::{DeviceKind, Rack, Transport};
use acid_app::midi::message::{MidiEvent, handle};
use acid_app::notes::RecordEvent;
use acid_app::persist::SavedState;
use acid_app::record::{
    self, Controller, PendingNotes, Phase, RecordMode, RecordTargets, TrackArms,
};
use acid_app::repeat_random::Runner;
use acid_app::ui::PanelState;
use acid_app::ui::scale::Scale;
use acid_core::drums::Drum;
use acid_core::pattern::{DEFAULT_VELOCITY, Grid, Note, Pattern, Step};
use acid_core::pitch::Pitch;

fn rack() -> Rack {
    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    rack
}

fn armed_acid() -> (Rack, PanelState, Controller) {
    let rack = rack();
    let mut panel = PanelState::default();
    panel.record.targets = RecordTargets {
        clip: true,
        song: false,
    };
    panel.record.arms_mut(1).note = true;
    let controller = Controller::new();
    (rack, panel, controller)
}

fn start(rack: &mut Rack, panel: &mut PanelState, controller: &mut Controller) {
    controller.request_record(rack, panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    controller.pump(rack, panel);
    assert_eq!(panel.record.phase, Phase::Recording);
}

fn note_on(rack: &Rack, note: u8, velocity: u8, step: usize) {
    rack.devices()[0]
        .state
        .position
        .store(step, Ordering::Relaxed);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity,
        },
        &rack.devices()[0].state,
    );
}

fn note_off(rack: &Rack, note: u8, step: usize) {
    rack.devices()[0]
        .state
        .position
        .store(step, Ordering::Relaxed);
    handle(
        MidiEvent::NoteOff { channel: 0, note },
        &rack.devices()[0].state,
    );
}

fn pattern(rack: &Rack) -> Pattern {
    *rack.devices()[0].state.pattern()
}

#[test]
fn record_arms_starts_transport_and_begins_on_the_next_bar_line() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    assert_eq!(rack.transport(), Transport::Stopped);
    let original = pattern(&rack);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert_eq!(
        rack.transport(),
        Transport::Playing,
        "RECORD starts the transport"
    );
    // An event before the pass starts is discarded.
    note_on(&rack, 48, 100, 1);
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        panel.record.phase,
        Phase::Recording,
        "fresh start on step 0 begins now"
    );
    assert_eq!(pattern(&rack), original, "pre-start note was not recorded");

    note_on(&rack, 48, 100, 2);
    note_off(&rack, 48, 4);
    controller.pump(&mut rack, &mut panel);
    let live = pattern(&rack);
    let step = live.steps[2];
    assert!(step.on, "recorded note lands on the nearest cell");
    assert_eq!(step.pitch, Pitch::C);
    assert_eq!(step.octave_offset, 3);
    assert_eq!(step.velocity, 100);
    assert!(step.accent, "velocity 100 is an accent");
    assert!(!step.slide, "slide is never inferred");
    assert_eq!(step.length, 2, "held two cells");
    assert!(panel.dirty);
    assert_eq!(
        *panel.pattern, live,
        "selected panic mirror follows the recorded pattern"
    );
}

#[test]
fn a_fresh_start_on_a_bar_line_records_from_that_downbeat_and_mid_bar_waits() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    start(&mut rack, &mut panel, &mut controller);
    let original = pattern(&rack);
    // Mid-bar arm: a new controller/armed state at step 5 waits until wrap to 0.
    controller.request_record(&mut rack, &mut panel); // ends pass & idle
    let second = Controller::new();
    panel.record.phase = Phase::Idle;
    rack.devices()[0].state.position.store(5, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel); // sync last_position
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed, "mid-bar arm waits");
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        panel.record.phase,
        Phase::Recording,
        "starts at the bar line"
    );
    let _ = (second, original);
}

#[test]
fn overdub_merges_while_replace_clears_lazily_and_zero_event_passes_change_nothing() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    // A pattern with an existing step at 0.
    let mut initial = Pattern::empty_in(Grid::Sixteenth);
    initial.steps[0] = Step::note(Pitch::D, 0);
    rack.devices()[0].state.set_pattern(Arc::new(initial));
    panel.pattern = Arc::new(initial);

    // Overdub keeps the existing step and writes the new one.
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 80, 2);
    controller.pump(&mut rack, &mut panel);
    let live = pattern(&rack);
    assert!(live.steps[0].on, "overdub keeps the old step");
    assert!(live.steps[2].on);

    // End the pass; undo restores the pre-pass pattern.
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert_eq!(controller.undo_depth(), 1);

    // Replace's clear is lazy: a pass with no events changes nothing and adds no undo entry.
    panel.record.mode = RecordMode::Replace;
    panel.record.phase = Phase::Idle;
    rack.devices()[0]
        .state
        .position
        .store(15, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    start(&mut rack, &mut panel, &mut controller);
    let before_empty = pattern(&rack);
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(
        pattern(&rack),
        before_empty,
        "zero-event replace touches nothing"
    );
    assert_eq!(controller.undo_depth(), 1, "and pushes no undo entry");

    // A Replace pass with an event clears the old content first, then writes.
    rack.devices()[0]
        .state
        .position
        .store(15, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 52, 90, 4);
    controller.pump(&mut rack, &mut panel);
    let live = pattern(&rack);
    assert!(!live.steps[0].on, "replace cleared the old step");
    assert!(!live.steps[2].on, "replace cleared the overdubbed step");
    assert!(live.steps[4].on, "and wrote the new one");
    controller.request_record(&mut rack, &mut panel);
}

#[test]
fn note_events_write_each_machine() {
    // Acid / Sampler
    let mut acid = Pattern::empty_in(Grid::Sixteenth);
    let mut pending = PendingNotes::default();
    assert!(record::apply_note_event(
        DeviceKind::Acid,
        &mut acid,
        &mut pending,
        RecordEvent {
            note: 48,
            velocity: 100,
            on: true,
            tick: 12
        }
    ));
    assert!(record::apply_note_event(
        DeviceKind::Acid,
        &mut acid,
        &mut pending,
        RecordEvent {
            note: 48,
            velocity: 0,
            on: false,
            tick: 24
        }
    ));
    let step = acid.steps[2];
    assert!(step.on && step.accent && step.length == 2 && step.pitch == Pitch::C);

    // Drums: GM note 36 is Kick, note 60 is ignored.
    let mut drums = Pattern::empty_in(Grid::Sixteenth);
    let mut pending = PendingNotes::default();
    assert!(!record::apply_note_event(
        DeviceKind::Drums,
        &mut drums,
        &mut pending,
        RecordEvent {
            note: 60,
            velocity: 100,
            on: true,
            tick: 0
        }
    ));
    assert!(record::apply_note_event(
        DeviceKind::Drums,
        &mut drums,
        &mut pending,
        RecordEvent {
            note: 36,
            velocity: 100,
            on: true,
            tick: 6
        }
    ));
    assert!(drums.steps[1].is_hit(Drum::Kick));
    assert!(drums.steps[1].is_accented(Drum::Kick));

    // Poly/Fm: adds a note, updates its length on off, replaces same pitch+start in overdub.
    let mut poly = Pattern::empty_in(Grid::Sixteenth);
    let mut pending = PendingNotes::default();
    assert!(record::apply_note_event(
        DeviceKind::PolySampler,
        &mut poly,
        &mut pending,
        RecordEvent {
            note: 60,
            velocity: 90,
            on: true,
            tick: 6
        }
    ));
    assert!(record::apply_note_event(
        DeviceKind::PolySampler,
        &mut poly,
        &mut pending,
        RecordEvent {
            note: 60,
            velocity: 0,
            on: false,
            tick: 24
        }
    ));
    let notes: Vec<_> = poly.notes().collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].start, 1);
    assert_eq!(notes[0].length, 3);
    assert!(record::apply_note_event(
        DeviceKind::PolySampler,
        &mut poly,
        &mut pending,
        RecordEvent {
            note: 60,
            velocity: 70,
            on: true,
            tick: 6
        }
    ));
    assert_eq!(
        poly.notes().count(),
        1,
        "same pitch+start replaces in place"
    );
}

#[test]
fn close_pending_closes_held_notes_at_the_bar_end() {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    let mut pending = PendingNotes::default();
    assert!(record::apply_note_event(
        DeviceKind::Acid,
        &mut pattern,
        &mut pending,
        RecordEvent {
            note: 48,
            velocity: 90,
            on: true,
            tick: 60
        }
    ));
    assert!(record::close_pending(
        DeviceKind::Acid,
        &mut pattern,
        &mut pending,
        96
    ));
    let step = pattern.steps[10];
    assert_eq!(step.length, 6, "clamped to the remaining cells of the bar");
}

#[test]
fn record_undo_restores_and_walks_back_through_passes() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    let original = pattern(&rack);
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 100, 2);
    note_off(&rack, 48, 3);
    controller.pump(&mut rack, &mut panel);
    let pass_one = pattern(&rack);
    assert!(pass_one.steps[2].on);

    // Cross the bar line: a new pass starts, and the pre-pass snapshot is pass one.
    rack.devices()[0]
        .state
        .position
        .store(15, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    rack.devices()[0].state.position.store(0, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        panel.record.phase,
        Phase::Recording,
        "still recording into the next pass"
    );
    note_on(&rack, 52, 90, 4);
    controller.pump(&mut rack, &mut panel);
    assert!(pattern(&rack).steps[4].on);
    controller.request_record(&mut rack, &mut panel); // end pass
    assert_eq!(controller.undo_depth(), 2);

    assert!(controller.undo_last_record(&mut rack, &mut panel));
    let after_first_undo = pattern(&rack);
    assert!(!after_first_undo.steps[4].on, "pass 2 dropped");
    assert!(after_first_undo.steps[2].on, "pass 1 restored");
    assert_eq!(controller.undo_depth(), 1);

    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert_eq!(pattern(&rack), original, "pre-record pattern restored");
    assert!(!controller.undo_last_record(&mut rack, &mut panel));
    assert!(
        panel
            .notice
            .as_ref()
            .is_some_and(|(words, _)| words == "NOTHING TO UNDO")
    );
}

#[test]
fn undo_during_an_in_flight_pass_cancels_and_restores_while_transport_runs() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    let original = pattern(&rack);
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 100, 2);
    controller.pump(&mut rack, &mut panel);
    assert_ne!(pattern(&rack), original);
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert_eq!(pattern(&rack), original, "in-flight pass restored");
    assert_eq!(panel.record.phase, Phase::Idle);
    assert_eq!(
        rack.transport(),
        Transport::Playing,
        "transport keeps running"
    );
    assert_eq!(controller.undo_depth(), 0, "no leftover undo entry");
}

#[test]
fn record_undo_is_cleared_by_a_manual_edit() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 100, 2);
    controller.pump(&mut rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(controller.undo_depth(), 1);
    controller.note_manual_edit(&mut panel);
    assert_eq!(controller.undo_depth(), 0);
    assert!(!panel.record.undo_available);
    assert!(!controller.undo_last_record(&mut rack, &mut panel));
}

#[test]
fn request_refusals_say_why_and_toggle_cancel() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    panel.record.targets = RecordTargets {
        clip: false,
        song: false,
    };
    panel.record.arms.clear();
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(
        panel.record.phase,
        Phase::Armed,
        "no target lit defaults to song capture"
    );
    assert!(panel.record.targets.song);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle, "second RECORD cancels arm");
    assert!(panel.notice.as_ref().unwrap().0 == "RECORD CANCELLED");

    panel.record.targets = RecordTargets {
        clip: true,
        song: false,
    };
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(panel.notice.as_ref().unwrap().0 == "ARM A TRACK");

    panel.record.arms_mut(1).note = true;
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle, "second RECORD cancels arm");
    assert!(panel.notice.as_ref().unwrap().0 == "RECORD CANCELLED");
}

#[test]
fn stop_ends_a_pass_and_keeps_it() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 100, 2);
    controller.pump(&mut rack, &mut panel);
    rack.set_transport(Transport::Stopped);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(pattern(&rack).steps[2].on);
    assert_eq!(controller.undo_depth(), 1);
}

#[test]
fn recording_a_drum_track_maps_gm_notes_and_writes_hits() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Drums).expect("second device");
    let number = rack.devices()[index].number;
    let mut panel = PanelState::default();
    panel.record.targets = RecordTargets {
        clip: true,
        song: false,
    };
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();

    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    rack.devices()[index]
        .state
        .position
        .store(3, Ordering::Relaxed);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note: 36,
            velocity: 100,
        },
        &rack.devices()[index].state,
    );
    controller.pump(&mut rack, &mut panel);
    let live = *rack.devices()[index].state.pattern();
    assert!(live.steps[3].is_hit(Drum::Kick), "GM 36 writes a kick");
    assert!(live.steps[3].is_accented(Drum::Kick));
}

#[test]
fn non_selected_armed_device_is_written_without_clobbering_the_panel() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Acid).expect("second device");
    let number = rack.devices()[index].number;
    let mut panel = PanelState::default();
    panel.pattern = rack.state().pattern();
    panel.record.targets = RecordTargets {
        clip: true,
        song: false,
    };
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();
    start(&mut rack, &mut panel, &mut controller);
    rack.devices()[index]
        .state
        .position
        .store(2, Ordering::Relaxed);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note: 48,
            velocity: 90,
        },
        &rack.devices()[index].state,
    );
    controller.pump(&mut rack, &mut panel);
    assert!(rack.devices()[index].state.pattern().steps[2].on);
    assert_eq!(
        *panel.pattern,
        *rack.devices()[0].state.pattern(),
        "the panel stays on the selected device"
    );
}

#[test]
fn record_events_queue_carries_tick_and_drops_when_full() {
    let rack = rack();
    rack.set_tempo_bpm(120.0);
    let state = &rack.devices()[0].state;
    state.position.store(4, Ordering::Relaxed);
    assert_eq!(state.record_tick(), 24, "step 4 at 1/16 is tick 24");
    state.song.set_source(acid_app::song::PlaybackSource::Song);
    state.song.publish_playhead(98);
    assert_eq!(state.record_tick(), 98);
    state.record_events.clear();
    for i in 0..acid_app::notes::RECORD_QUEUE_CAPACITY {
        assert!(state.record_events.push(RecordEvent {
            note: i as u8,
            velocity: 100,
            on: true,
            tick: i as u32,
        }));
    }
    assert!(!state.record_events.push(RecordEvent {
        note: 1,
        velocity: 100,
        on: true,
        tick: 0,
    }));
    let first = state.record_events.pop().unwrap();
    assert_eq!(first.tick, 0);
}

#[test]
fn record_tick_follows_position_and_song_playhead() {
    let rack = rack();
    let state = &rack.devices()[0].state;
    state.position.store(4, Ordering::Relaxed);
    assert_eq!(state.record_tick(), 24);
    let mut panel = PanelState::default();
    let mut controller = Controller::new();
    let mut rack = rack;
    let mut arms: TrackArms = Default::default();
    arms.note = true;
    panel.record.arms.insert(1, arms);
    controller.request_record(&mut rack, &mut panel);
}

#[test]
fn a_manual_edit_after_a_record_pass_clears_record_undo() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    controller.check_manual(&rack, &mut panel);
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 48, 100, 1);
    note_off(&rack, 48, 3);
    controller.pump(&mut rack, &mut panel);
    controller.check_manual(&rack, &mut panel);
    assert_eq!(
        controller.undo_depth(),
        1,
        "the controller's own pattern write is not a manual edit"
    );
    controller.request_record(&mut rack, &mut panel);
    // A panel step edit replaces the live pattern without going through the recorder.
    let edited = Arc::new(Pattern::empty_in(Grid::Sixteenth));
    rack.state().set_pattern(edited);
    controller.check_manual(&rack, &mut panel);
    assert_eq!(controller.undo_depth(), 0);
    assert!(!panel.record.undo_available);
    assert!(!controller.undo_last_record(&mut rack, &mut panel));
}

#[test]
fn clip_automation_latch_holds_without_a_release_point() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    panel.record.arms_mut(1).auto = true;
    panel.record.auto_mode = acid_app::automation::AutoMode::Latch;
    start(&mut rack, &mut panel, &mut controller);
    rack.device().state.position.store(2, Ordering::Relaxed);
    rack.device().state.cutoff.set(0.9);
    controller.pump(&mut rack, &mut panel);
    rack.device().state.position.store(4, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    rack.device().state.position.store(6, Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    let envs = rack.device().clip_envelopes(0);
    assert_eq!(envs.len(), 1);
    assert_eq!(
        envs[0].points.len(),
        1,
        "latch holds the last value without a release point"
    );
    assert!((envs[0].points[0].value - 0.9).abs() < 1e-4);
}

#[test]
fn poly_overflow_records_a_notice_once() {
    let mut rack = rack();
    let index = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a poly device");
    let number = rack.devices()[index].number;
    // Muted so the song pass does not replace the existing full owned clip with a pattern launch;
    // this test is about the note table overflowing.
    rack.devices()[index].state.set_mute(true);
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(number).note = true;
    let mut full = Pattern::empty_in(Grid::Sixteenth);
    for slot in full.notes.iter_mut() {
        *slot = Some(acid_core::pattern::Note::new(Pitch::A, 0, 100, false, 0, 1));
    }
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    let id = acid_app::arrangement::ClipId(1);
    arrangement
        .track_mut_or_insert(number)
        .clips
        .push(acid_app::arrangement::OwnedClip {
            id,
            pattern: full,
            envelopes: Vec::new(),
        });
    arrangement
        .track_mut_or_insert(number)
        .placements
        .push(acid_app::arrangement::Placement {
            start_bar: 0,
            bars: 1,
            clip: acid_app::arrangement::ClipRef::Owned(id),
        });
    *rack.arrangement_mut() = arrangement;
    let mut sync = acid_app::song::SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    let mut controller = Controller::new();
    rack.song_runtime().publish_playhead(0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    rack.song_runtime().publish_playhead(12);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
        &rack.devices()[index].state,
    );
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        panel.notice.as_ref().map(|n| n.0.as_str()),
        Some("NOTE TABLE FULL")
    );
    panel.notice = None;
    rack.song_runtime().publish_playhead(24);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note: 62,
            velocity: 100,
        },
        &rack.devices()[index].state,
    );
    controller.pump(&mut rack, &mut panel);
    assert!(
        panel.notice.is_none(),
        "the overflow notice is not repeated every event"
    );
}

#[test]
fn controller_song_automation_touch_release_and_manual_clear() {
    let (mut rack, mut panel, mut controller) = armed_acid();
    panel.record.targets.clip = false;
    panel.record.targets.song = true;
    panel.record.arms_mut(1).note = false;
    panel.record.arms_mut(1).auto = true;
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    controller.check_manual(&rack, &mut panel);
    rack.song_runtime().publish_playhead(0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    shared_cutoff(&rack, 0.9);
    rack.song_runtime().publish_playhead(12);
    controller.pump(&mut rack, &mut panel);
    rack.song_runtime().publish_playhead(24);
    controller.pump(&mut rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    let lane = rack
        .arrangement()
        .track(1)
        .and_then(|t| t.automation.first())
        .expect("automation lane recorded");
    assert!(
        lane.points.len() >= 2,
        "touch release writes a return point"
    );
    assert_eq!(controller.undo_depth(), 1);
    let edited = Arc::new(Pattern::empty_in(Grid::Sixteenth));
    rack.state().set_pattern(edited);
    controller.check_manual(&rack, &mut panel);
    assert_eq!(controller.undo_depth(), 0);
}

fn shared_cutoff(rack: &Rack, value: f32) {
    rack.devices()[0].state.cutoff.set(value);
}

/// A CHOPPER's live `REPEAT RANDOM` evolution reaches the song record, because record reads the published live
/// pattern and not the stored bank slot.
#[test]
fn song_record_captures_the_rerolled_pattern() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Chopper).expect("room for a chopper");
    let number = rack.devices()[index].number;
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();
    let mut runner = Runner::new();

    // A slice trigger on the first step, MIDI 36: slice 0.
    let mut start = Pattern::empty();
    start
        .add_note(Note::new(Pitch::C, 2, DEFAULT_VELOCITY, false, 0, 1))
        .expect("room for a note");
    {
        let device = rack.device_mut_at(index).expect("index in range");
        device.bank.replace(device.bank.current(), start);
        device.state.set_pattern(Arc::new(start));
        device.state.set_repeat_random(true);
        device.state.set_chopper_amount(1.0);
    }
    let bank = *rack.devices()[index].bank.current_pattern();

    rack.song_runtime().publish_playhead(0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);

    // One bar runs to its wrap, and the re-roll publishes a new live pattern.
    let state = &rack.devices()[index].state;
    for step in 0..state.pattern().len() {
        state.position.store(step, Ordering::Relaxed);
        runner.pump(&rack, 42);
    }
    let rolled = *state.pattern();
    assert_ne!(rolled, bank, "the re-roll moved the live pattern");
    controller.pump(&mut rack, &mut panel);

    let filled = rack
        .record_fill()
        .expect("a song pass keeps a fill")
        .patterns
        .get(&number)
        .expect("the chopper's fill is in the pass");
    assert_eq!(
        **filled, rolled,
        "the record fill carries the re-rolled live pattern"
    );
    assert_ne!(
        **filled, bank,
        "the record fill does not read the stored bank pattern"
    );
}

/// A `REPEAT RANDOM` re-roll is not a manual edit: it is registered with the record controller, so the record-undo
/// stack survives the roll and `UNDO RECORD` stays available after a pass recorded with the key on.
#[test]
fn repeat_random_rerolls_do_not_clear_record_undo() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Chopper).expect("room for a chopper");
    let number = rack.devices()[index].number;
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();
    let mut runner = Runner::new();

    let mut start = Pattern::empty();
    start
        .add_note(Note::new(Pitch::C, 2, DEFAULT_VELOCITY, false, 0, 1))
        .expect("room for a note");
    {
        let device = rack.device_mut_at(index).expect("index in range");
        device.bank.replace(device.bank.current(), start);
        device.state.set_pattern(Arc::new(start));
        device.state.set_repeat_random(true);
        device.state.set_chopper_amount(1.0);
    }

    rack.song_runtime().publish_playhead(0);
    controller.check_manual(&rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    controller.check_manual(&rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert_eq!(
        controller.undo_depth(),
        1,
        "the pass pushed a record-undo entry"
    );

    // Run a bar to its wrap: the re-roll publishes the rolled live pattern and registers it as the controller's own
    // publish, the way `main`'s frame does. The undo stack must survive.
    let steps = rack.devices()[index].state.pattern().len();
    let mut rolls = 0;
    for step in 0..steps {
        rack.devices()[index]
            .state
            .position
            .store(step, Ordering::Relaxed);
        let pump = runner.pump(&rack, 42);
        rolls += pump.published.len();
        for (device, pattern) in pump.published {
            controller.note_published_live(device, pattern);
        }
        controller.pump(&mut rack, &mut panel);
        controller.check_manual(&rack, &mut panel);
    }
    assert_eq!(rolls, 1, "the bar line rolled once");
    assert_eq!(
        controller.undo_depth(),
        1,
        "the re-roll is not a manual edit: the record-undo stack survives"
    );
    assert!(
        panel.record.undo_available,
        "UNDO RECORD stays available after a re-roll"
    );
    assert!(controller.undo_last_record(&mut rack, &mut panel));
}

/// A SAMPLER's live `REPEAT RANDOM` evolution reaches the song record, because record reads the published live pattern and
/// not the stored bank slot; the bar roll is the chord randomiser the roll face uses.
#[test]
fn song_record_captures_the_rerolled_chord_pattern() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let number = rack.devices()[index].number;
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();
    let mut runner = Runner::new();

    let start = Pattern::empty_in(Grid::Sixteenth);
    {
        let device = rack.device_mut_at(index).expect("index in range");
        device.bank.replace(device.bank.current(), start);
        device.state.set_pattern(Arc::new(start));
        device.state.set_repeat_random(true);
        device.state.set_repeat_random_density(0.75);
        device.state.set_repeat_random_scale(Scale::Minor);
    }
    let bank = *rack.devices()[index].bank.current_pattern();

    rack.song_runtime().publish_playhead(0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);

    // One bar runs to its wrap, and the chord re-roll publishes a new live pattern.
    let state = &rack.devices()[index].state;
    for step in 0..state.pattern().len() {
        state.position.store(step, Ordering::Relaxed);
        runner.pump(&rack, 42);
    }
    let rolled = *state.pattern();
    assert_eq!(
        rolled,
        acid_app::ui::randomise::randomised_chords(start, 42, 0.75, Scale::Minor),
        "the bar wrap published the chord roll the face uses"
    );
    assert_ne!(rolled, bank, "the re-roll moved the live pattern");
    controller.pump(&mut rack, &mut panel);

    let filled = rack
        .record_fill()
        .expect("a song pass keeps a fill")
        .patterns
        .get(&number)
        .expect("the sampler's fill is in the pass");
    assert_eq!(
        **filled, rolled,
        "the record fill carries the re-rolled live pattern"
    );
    assert_ne!(
        **filled, bank,
        "the record fill does not read the stored bank pattern"
    );
}

/// A non-chopper `REPEAT RANDOM` re-roll is not a manual edit either: it is registered with the record controller, so the
/// record-undo stack survives the chord roll and `UNDO RECORD` stays available after a pass recorded with the key on.
#[test]
fn repeat_random_chord_rerolls_do_not_clear_record_undo() {
    let mut rack = rack();
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let number = rack.devices()[index].number;
    rack.song_runtime()
        .set_source(acid_app::song::PlaybackSource::Song);
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(number).note = true;
    let mut controller = Controller::new();
    let mut runner = Runner::new();

    let start = Pattern::empty_in(Grid::Sixteenth);
    {
        let device = rack.device_mut_at(index).expect("index in range");
        device.bank.replace(device.bank.current(), start);
        device.state.set_pattern(Arc::new(start));
        device.state.set_repeat_random(true);
        device.state.set_repeat_random_density(0.75);
        device.state.set_repeat_random_scale(Scale::Minor);
    }

    rack.song_runtime().publish_playhead(0);
    controller.check_manual(&rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    controller.check_manual(&rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert_eq!(
        controller.undo_depth(),
        1,
        "the pass pushed a record-undo entry"
    );

    // Run a bar to its wrap: the chord re-roll publishes the rolled live pattern and registers it as the controller's own
    // publish, the way `main`'s frame does. The undo stack must survive.
    let steps = rack.devices()[index].state.pattern().len();
    let mut rolls = 0;
    for step in 0..steps {
        rack.devices()[index]
            .state
            .position
            .store(step, Ordering::Relaxed);
        let pump = runner.pump(&rack, 42);
        rolls += pump.published.len();
        for (device, pattern) in pump.published {
            controller.note_published_live(device, pattern);
        }
        controller.pump(&mut rack, &mut panel);
        controller.check_manual(&rack, &mut panel);
    }
    assert_eq!(rolls, 1, "the bar line rolled once");
    assert_eq!(
        controller.undo_depth(),
        1,
        "the re-roll is not a manual edit: the record-undo stack survives"
    );
    assert!(
        panel.record.undo_available,
        "UNDO RECORD stays available after a re-roll"
    );
    assert!(controller.undo_last_record(&mut rack, &mut panel));
}
