use std::sync::Arc;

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
    assert_eq!(catalogue[0], AutomationTarget::Master);
    assert_eq!(
        catalogue[1],
        AutomationTarget::Tempo,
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
fn a_recording_pass_captures_a_tempo_move() {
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
        .find(|lane| lane.target == AutomationTarget::Tempo)
        .expect("the tempo move created a rack Tempo lane");
    assert_eq!(lane.points[0].tick, 12);
    let expected = automation::tempo_to_lane(180.0);
    assert!(
        (lane.points[0].value - expected).abs() < 1e-4,
        "recorded tempo points are normalised lane values"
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
