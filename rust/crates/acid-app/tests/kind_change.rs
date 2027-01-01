//! Changing a rack slot's device kind in place: identity, sound-state carry, pattern-language transfer, clip
//! envelopes, song clips, solo membership and what the bus publishes.

use std::sync::Arc;

use acid_app::arrangement::ClipRef;
use acid_app::automation::{AutomationTarget, ClipEnvelope};
use acid_app::device::{ChangeKindError, DeviceKind, KindChange, Rack, Scheme, Transport};
use acid_app::fm_banks::FmVoice;
use acid_app::knobs::Knob;
use acid_app::midi::route::{Channel, InputFilter, Ports, Role};
use acid_app::persist::SavedState;
use acid_app::state::SharedState;
use acid_core::adsr::AmpEnvSettings;
use acid_core::bank::PatternBank;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;

fn rack() -> Rack {
    Rack::from_saved(&SavedState::default())
}

fn pattern_with_steps(steps: &[usize], pitch: Pitch) -> Pattern {
    let mut pattern = Pattern::empty_in(Grid::Sixteenth);
    for &step in steps {
        pattern.steps[step] = Step::note(pitch, 0);
    }
    pattern
}

fn envelope(device: usize) -> ClipEnvelope {
    ClipEnvelope {
        target: AutomationTarget::Volume { device },
        points: Vec::new(),
    }
}

fn custom_lfo() -> Setting {
    Setting {
        rate: 0.61,
        shape: Shape::Square,
        dest: Dest::Amp,
        depth: 0.82,
        retrigger: 5,
        on: true,
    }
}

fn custom_env() -> AmpEnvSettings {
    AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    }
    .clamped()
}

#[test]
fn changing_a_selected_devices_kind_keeps_identity_mix_mute_and_selection() {
    let mut rack = rack();
    rack.rename(0, "BASS");
    rack.set_scheme(0, Scheme::SynthNeon);
    let inputs = InputFilter {
        ports: Ports::Named(vec!["My Port".to_string()]),
        channel: Channel::One(3),
        role: Role::ControlOnly,
    };
    rack.set_inputs(0, inputs.clone());
    rack.click_mute(0, false);
    rack.bank_mut().select(5);
    let state = Arc::clone(&rack.devices()[0].state);
    Knob::Cutoff.publish(&state, 0.8);
    Knob::Resonance.publish(&state, 0.27);
    state.volume.set(0.42);
    state.swing.set(0.6);
    state.pan.set(-0.3);
    state.sends[0].set(0.2);
    state.eq_mid.set(0.7);
    state.set_random_density(0.65);
    state.set_force_key(true);
    rack.set_transport(Transport::Playing);
    let number = rack.devices()[0].number;
    let old_state = rack.state_arc();
    let old_bus = rack.hold();

    let change = rack.change_kind(0, DeviceKind::Sampler).unwrap();
    assert_eq!(change, KindChange::default());

    let device = &rack.devices()[0];
    assert_eq!(device.kind(), DeviceKind::Sampler);
    assert_eq!(device.number, number);
    assert_eq!(device.name, "BASS");
    assert_eq!(device.scheme, Scheme::SynthNeon);
    assert_eq!(rack.inputs(0), Some(&inputs));
    assert!(device.state.is_muted());
    assert_eq!(device.bank.current(), 5);
    assert!(
        device.state.is_playing(),
        "the new machine joins the transport"
    );
    assert!((device.state.volume.get() - 0.42).abs() < 1e-6);
    assert!((device.state.swing.get() - 0.6).abs() < 1e-6);
    assert!((device.state.pan.get() + 0.3).abs() < 1e-6);
    assert!((device.state.sends[0].get() - 0.2).abs() < 1e-6);
    assert!((device.state.eq_mid.get() - 0.7).abs() < 1e-6);
    assert!((Knob::Cutoff.read(&device.state) - 0.8).abs() < 1e-6);
    assert!((Knob::Resonance.read(&device.state) - 0.27).abs() < 1e-6);
    assert!((device.state.random_density() - 0.65).abs() < 1e-6);
    assert!(device.state.force_key());

    assert!(!Arc::ptr_eq(&old_state, &device.state));
    let held = rack.hold();
    assert!(!Arc::ptr_eq(&old_bus, &held));
    assert!(Arc::ptr_eq(&held.slots[0], &device.state));
    assert_eq!(held.slots[0].kind, DeviceKind::Sampler);
    assert_eq!(held.numbers, vec![number]);
    assert_eq!(held.routes, vec![inputs]);
}

#[test]
fn changing_an_unselected_device_leaves_the_selection_and_neighbours_alone() {
    let mut rack = rack();
    let second = rack
        .add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.rename(second, "SECOND");
    rack.select(0);
    let first_state = Arc::clone(&rack.devices()[0].state);
    let old_second_state = Arc::clone(&rack.devices()[second].state);

    let change = rack.change_kind(second, DeviceKind::Fm).unwrap();
    assert_eq!(
        change,
        KindChange {
            lost: 0,
            converted: 1
        }
    );
    assert_eq!(rack.selected(), 0, "the selection stays on its device");
    assert!(Arc::ptr_eq(&rack.devices()[0].state, &first_state));
    assert_eq!(rack.devices()[0].kind(), DeviceKind::Acid);
    assert_eq!(rack.devices()[second].kind(), DeviceKind::Fm);
    assert_eq!(rack.devices()[second].name, "SECOND");
    assert!(!Arc::ptr_eq(
        &rack.devices()[second].state,
        &old_second_state
    ));

    let held = rack.hold();
    assert!(Arc::ptr_eq(&held.slots[0], &first_state));
    assert!(Arc::ptr_eq(&held.slots[1], &rack.devices()[second].state));
    assert_eq!(held.slots[1].kind, DeviceKind::Fm);

    // Same kind is a no-op: no rebuild and no new bus.
    let state = Arc::clone(&rack.devices()[second].state);
    let bus = rack.hold();
    assert_eq!(
        rack.change_kind(second, DeviceKind::Fm).unwrap(),
        KindChange::default()
    );
    assert!(Arc::ptr_eq(&rack.devices()[second].state, &state));
    assert!(Arc::ptr_eq(&rack.hold(), &bus));

    // A missing index is refused and changes nothing.
    assert_eq!(
        rack.change_kind(99, DeviceKind::Acid),
        Err(ChangeKindError::NoSuchDevice)
    );
    assert_eq!(rack.devices().len(), 2);
}

#[test]
fn bank_patterns_keep_convert_or_clear_and_counts_match_the_content_count() {
    let mut rack = rack();
    let step = pattern_with_steps(&[0, 4], Pitch::A);
    let other = pattern_with_steps(&[8], Pitch::C);
    let mut bank = PatternBank::new_empty();
    bank.replace(0, step);
    bank.replace(5, other);
    bank.replace(7, Pattern::empty_in(Grid::ThirtySecond));
    bank.select(5);
    rack.device_mut_at(0).expect("one device").bank = bank;
    rack.devices()[0].state.set_pattern(Arc::new(other));
    rack.devices()[0].state.set_pattern_index(5);

    // Steps -> Steps keeps every pattern verbatim and counts nothing.
    let content = rack.pattern_content_count(0);
    assert_eq!(content, 2);
    let keep = rack.change_kind(0, DeviceKind::Sampler).unwrap();
    assert_eq!(keep, KindChange::default());
    let kept = &rack.devices()[0];
    assert_eq!(kept.kind(), DeviceKind::Sampler);
    assert_eq!(kept.bank.get(0), &step);
    assert_eq!(kept.bank.get(5), &other);
    assert_eq!(kept.bank.get(7), &Pattern::empty_in(Grid::ThirtySecond));
    assert_eq!(kept.bank.current(), 5);
    assert_eq!(*kept.state.pattern(), other);

    // Steps -> Notes converts through `notes_from_steps`, keeps the step half, and preserves the grid.
    let convert = rack.change_kind(0, DeviceKind::Fm).unwrap();
    assert_eq!(
        convert,
        KindChange {
            lost: 0,
            converted: 2
        }
    );
    let converted = &rack.devices()[0];
    assert_eq!(converted.bank.get(0).notes, step.notes_from_steps().notes);
    assert_eq!(converted.bank.get(0).steps, step.steps);
    assert_eq!(converted.bank.get(5).notes, other.notes_from_steps().notes);
    assert_eq!(
        converted.bank.get(7),
        &Pattern::empty_in(Grid::ThirtySecond)
    );
    assert_eq!(converted.bank.current(), 5);
    assert_eq!(
        *converted.state.pattern(),
        *converted.bank.current_pattern()
    );
    assert_eq!(rack.pattern_content_count(0), 2);
    assert_eq!(
        acid_app::device::kind_change_notice("ACID 1", DeviceKind::Fm, convert),
        "changed ACID 1 to FM; 2 patterns converted"
    );

    // Notes -> Hits clears every non-empty pattern, drops the empties to `empty_in(grid)`, and counts the loss.
    let before_clear = rack.pattern_content_count(0);
    let clear = rack.change_kind(0, DeviceKind::Drums).unwrap();
    assert_eq!(
        clear,
        KindChange {
            lost: before_clear,
            converted: 0
        }
    );
    let cleared = &rack.devices()[0];
    assert_eq!(cleared.bank.get(0), &Pattern::empty_in(Grid::Sixteenth));
    assert_eq!(cleared.bank.get(5), &Pattern::empty_in(Grid::Sixteenth));
    assert_eq!(cleared.bank.get(7), &Pattern::empty_in(Grid::ThirtySecond));
    assert!(cleared.bank.get(0).notes().next().is_none());
    assert!(cleared.bank.get(0).steps.iter().all(|step| !step.on));
    assert_eq!(rack.pattern_content_count(0), 0);
    assert_eq!(
        acid_app::device::kind_change_notice("ACID 1", DeviceKind::Drums, clear),
        format!("changed ACID 1 to DRUMS; {} patterns cleared", before_clear)
    );

    // A hit pattern counts as content in Hits and clears into a step language.
    let mut drum_rack = Rack::from_saved(&SavedState::default());
    let drum_index = drum_rack.add(DeviceKind::Drums).expect("room for DRUMS");
    let mut hits = Pattern::empty_in(Grid::Sixteenth);
    hits.steps[0].hit(acid_core::drums::Drum::Kick, false);
    drum_rack.device_mut_at(drum_index).expect("drums").bank = {
        let mut bank = PatternBank::new_empty();
        bank.replace(0, hits);
        bank
    };
    drum_rack.devices()[drum_index]
        .state
        .set_pattern(Arc::new(hits));
    assert_eq!(drum_rack.pattern_content_count(drum_index), 1);
    let drum_clear = drum_rack.change_kind(drum_index, DeviceKind::Acid).unwrap();
    assert_eq!(
        drum_clear,
        KindChange {
            lost: 1,
            converted: 0
        }
    );
    assert_eq!(drum_rack.devices()[drum_index].kind(), DeviceKind::Acid);
    assert_eq!(
        *drum_rack.devices()[drum_index].bank.get(0),
        Pattern::empty_in(Grid::Sixteenth)
    );
}

#[test]
fn the_live_current_slot_pattern_is_merged_before_count_and_conversion() {
    let mut rack = rack();
    let empty = Pattern::empty_in(Grid::Sixteenth);
    rack.device_mut_at(0).expect("one device").bank = {
        let mut bank = PatternBank::new_empty();
        bank.replace(0, empty);
        bank
    };
    let live = pattern_with_steps(&[3], Pitch::E);
    rack.devices()[0].state.set_pattern(Arc::new(live));
    rack.devices()[0].state.set_pattern_index(0);
    assert_eq!(
        rack.pattern_content_count(0),
        1,
        "the live pattern is counted before the change"
    );

    let change = rack.change_kind(0, DeviceKind::Fm).unwrap();
    assert_eq!(
        change,
        KindChange {
            lost: 0,
            converted: 1
        }
    );
    let converted = rack.devices()[0].bank.get(0);
    assert_eq!(converted.notes, live.notes_from_steps().notes);
    assert_eq!(converted.steps, live.steps);
    assert_eq!(
        *rack.devices()[0].state.pattern(),
        *rack.devices()[0].bank.current_pattern()
    );
}

#[test]
fn clip_envelopes_are_carried_for_kept_and_converted_slots_and_dropped_when_cleared() {
    let mut rack = rack();
    let step = pattern_with_steps(&[0], Pitch::A);
    let mut bank = PatternBank::new_empty();
    bank.replace(0, step);
    bank.replace(5, step);
    bank.replace(9, step);
    rack.device_mut_at(0).expect("one device").bank = bank;
    rack.devices()[0].state.set_pattern(Arc::new(step));
    let device = rack.device_mut_at(0).expect("one device");
    device.set_clip_envelopes(0, vec![envelope(1)]);
    device.set_clip_envelopes(5, vec![envelope(1)]);
    device.set_clip_envelopes(9, vec![envelope(1)]);

    // Keep: Steps -> Steps carries every envelope and pattern.
    let keep = rack.change_kind(0, DeviceKind::Sampler).unwrap();
    assert_eq!(keep, KindChange::default());
    for slot in [0, 5, 9] {
        assert_eq!(
            rack.devices()[0].clip_envelopes(slot).len(),
            1,
            "slot {slot} kept its envelope"
        );
    }

    // Converted: Steps -> Notes keeps every envelope with its converted pattern.
    let convert = rack.change_kind(0, DeviceKind::Fm).unwrap();
    assert_eq!(convert.converted, 3);
    assert_eq!(convert.lost, 0);
    for slot in [0, 5, 9] {
        assert_eq!(
            rack.devices()[0].clip_envelopes(slot).len(),
            1,
            "slot {slot} kept its envelope across conversion"
        );
    }

    // Cleared: Notes -> Hits drops the envelopes of every lost slot.
    let clear = rack.change_kind(0, DeviceKind::Drums).unwrap();
    assert_eq!(clear.lost, 3);
    for slot in [0, 5, 9] {
        assert!(
            rack.devices()[0].clip_envelopes(slot).is_empty(),
            "slot {slot}'s envelope dropped with its cleared pattern"
        );
    }
}

#[test]
fn owned_song_clips_convert_and_clear_and_linked_clips_follow_their_bank_slot() {
    let mut rack = rack();
    let number = rack.devices()[0].number;
    let step = pattern_with_steps(&[0, 4], Pitch::A);
    let empty = Pattern::empty_in(Grid::Sixteenth);
    rack.device_mut_at(0).expect("one device").bank = {
        let mut bank = PatternBank::new_empty();
        bank.replace(0, step);
        bank
    };
    rack.devices()[0].state.set_pattern(Arc::new(step));
    rack.arrangement_mut()
        .owned_bar_with_envelopes(number, 0, step, vec![envelope(number)]);
    rack.arrangement_mut().owned_bar(number, 1, empty);
    rack.arrangement_mut()
        .record_launch(number, 2, PatternBank::id_of(0));

    assert_eq!(
        rack.pattern_content_count(0),
        2,
        "one non-empty bank slot plus one non-empty owned clip"
    );
    let convert = rack.change_kind(0, DeviceKind::Fm).unwrap();
    assert_eq!(
        convert,
        KindChange {
            lost: 0,
            converted: 2
        }
    );
    let track = rack.arrangement().track(number).expect("track exists");
    let owned = track
        .clips
        .iter()
        .find(|clip| clip.envelopes.len() == 1)
        .expect("the owned clip with an envelope");
    assert_eq!(owned.pattern.notes, step.notes_from_steps().notes);
    assert_eq!(owned.pattern.steps, step.steps);
    assert!(matches!(
        rack.arrangement().clip_ref_at(number, 2),
        Some(ClipRef::Bank(id)) if id == PatternBank::id_of(0)
    ));
    assert_eq!(
        rack.devices()[0].bank.get(0).notes,
        step.notes_from_steps().notes,
        "a linked clip follows its converted bank slot"
    );

    // Notes -> Hits clears the non-empty bank slot and the non-empty owned clip, and their envelopes.
    let clear = rack.change_kind(0, DeviceKind::Drums).unwrap();
    assert_eq!(
        clear,
        KindChange {
            lost: 2,
            converted: 0
        }
    );
    let track = rack.arrangement().track(number).expect("track exists");
    assert!(
        track
            .clips
            .iter()
            .all(|clip| clip.pattern == empty && clip.envelopes.is_empty()),
        "owned clips and their envelopes are cleared with the language change"
    );
    assert_eq!(rack.pattern_content_count(0), 0);
}

#[test]
fn solo_membership_survives_a_kind_change() {
    let mut rack = rack();
    rack.add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.click_solo(0, false);
    assert_eq!(rack.soloed(), vec![rack.devices()[0].number]);

    rack.change_kind(0, DeviceKind::Sampler).unwrap();
    assert!(rack.devices()[0].state.is_soloed());
    assert!(rack.devices()[0].state.solo_active());
    assert!(!rack.devices()[1].state.is_soloed());
    assert!(rack.devices()[1].state.solo_active());
    assert_eq!(rack.soloed(), vec![rack.devices()[0].number]);

    // Changing an unselected, unsoloed device leaves the solo chain alone.
    rack.change_kind(1, DeviceKind::Fm).unwrap();
    assert_eq!(rack.soloed(), vec![rack.devices()[0].number]);
    assert!(rack.devices()[0].state.is_soloed());
    assert!(!rack.devices()[1].state.is_soloed());
    assert!(rack.devices()[1].state.solo_active());
}

#[test]
fn sound_state_shared_across_the_change_carries_and_old_halves_stay_reset() {
    let mut rack = rack();
    let state = Arc::clone(&rack.devices()[0].state);
    Knob::Cutoff.publish(&state, 0.8);
    state.volume.set(0.5);

    // Acid -> Sampler: the tone dials carry because both kinds have a tone stage.
    rack.change_kind(0, DeviceKind::Sampler).unwrap();
    assert!((Knob::Cutoff.read(rack.state()) - 0.8).abs() < 1e-6);

    // Sampler -> PolySampler: patches, LFOs and the amp envelope all carry.
    let sampler = Arc::clone(&rack.devices()[0].state);
    sampler.set_lfo(0, custom_lfo());
    sampler.set_amp_env(custom_env());
    sampler.set_want_patch(Some("GRAND PIANO".to_string()));
    sampler.set_zone(4);
    rack.change_kind(0, DeviceKind::PolySampler).unwrap();
    let poly = Arc::clone(&rack.devices()[0].state);
    assert_eq!(poly.lfo(0), custom_lfo());
    assert_eq!(poly.amp_env(), custom_env());
    assert_eq!(poly.want_patch().as_deref(), Some("GRAND PIANO"));
    assert_eq!(poly.zone(), 4);

    // PolySampler -> Acid: tone dials carry; LFOs, patch and amp envelope reset to a fresh Acid's.
    rack.change_kind(0, DeviceKind::Acid).unwrap();
    let acid = Arc::clone(&rack.devices()[0].state);
    assert!((Knob::Cutoff.read(&acid) - 0.8).abs() < 1e-6);
    assert_eq!(acid.lfo(0), Setting::default());
    assert_eq!(acid.want_patch(), None);
    assert_eq!(acid.zone(), 0);
    assert_eq!(acid.amp_env(), AmpEnvSettings::fm_launch());

    // Round trip back to the sampler family: patch, zone and LFOs do not resurrect.
    rack.change_kind(0, DeviceKind::PolySampler).unwrap();
    let poly = Arc::clone(&rack.devices()[0].state);
    assert_eq!(poly.want_patch(), None);
    assert_eq!(poly.zone(), 0);
    assert_eq!(poly.lfo(0), Setting::default());

    // To a kind without a tone stage: the seven dials reset, the volume travels.
    let fresh_drums = SharedState::for_kind(DeviceKind::Drums);
    rack.change_kind(0, DeviceKind::Drums).unwrap();
    let drums = &rack.devices()[0].state;
    assert!((drums.volume.get() - 0.5).abs() < 1e-6);
    assert!((Knob::Cutoff.read(drums) - Knob::Cutoff.read(&fresh_drums)).abs() < 1e-6);
    assert!((Knob::Resonance.read(drums) - Knob::Resonance.read(&fresh_drums)).abs() < 1e-6);

    // A drum kit is kind-specific: Drums -> Acid -> Drums comes back on the default kit.
    let mut kit = acid_core::drums::default_kit();
    kit.name = "808".to_string();
    rack.devices()[0].state.adopt_kit(kit);
    rack.change_kind(0, DeviceKind::Acid).unwrap();
    rack.change_kind(0, DeviceKind::Drums).unwrap();
    assert_eq!(
        rack.devices()[0].state.kit().name,
        acid_core::drums::DEFAULT_KIT_NAME
    );

    // An FM voice is kind-specific too: Fm -> Acid -> Fm starts Fm on a fresh voice.
    rack.change_kind(0, DeviceKind::Fm).unwrap();
    rack.devices()[0].state.set_want_fm_patch(Some(FmVoice {
        bank: "takka".to_string(),
        name: "VOICE".to_string(),
    }));
    rack.change_kind(0, DeviceKind::Acid).unwrap();
    rack.change_kind(0, DeviceKind::Fm).unwrap();
    assert_eq!(rack.devices()[0].state.want_fm_patch(), None);
}
