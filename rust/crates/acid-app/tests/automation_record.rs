//! Automation recording over an existing lane through the record controller: overdub, replace, touch
//! release and a MIDI CC base move.

use std::sync::Arc;

use acid_app::arrangement::Arrangement;
use acid_app::automation::{AutomationLane, AutomationTarget, Curve};
use acid_app::device::{BusState, GlobalMix, Rack};
use acid_app::knobs::Knob;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{self, DeviceScope, MidiInput, PerformanceTarget};
use acid_app::midi::route::InputFilter;
use acid_app::persist::SavedState;
use acid_app::record::{Controller, Phase, RecordMode};
use acid_app::song::{PlaybackSource, SongRuntime};
use acid_app::state::SharedState;
use acid_app::ui::PanelState;

fn cutoff_lane() -> AutomationLane {
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    acid_app::automation::set_point(&mut lane.points, 0, 0.1, Curve::Linear);
    acid_app::automation::set_point(&mut lane.points, 60, 0.2, Curve::Linear);
    lane
}

fn rack_with_cutoff_lane() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    arrangement.track_mut_or_insert(1).automation = vec![cutoff_lane()];
    *rack.arrangement_mut() = arrangement;
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack
}

fn start_over_lane(mode: RecordMode) -> (Rack, PanelState, Controller, f32) {
    let mut rack = rack_with_cutoff_lane();
    let mut panel = PanelState::default();
    panel.record.targets.clip = false;
    panel.record.targets.song = true;
    panel.record.arms_mut(1).note = false;
    panel.record.arms_mut(1).auto = true;
    panel.record.mode = mode;
    let base = rack.state().cutoff.get();
    let mut controller = Controller::new();
    controller.check_manual(&rack, &mut panel);
    rack.song_runtime().publish_playhead(0);
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);
    (rack, panel, controller, base)
}

fn recorded_lane(rack: &Rack) -> Vec<(u32, f32)> {
    rack.arrangement()
        .track(1)
        .and_then(|track| track.automation.first())
        .expect("automation lane recorded")
        .points
        .iter()
        .map(|point| (point.tick, point.value))
        .collect()
}

#[test]
fn overdub_writes_over_an_existing_lane_without_dropping_old_points() {
    let (mut rack, mut panel, mut controller, _base) = start_over_lane(RecordMode::Overdub);
    rack.state().cutoff.set(0.9);
    rack.song_runtime().publish_playhead(12);
    controller.pump(&mut rack, &mut panel);
    let points = recorded_lane(&rack);
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 0 && (*value - 0.1).abs() < 1e-4),
        "the old head point survives: {points:?}"
    );
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 60 && (*value - 0.2).abs() < 1e-4),
        "the old tail point survives: {points:?}"
    );
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 12 && (*value - 0.9).abs() < 1e-4),
        "the new point is written over the lane: {points:?}"
    );

    // The hold window elapses and writes the return point.
    rack.song_runtime().publish_playhead(24);
    controller.pump(&mut rack, &mut panel);
    let points = recorded_lane(&rack);
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 24 && (*value - 0.1).abs() < 1e-4),
        "touch release writes the return point: {points:?}"
    );
    assert!(
        points.iter().any(|(tick, _)| *tick == 60),
        "overdub still keeps the far old point: {points:?}"
    );
}

#[test]
fn replace_clears_the_existing_lane_on_first_touch() {
    let (mut rack, mut panel, mut controller, base) = start_over_lane(RecordMode::Replace);
    rack.state().cutoff.set(0.9);
    rack.song_runtime().publish_playhead(12);
    controller.pump(&mut rack, &mut panel);
    let points = recorded_lane(&rack);
    assert_eq!(
        points.iter().map(|(tick, _)| *tick).collect::<Vec<_>>(),
        vec![12],
        "first touch in Replace drops the old points: {points:?}"
    );
    assert!((points[0].1 - 0.9).abs() < 1e-4);

    rack.song_runtime().publish_playhead(24);
    controller.pump(&mut rack, &mut panel);
    let points = recorded_lane(&rack);
    assert!(
        points.iter().all(|(tick, _)| *tick == 12 || *tick == 24),
        "old points stay gone after the release point: {points:?}"
    );
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 24 && (*value - base).abs() < 1e-4),
        "touch release returns to the pre-pass base {base}: {points:?}"
    );
}

fn bus_for(
    shared: &Arc<SharedState>,
    performance: &Arc<performance::PerformanceState>,
) -> BusState {
    BusState {
        slots: vec![Arc::clone(shared)],
        routes: vec![InputFilter::everything()],
        global: Arc::new(GlobalMix::default()),
        numbers: vec![1],
        performance: Arc::clone(performance),
        song: SongRuntime::new(),
    }
}

#[test]
fn a_midi_cc_base_write_records_over_an_existing_lane() {
    let (mut rack, mut panel, mut controller, _base) = start_over_lane(RecordMode::Overdub);
    let performance = rack.performance_arc();
    performance.bind(
        MidiInput::Cc {
            channel: Some(0),
            cc: 40,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob: Knob::Cutoff,
        },
    );
    let shared = rack.state_arc();
    let bus = bus_for(&shared, &performance);
    for value in [0u8, 127] {
        assert!(
            performance::apply(
                &performance,
                &bus,
                "controller",
                MidiEvent::ControlChange {
                    channel: 0,
                    cc: 40,
                    value,
                },
            ),
            "the mapped controller reaches the face control"
        );
    }
    assert!(
        (rack.state().cutoff.get() - 1.0).abs() < 1e-4,
        "the CC wrote the manual base: {}",
        rack.state().cutoff.get()
    );
    rack.song_runtime().publish_playhead(12);
    controller.pump(&mut rack, &mut panel);
    let points = recorded_lane(&rack);
    assert!(
        points
            .iter()
            .any(|(tick, value)| *tick == 12 && (*value - 1.0).abs() < 1e-4),
        "a MIDI CC base move records in the pass: {points:?}"
    );
    assert!(
        points.iter().any(|(tick, _)| *tick == 0),
        "overdub keeps the old lane: {points:?}"
    );
}
