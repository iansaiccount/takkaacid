//! The rack-level performance map, seen through the router and the save file.

use acid_app::device::{DeviceKind, Rack};
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceState, PerformanceTarget,
};
use acid_app::midi::route::{Channel, Ports, Role};
use acid_app::midi::route::{InputFilter, Router};
use acid_app::midi::templates;
use acid_app::persist::{
    self, SavedBinding, SavedInput, SavedPerformance, SavedState, SavedTarget,
};

fn two_device_rack() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid).unwrap();
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    rack
}

fn send(rack: &Rack, router: &mut Router, bytes: &[u8]) {
    let bus = rack.hold();
    router.on_message(&bus, bytes);
}

#[test]
fn note_focus_routes_the_controller_to_the_selected_machine_and_can_be_turned_off() {
    let mut rack = two_device_rack();
    rack.set_inputs(0, InputFilter::everything());
    rack.set_inputs(1, InputFilter::everything());
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    let tempo = rack.tempo_cell();
    let mut router = Router::new("Xboard25", tempo);

    // Focus device 1: only device 1 hears the keyboard.
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    send(&rack, &mut router, &[0x90, 60, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(60));
    assert!(rack.devices()[1].state.notes.is_empty());
    send(&rack, &mut router, &[0x80, 60, 0]);

    // Focus device 2: selecting a machine is enough to play it.
    rack.performance()
        .set_focus_device(rack.devices()[1].number);
    send(&rack, &mut router, &[0x90, 61, 100]);
    assert_eq!(rack.devices()[1].state.notes.last(), Some(61));
    assert!(rack.devices()[0].state.notes.is_empty());
    send(&rack, &mut router, &[0x80, 61, 0]);

    // Turning note focus off restores the per-device input filters: both hear it.
    rack.performance().set_note_focus(false);
    send(&rack, &mut router, &[0x90, 62, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(62));
    assert_eq!(rack.devices()[1].state.notes.last(), Some(62));
}

#[test]
fn a_non_matching_port_falls_back_to_the_device_filters() {
    let rack = two_device_rack();
    let mut rack = rack;
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    let tempo = rack.tempo_cell();
    let mut router = Router::new("Some Other Controller", tempo);
    send(&rack, &mut router, &[0x90, 60, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(60));
    assert_eq!(rack.devices()[1].state.notes.last(), Some(60));
    // An unmapped CC from the wrong port does nothing at all.
    let before = rack.devices()[0].state.cutoff.get();
    send(&rack, &mut router, &[0xB0, 74, 127]);
    assert_eq!(rack.devices()[0].state.cutoff.get(), before);
}

#[test]
fn an_unmapped_cc_is_ignored_and_button_notes_do_not_leak_into_step_entry() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_inputs(0, InputFilter::everything());
    rack.apply_template(templates::by_name("Akai MPK mini").unwrap());
    let tempo = rack.tempo_cell();
    let mut router = Router::new("MPK mini", tempo);
    let before_cutoff = rack.devices()[0].state.cutoff.get();
    let before_volume = rack.devices()[0].state.volume.get();
    send(&rack, &mut router, &[0xB0, 99, 127]);
    assert_eq!(rack.devices()[0].state.cutoff.get(), before_cutoff);
    assert_eq!(rack.devices()[0].state.volume.get(), before_volume);

    // Pad 1 is bound to FocusDevice(0): consumed, never a note or a waiting step.
    send(&rack, &mut router, &[0x90, 36, 100]);
    assert!(rack.devices()[0].state.notes.is_empty());
    assert!(rack.devices()[0].state.waiting.is_empty());
    send(&rack, &mut router, &[0x80, 36, 0]);
    assert_eq!(rack.performance().focus_device(), rack.devices()[0].number);
}

#[test]
fn the_performance_map_sanitizes_duplicates_missing_devices_and_bounds() {
    let mut state = SavedState {
        devices: vec![persist::SavedDevice {
            number: 1,
            name: "ACID 1".to_string(),
            kind: "ACID".to_string(),
            scheme: "BLACK".to_string(),
            inputs: persist::SavedInputs::everything(),
            bank: acid_core::bank::PatternBank::factory(),
            knobs: persist::Knobs::default(),
            swing: 0.0,
            cc_map: Vec::new(),
            kit: None,
            mix: Default::default(),
            sampler: Default::default(),
            muted: false,
            fm: Default::default(),
        }],
        ..Default::default()
    };
    let mut bindings = Vec::new();
    for index in 0..70u8 {
        bindings.push(SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: index,
            },
            target: SavedTarget::PatternSlot(0),
        });
    }
    // An exact duplicate binding drops; a distinct input sharing a target survives (the APC40 grid and its
    // track-select or clip-stop row do exactly this).
    bindings.push(SavedBinding {
        input: SavedInput::Cc {
            channel: None,
            cc: 0,
        },
        target: SavedTarget::PatternSlot(0),
    });
    bindings.push(SavedBinding {
        input: SavedInput::Cc {
            channel: Some(99),
            cc: 200,
        },
        target: SavedTarget::Volume {
            device: persist::SavedDeviceScope::Device(99),
        },
    });
    state.performance = SavedPerformance {
        template: None,
        port_match: None,
        note_focus: false,
        bindings,
    };
    persist::sanitize(&mut state);
    let map = persist::performance_from_saved(&state.performance);
    assert_eq!(
        map.bindings.len(),
        acid_app::midi::performance::MAX_BINDINGS,
        "exact duplicate drops and MAX_BINDINGS truncates; missing-device target drops"
    );
    assert!(map.bindings.iter().all(|binding| !matches!(
        binding.target,
        PerformanceTarget::Volume {
            device: DeviceScope::Device(99)
        }
    )));

    // Inspect the repaired tail on its own: distinct inputs sharing a target survive, and an out-of-range focus clamps.
    state.performance.bindings = vec![
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 9,
            },
            target: SavedTarget::FocusEffect(200),
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 80,
            },
            target: SavedTarget::EffectKnob(0),
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 81,
            },
            target: SavedTarget::EffectKnob(0),
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 80,
            },
            target: SavedTarget::EffectKnob(0),
        },
    ];
    persist::sanitize(&mut state);
    let map = persist::performance_from_saved(&state.performance);
    assert_eq!(map.bindings.len(), 3);
    assert!(map.bindings.iter().any(|binding| matches!(
        binding.target,
        PerformanceTarget::FocusEffect(acid_app::midi::performance::EffectFocus::GlobalEq)
    )));
    assert_eq!(
        map.bindings
            .iter()
            .filter(|binding| matches!(binding.target, PerformanceTarget::EffectKnob(0)))
            .count(),
        2,
        "distinct inputs sharing a target survive"
    );
}

#[test]
fn saved_target_indices_are_the_catalogue_indices() {
    use acid_app::midi::performance::{EffectFocus, PerformanceMap};
    use acid_app::persist::SavedTarget;
    for (index, knob) in acid_app::knobs::Knob::ALL.into_iter().enumerate() {
        let target = PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob,
        };
        let saved = persist::saved_performance_from_map(&PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 0,
                },
                target,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::Knob {
                device: persist::SavedDeviceScope::Focused,
                knob: index as u8,
            }
        );
    }
    for (index, focus) in EffectFocus::ALL.into_iter().enumerate() {
        let target = PerformanceTarget::FocusEffect(focus);
        let saved = persist::saved_performance_from_map(&PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 0,
                },
                target,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::FocusEffect(index as u8)
        );
    }
}

#[test]
fn v29_maps_migrate_and_a_v30_map_round_trips_every_target() {
    use acid_app::persist::{migrate_v29_performance, saved_performance_from_map};
    let legacy = SavedState {
        version: 29,
        devices: vec![
            persist::SavedDevice {
                number: 1,
                name: "ONE".to_string(),
                kind: "ACID".to_string(),
                scheme: "BLACK".to_string(),
                inputs: persist::SavedInputs {
                    ports: Ports::All,
                    channel: Channel::One(2),
                    role: Role::PlayAndControl,
                },
                bank: acid_core::bank::PatternBank::factory(),
                knobs: persist::Knobs::default(),
                swing: 0.0,
                cc_map: vec![20, 3, 22, 71, 76, 75, 5, 7, 72, 21, 73],
                kit: None,
                mix: Default::default(),
                sampler: Default::default(),
                muted: false,
                fm: Default::default(),
            },
            persist::SavedDevice {
                number: 2,
                name: "TWO".to_string(),
                kind: "ACID".to_string(),
                scheme: "BLACK".to_string(),
                inputs: persist::SavedInputs::everything(),
                bank: acid_core::bank::PatternBank::factory(),
                knobs: persist::Knobs::default(),
                swing: 0.0,
                cc_map: vec![20, 3, 74, 71, 76, 75, 5, 7, 72, 21, 73],
                kit: None,
                mix: Default::default(),
                sampler: Default::default(),
                muted: false,
                fm: Default::default(),
            },
        ],
        ..Default::default()
    };
    let migrated = migrate_v29_performance(&legacy);
    assert_eq!(
        migrated
            .bindings
            .iter()
            .filter(|binding| binding.target == PerformanceTarget::Tempo)
            .count(),
        1,
        "the identical tempo maps collapse to one"
    );
    assert_eq!(
        migrated.input_for_target(PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob: acid_app::knobs::Knob::Cutoff
        }),
        Some(MidiInput::Cc {
            channel: Some(2),
            cc: 22
        }),
        "the single-channel filter's channel travels with the migrated binding"
    );
    assert_eq!(
        migrated.input_for_target(PerformanceTarget::Knob {
            device: DeviceScope::Device(2),
            knob: acid_app::knobs::Knob::Cutoff
        }),
        Some(MidiInput::Cc {
            channel: None,
            cc: 74
        })
    );
    assert!(!migrated.note_focus);
    assert_eq!(migrated.template, None);
    assert_eq!(migrated.port_match, None);

    // Round trip every target variant through JSON.
    let targets = vec![
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        },
        PerformanceTarget::Volume {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::Swing {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Pattern {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Pan {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Send {
            device: DeviceScope::Focused,
            slot: 1,
        },
        PerformanceTarget::GlobalSend {
            device: DeviceScope::Focused,
            slot: 0,
        },
        PerformanceTarget::SendPre {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Mute {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::EffectKnob(2),
        PerformanceTarget::EffectSwitch(1),
        PerformanceTarget::EffectOn,
        PerformanceTarget::Tempo,
        PerformanceTarget::MasterVolume,
        PerformanceTarget::FocusDevice(3),
        PerformanceTarget::FocusNext,
        PerformanceTarget::FocusPrev,
        PerformanceTarget::FocusEffect(acid_app::midi::performance::EffectFocus::GlobalEq),
        PerformanceTarget::EffectNext,
        PerformanceTarget::EffectPrev,
        PerformanceTarget::PatternNext,
        PerformanceTarget::PatternPrev,
        PerformanceTarget::PatternSlot(7),
        PerformanceTarget::Play,
        PerformanceTarget::Pause,
        PerformanceTarget::Stop,
        PerformanceTarget::Panic,
        PerformanceTarget::Reverse,
        PerformanceTarget::TransposeUp,
        PerformanceTarget::TransposeDown,
        PerformanceTarget::StepMode,
        PerformanceTarget::RollFace,
        PerformanceTarget::MixFace,
        PerformanceTarget::NoteFocus,
    ];
    let map = PerformanceMap {
        template: Some("test".to_string()),
        port_match: Some("port".to_string()),
        note_focus: true,
        bindings: targets
            .iter()
            .enumerate()
            .map(|(index, target)| Binding {
                input: MidiInput::Cc {
                    channel: Some((index % 16) as u8),
                    cc: index as u8,
                },
                target: *target,
            })
            .collect(),
    };
    let json = serde_json::to_vec(&saved_performance_from_map(&map)).unwrap();
    let loaded: SavedPerformance = serde_json::from_slice(&json).unwrap();
    let round = persist::performance_from_saved(&loaded);
    assert_eq!(round.template, map.template);
    assert_eq!(round.port_match, map.port_match);
    assert_eq!(round.note_focus, map.note_focus);
    assert_eq!(
        round.bindings.iter().map(|b| b.target).collect::<Vec<_>>(),
        targets
    );
    let _ = PerformanceState::new();
}

#[test]
fn eq_effect_knobs_take_pickup_and_clamp_out_of_range_indices() {
    let rack = Rack::from_saved(&SavedState::default());
    let device = rack.devices()[0].number;
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 1,
                },
                target: PerformanceTarget::EffectKnob(1),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 2,
                },
                target: PerformanceTarget::EffectKnob(99),
            },
        ],
    });
    rack.performance().set_focus_device(device);
    rack.performance()
        .set_effect_focus(acid_app::midi::performance::EffectFocus::TrackEq);
    let bus = rack.hold();
    rack.devices()[0].state.eq_mid.set(0.7);
    rack.devices()[0].state.eq_high.set(0.5);
    let send = |cc: u8, value: u8| {
        performance::apply(
            rack.performance(),
            &bus,
            "apc",
            MidiEvent::ControlChange {
                channel: 0,
                cc,
                value,
            },
        )
    };
    let _ = send(1, 0);
    assert!(
        (rack.devices()[0].state.eq_mid.get() - 0.7).abs() < 1e-3,
        "a parked fader must not jump the EQ band"
    );
    let _ = send(1, 127);
    assert!((rack.devices()[0].state.eq_mid.get() - 1.0).abs() < 1e-3);
    // Index 99 clamps to the third band rather than panicking.
    let _ = send(2, 0);
    let _ = send(2, 127);
    assert!((rack.devices()[0].state.eq_high.get() - 1.0).abs() < 1e-3);
}

#[test]
fn a_midi_note_focus_toggle_saves_and_reloads() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.apply_template("Akai APC40 Mk1");
    let bus = rack.hold();
    let _ = performance::apply(
        rack.performance(),
        &bus,
        "APC40",
        MidiEvent::NoteOn {
            channel: 0,
            note: 0x62,
            velocity: 127,
        },
    );
    assert!(rack.performance().note_focus());
    let saved = persist::rack_to_saved(&rack);
    assert!(saved.performance.note_focus, "save reads the live atomic");
    let loaded = Rack::from_saved(&saved);
    assert!(loaded.performance().note_focus());
}

#[test]
fn v29_flat_maps_migrate_through_upgrade_and_direct_rack_load() {
    let saved = SavedState {
        version: 29,
        cc_map: vec![20, 3, 22, 71, 76, 75, 5, 7, 72, 21, 73],
        ..Default::default()
    };
    let mut upgraded = saved.clone();
    persist::sanitize(&mut upgraded);
    let via_upgrade = upgraded.upgraded();
    let map = persist::performance_from_saved(&via_upgrade.performance);
    assert_eq!(
        map.input_for_target(PerformanceTarget::Knob {
            device: DeviceScope::Device(1),
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        Some(MidiInput::Cc {
            channel: None,
            cc: 22
        })
    );
    let rack = Rack::from_saved(&saved);
    assert_eq!(
        rack.performance()
            .map()
            .input_for_target(PerformanceTarget::Knob {
                device: DeviceScope::Device(1),
                knob: acid_app::knobs::Knob::Cutoff,
            }),
        Some(MidiInput::Cc {
            channel: None,
            cc: 22
        }),
        "Rack::from_saved migrates a v29 document that was not upgraded first"
    );
}
