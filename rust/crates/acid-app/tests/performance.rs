//! The rack-level performance map, seen through the router and the save file.

use acid_app::device::{DeviceKind, Rack};
use acid_app::lfo_control::LfoControl;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, Binding, DeviceScope, EffectFocus, EffectScope, MappingSection, MidiInput,
    PerformanceMap, PerformanceState, PerformanceTarget, TargetKind,
};
use acid_app::midi::route::{Channel, Ports, Role};
use acid_app::midi::route::{InputFilter, Router};
use acid_app::midi::templates;
use acid_app::persist::{
    self, SavedBinding, SavedInput, SavedPerformance, SavedState, SavedTarget,
};
use acid_core::drums::{Drum, FilterKind};
use acid_core::lfo::{Dest, Shape};

fn must<T, E: std::fmt::Debug>(result: Result<T, E>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{what}: {error:?}"),
    }
}

fn must_some<T>(value: Option<T>, what: &str) -> T {
    match value {
        Some(value) => value,
        None => panic!("{what}: expected Some"),
    }
}

fn install_template(rack: &mut Rack, name: &str) {
    assert!(
        rack.apply_template(must_some(templates::by_name(name), name)),
        "template {name} did not load"
    );
}

fn two_device_rack() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::Acid), "add acid device");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    rack
}

fn three_device_rack() -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::Acid), "add a second acid device");
    must(rack.add(DeviceKind::Acid), "add a third acid device");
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
    install_template(&mut rack, "E-MU Xboard25");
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
fn keyboard_lock_sends_controller_notes_only_to_the_locked_device() {
    for note_focus in [false, true] {
        let mut rack = two_device_rack();
        install_template(&mut rack, "E-MU Xboard25");
        rack.performance().set_note_focus(note_focus);
        rack.performance()
            .set_focus_device(rack.devices()[0].number);
        rack.performance()
            .set_keyboard_locks(vec![rack.devices()[1].number]);
        let tempo = rack.tempo_cell();
        let mut router = Router::new("Xboard25", tempo);

        send(&rack, &mut router, &[0x90, 60, 100]);
        assert!(
            rack.devices()[0].state.notes.is_empty(),
            "the selected device stays silent (note focus {note_focus})"
        );
        assert_eq!(
            rack.devices()[1].state.notes.last(),
            Some(60),
            "the locked device hears the note (note focus {note_focus})"
        );

        send(&rack, &mut router, &[0x80, 60, 0]);
        assert!(
            rack.devices()[1].state.notes.is_empty(),
            "the release closes the locked device (note focus {note_focus})"
        );
        assert!(rack.devices()[0].state.notes.is_empty());
    }
}

#[test]
fn keyboard_lock_overrides_device_filters_but_not_role() {
    let mut rack = two_device_rack();
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    // A filter that would exclude this message: no port match and the wrong channel.
    rack.set_inputs(
        1,
        InputFilter {
            ports: Ports::Named(vec!["nanoKONTROL".into()]),
            channel: Channel::One(9),
            role: Role::PlayAndControl,
        },
    );
    rack.performance()
        .set_keyboard_locks(vec![rack.devices()[1].number]);
    let tempo = rack.tempo_cell();
    let mut router = Router::new("Launchkey MIDI", tempo);

    send(&rack, &mut router, &[0x90, 60, 100]);
    assert_eq!(
        rack.devices()[1].state.notes.last(),
        Some(60),
        "the lock bypasses the device's PORTS/CHANNEL filter"
    );
    assert!(rack.devices()[0].state.notes.is_empty());
    send(&rack, &mut router, &[0x80, 60, 0]);

    // Role is still a gate: a controller-only box must not start a note even when locked.
    rack.set_inputs(
        1,
        InputFilter {
            role: Role::ControlOnly,
            ..InputFilter::everything()
        },
    );
    send(&rack, &mut router, &[0x90, 61, 100]);
    assert!(
        rack.devices()[1].state.notes.is_empty(),
        "a ControlOnly device hears no note under the lock"
    );
    assert!(rack.devices()[0].state.notes.is_empty());
}

#[test]
fn removing_one_locked_device_keeps_the_rest_of_its_chain() {
    let mut rack = two_device_rack();
    must(rack.add(DeviceKind::Acid), "add a third device");
    must(rack.add(DeviceKind::Acid), "add a fourth device");
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    let third = rack.devices()[2].number;
    let fourth = rack.devices()[3].number;

    rack.performance().set_keyboard_locks(vec![first, second]);
    rack.performance().set_automation_locks(vec![second, third]);
    let before = (
        Vec::clone(&rack.performance().keyboard_locks()),
        Vec::clone(&rack.performance().automation_locks()),
    );

    // The chains name devices by their stable numbers, so a move keeps every membership.
    assert!(rack.move_device(0, 2), "move the first device to the end");
    assert_eq!(
        (
            Vec::clone(&rack.performance().keyboard_locks()),
            Vec::clone(&rack.performance().automation_locks()),
        ),
        before,
        "moving devices does not change which numbers are locked"
    );

    let index_of = |rack: &Rack, number: usize| {
        rack.devices()
            .iter()
            .position(|device| device.number == number)
            .unwrap_or_else(|| panic!("device {number} should still be in the rack"))
    };
    // Removing a member of both chains removes only that number from each.
    must(
        rack.remove(index_of(&rack, second)),
        "remove the shared member",
    );
    assert_eq!(*rack.performance().keyboard_locks(), vec![first]);
    assert_eq!(*rack.performance().automation_locks(), vec![third]);
    assert!(rack.performance().keyboard_locked(first));
    assert!(!rack.performance().keyboard_locked(second));
    assert!(rack.performance().automation_locked(third));

    // Removing the last member of the keyboard chain empties it and leaves the automation chain alone.
    must(
        rack.remove(index_of(&rack, first)),
        "remove the last keyboard member",
    );
    assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());
    assert_eq!(*rack.performance().automation_locks(), vec![third]);

    // Removing the last member of the automation chain empties it too.
    must(
        rack.remove(index_of(&rack, third)),
        "remove the last automation member",
    );
    assert_eq!(*rack.performance().automation_locks(), Vec::<usize>::new());
    assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());

    // Loading a document replaces every device, so both chains clear.
    rack.performance().set_keyboard_locks(vec![fourth]);
    rack.performance().set_automation_locks(vec![fourth]);
    rack.replace_devices_from(&SavedState::default());
    assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());
    assert_eq!(*rack.performance().automation_locks(), Vec::<usize>::new());
}

#[test]
fn automation_lock_sends_focused_ccs_to_the_locked_device() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    rack.performance().set_automation_locks(vec![second]);
    cc_map(
        &rack,
        vec![(
            74,
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Cutoff,
            },
        )],
    );
    rack.devices()[0].state.cutoff.set(0.2);
    rack.devices()[1].state.cutoff.set(0.2);
    let _ = apply_cc(&rack, "any", 0, 74, 0);
    assert!(apply_cc(&rack, "any", 0, 74, 127));
    assert!(
        (rack.devices()[1].state.cutoff.get() - 1.0).abs() < 1e-3,
        "the focused CC moves the locked device's cutoff"
    );
    assert!(
        (rack.devices()[0].state.cutoff.get() - 0.2).abs() < 1e-3,
        "the selected device is untouched while automation is locked elsewhere"
    );
}

#[test]
fn automation_lock_keeps_explicit_and_global_mappings_on_their_targets() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    rack.performance().set_automation_locks(vec![second]);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::Knob {
                    device: DeviceScope::Device(first),
                    knob: acid_app::knobs::Knob::Cutoff,
                },
            ),
            (2, PerformanceTarget::Tempo),
            (3, PerformanceTarget::MasterVolume),
        ],
    );
    rack.devices()[0].state.cutoff.set(0.2);
    rack.devices()[1].state.cutoff.set(0.2);
    let sweep = |rack: &Rack, cc: u8| {
        let _ = apply_cc(rack, "any", 0, cc, 0);
        let _ = apply_cc(rack, "any", 0, cc, 127);
    };

    sweep(&rack, 1);
    assert!(
        (rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3,
        "an explicit DEV binding still moves its own device"
    );
    assert!(
        (rack.devices()[1].state.cutoff.get() - 0.2).abs() < 1e-3,
        "the locked device is not moved by an explicit binding on another device"
    );

    let before_tempo = rack.tempo_bpm();
    sweep(&rack, 2);
    assert!(rack.tempo_bpm() > before_tempo, "tempo stays rack-global");

    sweep(&rack, 3);
    assert!(
        (rack.hold().global.master.get() - 1.0).abs() < 1e-3,
        "master volume stays rack-global"
    );
}

#[test]
fn automation_lock_covers_focused_mixer_and_track_effect_controls() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    rack.performance().set_automation_locks(vec![second]);
    rack.performance().set_effect_focus(EffectFocus::TrackFx0);
    cc_map(
        &rack,
        vec![
            (
                20,
                PerformanceTarget::Mute {
                    device: DeviceScope::Focused,
                },
            ),
            (
                21,
                PerformanceTarget::Solo {
                    device: DeviceScope::Focused,
                },
            ),
            (
                22,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 0,
                },
            ),
        ],
    );

    assert!(apply_cc(&rack, "any", 0, 20, 127));
    assert!(
        rack.devices()[1].state.is_muted(),
        "focused MUTE follows the lock"
    );
    assert!(!rack.devices()[0].state.is_muted());
    let _ = apply_cc(&rack, "any", 0, 20, 0);

    rack.devices()[0].state.slots[0].set_knob(0, 0.2);
    rack.devices()[1].state.slots[0].set_knob(0, 0.2);
    let _ = apply_cc(&rack, "any", 0, 22, 0);
    let _ = apply_cc(&rack, "any", 0, 22, 127);
    assert!(
        (rack.devices()[1].state.slots[0].knob(0) - 1.0).abs() < 1e-3,
        "a focused track-effect mapping follows the lock"
    );
    assert!((rack.devices()[0].state.slots[0].knob(0) - 0.2).abs() < 1e-3);

    assert!(apply_cc(&rack, "any", 0, 21, 127));
    assert_eq!(rack.soloed(), vec![second], "focused SOLO follows the lock");
    assert!(rack.devices()[1].state.is_soloed());
    assert!(!rack.devices()[0].state.is_soloed());
}

#[test]
fn focused_device_mappings_fan_out_to_every_automation_locked_device() {
    let rack = three_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    let third = rack.devices()[2].number;
    rack.performance().set_focus_device(third);
    rack.performance().set_automation_locks(vec![first, second]);
    cc_map(
        &rack,
        vec![
            (
                74,
                PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: acid_app::knobs::Knob::Cutoff,
                },
            ),
            (
                7,
                PerformanceTarget::Volume {
                    device: DeviceScope::Focused,
                },
            ),
            (
                10,
                PerformanceTarget::Pan {
                    device: DeviceScope::Focused,
                },
            ),
            (
                23,
                PerformanceTarget::Lfo {
                    device: DeviceScope::Focused,
                    lfo: 0,
                    control: LfoControl::Rate,
                },
            ),
            (
                24,
                PerformanceTarget::RePlayer {
                    device: DeviceScope::Focused,
                    control: acid_app::replayer_control::RePlayerControl::Start,
                },
            ),
            (
                30,
                PerformanceTarget::Knob {
                    device: DeviceScope::Device(first),
                    knob: acid_app::knobs::Knob::Cutoff,
                },
            ),
        ],
    );
    let sweep = |rack: &Rack, cc: u8| {
        let _ = apply_cc(rack, "any", 0, cc, 0);
        assert!(apply_cc(rack, "any", 0, cc, 127));
    };
    for device in rack.devices() {
        device.state.cutoff.set(0.2);
        device.state.pan.set(0.0);
        device.state.set_lfo_rate(0, 0.2);
        device
            .state
            .set_replayer_sound("test".to_string(), vec![0.0f32; 8].into(), 4.0);
        device.state.set_replayer_start(0.0);
    }

    sweep(&rack, 74);
    assert!((rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.cutoff.get() - 1.0).abs() < 1e-3);
    assert!(
        (rack.devices()[2].state.cutoff.get() - 0.2).abs() < 1e-3,
        "the selected third device is untouched by a focused mapping"
    );

    // An explicit DEV binding keeps its one target even while a chain exists.
    for device in rack.devices() {
        device.state.cutoff.set(0.2);
    }
    sweep(&rack, 30);
    assert!((rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.cutoff.get() - 0.2).abs() < 1e-3);
    assert!((rack.devices()[2].state.cutoff.get() - 0.2).abs() < 1e-3);

    sweep(&rack, 7);
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.volume.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[2].state.volume.get() - 0.8).abs() < 1e-3);

    sweep(&rack, 10);
    assert!((rack.devices()[0].state.pan.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.pan.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[2].state.pan.get()).abs() < 1e-3);

    sweep(&rack, 23);
    assert!((rack.devices()[0].state.lfo(0).rate - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.lfo(0).rate - 1.0).abs() < 1e-3);
    assert!((rack.devices()[2].state.lfo(0).rate - 0.2).abs() < 1e-3);

    sweep(&rack, 24);
    assert!((rack.devices()[0].state.replayer_start() - 4.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.replayer_start() - 4.0).abs() < 1e-3);
    assert!(rack.devices()[2].state.replayer_start().abs() < 1e-3);
}

#[test]
fn focused_track_effect_mappings_fan_out_to_every_automation_locked_device() {
    let rack = three_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    let third = rack.devices()[2].number;
    rack.performance().set_focus_device(third);
    rack.performance().set_automation_locks(vec![first, second]);
    rack.performance().set_effect_focus(EffectFocus::TrackFx0);
    cc_map(
        &rack,
        vec![
            (
                30,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 0,
                },
            ),
            (
                31,
                PerformanceTarget::EffectSwitch {
                    scope: EffectScope::Focused,
                    index: 0,
                },
            ),
            (
                32,
                PerformanceTarget::EffectOn {
                    scope: EffectScope::Focused,
                },
            ),
            (
                33,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::TrackFx {
                        device: DeviceScope::Device(second),
                        slot: 1,
                    },
                    index: 0,
                },
            ),
        ],
    );
    let sweep = |rack: &Rack, cc: u8| {
        let _ = apply_cc(rack, "any", 0, cc, 0);
        let _ = apply_cc(rack, "any", 0, cc, 127);
    };
    for device in rack.devices() {
        device.state.slots[0].set_knob(0, 0.2);
        device.state.slots[1].set_knob(0, 0.2);
    }

    sweep(&rack, 30);
    assert!((rack.devices()[0].state.slots[0].knob(0) - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.slots[0].knob(0) - 1.0).abs() < 1e-3);
    assert!(
        (rack.devices()[2].state.slots[0].knob(0) - 0.2).abs() < 1e-3,
        "the selected third device's focused effect slot is untouched"
    );

    // An explicit track-effect scope still names only its own device.
    sweep(&rack, 33);
    assert!((rack.devices()[0].state.slots[1].knob(0) - 0.2).abs() < 1e-3);
    assert!((rack.devices()[1].state.slots[1].knob(0) - 1.0).abs() < 1e-3);
    assert!((rack.devices()[2].state.slots[1].knob(0) - 0.2).abs() < 1e-3);

    let _ = apply_cc(&rack, "any", 0, 31, 127);
    assert!(rack.devices()[0].state.slots[0].switch(0));
    assert!(rack.devices()[1].state.slots[0].switch(0));
    assert!(!rack.devices()[2].state.slots[0].switch(0));
    let _ = apply_cc(&rack, "any", 0, 31, 0);

    let _ = apply_cc(&rack, "any", 0, 32, 127);
    assert!(rack.devices()[0].state.slots[0].is_on());
    assert!(rack.devices()[1].state.slots[0].is_on());
    assert!(!rack.devices()[2].state.slots[0].is_on());
    let _ = apply_cc(&rack, "any", 0, 32, 0);

    // A focused track EQ follows the same chain.
    rack.performance().set_effect_focus(EffectFocus::TrackEq);
    cc_map(
        &rack,
        vec![(
            40,
            PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 0,
            },
        )],
    );
    for device in rack.devices() {
        device.state.eq_low.set(0.2);
    }
    sweep(&rack, 40);
    assert!((rack.devices()[0].state.eq_low.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.eq_low.get() - 1.0).abs() < 1e-3);
    assert!((rack.devices()[2].state.eq_low.get() - 0.2).abs() < 1e-3);
}

#[test]
fn focused_midi_buttons_across_a_chain_do_not_disturb_explicit_targets() {
    let rack = three_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    let third = rack.devices()[2].number;
    rack.performance().set_focus_device(third);
    rack.performance().set_automation_locks(vec![first, second]);
    cc_map(
        &rack,
        vec![
            (
                30,
                PerformanceTarget::Solo {
                    device: DeviceScope::Device(second),
                },
            ),
            (
                31,
                PerformanceTarget::Mute {
                    device: DeviceScope::Device(first),
                },
            ),
            (
                32,
                PerformanceTarget::OctaveUp {
                    device: DeviceScope::Device(second),
                },
            ),
            (
                33,
                PerformanceTarget::OctaveUp {
                    device: DeviceScope::Focused,
                },
            ),
            (
                34,
                PerformanceTarget::Solo {
                    device: DeviceScope::Focused,
                },
            ),
            (
                35,
                PerformanceTarget::Mute {
                    device: DeviceScope::Focused,
                },
            ),
            (
                36,
                PerformanceTarget::KeyboardLock {
                    device: DeviceScope::Focused,
                },
            ),
            (
                37,
                PerformanceTarget::AutomationLock {
                    device: DeviceScope::Focused,
                },
            ),
        ],
    );
    let press = |rack: &Rack, cc: u8| {
        assert!(apply_cc(rack, "any", 0, cc, 127));
        let _ = apply_cc(rack, "any", 0, cc, 0);
    };

    // An explicit octave binding stays on its device; a focused one fans out across the chain.
    press(&rack, 32);
    assert_eq!(rack.devices()[0].state.take_octave_delta(), 0);
    assert_eq!(rack.devices()[1].state.take_octave_delta(), 1);
    assert_eq!(rack.devices()[2].state.take_octave_delta(), 0);
    press(&rack, 33);
    assert_eq!(rack.devices()[0].state.take_octave_delta(), 1);
    assert_eq!(rack.devices()[1].state.take_octave_delta(), 1);
    assert_eq!(rack.devices()[2].state.take_octave_delta(), 0);

    // Explicit SOLO and MUTE stay on their named devices.
    press(&rack, 30);
    assert_eq!(rack.soloed(), vec![second]);
    press(&rack, 30);
    assert!(rack.soloed().is_empty());
    press(&rack, 31);
    assert!(rack.devices()[0].state.is_muted());
    assert!(!rack.devices()[1].state.is_muted());
    assert!(!rack.devices()[2].state.is_muted());
    press(&rack, 31);

    // Focused SOLO/MUTE follow the primary locked device: the first chain member.
    press(&rack, 34);
    assert_eq!(rack.soloed(), vec![first]);
    press(&rack, 34);
    assert!(rack.soloed().is_empty());
    press(&rack, 35);
    assert!(rack.devices()[0].state.is_muted());
    assert!(!rack.devices()[1].state.is_muted());
    assert!(!rack.devices()[2].state.is_muted());
    press(&rack, 35);
    assert!(!rack.devices()[0].state.is_muted());

    // A focused lock binding toggles the selected device even while a chain exists.
    press(&rack, 36);
    assert_eq!(*rack.performance().keyboard_locks(), vec![third]);
    press(&rack, 36);
    assert!(rack.performance().keyboard_locks().is_empty());
    press(&rack, 37);
    assert_eq!(
        *rack.performance().automation_locks(),
        vec![third],
        "a normal press isolates the selected device out of an automation chain"
    );
    press(&rack, 37);
    assert!(rack.performance().automation_locks().is_empty());
}

#[test]
fn resolve_devices_and_resolve_effects_follow_the_automation_chain() {
    let rack = three_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    let third = rack.devices()[2].number;
    for (device, cutoff) in rack.devices().iter().zip([0.1f32, 0.2, 0.3]) {
        device.state.cutoff.set(cutoff);
    }
    rack.performance()
        .set_automation_locks(vec![first, 999, third]);
    let bus = rack.hold();

    let focused = performance::resolve_devices(rack.performance(), &bus, DeviceScope::Focused);
    assert_eq!(focused.len(), 2, "a missing chain member is skipped");
    assert!((focused[0].cutoff.get() - 0.1).abs() < 1e-4);
    assert!((focused[1].cutoff.get() - 0.3).abs() < 1e-4);
    let explicit =
        performance::resolve_devices(rack.performance(), &bus, DeviceScope::Device(second));
    assert_eq!(explicit.len(), 1);
    assert!((explicit[0].cutoff.get() - 0.2).abs() < 1e-4);
    let primary = must_some(
        performance::resolve_device(rack.performance(), &bus, DeviceScope::Focused),
        "the primary focused device",
    );
    assert!((primary.cutoff.get() - 0.1).abs() < 1e-4);

    for (device, value) in rack.devices().iter().zip([0.11f32, 0.22, 0.33]) {
        device.state.slots[0].set_knob(0, value);
    }
    let effects = performance::resolve_effects(rack.performance(), &bus, EffectFocus::TrackFx0);
    assert_eq!(effects.len(), 2);
    let knobs: Vec<f32> = effects
        .iter()
        .map(|effect| match effect {
            performance::ResolvedEffect::Slot(slot) => slot.knob(0),
            performance::ResolvedEffect::TrackEq(_) | performance::ResolvedEffect::GlobalEq(_) => {
                panic!("a focused track slot resolves to slots")
            }
        })
        .collect();
    assert!((knobs[0] - 0.11).abs() < 1e-4);
    assert!((knobs[1] - 0.33).abs() < 1e-4);

    bus.global.slots[0].set_knob(0, 0.77);
    let global = performance::resolve_effects(rack.performance(), &bus, EffectFocus::GlobalFx0);
    assert_eq!(
        global.len(),
        1,
        "a global focus stays on the rack's one slot"
    );
    match &global[0] {
        performance::ResolvedEffect::Slot(slot) => {
            assert!((slot.knob(0) - 0.77).abs() < 1e-4);
        }
        performance::ResolvedEffect::TrackEq(_) | performance::ResolvedEffect::GlobalEq(_) => {
            panic!("a global slot resolves to a slot")
        }
    }
}

#[test]
fn the_primary_automation_device_is_the_first_lock_or_the_selected_device() {
    let state = PerformanceState::new();
    state.set_focus_device(2);
    assert_eq!(
        state.automation_device(),
        2,
        "an empty chain resolves to the selected device"
    );
    state.set_automation_locks(vec![5, 7]);
    assert_eq!(
        state.automation_device(),
        5,
        "a chain resolves to its first member"
    );
    state.set_focus_device(9);
    assert_eq!(state.automation_device(), 5);
    state.set_automation_locks(vec![]);
    assert_eq!(state.automation_device(), 9);
}

#[test]
fn a_learned_keyboard_lock_binding_toggles_the_lock_for_its_device() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    cc_map(
        &rack,
        vec![(
            60,
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Device(second),
            },
        )],
    );

    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert_eq!(
        *rack.performance().keyboard_locks(),
        vec![second],
        "the learned binding locks the keyboard to its own device"
    );
    let _ = apply_cc(&rack, "any", 0, 60, 0);
    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert_eq!(
        *rack.performance().keyboard_locks(),
        Vec::<usize>::new(),
        "a second press on the same device's binding clears the lock"
    );
    let _ = apply_cc(&rack, "any", 0, 60, 0);

    // A press on a member of a multi chain isolates that device, and a second press clears it.
    rack.performance().set_keyboard_locks(vec![first, second]);
    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert_eq!(
        *rack.performance().keyboard_locks(),
        vec![second],
        "a normal lock press isolates its device out of a chain"
    );
    let _ = apply_cc(&rack, "any", 0, 60, 0);
    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert_eq!(
        *rack.performance().keyboard_locks(),
        Vec::<usize>::new(),
        "and a second press clears the isolated lock"
    );
    let _ = apply_cc(&rack, "any", 0, 60, 0);

    // A focused binding whose selected device is not in the rack sets no lock.
    rack.performance().set_focus_device(9);
    cc_map(
        &rack,
        vec![(
            61,
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Focused,
            },
        )],
    );
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert_eq!(*rack.performance().keyboard_locks(), Vec::<usize>::new());
}

#[test]
fn a_focused_lock_target_toggles_the_selected_device_even_with_automation_locked() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    rack.performance().set_automation_locks(vec![second]);
    rack.performance().set_keyboard_locks(vec![second]);
    cc_map(
        &rack,
        vec![
            (
                61,
                PerformanceTarget::AutomationLock {
                    device: DeviceScope::Focused,
                },
            ),
            (
                62,
                PerformanceTarget::KeyboardLock {
                    device: DeviceScope::Focused,
                },
            ),
        ],
    );

    // The automation lock sits on device 2 while device 1 is selected: the focused binding targets device 1, so the
    // first press moves the lock there instead of seeing its own lock on 2 and clearing it.
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert_eq!(*rack.performance().automation_locks(), vec![first]);
    assert_eq!(
        *rack.performance().keyboard_locks(),
        vec![second],
        "the keyboard lock is untouched"
    );
    let _ = apply_cc(&rack, "any", 0, 61, 0);
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert_eq!(
        *rack.performance().automation_locks(),
        Vec::<usize>::new(),
        "a second press clears the lock on the selected device"
    );
    let _ = apply_cc(&rack, "any", 0, 61, 0);

    // A press on a member of an existing multi chain isolates it, and a second press clears it.
    rack.performance().set_automation_locks(vec![first, second]);
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert_eq!(
        *rack.performance().automation_locks(),
        vec![first],
        "a normal lock press isolates the selected device out of an automation chain"
    );
    let _ = apply_cc(&rack, "any", 0, 61, 0);
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert_eq!(
        *rack.performance().automation_locks(),
        Vec::<usize>::new(),
        "and a second press clears the isolated automation lock"
    );
    let _ = apply_cc(&rack, "any", 0, 61, 0);

    // The keyboard-lock target resolves the selected device too, with automation still locked on device 2.
    rack.performance().set_automation_locks(vec![second]);
    assert!(apply_cc(&rack, "any", 0, 62, 127));
    assert_eq!(*rack.performance().keyboard_locks(), vec![first]);
    assert_eq!(
        *rack.performance().automation_locks(),
        vec![second],
        "the automation lock is not cleared by the keyboard-lock toggle"
    );
}

#[test]
fn lock_targets_are_learnable_mixer_toggles() {
    for (target, label) in [
        (
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Focused,
            },
            "KEY LOCK",
        ),
        (
            PerformanceTarget::KeyboardLock {
                device: DeviceScope::Device(2),
            },
            "DEV 2 KEY LOCK",
        ),
        (
            PerformanceTarget::AutomationLock {
                device: DeviceScope::Focused,
            },
            "AUTO LOCK",
        ),
        (
            PerformanceTarget::AutomationLock {
                device: DeviceScope::Device(2),
            },
            "DEV 2 AUTO LOCK",
        ),
    ] {
        assert_eq!(target.label(), label);
        assert!(matches!(target.section(), MappingSection::Mixer));
        assert!(matches!(target.kind(), TargetKind::Toggle));
        assert!(!target.takes_pickup());
        assert!(target.device_scope(EffectFocus::TrackFx0).is_some());
    }
}

#[test]
fn mapping_hints_resolve_focused_bindings_to_the_locked_device() {
    let state = PerformanceState::new();
    state.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 23,
            },
            target: PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: acid_app::knobs::Knob::Cutoff,
            },
            source: None,
        }],
    });
    state.set_focus_device(1);
    state.set_automation_locks(vec![2]);
    let on_locked = PerformanceTarget::Knob {
        device: DeviceScope::Device(2),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    let on_selected = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    assert!(state.is_mapped(on_locked));
    assert_eq!(
        state.mapped_detail(on_locked).as_deref(),
        Some("Mapped: CUSTOM / ANY (CC 23 ANY)")
    );
    assert!(!state.is_mapped(on_selected));
    assert_eq!(state.mapped_detail(on_selected), None);
}

#[test]
fn mapping_hints_resolve_focused_lock_bindings_to_the_selected_device() {
    let state = PerformanceState::new();
    state.install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 23,
                },
                target: PerformanceTarget::KeyboardLock {
                    device: DeviceScope::Focused,
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 24,
                },
                target: PerformanceTarget::AutomationLock {
                    device: DeviceScope::Focused,
                },
                source: None,
            },
        ],
    });
    state.set_focus_device(1);
    state.set_automation_locks(vec![2]);
    let on_selected = PerformanceTarget::KeyboardLock {
        device: DeviceScope::Device(1),
    };
    let on_locked = PerformanceTarget::KeyboardLock {
        device: DeviceScope::Device(2),
    };
    assert!(state.is_mapped(on_selected));
    assert_eq!(
        state.mapped_detail(on_selected).as_deref(),
        Some("Mapped: CUSTOM / ANY (CC 23 ANY)")
    );
    assert!(!state.is_mapped(on_locked));
    assert_eq!(state.mapped_detail(on_locked), None);

    let auto_on_selected = PerformanceTarget::AutomationLock {
        device: DeviceScope::Device(1),
    };
    let auto_on_locked = PerformanceTarget::AutomationLock {
        device: DeviceScope::Device(2),
    };
    assert!(state.is_mapped(auto_on_selected));
    assert!(!state.is_mapped(auto_on_locked));
}

#[test]
fn a_non_matching_port_falls_back_to_the_device_filters() {
    let rack = two_device_rack();
    let mut rack = rack;
    install_template(&mut rack, "E-MU Xboard25");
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
    install_template(&mut rack, "Akai MPK mini");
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
            kit: None,
            mix: Default::default(),
            sampler: Default::default(),
            muted: false,
            fm: Default::default(),
            junior: Default::default(),
            texzy: Default::default(),
            ceazy: Default::default(),
            corgy: Default::default(),
            replayer: Default::default(),
            chopper: Default::default(),
            repeat_random: Default::default(),
            random: Default::default(),
            clip_automation: Vec::new(),
            amp_env: None,
        }],
        ..Default::default()
    };
    let mut bindings = Vec::new();
    for index in 0..260u16 {
        bindings.push(SavedBinding {
            input: SavedInput::Cc {
                channel: Some((index / 128) as u8),
                cc: (index % 128) as u8,
            },
            target: SavedTarget::PatternSlot {
                device: persist::SavedDeviceScope::Focused,
                slot: 0,
            },
            source: None,
        });
    }
    // An exact duplicate binding drops; a distinct input sharing a target survives (the APC40 grid and its
    // track-select or clip-stop row do exactly this).
    bindings.push(SavedBinding {
        input: SavedInput::Cc {
            channel: Some(0),
            cc: 0,
        },
        target: SavedTarget::PatternSlot {
            device: persist::SavedDeviceScope::Focused,
            slot: 0,
        },
        source: None,
    });
    bindings.push(SavedBinding {
        input: SavedInput::Cc {
            channel: Some(99),
            cc: 200,
        },
        target: SavedTarget::Volume {
            device: persist::SavedDeviceScope::Device(99),
        },
        source: None,
    });
    state.performance = SavedPerformance {
        template: None,
        port_match: None,
        note_focus: false,
        bindings,
        extra_layers: Vec::new(),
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
            source: None,
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 80,
            },
            target: SavedTarget::EffectKnob {
                scope: persist::SavedEffectScope::Focused,
                index: 0,
            },
            source: None,
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 81,
            },
            target: SavedTarget::EffectKnob {
                scope: persist::SavedEffectScope::Focused,
                index: 0,
            },
            source: None,
        },
        SavedBinding {
            input: SavedInput::Cc {
                channel: None,
                cc: 80,
            },
            target: SavedTarget::EffectKnob {
                scope: persist::SavedEffectScope::Focused,
                index: 0,
            },
            source: None,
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
            .filter(|binding| matches!(
                binding.target,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 0
                }
            ))
            .count(),
        2,
        "distinct inputs sharing a target survive"
    );
}

#[test]
fn saved_amp_env_control_bytes_are_pinned() {
    use acid_app::amp_env::AmpEnvControl;
    use acid_app::midi::performance::{PerformanceMap, PerformanceTarget};
    use acid_app::persist::SavedTarget;
    for (control, byte) in [
        (AmpEnvControl::Attack, 0u8),
        (AmpEnvControl::Decay, 1),
        (AmpEnvControl::Sustain, 2),
        (AmpEnvControl::Release, 3),
    ] {
        let saved = persist::saved_performance_from_map(&PerformanceMap {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 0,
                },
                target: PerformanceTarget::AmpEnv {
                    device: DeviceScope::Focused,
                    control,
                },
                source: None,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::AmpEnv {
                device: persist::SavedDeviceScope::Focused,
                control: byte,
            },
            "saved amp-envelope control bytes must not move when ALL is reordered: {control:?}"
        );
    }
}

#[test]
fn saved_lfo_control_bytes_are_pinned_and_on_is_a_toggle() {
    use acid_app::midi::performance::TargetKind;
    use acid_app::persist::{SavedDeviceScope, SavedTarget};

    for (control, byte) in [
        (LfoControl::Shape, 0u8),
        (LfoControl::Dest, 1),
        (LfoControl::Rate, 2),
        (LfoControl::Depth, 3),
        (LfoControl::Retrig, 4),
        (LfoControl::On, 5),
    ] {
        let target = PerformanceTarget::Lfo {
            device: DeviceScope::Focused,
            lfo: 0,
            control,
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
                source: None,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::Lfo {
                device: SavedDeviceScope::Focused,
                lfo: 0,
                control: byte,
            },
            "saved LFO control bytes must not move when controls are added: {control:?}"
        );
        let json = must(serde_json::to_vec(&saved), "serialize LFO map");
        let loaded: SavedPerformance = must(serde_json::from_slice(&json), "read LFO map");
        assert_eq!(
            persist::performance_from_saved(&loaded).bindings[0].target,
            target,
            "the LFO target round-trips through the save file"
        );
    }
    let on = PerformanceTarget::Lfo {
        device: DeviceScope::Focused,
        lfo: 0,
        control: LfoControl::On,
    };
    assert_eq!(on.kind(), TargetKind::Toggle);
    assert_eq!(on.label(), "LFO 1 ON");
    assert!(on.label().is_ascii());
    assert!(!on.takes_pickup());
    for template in acid_app::midi::templates::templates() {
        for binding in template.bindings {
            let target = match binding.target {
                acid_app::midi::templates::TemplateTarget::Direct(target)
                | acid_app::midi::templates::TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(target, PerformanceTarget::Lfo { .. }),
                "shipped template {:?} must not bind an LFO control",
                template.name
            );
        }
    }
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
                source: None,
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
                source: None,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::FocusEffect(index as u8)
        );
    }
}

#[test]
fn a_map_round_trips_every_target_through_json() {
    use acid_app::persist::saved_performance_from_map;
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
        PerformanceTarget::Solo {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::EffectKnob {
            scope: EffectScope::Focused,
            index: 2,
        },
        PerformanceTarget::EffectSwitch {
            scope: EffectScope::Focused,
            index: 1,
        },
        PerformanceTarget::EffectOn {
            scope: EffectScope::Focused,
        },
        PerformanceTarget::Tempo,
        PerformanceTarget::MasterVolume,
        PerformanceTarget::FocusDevice(3),
        PerformanceTarget::FocusNext,
        PerformanceTarget::FocusPrev,
        PerformanceTarget::FocusEffect(acid_app::midi::performance::EffectFocus::GlobalEq),
        PerformanceTarget::EffectNext,
        PerformanceTarget::EffectPrev,
        PerformanceTarget::PatternNext {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::PatternPrev {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::PatternSlot {
            device: DeviceScope::Focused,
            slot: 7,
        },
        PerformanceTarget::Play,
        PerformanceTarget::Pause,
        PerformanceTarget::Stop,
        PerformanceTarget::Panic,
        PerformanceTarget::Record,
        PerformanceTarget::ArmNote {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::ArmAuto {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::BarBack,
        PerformanceTarget::BarForward,
        PerformanceTarget::Reverse {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::TransposeUp {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::TransposeDown {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::StepMode,
        PerformanceTarget::RollFace,
        PerformanceTarget::MixFace,
        PerformanceTarget::NoteFocus,
        PerformanceTarget::DrumDial {
            device: DeviceScope::Device(2),
            dial: acid_app::drum_dial::Dial::Cutoff,
        },
        PerformanceTarget::DrumFilter {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::DrumHit {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::DrumVoice {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::DrumVoiceMute {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::Zone {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Algo {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::AmpEnv {
            device: DeviceScope::Device(2),
            control: acid_app::amp_env::AmpEnvControl::Release,
        },
        PerformanceTarget::Lfo {
            device: DeviceScope::Focused,
            lfo: 1,
            control: acid_app::lfo_control::LfoControl::Shape,
        },
        PerformanceTarget::Lfo {
            device: DeviceScope::Device(2),
            lfo: 0,
            control: acid_app::lfo_control::LfoControl::Dest,
        },
        PerformanceTarget::RePlayer {
            device: DeviceScope::Device(2),
            control: acid_app::replayer_control::RePlayerControl::Start,
        },
        PerformanceTarget::RePlayer {
            device: DeviceScope::Focused,
            control: acid_app::replayer_control::RePlayerControl::Repitch,
        },
        PerformanceTarget::RePlayer {
            device: DeviceScope::Device(2),
            control: acid_app::replayer_control::RePlayerControl::Restart,
        },
        PerformanceTarget::EffectKnob {
            scope: EffectScope::TrackFx {
                device: DeviceScope::Device(2),
                slot: 1,
            },
            index: 1,
        },
        PerformanceTarget::EffectSwitch {
            scope: EffectScope::GlobalFx { slot: 1 },
            index: 0,
        },
        PerformanceTarget::EffectOn {
            scope: EffectScope::TrackEq {
                device: DeviceScope::Device(2),
            },
        },
        PerformanceTarget::EffectOn {
            scope: EffectScope::GlobalEq,
        },
        PerformanceTarget::TempoDown,
        PerformanceTarget::TempoUp,
        PerformanceTarget::OctaveUp {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::OctaveDown {
            device: DeviceScope::Device(2),
        },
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
                source: None,
            })
            .collect(),
    };
    let json = must(
        serde_json::to_vec(&saved_performance_from_map(&map)),
        "serialize performance map",
    );
    let loaded: SavedPerformance = must(serde_json::from_slice(&json), "read saved performance");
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
fn sanitize_clamps_new_scopes_and_drops_missing_explicit_devices() {
    let mut state = SavedState {
        devices: vec![persist::SavedDevice {
            number: 1,
            name: "ONE".to_string(),
            kind: "ACID".to_string(),
            scheme: "BLACK".to_string(),
            inputs: persist::SavedInputs::everything(),
            bank: acid_core::bank::PatternBank::factory(),
            knobs: persist::Knobs::default(),
            swing: 0.0,
            kit: None,
            mix: Default::default(),
            sampler: Default::default(),
            muted: false,
            fm: Default::default(),
            junior: Default::default(),
            texzy: Default::default(),
            ceazy: Default::default(),
            corgy: Default::default(),
            replayer: Default::default(),
            chopper: Default::default(),
            repeat_random: Default::default(),
            random: Default::default(),
            clip_automation: Vec::new(),
            amp_env: None,
        }],
        ..Default::default()
    };
    let bind = |cc, target| SavedBinding {
        input: SavedInput::Cc { channel: None, cc },
        target,
        source: None,
    };
    state.performance.bindings = vec![
        bind(
            1,
            SavedTarget::EffectKnob {
                scope: persist::SavedEffectScope::TrackFx {
                    device: persist::SavedDeviceScope::Device(1),
                    slot: 99,
                },
                index: 99,
            },
        ),
        bind(
            2,
            SavedTarget::EffectKnob {
                scope: persist::SavedEffectScope::TrackFx {
                    device: persist::SavedDeviceScope::Device(99),
                    slot: 0,
                },
                index: 0,
            },
        ),
        bind(
            3,
            SavedTarget::Lfo {
                device: persist::SavedDeviceScope::Device(1),
                lfo: 99,
                control: 99,
            },
        ),
        bind(
            4,
            SavedTarget::DrumDial {
                device: persist::SavedDeviceScope::Focused,
                dial: 99,
            },
        ),
        bind(
            5,
            SavedTarget::PatternSlot {
                device: persist::SavedDeviceScope::Focused,
                slot: 999,
            },
        ),
        bind(
            6,
            SavedTarget::DrumFilter {
                device: persist::SavedDeviceScope::Device(99),
            },
        ),
    ];
    persist::sanitize(&mut state);
    let map = persist::performance_from_saved(&state.performance);
    assert_eq!(
        map.bindings.len(),
        4,
        "targets naming a missing device drop"
    );
    let Some(knob) = map.bindings.iter().find(|binding| {
        binding.input
            == MidiInput::Cc {
                channel: None,
                cc: 1,
            }
    }) else {
        panic!("the effect knob binding is missing");
    };
    assert_eq!(
        knob.target,
        PerformanceTarget::EffectKnob {
            scope: EffectScope::TrackFx {
                device: DeviceScope::Device(1),
                slot: 1,
            },
            index: 8,
        }
    );
    let Some(lfo) = map.bindings.iter().find(|binding| {
        binding.input
            == MidiInput::Cc {
                channel: None,
                cc: 3,
            }
    }) else {
        panic!("the LFO binding is missing");
    };
    assert_eq!(
        lfo.target,
        PerformanceTarget::Lfo {
            device: DeviceScope::Device(1),
            lfo: 1,
            control: acid_app::lfo_control::LfoControl::On,
        }
    );
    let Some(dial) = map.bindings.iter().find(|binding| {
        binding.input
            == MidiInput::Cc {
                channel: None,
                cc: 4,
            }
    }) else {
        panic!("the drum dial binding is missing");
    };
    assert_eq!(
        dial.target,
        PerformanceTarget::DrumDial {
            device: DeviceScope::Focused,
            dial: acid_app::drum_dial::Dial::Tune,
        }
    );
    let Some(slot) = map.bindings.iter().find(|binding| {
        binding.input
            == MidiInput::Cc {
                channel: None,
                cc: 5,
            }
    }) else {
        panic!("the pattern slot binding is missing");
    };
    assert_eq!(
        slot.target,
        PerformanceTarget::PatternSlot {
            device: DeviceScope::Focused,
            slot: 999 % acid_core::bank::PATTERNS_PER_BANK,
        }
    );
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
                target: PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 1,
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 2,
                },
                target: PerformanceTarget::EffectKnob {
                    scope: EffectScope::Focused,
                    index: 99,
                },
                source: None,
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

fn filtered_rack(filters: [InputFilter; 2]) -> Rack {
    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::Acid), "add acid device");
    for (index, filter) in filters.into_iter().enumerate() {
        rack.set_inputs(index, filter);
    }
    rack
}

fn cc_map(rack: &Rack, entries: Vec<(u8, PerformanceTarget)>) {
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: entries
            .into_iter()
            .map(|(cc, target)| Binding {
                input: MidiInput::Cc { channel: None, cc },
                target,
                source: None,
            })
            .collect(),
    });
}

fn apply_cc(rack: &Rack, port: &str, channel: u8, cc: u8, value: u8) -> bool {
    let bus = rack.hold();
    performance::apply(
        rack.performance(),
        &bus,
        port,
        MidiEvent::ControlChange { channel, cc, value },
    )
}

#[test]
fn a_solo_toggle_hears_one_machine_and_toggles_back() {
    let rack = two_device_rack();
    let first = std::sync::Arc::clone(&rack.devices()[0].state);
    let second = std::sync::Arc::clone(&rack.devices()[1].state);
    let second_number = rack.devices()[1].number;
    cc_map(
        &rack,
        vec![(
            50,
            PerformanceTarget::Solo {
                device: DeviceScope::Device(second_number),
            },
        )],
    );

    assert!(apply_cc(&rack, "any", 0, 50, 127));
    assert_eq!(rack.soloed(), vec![second_number]);
    assert!(second.solo_active());
    assert!(second.is_soloed());
    assert!(!first.is_soloed());
    assert!(first.is_silenced(), "the other machine is gated by SOLO");
    assert!(!second.is_silenced());

    // Releasing the button does not toggle; the next press clears SOLO.
    assert!(apply_cc(&rack, "any", 0, 50, 0));
    assert_eq!(rack.soloed(), vec![second_number]);
    assert!(apply_cc(&rack, "any", 0, 50, 127));
    assert!(rack.soloed().is_empty());
    assert!(!second.solo_active());
    assert!(!second.is_soloed());
    assert!(!first.is_silenced());
    assert!(!second.is_silenced());
}

#[test]
fn a_focused_solo_toggle_uses_the_selected_machine() {
    let rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    cc_map(
        &rack,
        vec![(
            51,
            PerformanceTarget::Solo {
                device: DeviceScope::Focused,
            },
        )],
    );

    rack.performance().set_focus_device(second);
    assert!(apply_cc(&rack, "any", 0, 51, 127));
    assert_eq!(rack.soloed(), vec![second]);
    assert!(rack.devices()[1].state.is_soloed());
    assert!(apply_cc(&rack, "any", 0, 51, 0));

    rack.performance().set_focus_device(first);
    assert!(apply_cc(&rack, "any", 0, 51, 127));
    assert_eq!(
        rack.soloed(),
        vec![first],
        "the button follows the selected machine"
    );
    assert!(rack.devices()[0].state.is_soloed());
    assert!(apply_cc(&rack, "any", 0, 51, 0));
    assert!(apply_cc(&rack, "any", 0, 51, 127));
    assert!(rack.soloed().is_empty());
}

#[test]
fn midi_solo_and_mute_follow_their_normal_click_rules() {
    let mut rack = two_device_rack();
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.click_solo(0, false);
    rack.click_solo(1, true);
    assert_eq!(rack.soloed(), vec![first, second]);
    rack.click_mute(0, false);
    rack.click_mute(1, false);
    assert!(rack.devices()[0].state.is_muted());
    assert!(rack.devices()[1].state.is_muted());
    cc_map(
        &rack,
        vec![
            (
                60,
                PerformanceTarget::Solo {
                    device: DeviceScope::Device(first),
                },
            ),
            (
                61,
                PerformanceTarget::Mute {
                    device: DeviceScope::Device(first),
                },
            ),
        ],
    );

    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert_eq!(
        rack.soloed(),
        vec![first],
        "a MIDI SOLO press is a normal click: it isolates the pressed device"
    );
    assert!(apply_cc(&rack, "any", 0, 60, 0));
    assert!(apply_cc(&rack, "any", 0, 60, 127));
    assert!(rack.soloed().is_empty(), "a second press clears it");

    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert!(
        !rack.devices()[0].state.is_muted(),
        "a MIDI MUTE press toggles the pressed device's mute off"
    );
    assert!(
        rack.devices()[1].state.is_muted(),
        "a MIDI MUTE press leaves the other muted device muted"
    );
    assert!(apply_cc(&rack, "any", 0, 61, 0));
    assert!(apply_cc(&rack, "any", 0, 61, 127));
    assert!(
        rack.devices()[0].state.is_muted() && rack.devices()[1].state.is_muted(),
        "a second press mutes the pressed device again without changing the other"
    );
}
#[test]
fn explicit_targets_gate_unselected_machines_and_the_selected_machine_always_accepts_them() {
    let channel_two = InputFilter {
        ports: Ports::Named(vec!["ctrl".into()]),
        channel: Channel::One(2),
        role: Role::PlayAndControl,
    };
    let mut rack = filtered_rack([channel_two, InputFilter::silent()]);
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    // Focus the second machine: an explicit target on the first must still act, unselected.
    rack.performance().set_focus_device(second);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::Volume {
                    device: DeviceScope::Device(first),
                },
            ),
            (
                2,
                PerformanceTarget::Volume {
                    device: DeviceScope::Device(second),
                },
            ),
        ],
    );
    let sweep = |rack: &Rack, port: &str, channel: u8, cc: u8| {
        let _ = apply_cc(rack, port, channel, cc, 0);
        let _ = apply_cc(rack, port, channel, cc, 127);
    };
    sweep(&rack, "ctrl", 2, 1);
    assert!((rack.devices()[0].state.volume.get() - 1.0).abs() < 1e-3);
    // Wrong channel for the unselected explicit device: blocked.
    rack.devices()[0].state.volume.set(0.2);
    sweep(&rack, "ctrl", 3, 1);
    assert!((rack.devices()[0].state.volume.get() - 0.2).abs() < 1e-3);
    // Wrong port: blocked.
    sweep(&rack, "other", 2, 1);
    assert!((rack.devices()[0].state.volume.get() - 0.2).abs() < 1e-3);
    // The selected machine accepts its explicit mapping despite its empty ports and wrong channel.
    rack.devices()[1].state.volume.set(0.2);
    sweep(&rack, "other", 9, 2);
    assert!((rack.devices()[1].state.volume.get() - 1.0).abs() < 1e-3);

    // Once second is no longer selected, its explicit mapping obeys its filter again.
    rack.performance().set_focus_device(first);
    rack.devices()[1].state.volume.set(0.2);
    sweep(&rack, "ctrl", 2, 2);
    assert!((rack.devices()[1].state.volume.get() - 0.2).abs() < 1e-3);

    // CHANNEL ALL and ROLE ControlOnly: any channel still reaches an unselected controller binding.
    rack.set_inputs(
        1,
        InputFilter {
            ports: Ports::Named(vec!["ctrl".into()]),
            channel: Channel::All,
            role: Role::ControlOnly,
        },
    );
    sweep(&rack, "ctrl", 9, 2);
    assert!((rack.devices()[1].state.volume.get() - 1.0).abs() < 1e-3);
}

#[test]
fn focused_targets_ignore_the_selected_machines_filters_and_rack_targets_ignore_them() {
    let rack = filtered_rack([
        InputFilter {
            ports: Ports::Named(vec!["ctrl".into()]),
            channel: Channel::One(2),
            role: Role::PlayAndControl,
        },
        InputFilter::silent(),
    ]);
    let first = rack.devices()[0].number;
    rack.performance().set_focus_device(first);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: acid_app::knobs::Knob::Cutoff,
                },
            ),
            (2, PerformanceTarget::Tempo),
        ],
    );
    let sweep = |rack: &Rack, port: &str, channel: u8, cc: u8| {
        let _ = apply_cc(rack, port, channel, cc, 0);
        let _ = apply_cc(rack, port, channel, cc, 127);
    };
    sweep(&rack, "other", 9, 1);
    assert!(
        (rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3,
        "a focused target ignores the selected machine's ports and channel"
    );
    // Rack/global target ignores machine ports and channel completely.
    let before = rack.tempo_bpm();
    sweep(&rack, "other", 9, 2);
    assert!(rack.tempo_bpm() > before, "tempo is a rack/global target");
}

#[test]
fn mapping_targets_are_grouped_into_the_four_browser_sections() {
    let device = [
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        },
        PerformanceTarget::DrumDial {
            device: DeviceScope::Focused,
            dial: acid_app::drum_dial::Dial::Cutoff,
        },
        PerformanceTarget::Zone {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Algo {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Lfo {
            device: DeviceScope::Focused,
            lfo: 0,
            control: LfoControl::Rate,
        },
    ];
    for target in device {
        assert!(matches!(target.section(), MappingSection::Device));
    }
    let pattern = [
        PerformanceTarget::Swing {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Pattern {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::PatternSlot {
            device: DeviceScope::Focused,
            slot: 0,
        },
        PerformanceTarget::Reverse {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::TransposeUp {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::OctaveDown {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::StepMode,
    ];
    for target in pattern {
        assert!(matches!(target.section(), MappingSection::Pattern));
    }
    let mixer = [
        PerformanceTarget::Volume {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Pan {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Send {
            device: DeviceScope::Focused,
            slot: 0,
        },
        PerformanceTarget::SendPre {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Mute {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::Solo {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::KeyboardLock {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::AutomationLock {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::MasterVolume,
        PerformanceTarget::EffectKnob {
            scope: EffectScope::Focused,
            index: 0,
        },
        PerformanceTarget::EffectOn {
            scope: EffectScope::Focused,
        },
    ];
    for target in mixer {
        assert!(matches!(target.section(), MappingSection::Mixer));
    }
    let transport = [
        PerformanceTarget::Tempo,
        PerformanceTarget::TempoUp,
        PerformanceTarget::FocusDevice(0),
        PerformanceTarget::EffectNext,
        PerformanceTarget::Play,
        PerformanceTarget::Panic,
        PerformanceTarget::RollFace,
        PerformanceTarget::MixFace,
        PerformanceTarget::NoteFocus,
    ];
    for target in transport {
        assert!(matches!(target.section(), MappingSection::Transport));
    }
    assert_eq!(MappingSection::Device.label(), "DEVICE MAPPINGS");
    assert_eq!(MappingSection::Pattern.label(), "PATTERN MAPPINGS");
    assert_eq!(MappingSection::Mixer.label(), "MIXER MAPPINGS");
    assert_eq!(MappingSection::Transport.label(), "TRANSPORT MAPPINGS");
    assert_eq!(MappingSection::ALL.len(), 4);
}

#[test]
fn a_template_source_survives_a_remap_and_a_binding_falls_back_to_its_layer() {
    let mut map = PerformanceMap {
        template: Some("E-MU Xboard25".to_string()),
        port_match: Some("Xboard25".to_string()),
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 23,
                },
                target: PerformanceTarget::Tempo,
                source: Some("E-MU Xboard25".to_string()),
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 24,
                },
                target: PerformanceTarget::Play,
                source: None,
            },
        ],
    };
    // Clearing the template by retargeting preserves the controller name on every row.
    map.retarget(
        MidiInput::Cc {
            channel: None,
            cc: 23,
        },
        PerformanceTarget::Pause,
    );
    assert_eq!(map.template, None);
    assert_eq!(map.port_match.as_deref(), Some("Xboard25"));
    assert_eq!(
        map.bindings[0].source_label(&map),
        "E-MU Xboard25",
        "the moved row keeps its controller"
    );
    assert_eq!(
        map.bindings[1].source_label(&map),
        "E-MU Xboard25",
        "the other template row materialised its source too"
    );
    // An old file with no stored source and no layer label still shows a stable placeholder.
    let bare = PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 1,
            },
            target: PerformanceTarget::Tempo,
            source: None,
        }],
    };
    assert_eq!(bare.bindings[0].source_label(&bare), "CUSTOM / ANY");
    // Removing a row also keeps the source on the remaining rows.
    let mut removed = map.clone();
    removed.remove_at(0);
    assert_eq!(removed.bindings.len(), 1);
    assert_eq!(removed.bindings[0].source_label(&removed), "E-MU Xboard25");
}

#[test]
fn learn_capture_follows_machine_filters_and_records_port_match() {
    let mut rack = filtered_rack([
        InputFilter {
            ports: Ports::Named(vec!["ctrl".into()]),
            channel: Channel::One(2),
            role: Role::PlayAndControl,
        },
        InputFilter::everything(),
    ]);
    let first = rack.devices()[0].number;
    rack.performance()
        .set_focus_device(rack.devices()[1].number);
    rack.performance().install(PerformanceMap {
        template: Some("T".to_string()),
        port_match: Some("Xboard".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    });
    let target = PerformanceTarget::Knob {
        device: DeviceScope::Device(first),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    rack.performance().learn_start(target);
    // Wrong port, wrong channel, or a note for a dial are not captured.
    assert!(!apply_cc(&rack, "other", 2, 22, 100));
    assert_eq!(rack.performance().heard(), None);
    assert!(!apply_cc(&rack, "ctrl", 3, 22, 100));
    assert_eq!(rack.performance().heard(), None);
    let bus = rack.hold();
    assert!(!performance::apply(
        rack.performance(),
        &bus,
        "ctrl",
        MidiEvent::NoteOn {
            channel: 2,
            note: 36,
            velocity: 100
        }
    ));
    assert_eq!(rack.performance().heard(), None);
    // Right port and channel: captured, with port_matched=false because the map's old port_match was Xboard.
    assert!(apply_cc(&rack, "ctrl", 2, 22, 100));
    let heard = must_some(rack.performance().heard_capture(), "captured");
    assert_eq!(
        heard.input,
        MidiInput::Cc {
            channel: Some(2),
            cc: 22
        }
    );
    assert!(!heard.port_matched);
    assert_eq!(heard.source.as_deref(), Some("ctrl"));
    rack.performance().cancel_learn();
    rack.performance()
        .bind_capture(heard.input, target, heard.port_matched);
    let map = rack.performance().map();
    assert_eq!(map.template, None);
    assert_eq!(
        map.port_match, None,
        "a non-matching-port learn clears the old port_match"
    );

    // A learn from the matching port keeps port_match.
    rack.performance().install(PerformanceMap {
        template: Some("Korg nanoKONTROL2".to_string()),
        port_match: Some("nanoKONTROL2".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    });
    rack.set_inputs(0, InputFilter::everything());
    let target2 = PerformanceTarget::Knob {
        device: DeviceScope::Device(first),
        knob: acid_app::knobs::Knob::Resonance,
    };
    rack.performance().learn_start(target2);
    assert!(apply_cc(&rack, "nanoKONTROL2", 0, 23, 100));
    let heard = must_some(rack.performance().heard_capture(), "captured");
    assert!(heard.port_matched);
    assert_eq!(heard.source.as_deref(), Some("nanoKONTROL2"));
    rack.performance().cancel_learn();
    rack.performance()
        .bind_capture(heard.input, target2, heard.port_matched);
    let map = rack.performance().map();
    assert_eq!(map.template, None);
    assert_eq!(map.port_match.as_deref(), Some("nanoKONTROL2"));
}

#[test]
fn mapped_details_resolve_focused_scopes_and_list_every_controller() {
    let state = PerformanceState::new();
    state.install_layers(vec![
        PerformanceMap {
            template: Some("E-MU Xboard25".to_string()),
            port_match: Some("Xboard25".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 23,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: acid_app::knobs::Knob::Cutoff,
                },
                source: None,
            }],
        },
        PerformanceMap {
            template: Some("Akai APC40 Mk1".to_string()),
            port_match: Some("APC40".to_string()),
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: Some(0),
                    cc: 7,
                },
                target: PerformanceTarget::Knob {
                    device: DeviceScope::Device(1),
                    knob: acid_app::knobs::Knob::Cutoff,
                },
                source: None,
            }],
        },
    ]);
    let cutoff = PerformanceTarget::Knob {
        device: DeviceScope::Device(1),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    assert!(state.is_mapped(cutoff));
    assert_eq!(
        state.mapped_detail(cutoff).as_deref(),
        Some("Mapped: E-MU Xboard25 (CC 23 ANY); Akai APC40 Mk1 (CC 7 CH 1)")
    );
    // A different device is not mapped by the focused binding nor by the explicit device-1 one.
    let device_two = PerformanceTarget::Knob {
        device: DeviceScope::Device(2),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    assert!(!state.is_mapped(device_two));
    assert_eq!(state.mapped_detail(device_two), None);
    // Making device 2 focused makes the Focused binding match it, but not the explicit device-1 one.
    state.set_focus_device(2);
    assert_eq!(
        state.mapped_detail(device_two).as_deref(),
        Some("Mapped: E-MU Xboard25 (CC 23 ANY)")
    );

    // A focused effect binding resolves through the live effect focus to the explicit band target.
    state.install_layers(vec![PerformanceMap {
        template: Some("Mix".to_string()),
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 9,
            },
            target: PerformanceTarget::EffectKnob {
                scope: EffectScope::Focused,
                index: 1,
            },
            source: Some("Mix".to_string()),
        }],
    }]);
    state.set_focus_device(1);
    state.set_effect_focus(EffectFocus::TrackFx0);
    let track_fx0 = PerformanceTarget::EffectKnob {
        scope: EffectScope::TrackFx {
            device: DeviceScope::Device(1),
            slot: 0,
        },
        index: 1,
    };
    assert_eq!(
        state.mapped_detail(track_fx0).as_deref(),
        Some("Mapped: Mix (CC 9 ANY)")
    );
    let track_fx1 = PerformanceTarget::EffectKnob {
        scope: EffectScope::TrackFx {
            device: DeviceScope::Device(1),
            slot: 1,
        },
        index: 1,
    };
    assert_eq!(state.mapped_detail(track_fx1), None);
}

#[test]
fn the_binding_cap_is_shared_across_layers_and_keeps_the_newest() {
    let mut first = PerformanceMap {
        template: None,
        port_match: Some("A".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    };
    let mut second = PerformanceMap {
        template: None,
        port_match: Some("B".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    };
    for cc in 0..128u8 {
        first.bind(
            MidiInput::Cc {
                channel: Some(0),
                cc,
            },
            PerformanceTarget::Volume {
                device: DeviceScope::Device(usize::from(cc) + 1000),
            },
        );
        second.bind(
            MidiInput::Cc {
                channel: Some(1),
                cc,
            },
            PerformanceTarget::Volume {
                device: DeviceScope::Device(usize::from(cc) + 2000),
            },
        );
    }
    let state = PerformanceState::new();
    state.install_layers(vec![first, second]);
    assert_eq!(state.layers().layers.len(), 2);
    assert_eq!(state.layers().binding_count(), 256);

    let newest = PerformanceTarget::Tempo;
    state.bind_capture_on(
        Some(1),
        MidiInput::Cc {
            channel: Some(2),
            cc: 99,
        },
        newest,
        true,
        None,
    );
    let set = state.layers();
    assert_eq!(
        set.binding_count(),
        256,
        "the total cap still holds across layers"
    );
    assert_eq!(
        must_some(
            must_some(set.layers.last(), "last layer").bindings.last(),
            "newest binding",
        )
        .target,
        newest,
        "the newest binding survives, not the tail truncation of the last layer"
    );
    assert!(
        !set.layers[0].bindings.iter().any(|binding| binding.input
            == MidiInput::Cc {
                channel: Some(0),
                cc: 0
            }),
        "the oldest binding in the earliest layer is evicted to make room"
    );
    assert!(
        set.layers[1]
            .bindings
            .iter()
            .any(|binding| binding.target == newest),
        "the new binding landed on its chosen layer"
    );
}

#[test]
fn the_cross_layer_cap_keeps_a_new_binding_added_to_an_empty_earlier_layer() {
    let empty = PerformanceMap {
        template: None,
        port_match: Some("A".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    };
    let mut full = PerformanceMap {
        template: None,
        port_match: Some("B".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    };
    for cc in 0..=127u8 {
        full.bind(
            MidiInput::Cc {
                channel: Some(1),
                cc,
            },
            PerformanceTarget::Volume {
                device: DeviceScope::Device(usize::from(cc) + 2000),
            },
        );
    }
    for cc in 0..=127u8 {
        full.bind(
            MidiInput::Cc {
                channel: Some(2),
                cc,
            },
            PerformanceTarget::Volume {
                device: DeviceScope::Device(usize::from(cc) + 3000),
            },
        );
    }
    assert_eq!(full.bindings.len(), 256);
    let state = PerformanceState::new();
    state.install_layers(vec![empty, full]);
    let newest = PerformanceTarget::Tempo;
    state.bind_capture_on(
        Some(0),
        MidiInput::Cc {
            channel: Some(3),
            cc: 99,
        },
        newest,
        true,
        None,
    );
    let set = state.layers();
    assert_eq!(set.binding_count(), 256);
    assert_eq!(
        set.layers[0].bindings,
        vec![Binding {
            input: MidiInput::Cc {
                channel: Some(3),
                cc: 99
            },
            target: newest,
            source: Some("A".to_string()),
        }],
        "the binding in the empty earlier layer survives"
    );
    assert_eq!(set.layers[1].bindings.len(), 255);
    assert!(
        !set.layers[1].bindings.iter().any(|binding| binding.input
            == MidiInput::Cc {
                channel: Some(1),
                cc: 0
            }),
        "the oldest binding in the full later layer was evicted"
    );
}

#[test]
fn a_channel_specific_bind_removes_the_overlapping_channel_agnostic_binding() {
    let mut map = PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 7,
                },
                target: PerformanceTarget::Volume {
                    device: DeviceScope::Device(1),
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: Some(1),
                    cc: 7,
                },
                target: PerformanceTarget::Volume {
                    device: DeviceScope::Device(2),
                },
                source: None,
            },
            Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 8,
                },
                target: PerformanceTarget::Tempo,
                source: None,
            },
        ],
    };
    map.bind(
        MidiInput::Cc {
            channel: Some(0),
            cc: 7,
        },
        PerformanceTarget::Pan {
            device: DeviceScope::Device(1),
        },
    );
    assert_eq!(
        map.bindings
            .iter()
            .filter(|binding| matches!(binding.input, MidiInput::Cc { cc: 7, .. }))
            .count(),
        2,
        "the channel-agnostic CC 7 went; the other channel and other CC stay"
    );
    assert!(map.bindings.iter().any(|binding| binding.input
        == MidiInput::Cc {
            channel: None,
            cc: 8
        }));
    assert!(map.bindings.iter().any(|binding| binding.input
        == MidiInput::Cc {
            channel: Some(1),
            cc: 7
        }));
}

#[test]
fn selectors_are_absolute_on_cc_and_cycle_on_note_and_drive_their_state() {
    let rack = filtered_rack([InputFilter::everything(), InputFilter::everything()]);
    let first = rack.devices()[0].number;
    let shared = rack.devices()[0].state.clone();
    let initial_voice = Drum::ALL[1];
    shared.set_drum_voice(initial_voice);
    let bind = |cc, target| Binding {
        input: MidiInput::Cc { channel: None, cc },
        target,
        source: None,
    };
    let lfo = |control| PerformanceTarget::Lfo {
        device: DeviceScope::Device(first),
        lfo: 0,
        control,
    };
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            bind(
                1,
                PerformanceTarget::DrumVoice {
                    device: DeviceScope::Device(first),
                },
            ),
            bind(
                2,
                PerformanceTarget::DrumFilter {
                    device: DeviceScope::Device(first),
                },
            ),
            bind(
                3,
                PerformanceTarget::Algo {
                    device: DeviceScope::Device(first),
                },
            ),
            bind(4, lfo(LfoControl::Shape)),
            bind(5, lfo(LfoControl::Dest)),
            bind(6, lfo(LfoControl::Rate)),
            bind(7, lfo(LfoControl::Depth)),
            bind(8, lfo(LfoControl::Retrig)),
            bind(
                9,
                PerformanceTarget::DrumDial {
                    device: DeviceScope::Device(first),
                    dial: acid_app::drum_dial::Dial::Cutoff,
                },
            ),
            Binding {
                input: MidiInput::Note {
                    channel: None,
                    note: 36,
                },
                target: PerformanceTarget::DrumVoice {
                    device: DeviceScope::Device(first),
                },
                source: None,
            },
        ],
    });
    let sweep = |cc| {
        let _ = apply_cc(&rack, "p", 0, cc, 0);
        let _ = apply_cc(&rack, "p", 0, cc, 127);
    };
    sweep(1);
    assert_eq!(
        shared.drum_voice(),
        *must_some(Drum::ALL.last(), "last drum")
    );
    sweep(2);
    let selected_after_voice = shared.drum_voice();
    assert_eq!(
        shared.take_drum_filter(),
        Some((selected_after_voice, FilterKind::High)),
        "the filter selector captured the voice selected at message time"
    );
    sweep(3);
    assert_eq!(shared.fm_algo(), 31);
    sweep(4);
    assert_eq!(shared.lfo(0).shape, Shape::Saw);
    sweep(5);
    assert_eq!(shared.lfo(0).dest, Dest::Lfo2Rate);
    sweep(6);
    assert!((shared.lfo(0).rate - 1.0).abs() < 1e-3);
    sweep(7);
    assert!((shared.lfo(0).depth - 1.0).abs() < 1e-3);
    sweep(8);
    assert_eq!(shared.lfo(0).retrigger, acid_core::lfo::RETRIGGER_MAX);
    sweep(9);
    assert_eq!(
        shared
            .take_drum_dial(acid_app::drum_dial::Dial::Cutoff)
            .map(|(v, value)| (v, (value - 1.0).abs() < 1e-3)),
        Some((shared.drum_voice(), true)),
        "the dial mailbox coalesces the latest value on the captured voice"
    );

    // Note press edge cycles the selector, not absolute; release does nothing.
    let bus = rack.hold();
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "p",
        MidiEvent::NoteOn {
            channel: 0,
            note: 36,
            velocity: 100
        }
    ));
    assert_eq!(
        shared.drum_voice(),
        Drum::ALL[0],
        "cycles past the last back to the first"
    );
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "p",
        MidiEvent::NoteOff {
            channel: 0,
            note: 36
        }
    ));
    assert_eq!(shared.drum_voice(), Drum::ALL[0]);
}

/// The `Algo` target is device-scoped, so a TEXZY device steps its own `texzy_algo` over the TEXZY's eight algorithms
/// rather than the DX7's thirty-two; the FM device beside it keeps its own selector untouched.
#[test]
fn algo_dispatch_routes_a_texzy_device_to_its_own_selector() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = must(rack.add(DeviceKind::Texzy), "room for a TEXZY");
    for i in 0..rack.devices().len() {
        rack.set_inputs(i, InputFilter::everything());
    }
    let number = rack.devices()[index].number;
    let shared = rack.devices()[index].state.clone();
    let fm = rack.devices()[0].state.clone();
    cc_map(
        &rack,
        vec![
            (
                3,
                PerformanceTarget::Algo {
                    device: DeviceScope::Device(number),
                },
            ),
            (
                4,
                PerformanceTarget::Algo {
                    device: DeviceScope::Focused,
                },
            ),
        ],
    );
    rack.performance().set_focus_device(number);

    // Full CC is the last of the TEXZY's eight algorithms, not the FM's thirty-second. The first message meets the
    // selector at its launch position (0) so pickup engages, as a hand would.
    assert!(apply_cc(&rack, "p", 0, 3, 0));
    assert!(apply_cc(&rack, "p", 0, 3, 127));
    assert_eq!(shared.texzy_algo(), 7);
    assert_eq!(fm.fm_algo(), 0, "the acid's selector is untouched");
    assert!(apply_cc(&rack, "p", 0, 3, 0));
    assert_eq!(shared.texzy_algo(), 0);
    // The focused target resolves the same TEXZY device and stops at eight.
    assert!(apply_cc(&rack, "p", 0, 4, 0));
    assert!(apply_cc(&rack, "p", 0, 4, 127));
    assert_eq!(shared.texzy_algo(), 7, "eight algorithms, not thirty-two");

    // A note press cycles the selector and wraps within the TEXZY's eight.
    cc_map(
        &rack,
        vec![(
            0,
            PerformanceTarget::Algo {
                device: DeviceScope::Device(number),
            },
        )],
    );
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Note {
                channel: None,
                note: 40,
            },
            target: PerformanceTarget::Algo {
                device: DeviceScope::Device(number),
            },
            source: None,
        }],
    });
    let bus = rack.hold();
    shared.set_texzy_algo(7);
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "p",
        MidiEvent::NoteOn {
            channel: 0,
            note: 40,
            velocity: 100,
        }
    ));
    assert_eq!(
        shared.texzy_algo(),
        0,
        "cycles past the eighth back to the first"
    );
}

#[test]
fn drum_hit_and_voice_mute_follow_the_selected_voice() {
    let rack = filtered_rack([InputFilter::everything(), InputFilter::everything()]);
    let first = rack.devices()[0].number;
    let shared = rack.devices()[0].state.clone();
    let voice = Drum::ALL[2];
    shared.set_drum_voice(voice);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::DrumHit {
                    device: DeviceScope::Device(first),
                },
            ),
            (
                2,
                PerformanceTarget::DrumVoiceMute {
                    device: DeviceScope::Device(first),
                },
            ),
        ],
    );
    assert!(apply_cc(&rack, "p", 0, 1, 127));
    assert_eq!(shared.take_audition(), Some(voice));
    let bit = u32::from(voice.bit());
    let before = shared.drum_mute.load(std::sync::atomic::Ordering::Relaxed);
    assert!(apply_cc(&rack, "p", 0, 2, 127));
    let after = shared.drum_mute.load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(after, before ^ bit);
    assert!(apply_cc(&rack, "p", 0, 2, 0));
    assert!(apply_cc(&rack, "p", 0, 2, 127));
    assert_eq!(
        shared.drum_mute.load(std::sync::atomic::Ordering::Relaxed),
        before
    );
}

#[test]
fn explicit_effect_scopes_act_on_their_own_track_or_the_rack() {
    let rack = filtered_rack([InputFilter::everything(), InputFilter::everything()]);
    let first = rack.devices()[0].number;
    rack.performance()
        .set_focus_device(rack.devices()[1].number);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::TrackFx {
                        device: DeviceScope::Device(first),
                        slot: 1,
                    },
                    index: 0,
                },
            ),
            (
                2,
                PerformanceTarget::EffectOn {
                    scope: EffectScope::TrackEq {
                        device: DeviceScope::Device(first),
                    },
                },
            ),
            (
                3,
                PerformanceTarget::EffectSwitch {
                    scope: EffectScope::GlobalFx { slot: 1 },
                    index: 0,
                },
            ),
            (
                4,
                PerformanceTarget::EffectOn {
                    scope: EffectScope::GlobalEq,
                },
            ),
        ],
    );
    let sweep = |cc| {
        let _ = apply_cc(&rack, "p", 0, cc, 0);
        let _ = apply_cc(&rack, "p", 0, cc, 127);
    };
    sweep(1);
    assert!((rack.devices()[0].state.slots[1].knob(0) - 1.0).abs() < 1e-3);
    assert!((rack.devices()[1].state.slots[1].knob(0) - 0.0).abs() > 1e-3);
    sweep(2);
    assert!(
        rack.devices()[0]
            .state
            .eq_on
            .load(std::sync::atomic::Ordering::Relaxed)
    );
    sweep(3);
    assert!(rack.global_arc().slots[1].switch(0));
    sweep(4);
    assert!(
        rack.global_arc()
            .eq_on
            .load(std::sync::atomic::Ordering::Relaxed)
    );
}

#[test]
fn per_device_actions_carry_their_scope_and_octave_accumulates_on_the_target() {
    let rack = filtered_rack([InputFilter::everything(), InputFilter::everything()]);
    let second = rack.devices()[1].number;
    rack.performance()
        .set_focus_device(rack.devices()[0].number);
    cc_map(
        &rack,
        vec![
            (
                1,
                PerformanceTarget::Reverse {
                    device: DeviceScope::Device(second),
                },
            ),
            (
                2,
                PerformanceTarget::TransposeUp {
                    device: DeviceScope::Device(second),
                },
            ),
            (
                3,
                PerformanceTarget::PatternSlot {
                    device: DeviceScope::Device(second),
                    slot: 3,
                },
            ),
            (
                4,
                PerformanceTarget::OctaveUp {
                    device: DeviceScope::Device(second),
                },
            ),
            (5, PerformanceTarget::TempoUp),
        ],
    );
    for cc_number in 1..=5 {
        assert!(apply_cc(&rack, "p", 0, cc_number, 127));
        assert!(apply_cc(&rack, "p", 0, cc_number, 0));
    }
    let requests = rack.performance().take_requests();
    assert_eq!(requests.reverse, Some(DeviceScope::Device(second)));
    assert_eq!(requests.transpose_up, Some(DeviceScope::Device(second)));
    assert_eq!(
        requests.pattern_slot,
        Some((DeviceScope::Device(second), 3))
    );
    assert!(requests.tempo_up);
    assert_eq!(rack.devices()[1].state.take_octave_delta(), 1);
    assert_eq!(rack.devices()[0].state.take_octave_delta(), 0);
}

#[test]
fn max_bindings_truncates_at_256_and_keeps_the_newest() {
    let mut map = PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: Vec::new(),
    };
    for cc in 0..=255u8 {
        map.bind(
            MidiInput::Cc {
                channel: Some(0),
                cc,
            },
            PerformanceTarget::Volume {
                device: DeviceScope::Device(usize::from(cc) + 1000),
            },
        );
    }
    assert_eq!(map.bindings.len(), 256);
    assert_eq!(
        map.bindings[0].input,
        MidiInput::Cc {
            channel: Some(0),
            cc: 0
        }
    );
    map.bind(
        MidiInput::Cc {
            channel: Some(1),
            cc: 0,
        },
        PerformanceTarget::Tempo,
    );
    assert_eq!(map.bindings.len(), 256);
    assert_eq!(
        must_some(map.bindings.last(), "newest binding").target,
        PerformanceTarget::Tempo
    );
    assert!(
        !map.bindings.iter().any(|binding| binding.input
            == MidiInput::Cc {
                channel: Some(0),
                cc: 0
            }),
        "the oldest binding was dropped at the 256 cap"
    );
    assert!(
        map.bindings.iter().any(|binding| binding.input
            == MidiInput::Cc {
                channel: Some(0),
                cc: 1
            }),
        "the rest stay"
    );
}

#[test]
fn a_template_knob_targets_the_selected_machine_without_its_ports() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_inputs(0, InputFilter::silent());
    install_template(&mut rack, "E-MU Xboard25");
    let tempo = rack.tempo_cell();
    let mut router = Router::new("E-MU Xboard25:E-MU Xboard25 MIDI 1 16:0", tempo);
    send(&rack, &mut router, &[0x90, 60, 100]);
    assert_eq!(rack.devices()[0].state.notes.last(), Some(60));
    send(&rack, &mut router, &[0xB0, 23, 0]);
    send(&rack, &mut router, &[0xB0, 23, 127]);
    assert!(
        (rack.devices()[0].state.cutoff.get() - 1.0).abs() < 1e-3,
        "the focused template knob moves the selected machine despite its empty ports"
    );
}

#[test]
fn learn_capture_on_the_selected_machine_ignores_its_ports_and_unselected_still_obeys_them() {
    let rack = filtered_rack([InputFilter::silent(), InputFilter::silent()]);
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(first);
    let selected = PerformanceTarget::Knob {
        device: DeviceScope::Device(first),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    rack.performance().learn_start(selected);
    assert!(
        apply_cc(&rack, "any", 5, 23, 100),
        "the selected machine captures regardless of its ports and channel"
    );
    rack.performance().cancel_learn();
    rack.performance().set_focus_device(second);
    let unselected = PerformanceTarget::Knob {
        device: DeviceScope::Device(first),
        knob: acid_app::knobs::Knob::Resonance,
    };
    rack.performance().learn_start(unselected);
    assert!(
        !apply_cc(&rack, "any", 5, 24, 100),
        "an unselected machine still obeys its filter"
    );
}

#[test]
fn explicit_device_learn_does_not_follow_the_automation_lock() {
    let rack = filtered_rack([InputFilter::silent(), InputFilter::silent()]);
    let first = rack.devices()[0].number;
    let second = rack.devices()[1].number;
    rack.performance().set_focus_device(second);
    rack.performance().set_automation_locks(vec![first]);
    let explicit = PerformanceTarget::Knob {
        device: DeviceScope::Device(first),
        knob: acid_app::knobs::Knob::Cutoff,
    };
    rack.performance().learn_start(explicit);
    assert!(
        !apply_cc(&rack, "any", 5, 23, 100),
        "an explicit unselected device still obeys its filter when the automation lock names it"
    );
    rack.performance().cancel_learn();
}

#[test]
fn a_replayer_control_learns_from_a_cc() {
    use acid_app::replayer_control::RePlayerControl;
    use std::sync::Arc;

    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::RePlayer), "add replayer device");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    let number = rack.devices()[1].number;
    let shared = Arc::clone(&rack.devices()[1].state);
    let start = PerformanceTarget::RePlayer {
        device: DeviceScope::Device(number),
        control: RePlayerControl::Start,
    };

    // Without a sound the duration is zero, so START stays at zero whatever the controller sends.
    cc_map(&rack, vec![(1, start)]);
    let _ = apply_cc(&rack, "any", 0, 1, 0);
    let _ = apply_cc(&rack, "any", 0, 1, 127);
    assert_eq!(shared.replayer_start(), 0.0);

    shared.set_replayer_sound("test".to_string(), vec![0.0f32; 8].into(), 4.0);
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 1,
            },
            target: start,
            source: None,
        }],
    });
    // Current position is start / duration = 0; a jump from 0 is ignored until the controller meets it.
    let _ = apply_cc(&rack, "any", 0, 1, 100);
    assert_eq!(shared.replayer_start(), 0.0);
    let _ = apply_cc(&rack, "any", 0, 1, 0);
    let _ = apply_cc(&rack, "any", 0, 1, 32);
    assert!((shared.replayer_start() - 4.0 * 32.0 / 127.0).abs() < 1e-4);
    let _ = apply_cc(&rack, "any", 0, 1, 127);
    assert_eq!(shared.replayer_start(), 4.0);

    // Moving START elsewhere moves the pickup position: CC 32 meets a start at 1.0 of 4.0 s.
    shared.set_replayer_start(1.0);
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Cc {
                channel: None,
                cc: 1,
            },
            target: start,
            source: None,
        }],
    });
    let _ = apply_cc(&rack, "any", 0, 1, 32);
    assert!(
        (shared.replayer_start() - 4.0 * 32.0 / 127.0).abs() < 1e-4,
        "current was start / duration, so the controller engaged without sweeping from zero"
    );

    // REPITCH and RESTART toggle on the press edge, and a second press toggles back.
    let repitch = PerformanceTarget::RePlayer {
        device: DeviceScope::Device(number),
        control: RePlayerControl::Repitch,
    };
    let restart = PerformanceTarget::RePlayer {
        device: DeviceScope::Device(number),
        control: RePlayerControl::Restart,
    };
    cc_map(&rack, vec![(2, repitch), (3, restart)]);
    assert!(shared.replayer_repitch());
    assert!(apply_cc(&rack, "any", 0, 2, 127));
    assert!(!shared.replayer_repitch());
    let _ = apply_cc(&rack, "any", 0, 2, 0);
    assert!(apply_cc(&rack, "any", 0, 2, 127));
    assert!(shared.replayer_repitch());
    assert!(shared.replayer_restart());
    assert!(apply_cc(&rack, "any", 0, 3, 127));
    assert!(!shared.replayer_restart());
    let _ = apply_cc(&rack, "any", 0, 3, 0);
    assert!(apply_cc(&rack, "any", 0, 3, 127));
    assert!(shared.replayer_restart());

    // A target on a device that is gone resolves to None, so the CC is left to the router.
    let before = shared.replayer_start();
    let stale = PerformanceTarget::RePlayer {
        device: DeviceScope::Device(99),
        control: RePlayerControl::Start,
    };
    cc_map(&rack, vec![(4, stale)]);
    assert!(!apply_cc(&rack, "any", 0, 4, 0));
    assert!(!apply_cc(&rack, "any", 0, 4, 127));
    assert_eq!(shared.replayer_start(), before);
}

#[test]
fn replayer_targets_are_in_the_device_section() {
    use acid_app::replayer_control::RePlayerControl;

    for (control, kind, takes_pickup, label) in [
        (RePlayerControl::Start, TargetKind::Dial, true, "START"),
        (
            RePlayerControl::Repitch,
            TargetKind::Toggle,
            false,
            "REPITCH",
        ),
        (
            RePlayerControl::Restart,
            TargetKind::Toggle,
            false,
            "RESTART",
        ),
    ] {
        let focused = PerformanceTarget::RePlayer {
            device: DeviceScope::Focused,
            control,
        };
        assert_eq!(focused.label(), label);
        assert_eq!(
            PerformanceTarget::RePlayer {
                device: DeviceScope::Device(2),
                control,
            }
            .label(),
            format!("DEV 2 {label}")
        );
        assert!(matches!(focused.section(), MappingSection::Device));
        assert_eq!(focused.kind(), kind);
        assert_eq!(focused.takes_pickup(), takes_pickup);
        assert_eq!(
            focused.device_scope(EffectFocus::TrackFx0),
            Some(DeviceScope::Focused)
        );
    }
}

#[test]
fn saved_replayer_control_bytes_are_pinned() {
    use acid_app::persist::{SavedDeviceScope, SavedTarget};
    use acid_app::replayer_control::RePlayerControl;

    for (control, byte) in [
        (RePlayerControl::Start, 0u8),
        (RePlayerControl::Repitch, 1),
        (RePlayerControl::Restart, 2),
    ] {
        let target = PerformanceTarget::RePlayer {
            device: DeviceScope::Focused,
            control,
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
                source: None,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::RePlayer {
                device: SavedDeviceScope::Focused,
                control: byte,
            },
            "saved replayer control bytes must not move when ALL is reordered: {control:?}"
        );
        let json = must(serde_json::to_vec(&saved), "serialize replayer map");
        let loaded: SavedPerformance = must(serde_json::from_slice(&json), "read replayer map");
        assert_eq!(
            persist::performance_from_saved(&loaded).bindings[0].target,
            target,
            "the replayer target round-trips through the save file"
        );
    }
}

#[test]
fn a_chopper_control_learns_from_a_cc() {
    use acid_app::chopper_control::ChopperControl;
    use std::sync::Arc;

    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::Chopper), "add chopper device");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    let number = rack.devices()[1].number;
    let shared = Arc::clone(&rack.devices()[1].state);
    let speed = PerformanceTarget::Chopper {
        device: DeviceScope::Device(number),
        control: ChopperControl::Speed,
    };
    let repeat = PerformanceTarget::Chopper {
        device: DeviceScope::Device(number),
        control: ChopperControl::RepeatRandom,
    };
    let amount = PerformanceTarget::Chopper {
        device: DeviceScope::Device(number),
        control: ChopperControl::Amount,
    };

    // SPEED is a selector: CC position selects a detent after pickup; a controller that has not met it leaves it alone.
    cc_map(&rack, vec![(1, speed)]);
    assert_eq!(shared.chopper_speed(), 1, "SPEED launches at NORM");
    let _ = apply_cc(&rack, "any", 0, 1, 20);
    assert_eq!(
        shared.chopper_speed(),
        1,
        "a CC below NORM waits for pickup"
    );
    let _ = apply_cc(&rack, "any", 0, 1, 127);
    assert_eq!(shared.chopper_speed(), 2, "the CC swept into DOUBLE");
    let _ = apply_cc(&rack, "any", 0, 1, 0);
    assert_eq!(shared.chopper_speed(), 0, "the CC selected HALF");
    let _ = apply_cc(&rack, "any", 0, 1, 127);
    assert_eq!(shared.chopper_speed(), 2);

    // AMOUNT is a dial: same pickup rule, absolute 0..1.
    cc_map(&rack, vec![(2, amount)]);
    let _ = apply_cc(&rack, "any", 0, 2, 0);
    assert!(
        (shared.chopper_amount() - 0.25).abs() < 1e-6,
        "a controller that has not met AMOUNT leaves it alone"
    );
    let _ = apply_cc(&rack, "any", 0, 2, 127);
    assert!((shared.chopper_amount() - 1.0).abs() < 1e-6);
    let _ = apply_cc(&rack, "any", 0, 2, 32);
    assert!((shared.chopper_amount() - 32.0 / 127.0).abs() < 1e-4);

    // REPEAT RANDOM is a toggle: it flips on the press edge and flips back.
    cc_map(&rack, vec![(3, repeat)]);
    assert!(!shared.repeat_random());
    assert!(apply_cc(&rack, "any", 0, 3, 127));
    assert!(shared.repeat_random());
    let _ = apply_cc(&rack, "any", 0, 3, 0);
    assert!(apply_cc(&rack, "any", 0, 3, 127));
    assert!(!shared.repeat_random());

    // STRETCH is a toggle too: no pickup, and it flips on the press edge.
    let stretch = PerformanceTarget::Chopper {
        device: DeviceScope::Device(number),
        control: ChopperControl::Stretch,
    };
    cc_map(&rack, vec![(4, stretch)]);
    assert!(!shared.chopper_stretch(), "STRETCH launches off");
    assert!(apply_cc(&rack, "any", 0, 4, 127));
    assert!(shared.chopper_stretch());
    let _ = apply_cc(&rack, "any", 0, 4, 0);
    assert!(shared.chopper_stretch());
    assert!(apply_cc(&rack, "any", 0, 4, 127));
    assert!(!shared.chopper_stretch());

    // A target on a device that is gone resolves to None, so the CC is left to the router.
    let stale = PerformanceTarget::Chopper {
        device: DeviceScope::Device(99),
        control: ChopperControl::Speed,
    };
    cc_map(&rack, vec![(5, stale)]);
    assert!(!apply_cc(&rack, "any", 0, 5, 0));
    assert!(!apply_cc(&rack, "any", 0, 5, 127));
}

#[test]
fn chopper_targets_are_in_the_device_section() {
    use acid_app::chopper_control::ChopperControl;

    for (control, kind, takes_pickup, label) in [
        (ChopperControl::Speed, TargetKind::Selector, true, "SPEED"),
        (
            ChopperControl::RepeatRandom,
            TargetKind::Toggle,
            false,
            "CHOPPER REPEAT",
        ),
        (ChopperControl::Amount, TargetKind::Dial, true, "AMOUNT"),
        (
            ChopperControl::Stretch,
            TargetKind::Toggle,
            false,
            "STRETCH",
        ),
    ] {
        let focused = PerformanceTarget::Chopper {
            device: DeviceScope::Focused,
            control,
        };
        assert_eq!(focused.label(), label);
        assert_eq!(
            PerformanceTarget::Chopper {
                device: DeviceScope::Device(2),
                control,
            }
            .label(),
            format!("DEV 2 {label}")
        );
        assert!(matches!(focused.section(), MappingSection::Device));
        assert_eq!(focused.kind(), kind);
        assert_eq!(focused.takes_pickup(), takes_pickup);
        assert_eq!(
            focused.device_scope(EffectFocus::TrackFx0),
            Some(DeviceScope::Focused)
        );
        assert_eq!(focused.mapping_label(|_| None), format!("FOCUSED {label}"));
    }
}

#[test]
fn saved_chopper_control_bytes_are_pinned() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::persist::{SavedDeviceScope, SavedTarget};

    for (control, byte) in [
        (ChopperControl::Speed, 0u8),
        (ChopperControl::RepeatRandom, 1),
        (ChopperControl::Amount, 2),
        (ChopperControl::Stretch, 3),
    ] {
        let target = PerformanceTarget::Chopper {
            device: DeviceScope::Focused,
            control,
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
                source: None,
            }],
        });
        assert_eq!(
            saved.bindings[0].target,
            SavedTarget::Chopper {
                device: SavedDeviceScope::Focused,
                control: byte,
            },
            "saved chopper control bytes must not move when ALL is reordered: {control:?}"
        );
        let json = must(serde_json::to_vec(&saved), "serialize chopper map");
        let loaded: SavedPerformance = must(serde_json::from_slice(&json), "read chopper map");
        assert_eq!(
            persist::performance_from_saved(&loaded).bindings[0].target,
            target,
            "the chopper target round-trips through the save file"
        );
    }
}

#[test]
fn a_stretch_target_is_one_shared_device_toggle() {
    use std::sync::Arc;

    let mut rack = Rack::from_saved(&SavedState::default());
    must(rack.add(DeviceKind::Sampler), "add sampler");
    must(rack.add(DeviceKind::RePlayer), "add replayer");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    let sampler_number = rack.devices()[1].number;
    let replayer_number = rack.devices()[2].number;
    let sampler = Arc::clone(&rack.devices()[1].state);
    let replayer = Arc::clone(&rack.devices()[2].state);

    let focused = PerformanceTarget::Stretch {
        device: DeviceScope::Focused,
    };
    assert_eq!(focused.label(), "STRETCH MODE");
    assert_eq!(
        PerformanceTarget::Stretch {
            device: DeviceScope::Device(2),
        }
        .label(),
        "DEV 2 STRETCH MODE"
    );
    assert_eq!(focused.mapping_label(|_| None), "FOCUSED STRETCH MODE");
    assert!(matches!(focused.section(), MappingSection::Device));
    assert_eq!(focused.kind(), TargetKind::Toggle);
    assert!(!focused.takes_pickup());
    assert_eq!(
        focused.device_scope(EffectFocus::TrackFx0),
        Some(DeviceScope::Focused)
    );
    assert_eq!(
        PerformanceTarget::Stretch {
            device: DeviceScope::Device(replayer_number),
        }
        .device_scope(EffectFocus::TrackFx0),
        Some(DeviceScope::Device(replayer_number))
    );

    // One target works on any sample-player face: SAMPLER and RE-PLAYER both flip their own shared state.
    let sampler_target = PerformanceTarget::Stretch {
        device: DeviceScope::Device(sampler_number),
    };
    cc_map(&rack, vec![(1, sampler_target)]);
    assert!(!sampler.stretch(), "STRETCH launches off");
    assert!(apply_cc(&rack, "any", 0, 1, 127));
    assert!(sampler.stretch(), "the press edge turns STRETCH on");
    assert!(
        !replayer.stretch(),
        "a device-scoped target leaves its neighbour alone"
    );
    let _ = apply_cc(&rack, "any", 0, 1, 0);
    assert!(apply_cc(&rack, "any", 0, 1, 127));
    assert!(!sampler.stretch(), "the next press edge turns it back off");
    let _ = apply_cc(&rack, "any", 0, 1, 0);
    assert!(apply_cc(&rack, "any", 0, 1, 30));
    assert!(
        !sampler.stretch(),
        "a CC below 64 releases without toggling"
    );

    let replayer_target = PerformanceTarget::Stretch {
        device: DeviceScope::Device(replayer_number),
    };
    cc_map(&rack, vec![(2, replayer_target)]);
    assert!(apply_cc(&rack, "any", 0, 2, 127));
    assert!(replayer.stretch(), "the same target toggles a RE-PLAYER");
    assert!(!sampler.stretch());
    let _ = apply_cc(&rack, "any", 0, 2, 0);
    assert!(apply_cc(&rack, "any", 0, 2, 127));
    assert!(!replayer.stretch(), "the next press edge turns it back off");
    let _ = apply_cc(&rack, "any", 0, 2, 0);

    // A focused target follows the selected machine and the automation-lock fan-out like every device target.
    cc_map(&rack, vec![(3, focused)]);
    assert!(rack.select(1), "select the sampler");
    assert!(apply_cc(&rack, "any", 0, 3, 127));
    assert!(sampler.stretch());
    assert!(!replayer.stretch());
    let _ = apply_cc(&rack, "any", 0, 3, 0);

    // A note on a toggle binding toggles on the note-on press edge and releases without toggling.
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Note {
                channel: None,
                note: 60,
            },
            target: replayer_target,
            source: None,
        }],
    });
    let before = replayer.stretch();
    let bus = rack.hold();
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    ));
    assert_eq!(replayer.stretch(), !before, "note-on is a press edge");
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        MidiEvent::NoteOff {
            channel: 0,
            note: 60,
        },
    ));
    assert_eq!(replayer.stretch(), !before, "note-off does not toggle");
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
    ));
    assert_eq!(replayer.stretch(), before);

    // A target on a device that is gone resolves to no state, so the CC is left to the router.
    cc_map(
        &rack,
        vec![(
            4,
            PerformanceTarget::Stretch {
                device: DeviceScope::Device(99),
            },
        )],
    );
    let sampler_before = sampler.stretch();
    assert!(!apply_cc(&rack, "any", 0, 4, 127));
    assert_eq!(sampler.stretch(), sampler_before);
}

#[test]
fn no_shipped_template_binds_stretch() {
    use acid_app::midi::templates::TemplateTarget;
    for template in templates::templates() {
        for binding in template.bindings {
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(target, PerformanceTarget::Stretch { .. }),
                "{} must not bind STRETCH",
                template.name
            );
        }
    }
}

#[test]
fn random_box_targets_are_pattern_section_device_scoped_and_label_distinct() {
    use acid_app::random_control::RandomBoxControl;

    for (control, kind, takes_pickup, label) in [
        (
            RandomBoxControl::RepeatRandom,
            TargetKind::Toggle,
            false,
            "REPEAT RANDOM",
        ),
        (RandomBoxControl::Bars, TargetKind::Selector, true, "BARS"),
        (RandomBoxControl::Now, TargetKind::Trigger, false, "NOW"),
        (RandomBoxControl::Density, TargetKind::Dial, true, "DENSITY"),
        (RandomBoxControl::Scale, TargetKind::Selector, true, "SCALE"),
        (
            RandomBoxControl::Mode,
            TargetKind::Toggle,
            false,
            "ROLL MODE",
        ),
        (RandomBoxControl::Key, TargetKind::Toggle, false, "KEY"),
        (
            RandomBoxControl::ForceNow,
            TargetKind::Trigger,
            false,
            "FORCE NOW",
        ),
    ] {
        let focused = PerformanceTarget::RandomBox {
            device: DeviceScope::Focused,
            control,
        };
        assert_eq!(focused.label(), label);
        assert_eq!(
            PerformanceTarget::RandomBox {
                device: DeviceScope::Device(2),
                control,
            }
            .label(),
            format!("DEV 2 {label}")
        );
        assert_eq!(focused.mapping_label(|_| None), format!("FOCUSED {label}"));
        assert!(matches!(focused.section(), MappingSection::Pattern));
        assert_eq!(focused.kind(), kind);
        assert_eq!(focused.takes_pickup(), takes_pickup);
        assert_eq!(
            focused.device_scope(EffectFocus::TrackFx0),
            Some(DeviceScope::Focused)
        );
    }

    // The shared REPEAT RANDOM target is distinct from the old CHOPPER REPEAT target it superseded.
    assert_ne!(
        PerformanceTarget::RandomBox {
            device: DeviceScope::Focused,
            control: RandomBoxControl::RepeatRandom,
        }
        .label(),
        PerformanceTarget::Chopper {
            device: DeviceScope::Focused,
            control: acid_app::chopper_control::ChopperControl::RepeatRandom,
        }
        .label()
    );
}

#[test]
fn no_shipped_template_binds_a_random_box_control() {
    use acid_app::midi::templates::TemplateTarget;
    for template in templates::templates() {
        for binding in template.bindings {
            let target = match binding.target {
                TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(target, PerformanceTarget::RandomBox { .. }),
                "{} must not bind a RANDOM box control",
                template.name
            );
        }
    }
}

#[test]
fn random_box_targets_learn_from_cc_and_note_and_drive_their_device() {
    use acid_app::random_control::RandomBoxControl;
    use acid_app::song_key::SongKey;
    use acid_app::ui::scale::Scale;

    let rack = two_device_rack();
    let number = rack.devices()[1].number;
    let shared = std::sync::Arc::clone(&rack.devices()[1].state);
    let target = |control| PerformanceTarget::RandomBox {
        device: DeviceScope::Device(number),
        control,
    };

    // REPEAT RANDOM is a toggle: the press edge flips it and releasing does not.
    let repeat = target(RandomBoxControl::RepeatRandom);
    cc_map(&rack, vec![(10, repeat)]);
    assert!(!shared.repeat_random());
    assert!(apply_cc(&rack, "any", 0, 10, 127));
    assert!(shared.repeat_random());
    let _ = apply_cc(&rack, "any", 0, 10, 0);
    assert!(shared.repeat_random());
    assert!(apply_cc(&rack, "any", 0, 10, 127));
    assert!(!shared.repeat_random());

    // Mode is a toggle on the press edge too.
    let mode = target(RandomBoxControl::Mode);
    cc_map(&rack, vec![(11, mode)]);
    assert_eq!(
        shared.random_mode(),
        acid_app::ui::randomise::RandomMode::Poly
    );
    assert!(apply_cc(&rack, "any", 0, 11, 127));
    assert_eq!(
        shared.random_mode(),
        acid_app::ui::randomise::RandomMode::Mono
    );
    let _ = apply_cc(&rack, "any", 0, 11, 0);
    assert_eq!(
        shared.random_mode(),
        acid_app::ui::randomise::RandomMode::Mono
    );
    assert!(apply_cc(&rack, "any", 0, 11, 127));
    assert_eq!(
        shared.random_mode(),
        acid_app::ui::randomise::RandomMode::Poly
    );

    // BARS is a 16-entry selector: a CC that jumps without pickup is ignored, a sweep takes it, and a note cycles.
    let bars = target(RandomBoxControl::Bars);
    cc_map(&rack, vec![(12, bars)]);
    assert_eq!(shared.repeat_random_bars(), 1);
    assert!(apply_cc(&rack, "any", 0, 12, 127));
    assert_eq!(
        shared.repeat_random_bars(),
        1,
        "pickup waits for the controller"
    );
    assert!(apply_cc(&rack, "any", 0, 12, 0));
    assert_eq!(shared.repeat_random_bars(), 1, "the sweep meets BARS 1");
    assert!(apply_cc(&rack, "any", 0, 12, 24));
    assert_eq!(shared.repeat_random_bars(), 4, "CC 24 selects entry 3");
    let bus = rack.hold();
    let note = |pressed| {
        if pressed {
            MidiEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            }
        } else {
            MidiEvent::NoteOff {
                channel: 0,
                note: 60,
            }
        }
    };
    install_note(&rack, 60, bars);
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert_eq!(
        shared.repeat_random_bars(),
        5,
        "a Note press steps BARS forward"
    );
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));
    assert_eq!(shared.repeat_random_bars(), 5);
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert_eq!(shared.repeat_random_bars(), 6);
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));

    // SCALE is a 16-entry selector: the same pickup rule, and a note steps to the next scale, wrapping past the last.
    let scale = target(RandomBoxControl::Scale);
    cc_map(&rack, vec![(13, scale)]);
    assert_eq!(shared.random_scale(), Scale::Chromatic);
    assert!(apply_cc(&rack, "any", 0, 13, 127));
    assert_eq!(
        shared.random_scale(),
        Scale::Chromatic,
        "pickup waits for the controller"
    );
    assert!(apply_cc(&rack, "any", 0, 13, 0));
    assert_eq!(shared.random_scale(), Scale::Chromatic);
    assert!(apply_cc(&rack, "any", 0, 13, 43));
    assert_eq!(
        shared.random_scale(),
        Scale::MajorPentatonic,
        "CC 43 selects entry 5 of the sixteen-entry catalogue"
    );
    install_note(&rack, 60, scale);
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert_eq!(
        shared.random_scale(),
        Scale::Phrygian,
        "a Note press steps SCALE forward"
    );
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));

    shared.set_random_scale(Scale::HalfWholeDiminished);
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert_eq!(
        shared.random_scale(),
        Scale::Chromatic,
        "a Note press steps past the last scale back to the first"
    );
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));

    // DENSITY is a dial: the same pickup rule, absolute 0..1.
    let density = target(RandomBoxControl::Density);
    cc_map(&rack, vec![(14, density)]);
    assert!((shared.random_density() - 0.5).abs() < 1e-6);
    assert!(apply_cc(&rack, "any", 0, 14, 0));
    assert!(
        (shared.random_density() - 0.5).abs() < 1e-6,
        "a controller that has not met DENSITY leaves it alone"
    );
    assert!(apply_cc(&rack, "any", 0, 14, 127));
    assert!((shared.random_density() - 1.0).abs() < 1e-6);
    assert!(apply_cc(&rack, "any", 0, 14, 64));
    assert!((shared.random_density() - 64.0 / 127.0).abs() < 1e-4);

    // NOW is a one-shot trigger request for the bound device's scope.
    let now = target(RandomBoxControl::Now);
    cc_map(&rack, vec![(15, now)]);
    let _ = rack.performance().take_requests();
    assert!(apply_cc(&rack, "any", 0, 15, 127));
    assert_eq!(
        rack.performance().take_requests().randomise,
        Some(DeviceScope::Device(number))
    );
    let _ = apply_cc(&rack, "any", 0, 15, 0);
    assert_eq!(
        rack.performance().take_requests().randomise,
        None,
        "the release does not fire NOW"
    );
    assert!(apply_cc(&rack, "any", 0, 15, 127));
    assert_eq!(
        rack.performance().take_requests().randomise,
        Some(DeviceScope::Device(number)),
        "a second press fires NOW again"
    );

    // KEY is a toggle that only acts while a song key is chosen.
    let key = target(RandomBoxControl::Key);
    rack.set_song_key(Some(SongKey::ALL[0]));
    assert_eq!(
        rack.song_key().map(|song_key| song_key.label()),
        Some("C MAJ".to_string()),
        "the rack carries C MAJ"
    );
    cc_map(&rack, vec![(16, key)]);
    assert!(!shared.force_key());
    assert!(apply_cc(&rack, "any", 0, 16, 127));
    assert!(
        shared.force_key(),
        "a KEY press toggles the device's force_key on while a song key is set"
    );
    let _ = apply_cc(&rack, "any", 0, 16, 0);
    assert!(shared.force_key(), "the release leaves KEY alone");
    assert!(apply_cc(&rack, "any", 0, 16, 127));
    assert!(
        !shared.force_key(),
        "a second KEY press toggles it back off"
    );
    let _ = apply_cc(&rack, "any", 0, 16, 0);
    rack.set_song_key(None);
    assert!(apply_cc(&rack, "any", 0, 16, 127));
    assert!(
        !shared.force_key(),
        "with the song key OFF a KEY press leaves force_key unchanged"
    );
    let _ = apply_cc(&rack, "any", 0, 16, 0);
    rack.set_song_key(Some(SongKey::ALL[0]));
    install_note(&rack, 60, key);
    assert!(!shared.force_key());
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert!(shared.force_key(), "a Note press toggles KEY on");
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));
    assert!(shared.force_key(), "the Note release does not toggle KEY");
    assert!(performance::apply(
        rack.performance(),
        &bus,
        "any",
        note(true)
    ));
    assert!(!shared.force_key());
    let _ = performance::apply(rack.performance(), &bus, "any", note(false));

    // FORCE NOW is a one-shot trigger request for the bound device's scope.
    let force = target(RandomBoxControl::ForceNow);
    cc_map(&rack, vec![(17, force)]);
    let _ = rack.performance().take_requests();
    assert!(apply_cc(&rack, "any", 0, 17, 127));
    assert_eq!(
        rack.performance().take_requests().force_now,
        Some(DeviceScope::Device(number))
    );
    let _ = apply_cc(&rack, "any", 0, 17, 0);
    assert_eq!(
        rack.performance().take_requests().force_now,
        None,
        "the release does not fire FORCE NOW"
    );
    assert!(apply_cc(&rack, "any", 0, 17, 127));
    assert_eq!(
        rack.performance().take_requests().force_now,
        Some(DeviceScope::Device(number)),
        "a second press fires FORCE NOW again"
    );
}

#[test]
fn random_box_key_toggle_is_inert_on_kinds_without_a_song_key() {
    use acid_app::random_control::RandomBoxControl;
    use acid_app::song_key::SongKey;

    for kind in DeviceKind::ALL {
        let has_song_key = match kind {
            DeviceKind::Drums | DeviceKind::Chopper => false,
            DeviceKind::Acid
            | DeviceKind::Sampler
            | DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => true,
        };
        let mut rack = Rack::from_saved(&SavedState::default());
        let index = must(rack.add(kind), "add the device");
        rack.set_inputs(index, InputFilter::everything());
        let number = rack.devices()[index].number;
        let shared = std::sync::Arc::clone(&rack.devices()[index].state);
        rack.set_song_key(Some(SongKey::ALL[0]));
        cc_map(
            &rack,
            vec![(
                16,
                PerformanceTarget::RandomBox {
                    device: DeviceScope::Device(number),
                    control: RandomBoxControl::Key,
                },
            )],
        );

        assert!(!shared.force_key(), "{kind:?}: starts with KEY off");
        assert!(apply_cc(&rack, "any", 0, 16, 127));
        assert_eq!(
            shared.force_key(),
            has_song_key,
            "{kind:?}: a learned KEY press toggles only on a scale-bearing kind"
        );
        let _ = apply_cc(&rack, "any", 0, 16, 0);
        assert_eq!(
            shared.force_key(),
            has_song_key,
            "{kind:?}: the release leaves KEY alone"
        );
        if has_song_key {
            assert!(apply_cc(&rack, "any", 0, 16, 127));
            assert!(!shared.force_key(), "{kind:?}: a second press toggles off");
        } else {
            assert!(apply_cc(&rack, "any", 0, 16, 127));
            assert!(
                !shared.force_key(),
                "{kind:?}: repeated KEY presses stay inert"
            );
        }
    }
}

fn install_note(rack: &Rack, note: u8, target: PerformanceTarget) {
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![Binding {
            input: MidiInput::Note {
                channel: None,
                note,
            },
            target,
            source: None,
        }],
    });
}
