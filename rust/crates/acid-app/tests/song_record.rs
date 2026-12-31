//! Song recording: notes become owned arrangement clips, pattern switches become linked launches,
//! both targets can record one pass, and loop record passes walk back through undo.

use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipRef, Placement};
use acid_app::device::{Rack, Transport};
use acid_app::midi::message::{MidiEvent, handle};
use acid_app::persist::SavedState;
use acid_app::record::{Controller, Phase, RecordMode, RecordTargets};
use acid_app::song::{PlaybackSource, SongSync, clear_song_data, reset_after_document_load};
use acid_app::ui::PanelState;
use acid_core::pattern::{Grid, Pattern, PatternId, Step};
use acid_core::pitch::Pitch;

fn id(bank: u8, number: u8) -> PatternId {
    PatternId { bank, number }
}

fn rack() -> Rack {
    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut sync = SongSync::new();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack
}

fn armed_song() -> (Rack, PanelState, Controller) {
    let rack = rack();
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(1).note = true;
    let controller = Controller::new();
    (rack, panel, controller)
}

fn tick(rack: &Rack, tick: u64) {
    rack.song_runtime().publish_playhead(tick);
}

fn start(rack: &mut Rack, panel: &mut PanelState, controller: &mut Controller) {
    tick(rack, 0);
    controller.request_record(rack, panel);
    controller.pump(rack, panel);
    assert_eq!(panel.record.phase, Phase::Recording);
}

fn note_on(rack: &Rack, at: u64, note: u8, velocity: u8) {
    tick(rack, at);
    handle(
        MidiEvent::NoteOn {
            channel: 0,
            note,
            velocity,
        },
        &rack.devices()[0].state,
    );
}

fn note_off(rack: &Rack, at: u64, note: u8) {
    tick(rack, at);
    handle(
        MidiEvent::NoteOff { channel: 0, note },
        &rack.devices()[0].state,
    );
}

#[test]
fn song_record_writes_each_recorded_bar_to_an_owned_clip() {
    let (mut rack, mut panel, mut controller) = armed_song();
    let bank_before = *rack.devices()[0].state.pattern();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    note_off(&rack, 24, 48);
    controller.pump(&mut rack, &mut panel);
    // Bar 1, cell 4.
    note_on(&rack, 96 + 24, 52, 90);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);

    let arrangement = rack.arrangement();
    let track = arrangement.track(1).expect("track");
    let bar0 = arrangement.placement_at(1, 0).expect("bar 0 placement").1;
    assert!(
        matches!(bar0.clip, ClipRef::Owned(_)),
        "notes land in owned clips"
    );
    let p0 = track
        .clips
        .iter()
        .find(|c| ClipRef::Owned(c.id) == bar0.clip)
        .unwrap();
    assert!(p0.pattern.steps[2].on);
    assert_eq!(p0.pattern.steps[2].length, 2);
    assert_eq!(p0.pattern.steps[2].velocity, 100);
    assert!(p0.pattern.steps[2].accent);

    let bar1 = arrangement.placement_at(1, 1).expect("bar 1 placement").1;
    assert!(matches!(bar1.clip, ClipRef::Owned(_)));
    let p1 = track
        .clips
        .iter()
        .find(|c| ClipRef::Owned(c.id) == bar1.clip)
        .unwrap();
    assert!(p1.pattern.steps[4].on);

    assert_eq!(
        *rack.devices()[0].state.pattern(),
        bank_before,
        "song recording never edits the bank pattern"
    );
    assert!(panel.dirty);
}

#[test]
fn song_record_over_a_linked_clip_makes_that_bar_unique() {
    let (mut rack, mut panel, mut controller) = armed_song();
    let mut initial = Pattern::empty_in(Grid::Sixteenth);
    initial.steps[0] = Step::note(Pitch::D, 0);
    rack.device_mut()
        .state
        .set_pattern(std::sync::Arc::new(initial));
    let mut arrangement = Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 0,
            bars: 2,
            clip: ClipRef::Bank(id(0, 0)),
        });
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);

    let arrangement = rack.arrangement();
    let bar0 = *arrangement.placement_at(1, 0).unwrap().1;
    let bar1 = *arrangement.placement_at(1, 1).unwrap().1;
    assert_eq!(
        bar1.clip,
        ClipRef::Bank(id(0, 0)),
        "the untouched bar stays linked"
    );
    assert!(matches!(bar0.clip, ClipRef::Owned(_)));
    let pattern = arrangement
        .owned_pattern(
            1,
            match bar0.clip {
                ClipRef::Owned(id) => id,
                _ => unreachable!(),
            },
        )
        .unwrap();
    assert!(pattern.steps[0].on, "seeded from the linked pattern");
    assert!(pattern.steps[2].on, "plus the new note");
    assert_eq!(
        *rack.devices()[0].state.pattern(),
        initial,
        "the bank pattern is untouched"
    );
}

#[test]
fn replace_clears_a_bar_lazily_and_leaves_bars_without_events_alone() {
    let (mut rack, mut panel, mut controller) = armed_song();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 1, id(0, 0)));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    panel.record.mode = RecordMode::Replace;
    // Muted so the pass starts with no pattern launch: this test is about lazy note writes.
    rack.device_mut().state.set_mute(true);
    start(&mut rack, &mut panel, &mut controller);
    // A pass with no events changes nothing and adds no undo.
    assert_eq!(controller.undo_depth(), 0);
    assert!(rack.arrangement().placement_at(1, 1).is_some());
    // A Replace pass writing bar 0 leaves bar 1 alone.
    assert_eq!(panel.record.phase, Phase::Recording);
    note_on(&rack, 6, 48, 100);
    controller.pump(&mut rack, &mut panel);
    let arrangement = rack.arrangement();
    assert!(arrangement.placement_at(1, 0).is_some());
    assert!(
        arrangement.placement_at(1, 1).is_some(),
        "a bar with no events is left untouched"
    );
}

#[test]
fn a_note_held_across_a_bar_line_truncates_at_its_starting_bar() {
    let (mut rack, mut panel, mut controller) = armed_song();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 60, 48, 90);
    controller.pump(&mut rack, &mut panel);
    // The note-off arrives in bar 1.
    note_off(&rack, 102, 48);
    tick(&rack, 102);
    controller.pump(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);

    let arrangement = rack.arrangement();
    let bar0 = *arrangement.placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("bar 0 should be owned");
    };
    let pattern = arrangement.owned_pattern(1, clip).unwrap();
    assert!(pattern.steps[10].on);
    assert_eq!(
        pattern.steps[10].length, 6,
        "clamped to the bar's remaining cells"
    );
    let next = arrangement
        .placement_at(1, 1)
        .expect("the captured pattern launch extends into bar 1")
        .1;
    assert!(
        matches!(next.clip, ClipRef::Bank(_)),
        "the held continuation creates no owned clip in the next bar"
    );
}

#[test]
fn pattern_switches_during_song_record_become_linked_placements_at_the_next_bar() {
    let (mut rack, mut panel, mut controller) = armed_song();
    start(&mut rack, &mut panel, &mut controller);
    // Mid-bar switch to slot 2 (A3).
    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    let placement = rack
        .arrangement()
        .placement_at(1, 1)
        .expect("switch lands at the next bar")
        .1;
    assert_eq!(placement.clip, ClipRef::Bank(id(0, 2)));
    assert_eq!(placement.bars, 1);
    // The next bar line extends the launch.
    tick(&rack, 192);
    controller.pump(&mut rack, &mut panel);
    let placement = rack.arrangement().placement_at(1, 1).unwrap().1;
    assert_eq!(
        placement.bars, 2,
        "the launch extends through following recorded bars"
    );
}

#[test]
fn both_targets_armed_write_clip_and_song_in_one_pass_with_one_undo() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.targets.clip = true;
    let original_bank = *rack.devices()[0].state.pattern();
    let original_arrangement = rack.arrangement().clone();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(controller.undo_depth(), 1, "one pass, one undo entry");
    assert!(
        rack.devices()[0].state.pattern().steps[2].on,
        "clip copy written"
    );
    let bar0 = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("song copy is owned");
    };
    assert!(
        rack.arrangement().owned_pattern(1, clip).unwrap().steps[2].on,
        "song copy written"
    );
    controller.request_record(&mut rack, &mut panel);
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert_eq!(*rack.devices()[0].state.pattern(), original_bank);
    assert_eq!(rack.arrangement(), &original_arrangement);
}

#[test]
fn loop_record_keeps_a_pass_per_loop_traversal_and_undo_walks_back_takes() {
    let (mut rack, mut panel, mut controller) = armed_song();
    let arrangement = Arrangement {
        loop_in: 0,
        loop_out: 1,
        loop_on: true,
        ..Arrangement::default()
    };
    *rack.arrangement_mut() = arrangement;
    panel.record.mode = RecordMode::Replace;
    start(&mut rack, &mut panel, &mut controller);

    // Pass 1 writes a note at cell 1.
    note_on(&rack, 6, 48, 100);
    tick(&rack, 6);
    controller.pump(&mut rack, &mut panel);
    // Loop wraps back to tick 0: a new pass.
    tick(&rack, 0);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    // Pass 2 writes a different note at cell 2.
    note_on(&rack, 12, 52, 100);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);

    let bar0 = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("owned clip expected");
    };
    let final_pattern = *rack.arrangement().owned_pattern(1, clip).unwrap();
    assert!(!final_pattern.steps[1].on, "replace latest pass wins");
    assert!(final_pattern.steps[2].on);

    assert!(controller.undo_last_record(&mut rack, &mut panel));
    let bar0 = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("owned clip expected after undo");
    };
    let pass1 = *rack.arrangement().owned_pattern(1, clip).unwrap();
    assert!(pass1.steps[1].on, "pass 1 restored");
    assert!(!pass1.steps[2].on);

    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert!(
        rack.arrangement().track(1).is_none(),
        "pre-loop content restored after the second undo"
    );
}

#[test]
fn song_record_captures_the_current_pattern_without_arms() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    let placement = *rack
        .arrangement()
        .placement_at(1, 0)
        .expect("the current pattern is captured at the pass start")
        .1;
    assert_eq!(placement.clip, ClipRef::Bank(id(0, 0)));
    assert_eq!(placement.start_bar, 0);
    assert_eq!(placement.bars, 1);
}

#[test]
fn muted_track_is_skipped_at_pass_start_and_written_when_unmuted() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    rack.device_mut().state.set_mute(true);
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert!(
        rack.arrangement().track(1).is_none(),
        "a muted device writes nothing at pass start"
    );
    rack.device_mut().state.set_mute(false);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    let placement = *rack
        .arrangement()
        .placement_at(1, 1)
        .expect("unmuting writes the current pattern at the next bar")
        .1;
    assert_eq!(placement.clip, ClipRef::Bank(id(0, 0)));
}

#[test]
fn song_performance_capture_extends_switches_and_honours_mute() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    let bar0 = *rack
        .arrangement()
        .placement_at(1, 0)
        .expect("start pattern captured")
        .1;
    assert_eq!(bar0.clip, ClipRef::Bank(id(0, 0)));

    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    let bar1 = *rack
        .arrangement()
        .placement_at(1, 1)
        .expect("switch launch at the next bar")
        .1;
    assert_eq!(bar1.clip, ClipRef::Bank(id(0, 2)));

    tick(&rack, 192);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().placement_at(1, 2).is_some(),
        "an unmuted launch extends at each bar line"
    );

    rack.device_mut().state.set_mute(true);
    tick(&rack, 204);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 288);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().placement_at(1, 3).is_none(),
        "a muted track stops extending its launch"
    );

    rack.device_mut().state.set_mute(false);
    tick(&rack, 300);
    controller.pump(&mut rack, &mut panel);
    let bar4 = *rack
        .arrangement()
        .placement_at(1, 4)
        .expect("unmuting writes the current pattern at the next bar")
        .1;
    assert_eq!(bar4.clip, ClipRef::Bank(id(0, 2)));
}

#[test]
fn muting_cancels_an_eager_switch_launch_and_remembers_muted_switches() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    start(&mut rack, &mut panel, &mut controller);

    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    let bar1 = *rack
        .arrangement()
        .placement_at(1, 1)
        .expect("switch launch at the next bar")
        .1;
    assert_eq!(bar1.clip, ClipRef::Bank(id(0, 2)));

    rack.device_mut().state.set_mute(true);
    tick(&rack, 20);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().placement_at(1, 1).is_none(),
        "muting before the next bar cancels the eager launch"
    );

    rack.device_mut().bank.select(3);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().placement_at(1, 1).is_none(),
        "a muted device writes nothing at the bar line"
    );

    rack.device_mut().state.set_mute(false);
    tick(&rack, 100);
    controller.pump(&mut rack, &mut panel);
    let bar2 = *rack
        .arrangement()
        .placement_at(1, 2)
        .expect("unmuting writes the switch remembered while muted")
        .1;
    assert_eq!(bar2.clip, ClipRef::Bank(id(0, 3)));

    rack.device_mut().bank.select(4);
    tick(&rack, 110);
    controller.pump(&mut rack, &mut panel);
    let bar2 = *rack
        .arrangement()
        .placement_at(1, 2)
        .expect("mid-bar switch replaces the next bar")
        .1;
    assert_eq!(bar2.clip, ClipRef::Bank(id(0, 4)));

    rack.device_mut().state.set_mute(true);
    tick(&rack, 192);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().placement_at(1, 2).is_none(),
        "muting at the bar line cancels the eager launch before it sounds"
    );
}

#[test]
fn song_record_keeps_rolling_on_an_empty_song_until_the_pass_ends() {
    let (mut rack, mut panel, mut controller) = armed_song();
    start(&mut rack, &mut panel, &mut controller);
    assert!(
        rack.song_runtime().record_extend(),
        "an active song pass tells the renderer to roll past the song's end"
    );
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        !rack.song_runtime().record_extend(),
        "ending the pass releases the song back to its arrangement end"
    );
}

#[test]
fn replace_records_two_notes_in_the_same_bar() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    note_on(&rack, 24, 52, 100);
    controller.pump(&mut rack, &mut panel);
    let bar0 = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("owned clip expected");
    };
    let pattern = rack.arrangement().owned_pattern(1, clip).unwrap();
    assert!(pattern.steps[2].on, "first note kept under Replace");
    assert!(
        pattern.steps[4].on,
        "second note merged into the same cleared bar"
    );
}

#[test]
fn clip_only_song_pass_does_not_capture_pattern_switches() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.targets.song = false;
    panel.record.targets.clip = true;
    start(&mut rack, &mut panel, &mut controller);
    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.arrangement().track(1).is_none(),
        "a clip-only pass never writes launches to the arrangement"
    );
}

#[test]
fn an_auto_only_arm_starts_a_song_record_pass() {
    let rack = rack();
    let mut panel = PanelState::default();
    panel.record.targets.song = true;
    panel.record.arms_mut(1).auto = true;
    let mut controller = Controller::new();
    let mut rack = rack;
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
}

#[test]
fn automation_only_track_survives_sanitise() {
    let mut arrangement = Arrangement::default();
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(acid_app::automation::AutomationLane::new(
            acid_app::automation::AutomationTarget::Volume { device: 1 },
        ));
    arrangement.sanitize(&[1]);
    assert!(arrangement.track(1).is_some());
    assert_eq!(arrangement.track(1).unwrap().automation.len(), 1);
}

#[test]
fn loop_replace_resets_clip_envelopes_from_session_base_and_undo_walks_back() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.targets.song = false;
    panel.record.targets.clip = true;
    panel.record.arms_mut(1).auto = true;
    panel.record.mode = RecordMode::Replace;
    let arrangement = Arrangement {
        loop_in: 0,
        loop_out: 1,
        loop_on: true,
        ..Arrangement::default()
    };
    *rack.arrangement_mut() = arrangement;
    start(&mut rack, &mut panel, &mut controller);
    // Pass 1 writes cutoff 0.9.
    tick(&rack, 12);
    rack.devices()[0].state.cutoff.set(0.9);
    controller.pump(&mut rack, &mut panel);
    assert!(
        rack.device()
            .clip_envelopes(0)
            .iter()
            .any(|e| e.points.iter().any(|p| (p.value - 0.9).abs() < 1e-4))
    );
    // Loop wrap starts pass 2; Replace starts from the pre-loop empty envelope.
    tick(&rack, 0);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 12);
    rack.devices()[0].state.cutoff.set(0.2);
    controller.pump(&mut rack, &mut panel);
    let envs = rack.device().clip_envelopes(0);
    assert_eq!(envs.len(), 1);
    assert_eq!(
        envs[0].points.len(),
        1,
        "replace pass does not keep pass 1 points"
    );
    assert!((envs[0].points[0].value - 0.2).abs() < 1e-4);
    controller.request_record(&mut rack, &mut panel);
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert!(
        rack.device()
            .clip_envelopes(0)
            .iter()
            .any(|e| e.points.iter().any(|p| (p.value - 0.9).abs() < 1e-4))
    );
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert!(rack.device().clip_envelopes(0).is_empty());
}

#[test]
fn song_only_replace_leaves_the_bank_pattern_untouched() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    let mut initial = Pattern::empty_in(Grid::Sixteenth);
    initial.steps[0] = Step::note(Pitch::D, 0);
    rack.devices()[0].state.set_pattern(Arc::new(initial));
    let before = *rack.devices()[0].state.pattern();
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        *rack.devices()[0].state.pattern(),
        before,
        "song-only Replace never clears the clip pattern"
    );
    let bar0 = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = bar0.clip else {
        panic!("song copy is an owned clip");
    };
    assert!(rack.arrangement().owned_pattern(1, clip).unwrap().steps[2].on);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(*rack.devices()[0].state.pattern(), before);
}

#[test]
fn auto_only_song_replace_leaves_the_bank_pattern_untouched() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    panel.record.arms_mut(1).note = false;
    panel.record.arms_mut(1).auto = true;
    let mut initial = Pattern::empty_in(Grid::Sixteenth);
    initial.steps[0] = Step::note(Pitch::D, 0);
    rack.devices()[0].state.set_pattern(Arc::new(initial));
    let before = *rack.devices()[0].state.pattern();
    start(&mut rack, &mut panel, &mut controller);
    tick(&rack, 12);
    rack.devices()[0].state.cutoff.set(0.8);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        *rack.devices()[0].state.pattern(),
        before,
        "auto-only Replace never clears the clip pattern"
    );
    let lanes = rack
        .arrangement()
        .track(1)
        .map(|t| t.automation.len())
        .unwrap_or(0);
    assert!(lanes > 0, "the automation recorded");
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(*rack.devices()[0].state.pattern(), before);
}

#[test]
fn both_targets_replace_with_only_a_pattern_switch_keeps_the_clip_pattern() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.targets.clip = true;
    panel.record.mode = RecordMode::Replace;
    let mut initial = Pattern::empty_in(Grid::Sixteenth);
    initial.steps[0] = Step::note(Pitch::D, 0);
    rack.devices()[0].state.set_pattern(Arc::new(initial));
    let before = *rack.devices()[0].state.pattern();
    start(&mut rack, &mut panel, &mut controller);
    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(
        *rack.devices()[0].state.pattern(),
        before,
        "a song-only pattern switch does not reset clip notes"
    );
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(*rack.devices()[0].state.pattern(), before);
}

#[test]
fn loop_replace_does_not_carry_a_pass_one_pattern_launch_into_pass_two() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    let arrangement = Arrangement {
        loop_in: 0,
        loop_out: 1,
        loop_on: true,
        ..Arrangement::default()
    };
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    start(&mut rack, &mut panel, &mut controller);
    // Pass 1 switches pattern mid-bar, recording a launch at bar 1.
    rack.device_mut().bank.select(2);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    assert!(rack.arrangement().placement_at(1, 1).is_some());
    // Wrap starts pass 2 with no new pattern switch.
    tick(&rack, 0);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    let placements = rack
        .arrangement()
        .track(1)
        .map(|t| t.placements.clone())
        .unwrap_or_default();
    assert!(
        placements.iter().all(|p| p.start_bar <= 1),
        "the pass-1 launch is not re-recorded into a later bar: {placements:?}"
    );
}

#[test]
fn reset_after_document_load_stops_and_clears_record_state() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    note_on(&rack, 24, 50, 100);
    controller.pump(&mut rack, &mut panel);
    controller.request_record(&mut rack, &mut panel);
    assert!(controller.undo_depth() > 0);
    rack.song_runtime().set_finished(true);
    let start_bar = if rack.arrangement().loop_on {
        rack.arrangement().loop_in
    } else {
        0
    };
    let mut sync = SongSync::new();
    reset_after_document_load(&mut rack, &mut panel, &mut controller, &mut sync);
    assert_eq!(rack.transport(), acid_app::device::Transport::Stopped);
    assert!(!rack.song_runtime().finished());
    assert_eq!(panel.record.phase, Phase::Idle);
    assert_eq!(controller.undo_depth(), 0);
    assert_eq!(
        rack.song_runtime().playhead_tick(),
        u64::from(start_bar) * u64::from(acid_app::arrangement::TICKS_PER_BAR)
    );
}

#[test]
fn clear_song_data_returns_playback_to_the_pattern_source() {
    let mut rack = rack();
    rack.song_runtime().set_source(PlaybackSource::Song);
    clear_song_data(&mut rack);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Pattern,
        "clearing the arrangement must not leave PLAY on a silent empty SONG"
    );
}

#[test]
fn clear_song_data_removes_clip_envelopes_and_the_arrangement() {
    let mut rack = rack();
    let mut env =
        acid_app::automation::ClipEnvelope::new(acid_app::automation::AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        });
    env.points.push(acid_app::automation::AutomationPoint {
        tick: 0,
        value: 0.7,
        curve: acid_app::automation::Curve::Hold,
    });
    rack.device_mut().set_clip_envelopes(0, vec![env]);
    rack.publish_clip_envelopes();
    rack.arrangement_mut().place_bank(1, 0, id(0, 0));
    clear_song_data(&mut rack);
    assert!(rack.arrangement().tracks.is_empty());
    assert!(rack.device().clip_automation.is_empty());
    assert!(rack.device().state.clip_envelopes().is_empty());
}

#[test]
fn song_record_over_a_linked_clip_copies_its_clip_envelopes() {
    let (mut rack, mut panel, mut controller) = armed_song();
    let mut env =
        acid_app::automation::ClipEnvelope::new(acid_app::automation::AutomationTarget::Volume {
            device: 1,
        });
    env.points.push(acid_app::automation::AutomationPoint {
        tick: 0,
        value: 0.4,
        curve: acid_app::automation::Curve::Hold,
    });
    rack.device_mut().set_clip_envelopes(0, vec![env]);
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, id(0, 0));
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    start(&mut rack, &mut panel, &mut controller);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    let placement = *rack.arrangement().placement_at(1, 0).unwrap().1;
    let ClipRef::Owned(clip) = placement.clip else {
        panic!("the recorded bar becomes an owned clip");
    };
    let owned = rack
        .arrangement()
        .track(1)
        .and_then(|t| t.clips.iter().find(|c| c.id == clip))
        .expect("owned clip");
    assert_eq!(owned.envelopes.len(), 1);
    assert_eq!(owned.envelopes[0].points[0].value, 0.4);
}

#[test]
fn record_defaults_to_song_capture_when_no_target_is_lit() {
    let defaults = RecordTargets::default();
    assert!(!defaults.clip);
    assert!(defaults.song, "SONG is the default capture target");

    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    panel.record.targets = RecordTargets {
        clip: false,
        song: false,
    };
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(panel.record.targets.song, "RECORD re-lights SONG");
    assert!(panel.notice.is_none(), "no refusal notice");
}

#[test]
fn song_record_starts_a_takeover_pass_from_pattern_source_at_the_chosen_bar() {
    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut sync = SongSync::new();
    sync.sync(&rack);
    let mut rack = rack;
    assert_eq!(rack.song_runtime().source(), PlaybackSource::Pattern);
    let mut panel = PanelState::default();
    let mut controller = Controller::new();
    for _ in 0..3 {
        acid_app::ui::transport::step_song_bar(&mut rack, &mut panel, 1);
    }
    assert_eq!(rack.song_runtime().playhead_tick(), 3 * 96);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(panel.notice.is_none(), "pattern source is not refused");
    rack.devices()[0]
        .state
        .position
        .store(5, std::sync::atomic::Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    rack.devices()[0]
        .state
        .position
        .store(0, std::sync::atomic::Ordering::Relaxed);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(rack.song_runtime().source(), PlaybackSource::Song);
    assert_eq!(rack.song_runtime().playhead_tick(), 3 * 96);
    assert_eq!(panel.record.phase, Phase::Recording);
    for bar in 0..3 {
        assert!(
            rack.arrangement().placement_at(1, bar).is_none(),
            "bar {bar} stays untouched"
        );
    }
    let bar3 = *rack
        .arrangement()
        .placement_at(1, 3)
        .expect("the pass starts at the chosen bar")
        .1;
    assert_eq!(bar3.clip, ClipRef::Bank(id(0, 0)));
    let snapshot = rack.song_runtime().compiled_snapshot();
    let filled = snapshot
        .placement_at(1, 4)
        .expect("the filled compile covers bars after the pass start");
    assert_eq!(*filled.pattern, *rack.devices()[0].state.pattern());
}

#[test]
fn the_filled_compile_covers_gap_bars_past_the_song_end_while_armed() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    assert!(rack.arrangement_mut().place_bank(1, 0, id(0, 0)));
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 5)
            .is_some(),
        "the fill covers gaps past end_bar while armed"
    );
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 5)
            .is_none(),
        "the fill clears when the pass ends"
    );
}

#[test]
fn a_song_sync_republish_keeps_the_fill() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    let new_pattern = Arc::new(Pattern::empty_in(Grid::ThirtySecond));
    rack.device_mut()
        .state
        .set_pattern(Arc::clone(&new_pattern));
    let mut sync = SongSync::new();
    sync.sync(&rack);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 5)
            .is_some(),
        "a SongSync republish keeps the fill"
    );
}

#[test]
fn a_pass_over_existing_clips_leaves_untouched_bars_bit_for_bit() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 1)));
    assert!(arrangement.resize_placement(1, 0, 4));
    *rack.arrangement_mut() = arrangement;
    let original = *rack.arrangement().placement_at(1, 0).unwrap().1;
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    for bar in 1u32..=5 {
        tick(&rack, u64::from(bar) * 96);
        controller.pump(&mut rack, &mut panel);
    }
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    let arrangement = rack.arrangement();
    assert_eq!(
        *arrangement.placement_at(1, 0).unwrap().1,
        original,
        "the pre-placed clip is unchanged bit for bit"
    );
    for bar in 0u32..4 {
        let p = *arrangement
            .placement_at(1, bar)
            .expect("original bar stays")
            .1;
        assert_eq!(p.clip, ClipRef::Bank(id(0, 1)), "bar {bar} untouched");
    }
    for bar in 4u32..=5 {
        let p = *arrangement.placement_at(1, bar).expect("gap filled").1;
        assert_eq!(
            p.clip,
            ClipRef::Bank(id(0, 0)),
            "bar {bar} filled with the current pattern"
        );
    }
}

#[test]
fn a_switch_over_an_existing_clip_overwrites_only_from_the_next_bar_line() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    let old_pattern = Pattern::empty_in(Grid::EighthTriplet);
    let new_pattern = Pattern::empty_in(Grid::ThirtySecond);
    rack.device_mut().bank.replace(1, old_pattern);
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 1)));
    assert!(arrangement.resize_placement(1, 0, 5));
    *rack.arrangement_mut() = arrangement;
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 2 * 96 + 12);
    rack.device_mut().bank.replace(2, new_pattern);
    rack.device_mut().bank.select(2);
    rack.device_mut().state.set_pattern(Arc::new(new_pattern));
    controller.pump(&mut rack, &mut panel);
    let snapshot = rack.song_runtime().compiled_snapshot();
    let next = snapshot
        .placement_at(1, 4)
        .expect("bar 4 is compiled after the switch");
    assert_eq!(
        *next.pattern, new_pattern,
        "the bar after the switch already sounds the new pattern"
    );
    for bar in 3u32..=5 {
        tick(&rack, u64::from(bar) * 96);
        controller.pump(&mut rack, &mut panel);
        if bar == 3 {
            let snapshot = rack.song_runtime().compiled_snapshot();
            let next = snapshot
                .placement_at(1, 4)
                .expect("bar 4 compiled while bar 3 plays");
            assert_eq!(
                *next.pattern, new_pattern,
                "bar 4 sounds the new pattern while bar 3 plays"
            );
        }
    }
    controller.request_record(&mut rack, &mut panel);
    let arrangement = rack.arrangement();
    for bar in 0u32..3 {
        assert_eq!(
            arrangement.placement_at(1, bar).unwrap().1.clip,
            ClipRef::Bank(id(0, 1)),
            "bar {bar} keeps the old clip"
        );
    }
    for bar in 3u32..=5 {
        assert_eq!(
            arrangement.placement_at(1, bar).unwrap().1.clip,
            ClipRef::Bank(id(0, 2)),
            "bar {bar} carries the switched pattern"
        );
    }
}

#[test]
fn a_switch_just_before_the_bar_line_sounds_and_writes_the_new_pattern() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    tick(&rack, 192);
    controller.pump(&mut rack, &mut panel);
    let switched = Pattern::empty_in(Grid::ThirtySecond);
    {
        let device = rack.device_mut();
        device.bank.replace(2, switched);
        device.bank.select(2);
        device.state.set_pattern(Arc::new(switched));
    }
    tick(&rack, 2 * 96 + 94);
    controller.pump(&mut rack, &mut panel);
    let snapshot = rack.song_runtime().compiled_snapshot();
    let sounding = snapshot
        .placement_at(1, 3)
        .expect("the switch sounds at bar 3");
    assert_eq!(
        *sounding.pattern, switched,
        "bar 3 sounds the new pattern before the bar line arrives"
    );
    tick(&rack, 3 * 96);
    controller.pump(&mut rack, &mut panel);
    let written = rack
        .arrangement()
        .placement_at(1, 3)
        .expect("bar 3 written")
        .1;
    assert_eq!(written.clip, ClipRef::Bank(id(0, 2)));
    let snapshot = rack.song_runtime().compiled_snapshot();
    let sounding = snapshot.placement_at(1, 3).expect("bar 3 compiled clip");
    assert_eq!(*sounding.pattern, switched);
}

#[test]
fn muted_gaps_stay_empty_until_the_device_is_unmuted() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    rack.device_mut().state.set_mute(true);
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    for bar in 1u32..=3 {
        tick(&rack, u64::from(bar) * 96);
        controller.pump(&mut rack, &mut panel);
        assert!(
            rack.arrangement().placement_at(1, bar).is_none(),
            "bar {bar} stays empty while muted"
        );
    }
    for bar in 0u32..=3 {
        assert!(rack.arrangement().placement_at(1, bar).is_none());
    }
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 1)
            .is_none(),
        "a muted device gets no fill"
    );
    rack.device_mut().state.set_mute(false);
    tick(&rack, 3 * 96 + 12);
    controller.pump(&mut rack, &mut panel);
    let bar4 = rack
        .arrangement()
        .placement_at(1, 4)
        .expect("unmute writes at bar 4")
        .1;
    assert_eq!(bar4.clip, ClipRef::Bank(id(0, 0)));
}

#[test]
fn a_pause_holds_the_pass_and_resuming_continues_the_same_take() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert!(rack.arrangement().placement_at(1, 0).is_some());
    rack.set_transport(Transport::Paused);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording, "pause holds the take");
    rack.set_transport(Transport::Playing);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert!(
        rack.arrangement().placement_at(1, 1).is_some(),
        "resuming continues the same take at bar 1"
    );
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert!(
        rack.arrangement().track(1).is_none(),
        "UNDO REC drops both bars as one take"
    );
}

#[test]
fn a_pause_across_a_bar_line_writes_that_bar_on_resume() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    rack.set_transport(Transport::Paused);
    tick(&rack, 96);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording, "pause holds the take");
    rack.set_transport(Transport::Playing);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert!(
        rack.arrangement().placement_at(1, 1).is_some(),
        "the bar crossed while paused is written on resume"
    );
}

#[test]
fn replace_keeps_earlier_pass_bars_on_a_loop_traversal() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.mode = RecordMode::Replace;
    *rack.arrangement_mut() = Arrangement {
        loop_in: 0,
        loop_out: 4,
        loop_on: true,
        ..Arrangement::default()
    };
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    for bar in 1u32..4 {
        tick(&rack, u64::from(bar) * 96);
        controller.pump(&mut rack, &mut panel);
    }
    for bar in 0u32..4 {
        assert!(
            rack.arrangement().placement_at(1, bar).is_some(),
            "pass 1 wrote bar {bar}"
        );
    }
    tick(&rack, 0);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    note_on(&rack, 12, 48, 100);
    controller.pump(&mut rack, &mut panel);
    for bar in 1u32..4 {
        assert_eq!(
            rack.arrangement()
                .placement_at(1, bar)
                .unwrap_or_else(|| panic!("pass 1 bar {bar} survives"))
                .1
                .clip,
            ClipRef::Bank(id(0, 0)),
            "pass 1 bar {bar} survives the Replace traversal"
        );
    }
    let bar0 = rack.arrangement().placement_at(1, 0).expect("bar 0").1;
    assert!(
        matches!(bar0.clip, ClipRef::Owned(_)),
        "the pass 2 note replaces only bar 0"
    );
}

#[test]
fn replace_keeps_earlier_pass_bars_on_a_loop_traversal_with_automation() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms_mut(1).note = false;
    panel.record.arms_mut(1).auto = true;
    panel.record.mode = RecordMode::Replace;
    *rack.arrangement_mut() = Arrangement {
        loop_in: 0,
        loop_out: 4,
        loop_on: true,
        ..Arrangement::default()
    };
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    for bar in 1u32..4 {
        tick(&rack, u64::from(bar) * 96);
        controller.pump(&mut rack, &mut panel);
    }
    for bar in 0u32..4 {
        assert!(
            rack.arrangement().placement_at(1, bar).is_some(),
            "pass 1 wrote bar {bar}"
        );
    }
    tick(&rack, 0);
    controller.pump(&mut rack, &mut panel);
    rack.devices()[0].state.cutoff.set(0.8);
    tick(&rack, 12);
    controller.pump(&mut rack, &mut panel);
    for bar in 0u32..4 {
        assert!(
            rack.arrangement().placement_at(1, bar).is_some(),
            "pass 1 bar {bar} survives the automation Replace traversal"
        );
    }
    assert!(
        rack.arrangement()
            .track(1)
            .is_some_and(|t| !t.automation.is_empty()),
        "the automation recorded"
    );
}

#[test]
fn undo_during_a_pass_drops_the_fill_from_the_compiled_snapshot() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_some(),
        "the armed fill covers bar 2"
    );
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_none(),
        "UNDO REC drops the fill from the compiled snapshot"
    );
}

#[test]
fn cancel_and_stop_while_armed_clear_the_fill() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_some()
    );
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_none(),
        "cancel clears the fill"
    );

    rack.set_transport(Transport::Playing);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_some()
    );
    rack.set_transport(Transport::Stopped);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_none(),
        "stopping while armed clears the fill"
    );
}

#[test]
fn clip_only_pass_from_pattern_source_keeps_pattern_source() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut sync = SongSync::new();
    sync.sync(&rack);
    assert_eq!(rack.song_runtime().source(), PlaybackSource::Pattern);
    let mut panel = PanelState::default();
    panel.record.targets = RecordTargets {
        clip: true,
        song: false,
    };
    panel.record.arms_mut(1).note = true;
    let mut controller = Controller::new();
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Pattern,
        "a clip-only pass keeps playing the pattern source"
    );
}

#[test]
fn arming_cancelling_and_resetting_do_not_dirty_the_session() {
    let (mut rack, mut panel, mut controller) = armed_song();
    panel.record.arms.clear();
    panel.dirty = false;
    tick(&rack, 0);
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Armed);
    assert!(!panel.dirty, "arming a fill is a preview, not an edit");
    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(
        !panel.dirty,
        "cancelling the arm does not dirty the session"
    );

    controller.request_record(&mut rack, &mut panel);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_some(),
        "the armed fill is compiled"
    );
    panel.dirty = false;
    let mut sync = SongSync::new();
    reset_after_document_load(&mut rack, &mut panel, &mut controller, &mut sync);
    assert!(
        rack.song_runtime()
            .compiled_snapshot()
            .placement_at(1, 2)
            .is_none(),
        "reset after document load drops the fill"
    );
    assert!(
        !panel.dirty,
        "a document reset does not dirty the loaded song"
    );
    assert_eq!(rack.record_fill(), None);
}
