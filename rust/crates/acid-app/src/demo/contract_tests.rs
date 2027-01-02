//! Cross-song contract tests for the seventeen demo songs.

use super::test_support::*;
use super::*;
use crate::arrangement::{ClipRef, TICKS_PER_BAR};
use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
use crate::device::{DeviceKind, Rack};
use crate::effects::EffectKind;
use acid_core::bank::PatternBank;
use acid_core::drums::Drum;
use acid_core::pattern::Pattern;
use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, step_midi};
use acid_core::timing::{MAX_BPM, MIN_BPM};

#[test]
fn there_are_seventeen_demos_in_order_and_no_two_share_a_name() {
    let demos = songs();
    assert_eq!(demos.len(), 17);
    let names: Vec<&str> = demos.iter().map(|demo| demo.name).collect();
    assert_eq!(
        names,
        vec![
            "Slow Acid",
            "Hard Techno Acid",
            "Blues",
            "Rock",
            "Funk",
            "Acid Jazz",
            "Fast Acid",
            "Feeling Love",
            "Stay",
            "Bookem",
            "Tabla Trance",
            "Italo Rave",
            "Canon in D",
            "Bristol Rain",
            "Velvet Soul",
            "Made to Love",
            "Xote da Lua",
        ]
    );
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 17, "two demos share a name");
}

#[test]
fn every_demo_plays_something_the_engine_can_reach() {
    for demo in songs() {
        let kind = DeviceKind::from_name(&demo.state.devices[0].kind).expect("a known kind");
        let patterns = bank(&demo);
        for (slot, pattern) in patterns.iter().enumerate() {
            assert!(
                pattern_audible(kind, pattern),
                "{} A{} is empty",
                demo.name,
                slot + 1
            );
            // Step machines are read on their steps and roll faces on their notes: both must stay inside the
            // instrument's range, whichever half this first device plays.
            for step in pattern.steps.iter().filter(|step| step.on) {
                let midi = step_midi(step.pitch, step.octave_offset);
                assert!(
                    (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                    "{} A{} plays MIDI {midi}, outside the instrument",
                    demo.name,
                    slot + 1
                );
            }
            for note in pattern.notes() {
                let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                assert!(
                    (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                    "{} A{} plays MIDI {midi}, outside the instrument",
                    demo.name,
                    slot + 1
                );
            }
        }
        // The genre lives in the performance as much as the notes: a bank with no accent sounds like a test tone.
        let accented = patterns.iter().any(|pattern| {
            pattern
                .steps
                .iter()
                .any(|step| step.on && (step.accent || step.accents != 0))
                || pattern.notes().any(|note| note.accent)
        });
        assert!(accented, "{} has no accent anywhere", demo.name);
    }
}

#[test]
fn a_demos_sixteen_variations_are_all_different() {
    for demo in songs() {
        let patterns = bank(&demo);
        for (a, first) in patterns.iter().enumerate() {
            for second in patterns.iter().skip(a + 1) {
                assert_ne!(
                    first, second,
                    "{} has two identical patterns in its bank",
                    demo.name
                );
            }
        }
    }
}

#[test]
fn every_demo_starts_from_its_own_line() {
    let firsts: Vec<Pattern> = songs()
        .iter()
        .map(|demo| *demo.state.devices[0].bank.get(0))
        .collect();
    for (a, first) in firsts.iter().enumerate() {
        for second in firsts.iter().skip(a + 1) {
            assert_ne!(first, second, "two demos start from the same phrase");
        }
    }
}

#[test]
fn every_demo_patch_is_inside_the_engine_and_its_own() {
    let demos = songs();
    for demo in &demos {
        let state = &demo.state;
        assert!(
            (MIN_BPM..=MAX_BPM).contains(&state.bpm),
            "{} is out of tempo",
            demo.name
        );
        assert!(
            (0.0..=1.0).contains(&state.devices[0].swing),
            "{} swings out of range",
            demo.name
        );
        assert!(
            state.devices[0].knobs.waveform <= 3,
            "{} names a wave that is not there",
            demo.name
        );
        assert!((0.0..=1.0).contains(&state.devices[0].knobs.resonance));
        assert_eq!(state.song, None, "{} claims a file", demo.name);
    }
    // Two demos on the same patch would make the genre list a lie.
    for (a, first) in demos.iter().enumerate() {
        for second in demos.iter().skip(a + 1) {
            assert_ne!(
                (first.state.devices[0].knobs, first.state.bpm),
                (second.state.devices[0].knobs, second.state.bpm),
                "{} and {} play the same patch",
                first.name,
                second.name
            );
        }
    }
}

#[test]
fn a_first_run_opens_on_the_single_machine_starter_under_a_new_name() {
    let seeded = seed();
    assert_eq!(seeded.song.as_deref(), Some(NEW_SONG));
    let mut expected = crate::persist::new_song();
    expected.song = Some(NEW_SONG.to_string());
    assert_eq!(
        seeded, expected,
        "the seed is the single-303 starter, not a full demo rack"
    );
    assert_eq!(seeded.devices.len(), 1, "first run opens on one machine");
    assert_eq!(
        seeded.devices[0].bank.get(0),
        expected.devices[0].bank.get(0),
        "the starter line plays on load"
    );
}

#[test]
fn all_seventeen_demos_are_full_racks() {
    let demos = songs();
    assert_eq!(demos.len(), 17, "the seventeen demos");
    assert_eq!(demos[7].name, "Feeling Love");
    assert_eq!(demos[15].name, "Made to Love");
    assert_eq!(demos[16].name, "Xote da Lua");
    for demo in &demos {
        assert_eq!(
            demo.state.devices.len(),
            demo.state.arrangement.tracks.len(),
            "{} has a timeline lane for every machine",
            demo.name
        );
        assert!(
            demo.state.arrangement.end_bar() > 0,
            "{} has no arrangement",
            demo.name
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "{} lane {} has no automation",
                demo.name,
                track.device
            );
        }
    }
}

#[test]
fn every_demo_loads_its_whole_rack_and_timeline() {
    for demo in songs() {
        let mut rack = Rack::from_saved(&SavedState::default());
        demo.load_into(&mut rack);
        assert_eq!(
            rack.devices().len(),
            demo.state.devices.len(),
            "{} did not load its whole rack",
            demo.name
        );
        for (live, saved) in rack.devices().iter().zip(&demo.state.devices) {
            assert_eq!(live.number, saved.number, "{} device number", demo.name);
            assert_eq!(live.name, saved.name, "{} device name", demo.name);
            assert_eq!(
                Some(live.kind()),
                DeviceKind::from_name(&saved.kind),
                "{} device kind",
                demo.name
            );
        }
        assert_eq!(
            rack.arrangement().tracks.len(),
            demo.state.arrangement.tracks.len(),
            "{} did not load its whole timeline",
            demo.name
        );
        for track in &rack.arrangement().tracks {
            assert!(
                !track.automation.is_empty(),
                "{} lane {} has no automation after load",
                demo.name,
                track.device
            );
        }
        assert!(
            rack.arrangement().end_bar() > 0,
            "{} loaded without an arrangement",
            demo.name
        );
        assert_eq!(
            rack.song_runtime().source(),
            crate::song::PlaybackSource::Song,
            "{} does not run its timeline",
            demo.name
        );
        let global = rack.global_arc();
        assert_eq!(
            global.slots[0].kind(),
            EffectKind::Reverb,
            "{} rack reverb slot",
            demo.name
        );
        assert!(global.slots[0].is_on(), "{} rack reverb is off", demo.name);
        assert_eq!(
            global.slots[1].kind(),
            EffectKind::Delay,
            "{} rack delay slot",
            demo.name
        );
        assert!(global.slots[1].is_on(), "{} rack delay is off", demo.name);
    }
}

#[test]
fn every_demo_texzy_patch_keeps_its_native_algorithm_after_load() {
    for demo in songs() {
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        for device in &demo.state.devices {
            let Some(name) = device.texzy.patch.as_deref() else {
                continue;
            };
            let patch = crate::texzy_patches::takka_voice(name).expect("a built-in TEXZY voice");
            assert_eq!(
                device.texzy.algo, patch.algorithm,
                "{} device {} ({name}) stores its patch's native algorithm",
                demo.name, device.number
            );
            let live = rack
                .devices()
                .iter()
                .find(|live| live.number == device.number)
                .expect("the loaded device");
            assert!(
                crate::texzy_banks::fill_if_silent_with(&live.state, &[]),
                "{} {name} resolves",
                demo.name
            );
            assert_eq!(
                live.state.texzy_algo(),
                patch.algorithm,
                "{} {name} loads its native algorithm",
                demo.name
            );
            assert_eq!(
                crate::ui::stepper::number_text(usize::from(live.state.texzy_algo())),
                format!("{:02}", patch.algorithm + 1),
                "{} {name} paints its native ALGO",
                demo.name
            );
        }
    }
}

#[test]
fn full_song_automation_contract_holds() {
    let range = |points: &[AutomationPoint]| -> f32 {
        let min = points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let max = points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        max - min
    };
    let mut full_songs = 0;
    for demo in songs().iter() {
        full_songs += 1;
        let state = &demo.state;
        let master = state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .unwrap_or_else(|| panic!("{} has no Master lane", demo.name));
        assert!(master.enabled, "{} Master lane is disabled", demo.name);
        assert_eq!(
            state
                .arrangement
                .rack_automation
                .iter()
                .filter(|lane| lane.target == AutomationTarget::Master)
                .count(),
            1,
            "{} must carry exactly one Master lane",
            demo.name
        );
        assert!(
            !master.points.is_empty(),
            "{} Master lane is empty",
            demo.name
        );
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "{} Master lane leaves 0.78..=0.96 or range <= 0.16 ({master_min:.3}..{master_max:.3})",
            demo.name
        );
        let end_tick = state.arrangement.end_bar() * TICKS_PER_BAR;
        assert_eq!(
            master.points[0].tick, 0,
            "{} Master lane starts after the song opens",
            demo.name
        );
        assert_eq!(
            master.points[master.points.len() - 1].tick,
            end_tick,
            "{} Master lane stops before the song ends",
            demo.name
        );

        for track in &state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "{} lane {} has no automation",
                demo.name,
                track.device
            );
            let device = state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .unwrap_or_else(|| panic!("{} names a missing device {}", demo.name, track.device));
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Knob { .. }) {
                    assert!(
                        matches!(
                            kind,
                            DeviceKind::Acid
                                | DeviceKind::Texzy
                                | DeviceKind::Chopper
                                | DeviceKind::Sampler
                                | DeviceKind::PolySampler
                        ),
                        "{} device {} ({:?}) carries a tone Knob lane {:?} it cannot read",
                        demo.name,
                        track.device,
                        kind,
                        lane.target
                    );
                }
            }
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "{} device {} Volume lane is a wide gain move (range {:.3})",
                        demo.name,
                        track.device,
                        range(&lane.points)
                    );
                    if matches!(kind, DeviceKind::Drums | DeviceKind::Chopper) {
                        assert!(
                            range(&lane.points) <= 0.05,
                            "{} drum/break device {} Volume lane is not a light emphasis (range {:.3})",
                            demo.name,
                            track.device,
                            range(&lane.points)
                        );
                    }
                }
            }
        }

        for device in &state.devices {
            let envelope_kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            for entry in &device.clip_automation {
                for envelope in &entry.envelopes {
                    if matches!(envelope.target, AutomationTarget::Knob { .. }) {
                        assert!(
                            matches!(
                                envelope_kind,
                                DeviceKind::Acid
                                    | DeviceKind::Texzy
                                    | DeviceKind::Chopper
                                    | DeviceKind::Sampler
                                    | DeviceKind::PolySampler
                            ),
                            "{} {} ({:?}) carries a tone Knob envelope {:?} it cannot read",
                            demo.name,
                            device.name,
                            envelope_kind,
                            envelope.target
                        );
                    }
                }
            }
            for entry in &device.clip_automation {
                for envelope in &entry.envelopes {
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope spans {:.3}, more than 0.08",
                            demo.name,
                            span
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope spans {:.3}, more than 0.12",
                            demo.name,
                            span
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip EffectKnob envelope spans {:.3}, less than 0.18",
                            demo.name,
                            span
                        );
                    }
                }
            }
        }

        let lanes: Vec<&AutomationLane> = state
            .arrangement
            .rack_automation
            .iter()
            .chain(
                state
                    .arrangement
                    .tracks
                    .iter()
                    .flat_map(|track| track.automation.iter()),
            )
            .collect();
        let moving = lanes
            .iter()
            .filter(|lane| {
                !matches!(lane.target, AutomationTarget::Volume { .. })
                    && range(&lane.points) >= 0.20
            })
            .count();
        assert!(
            moving >= 4,
            "{} has only {moving} non-volume lanes with range >= 0.20",
            demo.name
        );
        let sweep = lanes.iter().any(|lane| {
            matches!(
                lane.target,
                AutomationTarget::GlobalSend { slot: 0, .. }
                    | AutomationTarget::RackEffectKnob { slot: 0, .. }
            ) && range(&lane.points) >= 0.25
        });
        assert!(
            sweep,
            "{} has no reverb/global-send sweep with range >= 0.25",
            demo.name
        );
    }
    assert_eq!(full_songs, 17, "expected seventeen full songs");
}

#[test]
fn dance_songs_end_every_drop_on_a_fill_or_turnaround() {
    let demos = songs();
    let pattern_at = |demo: &Demo, device: usize, bar: u32| -> (usize, Pattern) {
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(device, bar)
            .unwrap_or_else(|| panic!("{} lane {device} has no placement at bar {bar}", demo.name));
        let ClipRef::Bank(id) = placement.clip else {
            panic!("{} uses linked bank placements", demo.name);
        };
        let slot = PatternBank::index_of(id);
        let device = demo
            .state
            .devices
            .iter()
            .find(|candidate| candidate.number == device)
            .expect("a live device");
        (slot, *device.bank.get(slot))
    };
    let has_drum = |pattern: &Pattern, drums: &[Drum]| -> bool {
        pattern
            .iter()
            .any(|step| drums.iter().any(|drum| step.is_hit(*drum)))
    };
    let toms = [Drum::LowTom, Drum::MidTom, Drum::HighTom];
    let fill_drums = [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom];

    // Slow Acid: drop endings 47 and 119 play the tom fill, 79 the snare roll, and 127 the ending crash.
    let slow = &demos[0];
    assert_eq!(slow.name, "Slow Acid");
    for (bar, allowed, drums) in [
        (47u32, &[12usize][..], &toms[..]),
        (79, &[13usize][..], &[Drum::Snare][..]),
        (119, &[12usize][..], &toms[..]),
    ] {
        let (slot, pattern) = pattern_at(slow, 5, bar);
        assert!(
            allowed.contains(&slot),
            "Slow Acid drop-ending bar {bar} plays slot {slot}, not a fill"
        );
        assert!(
            has_drum(&pattern, drums),
            "Slow Acid drop-ending bar {bar} has no fill hits"
        );
    }
    let (slot, pattern) = pattern_at(slow, 5, 127);
    assert_eq!(slot, 15, "Slow Acid final bar plays the ending crash");
    assert!(
        has_drum(&pattern, &[Drum::Crash]),
        "Slow Acid final bar has no crash"
    );

    // Hard Techno Acid: drop endings 47 and 119 play the tom fill, 79 the snare roll, 127 the ending crash.
    let techno = &demos[1];
    assert_eq!(techno.name, "Hard Techno Acid");
    for (bar, allowed, drums) in [
        (47u32, &[12usize][..], &toms[..]),
        (79, &[13usize][..], &[Drum::Snare][..]),
        (119, &[12usize][..], &toms[..]),
    ] {
        let (slot, pattern) = pattern_at(techno, 3, bar);
        assert!(
            allowed.contains(&slot),
            "Hard Techno Acid drop-ending bar {bar} plays slot {slot}, not a fill"
        );
        assert!(
            has_drum(&pattern, drums),
            "Hard Techno Acid drop-ending bar {bar} has no fill hits"
        );
    }
    let (slot, pattern) = pattern_at(techno, 3, 127);
    assert_eq!(
        slot, 15,
        "Hard Techno Acid final bar plays the ending crash"
    );
    assert!(
        has_drum(&pattern, &[Drum::Crash]),
        "Hard Techno Acid final bar has no crash"
    );

    // Fast Acid: drop endings 47 and 151 play the tom fill, 79 the snare roll, 159 the ending crash.
    let fast = &demos[6];
    assert_eq!(fast.name, "Fast Acid");
    for (bar, allowed, drums) in [
        (47u32, &[12usize][..], &toms[..]),
        (79, &[13usize][..], &[Drum::Snare][..]),
        (151, &[12usize][..], &toms[..]),
    ] {
        let (slot, pattern) = pattern_at(fast, 3, bar);
        assert!(
            allowed.contains(&slot),
            "Fast Acid drop-ending bar {bar} plays slot {slot}, not a fill"
        );
        assert!(
            has_drum(&pattern, drums),
            "Fast Acid drop-ending bar {bar} has no fill hits"
        );
    }
    let (slot, pattern) = pattern_at(fast, 3, 159);
    assert_eq!(slot, 15, "Fast Acid final bar plays the ending crash");
    assert!(
        has_drum(&pattern, &[Drum::Crash]),
        "Fast Acid final bar has no crash"
    );

    // Feeling Love: both drops end on the tom fill and turnaround pairs on the disco drums.
    let love = &demos[7];
    assert_eq!(love.name, "Feeling Love");
    for bar in [46u32, 47, 94, 95] {
        let (slot, pattern) = pattern_at(love, 2, bar);
        assert!(
            matches!(slot, 12 | 7),
            "Feeling Love drop-ending bar {bar} plays slot {slot}, not a tom fill or turnaround"
        );
        assert!(
            has_drum(&pattern, &toms),
            "Feeling Love drop-ending bar {bar} has no tom fill"
        );
    }

    // Bookem: every drop ends on a CHOPPER roll build/fill pair, not the ordinary break re-edit.
    let bookem = &demos[9];
    assert_eq!(bookem.name, "Bookem");
    for (roll_bar, fill_bar) in [(46u32, 47u32), (78, 79), (134, 135)] {
        for (bar, allowed) in [(roll_bar, &[12usize, 14][..]), (fill_bar, &[7usize][..])] {
            let (slot, pattern) = pattern_at(bookem, 1, bar);
            assert!(
                allowed.contains(&slot),
                "Bookem drop-ending bar {bar} plays slot {slot}, not a roll build or tight fill"
            );
            assert!(
                pattern.note_count() <= 12,
                "Bookem drop-ending bar {bar} is the full break, not a fill"
            );
        }
    }

    // Tabla Trance: every drop ends on a dense dayan roll fill and a CHOPPER roll build/fill.
    let tabla = &demos[10];
    assert_eq!(tabla.name, "Tabla Trance");
    for (roll_bar, fill_bar) in [(46u32, 47u32), (78, 79), (118, 119)] {
        for (bar, allowed) in [(roll_bar, &[13usize][..]), (fill_bar, &[7usize][..])] {
            let (slot, pattern) = pattern_at(tabla, 2, bar);
            assert!(
                allowed.contains(&slot),
                "Tabla Trance drop-ending bar {bar} plays dayan slot {slot}, not a roll fill"
            );
            assert!(
                pattern.note_count() >= 11,
                "Tabla Trance drop-ending bar {bar} has no dense tabla roll"
            );
        }
        for bar in [roll_bar, fill_bar] {
            let (slot, pattern) = pattern_at(tabla, 6, bar);
            assert!(
                matches!(slot, 7 | 12),
                "Tabla Trance drop-ending bar {bar} plays break slot {slot}, not a roll build or fill"
            );
            assert!(
                pattern.note_count() <= 12,
                "Tabla Trance drop-ending bar {bar} is the full break, not a fill"
            );
        }
    }

    // Italo Rave: every drop ends on a tom push, snare roll or turnaround with extra percussion.
    let rave = &demos[11];
    assert_eq!(rave.name, "Italo Rave");
    for bar in [46u32, 47, 86, 87, 118, 119] {
        let (slot, pattern) = pattern_at(rave, 1, bar);
        assert!(
            matches!(slot, 7 | 10 | 11),
            "Italo Rave drop-ending bar {bar} plays slot {slot}, not a fill or turnaround"
        );
        assert!(
            has_drum(&pattern, &fill_drums),
            "Italo Rave drop-ending bar {bar} has no extra percussive activity"
        );
    }
}
