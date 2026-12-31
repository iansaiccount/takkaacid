//! The demo songs: all sixteen are full-rack arranged songs, built into the binary.
//!
//! This module is the facade: [`Demo`], [`songs`], [`seed`] and [`NEW_SONG`]. Each song is built in its own file
//! `src/demo/<song>.rs`, and the pattern, chord, device, mix, effect, automation and form builders they share live in
//! `src/demo/authoring.rs`.
//!
//! Each demo is a whole document — its machines, mix, effects, banks, timeline and automation — and
//! loading one replaces the rack and timeline from any face. Nothing here touches the disk: the
//! demos cannot be overwritten, and the card never lists them among the player's own files.
//!
//! Two of the acid lines are transcriptions of the published one-bar TB-303 references at
//! `acidvoice.com/midi_pattern_tb_303_x0xb0x.htm` (patterns 07 and 19), moved into this pitch model; the blues, rock and
//! funk lines are written here. They are in the spirit of those records, not copies of them.

use crate::persist::SavedState;

mod acid_jazz;
mod authoring;
mod blues;
mod bookem;
mod bristol_rain;
mod canon_in_d;
mod fast_acid;
mod feeling_love;
mod funk;
mod hard_techno;
mod italo_rave;
mod made_to_love;
mod rock;
mod slow_acid;
mod stay;
mod tabla_trance;
mod velvet_soul;

/// One demo: the name the card shows and the whole song it loads.
pub struct Demo {
    pub name: &'static str,
    pub state: SavedState,
}

impl Demo {
    /// Load this demo's document into `rack` and select the timeline source, so PLAY runs the arrangement this song
    /// was written for rather than each device's selected bank slot.
    pub fn load_into(&self, rack: &mut crate::device::Rack) {
        rack.replace_from_saved(&self.state);
        rack.song_runtime()
            .set_source(crate::song::PlaybackSource::Song);
    }
}

/// Every demo, in the order the card lists them.
pub fn songs() -> Vec<Demo> {
    vec![
        slow_acid::song(),
        hard_techno::song(),
        blues::song(),
        rock::song(),
        funk::song(),
        acid_jazz::song(),
        fast_acid::song(),
        feeling_love::song(),
        stay::song(),
        bookem::song(),
        tabla_trance::song(),
        italo_rave::song(),
        canon_in_d::song(),
        bristol_rain::song(),
        velvet_soul::song(),
        made_to_love::song(),
    ]
}

/// What a first run opens on: the single-303 starter, already carrying the name a new song starts with.
pub fn seed() -> SavedState {
    let mut state = crate::persist::new_song();
    state.song = Some(NEW_SONG.to_string());
    state
}

/// The name a demo carries once it has been adopted: it is not saved anywhere until the player renames it.
pub const NEW_SONG: &str = "New song";

#[cfg(test)]
mod tests {
    use super::acid_jazz::{acid_jazz_drums, acid_jazz_line, acid_jazz_progression};
    use super::authoring::patches;
    use super::authoring::*;
    use super::blues::{blues_drums, blues_line};
    use super::fast_acid::{fast_acid_drums, fast_acid_line, fast_acid_progression};
    use super::funk::{funk_drums, funk_line, funk_progression};
    use super::hard_techno::{hard_techno_drums, hard_techno_line};
    use super::rock::{rock_drums, rock_line, rock_progression};
    use super::slow_acid::{slow_acid_drums, slow_acid_line};
    use super::*;
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::device::{DeviceKind, Rack};
    use crate::effects::{EffectKind, Routing};
    use crate::knobs::Knob;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::delay::{Division, position_of};
    use acid_core::drums::Drum;
    use acid_core::pattern::{Grid, Note, Pattern, Step};
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, Pitch, step_midi};
    use acid_core::timing::{MAX_BPM, MIN_BPM};

    /// Every demo's sixteen patterns on its first machine, by slot.
    fn bank(demo: &Demo) -> Vec<Pattern> {
        (0..16)
            .map(|slot| *demo.state.devices[0].bank.get(slot))
            .collect()
    }

    /// How many drum voices `step` strikes.
    fn struck(step: &Step) -> usize {
        Drum::ALL.iter().filter(|drum| step.is_hit(**drum)).count()
    }

    /// Whether a bank pattern has at least one sound the machine of `kind` can play.
    fn pattern_audible(kind: DeviceKind, pattern: &Pattern) -> bool {
        match kind {
            DeviceKind::Acid | DeviceKind::Sampler => {
                pattern.iter().any(|step| step.on && step.audible())
            }
            DeviceKind::Drums => pattern.iter().any(|step| struck(step) > 0),
            DeviceKind::PolySampler
            | DeviceKind::Fm
            | DeviceKind::Junior
            | DeviceKind::Texzy
            | DeviceKind::RePlayer
            | DeviceKind::Chopper
            | DeviceKind::Ceazy
            | DeviceKind::Corgy => pattern.notes().any(Note::audible),
        }
    }

    #[test]
    fn there_are_sixteen_demos_in_order_and_no_two_share_a_name() {
        let demos = songs();
        assert_eq!(demos.len(), 16);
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
            ]
        );
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 16, "two demos share a name");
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
    fn all_sixteen_demos_are_full_racks() {
        let demos = songs();
        assert_eq!(demos.len(), 16, "the sixteen demos");
        assert_eq!(demos[7].name, "Feeling Love");
        assert_eq!(demos[15].name, "Made to Love");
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
    fn slow_acid_is_a_five_machine_acid_song_at_118_bpm() {
        let demo = &songs()[0];
        assert_eq!(demo.name, "Slow Acid");
        assert_eq!(demo.state.bpm, 118.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 260.3).abs() < 0.2,
            "128 bars at 118 BPM is about 4:20, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "SLOW ACID", None, None),
            (DeviceKind::Acid, "ACID ECHO", None, None),
            (DeviceKind::Junior, "AMBIENT PAD", None, Some("ROUND PAD")),
            (DeviceKind::Corgy, "ELECTRIC KEYS", None, Some("RHODES EP")),
            (DeviceKind::Drums, "SLOW DRUMS", Some("909"), None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} keeps the song's straight feel",
                index + 1
            );
            match kind {
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Slow Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]),
            "device 1 keeps the original Slow Acid patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        assert_eq!(demo.state.devices[1].knobs.waveform, 1);
        assert_eq!(demo.state.devices[1].knobs.tuning, 0.5);
        assert_ne!(
            demo.state.devices[0].knobs, demo.state.devices[1].knobs,
            "the second 303 has its own patch"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn slow_acid_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[0];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = slow_acid_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Slow Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = slow_acid_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Slow Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn slow_acid_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[0];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Slow Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 128-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        // Every bar carries every lane: no arranged bar is empty on any machine.
        for bar in 0..128u32 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each of the eleven sections.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 0),
            (48, 11),
            (56, 8),
            (64, 1),
            (80, 11),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 48-55 stays on the kick/half-time/sparse break textures, and the build 56-63 uses lifts
        // and rolls, so neither run is silent.
        for bar in 48..56u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 10 | 11 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 8 | 9 | 12 | 13),
                "build bar {bar} plays slot {slot}, not a lift or roll"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "build bar {bar} is silent"
            );
        }

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn slow_acid_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[0];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let am9 = chord_set(&[Pitch::A, Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let progression = [am9, fmaj7, dm9, em7];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..128u32 {
            let expected = if bar >= 126 {
                am9
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![am9, fmaj7, dm9, em7];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Am9, Fmaj7, Dm9 and Em7"
        );
        for bar in 126..128 {
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(am9),
                    "device {device} bar {bar} must resolve to Am9"
                );
            }
        }
    }

    #[test]
    fn slow_acid_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[0];
        let end_tick = 128 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Slow Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Slow Acid is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Slow Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Slow Acid has clip envelopes");
    }

    #[test]
    fn slow_acid_effects_are_on_and_fed() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "SLOW ACID"), (1, "ACID ECHO")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let keys = &devices[3].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0);
        let drums = &devices[4].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn slow_acid_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert_eq!(devices[2].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let keys = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "RHODES EP");
        assert_eq!(devices[3].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: keys.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn hard_techno_is_a_six_machine_techno_song_at_142_bpm() {
        let demo = &songs()[1];
        assert_eq!(demo.name, "Hard Techno Acid");
        assert_eq!(demo.state.bpm, 142.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.3).abs() < 0.2,
            "128 bars at 142 BPM is about 3:36, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "HARD ACID", None, None),
            (DeviceKind::Acid, "ACID SCREAM", None, None),
            (DeviceKind::Drums, "TECHNO DRUMS", Some("909"), None),
            (DeviceKind::Ceazy, "DARK ORGAN", None, Some("FULL ORGAN")),
            (DeviceKind::Junior, "DARK PAD", None, Some("DARK CHOIR")),
            (DeviceKind::Texzy, "SUB BASS", None, Some("SUB BASS")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} keeps the song's straight feel",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy => {
                    assert_eq!(device.texzy.patch.as_deref(), voice);
                    assert_eq!(
                        device.texzy.algo, 7,
                        "SUB BASS keeps its native ALGO 8, stored 0-based as 7"
                    );
                }
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Corgy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Hard Techno Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]),
            "device 1 keeps the original Hard Techno Acid patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        assert_eq!(demo.state.devices[1].knobs.waveform, 1);
        assert_eq!(demo.state.devices[1].knobs.tuning, 0.5);
        assert_ne!(
            demo.state.devices[0].knobs, demo.state.devices[1].knobs,
            "the second 303 has its own patch"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn hard_techno_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[1];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = hard_techno_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Hard Techno Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = hard_techno_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Hard Techno Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn hard_techno_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[1];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Hard Techno Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 128-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Hard Techno Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        // Section starts: the drums mark each of the eleven section starts (bar 56 is the late-breakdown change).
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 1),
            (48, 2),
            (56, 14),
            (64, 1),
            (80, 0),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }

        // The huge breakdown 48-63 strips to kick/rim and a long snare roll with no crash, no acid, and the
        // sub bass held across it.
        for bar in 48..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 2 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                !pattern.iter().any(|step| step.is_hit(Drum::Crash)),
                "breakdown bar {bar} has a crash"
            );
            assert!(
                pattern
                    .iter()
                    .any(|step| step.is_hit(Drum::Kick) || step.is_hit(Drum::Rim)),
                "breakdown bar {bar} has no kick/rim texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "breakdown bar {bar} has no sub bass"
            );
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_none()
                    && demo.state.arrangement.placement_at(2, bar).is_none(),
                "breakdown bar {bar} still carries an acid"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert_eq!(
                slot, 14,
                "late breakdown bar {bar} plays the long breakdown snare roll"
            );
            assert!(
                pattern.iter().any(|step| step.is_hit(Drum::Snare)),
                "late breakdown bar {bar} has no snare roll"
            );
        }

        // Drop 2 (64-79) is the massive return: every one of the six machines placed, a crash at 64 and a
        // snare roll ending at 79.
        for bar in 64..80u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "massive return bar {bar} is missing lane {device}"
                );
            }
        }
        let (crash_slot, crash_pattern) = slot_at(3, 64);
        assert_eq!(crash_slot, 1, "the massive return opens on the crash slot");
        assert!(
            crash_pattern.iter().any(|step| step.is_hit(Drum::Crash)),
            "the massive return bar 64 has no crash"
        );

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(3, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn hard_techno_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[1];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let cmaj7 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let progression = [em7, fmaj7, cmaj7, dm9];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Hard Techno Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..128u32 {
            let expected = if bar >= 126 {
                em7
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![em7, fmaj7, cmaj7, dm9];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Em7, Fmaj7, Cmaj7 and Dm9"
        );
        for bar in 126..128 {
            for device in [4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(em7),
                    "device {device} bar {bar} must resolve to Em7"
                );
            }
        }
    }

    #[test]
    fn hard_techno_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[1];
        let end_tick = 128 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Hard Techno Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Hard Techno Acid is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "rack lane {target:?} is too narrow for the breakdown sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Hard Techno Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Hard Techno Acid has clip envelopes");
    }

    #[test]
    fn hard_techno_effects_are_on_and_fed() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "HARD ACID"), (1, "ACID SCREAM")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let drums = &devices[2].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert_eq!(drums.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drums.slots[1].routing), Routing::Insert);
        assert!(drums.slots[1].on && drums.sends[1] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the reverb");
        let organ = &devices[3].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        let pad = &devices[4].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let sub = &devices[5].mix;
        assert_eq!(sub.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(sub.slots[0].routing), Routing::Insert);
        assert!(sub.slots[0].on && sub.sends[0] > 0.0);
        assert_eq!(sub.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(sub.slots[1].routing), Routing::Insert);
        assert!(sub.slots[1].on && sub.sends[1] > 0.0 && sub.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn hard_techno_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        let organ = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "FULL ORGAN");
        assert_eq!(devices[3].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        let pad = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "DARK CHOIR");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let sub = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(sub, "SUB BASS");
        assert_eq!(devices[5].texzy.bank, "texzy");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: sub.to_string(),
            },
            &[],
        ));
        let native = crate::texzy_patches::takka_voice("SUB BASS").expect("a built-in TEXZY voice");
        assert_eq!(devices[5].texzy.algo, native.algorithm);
        assert_eq!(devices[5].texzy.algo, 7);
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn blues_is_a_six_machine_blues_song_at_92_bpm() {
        let demo = &songs()[2];
        assert_eq!(demo.name, "Blues");
        assert_eq!(demo.state.bpm, 92.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 250.4).abs() < 0.2,
            "96 bars at 92 BPM is about 4:10, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "BLUES LEAD", None, None),
            (DeviceKind::Fm, "HARMONICA", None, Some("Harmonica")),
            (DeviceKind::Fm, "GUITAR", None, Some("Elec.Guit")),
            (DeviceKind::Corgy, "UPRIGHT BASS", None, Some("FRETLESS")),
            (DeviceKind::Drums, "BLUES DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "BLUES ORGAN", None, Some("SOFT ORGAN")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.35,
                "device {} shares the band's 0.35 swing",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Blues's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.3, 0.34, 0.36, 0.6, 0.3, 0.47]),
            "device 1 keeps the original Blues patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn blues_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[2];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = blues_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Blues A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = blues_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Blues drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn blues_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[2];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Blues uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 96-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Blues uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..96u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each of the eight 12-bar choruses.
        for (bar, slot) in [
            (0u32, 0usize),
            (12, 1),
            (24, 0),
            (36, 1),
            (48, 14),
            (60, 1),
            (72, 0),
            (84, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 48-59 keeps the organ-break brush and brush colours.
        for bar in 48..60u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 9 | 14),
                "breakdown bar {bar} plays slot {slot}, not the organ-break brush"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
        }
        // The harmonica solo 24-35 plays the B1-B8 solo bank.
        for bar in 24..36u32 {
            let (slot, _) = slot_at(2, bar);
            assert!(
                slot >= 8,
                "harmonica solo bar {bar} plays slot {slot}, not a solo slot"
            );
        }
        // Section-end bars 35/47/59/71/83/95 end on a fill or crash slot 12-15.
        for bar in [35u32, 47, 59, 71, 83, 95] {
            let (slot, _) = slot_at(5, bar);
            assert!(
                (12..=15).contains(&slot),
                "section-end bar {bar} plays slot {slot}, not a fill or crash"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 95);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn blues_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[2];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let a7 = chord_set(&[Pitch::A, Pitch::CSharp, Pitch::E, Pitch::G]);
        let d9 = chord_set(&[Pitch::D, Pitch::FSharp, Pitch::A, Pitch::C, Pitch::E]);
        let e7 = chord_set(&[Pitch::E, Pitch::GSharp, Pitch::B, Pitch::D]);
        let progression = [a7, d9, a7, a7, d9, d9, a7, a7, e7, d9, a7, e7];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Blues uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..96u32 {
            let expected = progression[bar as usize % progression.len()];
            for device in [3, 6] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![a7, d9, e7];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through A7, D9 and E7"
        );
        for device in [3, 6] {
            assert_eq!(
                placed(device, 95),
                Some(e7),
                "device {device} bar 95 must resolve to E7"
            );
        }
    }

    #[test]
    fn blues_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[2];
        let end_tick = 96 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Blues's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Blues is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Blues rack lane {target:?} is too narrow for the solo and breakdown sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Blues is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Blues has clip envelopes");
    }

    #[test]
    fn blues_effects_are_on_and_fed() {
        let demo = &songs()[2];
        let devices = &demo.state.devices;
        let acid = &devices[0].mix;
        assert_eq!(devices[0].name, "BLUES LEAD");
        assert_eq!(acid.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(acid.slots[0].routing), Routing::Insert);
        assert!(acid.slots[0].on && acid.sends[0] > 0.0);
        assert!(
            acid.global_sends[0] > 0.0 && acid.global_sends[1] > 0.0,
            "the acid feeds both rack sends"
        );
        let harmonica = &devices[1].mix;
        assert_eq!(devices[1].name, "HARMONICA");
        assert!(
            harmonica.global_sends[0] > 0.0 && harmonica.global_sends[1] > 0.0,
            "the harmonica feeds the reverb and delay sends"
        );
        let guitar = &devices[2].mix;
        assert_eq!(devices[2].name, "GUITAR");
        assert_eq!(guitar.slots[0].effect(), EffectKind::Drive);
        assert_eq!(
            Routing::from_index(guitar.slots[0].routing),
            Routing::Insert
        );
        assert!(guitar.slots[0].on && guitar.sends[0] > 0.0);
        assert!(
            guitar.global_sends[0] > 0.0 && guitar.global_sends[1] > 0.0,
            "the guitar feeds both rack sends"
        );
        let bass = &devices[3].mix;
        assert_eq!(devices[3].name, "UPRIGHT BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0 && bass.global_sends[0] > 0.0);
        let drums = &devices[4].mix;
        assert_eq!(devices[4].name, "BLUES DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let organ = &devices[5].mix;
        assert_eq!(devices[5].name, "BLUES ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn blues_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[2];
        let devices = &demo.state.devices;
        let harmonica = devices[1].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(harmonica, "Harmonica");
        assert_eq!(devices[1].fm.bank, "vrc2b");
        let harmonica_voice = crate::fm_banks::FmVoice {
            bank: devices[1].fm.bank.clone(),
            name: harmonica.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&harmonica_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&harmonica_voice), &[]);
        assert_eq!(identity, harmonica_voice);
        assert_eq!(devices[1].fm.algo, patch.algorithm);
        assert_eq!(devices[1].fm.algo, 2);
        let guitar = devices[2].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(guitar, "Elec.Guit");
        assert_eq!(devices[2].fm.bank, "vrc1a2");
        let guitar_voice = crate::fm_banks::FmVoice {
            bank: devices[2].fm.bank.clone(),
            name: guitar.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&guitar_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&guitar_voice), &[]);
        assert_eq!(identity, guitar_voice);
        assert_eq!(devices[2].fm.algo, patch.algorithm);
        assert_eq!(devices[2].fm.algo, 13);
        let bass = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(bass, "FRETLESS");
        assert_eq!(devices[3].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let organ = devices[5].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "SOFT ORGAN");
        assert_eq!(devices[5].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[5].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn rock_is_a_six_machine_rock_song_at_126_bpm() {
        let demo = &songs()[3];
        assert_eq!(demo.name, "Rock");
        assert_eq!(demo.state.bpm, 126.0);
        assert_eq!(demo.state.arrangement.end_bar(), 136);
        let seconds = 136.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 259.1).abs() < 0.2,
            "136 bars at 126 BPM is about 4:19, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "ROCK BASS", None, None),
            (DeviceKind::Fm, "RHYTHM GUITAR", None, Some("Elec.Guit")),
            (DeviceKind::Fm, "LEAD GUITAR", None, Some("Comp.Lead")),
            (DeviceKind::Drums, "ROCK DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "ROCK ORGAN", None, Some("WARM ORGAN")),
            (DeviceKind::Corgy, "ROCK KEYS", None, Some("SOLO PIANO")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} keeps the straight rock feel",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy
                | DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Rock's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.46, 0.26, 0.42, 0.52, 0.4, 0.44]),
            "device 1 keeps the original Rock patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn rock_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[3];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = rock_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Rock A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = rock_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[3];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Rock drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn rock_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[3];
        assert_eq!(demo.state.arrangement.end_bar(), 136);
        let mut covered = [0u32; 136];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 136);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Rock uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 136-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Rock uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..136u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each section change.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 8),
            (24, 9),
            (32, 1),
            (48, 8),
            (64, 9),
            (72, 1),
            (88, 14),
            (104, 11),
            (112, 1),
            (128, 0),
        ] {
            assert_eq!(
                slot_at(4, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The guitar solo 88-103 plays the B1-B8 solo bank.
        for bar in 88..104u32 {
            let (slot, _) = slot_at(3, bar);
            assert!(
                slot >= 8,
                "lead guitar solo bar {bar} plays slot {slot}, not a solo slot"
            );
        }
        // The bridge 104-111 keeps the half-time drums.
        for bar in 105..111u32 {
            let (slot, _) = slot_at(4, bar);
            assert_eq!(
                slot, 11,
                "bridge bar {bar} plays slot {slot}, not the half-time bridge"
            );
        }
        // Section-end bars 7/23/31/47/63/71/87/103/111/127 end on a fill or crash slot.
        for bar in [7u32, 23, 31, 47, 63, 71, 87, 103, 111, 127] {
            let (slot, _) = slot_at(4, bar);
            assert!(
                matches!(slot, 10 | 12 | 13),
                "section-end bar {bar} plays slot {slot}, not a fill or crash"
            );
        }
        let (final_slot, final_drums) = slot_at(4, 135);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn rock_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[3];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em = chord_set(&[Pitch::E, Pitch::G, Pitch::B]);
        let g = chord_set(&[Pitch::G, Pitch::B, Pitch::D]);
        let c = chord_set(&[Pitch::C, Pitch::E, Pitch::G]);
        let d = chord_set(&[Pitch::D, Pitch::FSharp, Pitch::A]);
        let am = chord_set(&[Pitch::A, Pitch::C, Pitch::E]);
        let b7 = chord_set(&[Pitch::B, Pitch::DSharp, Pitch::FSharp, Pitch::A]);
        let chord_sets = [em, g, c, d, am, b7];
        let progression = rock_progression();
        assert_eq!(progression.len(), 136);
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Rock uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        for (bar, &chord) in progression.iter().enumerate() {
            let expected = chord_sets[chord];
            for device in [2, 5, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
        }
        for (start, end) in [
            (0usize, 8usize),
            (8, 24),
            (24, 32),
            (32, 48),
            (48, 64),
            (64, 72),
            (72, 88),
            (88, 104),
            (104, 112),
            (112, 128),
            (128, 136),
        ] {
            let mut seen: Vec<u16> = progression[start..end]
                .iter()
                .map(|&chord| chord_sets[chord])
                .collect();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(
                seen.len(),
                4,
                "section {start}..{end} must use all four of its chord sets"
            );
        }
        for device in [2, 5, 6] {
            assert_eq!(
                placed(device, 135),
                Some(em),
                "device {device} bar 135 must resolve to Em"
            );
        }
    }

    #[test]
    fn rock_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[3];
        let end_tick = 136 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Rock's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Rock is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Rock rack lane {target:?} is too narrow for the section sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Rock is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 4 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Rock has clip envelopes");
    }

    #[test]
    fn rock_effects_are_on_and_fed() {
        let demo = &songs()[3];
        let devices = &demo.state.devices;
        let bass = &devices[0].mix;
        assert_eq!(devices[0].name, "ROCK BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert!(
            bass.global_sends[0] > 0.0 && bass.global_sends[1] > 0.0,
            "the bass feeds both rack sends"
        );
        let rhythm = &devices[1].mix;
        assert_eq!(devices[1].name, "RHYTHM GUITAR");
        assert_eq!(rhythm.slots[0].effect(), EffectKind::Drive);
        assert_eq!(
            Routing::from_index(rhythm.slots[0].routing),
            Routing::Insert
        );
        assert!(rhythm.slots[0].on && rhythm.sends[0] > 0.0);
        assert_eq!(rhythm.slots[1].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhythm.slots[1].routing),
            Routing::Insert
        );
        assert!(rhythm.slots[1].on && rhythm.sends[1] > 0.0);
        assert!(
            rhythm.global_sends[0] > 0.0 && rhythm.global_sends[1] > 0.0,
            "the rhythm guitar feeds both rack sends"
        );
        let lead = &devices[2].mix;
        assert_eq!(devices[2].name, "LEAD GUITAR");
        assert_eq!(lead.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Insert);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(
            lead.global_sends[0] > 0.0 && lead.global_sends[1] > 0.0,
            "the lead guitar feeds both rack sends"
        );
        let drums = &devices[3].mix;
        assert_eq!(devices[3].name, "ROCK DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let organ = &devices[4].mix;
        assert_eq!(devices[4].name, "ROCK ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        let keys = &devices[5].mix;
        assert_eq!(devices[5].name, "ROCK KEYS");
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(
            keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0,
            "the keys feed both rack sends"
        );

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn rock_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[3];
        let devices = &demo.state.devices;
        let rhythm = devices[1].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(rhythm, "Elec.Guit");
        assert_eq!(devices[1].fm.bank, "vrc1a2");
        let rhythm_voice = crate::fm_banks::FmVoice {
            bank: devices[1].fm.bank.clone(),
            name: rhythm.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&rhythm_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&rhythm_voice), &[]);
        assert_eq!(identity, rhythm_voice);
        assert_eq!(devices[1].fm.algo, patch.algorithm);
        assert_eq!(devices[1].fm.algo, 13);
        let lead = devices[2].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(lead, "Comp.Lead");
        assert_eq!(devices[2].fm.bank, "vrc1a2");
        let lead_voice = crate::fm_banks::FmVoice {
            bank: devices[2].fm.bank.clone(),
            name: lead.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&lead_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&lead_voice), &[]);
        assert_eq!(identity, lead_voice);
        assert_eq!(devices[2].fm.algo, patch.algorithm);
        assert_eq!(devices[2].fm.algo, 5);
        let organ = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(organ, "WARM ORGAN");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        let keys = devices[5].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "SOLO PIANO");
        assert_eq!(devices[5].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[5].corgy.bank.clone(),
                name: keys.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn funk_is_a_six_machine_funk_song_at_104_bpm() {
        let demo = &songs()[4];
        assert_eq!(demo.name, "Funk");
        assert_eq!(demo.state.bpm, 104.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 258.5).abs() < 0.2,
            "112 bars at 104 BPM is about 4:18, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "FUNK ACID", None, None),
            (DeviceKind::Corgy, "FUNK BASS", None, Some("SLAP BASS")),
            (DeviceKind::Drums, "FUNK DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Corgy, "RHODES", None, Some("RHODES EP")),
            (DeviceKind::Corgy, "HORNS", None, Some("BRASS STAB")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.12,
                "device {} shares the song's swing",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Funk's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.42, 0.58, 0.62, 0.34, 0.56, 0.88]),
            "device 1 keeps the original Funk patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn funk_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[4];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = funk_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Funk A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = funk_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Funk drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn funk_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[4];
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let mut covered = [0u32; 112];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 112);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Funk uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 112-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Funk uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..112u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each section change.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 8),
            (24, 1),
            (40, 11),
            (48, 0),
            (56, 8),
            (72, 1),
            (88, 5),
            (96, 1),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The percussion breakdown 40-47 plays the conga and percussion-break bank.
        for bar in 40..48u32 {
            let (slot, _) = slot_at(3, bar);
            assert!(
                matches!(slot, 10 | 11 | 14),
                "percussion breakdown bar {bar} plays slot {slot}"
            );
        }
        // The clav solo 48-55 plays the B-slot solo patterns.
        for bar in 48..56u32 {
            let (slot, _) = slot_at(4, bar);
            assert!(
                slot >= 8,
                "clav solo bar {bar} plays comping slot {slot}, not a solo pattern"
            );
        }
        // Section-end bars 7/23/39/47/55/71/87/95/111 end on a fill.
        for bar in [7u32, 23, 39, 47, 55, 71, 87, 95, 111] {
            let (slot, _) = slot_at(3, bar);
            assert!(
                matches!(slot, 12..=15),
                "section-end bar {bar} plays slot {slot}, not a fill"
            );
        }
        let (final_slot, final_drums) = slot_at(3, 111);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn funk_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[4];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em9 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp]);
        let a13 = chord_set(&[
            Pitch::A,
            Pitch::CSharp,
            Pitch::E,
            Pitch::G,
            Pitch::B,
            Pitch::FSharp,
        ]);
        let dmaj9 = chord_set(&[Pitch::D, Pitch::FSharp, Pitch::A, Pitch::CSharp, Pitch::E]);
        let b7s9 = chord_set(&[Pitch::B, Pitch::DSharp, Pitch::FSharp, Pitch::A, Pitch::D]);
        let chord_sets = [em9, a13, dmaj9, b7s9];
        let progression = funk_progression();
        assert_eq!(progression.len(), 112);
        assert_eq!(&progression[..8], &[0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(progression[111], 0, "the final bar resolves to Em9");
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Funk uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        for (bar, &chord) in progression.iter().enumerate() {
            let expected = chord_sets[chord];
            for device in [4, 5, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
        }
        for set in chord_sets {
            assert!(
                progression.iter().any(|&chord| chord_sets[chord] == set),
                "a chord set is missing from the progression"
            );
        }
        for device in [4, 5, 6] {
            assert_eq!(
                placed(device, 111),
                Some(em9),
                "device {device} bar 111 must resolve to Em9"
            );
        }
    }

    #[test]
    fn funk_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[4];
        let end_tick = 112 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Funk's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Funk is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Funk rack lane {target:?} is too narrow for the section sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Funk is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Funk has clip envelopes");
    }

    #[test]
    fn funk_effects_are_on_and_fed() {
        let demo = &songs()[4];
        let devices = &demo.state.devices;
        let acid = &devices[0].mix;
        assert_eq!(devices[0].name, "FUNK ACID");
        assert_eq!(acid.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(acid.slots[0].routing), Routing::Insert);
        assert!(acid.slots[0].on && acid.sends[0] > 0.0);
        assert!(
            acid.global_sends[0] > 0.0 && acid.global_sends[1] > 0.0,
            "the acid feeds both rack sends"
        );
        let bass = &devices[1].mix;
        assert_eq!(devices[1].name, "FUNK BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert!(
            bass.global_sends[0] > 0.0 && bass.global_sends[1] > 0.0,
            "the bass feeds both rack sends"
        );
        let drums = &devices[2].mix;
        assert_eq!(devices[2].name, "FUNK DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let clav = &devices[3].mix;
        assert_eq!(devices[3].name, "CLAVINET");
        assert_eq!(clav.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(Routing::from_index(clav.slots[0].routing), Routing::Insert);
        assert!(clav.slots[0].on && clav.sends[0] > 0.0);
        assert_eq!(clav.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(clav.slots[1].routing), Routing::Insert);
        assert!(clav.slots[1].on && clav.sends[1] > 0.0);
        assert!(
            clav.global_sends[0] > 0.0 && clav.global_sends[1] > 0.0,
            "the clavinet feeds both rack sends"
        );
        let rhodes = &devices[4].mix;
        assert_eq!(devices[4].name, "RHODES");
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0);
        assert!(
            rhodes.global_sends[0] > 0.0 && rhodes.global_sends[1] > 0.0,
            "the Rhodes feeds both rack sends"
        );
        let horns = &devices[5].mix;
        assert_eq!(devices[5].name, "HORNS");
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed both rack sends"
        );

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn funk_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[4];
        let devices = &demo.state.devices;
        let bass = devices[1].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(bass, "SLAP BASS");
        assert_eq!(devices[1].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[1].corgy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let clav = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert_eq!(devices[3].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));
        let rhodes = devices[4].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(rhodes, "RHODES EP");
        assert_eq!(devices[4].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[4].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let horns = devices[5].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(horns, "BRASS STAB");
        assert_eq!(devices[5].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[5].corgy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn acid_jazz_is_a_six_machine_jazz_song_at_140_bpm() {
        let demo = &songs()[5];
        assert_eq!(demo.name, "Acid Jazz");
        assert_eq!(demo.state.bpm, 140.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 192.0).abs() < 0.2,
            "112 bars at 140 BPM is about 3:12, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "JAZZ ACID", None, None),
            (DeviceKind::Corgy, "JAZZ PIANO", None, Some("SOLO PIANO")),
            (DeviceKind::Corgy, "TENOR SAX", None, Some("TENOR SAX")),
            (DeviceKind::Corgy, "JAZZ BASS", None, Some("FRETLESS")),
            (DeviceKind::Drums, "JAZZ DRUMS", Some("Acoustic"), None),
            (DeviceKind::Corgy, "VIBES", None, Some("VIBES")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} leaves the shuffle knob at zero: the triplets are the swing",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Acid Jazz's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.5, 0.45, 0.55, 0.7, 0.4, 0.46]),
            "device 1 keeps the original Acid Jazz patch with A440 tuning"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is normalised to A440"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn acid_jazz_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[5];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::EighthTriplet,
                    "{} slot {} is off the song's triplet grid",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.len(),
                    12,
                    "{} slot {} is not a twelve-step triplet bar",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = acid_jazz_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Acid Jazz A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = acid_jazz_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Acid Jazz drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn acid_jazz_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[5];
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let mut covered = [0u32; 112];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 112);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Acid Jazz uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 112-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Acid Jazz uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..112u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each section change.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 8),
            (24, 8),
            (40, 9),
            (56, 8),
            (72, 11),
            (80, 8),
            (88, 8),
            (104, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 72-79 is brushes and a break.
        for bar in 72..80u32 {
            let (slot, _) = slot_at(5, bar);
            assert!(
                matches!(slot, 9 | 11 | 13),
                "breakdown bar {bar} plays slot {slot}"
            );
        }
        // Section-end bars 7/23/39/55/71/79/87/103/111 end on a fill or crash.
        for bar in [7u32, 23, 39, 55, 71, 79, 87, 103, 111] {
            let (slot, _) = slot_at(5, bar);
            assert!(
                matches!(slot, 12..=15),
                "section-end bar {bar} plays slot {slot}, not a fill"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 111);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn acid_jazz_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[5];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let am9 = chord_set(&[Pitch::A, Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let d13 = chord_set(&[
            Pitch::D,
            Pitch::FSharp,
            Pitch::A,
            Pitch::C,
            Pitch::E,
            Pitch::B,
        ]);
        let gmaj9 = chord_set(&[Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp, Pitch::A]);
        let cmaj9 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let bm7b5 = chord_set(&[Pitch::B, Pitch::D, Pitch::F, Pitch::A]);
        let e7b9 = chord_set(&[Pitch::E, Pitch::GSharp, Pitch::B, Pitch::D, Pitch::F]);
        let chord_sets = [am9, d13, gmaj9, cmaj9, fmaj7, bm7b5, e7b9, am9];
        let progression = acid_jazz_progression();
        assert_eq!(progression.len(), 112);
        assert_eq!(&progression[..8], &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(progression[111], 7, "the final bar resolves to Am9");
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Acid Jazz uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        for (bar, &chord) in progression.iter().enumerate() {
            let expected = chord_sets[chord];
            for device in [2, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            assert_eq!(
                placed(2, bar as u32),
                placed(6, bar as u32),
                "piano and vibes disagree at bar {bar}"
            );
        }
        for (chord, set) in chord_sets.iter().enumerate() {
            assert!(
                progression
                    .iter()
                    .any(|&bar_chord| chord_sets[bar_chord] == *set),
                "chord {chord} is missing from the progression"
            );
        }
        for device in [2, 6] {
            assert_eq!(
                placed(device, 111),
                Some(am9),
                "device {device} bar 111 must resolve to Am9"
            );
        }
    }

    #[test]
    fn acid_jazz_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[5];
        let end_tick = 112 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Acid Jazz's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Acid Jazz is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Acid Jazz rack lane {target:?} is too narrow for the section sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Acid Jazz is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Acid Jazz has clip envelopes");
    }

    #[test]
    fn acid_jazz_effects_are_on_and_fed() {
        let demo = &songs()[5];
        let devices = &demo.state.devices;
        let acid = &devices[0].mix;
        assert_eq!(devices[0].name, "JAZZ ACID");
        assert_eq!(acid.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(acid.slots[0].routing), Routing::Insert);
        assert!(acid.slots[0].on && acid.sends[0] > 0.0);
        assert!(
            acid.global_sends[0] > 0.0 && acid.global_sends[1] > 0.0,
            "the acid feeds both rack sends"
        );
        let piano = &devices[1].mix;
        assert_eq!(devices[1].name, "JAZZ PIANO");
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0,
            "the piano feeds both rack sends"
        );
        let sax = &devices[2].mix;
        assert_eq!(devices[2].name, "TENOR SAX");
        assert!(
            sax.global_sends[0] > 0.0 && sax.global_sends[1] > 0.0,
            "the sax feeds the rack reverb and delay"
        );
        let bass = &devices[3].mix;
        assert_eq!(devices[3].name, "JAZZ BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert!(
            bass.global_sends[0] > 0.0 && bass.global_sends[1] > 0.0,
            "the bass feeds both rack sends"
        );
        let drums = &devices[4].mix;
        assert_eq!(devices[4].name, "JAZZ DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let vibes = &devices[5].mix;
        assert_eq!(devices[5].name, "VIBES");
        assert_eq!(vibes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(vibes.slots[0].routing), Routing::Insert);
        assert!(vibes.slots[0].on && vibes.sends[0] > 0.0);
        assert!(
            vibes.global_sends[0] > 0.0 && vibes.global_sends[1] > 0.0,
            "the vibes feed both rack sends"
        );
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn acid_jazz_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[5];
        let devices = &demo.state.devices;
        for (index, name) in [
            (1usize, "SOLO PIANO"),
            (2, "TENOR SAX"),
            (3, "FRETLESS"),
            (5, "VIBES"),
        ] {
            let patch = devices[index]
                .corgy
                .patch
                .as_deref()
                .expect("a Corgy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].corgy.bank, "corgy");
            assert!(crate::corgy_banks::has_voice(
                &crate::corgy_banks::CorgyVoice {
                    bank: devices[index].corgy.bank.clone(),
                    name: patch.to_string(),
                },
                &[],
            ));
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn fast_acid_is_a_six_machine_trance_song_at_152_bpm() {
        let demo = &songs()[6];
        assert_eq!(demo.name, "Fast Acid");
        assert_eq!(demo.state.bpm, 152.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 252.6).abs() < 0.2,
            "160 bars at 152 BPM is about 4:13, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "FAST ACID", None, None),
            (DeviceKind::Acid, "FAST COUNTER", None, None),
            (DeviceKind::Drums, "FAST DRUMS", Some("909"), None),
            (DeviceKind::Texzy, "TRANCE STABS", None, Some("DIGI PLUCK")),
            (DeviceKind::Junior, "TRANCE PAD", None, Some("PULSE PAD")),
            (DeviceKind::Ceazy, "TRANCE ORGAN", None, Some("SOFT ORGAN")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} leaves the shuffle knob at zero: the 32nd grid is the roll",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Texzy => assert_eq!(device.texzy.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Fm
                | DeviceKind::Corgy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Fast Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.28, 0.82, 0.8, 0.6, 0.58, 0.86]),
            "device 1 keeps the original Fast Acid patch with A440 tuning"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original 0.35 tuning is normalised to A440"
        );
        assert_eq!(
            demo.state.devices[1].knobs.tuning, 0.5,
            "the second 303 is tuned to A440 too"
        );
        assert_eq!(
            demo.state.devices[0].bank.get(0).grid,
            Grid::ThirtySecond,
            "the song runs on the 32nd grid"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn fast_acid_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[6];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::ThirtySecond,
                    "{} slot {} is off the song's 32nd grid",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.len(),
                    32,
                    "{} slot {} is not a thirty-two-step bar",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = fast_acid_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Fast Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = fast_acid_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Fast Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn fast_acid_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[6];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Fast Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 160-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Fast Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..160u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each section change.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 1),
            (48, 11),
            (56, 8),
            (64, 1),
            (80, 0),
            (96, 11),
            (112, 8),
            (120, 1),
            (152, 0),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }

        // Breakdowns 48-55 and 96-111 stay off the crash.
        for bar in 48..56u32 {
            let (_, pattern) = slot_at(3, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Crash)),
                "breakdown bar {bar} has a crash"
            );
        }
        for bar in 96..112u32 {
            let (_, pattern) = slot_at(3, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Crash)),
                "bridge bar {bar} has a crash"
            );
        }

        // Drop endings: bars 47, 79 and 151 play a tom or snare fill.
        let tom_or_snare = [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom];
        for bar in [47u32, 79, 151] {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom or snare fill"
            );
            assert!(
                pattern
                    .iter()
                    .any(|step| { tom_or_snare.iter().any(|drum| step.is_hit(*drum)) }),
                "drop-ending bar {bar} has no tom or snare"
            );
        }

        // The final drop 120-151 layers all six lanes.
        for bar in 120..152u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "final drop bar {bar} leaves lane {device} silent"
                );
            }
        }
        let (final_slot, final_drums) = slot_at(3, 159);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn fast_acid_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[6];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em9 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp]);
        let cmaj7 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let g6 = chord_set(&[Pitch::G, Pitch::B, Pitch::D, Pitch::E]);
        let dsus4 = chord_set(&[Pitch::D, Pitch::G, Pitch::A]);
        let chord_sets = [em9, cmaj7, g6, dsus4];
        let progression = fast_acid_progression();
        assert_eq!(progression.len(), 160);
        assert_eq!(&progression[..4], &[0, 1, 2, 3]);
        for (bar, &chord) in progression.iter().enumerate().take(158) {
            assert_eq!(chord, bar % 4, "bar {bar} leaves the cycle");
        }
        assert_eq!(progression[158], 0, "bar 158 resolves to Em9");
        assert_eq!(progression[159], 0, "the final bar resolves to Em9");
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Fast Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        for (bar, &chord) in progression.iter().enumerate() {
            let expected = chord_sets[chord];
            for device in [4, 5, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            assert_eq!(
                placed(4, bar as u32),
                placed(5, bar as u32),
                "stabs and pad disagree at bar {bar}"
            );
            assert_eq!(
                placed(5, bar as u32),
                placed(6, bar as u32),
                "pad and organ disagree at bar {bar}"
            );
        }
        for (chord, set) in chord_sets.iter().enumerate() {
            assert!(
                progression
                    .iter()
                    .any(|&bar_chord| chord_sets[bar_chord] == *set),
                "chord {chord} is missing from the progression"
            );
        }
        for bar in 158..160u32 {
            for device in [4, 5, 6] {
                assert_eq!(
                    placed(device, bar),
                    Some(em9),
                    "device {device} bar {bar} must resolve to Em9"
                );
            }
        }
    }

    #[test]
    fn fast_acid_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[6];
        let end_tick = 160 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Fast Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Fast Acid is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Fast Acid rack lane {target:?} is too narrow for the section sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Fast Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Fast Acid has clip envelopes");
    }

    #[test]
    fn fast_acid_effects_are_on_and_fed() {
        let demo = &songs()[6];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "FAST ACID"), (1, "FAST COUNTER")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let drums = &devices[2].mix;
        assert_eq!(devices[2].name, "FAST DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert_eq!(drums.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drums.slots[1].routing), Routing::Insert);
        assert!(drums.slots[1].on && drums.sends[1] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the reverb");
        let stabs = &devices[3].mix;
        assert_eq!(devices[3].name, "TRANCE STABS");
        assert_eq!(stabs.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(stabs.slots[0].routing), Routing::Insert);
        assert!(stabs.slots[0].on && stabs.sends[0] > 0.0);
        assert_eq!(stabs.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(stabs.slots[1].routing), Routing::Insert);
        assert!(stabs.slots[1].on && stabs.sends[1] > 0.0);
        assert!(
            stabs.global_sends[0] > 0.0 && stabs.global_sends[1] > 0.0,
            "the stabs feed both rack sends"
        );
        let pad = &devices[4].mix;
        assert_eq!(devices[4].name, "TRANCE PAD");
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let organ = &devices[5].mix;
        assert_eq!(devices[5].name, "TRANCE ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn fast_acid_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[6];
        let devices = &demo.state.devices;
        let stabs = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(stabs, "DIGI PLUCK");
        assert_eq!(devices[3].texzy.bank, "texzy");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: stabs.to_string(),
            },
            &[],
        ));
        let native =
            crate::texzy_patches::takka_voice("DIGI PLUCK").expect("a built-in TEXZY voice");
        assert_eq!(devices[3].texzy.algo, native.algorithm);
        let pad = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "PULSE PAD");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let organ = devices[5].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "SOFT ORGAN");
        assert_eq!(devices[5].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[5].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn feeling_love_is_a_five_machine_full_length_song() {
        let demo = &songs()[7];
        assert_eq!(demo.name, "Feeling Love");
        assert_eq!(demo.state.bpm, 126.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 304.8).abs() < 0.2,
            "160 bars at 126 BPM is about 5:05, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "BASS PULSE", None),
            (DeviceKind::Drums, "DISCO DRUMS", Some("909")),
            (DeviceKind::Junior, "STRING PAD", None),
            (DeviceKind::Texzy, "GLASS ARP", None),
            (DeviceKind::Ceazy, "ORGAN STAB", None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn feeling_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[7];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn feeling_love_arrangement_uses_linked_audible_bank_slots() {
        let demo = &songs()[7];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Feeling Love uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 160-bar form must have a placement sounding"
        );

        // Breakdown 1 is the drums' kick-only bar: no other voice is struck on bars 64-71.
        for bar in 64..72 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the first breakdown");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| {
                    Drum::ALL
                        .iter()
                        .all(|drum| *drum == Drum::Kick || !step.is_hit(*drum))
                }),
                "bar {bar} of the first breakdown has a drum voice besides the kick"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
        }

        // Breakdown 2 drops the kick entirely, while the Chorus 2 drop has all five lanes and the full kit.
        for bar in 96..104 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the second breakdown sparsely");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the second breakdown still has a kick"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "bar {bar} of the second breakdown is silent"
            );
        }
        for bar in 80..96 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of bar {bar} of the drop"
                );
            }
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the drop");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().any(|step| {
                    Drum::ALL
                        .iter()
                        .any(|drum| *drum != Drum::Kick && step.is_hit(*drum))
                }),
                "bar {bar} of the drop has only a kick"
            );
        }

        // The final bar holds a C-minor-7 chord in the string pad and ends on the crash drum groove.
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(3, 159)
            .expect("strings hold the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let strings = *demo.state.devices[2].bank.get(PatternBank::index_of(id));
        let notes: Vec<&Note> = strings.notes().collect();
        assert!(!notes.is_empty(), "the final string chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final string chord is not held across the bar"
        );
        assert!(
            notes.iter().all(|note| matches!(
                note.pitch,
                Pitch::C | Pitch::DSharp | Pitch::G | Pitch::ASharp
            )),
            "the final string chord is not C minor 7"
        );
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(2, 159)
            .expect("drums close the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let drums = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn feeling_love_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[7];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let cm7 = chord_set(&[Pitch::C, Pitch::DSharp, Pitch::G, Pitch::ASharp]);
        let fm7 = chord_set(&[Pitch::F, Pitch::GSharp, Pitch::C, Pitch::DSharp]);
        let bb7 = chord_set(&[Pitch::ASharp, Pitch::D, Pitch::F, Pitch::GSharp]);
        let eb = chord_set(&[Pitch::DSharp, Pitch::G, Pitch::ASharp, Pitch::D]);
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Feeling Love uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..160u32 {
            let (Some(strings), Some(arp), Some(organ)) =
                (placed(3, bar), placed(4, bar), placed(5, bar))
            else {
                continue;
            };
            assert_eq!(
                strings, arp,
                "bar {bar}: strings and arp disagree on the chord"
            );
            assert_eq!(
                strings, organ,
                "bar {bar}: strings and organ disagree on the chord"
            );
            if !seen.contains(&strings) {
                seen.push(strings);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![cm7, fm7, bb7, eb];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Cm7, Fm7, Bb7 and Eb"
        );
        for bar in 158..160 {
            for device in [3, 4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(cm7),
                    "device {device} bar {bar} must resolve to Cm7"
                );
            }
        }
    }

    #[test]
    fn feeling_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[7];
        let end_tick = 160 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Feeling Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Feeling Love is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Feeling Love is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 2 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Feeling Love has clip envelopes");
    }

    #[test]
    fn feeling_love_effects_are_on_and_fed() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let drive = &devices[0].mix;
        assert_eq!(drive.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drive.slots[0].routing), Routing::Insert);
        assert!(drive.slots[0].on && drive.sends[0] > 0.0);
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let strings = &devices[2].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0 && strings.global_sends[0] > 0.0);
        let arp = &devices[3].mix;
        assert_eq!(arp.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(arp.slots[0].routing), Routing::Send);
        assert!(arp.slots[0].on && arp.sends[0] > 0.0);
        assert!(arp.global_sends[0] > 0.0 && arp.global_sends[1] > 0.0);
        let organ = &devices[4].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn feeling_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let arp = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: arp.to_string(),
            },
            &[],
        ));
        let organ = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn stay_is_a_five_machine_full_song_at_104_bpm() {
        let demo = &songs()[8];
        assert_eq!(demo.name, "Stay");
        assert_eq!(demo.state.bpm, 104.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 221.5).abs() < 0.3,
            "96 bars at 104 BPM is about 3:42, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Junior, "FUNK BASS", None, Some("FUNK BASS")),
            (DeviceKind::Drums, "FUNKY DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Corgy, "RHODES", None, Some("RHODES EP")),
            (DeviceKind::Texzy, "HORN SECTION", None, Some("HORN FM")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn stay_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[8];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn stay_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[8];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Stay uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Stay's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };
        let drum_voices = |pattern: &Pattern| -> usize {
            Drum::ALL
                .iter()
                .filter(|drum| pattern.iter().any(|step| step.is_hit(**drum)))
                .count()
        };

        // Breakdown 1 thins the kit to kick and closed hat.
        for bar in 48..56 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| Drum::ALL.iter().all(|drum| {
                    matches!(drum, Drum::Kick | Drum::ClosedHat) || !step.is_hit(*drum)
                })),
                "bar {bar} of Breakdown 1 has a drum voice besides kick and hat"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
            assert!(drum_voices(&pattern) <= 2);
        }
        // Breakdown 2 / Bridge is half-time (kick only on 1 and 3) then a kickless sparse bar.
        for bar in 80..84 {
            let pattern = pattern_at(2, bar);
            let mut kicked = false;
            for (at, step) in pattern.steps.iter().enumerate() {
                if step.is_hit(Drum::Kick) {
                    kicked = true;
                    assert!(
                        at == 0 || at == 8,
                        "half-time kick at step {at} in bar {bar}"
                    );
                }
            }
            assert!(kicked, "bar {bar} of the bridge lost its half-time kick");
        }
        for bar in 84..88 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the sparse bridge still has a kick"
            );
            assert!(pattern.iter().any(|step| struck(step) > 0));
        }
        // The choruses are full: every lane is placed and the kit has more than the breakdown's thin pair.
        for bar in [32..48, 64..80].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
            let pattern = pattern_at(2, bar);
            assert!(
                drum_voices(&pattern) >= 3,
                "chorus bar {bar} has only {} drum voices",
                drum_voices(&pattern)
            );
        }
        // Builds rise: the automation opens the master and the bass tone from the start to the end of each build.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for build_start in [24, 56] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + 7) * TICKS_PER_BAR;
            let master = value_at(AutomationTarget::Master, start);
            let master_end = value_at(AutomationTarget::Master, end);
            assert!(
                master_end > master,
                "build at bar {build_start} does not raise the master ({master:.2} -> {master_end:.2})"
            );
            let tone_target = AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            };
            let tone = value_at(tone_target, start);
            let tone_end = value_at(tone_target, end);
            assert!(
                tone_end > tone,
                "build at bar {build_start} does not open the bass tone"
            );
        }

        // The final bar resolves on the held Bm chord over the E pedal, with the closing crash, and ends at bar 96.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let rhodes = pattern_at(4, 95);
        let notes: Vec<&Note> = rhodes.notes().collect();
        assert!(!notes.is_empty(), "the final Rhodes chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final Rhodes chord is not held across the bar"
        );
        for pitch in [Pitch::B, Pitch::D, Pitch::FSharp] {
            assert!(
                notes.iter().any(|note| note.pitch == pitch),
                "the final Rhodes chord is missing {pitch:?}"
            );
        }
        let bass = pattern_at(1, 95);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E pedal under the Bm chord"
        );
        let drums = pattern_at(2, 95);
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn stay_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[8];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: 5,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1..=4 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Stay lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Stay's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Stay is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Stay is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 2 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 2, "Stay has clip envelopes");
    }

    #[test]
    fn stay_effects_are_on_and_fed() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = &devices[0].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let clav = &devices[2].mix;
        assert_eq!(clav.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(Routing::from_index(clav.slots[0].routing), Routing::Insert);
        assert!(clav.slots[0].on && clav.sends[0] > 0.0 && clav.global_sends[0] > 0.0);
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0 && rhodes.global_sends[0] > 0.0);
        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn stay_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = devices[0].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[0].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let clav = devices[2].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[2].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }

    #[test]
    fn bookem_is_a_five_machine_atmospheric_dnb_song_at_174_bpm() {
        let demo = &songs()[9];
        assert_eq!(demo.name, "Bookem");
        assert_eq!(demo.state.bpm, 174.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 220.7).abs() < 0.5,
            "160 bars at 174 BPM is about 3:41, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Chopper, "ATMOS BREAKS", None),
            (DeviceKind::Texzy, "DEEP BASS", Some("SUB BASS")),
            (DeviceKind::Junior, "ATMOS PAD", Some("ROUND PAD")),
            (DeviceKind::Corgy, "RHODES", Some("RHODES EP")),
            (DeviceKind::Ceazy, "LEAD", Some("VIBE LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);

        let chopper = &demo.state.devices[0].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("dnb-174"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("dnb-174")
            .expect("dnb-174 is a shipped Jungle/DnB factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.617).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("dnb-174"), Some("Jungle/DnB"));
    }

    #[test]
    fn bookem_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[9];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Chopper) {
                    let notes: Vec<&Note> = pattern.notes().collect();
                    assert!(
                        !notes.is_empty(),
                        "{} slot {} has no slice",
                        device.name,
                        slot
                    );
                    for note in notes {
                        let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (36..=51).contains(&midi),
                            "{} slot {} triggers MIDI {midi}, outside the 16 break slices",
                            device.name,
                            slot
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn bookem_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[9];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Bookem uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Bookem's 160-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: the filtered break and pad carry the opening, with sparse Rhodes from bar 4 and no lead yet.
        for bar in 0..8 {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of intro bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(3, bar).is_some(),
                "pad drops out of intro bar {bar}"
            );
        }
        for bar in 0..24 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "lead enters before Build 1 at bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_some() || bar < 4,
                "Rhodes enters after the first four intro bars at bar {bar}"
            );
        }

        // Breakdowns thin the break to sparse slice patterns while the other voices carry.
        for bar in (48..56).chain(96..104) {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of breakdown bar {bar}"
            );
            let break_pattern = pattern_at(1, bar);
            assert!(
                break_pattern.note_count() <= 8,
                "breakdown bar {bar} has {} slice hits, not a thin break",
                break_pattern.note_count()
            );
        }

        // Choruses and drops are full: all five lanes placed.
        for bar in [32..48, 64..80, 120..136].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }

        // Builds rise: master and the break's cutoff both open from the first bar of each build to its last.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (56, 8), (104, 16)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 1,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: all five lanes sound and resolve on Em.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 159).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let em_pitches = [Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp];
        for device in [3, 4] {
            let chord = pattern_at(device, 159);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| em_pitches.contains(&note.pitch)),
                "lane {device}'s final chord is outside E minor"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::E),
                "lane {device}'s final chord has no E"
            );
        }
        let bass = pattern_at(2, 159);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E resolve"
        );
        let lead = pattern_at(5, 159);
        assert!(
            lead.notes().all(|note| note.pitch == Pitch::E),
            "the final lead phrase does not resolve on E"
        );
        assert!(
            pattern_at(1, 159).notes().next().is_some(),
            "the final break bar is empty"
        );
    }

    #[test]
    fn bookem_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[9];
        let end_tick = 160 * TICKS_PER_BAR;
        assert_eq!(end_tick, 15360);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device >= 3 {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared tone",
                    track.device
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Bookem's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Bookem is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Bookem is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the break track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Bookem has clip envelopes");
    }

    #[test]
    fn bookem_effects_are_on_and_fed() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let chopper = &devices[0].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break has a light room send"
        );
        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0);
        assert!(pad.global_sends[0] >= 0.5, "the pad sends a large reverb");
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0);
        assert!(rhodes.global_sends[0] > 0.0 && rhodes.global_sends[1] > 0.0);
        let lead = &devices[4].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(lead.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn bookem_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let bass = devices[1].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "SUB BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[1].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(rhodes, "RHODES EP");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let lead = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(lead, "VIBE LEAD");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: lead.to_string(),
            },
            &[],
        ));
        assert!(crate::break_banks::is_factory_break_name("dnb-174"));
        assert!(crate::break_banks::find_factory_break("dnb-174").is_some());
        assert_eq!(devices[0].chopper.break_name.as_deref(), Some("dnb-174"));
    }

    #[test]
    fn bookem_deep_bass_keeps_sub_bass_algo_eight_after_load() {
        let demo = &songs()[9];
        assert_eq!(
            demo.state.devices[1].texzy.patch.as_deref(),
            Some("SUB BASS")
        );
        assert_eq!(
            demo.state.devices[1].texzy.algo, 7,
            "SUB BASS is ALGO 8, stored 0-based as 7"
        );
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        let state = &rack.devices()[1].state;
        assert!(crate::texzy_banks::fill_if_silent_with(state, &[]));
        assert_eq!(
            state.texzy_algo(),
            7,
            "the saved ALGO 8 selector (index 7, painted 08) overrides the SUB BASS patch"
        );
        assert_eq!(
            crate::ui::stepper::number_text(usize::from(state.texzy_algo())),
            "08",
            "Bookem's bass paints ALGO 08"
        );
        assert_eq!(state.texzy_patch().expect("SUB BASS resolves").algorithm, 7);
    }

    #[test]
    fn tabla_trance_is_a_six_machine_indian_fusion_song_at_132_bpm() {
        let demo = &songs()[10];
        assert_eq!(demo.name, "Tabla Trance");
        assert_eq!(demo.state.bpm, 132.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 232.7).abs() < 0.5,
            "128 bars at 132 BPM is about 3:53, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Corgy, "TABLA BAY", Some("TABLA BAY")),
            (DeviceKind::Corgy, "TABLA DAY", Some("TABLA DAY")),
            (DeviceKind::Corgy, "SITAR", Some("SITAR")),
            (DeviceKind::Corgy, "TANPURA", Some("TANPURA")),
            (DeviceKind::Texzy, "SUB BASS", Some("SUB BASS")),
            (DeviceKind::Chopper, "INDIAN BREAKS", None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::RePlayer
                | DeviceKind::Ceazy
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);

        let chopper = &demo.state.devices[5].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("indian-slope"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("indian-slope")
            .expect("indian-slope is a shipped Funk factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.200).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("indian-slope"), Some("Funk"));
    }

    #[test]
    fn tabla_trance_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[10];
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                    match device.name.as_str() {
                        "TABLA BAY" => assert!(
                            (36..=40).contains(&midi),
                            "TABLA BAY slot {slot} plays MIDI {midi}, outside its low C2/D2/E2 register"
                        ),
                        "SITAR" => assert!(
                            d_minor.contains(&note.pitch),
                            "SITAR slot {slot} plays {:?}, outside D Dorian/minor",
                            note.pitch
                        ),
                        "TANPURA" => assert!(
                            matches!(note.pitch, Pitch::D | Pitch::A),
                            "TANPURA slot {slot} plays {:?}, outside the D/A drone",
                            note.pitch
                        ),
                        "SUB BASS" => assert!(
                            d_minor.contains(&note.pitch),
                            "SUB BASS slot {slot} plays {:?}, outside D Dorian/minor",
                            note.pitch
                        ),
                        "INDIAN BREAKS" => assert!(
                            (36..=51).contains(&midi),
                            "INDIAN BREAKS slot {slot} triggers MIDI {midi}, outside the 16 break slices"
                        ),
                        _ => {}
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let sitar: Vec<Note> = (0..16)
            .flat_map(|slot| demo.state.devices[2].bank.get(slot).notes().copied())
            .collect();
        assert!(
            sitar.iter().any(|note| note.length >= 4),
            "the sitar has no held/long note"
        );
        assert!(
            sitar.iter().any(|note| note.length == 1),
            "the sitar has no plucked note"
        );
        let bass_final: Vec<&Note> = demo.state.devices[4].bank.get(15).notes().collect();
        assert!(!bass_final.is_empty(), "the bass final bar is empty");
        assert!(
            bass_final.iter().all(|note| note.pitch == Pitch::D),
            "the bass final bar does not resolve on D"
        );
    }

    #[test]
    fn tabla_trance_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[10];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Tabla Trance uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Tabla Trance's 128-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: tanpura, sitar and sparse bayan carry the opening; the dayan enters at bar 4 and the chopper waits.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the chopper enters the intro at bar {bar}"
            );
        }
        for bar in 0..4 {
            assert!(
                demo.state.arrangement.placement_at(2, bar).is_none(),
                "the dayan enters before bar 4 at bar {bar}"
            );
        }

        // Breakdown 1: the chopper drops out for four bars and then plays thin, sparse breaks while the rest carry.
        for bar in 48..52 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the chopper stays in the first half of breakdown 1 at bar {bar}"
            );
        }
        for bar in 52..56 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "the chopper drops out of breakdown 1 bar {bar}"
            );
            let break_pattern = pattern_at(6, bar);
            assert!(
                break_pattern.note_count() <= 4,
                "breakdown bar {bar} has {} slice hits, not a thin break",
                break_pattern.note_count()
            );
        }

        // Choruses and drops are full: all six lanes placed.
        for bar in [32..48, 64..80, 104..120].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }

        // Builds rise: master and the chopper's cutoff both open from the start of each build to its last bar.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (56, 8), (96, 8)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 6,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: the pitched lanes resolve on D (or its A fifth) and the chopper has thinned out.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 127).is_some(),
                "lane {device} misses the final bar"
            );
        }
        assert!(
            demo.state.arrangement.placement_at(6, 127).is_none(),
            "the chopper plays the final bar instead of thinning out"
        );
        let sitar = pattern_at(3, 127);
        let sitar_notes: Vec<&Note> = sitar.notes().collect();
        assert!(!sitar_notes.is_empty(), "the final sitar note is empty");
        assert!(
            sitar_notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16 && note.pitch == Pitch::D),
            "the final sitar note is not a held D resolve"
        );
        let bass = pattern_at(5, 127);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::D),
            "the final bass phrase does not resolve on D"
        );
        let tanpura = pattern_at(4, 127);
        assert!(
            tanpura
                .notes()
                .all(|note| matches!(note.pitch, Pitch::D | Pitch::A)),
            "the final tanpura bed leaves D/A"
        );
        let bayan = pattern_at(1, 127);
        assert!(
            bayan.notes().any(|note| note.pitch == Pitch::D),
            "the final bayan stroke is not on D"
        );
        let dayan = pattern_at(2, 127);
        assert!(
            dayan
                .notes()
                .all(|note| matches!(note.pitch, Pitch::D | Pitch::A)),
            "the final dayan stroke leaves D/A"
        );
    }

    #[test]
    fn tabla_trance_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[10];
        let end_tick = 128 * TICKS_PER_BAR;
        assert_eq!(end_tick, 12288);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device <= 4 {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} is a CORGY and does not read the shared tone",
                    track.device
                );
            } else {
                assert!(
                    track
                        .automation
                        .iter()
                        .any(|lane| matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} has no shared-tone lane",
                    track.device
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Tabla Trance's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Tabla Trance is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Send { device: 3, slot: 1 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Tabla Trance is missing lane {target:?}"
            );
        }
        for device in [1usize, 2, 6] {
            assert!(
                !targets.contains(&AutomationTarget::Volume { device }),
                "the tabla/percussion/break track {device} carries no Volume lane"
            );
        }
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            assert!(
                !device.clip_automation.is_empty(),
                "{} has no clip envelope",
                device.name
            );
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Tabla Trance has one clip envelope per machine"
        );
    }

    #[test]
    fn tabla_trance_effects_are_on_and_fed() {
        let demo = &songs()[10];
        let devices = &demo.state.devices;
        let bayan = &devices[0].mix;
        assert_eq!(bayan.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bayan.slots[0].routing), Routing::Insert);
        assert!(bayan.slots[0].on && bayan.sends[0] > 0.0);
        assert_eq!(bayan.global_sends, [0.0, 0.0], "the bayan is dry");
        let dayan = &devices[1].mix;
        assert_eq!(dayan.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(dayan.slots[0].routing), Routing::Send);
        assert!(dayan.slots[0].on && dayan.sends[0] > 0.0);
        assert!(dayan.global_sends[0] > 0.0, "the dayan has a room send");
        let sitar = &devices[2].mix;
        assert_eq!(sitar.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(sitar.slots[0].routing), Routing::Insert);
        assert!(sitar.slots[0].on && sitar.sends[0] > 0.0);
        assert_eq!(sitar.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(sitar.slots[1].routing), Routing::Send);
        assert!(sitar.slots[1].on && sitar.sends[1] > 0.0);
        assert!(sitar.global_sends[0] > 0.0 && sitar.global_sends[1] > 0.0);
        let tanpura = &devices[3].mix;
        assert_eq!(tanpura.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(tanpura.slots[0].routing),
            Routing::Insert
        );
        assert!(tanpura.slots[0].on && tanpura.sends[0] > 0.0);
        assert!(
            tanpura.global_sends[0] > 0.0,
            "the tanpura feeds the reverb"
        );
        let bass = &devices[4].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let chopper = &devices[5].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break has a light room send"
        );
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn tabla_trance_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[10];
        let devices = &demo.state.devices;
        for (index, name) in [
            (0usize, "TABLA BAY"),
            (1, "TABLA DAY"),
            (2, "SITAR"),
            (3, "TANPURA"),
        ] {
            let patch = devices[index]
                .corgy
                .patch
                .as_deref()
                .expect("a Corgy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].corgy.bank, "corgy");
            assert!(
                crate::corgy_banks::has_voice(
                    &crate::corgy_banks::CorgyVoice {
                        bank: "corgy".to_string(),
                        name: patch.to_string(),
                    },
                    &[],
                ),
                "{patch} resolves in the TakkaCorgy bank"
            );
        }
        let bass = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "SUB BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        assert!(crate::break_banks::is_factory_break_name("indian-slope"));
        assert!(crate::break_banks::find_factory_break("indian-slope").is_some());
        assert_eq!(crate::break_banks::bank_of("indian-slope"), Some("Funk"));
        assert_eq!(
            devices[5].chopper.break_name.as_deref(),
            Some("indian-slope")
        );
    }

    #[test]
    fn tabla_trance_sub_bass_keeps_sub_bass_algo_eight_after_load() {
        let demo = &songs()[10];
        assert_eq!(
            demo.state.devices[4].texzy.patch.as_deref(),
            Some("SUB BASS")
        );
        assert_eq!(
            demo.state.devices[4].texzy.algo, 7,
            "SUB BASS is ALGO 8, stored 0-based as 7"
        );
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        let state = &rack.devices()[4].state;
        assert!(crate::texzy_banks::fill_if_silent_with(state, &[]));
        assert_eq!(
            state.texzy_algo(),
            7,
            "the saved ALGO 8 overrides the SUB BASS patch instead of loading ALGO 1"
        );
        assert_eq!(state.texzy_patch().expect("SUB BASS resolves").algorithm, 7);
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
                let patch =
                    crate::texzy_patches::takka_voice(name).expect("a built-in TEXZY voice");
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
    fn italo_rave_is_a_six_machine_italo_house_song_at_130_bpm() {
        let demo = &songs()[11];
        assert_eq!(demo.name, "Italo Rave");
        assert_eq!(demo.state.bpm, 130.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 236.3).abs() < 0.5,
            "128 bars at 130 BPM is about 3:56, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "RAVE DRUMS", Some("909")),
            (DeviceKind::Corgy, "RAVE PIANO", Some("RAVE PIANO")),
            (DeviceKind::Texzy, "ITALO BASS", Some("PICK BASS")),
            (DeviceKind::Junior, "ITALO STRINGS", Some("SILK STRINGS")),
            (DeviceKind::Ceazy, "RAVE ORGAN", Some("RAVE ORGAN")),
            (DeviceKind::Ceazy, "ITALO LEAD", Some("SAW LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Drums => device.kit.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }

    #[test]
    fn italo_rave_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[11];
        let a_minor = [
            Pitch::A,
            Pitch::B,
            Pitch::C,
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = step_midi(note.pitch, note.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} slot {slot} plays MIDI {midi}, outside the instrument",
                        device.name
                    );
                    assert!(
                        a_minor.contains(&note.pitch),
                        "{} slot {slot} plays {:?}, outside A minor",
                        device.name,
                        note.pitch
                    );
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let bass_final: Vec<&Note> = demo.state.devices[2].bank.get(12).notes().collect();
        assert!(!bass_final.is_empty(), "the bass resolve bar is empty");
        assert!(
            bass_final.iter().all(|note| note.pitch == Pitch::A),
            "the bass resolve bar does not hold A"
        );
        let piano_notes: Vec<Note> = (12..16)
            .flat_map(|slot| demo.state.devices[1].bank.get(slot).notes().copied())
            .collect();
        assert!(
            piano_notes.iter().any(|note| note.length == 16),
            "the piano has no held chord"
        );
        assert!(
            piano_notes.iter().any(|note| note.length == 2),
            "the piano hook has no short melody note"
        );
    }

    #[test]
    fn italo_rave_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[11];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Italo Rave uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Italo Rave's 128-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro: drums and piano carry bars 0-3; bass, strings, organ and the lead enter at bar 4.
        for bar in 0..4 {
            for device in [1, 2] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [3, 4, 5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters before bar 4 at bar {bar}"
                );
            }
        }
        for bar in 4..8 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} misses intro bar {bar}"
                );
            }
        }

        // The drops are full: every one of the six lanes is placed.
        for bar in [32..48, 72..88, 104..120].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of drop bar {bar}"
                );
            }
        }

        // Builds rise: the master and the bass cutoff both open from the first bar of each build to its last.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (64, 8)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 3,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: all six lanes play and the pitched parts resolve on A minor, with the closing crash on the drums.
        for device in 1..=6 {
            assert!(
                demo.state.arrangement.placement_at(device, 127).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let am = [Pitch::A, Pitch::C, Pitch::E];
        let piano = pattern_at(2, 127);
        let piano_notes: Vec<&Note> = piano.notes().collect();
        assert!(
            piano_notes
                .iter()
                .any(|note| note.start == 0 && note.length == 16 && am.contains(&note.pitch)),
            "the final piano bar has no held A-minor chord"
        );
        assert!(
            piano_notes
                .iter()
                .any(|note| note.start == 12 && note.pitch == Pitch::A),
            "the final piano melody does not resolve on A"
        );
        for (device, part) in [(4usize, "strings"), (5, "organ"), (6, "lead")] {
            let pattern = pattern_at(device, 127);
            let notes: Vec<&Note> = pattern.notes().collect();
            assert!(!notes.is_empty(), "the final {part} bar is empty");
            assert!(
                notes.iter().all(|note| am.contains(&note.pitch)),
                "the final {part} bar leaves A minor"
            );
        }
        let bass = pattern_at(3, 127);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::A),
            "the final bass bar does not resolve on A"
        );
        let drums = pattern_at(1, 127);
        assert!(
            drums.steps[0].is_hit(Drum::Crash),
            "the final drum bar has no closing crash"
        );
    }

    #[test]
    fn italo_rave_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[11];
        let end_tick = 128 * TICKS_PER_BAR;
        assert_eq!(end_tick, 12288);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            if track.device == 3 {
                assert!(
                    track
                        .automation
                        .iter()
                        .any(|lane| matches!(lane.target, AutomationTarget::Knob { .. })),
                    "the TEXZY bass has no shared-tone lane"
                );
            } else {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared tone",
                    track.device
                );
            }
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Italo Rave's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Italo Rave is missing rack lane {target:?}"
            );
        }
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Italo Rave is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            assert!(
                !device.clip_automation.is_empty(),
                "{} has no clip envelope",
                device.name
            );
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Italo Rave has one clip envelope per machine"
        );
    }

    #[test]
    fn italo_rave_effects_are_on_and_fed() {
        let demo = &songs()[11];
        let devices = &demo.state.devices;
        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the room");
        let piano = &devices[1].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert_eq!(piano.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(piano.slots[1].routing), Routing::Send);
        assert!(piano.slots[1].on && piano.sends[1] > 0.0);
        assert!(piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0);
        let bass = &devices[2].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(strings.global_sends[0] > 0.0, "the strings feed the reverb");
        let organ = &devices[4].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0);
        assert!(organ.global_sends[0] > 0.0, "the organ feeds the reverb");
        let lead = &devices[5].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Send);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(lead.global_sends[0] > 0.0, "the lead feeds the reverb");
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn italo_rave_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[11];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("909"));
        assert!(
            crate::kits::is_factory("909"),
            "the 909 kit is a factory kit"
        );
        let piano = devices[1].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(piano, "RAVE PIANO");
        assert_eq!(devices[1].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: piano.to_string(),
            },
            &[],
        ));
        let bass = devices[2].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "PICK BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[2].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));
        for (index, name) in [(4usize, "RAVE ORGAN"), (5, "SAW LEAD")] {
            let patch = devices[index]
                .ceazy
                .patch
                .as_deref()
                .expect("a Ceazy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].ceazy.bank, "ceazy");
            assert!(
                crate::ceazy_banks::has_voice(
                    &crate::ceazy_banks::CeazyVoice {
                        bank: "ceazy".to_string(),
                        name: patch.to_string(),
                    },
                    &[],
                ),
                "{patch} resolves in the TakkaCeazy bank"
            );
        }
    }

    #[test]
    fn canon_in_d_is_a_five_machine_classical_song_at_72_bpm() {
        let demo = &songs()[12];
        assert_eq!(demo.name, "Canon in D");
        assert_eq!(demo.state.bpm, 72.0);
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let seconds = 64.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 213.3).abs() < 0.2,
            "64 bars at 72 BPM is about 3:33, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Corgy, "SOLO PIANO", Some("SOLO PIANO")),
            (DeviceKind::Junior, "VIOLINS", Some("SILK STRINGS")),
            (DeviceKind::Corgy, "STRINGS", Some("STRINGS")),
            (DeviceKind::Texzy, "HORNS", Some("HORN FM")),
            (DeviceKind::Sampler, "CELLO", Some("BASS FINGER")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Sampler => device.sampler.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(
            demo.state.devices.iter().all(|device| !matches!(
                DeviceKind::from_name(&device.kind),
                Some(DeviceKind::Drums)
            )),
            "the classical showcase has no drum machine"
        );
        assert!(
            demo.state.devices.iter().all(|device| device.kit.is_none()),
            "no machine in the classical showcase names a drum kit"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn canon_in_d_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[12];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                match kind {
                    DeviceKind::Sampler => {
                        for step in pattern.iter().filter(|step| step.on && step.audible()) {
                            let midi = step_midi(step.pitch, step.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&step.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                step.pitch
                            );
                        }
                    }
                    DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                        for note in pattern.notes() {
                            let midi = step_midi(note.pitch, note.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&note.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                note.pitch
                            );
                        }
                    }
                    DeviceKind::Acid
                    | DeviceKind::Drums
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy => {
                        panic!("Canon in D has no {kind:?} device")
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn canon_in_d_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[12];
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let mut covered = [0u32; 64];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 64);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Canon in D uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Canon in D's 64-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: strings, piano and cello establish the progression; the violins and horns wait for bar 8.
        for bar in 0..8 {
            for device in [1, 3, 5] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters before the statement at bar {bar}"
                );
            }
        }
        // Statement 8-23, Counterpoint 24-39, Climax 40-55 and Cadence / Ending 56-63: all five lanes placed.
        for bar in 8..64 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} misses bar {bar}"
                );
            }
        }

        // Master dynamic arc: the climax is louder than the intro and the cadence settles below it.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(48) > master_at(0),
            "the master rises from the intro to the climax"
        );
        assert!(
            master_at(48) > master_at(64),
            "the master settles at the cadence"
        );
        assert!(
            master_at(40) > master_at(24),
            "the climax builds out of the counterpoint"
        );

        // The cello's ground bass follows Pachelbel's D-A-B-F#-G-D-G-A, with the final cadence A -> D.
        let cycle_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::G,
            Pitch::A,
        ];
        let ending_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::A,
            Pitch::D,
        ];
        for bar in 0..64usize {
            let expected = if bar < 56 {
                cycle_roots[bar % 8]
            } else {
                ending_roots[bar - 56]
            };
            let pattern = pattern_at(5, bar as u32);
            let first = pattern
                .iter()
                .find(|step| step.on && step.audible())
                .unwrap_or_else(|| panic!("cello bar {bar} is silent"));
            assert_eq!(
                first.pitch, expected,
                "cello bar {bar} does not sound the progression root"
            );
        }

        // Violin statement: the descending melody of the first cycle (bars 8-15) in D major.
        let melody_midi: Vec<i32> = (8..16)
            .map(|bar| {
                let pattern = pattern_at(2, bar);
                let note = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .expect("the violin melody has a note");
                step_midi(note.pitch, note.octave_offset)
            })
            .collect();
        assert_eq!(
            melody_midi,
            vec![78, 76, 74, 73, 71, 69, 67, 69],
            "the violin statement is not the descending F#-E-D-C#-B-A-G then A line"
        );

        // Final bar 63 resolves on D major: every lane sounds D-major material and the tonic D is present.
        let d_triad = [Pitch::D, Pitch::FSharp, Pitch::A];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
        ];
        let pitches_of = |kind: DeviceKind, pattern: &Pattern| -> Vec<Pitch> {
            match kind {
                DeviceKind::Sampler => pattern
                    .iter()
                    .filter(|step| step.on && step.audible())
                    .map(|step| step.pitch)
                    .collect(),
                DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                    pattern.notes().map(|note| note.pitch).collect()
                }
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => panic!("Canon in D has no {kind:?} device"),
            }
        };
        for device in 1..=5usize {
            let kind = DeviceKind::from_name(&demo.state.devices[device - 1].kind)
                .expect("a known device kind");
            let pattern = pattern_at(device, 63);
            let pitches = pitches_of(kind, &pattern);
            assert!(
                !pitches.is_empty(),
                "device {device} is silent in the final bar"
            );
            assert!(
                pitches.iter().all(|pitch| d_major.contains(pitch)),
                "device {device}'s final bar leaves D major"
            );
            assert!(
                pitches.contains(&Pitch::D),
                "device {device}'s final bar has no tonic D"
            );
            if device != 2 {
                assert!(
                    pitches.iter().all(|pitch| d_triad.contains(pitch)),
                    "device {device}'s final bar is not a D-major chord"
                );
            }
        }
        let cello_final = pattern_at(5, 63);
        assert!(
            cello_final
                .iter()
                .find(|step| step.on && step.audible())
                .is_some_and(|step| step.pitch == Pitch::D),
            "the final cello bar does not resolve on D"
        );
    }

    #[test]
    fn canon_in_d_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[12];
        let end_tick = 64 * TICKS_PER_BAR;
        assert_eq!(end_tick, 6144);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                1..=3 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                4 | 5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: track.device,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device {} has no shared-tone cutoff lane",
                    track.device
                ),
                other => panic!("unexpected Canon in D lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Canon In D's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Canon In D is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Resonance,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Decay,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Canon In D is missing lane {target:?}"
            );
        }
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 5,
            "Canon In D has one clip envelope per machine"
        );
    }

    #[test]
    fn canon_in_d_effects_are_on_and_fed() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = &devices[0].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0,
            "the piano feeds the rack reverb and delay"
        );
        let violins = &devices[1].mix;
        assert_eq!(violins.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(violins.slots[0].routing),
            Routing::Insert
        );
        assert!(violins.slots[0].on && violins.sends[0] > 0.0);
        assert!(
            violins.global_sends[0] > 0.0,
            "the violins feed the rack reverb"
        );
        let strings = &devices[2].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0,
            "the strings feed the rack reverb"
        );
        let horns = &devices[3].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Send);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );
        let cello = &devices[4].mix;
        assert_eq!(cello.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(cello.slots[0].routing), Routing::Insert);
        assert!(cello.slots[0].on && cello.sends[0] > 0.0);
        assert!(
            cello.global_sends[0] > 0.0,
            "the cello feeds a light rack reverb"
        );
        assert_eq!(cello.pan, 0.0, "the cello sits in the centre");
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn canon_in_d_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = devices[0].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(piano, "SOLO PIANO");
        assert_eq!(devices[0].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: piano.to_string(),
            },
            &[],
        ));
        let violins = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(violins, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: violins.to_string(),
            },
            &[],
        ));
        let strings = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(strings, "STRINGS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: strings.to_string(),
            },
            &[],
        ));
        let horns = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        let cello = devices[4]
            .sampler
            .patch
            .as_deref()
            .expect("a sampler patch");
        assert_eq!(cello, "BASS FINGER");
        assert!(
            crate::sampler_patches::ships(cello),
            "{cello} is a shipped sampler patch"
        );
        assert_eq!(
            crate::sampler_patches::zone_count(cello),
            Some(1),
            "the cello patch has one zone"
        );
    }

    #[test]
    fn bristol_rain_is_a_five_machine_trip_hop_song_at_84_bpm() {
        let demo = &songs()[13];
        assert_eq!(demo.name, "Bristol Rain");
        assert_eq!(demo.state.bpm, 84.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 274.3).abs() < 0.5,
            "96 bars at 84 BPM is about 4:34, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Chopper, "DUSTY BREAKS", None),
            (DeviceKind::Texzy, "DARK BASS", Some("LATE BASS")),
            (DeviceKind::Corgy, "TRIP KEYS", Some("TRIP KEYS")),
            (DeviceKind::Junior, "DARK STRINGS", Some("DARK CHOIR")),
            (DeviceKind::Ceazy, "EERIE LEAD", Some("FLUTE LEAD")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        let chopper = &demo.state.devices[0].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("boom-bap-86"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
            .expect("boom-bap-86 is a shipped Hip-Hop factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.791).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("boom-bap-86"), Some("Hip-Hop"));
        assert!(
            demo.state.devices.iter().all(|device| !matches!(
                DeviceKind::from_name(&device.kind),
                Some(DeviceKind::Drums)
            )),
            "the trip-hop song has no drum machine"
        );
        assert!(
            demo.state.devices.iter().all(|device| device.kit.is_none()),
            "no machine in Bristol Rain names a drum kit"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn bristol_rain_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[13];
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                for note in pattern.notes() {
                    let midi = step_midi(note.pitch, note.octave_offset);
                    assert!(
                        (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                        "{} slot {slot} plays MIDI {midi}, outside the instrument",
                        device.name
                    );
                    if matches!(kind, DeviceKind::Chopper) {
                        assert!(
                            (36..=51).contains(&midi),
                            "{} slot {slot} triggers MIDI {midi}, outside the 16 break slices",
                            device.name
                        );
                    } else {
                        assert!(
                            d_minor.contains(&note.pitch),
                            "{} slot {slot} plays {:?}, outside D minor",
                            device.name,
                            note.pitch
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn bristol_rain_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[13];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Bristol Rain uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Bristol Rain's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: the break, keys and strings open the song; the bass enters at bar 4 and the lead waits.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 5] {
                if bar < 4 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 4 at bar {bar}"
                    );
                } else if device == 5 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 16 at bar {bar}"
                    );
                } else {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_some(),
                        "bass misses intro bar {bar}"
                    );
                }
            }
        }
        // Verse 1: the lead waits through bars 8-15, then enters at bar 16.
        for bar in 8..16 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the lead enters before bar 16 at bar {bar}"
            );
        }
        for bar in 16..24 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_some(),
                "the lead misses verse bar {bar}"
            );
        }
        // Chorus 1 and Chorus 2/Peak are full five-lane passages; the lead stands out of the breakdown.
        for bar in [24..40, 72..88].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        for bar in 40..48 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the lead enters the breakdown at bar {bar}"
            );
            for device in [1, 2, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of breakdown bar {bar}"
                );
            }
        }

        // The bass verse follows the D-minor root cycle D | Bb | F | C | Dm | Gm | Am | Dm.
        let roots = [
            Pitch::D,
            Pitch::ASharp,
            Pitch::F,
            Pitch::C,
            Pitch::D,
            Pitch::G,
            Pitch::A,
            Pitch::D,
        ];
        for (offset, root) in roots.iter().enumerate() {
            let pattern = pattern_at(2, 8 + offset as u32);
            let first = pattern
                .notes()
                .min_by_key(|note| note.start)
                .unwrap_or_else(|| panic!("bass verse bar {} is silent", 8 + offset));
            assert_eq!(
                first.pitch,
                *root,
                "bass verse bar {} does not sound the cycle root",
                8 + offset
            );
        }

        // Master arc and the build: the chorus lifts out of the intro, the bridge rises into the peak and the ending
        // settles.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(24) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(24) > master_at(40),
            "the master settles into the breakdown"
        );
        assert!(
            master_at(72) > master_at(0),
            "the peak is louder than the intro"
        );
        assert!(
            master_at(96) < master_at(72),
            "the master settles at the ending"
        );
        for target in [
            AutomationTarget::Master,
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 71 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the bridge/build does not raise {target:?}"
            );
        }

        // Final bar 95: all five lanes placed and resolve on D minor.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let d_minor = [
            Pitch::D,
            Pitch::E,
            Pitch::F,
            Pitch::G,
            Pitch::A,
            Pitch::ASharp,
            Pitch::C,
        ];
        let d_triad = [Pitch::D, Pitch::F, Pitch::A];
        for device in [3, 4] {
            let chord = pattern_at(device, 95);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| d_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not a D-minor triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::D),
                "lane {device}'s final chord has no tonic D"
            );
        }
        let bass = pattern_at(2, 95);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::D),
            "the final bass note is not the D resolve"
        );
        let lead = pattern_at(5, 95);
        let lead_notes: Vec<&Note> = lead.notes().collect();
        assert!(!lead_notes.is_empty(), "the final lead phrase is empty");
        assert!(
            lead_notes.iter().all(|note| d_minor.contains(&note.pitch)),
            "the final lead phrase leaves D minor"
        );
        assert_eq!(
            lead_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a lead note")
                .pitch,
            Pitch::D,
            "the final lead phrase does not resolve on D"
        );
        let break_final = pattern_at(1, 95);
        assert!(
            break_final.notes().next().is_some(),
            "the final break bar is empty"
        );
    }

    #[test]
    fn bristol_rain_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[13];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                1 | 2 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device {} has no shared-tone cutoff lane",
                    track.device
                ),
                3..=5 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Bristol Rain lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Bristol Rain's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Bristol Rain is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Bristol Rain is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 5,
            "Bristol Rain has one clip envelope per machine"
        );
    }

    #[test]
    fn bristol_rain_effects_are_on_and_fed() {
        let demo = &songs()[13];
        let devices = &demo.state.devices;
        let chopper = &devices[0].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break feeds the rack reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let keys = &devices[2].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(keys.global_sends[0] > 0.0, "the keys feed the rack reverb");

        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0 && strings.global_sends[1] > 0.0,
            "the strings feed the rack reverb and delay"
        );

        let lead = &devices[4].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Send);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(
            lead.global_sends[0] > 0.0 && lead.global_sends[1] > 0.0,
            "the lead feeds the rack reverb and delay"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[0] >= position_of(Division::Quarter, &Division::ALL),
            "the rack delay is a long, dubby division"
        );
        assert!(
            global.slots[1].knobs[1] > 0.4,
            "the rack delay has deep feedback"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn bristol_rain_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[13];
        let devices = &demo.state.devices;
        assert_eq!(
            devices[0].chopper.break_name.as_deref(),
            Some("boom-bap-86")
        );
        let (meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
            .expect("boom-bap-86 is a shipped Hip-Hop factory break");
        assert_eq!(devices[0].chopper.bar_start, meta.bar_start);
        assert_eq!(devices[0].chopper.bar_end, meta.bar_end);
        assert_eq!(crate::break_banks::bank_of("boom-bap-86"), Some("Hip-Hop"));

        let bass = devices[1].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "LATE BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[1].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "TRIP KEYS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "DARK CHOIR");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));

        let lead = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(lead, "FLUTE LEAD");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: lead.to_string(),
            },
            &[],
        ));
    }

    #[test]
    fn velvet_soul_is_a_six_machine_smooth_soul_song_at_105_bpm() {
        let demo = &songs()[14];
        assert_eq!(demo.name, "Velvet Soul");
        assert_eq!(demo.state.bpm, 105.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 219.4).abs() < 0.5,
            "96 bars at 105 BPM is about 3:39, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "SOUL DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "SOUL BASS", None, Some("FUNK BASS")),
            (DeviceKind::Corgy, "SOUL KEYS", None, Some("SOUL KEYS")),
            (
                DeviceKind::Junior,
                "SOUL STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "HORNS", None, Some("HORN FM")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn velvet_soul_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[14];
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                } else {
                    for note in pattern.notes() {
                        let midi = step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                            "{} slot {slot} plays MIDI {midi}, outside the instrument",
                            device.name
                        );
                        assert!(
                            eb_major.contains(&note.pitch),
                            "{} slot {slot} plays {:?}, outside Eb major",
                            device.name,
                            note.pitch
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn velvet_soul_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[14];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Velvet Soul uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Velvet Soul's 96-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: drums, keys and strings open; bass and clavinet enter at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 5] {
                if bar < 4 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 4 at bar {bar}"
                    );
                } else {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_some(),
                        "lane {device} misses intro bar {bar}"
                    );
                }
            }
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1: the horns wait through bars 8-15, then enter at bar 16.
        for bar in 8..16 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter before bar 16 at bar {bar}"
            );
        }
        for bar in 16..24 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "the horns miss verse bar {bar}"
            );
        }
        // Chorus/Hook and Final Chorus are full six-lane passages.
        for bar in [24..40, 72..88].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Breakdown 56-63: the strings feature; clavinet and horns step out, keys rest bars 56-57 then return.
        for bar in 56..64 {
            for device in [5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters the breakdown at bar {bar}"
                );
            }
            for device in [1, 2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of breakdown bar {bar}"
                );
            }
            if bar < 58 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the keys return too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the keys miss breakdown bar {bar}"
                );
            }
        }
        // Build 64-71: all six lanes rise into the final chorus.
        for bar in 64..72 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of build bar {bar}"
                );
            }
        }

        // The bass verse follows the Eb-major root cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
        let roots = [
            Pitch::DSharp,
            Pitch::GSharp,
            Pitch::DSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::DSharp,
        ];
        for (offset, root) in roots.iter().enumerate() {
            let pattern = pattern_at(2, 8 + offset as u32);
            let first = pattern
                .notes()
                .min_by_key(|note| note.start)
                .unwrap_or_else(|| panic!("bass verse bar {} is silent", 8 + offset));
            assert_eq!(
                first.pitch,
                *root,
                "bass verse bar {} does not sound the cycle root",
                8 + offset
            );
        }

        // Master arc and build: the chorus lifts out of the intro, the breakdown settles and the ending falls away.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(24) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(24) > master_at(40),
            "the master settles into verse 2"
        );
        assert!(
            master_at(72) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(72) > master_at(56),
            "the final chorus rises out of the breakdown"
        );
        assert!(master_at(68) > master_at(64), "the build lifts the master");
        assert!(
            master_at(96) < master_at(72),
            "the master settles at the ending"
        );
        assert!(
            value_at(AutomationTarget::Volume { device: 4 }, 56 * TICKS_PER_BAR)
                > value_at(AutomationTarget::Volume { device: 4 }, 40 * TICKS_PER_BAR),
            "the breakdown is the strings feature"
        );
        for target in [
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 71 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 95: all six lanes placed and resolve on an Eb-major chord.
        for device in 1..=6 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
        let eb_triad = [Pitch::DSharp, Pitch::G, Pitch::ASharp];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, 95);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| eb_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an Eb-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::DSharp),
                "lane {device}'s final chord has no tonic Eb"
            );
        }
        let bass = pattern_at(2, 95);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| eb_major.contains(&note.pitch)),
            "the final bass line leaves Eb major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::DSharp,
            "the final bass note does not resolve on Eb"
        );
        let drums = pattern_at(1, 95);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn velvet_soul_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[14];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                6 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 6 has no shared-tone cutoff lane"
                ),
                1..=5 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Velvet Soul lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Velvet Soul's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Velvet Soul is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Volume { device: 4 },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Velvet Soul is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Velvet Soul has one clip envelope per machine"
        );
    }

    #[test]
    fn velvet_soul_effects_are_on_and_fed() {
        let demo = &songs()[14];
        let devices = &demo.state.devices;

        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(
            drums.global_sends[0] > 0.0,
            "the drums feed the rack room reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let keys = &devices[2].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(
            keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0,
            "the keys feed the rack reverb and delay"
        );

        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0 && strings.global_sends[1] > 0.0,
            "the strings feed the rack reverb and delay"
        );

        let clavinet = &devices[4].mix;
        assert_eq!(clavinet.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(
            Routing::from_index(clavinet.slots[0].routing),
            Routing::Insert
        );
        assert!(clavinet.slots[0].on && clavinet.sends[0] > 0.0);
        assert!(
            clavinet.global_sends[0] > 0.0,
            "the clavinet feeds the rack reverb"
        );

        let horns = &devices[5].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[2] < 0.4,
            "the rack delay is subtle, not a lead effect"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn velvet_soul_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[14];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "FUNK BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "SOUL KEYS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));

        let clav = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
    }

    #[test]
    fn made_to_love_is_a_six_machine_motown_song_at_124_bpm() {
        let demo = &songs()[15];
        assert_eq!(demo.name, "Made to Love");
        assert_eq!(demo.state.bpm, 124.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.8).abs() < 0.5,
            "112 bars at 124 BPM is about 3:37, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "MOTOWN DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "MOTOWN BASS", None, Some("PUNCH BASS")),
            (DeviceKind::Corgy, "MOTOWN", None, Some("MOTOWN")),
            (DeviceKind::Ceazy, "MOTOWN CLAV", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "MOTOWN HORNS", None, Some("HORN FM")),
            (
                DeviceKind::Junior,
                "MOTOWN STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn made_to_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[15];
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let chromatic_passing = [Pitch::G, Pitch::DSharp];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                } else {
                    for note in pattern.notes() {
                        let midi = step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                            "{} slot {slot} plays MIDI {midi}, outside the instrument",
                            device.name
                        );
                        let allowed = a_major.contains(&note.pitch)
                            || (device.number == 2 && chromatic_passing.contains(&note.pitch));
                        assert!(
                            allowed,
                            "{} slot {slot} plays {:?}, outside A major",
                            device.name, note.pitch
                        );
                    }
                }
            }
            if device.number == 2 {
                for (slot, pattern) in patterns.iter().enumerate() {
                    for beat in [0usize, 4, 8, 12] {
                        let step = pattern.steps[beat];
                        assert!(
                            step.on && step.accent,
                            "bass slot {slot} misses its accented beat at step {beat}"
                        );
                    }
                }
                let passing = patterns
                    .iter()
                    .flat_map(Pattern::notes)
                    .any(|note| chromatic_passing.contains(&note.pitch));
                assert!(passing, "the bass boogie has no chromatic passing pickup");
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
    }

    #[test]
    fn made_to_love_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[15];
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let mut covered = [0u32; 112];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 112);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Made to Love uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of Made to Love's 112-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: drums, bass, piano and strings open the song; clavinet enters at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 2, 3, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            if bar < 4 {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_none(),
                    "the clavinet enters before bar 4 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_some(),
                    "the clavinet misses intro bar {bar}"
                );
            }
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1 8-23 and the Pre-chorus 24-31 are full six-lane passages.
        for bar in [8..24, 24..32].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse bar {bar}"
                );
            }
        }
        // Chorus 1 32-47 is a full six-lane passage.
        for bar in 32..48 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Verse 2 48-63: the horns wait through bars 48-55, then enter at bar 56; the rest carry the verse.
        for bar in 48..64 {
            for device in [1, 2, 3, 4, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse 2 bar {bar}"
                );
            }
            if bar < 56 {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_none(),
                    "the horns enter verse 2 before bar 56 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_some(),
                    "the horns miss verse 2 bar {bar}"
                );
            }
        }
        // Chorus 2 64-79 is a full six-lane passage.
        for bar in 64..80 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus 2 bar {bar}"
                );
            }
        }
        // Horn Break 80-87: the clavinet steps out and the piano rests bars 80-81 then returns; the rest feature.
        for bar in 80..88 {
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_none(),
                "the clavinet enters the horn break at bar {bar}"
            );
            for device in [1, 2, 5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of horn break bar {bar}"
                );
            }
            if bar < 82 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the piano returns too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the piano misses horn break bar {bar}"
                );
            }
        }
        // Build 88-95 and the Final Chorus 96-111 are full six-lane passages.
        for bar in [88..96, 96..112].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of the run into the final chorus at bar {bar}"
                );
            }
        }

        // The bass verse follows the A-major root cycle A | D | A | E | F#m | D | E | A.
        let roots = [
            Pitch::A,
            Pitch::D,
            Pitch::A,
            Pitch::E,
            Pitch::FSharp,
            Pitch::D,
            Pitch::E,
            Pitch::A,
        ];
        for pass in 0..2 {
            for (offset, root) in roots.iter().enumerate() {
                let bar = 8 + pass * 8 + offset as u32;
                let pattern = pattern_at(2, bar);
                let first = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .unwrap_or_else(|| panic!("bass verse bar {bar} is silent"));
                assert_eq!(
                    first.pitch, *root,
                    "bass verse bar {bar} does not sound the cycle root"
                );
            }
        }

        // Master arc and build: the chorus lifts out of the intro, verse 2 settles, the horn break drops, the build
        // rises into the final chorus and the ending falls away.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(32) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(48) < master_at(32),
            "the master settles into verse 2"
        );
        assert!(
            master_at(96) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(96) > master_at(80),
            "the final chorus rises out of the horn break"
        );
        assert!(master_at(96) > master_at(88), "the build lifts the master");
        assert!(
            master_at(112) < master_at(96),
            "the master settles at the ending"
        );
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Volume { device: 6 },
        ] {
            assert!(
                value_at(target, 80 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the horn break does not lift {target:?}"
            );
        }
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 95 * TICKS_PER_BAR) > value_at(target, 88 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 111: all six lanes placed and resolve on an A-major chord.
        let final_bar = 111;
        for device in 1..=6 {
            assert!(
                demo.state
                    .arrangement
                    .placement_at(device, final_bar)
                    .is_some(),
                "lane {device} misses the final bar"
            );
        }
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let a_triad = [Pitch::A, Pitch::CSharp, Pitch::E];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, final_bar);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| a_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an A-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::A),
                "lane {device}'s final chord has no tonic A"
            );
        }
        let bass = pattern_at(2, final_bar);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| a_major.contains(&note.pitch)),
            "the final bass line leaves A major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::A,
            "the final bass note does not resolve on A"
        );
        let drums = pattern_at(1, final_bar);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn made_to_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[15];
        let end_tick = 112 * TICKS_PER_BAR;
        assert_eq!(end_tick, 10752);
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
            match track.device {
                5 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1 | 2 | 3 | 4 | 6 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Made to Love lane {other}"),
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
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
            "Made To Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Made To Love is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Made To Love is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 6,
            "Made To Love has one clip envelope per machine"
        );
    }

    #[test]
    fn made_to_love_effects_are_on_and_fed() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;

        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(
            drums.global_sends[0] > 0.0,
            "the drums feed the rack room reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let piano = &devices[2].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0,
            "the piano feeds the rack reverb"
        );

        let clavinet = &devices[3].mix;
        assert_eq!(clavinet.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(
            Routing::from_index(clavinet.slots[0].routing),
            Routing::Insert
        );
        assert!(clavinet.slots[0].on && clavinet.sends[0] > 0.0);
        assert!(
            clavinet.global_sends[0] > 0.0,
            "the clavinet feeds the rack reverb"
        );

        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );

        let strings = &devices[5].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0,
            "the strings feed the rack reverb"
        );

        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(
            global.slots[1].knobs[2] < 0.4,
            "the rack delay is subtle, not a lead effect"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_high > global.eq_low,
            "the rack EQ carries a bright Motown balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn made_to_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "PUNCH BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "MOTOWN");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let clav = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));

        let strings = devices[5].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[5].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));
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
                    .unwrap_or_else(|| {
                        panic!("{} names a missing device {}", demo.name, track.device)
                    });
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
                let envelope_kind =
                    DeviceKind::from_name(&device.kind).expect("a known device kind");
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
        assert_eq!(full_songs, 16, "expected sixteen full songs");
    }

    #[test]
    fn dance_songs_end_every_drop_on_a_fill_or_turnaround() {
        let demos = songs();
        let pattern_at = |demo: &Demo, device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| {
                    panic!("{} lane {device} has no placement at bar {bar}", demo.name)
                });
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
}
