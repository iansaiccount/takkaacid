//! Shipped controller templates: catalogue shape, slot placement, the APC40 generation maps, and save/load.

use acid_app::device::{DeviceKind, Rack};
use acid_app::junior_knobs::{self, JuniorKnob};
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, Binding, DeviceScope, EffectFocus, EffectScope, MidiInput, PerformanceMap,
    PerformanceTarget,
};
use acid_app::midi::route::Router;
use acid_app::midi::templates::{self, TemplateTarget};
use acid_app::persist;
use acid_core::junior::{Chorus, Wave};

fn template_target(name: &str, input: MidiInput) -> TemplateTarget {
    let template = templates::by_name(name).unwrap();
    template
        .bindings
        .iter()
        .find(|binding| binding.input == input)
        .unwrap_or_else(|| panic!("{name} has no binding for {input:?}"))
        .target
}

fn cc(channel: u8, cc: u8, value: u8) -> MidiEvent {
    MidiEvent::ControlChange { channel, cc, value }
}

fn note(channel: u8, note: u8, velocity: u8) -> MidiEvent {
    MidiEvent::NoteOn {
        channel,
        note,
        velocity,
    }
}

fn note_off(channel: u8, note: u8) -> MidiEvent {
    MidiEvent::NoteOff { channel, note }
}

fn four_device_rack() -> Rack {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    while rack.devices().len() < 4 {
        rack.add(DeviceKind::Acid).unwrap();
    }
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, acid_app::midi::route::InputFilter::everything());
    }
    rack
}

fn apply_on_port(rack: &Rack, port: &str, event: MidiEvent) -> bool {
    let bus = rack.hold();
    performance::apply(rack.performance(), &bus, port, event)
}

fn sweep(rack: &Rack, port: &str, channel: u8, cc_number: u8) {
    apply_on_port(rack, port, cc(channel, cc_number, 0));
    apply_on_port(rack, port, cc(channel, cc_number, 127));
}

#[test]
fn applying_a_template_resolves_track_slots_to_device_numbers() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Korg nanoKONTROL2").unwrap());
    assert_eq!(
        rack.performance().map().template.as_deref(),
        Some("Korg nanoKONTROL2")
    );
    let first = rack.devices()[0].number;
    sweep(&rack, "nanoKONTROL2", 0, 0);
    let target = rack
        .performance()
        .map()
        .binding_for_target(PerformanceTarget::Volume {
            device: DeviceScope::Device(first),
        });
    assert!(
        target.is_some(),
        "fader 1 resolved to the first device number"
    );
    assert_eq!(
        target.unwrap().source.as_deref(),
        Some("Korg nanoKONTROL2"),
        "a template binding carries its controller source"
    );
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);

    // Move the first machine to slot 1 and re-apply: CC 0 follows the new slot 0 device.
    let second = rack.devices()[1].number;
    assert!(rack.move_device(0, 1));
    rack.devices()[1].state.volume.set(0.2);
    rack.devices()[0].state.volume.set(0.2);
    rack.apply_template(templates::by_name("Korg nanoKONTROL2").unwrap());
    sweep(&rack, "nanoKONTROL2", 0, 0);
    assert!(
        (rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3,
        "the new slot 0 device moved"
    );
    assert!(
        (rack.devices()[1].state.volume.get() - 0.2).abs() < 1e-3,
        "the moved device did not"
    );
    assert!(
        rack.performance()
            .map()
            .binding_for_target(PerformanceTarget::Volume {
                device: DeviceScope::Device(second)
            })
            .is_some()
    );

    // The stored target is a device number and survives a rack round trip.
    let saved = persist::rack_to_saved(&rack);
    let loaded = Rack::from_saved(&saved);
    assert_eq!(
        loaded.performance().map().template.as_deref(),
        Some("Korg nanoKONTROL2")
    );
    loaded.devices()[0].state.volume.set(0.2);
    sweep(&loaded, "nanoKONTROL2", 0, 0);
    assert!((loaded.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);
    let mut device_numbers: Vec<usize> = loaded
        .performance()
        .map()
        .bindings
        .iter()
        .map(|b| match b.target {
            PerformanceTarget::Volume {
                device: DeviceScope::Device(number),
            } => number,
            _ => 0,
        })
        .collect();
    device_numbers.retain(|n| *n != 0);
    assert!(device_numbers.contains(&rack.devices()[0].number));
}

#[test]
fn the_nano_solo_buttons_target_rack_slots_and_the_focused_device() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Korg nanoKONTROL2").unwrap());
    let numbers: Vec<usize> = rack.devices().iter().map(|device| device.number).collect();

    for (cc_number, device_number) in (32..=35u8).zip(numbers.iter().copied()) {
        sweep(&rack, "nanoKONTROL2", 0, cc_number);
        assert_eq!(
            rack.soloed(),
            vec![device_number],
            "SOLO {} targets the device in slot {}",
            cc_number - 31,
            cc_number - 31
        );
        sweep(&rack, "nanoKONTROL2", 0, cc_number);
        assert!(rack.soloed().is_empty(), "a second press clears SOLO");
    }

    let focused = numbers[2];
    rack.performance().set_focus_device(focused);
    sweep(&rack, "nanoKONTROL2", 0, 36);
    assert_eq!(
        rack.soloed(),
        vec![focused],
        "SOLO 5 follows the focused strip"
    );
    sweep(&rack, "nanoKONTROL2", 0, 36);
    assert!(rack.soloed().is_empty());
}

#[test]
fn the_apc40_mk1_template_maps_channels_and_note_rows() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    assert_eq!(
        rack.performance().map().port_match.as_deref(),
        Some("APC40")
    );

    // CC 7 channel 0/1 moves slot 0/1 volumes; channel 4 focuses Send(0).
    sweep(&rack, "APC40", 0, 7);
    sweep(&rack, "APC40", 1, 7);
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.volume.get() - 1.0).abs() < 1e-3);
    sweep(&rack, "APC40", 4, 7);
    assert!(rack.performance().map().bindings.iter().any(|b| b.target
        == PerformanceTarget::Send {
            device: DeviceScope::Focused,
            slot: 0
        }));

    // Track-select note 0x33 channel 0 selects slot 0, channel 1 slot 1.
    assert!(apply_on_port(&rack, "APC40", note(0, 0x33, 127)));
    assert_eq!(rack.performance().focus_device(), rack.devices()[0].number);
    assert!(apply_on_port(&rack, "APC40", note(1, 0x33, 127)));
    assert_eq!(rack.performance().focus_device(), rack.devices()[1].number);
    apply_on_port(&rack, "APC40", note_off(0, 0x33));
    apply_on_port(&rack, "APC40", note_off(1, 0x33));

    // Grid row 0x35 channels 0-3 select devices 0-3; row 0x36 mutes slots; row 0x37 pattern slots.
    for channel in 0..4u8 {
        assert!(apply_on_port(&rack, "APC40", note(channel, 0x35, 127)));
        assert_eq!(
            rack.performance().focus_device(),
            rack.devices()[channel as usize].number
        );
        apply_on_port(&rack, "APC40", note_off(channel, 0x35));
    }
    for channel in 0..4u8 {
        apply_on_port(&rack, "APC40", note(channel, 0x36, 127));
        apply_on_port(&rack, "APC40", note_off(channel, 0x36));
        let after = rack.devices()[channel as usize].state.is_muted();
        rack.devices()[channel as usize].state.set_mute(false);
        assert!(after, "row 2 mutes slot {}", channel + 1);
    }
    for channel in 0..8u8 {
        apply_on_port(&rack, "APC40", note(channel, 0x37, 127));
        apply_on_port(&rack, "APC40", note_off(channel, 0x37));
        assert_eq!(
            rack.performance().take_requests().pattern_slot,
            Some((DeviceScope::Focused, channel as usize)),
            "row 3 selects pattern slot {}",
            channel + 1
        );
    }
    // Row 4: EffectPrev/Next/On/Panic; row 5: focus effects.
    apply_on_port(&rack, "APC40", note(0, 0x38, 127));
    apply_on_port(&rack, "APC40", note_off(0, 0x38));
    assert_eq!(rack.performance().effect_focus(), EffectFocus::GlobalEq);
    apply_on_port(&rack, "APC40", note(1, 0x38, 127));
    apply_on_port(&rack, "APC40", note_off(1, 0x38));
    assert_eq!(rack.performance().effect_focus(), EffectFocus::TrackFx0);
    // Row 4 column 3 toggles the focused slot on, then the next press toggles it off.
    let focused = rack
        .devices()
        .iter()
        .position(|device| device.number == rack.performance().focus_device())
        .unwrap();
    apply_on_port(&rack, "APC40", note(2, 0x38, 127));
    apply_on_port(&rack, "APC40", note_off(2, 0x38));
    assert!(rack.devices()[focused].state.slots[0].is_on());
    apply_on_port(&rack, "APC40", note(2, 0x38, 127));
    apply_on_port(&rack, "APC40", note_off(2, 0x38));
    assert!(!rack.devices()[focused].state.slots[0].is_on());
    apply_on_port(&rack, "APC40", note(3, 0x38, 127));
    apply_on_port(&rack, "APC40", note_off(3, 0x38));
    assert!(rack.performance().take_requests().panic);
    for (channel, focus) in [
        (0u8, EffectFocus::TrackFx0),
        (1, EffectFocus::TrackFx1),
        (2, EffectFocus::GlobalFx0),
        (3, EffectFocus::GlobalFx1),
    ] {
        apply_on_port(&rack, "APC40", note(channel, 0x39, 127));
        apply_on_port(&rack, "APC40", note_off(channel, 0x39));
        assert_eq!(rack.performance().effect_focus(), focus);
    }
    // Transport and shift.
    apply_on_port(&rack, "APC40", note(0, 0x5B, 127));
    assert!(rack.performance().take_requests().play);
    apply_on_port(&rack, "APC40", note(0, 0x5C, 127));
    assert!(rack.performance().take_requests().stop);
    apply_on_port(&rack, "APC40", note(0, 0x5D, 127));
    assert!(rack.performance().take_requests().record);
    apply_on_port(&rack, "APC40", note(0, 0x62, 127));
    assert!(rack.performance().note_focus());
    for channel in 0..4u8 {
        apply_on_port(&rack, "APC40", note(channel, 0x30, 127));
        apply_on_port(&rack, "APC40", note_off(channel, 0x30));
        let number = rack.devices()[channel as usize].number;
        assert_eq!(
            rack.performance().take_requests().arm_note,
            Some(DeviceScope::Device(number)),
            "record-arm {} arms slot {}",
            channel + 1,
            channel + 1
        );
    }

    // Clip-stop 0x34 and scene 0x52-0x56 are pinned in the table too.
    for channel in 0..4u8 {
        apply_on_port(&rack, "APC40", note(channel, 0x34, 127));
        apply_on_port(&rack, "APC40", note_off(channel, 0x34));
        let muted = rack.devices()[channel as usize].state.is_muted();
        rack.devices()[channel as usize].state.set_mute(false);
        assert!(
            muted,
            "clip-stop {} mutes slot {}",
            channel + 1,
            channel + 1
        );
    }
    for (note_number, expected) in [
        (0x52, "Pause"),
        (0x53, "Panic"),
        (0x54, "PatternPrev"),
        (0x55, "PatternNext"),
        (0x56, "EffectOn"),
    ] {
        let target = template_target(
            "Akai APC40 Mk1",
            MidiInput::Note {
                channel: None,
                note: note_number,
            },
        );
        assert!(matches!(
            (expected, target),
            ("Pause", TemplateTarget::Direct(PerformanceTarget::Pause))
                | ("Panic", TemplateTarget::Direct(PerformanceTarget::Panic))
                | (
                    "PatternPrev",
                    TemplateTarget::Direct(PerformanceTarget::PatternPrev {
                        device: DeviceScope::Focused
                    })
                )
                | (
                    "PatternNext",
                    TemplateTarget::Direct(PerformanceTarget::PatternNext {
                        device: DeviceScope::Focused
                    })
                )
                | (
                    "EffectOn",
                    TemplateTarget::Direct(PerformanceTarget::EffectOn {
                        scope: EffectScope::Focused
                    })
                )
        ));
    }
    // Unmapped control: crossfader CC 15 and record-arm columns 5-8 are not consumed.
    assert!(!apply_on_port(&rack, "APC40", cc(0, 15, 100)));
    assert!(!apply_on_port(&rack, "APC40", note(4, 0x30, 100)));
}

#[test]
fn the_apc40_mk2_template_keeps_its_sequential_grid_on_its_own_row() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk2").unwrap());
    assert_eq!(
        rack.performance().map().port_match.as_deref(),
        Some("APC40 mkII")
    );
    for (index, note_number) in (0x10u8..=0x17).enumerate() {
        apply_on_port(&rack, "APC40 mkII", note(0, note_number, 127));
        apply_on_port(&rack, "APC40 mkII", note_off(0, note_number));
        assert_eq!(
            rack.performance().take_requests().pattern_slot,
            Some((DeviceScope::Focused, index))
        );
    }
    for (number, flag) in [(0x5B, "play"), (0x5C, "stop"), (0x5D, "record")] {
        apply_on_port(&rack, "APC40 mkII", note(0, number, 127));
        apply_on_port(&rack, "APC40 mkII", note_off(0, number));
        let requests = rack.performance().take_requests();
        match flag {
            "play" => assert!(requests.play),
            "stop" => assert!(requests.stop),
            _ => assert!(requests.record),
        }
    }
    apply_on_port(&rack, "APC40 mkII", note(0, 0x62, 127));
    assert!(rack.performance().note_focus());
    for channel in 0..4u8 {
        apply_on_port(&rack, "APC40 mkII", note(channel, 0x30, 127));
        apply_on_port(&rack, "APC40 mkII", note_off(channel, 0x30));
        let number = rack.devices()[channel as usize].number;
        assert_eq!(
            rack.performance().take_requests().arm_note,
            Some(DeviceScope::Device(number)),
            "record-arm {} arms slot {}",
            channel + 1,
            channel + 1
        );
    }
    sweep(&rack, "APC40 mkII", 0, 7);
    sweep(&rack, "APC40 mkII", 1, 7);
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.volume.get() - 1.0).abs() < 1e-3);
    // Mk2 sequential grid rows and clip-stop/scene rows are pinned.
    for (channel, note_number) in (0..4u8).zip(0x00..=0x03u8) {
        let target = template_target(
            "Akai APC40 Mk2",
            MidiInput::Note {
                channel: None,
                note: note_number,
            },
        );
        let expected = PerformanceTarget::FocusDevice(channel as usize);
        assert_eq!(target, TemplateTarget::Direct(expected));
    }
    for (slot, note_number) in (0..4usize).zip(0x08..=0x0Bu8) {
        assert_eq!(
            template_target(
                "Akai APC40 Mk2",
                MidiInput::Note {
                    channel: None,
                    note: note_number
                }
            ),
            TemplateTarget::TrackAt {
                slot,
                target: PerformanceTarget::Mute {
                    device: DeviceScope::Focused
                }
            }
        );
    }
    for (index, note_number) in (0..4usize).zip(0x20..=0x23u8) {
        let focus = [
            EffectFocus::TrackFx0,
            EffectFocus::TrackFx1,
            EffectFocus::GlobalFx0,
            EffectFocus::GlobalFx1,
        ][index];
        assert_eq!(
            template_target(
                "Akai APC40 Mk2",
                MidiInput::Note {
                    channel: None,
                    note: note_number
                }
            ),
            TemplateTarget::Direct(PerformanceTarget::FocusEffect(focus))
        );
    }
    for (channel, note_number) in (0..4u8).zip(0x33..=0x34u8) {
        let _ = template_target(
            "Akai APC40 Mk2",
            MidiInput::Note {
                channel: Some(channel),
                note: note_number,
            },
        );
    }
    for note_number in [0x52, 0x53, 0x54, 0x55, 0x56, 0x5B, 0x5C, 0x5D, 0x62] {
        let _ = template_target(
            "Akai APC40 Mk2",
            MidiInput::Note {
                channel: None,
                note: note_number,
            },
        );
    }
    assert!(
        templates::by_name("Akai APC40 Mk2")
            .unwrap()
            .bindings
            .iter()
            .all(|binding| binding.input
                != MidiInput::Note {
                    channel: None,
                    note: 0x24
                }),
        "0x24 is an unmapped grid pad"
    );
    for (cc_number, target) in [
        (
            16,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 0,
            },
        ),
        (
            17,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 1,
            },
        ),
        (
            18,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 2,
            },
        ),
        (
            19,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Cutoff,
            },
        ),
        (
            20,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Resonance,
            },
        ),
        (
            21,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::EnvMod,
            },
        ),
        (
            22,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Decay,
            },
        ),
        (
            23,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Accent,
            },
        ),
    ] {
        assert_eq!(
            template_target(
                "Akai APC40 Mk2",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    assert_eq!(
        templates::by_name("Akai APC40 Mk2").unwrap().bindings.len(),
        62
    );
    assert!(!apply_on_port(&rack, "APC40 mkII", note(0, 0x24, 127)));
}

#[test]
fn the_f1_template_maps_four_faders_four_pans_four_mutes_and_sixteen_pads() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Traktor Kontrol F1").unwrap());
    assert_eq!(
        rack.performance().map().port_match.as_deref(),
        Some("Kontrol F1")
    );
    assert!(!rack.performance().map().note_focus);
    assert!(!templates::by_name("Traktor Kontrol F1").unwrap().note_focus);
    for slot in 0..4usize {
        sweep(&rack, "Kontrol F1", 0, 21 + slot as u8);
        assert!((rack.devices()[slot].state.volume.get() - 1.0).abs() < 1e-3);
        sweep(&rack, "Kontrol F1", 0, 25 + slot as u8);
        assert!((rack.devices()[slot].state.pan.get() - 1.0).abs() < 1e-3);
    }
    for slot in 0..4usize {
        apply_on_port(&rack, "Kontrol F1", note(0, 60 + slot as u8, 127));
        apply_on_port(&rack, "Kontrol F1", note_off(0, 60 + slot as u8));
        let muted = rack.devices()[slot].state.is_muted();
        rack.devices()[slot].state.set_mute(false);
        assert!(muted, "mute {} toggles slot {}", slot + 1, slot + 1);
    }
    // Pad rows: row 1 device focus, row 2 effect focus, row 3 prev/next/on/step, row 4 transport.
    apply_on_port(&rack, "Kontrol F1", note(0, 36, 127));
    assert_eq!(rack.performance().focus_device(), rack.devices()[0].number);
    apply_on_port(&rack, "Kontrol F1", note_off(0, 36));
    apply_on_port(&rack, "Kontrol F1", note(0, 40, 127));
    assert_eq!(rack.performance().effect_focus(), EffectFocus::TrackFx0);
    apply_on_port(&rack, "Kontrol F1", note_off(0, 40));
    apply_on_port(&rack, "Kontrol F1", note(0, 44, 127));
    apply_on_port(&rack, "Kontrol F1", note_off(0, 44));
    assert_eq!(rack.performance().effect_focus(), EffectFocus::GlobalEq);
    apply_on_port(&rack, "Kontrol F1", note(0, 48, 127));
    assert!(rack.performance().take_requests().play);
    apply_on_port(&rack, "Kontrol F1", note(0, 51, 127));
    assert!(rack.performance().take_requests().panic);
    for (note_number, target) in [
        (36, PerformanceTarget::FocusDevice(0)),
        (39, PerformanceTarget::FocusDevice(3)),
        (40, PerformanceTarget::FocusEffect(EffectFocus::TrackFx0)),
        (43, PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1)),
        (44, PerformanceTarget::EffectPrev),
        (47, PerformanceTarget::StepMode),
        (48, PerformanceTarget::Play),
        (51, PerformanceTarget::Panic),
    ] {
        assert_eq!(
            template_target(
                "Traktor Kontrol F1",
                MidiInput::Note {
                    channel: None,
                    note: note_number
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
}

#[test]
fn the_nano_and_mpk_template_tables_are_pinned_in_full() {
    for (cc_number, slot) in (0..4u8).zip(0..4usize) {
        assert_eq!(
            template_target(
                "Korg nanoKONTROL2",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::TrackAt {
                slot,
                target: PerformanceTarget::Volume {
                    device: DeviceScope::Focused
                }
            }
        );
    }
    for (cc_number, target) in [
        (4, PerformanceTarget::MasterVolume),
        (
            5,
            PerformanceTarget::Pan {
                device: DeviceScope::Focused,
            },
        ),
        (
            6,
            PerformanceTarget::Send {
                device: DeviceScope::Focused,
                slot: 0,
            },
        ),
        (
            7,
            PerformanceTarget::Send {
                device: DeviceScope::Focused,
                slot: 1,
            },
        ),
        (
            16,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 0,
            },
        ),
        (
            17,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 1,
            },
        ),
        (
            18,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 2,
            },
        ),
        (
            19,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Cutoff,
            },
        ),
        (
            20,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Resonance,
            },
        ),
        (
            21,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::EnvMod,
            },
        ),
        (
            22,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Decay,
            },
        ),
        (
            23,
            PerformanceTarget::Volume {
                device: DeviceScope::Focused,
            },
        ),
        (41, PerformanceTarget::Play),
        (42, PerformanceTarget::Stop),
        (43, PerformanceTarget::BarBack),
        (44, PerformanceTarget::BarForward),
        (45, PerformanceTarget::Record),
        (46, PerformanceTarget::Pause),
        (58, PerformanceTarget::FocusPrev),
        (59, PerformanceTarget::FocusNext),
        (
            61,
            PerformanceTarget::PatternPrev {
                device: DeviceScope::Focused,
            },
        ),
        (
            62,
            PerformanceTarget::PatternNext {
                device: DeviceScope::Focused,
            },
        ),
    ] {
        assert_eq!(
            template_target(
                "Korg nanoKONTROL2",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    for (cc_number, slot) in (32..=35u8).zip(0..4usize) {
        assert_eq!(
            template_target(
                "Korg nanoKONTROL2",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::TrackAt {
                slot,
                target: PerformanceTarget::Solo {
                    device: DeviceScope::Focused
                }
            }
        );
    }
    assert_eq!(
        template_target(
            "Korg nanoKONTROL2",
            MidiInput::Cc {
                channel: None,
                cc: 36
            }
        ),
        TemplateTarget::Direct(PerformanceTarget::Solo {
            device: DeviceScope::Focused
        }),
        "SOLO 5 is the focused SOLO key"
    );
    for (cc_number, target) in [
        (
            70,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 0,
            },
        ),
        (
            72,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 2,
            },
        ),
        (
            73,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Cutoff,
            },
        ),
        (
            76,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Decay,
            },
        ),
        (
            77,
            PerformanceTarget::Volume {
                device: DeviceScope::Focused,
            },
        ),
    ] {
        assert_eq!(
            template_target(
                "Akai MPK mini",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    for (cc_number, slot) in (64..=67u8).zip(0..4usize) {
        assert_eq!(
            template_target(
                "Korg nanoKONTROL2",
                MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }
            ),
            TemplateTarget::TrackAt {
                slot,
                target: PerformanceTarget::ArmNote {
                    device: DeviceScope::Focused
                }
            }
        );
    }
    assert_eq!(
        templates::by_name("Korg nanoKONTROL2")
            .unwrap()
            .bindings
            .len(),
        40
    );
    let nano = templates::by_name("Korg nanoKONTROL2").unwrap();
    for cc_number in 68..=71u8 {
        assert!(
            nano.bindings.iter().all(|binding| binding.input
                != MidiInput::Cc {
                    channel: None,
                    cc: cc_number
                }),
            "REC {} stays unmapped",
            cc_number - 63
        );
    }
    assert_eq!(
        templates::by_name("Akai MPK mini").unwrap().bindings.len(),
        16
    );
}

#[test]
fn apc40_templates_survive_save_and_load_with_every_row() {
    for name in ["Akai APC40 Mk1", "Akai APC40 Mk2"] {
        let mut rack = four_device_rack();
        rack.apply_template(templates::by_name(name).unwrap());
        assert_eq!(rack.performance().map().bindings.len(), 62);
        let saved = persist::rack_to_saved(&rack);
        assert_eq!(
            saved.performance.bindings.len(),
            62,
            "{name} keeps every binding on save"
        );
        assert_eq!(saved.performance.template.as_deref(), Some(name));
        let loaded = Rack::from_saved(&saved);
        let map = loaded.performance().map();
        assert_eq!(map.bindings.len(), 62, "{name} reloads every binding");
        assert!(map.bindings.iter().any(|b| b.input
            == MidiInput::Note {
                channel: Some(0),
                note: 0x33
            }));
        assert!(map.bindings.iter().any(|b| b.input
            == MidiInput::Note {
                channel: Some(0),
                note: 0x34
            }));

        let document = persist::RackDocument::of(&rack);
        let recalled = Rack::from_saved(&document.into_saved());
        assert_eq!(recalled.performance().map().bindings.len(), 62);
    }
}

#[test]
fn a_map_learned_after_a_template_saves_as_custom() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    rack.performance().bind(
        MidiInput::Cc {
            channel: Some(0),
            cc: 30,
        },
        PerformanceTarget::Play,
    );
    let saved = persist::rack_to_saved(&rack);
    assert_eq!(saved.performance.template, None);
    let loaded = Rack::from_saved(&saved);
    assert_eq!(loaded.performance().map().template, None);
    assert_eq!(
        loaded
            .performance()
            .map()
            .input_for_target(PerformanceTarget::Play),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 30
        })
    );
}

#[test]
fn the_generic_and_mpk_templates_consume_their_pads_without_playing_notes() {
    for (name, port) in [("GENERIC 8K/8P", "anything"), ("Akai MPK mini", "MPK mini")] {
        let mut rack = four_device_rack();
        rack.apply_template(templates::by_name(name).unwrap());
        let bus = rack.bus();
        let tempo = rack.tempo_cell();
        let mut router = Router::new(port, tempo);
        let published = bus.load();
        router.on_message(&published, &[0x90, 36, 100]); // pad 1 -> FocusDevice(0)
        assert_eq!(
            rack.performance().focus_device(),
            rack.devices()[0].number,
            "{name}: pad changes focus"
        );
        assert!(
            rack.devices()
                .iter()
                .all(|d| d.state.notes.is_empty() && d.state.waiting.is_empty()),
            "{name}: consumed pad never plays or writes a step"
        );
        router.on_message(&published, &[0x80, 36, 0]);
        // An unmapped note still follows note routing (note focus is on for both, to the focused device).
        router.on_message(&published, &[0x90, 60, 100]);
        let focused = rack
            .devices()
            .iter()
            .position(|d| d.number == rack.performance().focus_device())
            .unwrap();
        assert_eq!(
            rack.devices()[focused].state.notes.last(),
            Some(60),
            "{name}: an unmapped note still plays"
        );
    }
}

#[test]
fn applying_and_clearing_a_template_names_the_map_custom_or_the_template() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    assert_eq!(
        rack.performance().map().template.as_deref(),
        Some("E-MU Xboard25")
    );
    assert!(rack.performance().note_focus());
    rack.performance().bind(
        MidiInput::Cc {
            channel: Some(0),
            cc: 30,
        },
        PerformanceTarget::Play,
    );
    assert_eq!(rack.performance().map().template, None);
    rack.clear_performance_map();
    let map = rack.performance().map();
    assert!(map.bindings.is_empty());
    assert_eq!(map.template, None);
    assert!(!map.note_focus);

    // Saved resolved bindings survive the round trip, not a pointer to the table.
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    let saved = persist::rack_to_saved(&rack);
    assert_eq!(saved.performance.template.as_deref(), Some("E-MU Xboard25"));
    let loaded = Rack::from_saved(&saved);
    assert_eq!(loaded.performance().map().bindings.len(), 16);
    assert_eq!(
        loaded
            .performance()
            .map()
            .input_for_target(PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Waveform
            }),
        Some(MidiInput::Cc {
            channel: None,
            cc: 21
        })
    );
    // No template row may be an empty control or a non-ASCII caption.
    for template in templates::templates() {
        for binding in template.bindings {
            assert!(!binding.control.is_empty());
            assert!(binding.control.is_ascii());
        }
    }
}

#[test]
fn every_remaining_shipped_row_is_pinned() {
    let mpk_knobs = [
        PerformanceTarget::EffectKnob {
            scope: EffectScope::Focused,
            index: 0,
        },
        PerformanceTarget::EffectKnob {
            scope: EffectScope::Focused,
            index: 1,
        },
        PerformanceTarget::EffectKnob {
            scope: EffectScope::Focused,
            index: 2,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Resonance,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::EnvMod,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Decay,
        },
        PerformanceTarget::Volume {
            device: DeviceScope::Focused,
        },
    ];
    for (index, target) in mpk_knobs.into_iter().enumerate() {
        assert_eq!(
            template_target(
                "Akai MPK mini",
                MidiInput::Cc {
                    channel: None,
                    cc: 70 + index as u8
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    let mpk_pads = [
        PerformanceTarget::FocusDevice(0),
        PerformanceTarget::FocusDevice(1),
        PerformanceTarget::FocusDevice(2),
        PerformanceTarget::FocusDevice(3),
        PerformanceTarget::EffectPrev,
        PerformanceTarget::EffectNext,
        PerformanceTarget::EffectOn {
            scope: EffectScope::Focused,
        },
        PerformanceTarget::Panic,
    ];
    for (index, target) in mpk_pads.into_iter().enumerate() {
        assert_eq!(
            template_target(
                "Akai MPK mini",
                MidiInput::Note {
                    channel: None,
                    note: 36 + index as u8
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    let mut generic_knobs = vec![
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Waveform,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Tuning,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Resonance,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::EnvMod,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Decay,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Accent,
        },
        PerformanceTarget::Volume {
            device: DeviceScope::Focused,
        },
    ];
    for (index, target) in generic_knobs.drain(..).enumerate() {
        assert_eq!(
            template_target(
                "GENERIC 8K/8P",
                MidiInput::Cc {
                    channel: None,
                    cc: 21 + index as u8
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    let mut generic_pads = mpk_pads.to_vec();
    for (index, target) in generic_pads.drain(..).enumerate() {
        assert_eq!(
            template_target(
                "GENERIC 8K/8P",
                MidiInput::Note {
                    channel: None,
                    note: 36 + index as u8
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
    let f1_pads = [
        PerformanceTarget::FocusDevice(0),
        PerformanceTarget::FocusDevice(1),
        PerformanceTarget::FocusDevice(2),
        PerformanceTarget::FocusDevice(3),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx0),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx1),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx0),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1),
        PerformanceTarget::EffectPrev,
        PerformanceTarget::EffectNext,
        PerformanceTarget::EffectOn {
            scope: EffectScope::Focused,
        },
        PerformanceTarget::StepMode,
        PerformanceTarget::Play,
        PerformanceTarget::Pause,
        PerformanceTarget::Stop,
        PerformanceTarget::Panic,
    ];
    for (index, target) in f1_pads.into_iter().enumerate() {
        assert_eq!(
            template_target(
                "Traktor Kontrol F1",
                MidiInput::Note {
                    channel: None,
                    note: 36 + index as u8
                }
            ),
            TemplateTarget::Direct(target)
        );
    }
}

#[test]
fn the_xboard_template_uses_the_documented_sixteen_knobs_and_note_focus() {
    let template = templates::by_name("E-MU Xboard25").unwrap();
    assert_eq!(template.port_match, Some("Xboard25"));
    assert!(template.note_focus);
    assert_eq!(template.bindings.len(), 16);
}

#[test]
fn the_longer_port_match_wins_when_mk1_and_mk2_are_both_active() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    rack.apply_template(templates::by_name("Akai APC40 Mk2").unwrap());
    assert!(rack.performance().template_active("Akai APC40 Mk1"));
    assert!(rack.performance().template_active("Akai APC40 Mk2"));
    assert!(!rack.performance().note_focus());
    // Both templates bind note 0x62 to NOTE FOCUS. The MkII port also contains "APC40", so without longest-match
    // precedence both layers would fire and toggle twice; the longer match must win.
    let consumed = apply_on_port(&rack, "APC40 mkII", note(0, 0x62, 127));
    assert!(consumed, "the MkII layer consumes its NOTE FOCUS note");
    assert!(
        rack.performance().note_focus(),
        "one NOTE FOCUS flip, not a double toggle from the overlapping Mk1 layer"
    );
    // A Mk1-only binding does not fire from a MkII port either.
    let focus_before = rack.performance().focus_device();
    let _ = apply_on_port(&rack, "APC40 mkII", note(0, 0x35, 127));
    assert_eq!(
        rack.performance().focus_device(),
        focus_before,
        "the MkI layer's FocusDevice pad is not reachable from an MkII port"
    );
}

#[test]
fn a_face_learn_from_an_unlisted_port_adds_a_custom_layer_without_touching_templates() {
    let rack = four_device_rack();
    let tempo = PerformanceTarget::Tempo;
    rack.performance().install_layers(vec![
        PerformanceMap {
            template: Some("A".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 1,
                },
                target: PerformanceTarget::Play,
                source: None,
            }],
        },
        PerformanceMap {
            template: Some("B".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 2,
                },
                target: tempo,
                source: None,
            }],
        },
    ]);
    rack.performance().learn_start(tempo);
    let _ = apply_on_port(&rack, "Other", cc(0, 30, 127));
    let heard = rack.performance().heard_capture().expect("captured");
    assert!(!heard.port_matched, "Other matches neither template layer");
    assert!(heard.layer.is_none());
    assert_eq!(heard.source.as_deref(), Some("Other"));
    rack.performance().cancel_learn();
    rack.performance()
        .bind_capture(heard.input, tempo, heard.port_matched);
    let set = rack.performance().layers();
    assert_eq!(
        set.layers.len(),
        3,
        "a custom layer was added instead of stripping a template layer"
    );
    assert_eq!(set.layers[0].template.as_deref(), Some("A"));
    assert_eq!(set.layers[0].port_match.as_deref(), Some("APC40"));
    assert_eq!(set.layers[1].template.as_deref(), Some("B"));
    assert_eq!(set.layers[1].port_match.as_deref(), Some("Xboard25"));
    assert_eq!(
        set.layers[1].input_for_target(tempo),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 2
        }),
        "the template's own TEMPO binding is untouched"
    );
    assert_eq!(set.layers[2].template, None);
    assert_eq!(set.layers[2].port_match, None);
    assert_eq!(
        set.layers[2].input_for_target(tempo),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 30
        }),
        "the new binding lives in the custom layer"
    );
    let before = rack.tempo_bpm();
    let _ = apply_on_port(&rack, "Other", cc(0, 30, 0));
    let _ = apply_on_port(&rack, "Other", cc(0, 30, 127));
    assert_ne!(
        rack.tempo_bpm(),
        before,
        "the custom layer's binding answers the unlisted port"
    );
}

#[test]
fn two_active_templates_route_only_their_own_ports_and_keep_both_layers() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    assert_eq!(
        rack.performance().active_templates(),
        vec!["Akai APC40 Mk1", "E-MU Xboard25"]
    );
    assert_eq!(rack.performance().layers().layers.len(), 2);
    assert!(rack.performance().template_active("Akai APC40 Mk1"));
    assert!(rack.performance().template_active("E-MU Xboard25"));

    // The APC40 moves the mixer strip, and its CC 7 is not on the Xboard layer.
    rack.devices()[0].state.volume.set(0.2);
    sweep(&rack, "Xboard25", 0, 7);
    assert!((rack.devices()[0].state.volume.get() - 0.2).abs() < 1e-3);
    sweep(&rack, "APC40", 0, 7);
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);

    // The Xboard moves the focused machine's CUT OFF; the APC40's CC 23 is ACCENT, not CUT OFF.
    rack.devices()[0].state.cutoff.set(0.2);
    sweep(&rack, "APC40", 0, 23);
    assert!(
        (rack.devices()[0].state.cutoff.get() - 0.2).abs() < 1e-3,
        "the APC40 port must not drive the Xboard binding"
    );
    sweep(&rack, "Xboard25", 0, 23);
    assert!((rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3);

    // A rack tempo binding on the Xboard is not reached from the APC40 port.
    let tempo = rack.tempo_bpm();
    sweep(&rack, "APC40", 0, 36);
    assert!((rack.tempo_bpm() - tempo).abs() < 1e-6);
    sweep(&rack, "Xboard25", 0, 36);
    assert!((rack.tempo_bpm() - acid_core::timing::MAX_BPM).abs() < 1e-6);
}

#[test]
fn active_templates_toggle_individually_and_leave_one_custom_layer_when_all_go() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    assert!(rack.performance().note_focus());
    assert!(rack.toggle_template("E-MU Xboard25"));
    assert_eq!(
        rack.performance().active_templates(),
        vec!["Akai APC40 Mk1"]
    );
    assert_eq!(rack.performance().layers().layers.len(), 1);
    assert_eq!(rack.performance().map().bindings.len(), 62);
    assert!(
        !rack.performance().note_focus(),
        "removing the only focus-on template turns note focus off"
    );
    assert!(rack.toggle_template("Akai APC40 Mk1"));
    assert!(rack.performance().active_templates().is_empty());
    assert_eq!(rack.performance().layers().layers.len(), 1);
    assert!(rack.performance().map().bindings.is_empty());

    // CLEAR empties every layer, not just the first.
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    rack.clear_performance_map();
    assert!(rack.performance().active_templates().is_empty());
    assert_eq!(rack.performance().layers().layers.len(), 1);
    assert!(rack.performance().map().bindings.is_empty());
    assert!(rack.performance().map().port_match.is_none());
    assert!(!rack.performance().note_focus());
}

#[test]
fn cross_layer_duplicate_targets_stay_in_their_layers_and_route_by_their_ports() {
    let rack = four_device_rack();
    let tempo = PerformanceTarget::Tempo;
    rack.performance().install_layers(vec![
        PerformanceMap {
            template: Some("A".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 10,
                },
                target: tempo,
                source: None,
            }],
        },
        PerformanceMap {
            template: Some("B".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 20,
                },
                target: tempo,
                source: None,
            }],
        },
    ]);
    assert_eq!(rack.performance().layers().binding_count(), 2);
    let _ = apply_on_port(&rack, "APC40", cc(0, 10, 0));
    let _ = apply_on_port(&rack, "APC40", cc(0, 10, 127));
    let after_a = rack.tempo_bpm();
    assert!(
        (after_a - acid_core::timing::MAX_BPM).abs() < 1e-6,
        "the APC layer drives TEMPO up"
    );
    // The Xboard slot is fresh: the first 127 engages pickup at the current top, the 0 then turns it down.
    let _ = apply_on_port(&rack, "Xboard25", cc(0, 20, 127));
    let _ = apply_on_port(&rack, "Xboard25", cc(0, 20, 0));
    let after_b = rack.tempo_bpm();
    assert_ne!(after_b, after_a, "both layers drive the same target");
    assert!(
        (after_b - acid_core::timing::MIN_BPM).abs() < 1e-6,
        "the Xboard layer drives TEMPO down"
    );
    assert_eq!(
        rack.performance().layers().layers[0].bindings.len(),
        1,
        "the APC layer keeps its binding"
    );
    assert_eq!(
        rack.performance().layers().layers[1].bindings.len(),
        1,
        "the Xboard layer keeps its binding"
    );
}

#[test]
fn two_active_templates_survive_a_save_and_load_and_focus_only_the_keyboard_port() {
    let mut rack = four_device_rack();
    rack.apply_template(templates::by_name("Akai APC40 Mk1").unwrap());
    rack.apply_template(templates::by_name("E-MU Xboard25").unwrap());
    let saved = persist::rack_to_saved(&rack);
    assert_eq!(saved.version, persist::SAVE_VERSION);
    assert_eq!(saved.performance.extra_layers.len(), 2);
    let loaded = Rack::from_saved(&saved);
    assert_eq!(
        loaded.performance().active_templates(),
        vec!["Akai APC40 Mk1", "E-MU Xboard25"]
    );
    assert_eq!(loaded.performance().layers().layers.len(), 2);
    assert_eq!(loaded.performance().map().bindings.len(), 78);

    // The Xboard layer asks for note focus; the APC40 layer does not. The focused machine hears Xboard notes only;
    // the APC40's unmapped notes still follow the devices' own filters.
    loaded
        .performance()
        .set_focus_device(loaded.devices()[0].number);
    let bus = loaded.hold();
    let mut xboard = Router::new("Xboard25", loaded.tempo_cell());
    let mut apc = Router::new("APC40", loaded.tempo_cell());
    xboard.on_message(&bus, &[0x90, 60, 100]);
    apc.on_message(&bus, &[0x90, 62, 100]);
    assert_eq!(loaded.devices()[0].state.notes.last(), Some(62));
    assert_eq!(
        loaded.devices()[1].state.notes.last(),
        Some(62),
        "the APC40 note is not focused and reaches every device that hears it"
    );
    assert!(
        !loaded.devices()[1]
            .state
            .notes
            .iter()
            .any(|note| note == 60)
    );
}

/// A hand-written template carrying the three Junior target helpers, the shape a future shipped Junior row would take.
static JUNIOR_PROBE_BINDINGS: [templates::TemplateBinding; 3] = [
    templates::TemplateBinding {
        control: "JUNIOR CUT OFF",
        input: MidiInput::Cc {
            channel: None,
            cc: 16,
        },
        target: TemplateTarget::Direct(templates::focused_junior_knob(JuniorKnob::Cutoff)),
    },
    templates::TemplateBinding {
        control: "JUNIOR WAVE",
        input: MidiInput::Cc {
            channel: None,
            cc: 17,
        },
        target: TemplateTarget::Direct(templates::focused_junior_wave()),
    },
    templates::TemplateBinding {
        control: "JUNIOR CHORUS",
        input: MidiInput::Cc {
            channel: None,
            cc: 18,
        },
        target: TemplateTarget::Direct(templates::focused_junior_chorus()),
    },
];

static JUNIOR_PROBE_TEMPLATE: templates::ControllerTemplate = templates::ControllerTemplate {
    name: "JUNIOR PROBE",
    port_match: Some("JUNIORPROBE"),
    note_focus: false,
    bindings: &JUNIOR_PROBE_BINDINGS,
};

#[test]
fn junior_targets_apply_to_the_focused_junior_and_drive_its_patch() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let junior = rack.add(DeviceKind::Junior).unwrap();
    let number = rack.devices()[junior].number;
    rack.performance().set_focus_device(number);
    assert!(rack.apply_template(&JUNIOR_PROBE_TEMPLATE));

    // The Direct rows keep the focused scope, so dispatch follows the selected device.
    let map = rack.performance().map();
    for target in [
        templates::focused_junior_knob(JuniorKnob::Cutoff),
        templates::focused_junior_wave(),
        templates::focused_junior_chorus(),
    ] {
        assert!(
            map.binding_for_target(target).is_some(),
            "{target:?} was not installed on the focused device"
        );
    }

    // Sweeping the dial reaches the focused Junior's patch; the wave selector steps to PULSE; chorus toggles on press.
    sweep(&rack, "JUNIORPROBE", 0, 16);
    assert_eq!(JuniorKnob::Cutoff.read(&rack.devices()[junior].state), 1.0);
    sweep(&rack, "JUNIORPROBE", 0, 17);
    assert_eq!(
        junior_knobs::wave(&rack.devices()[junior].state),
        Wave::Pulse
    );
    assert!(apply_on_port(&rack, "JUNIORPROBE", cc(0, 18, 127)));
    assert_eq!(
        junior_knobs::chorus(&rack.devices()[junior].state),
        Chorus::One
    );
}
