//! The rack: devices, their names and numbers, the selection, the bus and the transport.
//!
//! Everything here drives the public API the way `main` does, so a change to how the rack is shaped fails here before it
//! reaches a window or a sound card.

use acid_app::device::{
    AddError, Device, DeviceKind, MAX_DEVICES, Rack, RemoveError, Scheme, Transport,
};
use acid_app::midi::route::{Channel, Ports, Role};
use acid_app::persist;
use acid_core::bank::PatternBank;

fn one() -> Rack {
    Rack::from_saved(&persist::SavedState::default())
}

#[test]
fn a_new_device_is_numbered_named_and_has_something_to_play() {
    let device = Device::new(DeviceKind::Acid, 2);
    assert_eq!(device.number, 2);
    assert_eq!(device.name, "ACID 2");
    assert_eq!(Device::default_name(DeviceKind::Acid, 3), "ACID 3");
    // A device that arrives silent is a bug report; the starter phrase is what a new song opens on.
    assert!(
        device
            .bank
            .current_pattern()
            .steps
            .iter()
            .any(|step| step.on)
    );
    // Its own engine state, not a shared one: muting it cannot mute its neighbour.
    assert!(!device.state.is_muted());
    assert_eq!(MAX_DEVICES, 8);
    // Every kind the picker offers round-trips through the word a file stores — a relation, not a second copy of the
    // catalogue: a kind added to `ALL` is checked here without this test being edited.
    for kind in DeviceKind::ALL {
        assert_eq!(
            DeviceKind::from_name(kind.name()),
            Some(kind),
            "{} does not read back as itself",
            kind.name()
        );
    }
}

/// A drum device is a machine of its own: its own kind, its own name and its own state, on the rack's tempo.
#[test]
fn a_new_drum_device_is_named_and_opens_on_an_empty_grid() {
    let device = Device::new(DeviceKind::Drums, 2);
    assert_eq!(device.kind(), DeviceKind::Drums);
    assert_eq!(device.name, "DRUMS 2");
    assert_eq!(Device::default_name(DeviceKind::Drums, 3), "DRUMS 3");
    assert_eq!(DeviceKind::Drums.name(), "DRUMS");
    // The starter phrase is the 303's, and a drum device reads no hits in it: an empty grid until a step is drawn or a
    // factory bank is loaded (task 9).
    let pattern = device.bank.current_pattern();
    for step in &pattern.steps {
        for drum in acid_core::drums::Drum::ALL {
            assert!(!step.is_hit(drum), "{drum:?} arrives already struck");
        }
    }
    // The default kit is on the state, with its mutes packed into the live mask.
    assert_eq!(device.state.kit().name, acid_core::drums::DEFAULT_KIT_NAME);
    assert_eq!(
        device
            .state
            .drum_mute
            .load(std::sync::atomic::Ordering::Relaxed),
        u32::from(device.state.kit().mute_mask())
    );
}

#[test]
fn a_rack_opens_on_one_device_and_publishes_it() {
    let rack = one();
    assert_eq!(rack.devices().len(), 1);
    assert_eq!(rack.selected(), 0);
    assert_eq!(rack.devices()[0].name, "ACID 1");
    let held = rack.hold();
    assert_eq!(held.slots.len(), 1);
    assert!(std::sync::Arc::ptr_eq(
        &held.slots[0],
        &rack.devices()[0].state
    ));
}

/// One rule for "the rack has no room": the strip's `+` and the picker's rows both ask the catalogue, so they cannot disagree
/// about when a rack is full. A kind that is not enabled is still *clickable* — the refusal is the rack's to say.
#[test]
fn a_kind_is_offered_until_the_rack_holds_its_last_device() {
    for kind in DeviceKind::ALL {
        assert!(kind.enabled(0));
        assert!(kind.enabled(MAX_DEVICES - 1), "{kind:?} at the last seat");
        assert!(!kind.enabled(MAX_DEVICES), "{kind:?} when the rack is full");
        assert!(!kind.enabled(MAX_DEVICES + 3));
    }
}

#[test]
fn adding_publishes_in_rack_order_and_the_bus_follows_the_list() {
    let mut rack = one();
    let second = rack.add(DeviceKind::Acid).expect("room for a second");
    assert_eq!(second, 1);
    rack.publish();
    let held = rack.hold();
    assert_eq!(held.slots.len(), 2);
    for (index, slot) in held.slots.iter().enumerate() {
        assert!(std::sync::Arc::ptr_eq(slot, &rack.devices()[index].state));
    }
}

#[test]
fn the_selection_never_leaves_the_list() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second device");
    assert!(rack.select(1));
    assert_eq!(rack.selected(), 1);
    assert!(
        !rack.select(7),
        "an out-of-range pick is refused, not clamped"
    );
    assert_eq!(rack.selected(), 1);

    // Removing the selected device leaves the selection on a device that exists.
    rack.remove(1).expect("a first of two may go");
    assert_eq!(rack.devices().len(), 1);
    assert_eq!(rack.selected(), 0);
    let held = rack.hold();
    assert_eq!(held.slots.len(), 1);
    assert!(std::sync::Arc::ptr_eq(
        &held.slots[0],
        &rack.devices()[0].state
    ));
}

#[test]
fn the_last_device_cannot_go_and_the_cap_holds() {
    let mut rack = one();
    assert_eq!(rack.remove(0), Err(RemoveError::LastDevice));
    assert_eq!(rack.remove(9), Err(RemoveError::OutOfRange));

    for _ in 1..MAX_DEVICES {
        rack.add(DeviceKind::Acid).expect("up to eight");
    }
    assert_eq!(rack.devices().len(), MAX_DEVICES);
    assert_eq!(rack.add(DeviceKind::Acid), Err(AddError::AtCapacity));
    assert_eq!(
        rack.devices().len(),
        MAX_DEVICES,
        "a refusal changes nothing"
    );
}

#[test]
fn a_rack_from_a_saved_session_is_the_session_it_was() {
    let saved = persist::SavedState {
        bank: PatternBank::factory(),
        knobs: persist::Knobs {
            cutoff: 0.25,
            ..Default::default()
        },
        ..Default::default()
    };
    let rack = Rack::from_saved(&saved);
    assert_eq!(rack.devices().len(), 1);
    assert!((rack.state().cutoff.get() - 0.25).abs() < 1e-6);
    assert_eq!(rack.bank().current(), saved.bank.current());
}
#[test]
fn a_device_number_is_never_reused() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second"); // ACID 2
    rack.add(DeviceKind::Acid).expect("a third"); // ACID 3
    rack.remove(1).expect("a device may go");
    let index = rack.add(DeviceKind::Acid).expect("room again");
    assert_eq!(
        rack.devices()[index].number,
        4,
        "the gap at 2 is not filled"
    );
    assert_eq!(rack.devices()[index].name, "ACID 4");
}

#[test]
fn renaming_lands_on_one_device_and_keeps_names_distinct() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");

    assert_eq!(
        rack.rename(0, "  BASS  "),
        "BASS",
        "the typed name is trimmed"
    );
    assert_eq!(rack.devices()[0].name, "BASS");
    assert_eq!(
        rack.devices()[1].name,
        "ACID 2",
        "the neighbour is untouched"
    );

    assert_eq!(
        rack.rename(1, "BASS"),
        "BASS (2)",
        "a collision is suffixed, not refused"
    );
    assert_eq!(rack.devices()[1].name, "BASS (2)");

    assert_eq!(
        rack.rename(1, "   "),
        "ACID 2",
        "blank falls back to the device's own name"
    );
    assert_eq!(
        rack.rename(0, "BASS"),
        "BASS",
        "renaming back to your own name is not a collision"
    );
}

/// The suffix a renamed device lands on is `persist::distinct_name`'s, not a second copy of the rule: a name at the length limit
/// stays a name the app will hold, the way a song's free name does.
#[test]
fn a_renamed_device_is_suffixed_by_the_rule_the_files_use() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");
    let long = "B".repeat(48);
    rack.rename(0, &long);
    let landed = rack.rename(1, &long);
    assert_eq!(
        landed,
        persist::distinct_name(&long, |candidate| candidate == long),
        "one rule for telling two names of a kind apart"
    );
    assert!(
        landed.chars().count() <= 48,
        "the suffix goes inside the limit, not past it: {landed:?}"
    );
}

#[test]
fn the_transport_is_the_racks_and_the_devices_follow_it() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");

    assert!(!rack.is_playing());
    rack.set_transport(acid_app::device::Transport::Playing);
    assert!(rack.is_playing());
    for device in rack.devices() {
        assert!(
            device.state.is_playing(),
            "every device starts on the same frame"
        );
    }
    // A pause is a third state, not a second way of saying stopped: the mirror carries it, and the device is not playing.
    rack.set_transport(acid_app::device::Transport::Paused);
    assert_eq!(rack.transport(), acid_app::device::Transport::Paused);
    for device in rack.devices() {
        assert_eq!(
            device.state.transport(),
            acid_app::device::Transport::Paused,
            "the fan-out carries the pause, not just the silence"
        );
        assert!(!device.state.is_playing(), "a paused device is not playing");
    }

    // A pause taken from Stopped is refused: the engine keeps its step through a stop, so a pause from there would resume
    // mid-bar on the next play instead of starting the bar. The plan's key table says PAUSE from Stopped does nothing.
    rack.set_transport(acid_app::device::Transport::Stopped);
    assert!(
        !rack.set_transport(acid_app::device::Transport::Paused),
        "the rack refuses a pause from a stop, and says so"
    );
    assert_eq!(
        rack.transport(),
        acid_app::device::Transport::Stopped,
        "a pause from a stopped rack is not a state, it is a no-op"
    );

    rack.set_transport(acid_app::device::Transport::Stopped);
    for device in rack.devices() {
        assert!(!device.state.is_playing());
    }

    rack.set_tempo_bpm(5.0);
    assert_eq!(
        rack.tempo_bpm(),
        acid_core::timing::MIN_BPM,
        "out of range is clamped, not stored"
    );
    rack.set_tempo_bpm(141.0);
    for device in rack.devices() {
        assert_eq!(device.state.tempo_bpm.get(), 141.0);
    }
}

#[test]
fn a_device_added_while_the_transport_runs_starts_in_it() {
    let mut rack = one();
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.set_tempo_bpm(152.0);
    let index = rack.add(DeviceKind::Acid).expect("a second");
    let device = &rack.devices()[index];
    assert!(
        device.state.is_playing(),
        "a new device joins the transport, it does not sit silent"
    );
    assert_eq!(device.state.tempo_bpm.get(), 152.0);
}

#[test]
fn a_tempo_written_straight_into_the_cell_reaches_every_device() {
    // This is the MIDI thread's path: the clock follower writes the cell, and every device is reading that cell already.
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");
    rack.tempo_cell().set(129.0);
    for device in rack.devices() {
        assert_eq!(device.state.tempo_bpm.get(), 129.0);
    }
}

/// The bug this pins, joined the way `main` joins the parts: a fader learned to the tempo wrote one device's `tempo_bpm`,
/// and the next `sync_transport` put the rack's value back — so factory CC 72 did nothing at all. One router, the rack's
/// own bus and tempo cell, and the tempo has to arrive in the cell the fan-out reads.
#[test]
fn a_tempo_fader_on_a_router_moves_the_rack_and_its_devices() {
    use acid_app::midi::route::Router;

    let rack = one();
    let bus = rack.bus();
    let mut router = Router::new("Launchkey MIDI", rack.tempo_cell());

    // CC 72 takes pickup: the first message says where the fader is, and the sweep up to the knob is what turns it.
    router.on_message(&bus.load(), &[0xB0, 72, 0]);
    assert_eq!(
        rack.tempo_bpm(),
        acid_core::timing::DEFAULT_BPM,
        "a parked fader leaves the tempo alone"
    );
    router.on_message(&bus.load(), &[0xB0, 72, 127]);

    assert_eq!(
        rack.tempo_bpm(),
        acid_core::timing::MAX_BPM,
        "the fader lands in the cell every device holds"
    );
    assert_eq!(
        rack.devices()[0].state.tempo_bpm.get(),
        acid_core::timing::MAX_BPM,
        "and the device is reading that same cell, so no frame is owed one"
    );
}

/// One tempo, one atomic: every device in the rack is built holding the rack's own cell, so nothing has to be copied into
/// anything and no fan-out can put an older tempo back under a moving fader.
#[test]
fn every_device_in_a_rack_holds_the_racks_tempo_cell() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");
    let cell = rack.tempo_cell();
    for device in rack.devices() {
        assert!(
            std::sync::Arc::ptr_eq(&cell, &device.state.tempo_bpm),
            "{} has a tempo of its own, which is a copy somebody has to fan out",
            device.name
        );
    }
}

/// The engine reads `SharedState::tempo_bpm` at the next block and the panel reads it every frame, so a tempo written by
/// the MIDI thread must already be there: no fan-out, no frame, no window in which the pickup sees an older value.
#[test]
fn a_tempo_the_midi_thread_writes_is_heard_without_a_frame() {
    use acid_app::midi::route::Router;

    let rack = one();
    let bus = rack.bus();
    let mut router = Router::new("Launchkey MIDI", rack.tempo_cell());
    router.on_message(&bus.load(), &[0xB0, 72, 0]);
    router.on_message(&bus.load(), &[0xB0, 72, 127]);

    assert_eq!(
        rack.tempo_bpm(),
        acid_core::timing::MAX_BPM,
        "the rack's own cell moved"
    );
    assert_eq!(
        rack.devices()[0].state.tempo_bpm.get(),
        acid_core::timing::MAX_BPM,
        "and the device's tempo is that same cell, so no frame is owed one"
    );
}

/// A sweep is many messages; the tempo must follow every one of them. With the fader writing the cell the pickup measures
/// against, a quick move cannot outrun a fan-out and drop the pin halfway.
#[test]
fn a_quick_fader_sweep_keeps_moving_the_tempo() {
    use acid_app::midi::route::Router;

    let rack = one();
    let bus = rack.bus();
    let mut router = Router::new("Launchkey MIDI", rack.tempo_cell());

    // From the bottom, past the knob at 130 bpm, and on to the top in steps no frame could keep up with.
    let mut seen = Vec::new();
    for value in (0..=127u8).step_by(4).chain(std::iter::once(127)) {
        router.on_message(&bus.load(), &[0xB0, 72, value]);
        seen.push(rack.tempo_bpm());
    }

    assert_eq!(
        rack.tempo_bpm(),
        acid_core::timing::MAX_BPM,
        "the sweep ends at the top"
    );
    let rising = seen.windows(2).filter(|pair| pair[1] > pair[0]).count();
    assert!(
        rising > 20,
        "the fader kept turning the whole way, not for a step or two: {seen:?}"
    );
    assert_eq!(rack.devices()[0].state.tempo_bpm.get(), rack.tempo_bpm());
}

/// The sound, not just the state: the renderer's next block pushes the snapshot into the engine. Driven through the
/// *clock*, which is the path that used to write only the rack's cell and leave the engine reading an old copy until a
/// frame fanned it out — so this is the test that would have caught the round's bug on its own.
#[test]
fn a_followed_tempo_reaches_the_engine_at_the_next_block() {
    use acid_app::audio::renderer;
    use acid_app::midi::route::Router;
    use acid_app::midi::tempo::PPQN;
    use acid_core::engine::Engine;

    let rack = one();
    let bus = rack.bus();
    let mut router = Router::new("Launchkey MIDI", rack.tempo_cell());
    // A steady 120 bpm stream: the follower believes a run of agreeing ticks, not one interval.
    let step = std::time::Duration::from_secs_f64(60.0 / (120.0 * f64::from(PPQN)));
    let start = std::time::Instant::now();
    for tick in 0..12 {
        router.on_message_at(&bus.load(), &[0xF8], start + step * tick);
    }

    let params = rack.devices()[0].state.snapshot();
    let mut engine = Engine::new(48_000.0);
    renderer::apply(&params, &mut engine);

    let heard = engine.bpm();
    assert!(
        (heard - 120.0).abs() < 5.0,
        "the engine should be playing the clock's tempo at its next block, was {heard}"
    );
}

#[test]
fn the_bus_carries_the_route_beside_the_slot() {
    use acid_app::midi::route::{Channel, InputFilter, Ports, Role};
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");
    rack.publish();
    let held = rack.hold();
    assert_eq!(held.routes.len(), held.slots.len());
    assert_eq!(
        held.routes[0],
        InputFilter::everything(),
        "the factory device hears everything, as it always did"
    );
    assert_eq!(
        held.routes[1],
        InputFilter::everything(),
        "a device just added hears every open input by default"
    );

    rack.set_inputs(
        1,
        InputFilter {
            ports: Ports::Named(vec!["nanoKONTROL".into()]),
            channel: Channel::All,
            role: Role::ControlOnly,
        },
    );
    assert_eq!(
        rack.hold().routes[1].role,
        Role::ControlOnly,
        "setting a filter publishes it"
    );
    assert_eq!(rack.inputs(1), Some(&input_filter()));
    assert_eq!(rack.inputs(9), None);
}

fn input_filter() -> acid_app::midi::route::InputFilter {
    acid_app::midi::route::InputFilter {
        ports: acid_app::midi::route::Ports::Named(vec!["nanoKONTROL".into()]),
        channel: acid_app::midi::route::Channel::All,
        role: acid_app::midi::route::Role::ControlOnly,
    }
}

/// The seam the MIDI thread depends on: it is handed cells, never the rack. Two routers on two ports must write the same
/// tempo, and the fan-out must carry it to every device — that is what makes one clock move the whole rack.
#[test]
fn a_rack_hands_each_router_the_tempo_cell_it_shares() {
    let rack = one();
    let a = rack.tempo_cell();
    let b = rack.tempo_cell();
    a.set(144.0);
    assert_eq!(b.get(), 144.0, "one cell, two handles");
    assert!(
        std::sync::Arc::ptr_eq(&a, &b),
        "a clone of the rack's cell, never a copy of its value"
    );

    rack.sync_transport();
    assert_eq!(rack.devices()[0].state.tempo_bpm.get(), 144.0);
}

/// The theme catalogue: the instrument's own face first, then one per palette on the page, and a name for each that the
/// card's list can print.
#[test]
fn the_theme_catalogue_starts_with_black_and_names_every_theme() {
    use acid_app::device::Scheme;

    assert_eq!(Scheme::ALL.len(), 22, "BLACK and the page's twenty-one");
    assert_eq!(
        Scheme::ALL[0],
        Scheme::Black,
        "the instrument's own face first"
    );
    assert_eq!(Scheme::default(), Scheme::Black, "a new device is black");
    assert_eq!(Scheme::Black.name(), "BLACK");
    for (index, scheme) in Scheme::ALL.iter().enumerate() {
        // The index is found from ALL, not written down: a second positional list is the bug this repo has paid for twice.
        assert_eq!(scheme.index(), index, "{scheme:?} is not where ALL says");
        assert!(!scheme.name().is_empty(), "{scheme:?} has no caption");
        assert!(scheme.name().is_ascii(), "{scheme:?} is a panel caption");
        assert_eq!(
            scheme.name().to_uppercase(),
            scheme.name(),
            "{scheme:?} is set in capitals on the face"
        );
    }
}

/// A colour belongs to a machine: setting one leaves its neighbours alone, survives a selection change, and a device that
/// has just arrived is the instrument's own black.
#[test]
fn a_device_carries_its_own_scheme() {
    use acid_app::device::Scheme;

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.add(DeviceKind::Acid).expect("room for a second");
    assert_eq!(
        rack.devices()[1].scheme,
        Scheme::Black,
        "a new device is black"
    );

    rack.set_scheme(1, Scheme::SynthNeon);
    assert_eq!(rack.devices()[1].scheme, Scheme::SynthNeon);
    assert_eq!(rack.devices()[0].scheme, Scheme::Black, "and only that one");

    rack.select(0);
    assert_eq!(
        rack.devices()[1].scheme,
        Scheme::SynthNeon,
        "a colour is not a selection"
    );

    // An index the rack does not hold changes nothing and does not panic: the panel may be a frame behind a removal. The
    // scheme is the one device 1 is *not*, so a write that ignored the bounds would change it and be seen.
    rack.set_scheme(9, Scheme::Black);
    assert_eq!(
        rack.devices()[0].scheme,
        Scheme::Black,
        "a stale index must not repaint the first device"
    );
    assert_eq!(
        rack.devices()[1].scheme,
        Scheme::SynthNeon,
        "nor the one it was not about"
    );
}

/// The transpose is each device's own, clamped to an octave: the rack keeps no number of its own for it.
#[test]
fn a_device_carries_its_own_transpose() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");

    rack.devices()[0].state.set_transpose(13);
    assert_eq!(
        rack.devices()[0].state.transpose(),
        12,
        "an octave up is the ceiling"
    );
    assert_eq!(
        rack.devices()[1].state.transpose(),
        0,
        "and a second device is not moved by it"
    );

    rack.devices()[1].state.set_transpose(-99);
    assert_eq!(
        rack.devices()[1].state.transpose(),
        -12,
        "an octave down is the floor"
    );
    assert_eq!(
        rack.devices()[0].state.transpose(),
        12,
        "each keeps its own"
    );

    rack.devices()[0].state.set_transpose(0);
    assert_eq!(rack.devices()[0].state.transpose(), 0);
    assert_eq!(
        rack.devices()[1].state.transpose(),
        -12,
        "and resetting one leaves the other"
    );
}

/// A transport change fans the transport out and carries nothing else: the transpose is each device's own, so a play must not
/// copy the selected device's onto the rest — the fan-out it used to ride.
#[test]
fn a_transport_change_carries_no_transpose() {
    let mut rack = one();
    rack.add(DeviceKind::Acid).expect("a second");
    rack.devices()[0].state.set_transpose(4);
    rack.devices()[1].state.set_transpose(-2);

    rack.set_transport(Transport::Playing);
    assert_eq!(rack.devices()[0].state.transpose(), 4, "a play moved it");
    assert_eq!(
        rack.devices()[1].state.transpose(),
        -2,
        "and the other device kept its own"
    );

    rack.devices()[0].state.set_transpose(7);
    rack.sync_transport();
    assert_eq!(
        rack.devices()[1].state.transpose(),
        -2,
        "a fan-out must not copy one device's transpose onto another"
    );
}

/// A three-machine session, written by the builder the app itself saves with, so the fixture is a document and not a sketch of
/// one.
fn three_devices() -> persist::SavedState {
    let mut rack = one();
    rack.rename(0, "FIRST");
    rack.set_scheme(0, Scheme::VinylNoir);
    rack.add(DeviceKind::Drums).expect("a second");
    rack.rename(1, "SECOND");
    rack.add(DeviceKind::Acid).expect("a third");
    rack.rename(2, "THIRD");
    rack.set_tempo_bpm(140.0);
    persist::rack_to_saved(&rack)
}

#[test]
fn a_saved_rack_of_three_devices_opens_as_three() {
    let saved = three_devices();
    let mut rack = Rack::from_saved(&saved);
    assert_eq!(rack.devices().len(), 3);
    assert_eq!(rack.selected(), 0);
    let names: Vec<&str> = rack.devices().iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["FIRST", "SECOND", "THIRD"]);
    assert_eq!(rack.devices()[1].kind(), DeviceKind::Drums);
    assert_eq!(rack.devices()[0].scheme, Scheme::VinylNoir);
    assert_eq!(rack.devices()[2].number, 3);
    assert_eq!(rack.tempo_bpm(), 140.0);
    // Every engine holds the rack's one tempo cell: a load must not give each machine a clock of its own.
    let cell = rack.tempo_cell();
    for device in rack.devices() {
        assert!(
            std::sync::Arc::ptr_eq(&device.state.tempo_bpm, &cell),
            "one clock for the rack"
        );
    }
    assert_eq!(
        rack.hold().slots.len(),
        3,
        "the bus was published for three"
    );
    // The next device is numbered above the highest the file carried.
    let index = rack.add(DeviceKind::Acid).expect("room");
    assert_eq!(rack.devices()[index].number, 4);
}

#[test]
fn replacing_the_rack_publishes_in_order_selects_zero_and_keeps_the_tempo_cell() {
    let mut rack = one();
    rack.set_tempo_bpm(100.0);
    let cell = rack.tempo_cell();
    rack.add(DeviceKind::Drums).expect("a second");
    rack.select(1);

    rack.replace_from_saved(&three_devices());
    assert_eq!(rack.devices().len(), 3);
    assert_eq!(
        rack.selected(),
        0,
        "the panel shows the file's first machine"
    );
    assert!(
        std::sync::Arc::ptr_eq(&rack.tempo_cell(), &cell),
        "the cell every engine holds survives the load"
    );
    assert_eq!(rack.tempo_bpm(), 140.0);
    for device in rack.devices() {
        assert!(
            std::sync::Arc::ptr_eq(&device.state.tempo_bpm, &cell),
            "the machines loaded on the rack's own cell, not on one they brought"
        );
    }
    let held = rack.hold();
    assert_eq!(held.slots.len(), 3);
    assert_eq!(held.routes.len(), 3);
    for (slot, device) in held.slots.iter().zip(rack.devices()) {
        assert!(
            std::sync::Arc::ptr_eq(slot, &device.state),
            "the bus lists the new machines in rack order"
        );
    }
    // The file's numbers are the high-water mark, so the next machine does not reuse one.
    let index = rack.add(DeviceKind::Acid).expect("room after a load");
    assert_eq!(rack.devices()[index].number, 4);
}

#[test]
fn a_documents_machines_do_not_move_the_clock() {
    // A rack file carries no tempo, so the seam it goes through must not read one: the machines come from the document and
    // the clock stays where the session had it. A song's load still brings its own tempo, one call above this one.
    let mut rack = one();
    rack.set_tempo_bpm(150.0);
    let mut document = three_devices();
    document.bpm = 90.0;

    rack.replace_devices_from(&document);
    assert_eq!(rack.devices().len(), 3, "the machines came");
    assert_eq!(rack.selected(), 0);
    assert_eq!(rack.tempo_bpm(), 150.0, "the clock did not move");

    rack.replace_from_saved(&document);
    assert_eq!(
        rack.tempo_bpm(),
        90.0,
        "a song's document still brings its tempo"
    );
}

#[test]
fn a_rack_through_a_document_is_the_rack_it_was() {
    // The document's machines are the rack's own shape, taken out and put back: the file's mapping of "what a device is",
    // used in both directions, and not a second copy of it.
    let rack = Rack::from_saved(&three_devices());
    let before = persist::rack_to_saved(&rack).devices;

    let document = persist::RackDocument::of(&rack);
    assert_eq!(document.devices, before, "a document is the machines");

    let mut loaded = Rack::from_saved(&persist::SavedState::default());
    loaded.replace_devices_from(&document.into_saved());
    assert_eq!(
        persist::rack_to_saved(&loaded).devices,
        before,
        "device for device"
    );
}

/// A copy is the machine the file describes, whole.
///
/// The source is made unlike its neighbours in every field the file holds, so a copy that drops one is visible, and the copy
/// is read back through `saved_device_from` — the same mapping the rack builds it from, which is why a fourth field list
/// cannot creep in.
#[test]
fn a_duplicate_carries_everything_the_file_keeps_of_its_source() {
    let mut document = three_devices();
    {
        let source = &mut document.devices[1];
        source.scheme = Scheme::FestivalCitrus.name().to_string();
        source.inputs.ports = Ports::Named(vec!["Keystation".to_string()]);
        source.inputs.channel = Channel::One(3);
        source.inputs.role = Role::ControlOnly;
        source.knobs.cutoff = 0.31;
        source.knobs.volume = 0.42;
        source.swing = 0.37;
        source.bank.select(5);
    }
    let mut rack = Rack::from_saved(&document);
    // A kit's samples are `main`'s to decode, so a machine's kit name is put on the live state — which is what a save reads,
    // and what a copy must carry into the file.
    rack.select(1);
    let mut kit = (*rack.device().state.kit()).clone();
    kit.name = "909".to_string();
    rack.device_mut().state.adopt_kit(kit);

    let index = rack
        .duplicate(1)
        .expect("room for a copy of the second machine");
    assert_eq!(index, 3, "the copy lands last");
    assert_eq!(rack.devices().len(), 4);
    assert_eq!(rack.selected(), 1, "the rack does not take the selection");

    let source = persist::saved_device_from(&rack.devices()[1]);
    assert_eq!(
        source.kit.as_deref(),
        Some("909"),
        "the source's kit name is what a save reads"
    );
    let copy = persist::saved_device_from(&rack.devices()[index]);
    assert_eq!(copy.number, 4, "numbered from the high-water mark");
    assert_eq!(copy.name, "SECOND (2)", "the name rule, and nothing else");
    assert_eq!(copy.kind, "DRUMS", "the copy is the same kind of machine");
    let mut expected = source.clone();
    expected.number = copy.number;
    expected.name = copy.name.clone();
    assert_eq!(
        copy, expected,
        "device for device, apart from number and name"
    );

    // The copy holds its own table, seeded the way a load seeds one — `adopt_kit`, not a share — so editing either machine's
    // kit cannot reach the other, and the mute mask starts from the kit's own flags.
    assert!(!std::sync::Arc::ptr_eq(
        &rack.devices()[1].state.kit(),
        &rack.devices()[index].state.kit()
    ));
    assert_eq!(
        rack.devices()[index]
            .state
            .drum_mute
            .load(std::sync::atomic::Ordering::Relaxed),
        u32::from(rack.devices()[index].state.kit().mute_mask()),
        "a copy's mute mask is the kit's, exactly as a load's is"
    );

    // Its own engine, on the rack's one clock, and published: two machines, not one state.
    assert!(!std::sync::Arc::ptr_eq(
        &rack.devices()[1].state,
        &rack.devices()[index].state
    ));
    assert!(std::sync::Arc::ptr_eq(
        &rack.devices()[index].state.tempo_bpm,
        &rack.tempo_cell()
    ));
    let held = rack.hold();
    assert_eq!(held.slots.len(), 4);
    assert!(std::sync::Arc::ptr_eq(
        &held.slots[index],
        &rack.devices()[index].state
    ));
}

/// One name rule, and a copy of a copy is what it says.
#[test]
fn a_duplicate_of_a_duplicate_is_named_by_the_one_name_rule() {
    let mut rack = one();
    let second = rack.duplicate(0).expect("room for a second");
    assert_eq!(rack.devices()[second].name, "ACID 1 (2)");
    let third = rack.duplicate(0).expect("room for a third");
    assert_eq!(rack.devices()[third].name, "ACID 1 (3)");
    let fourth = rack.duplicate(second).expect("room for a fourth");
    assert_eq!(
        rack.devices()[fourth].name,
        "ACID 1 (2) (2)",
        "a copy of a copy is not ACID 1 (3): that would be a second naming rule"
    );
}

/// The two refusals: a full rack, and an index the rack was a frame behind on.
#[test]
fn a_full_rack_refuses_a_copy_and_a_stale_index_changes_nothing() {
    let mut rack = Rack::from_saved(&three_devices());
    while rack.devices().len() < MAX_DEVICES {
        rack.duplicate(0).expect("room up to eight");
    }
    let before = persist::rack_to_saved(&rack).devices;
    assert_eq!(rack.devices().len(), MAX_DEVICES);
    assert_eq!(
        rack.duplicate(0),
        Err(AddError::AtCapacity),
        "eight machines is the limit, as it is for a new one"
    );
    assert_eq!(
        persist::rack_to_saved(&rack).devices,
        before,
        "a refusal changes nothing"
    );

    let mut rack = one();
    assert_eq!(rack.duplicate(7), Err(AddError::NoSuchDevice));
    assert_eq!(rack.devices().len(), 1, "and moves nothing either");
}

/// A reorder is the order of the machines and nothing else: every number, name, colour and route stays on its own device.
#[test]
fn a_reorder_moves_the_device_and_leaves_its_identity_alone() {
    let mut rack = Rack::from_saved(&three_devices());
    let before = persist::rack_to_saved(&rack).devices;

    assert!(
        rack.move_device(2, 0),
        "the third machine moves to the front"
    );

    let names: Vec<&str> = rack.devices().iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["THIRD", "FIRST", "SECOND"]);
    let numbers: Vec<usize> = rack.devices().iter().map(|one| one.number).collect();
    assert_eq!(numbers, [3, 1, 2], "nothing is renumbered by a reorder");
    let after = persist::rack_to_saved(&rack).devices;
    assert_eq!(
        after,
        vec![before[2].clone(), before[0].clone(), before[1].clone()],
        "the same three machines, device for device, in a new order"
    );
}

/// The panel stays on the device it was showing, wherever that device now sits — a selection follows a machine, not a slot.
#[test]
fn a_reorder_keeps_the_panel_on_the_device_it_was_showing() {
    let mut rack = Rack::from_saved(&three_devices());
    assert!(rack.select(1), "the panel shows SECOND");
    assert!(rack.move_device(2, 0));

    assert_eq!(rack.selected(), 2, "SECOND is the third cell now");
    assert_eq!(rack.device().name, "SECOND");
}

/// The bus is the order the mixer plays, so a reorder republishes it.
#[test]
fn a_reorder_publishes_the_bus_in_the_new_order() {
    let mut rack = Rack::from_saved(&three_devices());
    assert!(rack.move_device(0, 2));

    let held = rack.hold();
    assert_eq!(held.slots.len(), 3);
    assert_eq!(held.routes.len(), 3);
    for (slot, device) in held.slots.iter().zip(rack.devices()) {
        assert!(
            std::sync::Arc::ptr_eq(slot, &device.state),
            "the bus lists the machines in the order they are now in"
        );
    }
}

/// A slot that is not there, and a move that goes nowhere: the one refusal, and the one no-op, both leave the rack as it was.
#[test]
fn a_reorder_of_a_slot_that_is_not_there_changes_nothing() {
    let mut rack = Rack::from_saved(&three_devices());
    let before = persist::rack_to_saved(&rack).devices;

    assert!(!rack.move_device(0, 3), "there is no fourth cell");
    assert!(!rack.move_device(3, 0));
    assert!(!rack.move_device(9, 0));
    assert_eq!(persist::rack_to_saved(&rack).devices, before);
    assert_eq!(rack.selected(), 0);

    assert!(
        rack.move_device(1, 1),
        "a move onto the slot it already sits in is done, not refused"
    );
    assert_eq!(persist::rack_to_saved(&rack).devices, before);
}

/// Strip order is all a save reads: a reordered rack goes out through the file's own mapping and comes back in its new order.
#[test]
fn a_reordered_rack_saves_and_reopens_in_its_new_order() {
    let mut rack = Rack::from_saved(&three_devices());
    assert!(rack.move_device(0, 2), "FIRST goes to the back");

    let reopened = Rack::from_saved(&persist::rack_to_saved(&rack));
    let names: Vec<&str> = reopened
        .devices()
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["SECOND", "THIRD", "FIRST"]);
}

#[test]
fn a_saved_devices_virtual_through_filter_loads_as_all_ports() {
    use acid_app::midi::route::{InputFilter, Ports};
    let mut saved = acid_app::persist::SavedState::default();
    let mut device = acid_app::persist::SavedDevice::from_mirror(&saved);
    device.inputs.ports = Ports::Named(vec!["Midi Through:Midi Through Port-0 14:0".into()]);
    let mut silent = device.clone();
    silent.number = 2;
    silent.name = "ACID 2".into();
    silent.inputs.ports = Ports::Named(Vec::new());
    saved.devices = vec![device, silent];
    let rack = Rack::from_saved(&saved);
    assert_eq!(
        rack.inputs(0),
        Some(&InputFilter::everything()),
        "a loopback-only route follows the real default port"
    );
    assert_eq!(
        rack.inputs(1),
        Some(&InputFilter::silent()),
        "a deliberately silent device stays silent"
    );
}
