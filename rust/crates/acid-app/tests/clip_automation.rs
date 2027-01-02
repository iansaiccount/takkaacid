use std::sync::Arc;

use acid_app::arrangement::{
    Arrangement, ClipRef, CompiledSong, CompiledTrack, OwnedClip, TICKS_PER_BAR,
};
use acid_app::audio::mixer::Mixer;
use acid_app::audio::renderer::AudioRenderer;
use acid_app::automation::{
    self, AutomationLane, AutomationPoint, AutomationTarget, ClipContext, ClipEnvelope, Curve,
};
use acid_app::device::{Rack, Transport};
use acid_app::knobs::Knob;
use acid_app::persist::{
    self, BankDocument, RackDocument, SAVE_VERSION, SavedClipEnvelopes, SavedState,
};
use acid_app::song::{PlaybackSource, SongSync};
use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;

fn point(tick: u32, value: f32, curve: Curve) -> AutomationPoint {
    AutomationPoint { tick, value, curve }
}

fn envelope(target: AutomationTarget, points: Vec<AutomationPoint>) -> ClipEnvelope {
    ClipEnvelope { target, points }
}

fn audible() -> Pattern {
    Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 0); 16])
}

#[test]
fn clip_envelope_evaluates_on_the_bar_and_wraps() {
    let mut envs = vec![envelope(
        AutomationTarget::Volume { device: 1 },
        vec![
            point(0, 0.2, Curve::Linear),
            point(48, 0.8, Curve::Linear),
            point(95, 1.0, Curve::Linear),
            point(96, 0.4, Curve::Linear),
            point(101, 0.5, Curve::Linear),
            point(48, 0.9, Curve::Smooth),
            point(13, f32::NAN, Curve::Linear),
        ],
    )];
    automation::sanitize_envelopes(&mut envs, 1, &[1]);
    let points = &envs[0].points;
    assert!(points.iter().all(|p| p.tick < TICKS_PER_BAR));
    assert_eq!(points[0].tick, 0);
    assert_eq!(points[0].value, 0.4, "wrapped tick 96 replaces tick 0");
    assert_eq!(points.iter().find(|p| p.tick == 5).unwrap().value, 0.5);
    assert_eq!(
        points.iter().find(|p| p.tick == 48).unwrap().curve,
        Curve::Smooth,
        "duplicate wrapped tick keeps the last"
    );
    assert!(points.iter().all(|p| p.value.is_finite()));
    let empty = envelope(AutomationTarget::Volume { device: 1 }, Vec::new());
    let mut song = CompiledSong::default();
    song.tracks.push(CompiledTrack {
        device: 1,
        placements: Vec::new(),
        automation: Vec::new(),
    });
    let clip = ClipContext {
        envelopes: std::slice::from_ref(&empty),
        tick: 0,
    };
    assert_eq!(
        automation::strip_overrides(None, &clip, 1, 0).volume,
        None,
        "empty envelopes are ignored"
    );
}

#[test]
fn with_device_remaps_device_targets_and_refuses_rack_targets() {
    let target = AutomationTarget::Knob {
        device: 2,
        knob: Knob::Cutoff,
    };
    assert_eq!(
        target.with_device(1),
        Some(AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff
        })
    );
    assert_eq!(target.with_device(1).unwrap().device(), Some(1));
    assert_eq!(AutomationTarget::Master.with_device(1), None);
    assert_eq!(AutomationTarget::Tempo.with_device(1), None);
    assert_eq!(
        AutomationTarget::RackEffectOn { slot: 0 }.with_device(1),
        None
    );
}

#[test]
fn a_clip_envelope_targeting_tempo_is_rejected() {
    let mut envs = vec![envelope(
        AutomationTarget::Tempo,
        vec![point(0, 0.5, Curve::Linear)],
    )];
    automation::sanitize_envelopes(&mut envs, 1, &[1]);
    assert!(
        envs.is_empty(),
        "a global Tempo target cannot be a clip envelope"
    );
}

#[test]
fn precedence_is_song_lane_then_clip_envelope_then_base() {
    let target = AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    };
    let mut lane = AutomationLane::new(target);
    lane.points.push(point(0, 0.2, Curve::Hold));
    let mut song = CompiledSong::default();
    song.tracks.push(CompiledTrack {
        device: 1,
        placements: Vec::new(),
        automation: vec![lane],
    });
    song.rack_automation.push({
        let mut l = AutomationLane::new(AutomationTarget::Master);
        l.points.push(point(0, 0.3, Curve::Hold));
        l
    });
    let clip_env = envelope(target, vec![point(0, 0.8, Curve::Hold)]);
    let clip = ClipContext {
        envelopes: std::slice::from_ref(&clip_env),
        tick: 0,
    };
    assert_eq!(
        automation::device_overrides(Some(&song), &clip, 1, 0).knob(Knob::Cutoff),
        Some(0.2),
        "song lane wins over clip envelope"
    );
    song.tracks[0].automation[0].enabled = false;
    assert_eq!(
        automation::device_overrides(Some(&song), &clip, 1, 0).knob(Knob::Cutoff),
        Some(0.8),
        "disabled lane falls back to envelope"
    );
    let none = ClipContext::default();
    assert_eq!(
        automation::device_overrides(Some(&song), &none, 1, 0).knob(Knob::Cutoff),
        None
    );
    let other_env = envelope(
        AutomationTarget::Knob {
            device: 2,
            knob: Knob::Cutoff,
        },
        vec![point(0, 0.9, Curve::Hold)],
    );
    let other_device = ClipContext {
        envelopes: std::slice::from_ref(&other_env),
        tick: 0,
    };
    assert_eq!(
        automation::device_overrides(None, &other_device, 1, 0).knob(Knob::Cutoff),
        None
    );
    let rack_envelope = envelope(
        AutomationTarget::RackEqBand {
            band: automation::EqBand::Low,
        },
        vec![point(0, 0.9, Curve::Hold)],
    );
    let rack_env = ClipContext {
        envelopes: std::slice::from_ref(&rack_envelope),
        tick: 0,
    };
    assert_eq!(
        automation::strip_overrides(None, &rack_env, 1, 0).volume,
        None
    );
    assert_eq!(automation::rack_overrides(Some(&song), 0).master, Some(0.3));
}

fn renderer_block(rack: &Rack, delay: bool) -> (Vec<f32>, f32) {
    if delay {
        let state = rack.state_arc();
        let mut renderer = AudioRenderer::new(48_000.0, 1, state, 2_048);
        renderer.set_device_number(1);
        let mut buf = vec![0.0f32; 4_096];
        renderer.render_mono(&mut buf);
        (buf, rack.state().cutoff.get())
    } else {
        (Vec::new(), 0.0)
    }
}

fn pattern_rack(with_envelope: bool, slot: usize) -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(300.0);
    let pattern = audible();
    {
        let dev = rack.device_mut();
        dev.bank.select(slot);
        dev.bank.replace(slot, pattern);
        dev.state.set_pattern(Arc::new(pattern));
    }
    if with_envelope {
        rack.device_mut().set_clip_envelopes(
            0,
            vec![envelope(
                AutomationTarget::Knob {
                    device: 1,
                    knob: Knob::Cutoff,
                },
                vec![point(0, 0.05, Curve::Hold)],
            )],
        );
    }
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Pattern);
    rack.set_transport(Transport::Playing);
    rack
}

#[test]
fn pattern_source_plays_the_current_patterns_clip_envelope() {
    let with = pattern_rack(true, 0);
    let without = pattern_rack(false, 0);
    let (with_buf, atom) = renderer_block(&with, true);
    let (without_buf, _) = renderer_block(&without, true);
    assert_ne!(
        with_buf, without_buf,
        "cutoff envelope changes the pattern render"
    );
    assert_eq!(
        atom,
        without.state().cutoff.get(),
        "manual atomic unchanged"
    );

    // Switching to a bank slot with no envelope falls back to the atomic.
    let mut switched = pattern_rack(true, 0);
    {
        let dev = switched.device_mut();
        dev.bank.select(1);
        dev.bank.replace(1, audible());
        dev.state.set_pattern(Arc::new(audible()));
    }
    let mut sync = SongSync::new();
    sync.sync(&switched);
    assert!(switched.device().state.clip_envelopes().is_empty());
    let (switched_buf, _) = renderer_block(&switched, true);
    assert_eq!(switched_buf, without_buf);
}

#[test]
fn song_source_placement_envelopes_and_lanes_override_them() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(300.0);
    let pattern = audible();
    rack.device_mut().state.set_pattern(Arc::new(pattern));
    let mut arrangement = Arrangement::default();
    arrangement.track_mut_or_insert(1).clips.push(OwnedClip {
        id: acid_app::arrangement::ClipId(1),
        pattern,
        envelopes: vec![envelope(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            vec![point(0, 0.05, Curve::Hold)],
        )],
    });
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(acid_app::arrangement::Placement {
            start_bar: 0,
            bars: 1,
            clip: ClipRef::Owned(acid_app::arrangement::ClipId(1)),
        });
    arrangement.tidy();
    let base_lane = {
        let mut lane = AutomationLane::new(AutomationTarget::Knob {
            device: 1,
            knob: Knob::Cutoff,
        });
        lane.points.push(point(0, 0.8, Curve::Hold));
        lane
    };
    arrangement
        .track_mut_or_insert(1)
        .automation
        .push(base_lane.clone());
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let compiled = rack.song_runtime().compiled_snapshot();
    let placement = compiled.placement_at(1, 0).unwrap();
    let clip = ClipContext {
        envelopes: placement.envelopes.as_slice(),
        tick: 0,
    };
    assert_eq!(
        automation::device_overrides(Some(&compiled), &clip, 1, 0).knob(Knob::Cutoff),
        Some(0.8),
        "song lane wins over placement envelope"
    );
    let no_lane = CompiledSong::default();
    assert_eq!(
        automation::device_overrides(Some(&no_lane), &clip, 1, 0).knob(Knob::Cutoff),
        Some(0.05),
        "placement envelope applies without a lane"
    );
    // An owned placement with no envelope falls back to base.
    arrangement_owned_no_env(&mut rack);
    let compiled = rack.song_runtime().compiled_snapshot();
    let placement = compiled.placement_at(1, 0).unwrap();
    assert!(placement.envelopes.is_empty());
}

fn arrangement_owned_no_env(rack: &mut Rack) {
    let mut arrangement = Arrangement::default();
    arrangement.track_mut_or_insert(1).clips.push(OwnedClip {
        id: acid_app::arrangement::ClipId(1),
        pattern: audible(),
        envelopes: Vec::new(),
    });
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(acid_app::arrangement::Placement {
            start_bar: 0,
            bars: 1,
            clip: ClipRef::Owned(acid_app::arrangement::ClipId(1)),
        });
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(rack);
}

#[test]
fn mixer_volume_envelope_changes_gain_while_atomic_stays_manual() {
    let make = |with_envelope: bool| {
        let rack = pattern_rack(with_envelope, 0);
        if with_envelope {
            let mut r = rack;
            r.device_mut().set_clip_envelopes(
                0,
                vec![envelope(
                    AutomationTarget::Volume { device: 1 },
                    vec![point(0, 0.1, Curve::Hold)],
                )],
            );
            let mut sync = SongSync::new();
            sync.mark_dirty();
            sync.sync(&r);
            r
        } else {
            rack
        }
    };
    let rack_with = make(true);
    let rack_without = make(false);
    let manual = rack_with.state().volume.get();
    let render = |rack: &Rack| {
        let mut mixer = Mixer::new(48_000.0, 256, rack.bus(), false);
        let mut left = vec![0.0f32; 8_192];
        let mut right = vec![0.0f32; 8_192];
        mixer.render(&mut left, &mut right);
        left.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    };
    let peak_with = render(&rack_with);
    let peak_without = render(&rack_without);
    assert!(peak_with < peak_without * 0.9, "volume envelope attenuates");
    assert_eq!(rack_with.state().volume.get(), manual);
}

#[test]
fn persistence_round_trips_clip_envelopes_and_remaps_banks() {
    let mut state = SavedState::default();
    state.devices[0].clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![envelope(
            AutomationTarget::Volume { device: 1 },
            vec![point(12, 0.7, Curve::Linear)],
        )],
    }];
    let mut arrangement = Arrangement::default();
    arrangement.track_mut_or_insert(1).clips.push(OwnedClip {
        id: acid_app::arrangement::ClipId(1),
        pattern: Pattern::empty_in(Grid::Sixteenth),
        envelopes: vec![envelope(
            AutomationTarget::Pan { device: 1 },
            vec![point(0, 0.3, Curve::Hold)],
        )],
    });
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(acid_app::arrangement::Placement {
            start_bar: 0,
            bars: 1,
            clip: ClipRef::Owned(acid_app::arrangement::ClipId(1)),
        });
    arrangement.tidy();
    state.arrangement = arrangement;
    state.arrangement.rack_automation.push({
        let mut lane = AutomationLane::new(AutomationTarget::Master);
        lane.points.push(point(0, 0.5, Curve::Linear));
        lane
    });
    let dir = tempfile::tempdir().unwrap();
    persist::save(dir.path(), &state).unwrap();
    let loaded = persist::load(dir.path()).unwrap().unwrap();
    assert_eq!(loaded, state, "song round-trips clip envelopes");
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(
        text.contains(&format!("\"version\": {SAVE_VERSION}")),
        "the document names the version it was written in"
    );
    assert!(text.contains("clip_automation"));

    let remapped = persist::clip_envelopes_for_device(&state.devices[0].clip_automation, 2, &[2]);
    assert_eq!(
        remapped[&0][0].target,
        AutomationTarget::Volume { device: 2 }
    );
    let back = persist::clip_envelopes_for_device(&state.devices[0].clip_automation, 1, &[1, 2]);
    assert_eq!(back[&0][0].target, AutomationTarget::Volume { device: 1 });

    let bank = PatternBank::factory();
    let mut entries = state.devices[0].clip_automation.clone();
    entries[0].slot = 70;
    entries.push(SavedClipEnvelopes {
        slot: 1,
        envelopes: vec![envelope(
            AutomationTarget::Master,
            vec![point(0, 0.5, Curve::Linear)],
        )],
    });
    entries.push(SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![envelope(
            AutomationTarget::Volume { device: 2 },
            vec![point(0, 0.2, Curve::Linear)],
        )],
    });
    let document = BankDocument::of(&bank, acid_app::device::DeviceKind::Acid, entries);
    let bank_dir = tempfile::tempdir().unwrap();
    persist::save_bank(bank_dir.path(), "Env", &document).unwrap();
    let loaded_bank = persist::load_bank(bank_dir.path(), "Env").unwrap();
    assert_eq!(loaded_bank.version, SAVE_VERSION);
    assert!(loaded_bank.clip_automation.iter().all(|e| e.slot != 70));
    let remapped_bank = persist::clip_envelopes_for_device(&loaded_bank.clip_automation, 1, &[1]);
    assert!(
        remapped_bank[&2]
            .iter()
            .all(|e| e.target.device() == Some(1))
    );

    // A version-35 document has no clip_automation field and loads with none.
    let mut value = serde_json::to_value(&state).unwrap();
    value["version"] = serde_json::json!(35);
    value["devices"][0]
        .as_object_mut()
        .unwrap()
        .remove("clip_automation");
    let old: SavedState = serde_json::from_value(value).unwrap();
    assert!(old.devices[0].clip_automation.is_empty());
}

#[test]
fn malformed_document_clip_envelopes_are_repaired() {
    let mut state = SavedState::default();
    state.devices[0].clip_automation = vec![
        SavedClipEnvelopes {
            slot: 70,
            envelopes: vec![envelope(
                AutomationTarget::Volume { device: 1 },
                vec![point(0, 0.5, Curve::Linear)],
            )],
        },
        SavedClipEnvelopes {
            slot: 2,
            envelopes: vec![envelope(
                AutomationTarget::Volume { device: 99 },
                vec![point(0, 0.5, Curve::Linear)],
            )],
        },
        SavedClipEnvelopes {
            slot: 1,
            envelopes: vec![
                envelope(AutomationTarget::Master, vec![point(0, 0.5, Curve::Linear)]),
                envelope(
                    AutomationTarget::Volume { device: 1 },
                    vec![point(100, 2.0, Curve::Linear), point(0, 0.25, Curve::Hold)],
                ),
            ],
        },
        SavedClipEnvelopes {
            slot: 1,
            envelopes: vec![envelope(
                AutomationTarget::Pan { device: 1 },
                vec![point(0, 0.4, Curve::Linear)],
            )],
        },
    ];
    persist::sanitize(&mut state);
    let entries = &state.devices[0].clip_automation;
    assert_eq!(
        entries.len(),
        1,
        "out-of-range, mismatched and duplicate slots dropped"
    );
    assert_eq!(entries[0].slot, 1, "first slot-1 entry wins");
    assert_eq!(entries[0].envelopes.len(), 1);
    assert_eq!(
        entries[0].envelopes[0].target,
        AutomationTarget::Volume { device: 1 }
    );
    assert_eq!(entries[0].envelopes[0].points.len(), 2);
    assert!(
        entries[0].envelopes[0]
            .points
            .iter()
            .all(|p| p.tick < TICKS_PER_BAR && p.value <= 1.0)
    );
}

#[test]
fn duplicate_remaps_copied_clip_envelopes_to_the_new_device() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.device_mut().set_clip_envelopes(
        0,
        vec![envelope(
            AutomationTarget::Volume { device: 1 },
            vec![point(0, 0.5, Curve::Hold)],
        )],
    );
    let copy = rack.duplicate(0).expect("room for a copy");
    let number = rack.devices()[copy].number;
    let envelopes = rack.devices()[copy].clip_envelopes(0);
    assert_eq!(envelopes.len(), 1);
    assert_eq!(
        envelopes[0].target,
        AutomationTarget::Volume { device: number },
        "the copy's envelopes point at the copy, not the original"
    );
}

#[test]
fn make_unique_and_capture_carry_clip_envelopes() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.device_mut().state.set_pattern(Arc::new(audible()));
    rack.device_mut().set_clip_envelopes(
        0,
        vec![envelope(
            AutomationTarget::Volume { device: 1 },
            vec![point(12, 0.4, Curve::Hold)],
        )],
    );
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 0, PatternBank::id_of(0));
    *rack.arrangement_mut() = arrangement;
    let mut panel = acid_app::ui::PanelState::default();
    let mut edit = acid_app::song_edit::SongEdit::new();
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::MakeUnique { device: 1, bar: 0 }
    ));
    let bit = rack
        .arrangement()
        .placement_at(1, 0)
        .expect("placement")
        .1
        .clip;
    let ClipRef::Owned(id) = bit else {
        panic!("MakeUnique creates an owned clip");
    };
    let owned = rack
        .arrangement()
        .track(1)
        .and_then(|t| t.clips.iter().find(|c| c.id == id))
        .expect("owned clip");
    assert_eq!(owned.envelopes.len(), 1);
    assert_eq!(owned.envelopes[0].points[0].tick, 12);

    rack.device_mut().bank.select(2);
    assert!(edit.apply_clip(
        &mut rack,
        &mut panel,
        &acid_app::ui::timeline::Request::CapturePattern { device: 1, bar: 0 }
    ));
    let captured = rack.device().clip_envelopes(2);
    assert_eq!(captured.len(), 1);
    assert_eq!(captured[0].target, AutomationTarget::Volume { device: 1 });
    assert_eq!(captured[0].points[0].value, 0.4);
}

#[test]
fn rack_document_and_bank_load_round_trip_clip_envelopes() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.device_mut().set_clip_envelopes(
        0,
        vec![envelope(
            AutomationTarget::Pan { device: 1 },
            vec![point(24, 0.35, Curve::Linear)],
        )],
    );
    let document = RackDocument::of(&rack);
    let dir = tempfile::tempdir().unwrap();
    persist::save_rack(dir.path(), "Env Rack", &document).unwrap();
    let loaded = persist::load_rack(dir.path(), "Env Rack").unwrap();
    assert_eq!(loaded.devices[0].clip_automation.len(), 1);
    assert_eq!(loaded.devices[0].clip_automation[0].slot, 0);
    assert_eq!(
        loaded.devices[0].clip_automation[0].envelopes[0].target,
        AutomationTarget::Pan { device: 1 }
    );
    let bank = PatternBank::factory();
    let bank_doc = BankDocument::of(
        &bank,
        acid_app::device::DeviceKind::Acid,
        loaded.devices[0].clip_automation.clone(),
    );
    let bank_dir = tempfile::tempdir().unwrap();
    persist::save_bank(bank_dir.path(), "Env", &bank_doc).unwrap();
    let loaded_bank = persist::load_bank(bank_dir.path(), "Env").unwrap();
    assert_eq!(
        loaded_bank.clip_automation[0].envelopes[0].points[0].tick,
        24
    );
}

#[test]
fn stopped_pattern_source_ignores_clip_envelopes_in_the_mixer() {
    let render_mixer = |with_envelope: bool| {
        let rack = pattern_rack(with_envelope, 0);
        rack.set_transport(Transport::Stopped);
        let mut mixer = Mixer::new(48_000.0, 256, rack.bus(), false);
        let mut left = vec![0.0f32; 4_096];
        let mut right = vec![0.0f32; 4_096];
        mixer.render(&mut left, &mut right);
        (left, right)
    };
    assert_eq!(
        render_mixer(true),
        render_mixer(false),
        "a stopped pattern-source mixer ignores clip envelopes"
    );
}

#[test]
fn song_source_placement_envelope_changes_render_but_paused_is_base() {
    let render = |with_envelope: bool, playing: bool| {
        let mut rack = Rack::from_saved(&SavedState::default());
        rack.set_tempo_bpm(300.0);
        let pattern = audible();
        rack.device_mut().state.set_pattern(Arc::new(pattern));
        let mut arrangement = Arrangement::default();
        arrangement
            .track_mut_or_insert(1)
            .placements
            .push(acid_app::arrangement::Placement {
                start_bar: 0,
                bars: 1,
                clip: ClipRef::Owned(acid_app::arrangement::ClipId(1)),
            });
        arrangement.track_mut_or_insert(1).clips.push(OwnedClip {
            id: acid_app::arrangement::ClipId(1),
            pattern,
            envelopes: if with_envelope {
                vec![envelope(
                    AutomationTarget::Knob {
                        device: 1,
                        knob: Knob::Cutoff,
                    },
                    vec![point(0, 0.05, Curve::Hold)],
                )]
            } else {
                Vec::new()
            },
        });
        arrangement.tidy();
        *rack.arrangement_mut() = arrangement;
        let mut sync = SongSync::new();
        sync.mark_dirty();
        sync.sync(&rack);
        rack.song_runtime().set_source(PlaybackSource::Song);
        rack.song_runtime().publish_playhead(0);
        if playing {
            rack.set_transport(Transport::Playing);
        }
        renderer_block(&rack, true).0
    };
    assert_eq!(
        render(true, false),
        render(false, false),
        "paused song source is the manual base"
    );
    assert_ne!(
        render(true, true),
        render(false, true),
        "song placement envelope changes playback"
    );
}

#[test]
fn renderer_starting_on_a_song_bar_plays_that_bars_pattern() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_tempo_bpm(300.0);
    let silent = Pattern::from_steps_in(Grid::Sixteenth, [Step::rest(); 16]);
    let audible = audible();
    {
        let dev = rack.device_mut();
        dev.state.set_pattern(Arc::new(silent));
        dev.bank.replace(1, audible);
    }
    let mut arrangement = Arrangement::default();
    arrangement.place_bank(1, 1, PatternBank::id_of(1));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(TICKS_PER_BAR as u64);
    rack.set_transport(Transport::Playing);
    let state = rack.state_arc();
    let mut renderer = AudioRenderer::new(48_000.0, 1, state, 2_048);
    renderer.set_device_number(1);
    renderer.start_song_bar(0, 0, 1);
    assert_eq!(renderer.song_bar(), 1);
    let mut buf = vec![0.0f32; 4_096];
    renderer.render_mono(&mut buf);
    assert!(
        buf.iter().any(|s| s.abs() > 1e-4),
        "starting at bar 1 plays the pattern placed there"
    );
    assert_eq!(renderer.song_bar(), 1);
}
