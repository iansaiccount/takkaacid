//! Song playback: the compiled arrangement drives every device across bars, loops, seeks and ends.

use std::sync::Arc;

use acid_app::arrangement::{Arrangement, ClipId, ClipRef, OwnedClip, Placement, TICKS_PER_BAR};
use acid_app::audio::mixer::Mixer;
use acid_app::device::{DeviceKind, Rack, Transport};
use acid_app::persist::SavedState;
use acid_app::song::{PlaybackSource, SongSync};
use acid_core::pattern::{Grid, Pattern, PatternId, Step};
use acid_core::pitch::Pitch;

const RATE: f32 = 48_000.0;
const BPM: f32 = 300.0;
/// samples_per_bar at 300 BPM, 48 kHz: exactly 38 400 samples.
const BAR: usize = 38_400;
const BLOCK: usize = 256;

fn id(bank: u8, number: u8) -> PatternId {
    PatternId { bank, number }
}

fn audible() -> Pattern {
    let mut steps = [Step::rest(); 16];
    steps[0] = Step::note(Pitch::A, 0);
    Pattern::from_steps_in(Grid::Sixteenth, steps)
}

fn silent() -> Pattern {
    Pattern::empty_in(Grid::Sixteenth)
}

/// One acid device at 300 BPM whose live current slot is silent and whose bank slot 1 is audible.
fn rack_with_silent_current_audible_slot() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(BPM);
    {
        let device = rack.device_mut();
        device.bank.select(0);
        device.bank.replace(1, audible());
        device.state.set_pattern(Arc::new(silent()));
    }
    rack
}

fn set_arrangement(rack: &mut Rack, arrangement: Arrangement) {
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(rack);
}

fn render(_rack: &Rack, mixer: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let mut left = [0.0f32; BLOCK];
    let mut right = [0.0f32; BLOCK];
    while out.len() < frames {
        let n = BLOCK.min(frames - out.len());
        mixer.render(&mut left[..n], &mut right[..n]);
        out.extend_from_slice(&left[..n]);
    }
    out
}

fn peak(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn first_sound(samples: &[f32]) -> Option<usize> {
    samples.iter().position(|s| s.abs() > 1e-4)
}

#[test]
fn song_source_plays_the_arrangement_and_changes_patterns_on_the_bar() {
    let mut rack = rack_with_silent_current_audible_slot();
    let mut arrangement = Arrangement::default();
    assert!(
        arrangement.place_bank(1, 0, id(0, 0)),
        "bar 0: silent current slot"
    );
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);

    let samples = render(&rack, &mut mixer, BAR + 2_000);
    let first = first_sound(&samples).expect("bar 1 is audible");
    assert!(
        (BAR..=BAR + 32).contains(&first),
        "the audible bar begins on the bar line (first sound at {first}, bar at {BAR})"
    );
    assert!(peak(&samples[..BAR]) < 1e-4, "bar 0 is silent");
    assert!(
        runtime.playhead_tick() >= u64::from(TICKS_PER_BAR),
        "the published playhead crossed into bar 1: {}",
        runtime.playhead_tick()
    );
}

#[test]
fn a_recorded_linked_launch_is_audible_from_its_bar() {
    let mut rack = rack_with_silent_current_audible_slot();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.record_launch(1, 1, id(0, 1)));
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let samples = render(&rack, &mut mixer, BAR + 2_000);
    let first = first_sound(&samples).expect("the launch sounds at its bar");
    assert!(
        (BAR..=BAR + 32).contains(&first),
        "launch begins at bar 1: {first}"
    );
    assert!(peak(&samples[..BAR]) < 1e-4, "bar 0 is silent");
}

#[test]
fn owned_clips_play_and_an_empty_bar_is_silent_then_sound_returns() {
    let mut rack = rack_with_silent_current_audible_slot();
    rack.device_mut().state.set_pattern(Arc::new(audible()));
    let mut arrangement = Arrangement::default();
    arrangement.track_mut_or_insert(1).clips.push(OwnedClip {
        id: ClipId(7),
        envelopes: Vec::new(),
        pattern: audible(),
    });
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Owned(ClipId(7)),
        });
    arrangement.tidy();
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let samples = render(&rack, &mut mixer, BAR + 1000);
    let first = first_sound(&samples).expect("owned clip sounds");
    assert!(
        (BAR..=BAR + 32).contains(&first),
        "owned clip starts at bar 1: {first}"
    );
}

#[test]
fn loop_wraps_from_loop_out_back_to_loop_in() {
    let mut rack = rack_with_silent_current_audible_slot();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)), "bar 0 silent");
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    arrangement.loop_in = 0;
    arrangement.loop_out = 2;
    arrangement.loop_on = true;
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    // Pass 1: bar 0 silent, bar 1 audible. Pass 2: bar 2 silent (wrapped to bar 0), bar 3 audible
    // (wrapped to bar 1).
    let samples = render(&rack, &mut mixer, 3 * BAR + 2_000);
    assert!(peak(&samples[..1_000]) < 1e-4, "bar 0 is silent on pass 1");
    assert!(
        peak(&samples[BAR..BAR + 1_000]) > 1e-4,
        "bar 1 audible on pass 1"
    );
    assert!(
        peak(&samples[2 * BAR + 5_000..2 * BAR + 10_000]) < 1e-3,
        "bar 2 is silent after wrapping back to bar 0"
    );
    let third = first_sound(&samples[3 * BAR..]).expect("bar 1 audible again on pass 2");
    assert!(
        third <= 32,
        "the loop wraps into bar 1 at the two-bar boundary: {third}"
    );
    assert!(runtime.playhead_tick() < 2 * u64::from(TICKS_PER_BAR) + 64);
}

#[test]
fn unlooped_song_releases_and_sets_finished_at_end_bar() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(BPM);
    rack.device_mut().state.set_pattern(Arc::new(audible()));
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)), "one audible bar");
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let samples = render(&rack, &mut mixer, BAR + 5_000);
    assert!(peak(&samples[..2_000]) > 1e-4, "bar 0 sounds");
    assert!(
        runtime.finished(),
        "the runtime reports the end of the song"
    );
    assert!(
        peak(&samples[BAR + 1_000..]) < 1e-3,
        "nothing sounds past end_bar"
    );
}

#[test]
fn a_song_record_pass_keeps_an_empty_unlooped_song_running_past_its_end() {
    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(BPM);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.set_record_extend(true);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render(&rack, &mut mixer, BAR + 5_000);
    assert!(
        !runtime.finished(),
        "recording must not stop at the empty song's end"
    );
    assert!(
        runtime.playhead_tick() >= u64::from(TICKS_PER_BAR),
        "the playhead advances into the next bar"
    );

    runtime.set_record_extend(false);
    render(&rack, &mut mixer, BAR + 5_000);
    assert!(
        runtime.finished(),
        "the unlooped song ends once the record pass is over"
    );
}

#[test]
fn seek_while_stopped_starts_on_the_requested_bar() {
    let mut rack = rack_with_silent_current_audible_slot();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)), "bar 0 silent");
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.request_seek(u64::from(TICKS_PER_BAR));
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let samples = render(&rack, &mut mixer, 2_000);
    let first = first_sound(&samples).expect("seeked bar 1 starts immediately");
    assert!(first <= 32, "the seek landed on bar 1's downbeat: {first}");
    assert!(runtime.playhead_tick() >= u64::from(TICKS_PER_BAR));
}

#[test]
fn seek_while_playing_lands_on_the_requested_bar() {
    let mut rack = rack_with_silent_current_audible_slot();
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    set_arrangement(&mut rack, arrangement);

    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let before = render(&rack, &mut mixer, 2_000);
    assert!(peak(&before) < 1e-4, "bar 0 is silent");

    runtime.request_seek(u64::from(TICKS_PER_BAR));
    let after = render(&rack, &mut mixer, 2_000);
    let first = first_sound(&after).expect("the seeked bar sounds without stopping");
    assert!(first <= BLOCK * 2, "seek lands on the next block: {first}");
}

#[test]
fn every_device_stays_bar_aligned_across_different_grids() {
    let mut rack = rack_with_silent_current_audible_slot();
    let second = rack.add(DeviceKind::Acid).expect("second device");
    let number = rack.devices()[second].number;
    {
        let device = rack.device_mut_at(second).expect("second device");
        device
            .bank
            .replace(1, Pattern::empty_in(Grid::ThirtySecond));
        device.bank.select(0);
        device
            .state
            .set_pattern(Arc::new(Pattern::empty_in(Grid::ThirtySecond)));
    }
    let mut arrangement = Arrangement::default();
    assert!(arrangement.place_bank(1, 0, id(0, 0)));
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    assert!(arrangement.place_bank(number, 0, id(0, 0)));
    arrangement
        .track_mut_or_insert(number)
        .placements
        .push(Placement {
            start_bar: 1,
            bars: 1,
            clip: ClipRef::Bank(id(0, 1)),
        });
    arrangement.tidy();
    set_arrangement(&mut rack, arrangement);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render(&rack, &mut mixer, BAR);
    // At the bar line both grids wrap to step 0 together.
    assert_eq!(
        rack.devices()[0]
            .state
            .position
            .load(std::sync::atomic::Ordering::Relaxed),
        0
    );
    assert_eq!(
        rack.devices()[1]
            .state
            .position
            .load(std::sync::atomic::Ordering::Relaxed),
        0
    );
}

#[test]
fn switching_back_to_pattern_source_plays_the_live_pattern_bit_identically() {
    // A control rack in pattern source.
    // A control rack in pattern source, after the same silent pre-roll the song instance renders.
    let control = Rack::from_saved(&SavedState::default());
    control.set_tempo_bpm(BPM);
    let mut control_mixer = Mixer::new(RATE, BLOCK, control.bus(), false);
    render(&control, &mut control_mixer, 1_024 + BLOCK);
    control.set_transport(Transport::Playing);
    let expected = render(&control, &mut control_mixer, 4_096);

    // The same rack in song source (empty song = silence), stopped, then back to pattern source.
    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(BPM);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let silent_song = render(&rack, &mut mixer, 1_024);
    assert!(peak(&silent_song) < 1e-4, "an empty song plays silence");
    rack.set_transport(Transport::Stopped);
    runtime.set_source(PlaybackSource::Pattern);
    runtime.request_seek(0);
    runtime.set_finished(false);
    render(&rack, &mut mixer, BLOCK);
    rack.set_transport(Transport::Playing);
    let actual = render(&rack, &mut mixer, 4_096);
    assert_eq!(
        actual, expected,
        "pattern source is unchanged and bit-identical"
    );
}

#[test]
fn stepping_the_song_playhead_moves_by_bars_clamps_and_leaves_pattern_source_playing() {
    use acid_app::song::step_playhead;
    let mut rack = Rack::from_saved(&SavedState::default());
    let runtime = rack.song_runtime_arc();
    runtime.publish_playhead(u64::from(TICKS_PER_BAR) * 2);
    runtime.set_finished(true);

    let tick = step_playhead(&mut rack, 1);
    assert_eq!(tick, u64::from(TICKS_PER_BAR) * 3);
    assert_eq!(runtime.playhead_tick(), tick, "the playhead is published");
    assert_eq!(runtime.take_seek(), Some(tick), "readers are told to seek");
    assert!(!runtime.finished(), "a step clears the finished latch");

    runtime.set_finished(true);
    let tick = step_playhead(&mut rack, -1);
    assert_eq!(tick, u64::from(TICKS_PER_BAR) * 2);
    assert_eq!(runtime.take_seek(), Some(tick));
    assert!(!runtime.finished());

    // Backward clamps at bar zero rather than wrapping.
    runtime.publish_playhead(u64::from(TICKS_PER_BAR) / 2);
    assert_eq!(step_playhead(&mut rack, -1), 0);
    runtime.publish_playhead(0);
    assert_eq!(step_playhead(&mut rack, -1), 0);

    // Pattern playback is not interrupted: the source and the transport are untouched.
    runtime.set_source(PlaybackSource::Pattern);
    runtime.publish_playhead(u64::from(TICKS_PER_BAR) * 2);
    rack.set_transport(Transport::Playing);
    let tick = step_playhead(&mut rack, 1);
    assert_eq!(tick, u64::from(TICKS_PER_BAR) * 3);
    assert_eq!(runtime.source(), PlaybackSource::Pattern);
    assert_eq!(rack.transport(), Transport::Playing);
}
