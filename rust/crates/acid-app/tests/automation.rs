use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::arrangement::{Arrangement, CompiledSong};
use acid_app::audio::mixer::Mixer;
use acid_app::audio::renderer::AudioRenderer;
use acid_app::automation::{
    self, AutoMode, AutomationLane, AutomationPoint, AutomationTarget, ClipEnvelope, Curve,
    Recorder, ValueKind,
};
use acid_app::device::{DeviceKind, Rack, Transport};
use acid_app::persist::SavedState;
use acid_app::record::{Controls, Phase};
use acid_app::song::{PlaybackSource, SongSync};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;

fn point(tick: u32, value: f32, curve: Curve) -> AutomationPoint {
    AutomationPoint { tick, value, curve }
}

#[test]
fn evaluate_holds_linear_and_smooth_between_points() {
    let pts = [point(0, 0.0, Curve::Linear), point(10, 1.0, Curve::Linear)];
    assert_eq!(automation::evaluate(&pts, 0), 0.0);
    assert_eq!(automation::evaluate(&pts, 10), 1.0);
    assert!((automation::evaluate(&pts, 5) - 0.5).abs() < 1e-5);
    assert_eq!(automation::evaluate(&pts, 100), 1.0);
    let hold = [point(0, 0.25, Curve::Hold), point(10, 0.75, Curve::Linear)];
    assert_eq!(automation::evaluate(&hold, 9), 0.25);
    let smooth = [point(0, 0.0, Curve::Smooth), point(10, 1.0, Curve::Linear)];
    assert!((automation::evaluate(&smooth, 5) - 0.5).abs() < 1e-5);
    let t = 0.2f32;
    assert!((automation::evaluate(&smooth, 2) - (3.0 * t * t - 2.0 * t * t * t)).abs() < 1e-4);
    let clamped = [point(0, -1.0, Curve::Linear), point(10, 2.0, Curve::Linear)];
    assert_eq!(automation::evaluate(&clamped, 0), 0.0);
    assert_eq!(automation::evaluate(&clamped, 10), 1.0);
    assert_eq!(automation::evaluate(&[], 4), 0.0);
    let mut lane = AutomationLane::new(AutomationTarget::Master);
    assert_eq!(automation::lane_value(&lane, 0), None);
    lane.points.push(point(0, 0.3, Curve::Linear));
    assert_eq!(automation::lane_value(&lane, 0), Some(0.3));
    lane.enabled = false;
    assert_eq!(automation::lane_value(&lane, 0), None);
}

#[test]
fn point_helpers_keep_order_and_replace_ticks() {
    let mut pts = Vec::new();
    automation::set_point(&mut pts, 10, 2.0, Curve::Linear);
    automation::set_point(&mut pts, 0, -1.0, Curve::Hold);
    automation::set_point(&mut pts, 5, 0.5, Curve::Smooth);
    assert_eq!(
        pts.iter().map(|p| p.tick).collect::<Vec<_>>(),
        vec![0, 5, 10]
    );
    assert_eq!(pts[0].value, 0.0);
    assert_eq!(pts[2].value, 1.0);
    automation::set_point(&mut pts, 5, 0.25, Curve::Linear);
    assert_eq!(pts[1].value, 0.25);
    assert_eq!(pts[1].curve, Curve::Linear);
    automation::move_point(&mut pts, 1, 7, 0.75);
    assert_eq!(
        pts.iter().map(|p| p.tick).collect::<Vec<_>>(),
        vec![0, 7, 10]
    );
    assert_eq!(pts[1].value, 0.75);
    automation::remove_points_between(&mut pts, 7, 10);
    assert_eq!(pts.len(), 1);
    automation::set_point(&mut pts, 2, 0.4, Curve::Linear);
    automation::remove_point(&mut pts, 0);
    assert_eq!(pts[0].tick, 2);
}

#[test]
fn target_serde_round_trips_every_variant_and_unknowns_drop() {
    for target in AutomationTarget::catalogue(Some((1, DeviceKind::Acid)))
        .into_iter()
        .chain(AutomationTarget::catalogue(None))
    {
        let json = serde_json::to_value(target).unwrap();
        let back: AutomationTarget = serde_json::from_value(json).unwrap();
        assert_eq!(back, target);
        assert!(!target.param_label().is_empty());
        assert!(matches!(
            target.value_kind(),
            ValueKind::Switch | ValueKind::Continuous
        ));
    }
    for target in AutomationTarget::catalogue(Some((1, DeviceKind::Acid))) {
        assert_ne!(
            target,
            AutomationTarget::Knob {
                device: 1,
                knob: acid_app::knobs::Knob::Waveform,
            },
            "Waveform is categorical and not automatable"
        );
    }
    assert!(
        automation::read_base(
            AutomationTarget::Knob {
                device: 1,
                knob: acid_app::knobs::Knob::Waveform,
            },
            &Rack::from_saved(&SavedState::default()),
        )
        .is_none()
    );
    let mut waveform_lane = vec![AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: acid_app::knobs::Knob::Waveform,
    })];
    automation::sanitize_lanes(&mut waveform_lane, Some(1), &[1]);
    assert!(waveform_lane.is_empty());
    let unknown: AutomationTarget =
        serde_json::from_value(serde_json::json!({"control":"nope"})).unwrap();
    assert_eq!(unknown, AutomationTarget::Unknown);
    let mut lanes = vec![AutomationLane::new(unknown)];
    automation::sanitize_lanes(&mut lanes, None, &[1]);
    assert!(lanes.is_empty());
}

#[test]
fn catalogue_offers_tone_dials_only_to_kinds_that_have_a_tone_stage() {
    for kind in [
        DeviceKind::Drums,
        DeviceKind::Junior,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
    ] {
        assert!(
            !AutomationTarget::catalogue(Some((1, kind)))
                .iter()
                .any(|target| matches!(target, AutomationTarget::Knob { .. })),
            "{kind:?} has no shared tone stage"
        );
    }
    for kind in [
        DeviceKind::Acid,
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Texzy,
        DeviceKind::RePlayer,
        DeviceKind::Chopper,
    ] {
        let knobs = AutomationTarget::catalogue(Some((1, kind)))
            .into_iter()
            .filter(|target| matches!(target, AutomationTarget::Knob { .. }))
            .count();
        assert_eq!(knobs, 6, "{kind:?} offers its six dials");
    }
}

#[test]
fn automation_catalogues_offer_nine_effect_knobs() {
    let track = AutomationTarget::catalogue(Some((1, DeviceKind::Acid)));
    for knob in 0..=8u8 {
        assert!(
            track.contains(&AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob,
            }),
            "the track catalogue should offer effect knob {knob}"
        );
    }
    let rack = AutomationTarget::catalogue(None);
    for knob in 0..=8u8 {
        assert!(
            rack.contains(&AutomationTarget::RackEffectKnob { slot: 0, knob }),
            "the rack catalogue should offer effect knob {knob}"
        );
    }

    let mut song = CompiledSong::default();
    let mut lane = AutomationLane::new(AutomationTarget::EffectKnob {
        device: 1,
        slot: 0,
        knob: 8,
    });
    automation::set_point(&mut lane.points, 0, 0.73, Curve::Hold);
    songs_set_track(&mut song, 1, vec![lane]);
    let clip = automation::ClipContext::default();
    let strip = automation::strip_overrides(Some(&song), &clip, 1, 0);
    assert_eq!(
        strip.slots[0].knobs[8],
        Some(0.73),
        "a track lane targeting knob 8 writes the slot's ninth knob"
    );

    let mut rack_song = CompiledSong::default();
    let mut rack_lane = AutomationLane::new(AutomationTarget::RackEffectKnob { slot: 0, knob: 8 });
    automation::set_point(&mut rack_lane.points, 0, 0.27, Curve::Hold);
    rack_song.rack_automation.push(rack_lane);
    let rack_ov = automation::rack_overrides(Some(&rack_song), 0);
    assert_eq!(
        rack_ov.slots[0].knobs[8],
        Some(0.27),
        "a rack lane targeting knob 8 writes the rack slot's ninth knob"
    );
}

#[test]
fn shown_automation_is_the_song_value_while_playing_and_empty_when_stopped() {
    use acid_app::automation::shown_automation;
    use acid_app::knobs::Knob;
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    assert_eq!(
        shown_automation(&rack).device.knob(Knob::Cutoff),
        None,
        "stopped shows nothing"
    );
    rack.set_transport(Transport::Playing);
    let shown = shown_automation(&rack);
    assert_eq!(shown.device.knob(Knob::Cutoff), Some(0.2));
    assert_eq!(shown.device.knob(Knob::Decay), None);
}

#[test]
fn shown_automation_follows_pattern_clip_envelopes() {
    use acid_app::automation::shown_automation;
    use acid_app::knobs::Knob;
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.song_runtime().set_source(PlaybackSource::Pattern);
    rack.device_mut()
        .state
        .set_pattern(Arc::new(Pattern::from_steps_in(
            Grid::Sixteenth,
            [Step::rest(); 16],
        )));
    rack.device_mut().set_clip_envelopes(
        0,
        vec![
            ClipEnvelope {
                target: AutomationTarget::Knob {
                    device: 1,
                    knob: Knob::Cutoff,
                },
                points: vec![point(0, 0.2, Curve::Linear), point(48, 0.8, Curve::Linear)],
            },
            ClipEnvelope {
                target: AutomationTarget::Volume { device: 1 },
                points: vec![point(0, 0.4, Curve::Hold)],
            },
        ],
    );
    rack.publish_clip_envelopes();
    rack.state()
        .position
        .store(8, std::sync::atomic::Ordering::Relaxed);
    rack.set_transport(Transport::Playing);
    let shown = shown_automation(&rack);
    assert_eq!(
        shown.device.knob(Knob::Cutoff),
        Some(0.8),
        "the envelope at the current step's tick drives the face dial"
    );
    assert_eq!(shown.strip.volume, Some(0.4));
    assert_eq!(
        shown.rack.master, None,
        "pattern source has no rack automation"
    );
    rack.set_transport(Transport::Stopped);
    assert_eq!(shown_automation(&rack).device.knob(Knob::Cutoff), None);
}

#[test]
fn sanitize_lanes_drops_mismatched_and_cleans_points() {
    let mut lanes = vec![
        AutomationLane::new(AutomationTarget::Knob {
            device: 2,
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        AutomationLane::new(AutomationTarget::Master),
    ];
    lanes[1].points = vec![
        point(10, 0.9, Curve::Linear),
        point(0, 2.0, Curve::Hold),
        point(10, 0.1, Curve::Smooth),
        point(5, f32::NAN, Curve::Linear),
    ];
    lanes[1].enabled = false;
    automation::sanitize_lanes(&mut lanes, Some(1), &[1]);
    assert_eq!(lanes.len(), 1);
    assert_eq!(
        lanes[0].target,
        AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }
    );
    assert_eq!(lanes[0].points.len(), 2);
    assert_eq!(lanes[0].points[0].value, 1.0);
    assert_eq!(lanes[0].points[1].curve, Curve::Smooth);
    assert!(!lanes[0].enabled);
}

#[test]
fn read_base_and_overrides_route_every_target() {
    let rack = Rack::from_saved(&SavedState::default());
    let mut song = CompiledSong::default();
    let mut strip_lanes = Vec::new();
    for target in AutomationTarget::catalogue(Some((1, DeviceKind::Acid))) {
        assert!(automation::read_base(target, &rack).is_some(), "{target:?}");
        let mut lane = AutomationLane::new(target);
        automation::set_point(&mut lane.points, 0, 1.0, Curve::Hold);
        strip_lanes.push(lane);
    }
    songs_set_track(&mut song, 1, strip_lanes);
    for target in AutomationTarget::catalogue(None) {
        assert!(
            automation::read_rack_base(target, &rack).is_some(),
            "{target:?}"
        );
        let mut lane = AutomationLane::new(target);
        automation::set_point(&mut lane.points, 0, 1.0, Curve::Hold);
        song.rack_automation.push(lane);
    }
    let clip = automation::ClipContext::default();
    let dev = automation::device_overrides(Some(&song), &clip, 1, 0);
    let strip = automation::strip_overrides(Some(&song), &clip, 1, 0);
    let rack_ov = automation::rack_overrides(Some(&song), 0);
    assert_eq!(dev.swing, Some(1.0));
    for knob in acid_app::knobs::Knob::ALL
        .iter()
        .filter(|knob| matches!(knob.kind(), acid_app::knobs::Kind::Dial))
    {
        assert_eq!(dev.knob(*knob), Some(1.0), "{knob:?}");
    }
    assert_eq!(strip.volume, Some(1.0));
    assert_eq!(strip.pan, Some(1.0));
    assert_eq!(strip.mute, Some(1.0));
    assert_eq!(strip.sends_pre, Some(1.0));
    assert_eq!(strip.sends, [Some(1.0), Some(1.0)]);
    assert_eq!(strip.global_sends, [Some(1.0), Some(1.0)]);
    assert_eq!(strip.eq_on, Some(1.0));
    assert_eq!(strip.eq, [Some(1.0); automation::EqBand::ALL.len()]);
    for slot in &strip.slots {
        assert_eq!(slot.on, Some(1.0));
        assert_eq!(slot.knobs, [Some(1.0); acid_app::state::FX_KNOBS]);
        assert_eq!(slot.switches, [Some(1.0); acid_app::state::FX_SWITCHES]);
    }
    assert_eq!(rack_ov.master, Some(1.0));
    assert_eq!(rack_ov.tempo, Some(1.0));
    assert_eq!(rack_ov.eq_on, Some(1.0));
    assert_eq!(rack_ov.eq, [Some(1.0); automation::EqBand::ALL.len()]);
    for slot in &rack_ov.slots {
        assert_eq!(slot.on, Some(1.0));
        assert_eq!(slot.knobs, [Some(1.0); acid_app::state::FX_KNOBS]);
        assert_eq!(slot.switches, [Some(1.0); acid_app::state::FX_SWITCHES]);
    }
    let none_dev = automation::device_overrides(None, &clip, 1, 0);
    assert_eq!(none_dev, automation::DeviceOverrides::default());
    let none_strip = automation::strip_overrides(None, &clip, 1, 0);
    assert_eq!(none_strip, automation::StripOverrides::default());
    let none_rack = automation::rack_overrides(None, 0);
    assert_eq!(none_rack, automation::RackOverrides::default());
    assert_eq!(
        automation::playback_tick(PlaybackSource::Song, true, 5),
        Some(5)
    );
    assert_eq!(
        automation::playback_tick(PlaybackSource::Pattern, true, 5),
        None
    );
    assert_eq!(
        automation::playback_tick(PlaybackSource::Song, false, 5),
        None
    );
}

#[test]
fn a_pan_lane_maps_between_its_zero_to_one_domain_and_the_strip_pan() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let target = AutomationTarget::Pan { device: 1 };
    rack.device_mut().state.pan.set(0.0);
    assert_eq!(
        automation::read_base(target, &rack),
        Some(0.5),
        "a centred strip is half way in the lane domain"
    );
    rack.device_mut().state.pan.set(-1.0);
    assert_eq!(automation::read_base(target, &rack), Some(0.0));
    rack.device_mut().state.pan.set(1.0);
    assert_eq!(automation::read_base(target, &rack), Some(1.0));

    let mut song = CompiledSong::default();
    let mut lane = AutomationLane::new(target);
    automation::set_point(&mut lane.points, 0, 0.5, Curve::Hold);
    songs_set_track(&mut song, 1, vec![lane]);
    let clip = automation::ClipContext::default();
    let strip = automation::strip_overrides(Some(&song), &clip, 1, 0);
    assert_eq!(
        strip.pan,
        Some(0.0),
        "a lane at the centre of 0..=1 overrides to a centred strip pan"
    );
}

fn songs_set_track(song: &mut CompiledSong, device: usize, lanes: Vec<AutomationLane>) {
    song.tracks.push(acid_app::arrangement::CompiledTrack {
        device,
        placements: Vec::new(),
        automation: lanes,
    });
}

#[test]
fn tempo_target_maps_bpm_and_round_trips() {
    use acid_app::automation::{
        ShownAutomation, rack_overrides, read_rack_base, tempo_from_lane, tempo_to_lane,
    };

    assert_eq!(tempo_from_lane(0.0), 40.0);
    assert_eq!(tempo_from_lane(1.0), 300.0);
    assert_eq!(tempo_from_lane(-1.0), 40.0, "clamps below the range");
    assert_eq!(tempo_from_lane(2.0), 300.0, "clamps above the range");
    assert!(
        (tempo_from_lane(tempo_to_lane(92.0)) - 92.0).abs() < 1e-3,
        "a BPM survives the lane round trip"
    );
    assert_eq!(tempo_to_lane(0.0), 0.0);
    assert_eq!(tempo_to_lane(1000.0), 1.0);
    assert!((tempo_to_lane(tempo_from_lane(0.25)) - 0.25).abs() < 1e-5);

    let tempo = AutomationTarget::Tempo;
    let catalogue = AutomationTarget::catalogue(None);
    let position = |target: AutomationTarget| {
        catalogue
            .iter()
            .position(|each| *each == target)
            .unwrap_or_else(|| panic!("{target:?} is in the RACK catalogue"))
    };
    assert_eq!(
        position(AutomationTarget::Tempo),
        position(AutomationTarget::Master) + 1,
        "TEMPO sits immediately after MASTER in the RACK row"
    );
    assert_eq!(tempo.param_label(), "TEMPO");
    assert_eq!(tempo.value_kind(), ValueKind::Continuous);
    assert!(tempo.is_automatable());
    assert_eq!(tempo.device(), None);
    assert_eq!(tempo.with_device(1), None);

    let wire = serde_json::to_value(tempo).unwrap();
    assert_eq!(wire["control"], "tempo");
    let back: AutomationTarget = serde_json::from_value(wire).unwrap();
    assert_eq!(back, tempo);
    let qualified: AutomationTarget =
        serde_json::from_value(serde_json::json!({"control": "tempo", "device": 1})).unwrap();
    assert_eq!(qualified, AutomationTarget::Unknown);
    let mut dropped = vec![AutomationLane::new(qualified)];
    automation::sanitize_lanes(&mut dropped, None, &[1]);
    assert!(dropped.is_empty(), "a device-qualified tempo is dropped");

    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(92.0);
    assert_eq!(
        read_rack_base(AutomationTarget::Tempo, &rack),
        Some(tempo_to_lane(92.0))
    );
    let mut song = CompiledSong::default();
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(&mut lane.points, 0, 0.5, Curve::Hold);
    song.rack_automation.push(lane);
    let overrides = rack_overrides(Some(&song), 0);
    assert_eq!(overrides.tempo, Some(0.5));
    let shown = ShownAutomation {
        rack: overrides,
        ..ShownAutomation::default()
    };
    assert_eq!(shown.value_for(AutomationTarget::Tempo), Some(0.5));
}

#[test]
fn seconds_at_tick_follows_the_tempo_curve() {
    use acid_app::automation::seconds_at_tick;
    use acid_app::ui::display::song_seconds;

    assert_eq!(seconds_at_tick(0, None, 120.0), 0.0);
    assert_eq!(seconds_at_tick(96, None, 120.0), song_seconds(96, 120.0));
    assert_eq!(seconds_at_tick(96, None, 120.0), 2.0);

    let mut disabled = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut disabled.points,
        0,
        automation::tempo_to_lane(240.0),
        Curve::Hold,
    );
    disabled.enabled = false;
    assert_eq!(
        seconds_at_tick(96, Some(&disabled), 120.0),
        song_seconds(96, 120.0),
        "a disabled tempo lane equals the manual linear formula"
    );

    let empty = AutomationLane::new(AutomationTarget::Tempo);
    assert_eq!(
        seconds_at_tick(96, Some(&empty), 120.0),
        song_seconds(96, 120.0),
        "an empty tempo lane equals the manual linear formula"
    );

    let mut constant = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut constant.points,
        0,
        automation::tempo_to_lane(240.0),
        Curve::Hold,
    );
    assert_eq!(seconds_at_tick(0, Some(&constant), 120.0), 0.0);
    let constant_seconds = seconds_at_tick(96, Some(&constant), 120.0);
    assert!(
        (constant_seconds - song_seconds(96, 240.0)).abs() < 1e-3,
        "a constant 240 BPM lane gives one second per bar: {constant_seconds}"
    );

    let mut ramp = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut ramp.points,
        0,
        automation::tempo_to_lane(120.0),
        Curve::Linear,
    );
    automation::set_point(
        &mut ramp.points,
        192,
        automation::tempo_to_lane(240.0),
        Curve::Linear,
    );
    let mut reference = 0.0f32;
    for tick in 0..192u32 {
        let value = automation::lane_value(&ramp, tick).expect("ramp evaluates");
        reference += 2.5 / automation::tempo_from_lane(value);
    }
    let curved = seconds_at_tick(192, Some(&ramp), 120.0);
    assert!(
        (curved - reference).abs() < 0.02,
        "the 120 to 240 ramp agrees with a one-tick reference: {curved} vs {reference}"
    );
    assert!(seconds_at_tick(u64::MAX, Some(&ramp), 120.0).is_finite());
}

#[test]
fn a_manual_tempo_move_leaves_an_existing_tempo_lane_unchanged() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(180.0),
        Curve::Hold,
    );
    let points = lane.points.clone();
    arrangement.rack_automation.push(lane);
    *rack.arrangement_mut() = arrangement;

    assert_eq!(
        automation::read_rack_base(AutomationTarget::Tempo, &rack),
        Some(automation::tempo_to_lane(120.0))
    );
    rack.set_tempo_bpm(150.0);
    assert_eq!(
        automation::read_rack_base(AutomationTarget::Tempo, &rack),
        Some(automation::tempo_to_lane(150.0)),
        "the manual base follows the tempo change"
    );
    assert_eq!(
        rack.arrangement().rack_automation[0].points,
        points,
        "the lane's points are untouched by a manual tempo move"
    );
}

#[test]
fn a_midi_tempo_fader_leaves_a_tempo_lane_and_saved_bpm_alone_while_a_song_plays() {
    use acid_app::midi::performance::{
        Binding, MidiInput, PerformanceMap, PerformanceTarget, cc_value,
    };
    use acid_app::midi::route::Router;
    use acid_app::persist::rack_to_saved;

    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    let rack = tempo_song_rack(pattern, vec![tempo_lane(240.0)], 4);
    let lane_before = rack.arrangement().rack_automation.clone();
    assert_eq!(rack.tempo_bpm(), 120.0);
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 23,
            },
            target: PerformanceTarget::Tempo,
            source: None,
        }],
    });
    let tempo = rack.tempo_cell();
    let mut router = Router::new("controller", tempo);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render_frames(&mut mixer, 12_000);
    assert!(
        runtime.playhead_tick() >= 20,
        "the 240 BPM lane drives the playing song first: {}",
        runtime.playhead_tick()
    );

    let bus = rack.hold();
    // The fader picks up where the manual base already is (120 BPM), then moves to the new value.
    router.on_message(&bus, &[0xB0, 23, 39]);
    router.on_message(&bus, &[0xB0, 23, 64]);
    let expected_manual = automation::tempo_from_lane(cc_value(64));
    assert!(
        (rack.tempo_bpm() - expected_manual).abs() < 1e-3,
        "the learned Tempo CC writes the manual base: {} against {expected_manual}",
        rack.tempo_bpm()
    );
    assert_eq!(
        rack.arrangement().rack_automation,
        lane_before,
        "the Tempo lane's points are untouched by the MIDI fader"
    );
    assert!(
        (rack_to_saved(&rack).bpm - expected_manual).abs() < 1e-3,
        "the saved BPM is the manual base, not the lane BPM: {}",
        rack_to_saved(&rack).bpm
    );
    assert_eq!(
        automation::shown_automation(&rack).value_for(AutomationTarget::Tempo),
        Some(automation::tempo_to_lane(240.0)),
        "the playing song is still driven by the lane"
    );
    let before = runtime.playhead_tick();
    render_frames(&mut mixer, 12_000);
    let advanced = runtime.playhead_tick() - before;
    assert!(
        (20..=28).contains(&advanced),
        "playback stays on the lane's 240 BPM over the new manual base: {advanced}"
    );
}

#[test]
fn a_recording_pass_captures_a_tempo_move() {
    use acid_app::record::RecordMode;

    let rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut controls = Controls::default();
    controls.targets.song = true;
    controls.rack_auto = true;
    controls.snap = true;
    let mut recorder = Recorder::default();
    recorder.begin(&rack);
    let mut arrangement = Arrangement::default();

    rack.set_tempo_bpm(180.0);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 12, &[1]));
    let lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target.is_tempo())
        .expect("the tempo move created a rack Tempo lane");
    assert_eq!(lane.points[0].tick, 12);
    let expected = automation::tempo_to_lane(180.0);
    assert!(
        (lane.points[0].value - expected).abs() < 1e-4,
        "recorded tempo points are normalised lane values"
    );

    // A second sample while the tempo is still held moves the touch point; releasing after the hold window writes the
    // lane's pre-touch base back at the release tick.
    rack.set_tempo_bpm(200.0);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 18, &[1]));
    let lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target.is_tempo())
        .expect("the Tempo lane persists");
    assert_eq!(
        lane.points.iter().map(|p| p.tick).collect::<Vec<_>>(),
        vec![18],
        "the held second sample moved the touch point"
    );
    assert!(
        (lane.points[0].value - automation::tempo_to_lane(200.0)).abs() < 1e-4,
        "the moved point carries the second sample"
    );
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 24, &[1]));
    let lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target.is_tempo())
        .expect("the Tempo lane persists");
    assert!(
        lane.points
            .iter()
            .any(|p| p.tick == 24 && (p.value - automation::tempo_to_lane(120.0)).abs() < 1e-4),
        "touch release writes the pre-touch manual base at the release tick: {:?}",
        lane.points
    );

    // Replace clears a pre-existing Tempo lane on its first touch in the pass, then keeps later touches.
    controls.mode = RecordMode::Replace;
    let mut arrangement = Arrangement::default();
    let mut old_lane = AutomationLane::new(AutomationTarget::Tempo);
    old_lane
        .points
        .push(point(0, automation::tempo_to_lane(150.0), Curve::Linear));
    old_lane
        .points
        .push(point(60, automation::tempo_to_lane(90.0), Curve::Linear));
    arrangement.rack_automation.push(old_lane);
    let mut recorder = Recorder::default();
    recorder.begin(&rack);
    rack.set_tempo_bpm(180.0);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 12, &[1]));
    let lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target.is_tempo())
        .expect("Replace keeps a Tempo lane");
    assert_eq!(
        lane.points.iter().map(|p| p.tick).collect::<Vec<_>>(),
        vec![12],
        "the first Replace touch drops the old Tempo points"
    );
    rack.set_tempo_bpm(190.0);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 18, &[1]));
    let lane = arrangement
        .rack_automation
        .iter()
        .find(|lane| lane.target.is_tempo())
        .expect("Replace keeps a Tempo lane");
    assert!(
        lane.points.iter().all(|p| p.tick == 12 || p.tick == 18),
        "later touches keep only the pass's points: {:?}",
        lane.points
    );
    assert!(
        lane.points.iter().all(|p| p.tick != 0 && p.tick != 60),
        "the old lane points stay cleared"
    );
}

#[test]
fn undo_rec_restores_a_pre_existing_tempo_lane() {
    use acid_app::record::{Controller, RecordTargets};
    use acid_app::ui::PanelState;

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    let mut panel = PanelState::default();
    panel.record.targets = RecordTargets {
        clip: false,
        song: true,
    };
    panel.record.rack_auto = true;
    panel.record.snap = true;
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(150.0),
        Curve::Hold,
    );
    let original = lane.clone();
    *rack.arrangement_mut() = Arrangement {
        rack_automation: vec![lane],
        ..Default::default()
    };
    let mut controller = Controller::new();
    controller.request_record(&mut rack, &mut panel);
    controller.pump(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Recording);

    rack.set_tempo_bpm(180.0);
    controller.pump(&mut rack, &mut panel);
    let recorded = rack.arrangement().rack_automation[0].clone();
    assert_ne!(
        recorded, original,
        "the recording pass wrote the new Tempo point into the lane"
    );
    assert!(
        (recorded.points[0].value - automation::tempo_to_lane(180.0)).abs() < 1e-4,
        "the recorded point is the changed Tempo"
    );

    controller.request_record(&mut rack, &mut panel);
    assert_eq!(panel.record.phase, Phase::Idle);
    assert!(panel.record.undo_available);
    assert!(controller.undo_last_record(&mut rack, &mut panel));
    assert_eq!(
        rack.arrangement().rack_automation,
        vec![original],
        "UNDO REC restores the pre-existing Tempo lane"
    );
}

#[test]
fn recorder_touch_latch_snap_and_replace_basics() {
    let rack = Rack::from_saved(&SavedState::default());
    let mut controls = Controls::default();
    controls.targets.song = true;
    controls.arms_mut(1).auto = true;
    controls.snap = true;
    let base = rack.state().cutoff.get();
    let mut recorder = Recorder::default();
    recorder.begin(&rack);
    let mut arrangement = Arrangement::default();
    rack.state().cutoff.set(0.9);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 12, &[1]));
    let track = arrangement.track(1).unwrap();
    assert_eq!(track.automation.len(), 1);
    assert_eq!(track.automation[0].points[0].tick, 12);
    assert!((track.automation[0].points[0].value - 0.9).abs() < 1e-4);
    // Still holding, then release after the hold window inserts the carried value.
    let _ = recorder.sample(&rack, &mut arrangement, &controls, 24, &[1]);
    let points = arrangement.track(1).unwrap().automation[0].points.clone();
    assert!(
        points
            .iter()
            .any(|p| p.tick >= 24 && (p.value - base).abs() < 1e-4)
    );
    // No AUTO arm -> nothing, and clip-only target records nothing.
    controls.arms_mut(1).auto = false;
    assert!(!recorder.sample(&rack, &mut arrangement, &controls, 30, &[1]));
    controls.targets.song = false;
    controls.arms_mut(1).auto = true;
    assert!(!recorder.sample(&rack, &mut arrangement, &controls, 30, &[1]));
    // Latch with rack arm writes rack_automation.
    controls.targets.song = true;
    controls.auto_mode = AutoMode::Latch;
    controls.arms_mut(1).auto = false;
    controls.rack_auto = true;
    recorder.begin(&rack);
    rack.global_arc().master.set(0.25);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 6, &[1]));
    assert!(!arrangement.rack_automation.is_empty());

    // Replace clears the lane on its first touch in the pass, then keeps later touches.
    controls.auto_mode = AutoMode::Touch;
    controls.mode = acid_app::record::RecordMode::Replace;
    controls.arms_mut(1).auto = true;
    controls.rack_auto = false;
    let mut old_lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: acid_app::knobs::Knob::Cutoff,
    });
    old_lane.points.push(point(0, 0.1, Curve::Linear));
    old_lane.points.push(point(60, 0.2, Curve::Linear));
    arrangement.track_mut_or_insert(1).automation = vec![old_lane];
    let mut recorder = Recorder::default();
    recorder.begin(&rack);
    rack.state().cutoff.set(0.7);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 12, &[1]));
    let lane = &arrangement.track(1).unwrap().automation[0];
    assert_eq!(
        lane.points.iter().map(|p| p.tick).collect::<Vec<_>>(),
        vec![12],
        "first touch in Replace drops the old points"
    );
    rack.state().cutoff.set(0.8);
    assert!(recorder.sample(&rack, &mut arrangement, &controls, 18, &[1]));
    let lane = &arrangement.track(1).unwrap().automation[0];
    assert!(
        lane.points.iter().all(|p| p.tick == 12 || p.tick == 18),
        "later touches keep the pass's new points"
    );
}

#[test]
fn audio_overrides_change_renderer_and_mixer_only_while_song_plays() {
    // Renderer cutoff override while playing a song.
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(300.0);
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    rack.device_mut().state.set_pattern(Arc::new(pattern));
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, PatternBank::id_of(0));
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);

    let make = |with_lane: bool| {
        let mut r = Rack::from_saved(&SavedState::default());
        r.set_tempo_bpm(300.0);
        r.device_mut().state.set_pattern(Arc::new(pattern));
        let mut a = arrangement.clone();
        if with_lane {
            let mut lane = AutomationLane::new(AutomationTarget::Knob {
                device: 1,
                knob: acid_app::knobs::Knob::Cutoff,
            });
            automation::set_point(&mut lane.points, 0, 0.05, Curve::Hold);
            a.track_mut(1).unwrap().automation.push(lane);
        }
        *r.arrangement_mut() = a;
        let mut s = SongSync::new();
        s.mark_dirty();
        s.sync(&r);
        r.song_runtime().set_source(PlaybackSource::Song);
        r.song_runtime().publish_playhead(0);
        r.set_transport(Transport::Playing);
        let state = r.state_arc();
        let mut renderer = AudioRenderer::new(48_000.0, 1, state, 2_048);
        renderer.set_device_number(1);
        let mut buf = vec![0.0f32; 4_096];
        renderer.render_mono(&mut buf);
        buf
    };
    let with_lane = make(true);
    let without = make(false);
    assert_ne!(with_lane, without, "cutoff lane changes the rendered block");
    // Paused/Pattern source ignores song lanes.
    let make_stopped = |source: PlaybackSource, playing: bool| {
        let mut r = Rack::from_saved(&SavedState::default());
        r.set_tempo_bpm(300.0);
        r.device_mut().state.set_pattern(Arc::new(pattern));
        let mut a = arrangement.clone();
        let mut lane = AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        });
        automation::set_point(&mut lane.points, 0, 0.05, Curve::Hold);
        a.track_mut(1).unwrap().automation.push(lane);
        *r.arrangement_mut() = a;
        let mut s = SongSync::new();
        s.mark_dirty();
        s.sync(&r);
        r.song_runtime().set_source(source);
        r.song_runtime().publish_playhead(0);
        if playing {
            r.set_transport(Transport::Playing);
        }
        let state = r.state_arc();
        let mut renderer = AudioRenderer::new(48_000.0, 1, state, 2_048);
        renderer.set_device_number(1);
        let mut buf = vec![0.0f32; 4_096];
        renderer.render_mono(&mut buf);
        buf
    };
    assert_eq!(
        make_stopped(PlaybackSource::Song, false),
        make_stopped(PlaybackSource::Pattern, false),
        "a stopped transport ignores lanes"
    );
    assert_ne!(
        make_stopped(PlaybackSource::Song, true),
        make_stopped(PlaybackSource::Pattern, true),
        "pattern source ignores the song lane"
    );

    // Mixer volume lane changes gain while the manual atomic stays put.
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(300.0);
    rack.device_mut()
        .state
        .set_pattern(Arc::new(Pattern::from_steps_in(
            Grid::Sixteenth,
            [Step::note(Pitch::A, 0); 16],
        )));
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, PatternBank::id_of(0));
    let mut lane = AutomationLane::new(AutomationTarget::Volume { device: 1 });
    automation::set_point(&mut lane.points, 0, 0.1, Curve::Hold);
    arrangement.track_mut(1).unwrap().automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let manual = rack.state().volume.get();
    let mut mixer = Mixer::new(48_000.0, 256, rack.bus(), false);
    let mut left = vec![0.0f32; 4_096];
    let mut right = vec![0.0f32; 4_096];
    mixer.render(&mut left, &mut right);
    assert_eq!(
        rack.state().volume.get(),
        manual,
        "atomics are the manual base"
    );
    let peak = left.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.0);
}

fn render_frames(mixer: &mut Mixer, frames: usize) {
    let mut left = [0.0f32; BLOCK];
    let mut right = [0.0f32; BLOCK];
    let mut remaining = frames;
    while remaining > 0 {
        let n = BLOCK.min(remaining);
        mixer.render(&mut left[..n], &mut right[..n]);
        remaining -= n;
    }
}

fn tempo_lane(bpm: f32) -> AutomationLane {
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(bpm),
        Curve::Hold,
    );
    lane
}

/// One acid device whose bank slot 0 is `pattern`, with bar placements over `bars` and `lanes`.
fn tempo_song_rack(pattern: Pattern, lanes: Vec<AutomationLane>, bars: u32) -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    rack.device_mut().state.set_pattern(Arc::new(pattern));
    let mut arrangement = Arrangement::default();
    for bar in 0..bars {
        assert!(arrangement.place_bank(1, bar, PatternBank::id_of(0)));
    }
    arrangement.rack_automation = lanes;
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack
}

#[test]
fn a_renderer_takes_the_block_tempo_override_without_changing_the_manual_tempo() {
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    let make = || {
        let rack = Rack::from_saved(&SavedState::default());
        rack.set_tempo_bpm(120.0);
        let state = rack.state_arc();
        state.set_pattern(Arc::new(pattern));
        state.set_transport(Transport::Playing);
        let renderer = AudioRenderer::new(RATE, 1, Arc::clone(&state), 4_096);
        (state, renderer)
    };
    let (manual_state, mut manual) = make();
    let mut manual_buf = vec![0.0f32; 5_000];
    manual.render_mono(&mut manual_buf);
    let manual_position = manual_state.position.load(Ordering::Relaxed);
    assert_eq!(manual_state.tempo_bpm.get(), 120.0);

    let (override_state, mut fast) = make();
    let mut override_buf = vec![0.0f32; 5_000];
    fast.render_mono_at(&mut override_buf, Some(240.0));
    let override_position = override_state.position.load(Ordering::Relaxed);
    assert!(
        override_position > manual_position,
        "the override advances the sequencer further: {override_position} vs {manual_position}"
    );
    assert_eq!(
        override_state.tempo_bpm.get(),
        120.0,
        "the manual tempo atomic is never written by the override"
    );
}

#[test]
fn a_tempo_lane_drives_song_playback_and_not_pattern_or_stopped() {
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    let bar_at_120 = 96_000usize;

    // Song playing: 240 BPM lane vs manual 120 over one manual bar (two lane bars).
    let with_lane = tempo_song_rack(pattern, vec![tempo_lane(240.0)], 6);
    let runtime = with_lane.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    with_lane.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, with_lane.bus(), false);
    render_frames(&mut mixer, bar_at_120);
    let lane_tick = runtime.playhead_tick();
    assert_eq!(with_lane.tempo_bpm(), 120.0, "manual tempo stays put");

    let manual = tempo_song_rack(pattern, Vec::new(), 6);
    let manual_runtime = manual.song_runtime_arc();
    manual_runtime.set_source(PlaybackSource::Song);
    manual_runtime.publish_playhead(0);
    manual.set_transport(Transport::Playing);
    let mut manual_mixer = Mixer::new(RATE, BLOCK, manual.bus(), false);
    render_frames(&mut manual_mixer, bar_at_120);
    let manual_tick = manual_runtime.playhead_tick();
    assert!(
        (80..=112).contains(&manual_tick),
        "manual 120 plays about one bar: {manual_tick}"
    );
    assert!(
        (176..=208).contains(&lane_tick),
        "the 240 BPM lane plays about two bars: {lane_tick}"
    );
    assert!(lane_tick > manual_tick + 64);

    // A disabled or point-less Tempo lane falls back to the manual tempo.
    let mut disabled = tempo_lane(240.0);
    disabled.enabled = false;
    let rack = tempo_song_rack(pattern, vec![disabled], 6);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render_frames(&mut mixer, bar_at_120);
    assert!((80..=112).contains(&runtime.playhead_tick()));

    let empty = AutomationLane::new(AutomationTarget::Tempo);
    let rack = tempo_song_rack(pattern, vec![empty], 6);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render_frames(&mut mixer, bar_at_120);
    assert!((80..=112).contains(&runtime.playhead_tick()));

    // Pattern source ignores the song lane and follows manual 120.
    let pattern_with = tempo_song_rack(pattern, vec![tempo_lane(240.0)], 6);
    let state_with = Arc::clone(&pattern_with.devices()[0].state);
    let runtime = pattern_with.song_runtime_arc();
    runtime.set_source(PlaybackSource::Pattern);
    runtime.publish_playhead(0);
    pattern_with.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, pattern_with.bus(), false);
    render_frames(&mut mixer, 9_600);
    let pattern_pos = state_with.position.load(Ordering::Relaxed);

    let pattern_without = tempo_song_rack(pattern, Vec::new(), 6);
    let state_without = Arc::clone(&pattern_without.devices()[0].state);
    let runtime = pattern_without.song_runtime_arc();
    runtime.set_source(PlaybackSource::Pattern);
    runtime.publish_playhead(0);
    pattern_without.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, pattern_without.bus(), false);
    render_frames(&mut mixer, 9_600);
    assert_eq!(
        pattern_pos,
        state_without.position.load(Ordering::Relaxed),
        "pattern playback follows the manual tempo, not the song lane"
    );

    // Stopped and Paused do not advance, and the manual tempo is untouched.
    let rack = tempo_song_rack(pattern, vec![tempo_lane(240.0)], 6);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    render_frames(&mut mixer, 9_600);
    assert_eq!(runtime.playhead_tick(), 0, "stopped does not advance");

    // Pause/resume: the paused rack holds place, and resuming follows the lane again.
    rack.set_transport(Transport::Playing);
    render_frames(&mut mixer, 48_000);
    let before_pause = runtime.playhead_tick();
    assert!(
        (80..=112).contains(&before_pause),
        "a bar at 240 BPM takes one second: {before_pause}"
    );
    assert!(rack.set_transport(Transport::Paused));
    render_frames(&mut mixer, 9_600);
    assert_eq!(
        runtime.playhead_tick(),
        before_pause,
        "paused playback holds the playhead"
    );
    rack.set_transport(Transport::Playing);
    render_frames(&mut mixer, 48_000);
    let after_resume = runtime.playhead_tick();
    assert!(
        after_resume >= before_pause + 80,
        "resuming at 240 BPM advances a bar: {before_pause} -> {after_resume}"
    );
    assert_eq!(rack.tempo_bpm(), 120.0);
}

#[test]
fn a_tempo_lane_follows_seek_bar_step_and_loop_wrap() {
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    // Faster first bar, slower second: the override must follow the playhead's bar.
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(240.0),
        Curve::Hold,
    );
    automation::set_point(
        &mut lane.points,
        96,
        automation::tempo_to_lane(120.0),
        Curve::Hold,
    );

    // One 24k-sample block is half a second, so the 120 BPM second bar advances about a beat (24 ticks), while the
    // stale 240 BPM from bar 0 would advance 48.
    let half_second = |rack: &Rack| -> usize {
        let runtime = rack.song_runtime_arc();
        let before = runtime.playhead_tick();
        let mut mixer = Mixer::new(RATE, 24_000, rack.bus(), false);
        let mut left = vec![0.0f32; 24_000];
        let mut right = vec![0.0f32; 24_000];
        mixer.render(&mut left, &mut right);
        (runtime.playhead_tick() - before) as usize
    };

    // Seek to the slower bar and publish the playhead, as the transport and timeline controls do: the seek block itself
    // resolves at the new tick, not the stale 240 from bar 0.
    let rack = tempo_song_rack(pattern, vec![lane.clone()], 6);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.request_seek(96);
    runtime.publish_playhead(96);
    rack.set_transport(Transport::Playing);
    let advanced = half_second(&rack);
    assert!(
        (20..=28).contains(&advanced),
        "the seek block at 120 BPM advances about a beat: {advanced}"
    );
    assert_eq!(rack.tempo_bpm(), 120.0);

    // Bar-step forward from bar 0 to the slower bar 1: `step_playhead` publishes the target tick, so the step block
    // follows the lane there.
    let mut rack = tempo_song_rack(pattern, vec![lane.clone()], 6);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    assert_eq!(acid_app::song::step_playhead(&mut rack, 1), 96);
    assert_eq!(runtime.playhead_tick(), 96);
    let advanced = half_second(&rack);
    assert!(
        (20..=28).contains(&advanced),
        "the bar-step block at 120 BPM advances about a beat: {advanced}"
    );
    assert_eq!(rack.tempo_bpm(), 120.0);

    // Loop wrap: loop bars 0..2, fast bar 0 and slow bar 1; wrapping returns to the fast bar's tempo.
    let mut arrangement = Arrangement::default();
    for bar in 0..4 {
        assert!(arrangement.place_bank(1, bar, PatternBank::id_of(0)));
    }
    arrangement.rack_automation = vec![lane];
    arrangement.loop_on = true;
    arrangement.loop_in = 0;
    arrangement.loop_out = 2;
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(120.0);
    rack.device_mut().state.set_pattern(Arc::new(pattern));
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    // Bar 0 at 240 (48k samples), bar 1 at 120 (96k samples) -> wraps to bar 0.
    render_frames(&mut mixer, 48_000);
    let at_bar_1 = runtime.playhead_tick();
    assert!(
        (80..=112).contains(&at_bar_1),
        "bar 0 at 240 BPM: {at_bar_1}"
    );
    render_frames(&mut mixer, 96_000);
    let wrapped = runtime.playhead_tick();
    assert!(
        wrapped < 16,
        "bar 1 at 120 played one bar and wrapped to bar 0: {wrapped}"
    );
    // Back on bar 0 the tempo is fast again: 48k samples advances roughly a bar.
    render_frames(&mut mixer, 48_000);
    let after_wrap = runtime.playhead_tick();
    assert!(
        after_wrap >= 80,
        "after wrap bar 0 runs at the lane's 240 BPM: {after_wrap}"
    );
    assert_eq!(rack.tempo_bpm(), 120.0);
}

#[test]
fn an_unlooped_tempo_lane_reaches_its_song_end_without_a_stale_tempo() {
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    // Fast first bar, manual-paced second: after the song ends the live playhead is back in the second bar, where the
    // lane equals the manual 120, so the manual tempo applies with no stale 240 from bar 0.
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(240.0),
        Curve::Hold,
    );
    automation::set_point(
        &mut lane.points,
        96,
        automation::tempo_to_lane(120.0),
        Curve::Hold,
    );
    let rack = tempo_song_rack(pattern, vec![lane], 2);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let mut rendered = 0usize;
    while !runtime.finished() && rendered < 200_000 {
        render_frames(&mut mixer, BLOCK);
        rendered += BLOCK;
    }
    assert!(runtime.finished(), "the unlooped two-bar song finished");
    assert_eq!(rack.tempo_bpm(), 120.0, "the manual tempo base stays put");
    assert_eq!(
        rack.transport(),
        Transport::Playing,
        "the transport stays playing at song end"
    );
    assert!(
        runtime.playhead_tick() < 192,
        "the finished playhead does not keep running past the two-bar end: {}",
        runtime.playhead_tick()
    );
    let shown = automation::shown_automation(&rack);
    assert_eq!(
        shown.value_for(AutomationTarget::Tempo),
        Some(automation::tempo_to_lane(120.0)),
        "the lane at the post-end playhead is the manual BPM, not the stale 240 from bar 0"
    );
    let after_end = runtime.playhead_tick();
    render_frames(&mut mixer, 24_000);
    let advanced = runtime.playhead_tick() - after_end;
    assert!(
        (20..=28).contains(&advanced),
        "after the song end the blocks advance at the manual 120 BPM: {advanced}"
    );
    assert_eq!(rack.tempo_bpm(), 120.0);
}

#[test]
fn all_devices_and_synced_effects_use_the_effective_block_tempo() {
    let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16]);
    let make = |with_lane: bool| {
        let rack = tempo_song_rack(
            pattern,
            if with_lane {
                vec![tempo_lane(240.0)]
            } else {
                Vec::new()
            },
            4,
        );
        let mut rack = rack;
        let second = rack.add(DeviceKind::Acid).expect("second device");
        let number = rack.devices()[second].number;
        rack.device_mut_at(second)
            .unwrap()
            .state
            .set_pattern(Arc::new(Pattern::from_steps_in(
                Grid::Sixteenth,
                [Step::rest(); 16],
            )));
        for bar in 0..4 {
            assert!(
                rack.arrangement_mut()
                    .place_bank(number, bar, PatternBank::id_of(0))
            );
        }
        let mut sync = SongSync::new();
        sync.mark_dirty();
        sync.sync(&rack);
        rack
    };
    let play = |rack: &Rack| -> [usize; 2] {
        let runtime = rack.song_runtime_arc();
        runtime.set_source(PlaybackSource::Song);
        runtime.publish_playhead(0);
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
        render_frames(&mut mixer, 30_000);
        [
            rack.devices()[0].state.position.load(Ordering::Relaxed),
            rack.devices()[1].state.position.load(Ordering::Relaxed),
        ]
    };

    let with_lane = make(true);
    let lane_positions = play(&with_lane);
    assert_eq!(
        lane_positions[0], lane_positions[1],
        "both devices stay bar-aligned under a tempo lane"
    );
    assert_ne!(lane_positions[0], 0, "the sequencer advanced");
    assert_eq!(with_lane.tempo_bpm(), 120.0);

    let manual = make(false);
    let manual_positions = play(&manual);
    assert_eq!(manual_positions[0], manual_positions[1]);
    assert_ne!(
        lane_positions[0], manual_positions[0],
        "the lane moves the devices' sequencers faster than manual 120"
    );
}

#[test]
fn can_take_over_requires_a_capturing_recording_pass() {
    use acid_app::knobs::Knob;

    let cutoff = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    };
    let volume = AutomationTarget::Volume { device: 1 };
    let swing = AutomationTarget::Swing { device: 1 };
    let effect = AutomationTarget::EffectKnob {
        device: 1,
        slot: 0,
        knob: 0,
    };
    let master = AutomationTarget::Master;
    let tempo = AutomationTarget::Tempo;
    let rack_eq = AutomationTarget::RackEqBand {
        band: automation::EqBand::Low,
    };
    let waveform = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Waveform,
    };

    let mut controls = Controls::default();
    controls.arms_mut(1).auto = true;
    controls.phase = Phase::Recording;
    controls.targets.song = true;
    controls.targets.clip = false;
    for target in [cutoff, volume, swing, effect] {
        assert!(
            automation::can_take_over(&controls, target),
            "recording + song + auto arm takes over {target:?}"
        );
    }
    assert!(
        !automation::can_take_over(&controls, master),
        "a rack target needs the rack auto arm"
    );
    assert!(
        !automation::can_take_over(&controls, rack_eq),
        "a rack target needs the rack auto arm"
    );
    assert!(
        !automation::can_take_over(&controls, tempo),
        "Tempo is a rack target and needs the rack auto arm"
    );
    controls.rack_auto = true;
    assert!(automation::can_take_over(&controls, master));
    assert!(automation::can_take_over(&controls, rack_eq));
    assert!(automation::can_take_over(&controls, tempo));

    // Armed, not recording, is still a refusal.
    controls.phase = Phase::Armed;
    assert!(!automation::can_take_over(&controls, cutoff));
    assert!(!automation::can_take_over(&controls, master));
    assert!(!automation::can_take_over(&controls, tempo));
    controls.phase = Phase::Idle;
    assert!(!automation::can_take_over(&controls, cutoff));
    assert!(!automation::can_take_over(&controls, tempo));

    controls.phase = Phase::Recording;
    // Clip-only: device targets accept, rack targets do not.
    controls.targets.song = false;
    controls.targets.clip = true;
    controls.rack_auto = true;
    assert!(automation::can_take_over(&controls, cutoff));
    assert!(automation::can_take_over(&controls, volume));
    assert!(
        !automation::can_take_over(&controls, master),
        "rack automation records to the song only"
    );
    assert!(
        !automation::can_take_over(&controls, tempo),
        "Tempo automation records to the song only"
    );
    // No target lit: nothing.
    controls.targets.clip = false;
    assert!(!automation::can_take_over(&controls, cutoff));

    // Song only: an unarmed device and an unarmed rack refuse.
    controls.targets.song = true;
    controls.arms_mut(1).auto = false;
    controls.rack_auto = false;
    assert!(!automation::can_take_over(&controls, cutoff));
    controls.arms_mut(1).auto = true;
    assert!(automation::can_take_over(&controls, cutoff));
    assert!(
        automation::can_take_over(&controls, AutomationTarget::Volume { device: 1 }),
        "device family shares one arm"
    );
    controls.arms_mut(1).auto = false;
    controls.arms_mut(2).auto = true;
    assert!(
        !automation::can_take_over(&controls, cutoff),
        "another device's arm does not capture device 1"
    );
    // Unknown and non-automatable targets never take over, even with every arm lit.
    controls.arms_mut(1).auto = true;
    controls.rack_auto = true;
    assert!(!automation::can_take_over(
        &controls,
        AutomationTarget::Unknown
    ));
    assert!(!automation::can_take_over(&controls, waveform));
}

#[test]
fn shown_automation_value_for_matches_the_audio_routing() {
    let mut song = CompiledSong::default();
    let device_targets = AutomationTarget::catalogue(Some((1, DeviceKind::Acid)));
    let rack_targets = AutomationTarget::catalogue(None);
    let mut device_lanes = Vec::new();
    for target in &device_targets {
        let mut lane = AutomationLane::new(*target);
        automation::set_point(&mut lane.points, 0, 1.0, Curve::Hold);
        device_lanes.push(lane);
    }
    songs_set_track(&mut song, 1, device_lanes);
    for target in &rack_targets {
        let mut lane = AutomationLane::new(*target);
        automation::set_point(&mut lane.points, 0, 1.0, Curve::Hold);
        song.rack_automation.push(lane);
    }
    let clip = automation::ClipContext::default();
    let shown = automation::ShownAutomation {
        device: automation::device_overrides(Some(&song), &clip, 1, 0),
        strip: automation::strip_overrides(Some(&song), &clip, 1, 0),
        rack: automation::rack_overrides(Some(&song), 0),
    };
    for target in &device_targets {
        assert_eq!(
            shown.value_for(*target),
            Some(1.0),
            "device target {target:?}"
        );
    }
    for target in &rack_targets {
        assert_eq!(
            shown.value_for(*target),
            Some(1.0),
            "rack target {target:?}"
        );
    }
    // A pan lane's 0..=1 value is carried by the strip as -1..=1; `value_for` reads the strip's field.
    let mut pan_song = CompiledSong::default();
    let mut pan_lane = AutomationLane::new(AutomationTarget::Pan { device: 1 });
    automation::set_point(&mut pan_lane.points, 0, 0.5, Curve::Hold);
    songs_set_track(&mut pan_song, 1, vec![pan_lane]);
    let strip = automation::strip_overrides(Some(&pan_song), &clip, 1, 0);
    let pan_shown = automation::ShownAutomation {
        strip,
        ..automation::ShownAutomation::default()
    };
    assert_eq!(
        pan_shown.value_for(AutomationTarget::Pan { device: 1 }),
        Some(0.0),
        "the strip's pan field is -1..=1"
    );

    // Unknown, non-automatable and out-of-range slots have no shown value.
    let empty = automation::ShownAutomation::default();
    assert_eq!(empty.value_for(AutomationTarget::Unknown), None);
    assert_eq!(
        empty.value_for(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::Send { device: 1, slot: 2 }),
        None,
        "a send slot outside the two is not routable"
    );
    assert_eq!(
        shown.value_for(AutomationTarget::EffectKnob {
            device: 1,
            slot: 0,
            knob: 9,
        }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::EffectOn { device: 1, slot: 2 }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::RackEffectKnob { slot: 0, knob: 9 }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::RackEffectSwitch { slot: 0, which: 2 }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::RackEffectOn { slot: 2 }),
        None
    );
    assert_eq!(
        shown.value_for(AutomationTarget::Knob {
            device: 1,
            knob: acid_app::knobs::Knob::Waveform,
        }),
        None,
        "the waveform is categorical, not automated"
    );
}
