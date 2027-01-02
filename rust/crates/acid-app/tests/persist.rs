#![allow(clippy::field_reassign_with_default)]
//! The save file: round-trip, atomicity, and the two conversions between disk and running state.

use acid_app::device::{DeviceKind, MAX_DEVICES, Rack, Scheme};
use acid_app::effects::{EffectKind, Routing};
use acid_app::midi::route::{Channel, InputFilter, Ports, Role};
use acid_app::persist::{
    BankDocument, RackDocument, SaveTarget, bank_kind_notice, bank_path, checked_version,
    delete_bank, delete_rack, delete_song, document_name, export_song, free_bank_name,
    free_rack_name, free_song_name, import_song, list_banks, list_racks, list_songs, load_bank,
    load_rack, load_song, new_song, rack_path, save_bank, save_rack, save_song, save_target,
    session_song_file,
};
use acid_app::persist::{
    ENV_DATA_DIR, Knobs, SAVE_VERSION, SavedDevice, SavedFm, SavedInputs, SavedJunior, SavedRandom,
    SavedRepeatRandom, SavedSlot, SavedState, data_dir, load, load_or_default, open,
    performance_from_saved, performance_layers_from_saved, rack_to_saved, sanitize, save,
    saved_performance_from_map, saved_to_shared, shared_to_saved, unopened_ports, wanted_kits,
};

use acid_app::ui::scale::Scale;
use acid_core::bank::PatternBank;
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Pattern, Step};
use acid_core::pitch::Pitch;

use std::sync::Arc;

use acid_app::fm_banks::FmVoice;
use acid_core::lfo::{Dest, Setting, Shape};

use acid_app::persist::{SavedLfo, SavedSampler, saved_device_to_shared};
use acid_app::state::{AtomicF32, DEFAULT_BPM};

/// The rate every sampler test here decodes at, so a patch compiled in a test and the app's own path agree.
const RATE: f32 = 48_000.0;

#[test]
fn a_document_name_has_to_be_a_name_and_not_a_path() {
    assert_eq!(document_name("Acid 1").as_deref(), Some("Acid 1"));
    assert_eq!(document_name("  Acid 1  ").as_deref(), Some("Acid 1"));
    assert_eq!(
        document_name(&"x".repeat(48)).as_deref(),
        Some("x".repeat(48).as_str())
    );
    for bad in [
        "",
        "   ",
        "../escape",
        "a/b",
        "a\\b",
        ".hidden",
        "a:b",
        "a?b",
        &"x".repeat(49),
    ] {
        assert_eq!(document_name(bad), None, "{bad:?} should be refused");
    }
}

#[test]
fn songs_round_trip_and_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState {
        bpm: 137.0,
        song: Some("Acid 1".to_string()),
        ..Default::default()
    };
    save_song(dir.path(), "Acid 1", &saved).unwrap();
    save_song(dir.path(), "Another", &saved).unwrap();

    assert_eq!(
        list_songs(dir.path()),
        vec!["Acid 1".to_string(), "Another".to_string()],
        "listed by name, sorted"
    );
    let back = load_song(dir.path(), "Acid 1").unwrap();
    assert!(
        (back.bpm - 137.0).abs() < 1e-6,
        "the song is the whole session"
    );
    assert_eq!(back.song.as_deref(), Some("Acid 1"));
    assert_eq!(
        back.version, SAVE_VERSION,
        "songs carry the current format version like the session file"
    );

    // A name that cannot be a file is refused rather than written somewhere surprising.
    assert!(save_song(dir.path(), "../oops", &saved).is_err());
    assert_eq!(list_songs(dir.path()).len(), 2, "and nothing was written");
}

/// A song file names the file it is in, not the song it came from: the field is what a restart seeds the session's file from, so
/// a copy written under a new name must not leave the copy pointing back at the original.
#[test]
fn a_saved_song_names_the_file_it_lands_in() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState {
        song: Some("Acid 1".to_string()),
        ..SavedState::default()
    };
    save_song(dir.path(), "Acid 2", &saved).unwrap();
    assert_eq!(
        load_song(dir.path(), "Acid 2").unwrap().song.as_deref(),
        Some("Acid 2"),
        "a copy names the file it was written to, not the song it was copied from"
    );
}

/// A session's name is not its file. A demo and a `NEW` song are named with nothing written under the name yet, so a launch
/// that took the name for a file would have the next `SAVE` write `songs/New song.json` — over whatever the player had there.
#[test]
fn a_session_claims_a_song_file_only_when_the_file_is_there() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        session_song_file(dir.path(), None),
        None,
        "a session with no name came from no file"
    );
    assert_eq!(
        session_song_file(dir.path(), Some("New song")),
        None,
        "a demo's name has nothing on disk behind it"
    );
    save_song(dir.path(), "Acid 1", &SavedState::default()).unwrap();
    assert_eq!(
        session_song_file(dir.path(), Some("Acid 1")),
        Some("Acid 1".to_string()),
        "a name with a file behind it is the file the session is on"
    );
    assert_eq!(
        session_song_file(dir.path(), Some("../oops")),
        None,
        "and a name that is not a name names no file, whatever is beside the data directory"
    );
}

#[test]
fn a_new_song_starts_from_the_starter_phrase_and_nothing_else() {
    let song = new_song();
    assert_eq!(
        song.version, SAVE_VERSION,
        "a new song is written in today's format"
    );
    assert_eq!(*song.devices[0].bank.get(0), acid_core::factory::starter());
    assert!(
        song.devices[0]
            .bank
            .get(1)
            .steps
            .iter()
            .all(|step| !step.on),
        "only the first pattern carries notes"
    );
    assert!((song.bpm - acid_core::timing::DEFAULT_BPM).abs() < 1e-6);
    assert_eq!(song.song, None, "a new song has no name until it is saved");
}

#[test]
fn deleting_a_song_removes_its_file_and_refuses_a_bad_name() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState::default();
    save_song(dir.path(), "Doomed", &saved).unwrap();
    assert_eq!(list_songs(dir.path()), vec!["Doomed".to_string()]);

    delete_song(dir.path(), "Doomed").unwrap();
    assert!(list_songs(dir.path()).is_empty());
    assert!(
        delete_song(dir.path(), "Doomed").is_err(),
        "a second delete fails"
    );
    assert!(
        delete_song(dir.path(), "../oops").is_err(),
        "a path is not a name"
    );
}

/// The free-name rule both save paths share: a taken name lands beside its namesake, and the result is always a name
/// that could be saved — a suffix never pushes it past the limit.
#[test]
fn a_free_name_is_the_wanted_one_or_a_numbered_neighbour() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState::default();
    assert_eq!(free_song_name(dir.path(), "Acid 1"), "Acid 1");

    save_song(dir.path(), "Acid 1", &saved).unwrap();
    assert_eq!(free_song_name(dir.path(), "Acid 1"), "Acid 1 (2)");
    save_song(dir.path(), "Acid 1 (2)", &saved).unwrap();
    assert_eq!(free_song_name(dir.path(), "Acid 1"), "Acid 1 (3)");

    // A name at the limit still leaves room for the suffix, or the "free" name would be one that cannot be saved.
    let long = "y".repeat(48);
    save_song(dir.path(), &long, &saved).unwrap();
    let beside = free_song_name(dir.path(), &long);
    assert_ne!(beside, long);
    assert!(
        document_name(&beside).is_some(),
        "a free name is a saveable name: {beside:?}"
    );
    save_song(dir.path(), &beside, &saved).unwrap();
}

#[test]
fn the_performance_map_round_trips_through_json() {
    use acid_app::midi::performance::{DeviceScope, MidiInput, PerformanceTarget};

    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState::default();
    let mut map = performance_from_saved(&saved.performance);
    map.bind(
        MidiInput::Cc {
            channel: Some(2),
            cc: 22,
        },
        PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        },
    );
    saved.performance = saved_performance_from_map(&map);
    save(dir.path(), &saved).unwrap();
    let loaded = load(dir.path()).unwrap().unwrap();
    let map = performance_from_saved(&loaded.performance);
    assert_eq!(
        map.input_for_target(PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: acid_app::knobs::Knob::Cutoff,
        }),
        Some(MidiInput::Cc {
            channel: Some(2),
            cc: 22
        }),
        "a learned rig survives a restart"
    );
}
#[test]
fn a_map_learned_after_a_template_saves_and_reloads_as_custom() {
    use acid_app::midi::performance::{MidiInput, PerformanceTarget};

    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.apply_template("E-MU Xboard25");
    rack.performance().bind(
        MidiInput::Cc {
            channel: Some(0),
            cc: 30,
        },
        PerformanceTarget::Play,
    );
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.performance.template, None);
    save(dir.path(), &saved).unwrap();
    let loaded = sanitized(load(dir.path()).unwrap().unwrap());
    assert_eq!(loaded.performance.template, None);
    let map = performance_from_saved(&loaded.performance);
    assert_eq!(
        map.input_for_target(PerformanceTarget::Play),
        Some(MidiInput::Cc {
            channel: Some(0),
            cc: 30
        })
    );
}

fn sanitized(mut state: SavedState) -> SavedState {
    sanitize(&mut state);
    state
}

#[test]
fn every_wave_survives_a_round_trip() {
    // The switch used to be clipped to two faces on load, which turned SINE and TRIANGLE into SQUARE.
    let dir = tempfile::tempdir().unwrap();
    for wave in acid_core::oscillator::Waveform::ALL {
        let mut saved = SavedState::default();
        saved.devices[0].knobs.waveform = wave.index() as u8;
        save(dir.path(), &saved).unwrap();
        assert_eq!(
            load(dir.path()).unwrap().unwrap().devices[0].knobs.waveform,
            wave.index() as u8,
            "{wave:?} came back as another wave"
        );
    }
}

#[test]
fn a_missing_file_is_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(load(dir.path()).unwrap().is_none());
}

#[test]
fn state_round_trips_through_json() {
    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState {
        bpm: 143.0,
        ..Default::default()
    };
    saved.devices[0].swing = 0.25;
    saved.devices[0].knobs.cutoff = 0.42;
    saved.devices[0].bank.select(5);
    save(dir.path(), &saved).unwrap();

    let back = load(dir.path()).unwrap().expect("state.json should exist");
    assert!((back.bpm - 143.0).abs() < 1e-6);
    assert!((back.devices[0].swing - 0.25).abs() < 1e-6);
    assert!((back.devices[0].knobs.cutoff - 0.42).abs() < 1e-6);
    assert_eq!(back.devices[0].bank.current(), 5);
}

#[test]
fn corrupt_json_reports_an_error_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), b"{ not json").unwrap();
    let err = load(dir.path()).unwrap_err();
    assert!(
        format!("{err}").to_lowercase().contains("state"),
        "unhelpful error: {err}"
    );
    // A failed load must not overwrite the user's file.
    let untouched = std::fs::read(dir.path().join("state.json")).unwrap();
    assert_eq!(untouched, b"{ not json");
}

#[test]
fn the_chosen_midi_port_round_trips_and_an_old_file_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState {
        midi_input: Some("Launchkey MIDI".to_string()),
        ..Default::default()
    };
    save(dir.path(), &saved).unwrap();
    assert_eq!(
        load(dir.path()).unwrap().unwrap().midi_input.as_deref(),
        Some("Launchkey MIDI")
    );

    // A file written before the field existed must still load, with no preference — and nothing may panic.
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&text).unwrap();
    legacy.as_object_mut().unwrap().remove("midi_input");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    assert_eq!(load(dir.path()).unwrap().unwrap().midi_input, None);
}

#[test]
fn the_hover_help_switch_round_trips_and_an_old_file_gets_it_on() {
    let dir = tempfile::tempdir().unwrap();
    save(
        dir.path(),
        &SavedState {
            tooltips: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        !load(dir.path()).unwrap().unwrap().tooltips,
        "off stays off"
    );

    // A file written before the field existed opens with the hints on, because help should not have to be found.
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&text).unwrap();
    legacy.as_object_mut().unwrap().remove("tooltips");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    assert!(load(dir.path()).unwrap().unwrap().tooltips);
}

#[test]
fn per_device_random_settings_round_trip_through_a_rack_document() {
    use acid_app::ui::randomise::RandomMode;

    let mut rack = Rack::from_saved(&SavedState::default());
    let mut indices = vec![0usize];
    for kind in [
        DeviceKind::Sampler,
        DeviceKind::Chopper,
        DeviceKind::RePlayer,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Junior,
        DeviceKind::Texzy,
    ] {
        indices.push(rack.add(kind).expect("room for the device"));
    }
    let settings = [
        (0.1f32, Scale::Major, RandomMode::Mono),
        (0.2, Scale::Minor, RandomMode::Poly),
        (0.3, Scale::Dorian, RandomMode::Mono),
        (0.4, Scale::MinorPentatonic, RandomMode::Poly),
        (0.5, Scale::MajorPentatonic, RandomMode::Mono),
        (0.6, Scale::Chromatic, RandomMode::Poly),
        (0.7, Scale::Minor, RandomMode::Mono),
        (0.8, Scale::Dorian, RandomMode::Poly),
    ];
    for (index, (density, scale, mode)) in indices.iter().zip(settings) {
        let state = &rack.devices()[*index].state;
        state.set_random_density(density);
        state.set_random_scale(scale);
        state.set_random_mode(mode);
    }

    let saved = rack_to_saved(&rack);
    for (position, (density, scale, mode)) in settings.iter().enumerate() {
        assert_eq!(
            saved.devices[position].random,
            SavedRandom {
                density: *density,
                scale: scale.index() as u8,
                mono: mode.mono(),
                force_key: false,
            },
            "device {position} writes its own density, scale and mode"
        );
    }

    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let loaded = load_or_default(dir.path());
    let rebuilt = Rack::from_saved(&loaded);
    for (position, (density, scale, mode)) in settings.into_iter().enumerate() {
        let state = &rebuilt.devices()[position].state;
        assert!(
            (state.random_density() - density).abs() < 1e-6,
            "device {position}: density {density} survives the file"
        );
        assert_eq!(
            state.random_scale(),
            scale,
            "device {position}: scale survives the file"
        );
        assert_eq!(
            state.random_mode(),
            mode,
            "device {position}: mode survives the file"
        );
    }
}

#[test]
fn saved_random_fields_follow_repeat_random_and_no_session_density_remains() {
    use acid_app::ui::randomise::RandomMode;

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let state = &rack.devices()[index].state;
    state.set_random_density(0.25);
    state.set_random_scale(Scale::Dorian);
    state.set_random_mode(RandomMode::Mono);

    let saved = rack_to_saved(&rack);
    let device_text = serde_json::to_string(&saved.devices[index]).unwrap();
    let repeat_random = device_text
        .find("\"repeat_random\"")
        .expect("repeat_random is written");
    let random = device_text.find("\"random\"").expect("random is written");
    assert!(
        repeat_random < random,
        "random is appended after repeat_random: {device_text}"
    );
    let tail = &device_text[random..];
    let density = tail.find("\"density\"").expect("density is written");
    let scale = tail.find("\"scale\"").expect("scale is written");
    let mono = tail.find("\"mono\"").expect("mono is written");
    assert!(density < scale, "density comes before scale");
    assert!(scale < mono, "scale comes before mono");

    let value = serde_json::to_value(&saved).unwrap();
    let object = value.as_object().unwrap();
    assert!(
        !object.contains_key("density"),
        "the session document no longer carries a density"
    );
    assert!(
        !object.contains_key("scale"),
        "the session document no longer carries a scale"
    );
}

#[test]
fn a_document_without_random_fields_opens_every_device_on_the_defaults() {
    use acid_app::ui::randomise::RandomMode;

    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    {
        let state = &rack.devices()[sampler].state;
        state.set_random_density(0.9);
        state.set_random_scale(Scale::Minor);
        state.set_random_mode(RandomMode::Mono);
    }
    let mut value = serde_json::to_value(rack_to_saved(&rack)).unwrap();
    value["version"] = serde_json::json!(53);
    for device in value["devices"].as_array_mut().unwrap() {
        device.as_object_mut().unwrap().remove("random");
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(opened.version, SAVE_VERSION);
    for device in &opened.devices {
        assert_eq!(
            device.random,
            SavedRandom::default(),
            "{} opens on the per-device RANDOM defaults",
            device.name
        );
    }
    let rebuilt = Rack::from_saved(&opened);
    for device in rebuilt.devices() {
        assert!((device.state.random_density() - 0.5).abs() < 1e-6);
        assert_eq!(device.state.random_scale(), Scale::Chromatic);
        assert_eq!(device.state.random_mode(), RandomMode::Poly);
    }
}

#[test]
fn missing_random_subfields_default_independently() {
    let rack = Rack::from_saved(&SavedState::default());
    let state = &rack.devices()[0].state;
    state.set_random_density(0.25);
    state.set_random_scale(Scale::Dorian);
    state.set_random_mode(acid_app::ui::randomise::RandomMode::Mono);
    let full = serde_json::to_value(rack_to_saved(&rack)).unwrap();

    for field in ["density", "scale", "mono"] {
        let mut value = full.clone();
        for device in value["devices"].as_array_mut().unwrap() {
            device["random"].as_object_mut().unwrap().remove(field);
        }
        let saved: SavedState = serde_json::from_value(value).unwrap();
        let random = saved.devices[0].random;
        match field {
            "density" => {
                assert!((random.density - 0.5).abs() < 1e-6, "density defaults");
                assert_eq!(random.scale, Scale::Dorian.index() as u8);
                assert!(random.mono, "mono survives");
            }
            "scale" => {
                assert!((random.density - 0.25).abs() < 1e-6);
                assert_eq!(random.scale, 0, "scale defaults to CHROM");
                assert!(random.mono);
            }
            "mono" => {
                assert!((random.density - 0.25).abs() < 1e-6);
                assert_eq!(random.scale, Scale::Dorian.index() as u8);
                assert!(!random.mono, "mono defaults to POLY");
            }
            other => panic!("unexpected field {other}"),
        }
    }
}

#[test]
fn sanitize_repairs_random_settings() {
    let mut state = SavedState::default();
    state.devices = vec![a_saved_device(1, "ACID 1", "ACID")];
    state.devices[0].random = SavedRandom {
        density: 7.5,
        scale: 200,
        mono: true,
        force_key: true,
    };
    sanitize(&mut state);
    assert_eq!(state.devices[0].random.density, 1.0);
    assert_eq!(state.devices[0].random.scale as usize, Scale::ALL.len() - 1);
    assert!(state.devices[0].random.mono, "mono stays a bool");
    assert!(state.devices[0].random.force_key, "force_key stays a bool");

    state.devices[0].random.density = f32::NAN;
    state.devices[0].random.scale = 0;
    sanitize(&mut state);
    assert!(
        (state.devices[0].random.density - 0.5).abs() < 1e-6,
        "a non-finite density lands on the launch default"
    );
    assert_eq!(state.devices[0].random.scale, 0);

    state.devices[0].random.scale = 15;
    sanitize(&mut state);
    assert_eq!(
        state.devices[0].random.scale, 15,
        "the last scale byte survives sanitize"
    );

    state.devices[0].random.scale = 16;
    sanitize(&mut state);
    assert_eq!(
        state.devices[0].random.scale, 15,
        "the first byte past the catalogue clamps to the last scale"
    );
}

#[test]
fn every_saved_scale_byte_maps_back_to_its_scale_and_round_trips() {
    let mut state = SavedState::default();
    state.devices = vec![a_saved_device(1, "ACID 1", "ACID")];
    for (byte, expected) in [
        (0u8, Scale::Chromatic),
        (1, Scale::Major),
        (2, Scale::Minor),
        (3, Scale::Dorian),
        (4, Scale::MinorPentatonic),
        (5, Scale::MajorPentatonic),
        (6, Scale::Phrygian),
        (7, Scale::Lydian),
        (8, Scale::Mixolydian),
        (9, Scale::Locrian),
        (10, Scale::HarmonicMinor),
        (11, Scale::MelodicMinor),
        (12, Scale::PhrygianDominant),
        (13, Scale::Blues),
        (14, Scale::WholeTone),
        (15, Scale::HalfWholeDiminished),
    ] {
        state.devices[0].random.scale = byte;
        let rack = Rack::from_saved(&state);
        assert_eq!(
            rack.devices()[0].state.random_scale(),
            expected,
            "saved scale byte {byte}"
        );
    }

    let rack = Rack::from_saved(&state);
    for scale in Scale::ALL {
        rack.devices()[0].state.set_random_scale(scale);
        let saved = rack_to_saved(&rack);
        assert_eq!(
            saved.devices[0].random.scale as usize,
            scale.index(),
            "{scale:?} writes its catalogue byte"
        );
    }
}

#[test]
fn a_saved_file_names_its_version_and_missing_ones_open_current() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    assert_eq!(load(dir.path()).unwrap().unwrap().version, SAVE_VERSION);

    // A file written before the field existed loads and opens current.
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&text).unwrap();
    legacy.as_object_mut().unwrap().remove("version");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let old = load(dir.path()).unwrap().unwrap();
    assert_eq!(old.version, 0, "no field, no version");
    let opened = acid_app::persist::load_or_default(dir.path());
    assert_eq!(
        opened.version, SAVE_VERSION,
        "opening stamps the current version"
    );
}
#[test]
fn performance_layers_round_trip_through_json() {
    let mut multi = Rack::from_saved(&SavedState::default());
    multi.apply_template(acid_app::midi::templates::by_name("Akai APC40 Mk1").unwrap());
    multi.apply_template(acid_app::midi::templates::by_name("E-MU Xboard25").unwrap());
    let saved_multi = rack_to_saved(&multi);
    assert_eq!(saved_multi.performance.extra_layers.len(), 2);
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved_multi).unwrap();
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(text.contains("extra_layers"), "extra_layers is written");
    assert!(text.contains("Akai APC40 Mk1") && text.contains("E-MU Xboard25"));
    let loaded = load(dir.path()).unwrap().expect("multi-layer state loads");
    let loaded_layers = performance_layers_from_saved(&loaded.performance);
    assert_eq!(loaded_layers.len(), 2);
    assert_eq!(
        loaded_layers
            .iter()
            .map(|layer| layer.template.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("Akai APC40 Mk1"), Some("E-MU Xboard25")]
    );
}
#[test]
fn sanitize_repairs_and_caps_extra_performance_layers() {
    use acid_app::midi::performance::MAX_LAYERS;
    use acid_app::persist::{
        SavedBinding, SavedDeviceScope, SavedInput, SavedPerformance, SavedPerformanceLayer,
        SavedTarget,
    };
    let duplicate = SavedBinding {
        input: SavedInput::Cc {
            channel: Some(0),
            cc: 1,
        },
        target: SavedTarget::Tempo,
        source: None,
    };
    let gone = SavedBinding {
        input: SavedInput::Cc {
            channel: Some(0),
            cc: 2,
        },
        target: SavedTarget::Volume {
            device: SavedDeviceScope::Device(99),
        },
        source: None,
    };
    let layer0 = SavedPerformanceLayer {
        template: None,
        port_match: Some("A".to_string()),
        note_focus: false,
        bindings: vec![gone, duplicate.clone(), duplicate.clone()],
    };
    let mut layer1 = SavedPerformanceLayer {
        template: None,
        port_match: Some("B".to_string()),
        note_focus: false,
        bindings: Vec::new(),
    };
    for index in 0..300u16 {
        layer1.bindings.push(SavedBinding {
            input: SavedInput::Cc {
                channel: Some((index / 128) as u8),
                cc: (index % 128) as u8,
            },
            target: SavedTarget::Tempo,
            source: None,
        });
    }
    let mut extra_layers = vec![layer0, layer1];
    for _ in 0..20 {
        extra_layers.push(SavedPerformanceLayer {
            template: None,
            port_match: None,
            note_focus: false,
            bindings: Vec::new(),
        });
    }
    let mut state = SavedState {
        performance: SavedPerformance {
            extra_layers,
            ..SavedPerformance::default()
        },
        ..Default::default()
    };
    sanitize(&mut state);
    assert_eq!(
        state.performance.extra_layers.len(),
        MAX_LAYERS,
        "a hand-edited layer list is capped"
    );
    let layers = &state.performance.extra_layers;
    assert_eq!(
        layers[0].bindings.len(),
        1,
        "gone device and duplicate dropped"
    );
    assert_eq!(layers[0].bindings[0], duplicate);
    assert_eq!(layers[1].bindings.len(), 255, "remaining cap is 255");
    let total: usize = layers.iter().map(|layer| layer.bindings.len()).sum();
    assert_eq!(total, 256, "total bindings across layers stay capped");
    assert!(
        layers
            .iter()
            .flat_map(|layer| layer.bindings.iter())
            .all(|binding| binding.target
                != SavedTarget::Volume {
                    device: SavedDeviceScope::Device(99)
                }),
        "the binding to the removed device is gone"
    );
}

#[test]
fn controller_sources_round_trip_through_save_and_load() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.apply_template(acid_app::midi::templates::by_name("E-MU Xboard25").unwrap());
    let saved = rack_to_saved(&rack);
    assert_eq!(
        saved.performance.bindings[0].source.as_deref(),
        Some("E-MU Xboard25"),
        "a template binding carries its controller source into the save"
    );
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(
        text.contains("\"source\": \"E-MU Xboard25\""),
        "the source field is written into the file"
    );
    let loaded =
        performance_layers_from_saved(&load(dir.path()).unwrap().expect("state loads").performance);
    assert_eq!(
        loaded[0].bindings[0].source.as_deref(),
        Some("E-MU Xboard25")
    );
}
#[test]
fn sanitize_trims_bounds_and_deduplicates_binding_sources() {
    use acid_app::persist::{SavedBinding, SavedInput, SavedPerformance, SavedTarget};
    let long = format!("  {}  ", "X".repeat(80));
    let mut state = SavedState {
        performance: SavedPerformance {
            bindings: vec![
                SavedBinding {
                    input: SavedInput::Cc {
                        channel: Some(0),
                        cc: 1,
                    },
                    target: SavedTarget::Tempo,
                    source: Some(long),
                },
                SavedBinding {
                    input: SavedInput::Cc {
                        channel: Some(0),
                        cc: 1,
                    },
                    target: SavedTarget::Tempo,
                    source: Some("Other".to_string()),
                },
                SavedBinding {
                    input: SavedInput::Cc {
                        channel: Some(0),
                        cc: 2,
                    },
                    target: SavedTarget::Tempo,
                    source: Some("   ".to_string()),
                },
            ],
            ..SavedPerformance::default()
        },
        ..Default::default()
    };
    sanitize(&mut state);
    assert_eq!(state.performance.bindings.len(), 2);
    assert_eq!(
        state.performance.bindings[0].source.as_deref(),
        Some("X".repeat(64).as_str()),
        "an overlong source is bounded"
    );
    assert_eq!(
        state.performance.bindings[1].source, None,
        "a whitespace-only source becomes none"
    );
}

/// The version number is part of the file's contract: it is what a later build reads to know a document it cannot
/// handle. Pinning it here makes an accidental bump fail the suite instead of passing every test that compares a file
/// against `SAVE_VERSION` itself.
#[test]
fn the_save_version_is_pinned_at_sixty_one() {
    assert_eq!(SAVE_VERSION, 61, "a bump is a format change");

    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(
        text.contains("\"version\": 61"),
        "the document names the version it was written in"
    );
    assert!(
        text.find("\"arrangement\"").unwrap() < text.find("\"song_key\"").unwrap(),
        "the song key is appended after the arrangement"
    );
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    for slot in document["devices"][0]["mix"]["slots"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(document["global"]["slots"].as_array().into_iter().flatten())
    {
        assert_eq!(
            slot["knobs"].as_array().map(Vec::len),
            Some(9),
            "the current save writes a nine-element knobs array"
        );
        assert_eq!(
            slot["mode"],
            serde_json::json!(0),
            "each slot writes its mode"
        );
    }
    assert!(
        text.contains("\"sample\": null"),
        "a slot with no vocoder sample writes the field absent-as-null"
    );
    assert!(
        text.find("\"switches\"").unwrap() < text.find("\"sample\"").unwrap(),
        "the sample name comes after the switches inside a slot"
    );
    let switches = text.find("\"switches\"").unwrap();
    let after_switches = &text[switches..];
    assert!(
        after_switches.find("\"mode\"").unwrap() < after_switches.find("\"sample\"").unwrap(),
        "the mode byte sits between the switches and the sample name inside a slot"
    );
    assert!(
        text.find("\"devices\"").unwrap() < text.find("\"global\"").unwrap(),
        "the rack's mix comes after the device list"
    );
    assert!(
        text.find("\"global\"").unwrap() < text.find("\"performance\"").unwrap(),
        "the rack's performance map comes after the rack's mix"
    );
    assert!(
        text.find("\"performance\"").unwrap() < text.find("\"arrangement\"").unwrap(),
        "the arrangement comes after the performance map"
    );
    assert!(
        text.contains("\"devices\": ["),
        "the current document carries its rack device list"
    );
    assert!(
        !text.contains("\"cc_map\""),
        "no legacy controller map is written"
    );
    assert!(
        text.find("\"random\"").unwrap() > text.find("\"repeat_random\"").unwrap(),
        "per-device RANDOM settings follow repeat_random"
    );
}

#[test]
fn a_six_knob_slot_from_version_58_loads_with_zeros() {
    let dir = tempfile::tempdir().unwrap();
    let mut document = serde_json::to_value(SavedState::default()).unwrap();
    document["version"] = serde_json::json!(58);
    document["devices"][0]["mix"]["slots"][0]["knobs"] =
        serde_json::json!([0.1, 0.2, 0.3, 0.0, 0.0, 0.0]);
    for slots in document["devices"][0]["mix"]["slots"]
        .as_array_mut()
        .unwrap()
    {
        slots.as_object_mut().unwrap().remove("mode");
    }
    for slot in document["global"]["slots"].as_array_mut().unwrap() {
        slot.as_object_mut().unwrap().remove("mode");
    }
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_string(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.version, SAVE_VERSION);
    let slot = &opened.devices[0].mix.slots[0];
    assert_eq!(slot.knobs[0..3], [0.1, 0.2, 0.3]);
    assert_eq!(slot.knobs[3..9], [0.0; 6], "the missing positions are zero");
    assert_eq!(slot.mode, 0);
}

#[test]
fn a_version_59_document_loads_with_key_off_and_force_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut document = serde_json::to_value(SavedState::default()).unwrap();
    document["version"] = serde_json::json!(59);
    document.as_object_mut().unwrap().remove("song_key");
    document["devices"][0]["random"]
        .as_object_mut()
        .unwrap()
        .remove("force_key");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_string(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.version, SAVE_VERSION,
        "a version-59 file is stamped with the build's format"
    );
    assert_eq!(opened.song_key, 0, "an old song opens with the key OFF");
    assert!(
        !opened.devices[0].random.force_key,
        "an old device opens with KEY off"
    );
}

#[test]
fn song_key_and_force_key_round_trip() {
    use acid_app::song_key::SongKey;
    use acid_app::state::SharedState;

    let dir = tempfile::tempdir().unwrap();
    let mut state = SavedState::default();
    state.song_key = 7;
    state.devices[0].random.force_key = true;
    let random_text = serde_json::to_string(&state.devices[0].random).unwrap();
    assert!(
        random_text.find("\"mono\"").unwrap() < random_text.find("\"force_key\"").unwrap(),
        "force_key is appended after mono"
    );
    save(dir.path(), &state).unwrap();

    let loaded = load(dir.path()).unwrap().expect("the document loads");
    assert_eq!(loaded.song_key, 7, "the song key survives the save");
    assert!(loaded.devices[0].random.force_key, "KEY survives the save");

    let rack = Rack::from_saved(&loaded);
    assert_eq!(rack.song_key(), Some(SongKey::from_byte(7).unwrap()));
    assert!(
        rack.devices()[0].state.force_key(),
        "the device state reads KEY as saved"
    );

    // A song load reaches the rack's runtime too.
    let mut other = Rack::from_saved(&SavedState::default());
    assert_eq!(other.song_key(), None);
    other.replace_from_saved(&loaded);
    assert_eq!(other.song_key(), Some(SongKey::from_byte(7).unwrap()));

    // The single-device save path writes the live song key and KEY too.
    let shared = SharedState::new();
    shared.set_song_key(Some(SongKey::from_byte(7).unwrap()));
    shared.set_force_key(true);
    let one = shared_to_saved(&shared, PatternBank::factory());
    assert_eq!(one.song_key, 7);
    assert!(one.devices[0].random.force_key);
}

#[test]
fn recalling_a_rack_leaves_the_song_key_alone() {
    use acid_app::song_key::SongKey;

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_song_key(Some(SongKey::from_byte(7).unwrap()));

    let other = Rack::from_saved(&SavedState::default());
    other.set_song_key(Some(SongKey::from_byte(3).unwrap()));
    let document = RackDocument::of(&other);
    assert_eq!(
        document.clone().into_saved().song_key,
        0,
        "a rack document carries no song key"
    );

    rack.replace_devices_from(&document.into_saved());
    assert_eq!(
        rack.song_key(),
        Some(SongKey::from_byte(7).unwrap()),
        "a rack recall leaves the song's key untouched"
    );
}

#[test]
fn sanitize_clamps_the_song_key_byte() {
    let mut state = SavedState::default();
    state.song_key = 255;
    sanitize(&mut state);
    assert_eq!(
        state.song_key, 24,
        "a byte past B MIN clamps to the last key"
    );

    for byte in 0u8..=24 {
        state.song_key = byte;
        sanitize(&mut state);
        assert_eq!(state.song_key, byte, "byte {byte} is left alone");
    }
}

#[test]
fn the_lock_targets_round_trip_through_the_save_file() {
    use acid_app::midi::performance::{
        Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceTarget,
    };
    let targets = [
        PerformanceTarget::KeyboardLock {
            device: DeviceScope::Focused,
        },
        PerformanceTarget::KeyboardLock {
            device: DeviceScope::Device(2),
        },
        PerformanceTarget::AutomationLock {
            device: DeviceScope::Device(1),
        },
        PerformanceTarget::AutomationLock {
            device: DeviceScope::Focused,
        },
    ];
    let map = PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: targets
            .iter()
            .enumerate()
            .map(|(index, target)| Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: index as u8,
                },
                target: *target,
                source: None,
            })
            .collect(),
    };
    let saved = saved_performance_from_map(&map);
    let text = serde_json::to_string(&saved).unwrap();
    assert!(text.contains("\"KeyboardLock\""), "the saved name");
    assert!(text.contains("\"AutomationLock\""), "the saved name");

    let dir = tempfile::tempdir().unwrap();
    let mut state = SavedState::default();
    state.performance = saved;
    save(dir.path(), &state).unwrap();
    let opened = load(dir.path()).unwrap().expect("the file loads");
    assert_eq!(opened.version, SAVE_VERSION);
    let round = performance_from_saved(&opened.performance);
    assert_eq!(
        round.bindings.iter().map(|b| b.target).collect::<Vec<_>>(),
        targets
    );
}

/// Eight machines survive the save file whole, in order, with their numbers and colours, and a reloaded rack holds all
/// eight. The ninth is refused by the rack, so a file written here never carries more than the strip can hold.
#[test]
fn eight_devices_round_trip_through_the_save_file() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.rename(0, "DEVICE 1");
    for index in 1..MAX_DEVICES {
        let added = rack.add(DeviceKind::Acid).expect("room for eight");
        assert_eq!(added, index);
        rack.rename(index, &format!("DEVICE {}", index + 1));
        rack.set_scheme(index, Scheme::ALL[index % Scheme::ALL.len()]);
    }
    assert_eq!(
        rack.add(DeviceKind::Acid),
        Err(acid_app::device::AddError::AtCapacity)
    );

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.version, SAVE_VERSION);
    assert_eq!(saved.devices.len(), MAX_DEVICES);
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let opened = acid_app::persist::open(dir.path());
    assert_eq!(opened.refused, None);
    assert_eq!(opened.state.devices.len(), MAX_DEVICES);
    let names: Vec<&str> = opened
        .state
        .devices
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "DEVICE 1", "DEVICE 2", "DEVICE 3", "DEVICE 4", "DEVICE 5", "DEVICE 6", "DEVICE 7",
            "DEVICE 8"
        ]
    );
    let mut reloaded = Rack::from_saved(&opened.state);
    assert_eq!(reloaded.devices().len(), MAX_DEVICES);
    assert_eq!(
        reloaded
            .devices()
            .iter()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        names
    );
    for index in 0..MAX_DEVICES {
        assert_eq!(reloaded.devices()[index].number, index + 1);
        assert_eq!(
            reloaded.devices()[index].scheme,
            Scheme::ALL[index % Scheme::ALL.len()]
        );
    }
    assert_eq!(
        reloaded.add(DeviceKind::Acid),
        Err(acid_app::device::AddError::AtCapacity)
    );
}

#[test]
fn an_over_large_saved_retrigger_clamps_to_sixty_four() {
    use acid_app::persist::SavedLfo;
    use acid_core::lfo::{RETRIGGER_MAX, Setting};

    let saved = SavedLfo {
        retrigger: 200,
        ..SavedLfo::default()
    };
    let setting: Setting = (&saved).into();
    assert_eq!(
        setting.retrigger, RETRIGGER_MAX,
        "a saved count past the catalogue clamps to its top"
    );
}

/// The four appended destinations survive a save and a rebuild as bytes 4..7.
#[test]
fn new_lfo_destinations_round_trip_through_a_document() {
    use acid_app::device::DeviceKind;
    use acid_core::lfo::{Dest, Setting, Shape};

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    for dest in [Dest::Resonance, Dest::EnvMod, Dest::Decay, Dest::Lfo2Rate] {
        state.set_lfo(
            0,
            Setting {
                rate: 0.75,
                shape: Shape::Sine,
                dest,
                depth: 0.8,
                retrigger: 0,
                on: true,
            },
        );
        let json = serde_json::to_string(&rack_to_saved(&rack)).expect("saves");
        let document: SavedState = serde_json::from_str(&json).expect("reads");
        assert_eq!(
            document.devices[index].sampler.lfos[0].dest,
            dest.index() as u8,
            "{dest:?} is written at its appended index"
        );
        let rebuilt = Rack::from_saved(&document);
        assert_eq!(
            rebuilt.devices()[index].state.lfo(0).dest.index(),
            dest.index(),
            "{dest:?} survives a rebuild"
        );
    }
    for dest in [Dest::Resonance, Dest::EnvMod, Dest::Decay] {
        state.set_lfo(
            1,
            Setting {
                rate: 0.4,
                shape: Shape::Triangle,
                dest,
                depth: 0.7,
                retrigger: 0,
                on: true,
            },
        );
        let json = serde_json::to_string(&rack_to_saved(&rack)).expect("saves");
        let document: SavedState = serde_json::from_str(&json).expect("reads");
        assert_eq!(
            document.devices[index].sampler.lfos[1].dest,
            dest.index() as u8
        );
        let rebuilt = Rack::from_saved(&document);
        assert_eq!(
            rebuilt.devices()[index].state.lfo(1).dest.index(),
            dest.index(),
            "LFO 2's {dest:?} survives a rebuild"
        );
    }
}

#[test]
fn an_over_large_saved_destination_clamps_to_the_catalogue() {
    let saved = SavedLfo {
        dest: 200,
        ..SavedLfo::default()
    };
    let setting: acid_core::lfo::Setting = (&saved).into();
    assert_eq!(
        setting.dest.index(),
        Dest::Lfo2Rate.index(),
        "a saved destination past the catalogue clamps to its appended end"
    );
}

/// A hand-edited second LFO naming `LFO 2` opens as `PITCH`, while the first LFO keeps the route.
#[test]
fn a_second_lfo_on_lfo_two_falls_back_to_pitch() {
    use acid_app::device::DeviceKind;
    use acid_core::lfo::{Dest, Setting, Shape};

    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    rack.devices()[index].state.set_lfo(
        0,
        Setting {
            rate: 0.5,
            shape: Shape::Sine,
            dest: Dest::Amp,
            depth: 0.5,
            retrigger: 0,
            on: true,
        },
    );
    rack.devices()[index].state.set_lfo(
        1,
        Setting {
            rate: 0.5,
            shape: Shape::Sine,
            dest: Dest::Amp,
            depth: 0.5,
            retrigger: 0,
            on: true,
        },
    );
    let mut value = serde_json::to_value(rack_to_saved(&rack)).unwrap();
    value["devices"][index]["sampler"]["lfos"][0]["dest"] = serde_json::json!(200);
    value["devices"][index]["sampler"]["lfos"][1]["dest"] =
        serde_json::json!(Dest::Lfo2Rate.index() as u8);
    value["version"] = serde_json::json!(25);
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[index].sampler.lfos[0].dest, 200,
        "the file still records the byte that was typed for LFO 1"
    );
    assert_eq!(
        opened.devices[index].sampler.lfos[1].dest,
        Dest::Lfo2Rate.index() as u8,
        "the file still records the byte that was typed"
    );
    let rebuilt = Rack::from_saved(&opened);
    assert_eq!(
        rebuilt.devices()[index].state.lfo(1).dest.index(),
        Dest::Pitch.index(),
        "LFO 2's self-route falls back to PITCH on load"
    );
    assert_eq!(
        rebuilt.devices()[index].state.lfo(0).dest.index(),
        Dest::Lfo2Rate.index(),
        "LFO 1's over-large saved destination clamps to the catalogue's end"
    );
}

/// Both sampler kinds live in one rack and one document: the kind string, the bank's notes and lengths, and the
/// `SavedSampler` half all survive a song, a rack and a bank round trip.
#[test]
fn a_poly_sampler_song_rack_and_bank_round_trip() {
    use acid_app::device::DeviceKind;
    use acid_core::lfo::{Dest, Setting, Shape};
    use acid_core::pattern::{Note, Step};

    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a poly sampler");
    assert_eq!(rack.devices()[poly].kind(), DeviceKind::PolySampler);
    assert_eq!(rack.devices()[poly].name, "POLYSAMPLER 3");

    let state = Arc::clone(&rack.devices()[poly].state);
    let patch = acid_app::sampler_patches::first_patch(RATE);
    let patch_name = patch.name.clone();
    state.set_patch(patch);
    state.set_zone(1);
    state.set_lfo(
        0,
        Setting {
            rate: 0.7,
            shape: Shape::Square,
            dest: Dest::Amp,
            depth: 0.65,
            retrigger: 0,
            on: true,
        },
    );
    state.set_lfo(
        1,
        Setting {
            rate: 0.2,
            shape: Shape::Saw,
            dest: Dest::Pitch,
            depth: 0.4,
            retrigger: 0,
            on: true,
        },
    );
    let mut pattern = Pattern::empty();
    pattern.steps[0] = Step {
        length: 3,
        ..Step::note(Pitch::C, 3)
    };
    let note_a = Note::new(Pitch::C, 3, 100, true, 2, 4);
    let note_b = Note::new(Pitch::G, 4, 80, false, 6, 2);
    pattern.add_note(note_a).expect("room for a note");
    pattern.add_note(note_b).expect("room for a note");
    state.set_pattern(Arc::new(pattern));
    rack.devices()[sampler].state.set_lfo(
        0,
        Setting {
            rate: 0.1,
            shape: Shape::Triangle,
            dest: Dest::Cutoff,
            depth: 0.3,
            retrigger: 0,
            on: true,
        },
    );

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[poly].kind, "POLYSAMPLER");
    assert_eq!(
        saved.devices[poly].sampler.patch.as_deref(),
        Some(patch_name.as_str())
    );
    assert_eq!(saved.devices[poly].sampler.zone, 1);
    assert_eq!(saved.devices[poly].sampler.lfos[0].rate, 0.7);
    let saved_pattern = saved.devices[poly].bank.get(0);
    assert_eq!(saved_pattern.steps[0].length, 3);
    assert_eq!(saved_pattern.notes().count(), 2);

    save_song(dir.path(), "Poly Song", &saved).unwrap();
    let loaded = load_song(dir.path(), "Poly Song").unwrap();
    let rebuilt = Rack::from_saved(&loaded);
    let kinds: Vec<DeviceKind> = rebuilt.devices().iter().map(|d| d.kind()).collect();
    assert!(
        kinds.contains(&DeviceKind::Sampler),
        "the mono sampler stays"
    );
    assert!(
        kinds.contains(&DeviceKind::PolySampler),
        "the poly sampler comes back"
    );
    let poly_back = rebuilt
        .devices()
        .iter()
        .find(|d| d.kind() == DeviceKind::PolySampler)
        .expect("a poly sampler");
    assert_eq!(poly_back.name, "POLYSAMPLER 3");
    let back_pattern = poly_back.bank.current_pattern();
    assert_eq!(back_pattern.steps[0].length, 3);
    assert_eq!(
        back_pattern.notes().collect::<Vec<_>>(),
        vec![&note_a, &note_b]
    );
    assert_eq!(
        poly_back.state.want_patch().as_deref(),
        Some(patch_name.as_str())
    );
    assert_eq!(poly_back.state.zone(), 1);
    assert_eq!(poly_back.state.lfo(0), state.lfo(0));
    assert_eq!(poly_back.state.lfo(1), state.lfo(1));

    let rack_document = RackDocument::of(&rack);
    save_rack(dir.path(), "Poly Rack", &rack_document).unwrap();
    let rack_back = load_rack(dir.path(), "Poly Rack").unwrap();
    assert_eq!(rack_back.devices.len(), 3);
    assert_eq!(rack_back.devices[poly].kind, "POLYSAMPLER");
    assert_eq!(rack_back.devices[poly].bank.get(0).notes().count(), 2);
    assert_eq!(rack_back.devices[poly].bank.get(0).steps[0].length, 3);

    let bank_document = BankDocument::of(
        &saved.devices[poly].bank,
        DeviceKind::PolySampler,
        Vec::new(),
    );
    assert_eq!(bank_document.kind, "POLYSAMPLER");
    save_bank(dir.path(), "Poly Bank", &bank_document).unwrap();
    let bank_back = load_bank(dir.path(), "Poly Bank").unwrap();
    assert_eq!(bank_back.kind, "POLYSAMPLER");
    assert_eq!(bank_back.bank.get(0).notes().count(), 2);
    assert_eq!(bank_back.bank.get(0).steps[0].length, 3);
}

/// A song remembers which machines were muted: the state is per device, survives save/load, and a second save after a
/// toggle writes the new state rather than the old.
#[test]
fn every_devices_mute_round_trips_through_a_song() {
    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let second = rack
        .add(DeviceKind::Sampler)
        .expect("a second machine fits");
    rack.devices()[second].state.set_mute(true);
    assert!(!rack.devices()[0].state.is_muted());
    assert!(rack.devices()[second].state.is_muted());

    save_song(dir.path(), "Muted", &rack_to_saved(&rack)).unwrap();
    let rebuilt = Rack::from_saved(&load_song(dir.path(), "Muted").unwrap());
    assert!(
        !rebuilt.devices()[0].state.is_muted(),
        "the audible machine stays audible"
    );
    assert!(
        rebuilt.devices()[second].state.is_muted(),
        "the muted machine loads muted"
    );

    // Toggle both and save the same song again: the file follows the new state.
    rack.devices()[0].state.set_mute(true);
    rack.devices()[second].state.set_mute(false);
    save_song(dir.path(), "Muted", &rack_to_saved(&rack)).unwrap();
    let again = Rack::from_saved(&load_song(dir.path(), "Muted").unwrap());
    assert!(again.devices()[0].state.is_muted());
    assert!(!again.devices()[second].state.is_muted());
}

/// A sampler's four facts — the patch by name, the zone, both LFOs and the tone the hand left — come back from a file.
///
/// The tone rides in the device's seven knobs, which every machine already writes, so what this asserts is that the sampler
/// half adds the three that are genuinely new and does not lose the six that are not.
#[test]
fn a_sampler_survives_a_round_trip() {
    use acid_core::lfo::{Dest, Setting, Shape};

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_patch(acid_app::sampler_patches::first_patch(RATE));
    // A tone a hand moved off the launch, and two LFOs routed somewhere that is not their default.
    state.cutoff.set(0.9);
    state.resonance.set(0.15);
    state.set_lfo(
        0,
        Setting {
            rate: 0.7,
            shape: Shape::Square,
            dest: Dest::Amp,
            depth: 0.65,
            retrigger: 4,
            on: true,
        },
    );
    state.set_lfo(
        1,
        Setting {
            rate: 0.2,
            shape: Shape::Saw,
            dest: Dest::Pitch,
            depth: 0.4,
            retrigger: 20,
            on: true,
        },
    );

    let json = serde_json::to_string(&rack_to_saved(&rack)).expect("the rack saves");
    let document: SavedState = serde_json::from_str(&json).expect("and reads back");
    assert_eq!(document.devices[index].kind, "SAMPLER");
    assert_eq!(
        document.devices[index].sampler.patch.as_deref(),
        Some("SAMPLER INIT"),
        "a patch is stored by the name a player picks by, never by its samples"
    );

    let rebuilt = Rack::from_saved(&document);
    let loaded = Arc::clone(&rebuilt.devices()[index].state);
    assert_eq!(loaded.kind, DeviceKind::Sampler);
    assert_eq!(
        loaded.want_patch().as_deref(),
        Some("SAMPLER INIT"),
        "the name is what a load carries until the rate is known"
    );
    assert_eq!(loaded.lfo(0), state.lfo(0), "the first LFO's five numbers");
    assert_eq!(loaded.lfo(1), state.lfo(1), "and the second's");
    assert_eq!(loaded.lfo(0).retrigger, 4);
    assert_eq!(loaded.lfo(1).retrigger, 20);
    assert!(
        (loaded.cutoff.get() - 0.9).abs() < 1e-6 && (loaded.resonance.get() - 0.15).abs() < 1e-6,
        "the tone a hand moved rides in the device's own knobs"
    );

    // And the frame that knows the rate turns that name into the patch the audio thread reads.
    assert!(acid_app::sampler_patches::fill_if_silent(
        &loaded,
        RATE,
        std::path::Path::new(""),
        &mut Vec::new()
    ));
    assert_eq!(
        loaded.patch().map(|patch| patch.name.clone()),
        Some("SAMPLER INIT".to_string()),
        "the name the file carried is the patch that is published"
    );
}

/// A name this build does not ship is a player's patch, or one whose folder has gone — and neither is the first patch.
///
/// `sanitize` runs on the **save** path as well as on every load, so a name it does not recognise has to be left alone: clearing
/// it there empties the player's patch out of their song at the first autosave. What the load path in `main` does with the name
/// is the design's rule, and this test is that rule: the folder is gone, the machine keeps the name, and it plays silence
/// rather than substituting a factory sound.
#[test]
fn a_missing_patch_keeps_its_name_and_plays_nothing() {
    let mut state = SavedState {
        devices: vec![a_saved_device(1, "CHOIR", "SAMPLER")],
        ..SavedState::default()
    };
    state.devices[0].sampler.patch = Some("MY PIANO".to_string());
    sanitize(&mut state);
    assert_eq!(
        state.devices[0].sampler.patch.as_deref(),
        Some("MY PIANO"),
        "a name the build does not ship is the player's, and a save may not drop it"
    );

    let shared = saved_device_to_shared(&state.devices[0], Arc::new(AtomicF32::new(DEFAULT_BPM)));
    let mut problems = Vec::new();
    assert!(acid_app::sampler_patches::fill_if_silent(
        &shared,
        RATE,
        std::path::Path::new(""),
        &mut problems
    ));
    let patch = shared.patch().expect("a patch is published");
    assert_eq!(patch.name, "MY PIANO", "the name survives the silence");
    assert_eq!(
        patch.zones.len(),
        0,
        "and a folder that has gone is silence, not `SAMPLER INIT` standing in for it"
    );
}

/// A missing patch settles: the first frame publishes silence carrying the name, and every frame after it does nothing.
///
/// The silent patch's name is what makes that true. A nameless one never matches the name it was asked for, so it would
/// republish an `Arc` every frame for ever — on the UI thread, silently, which is the kind of leak no notice reports.
#[test]
fn a_missing_patch_settles_instead_of_republishing() {
    let mut saved = a_saved_device(1, "CHOIR", "SAMPLER");
    saved.sampler.patch = Some("GONE".to_string());
    let shared = saved_device_to_shared(&saved, Arc::new(AtomicF32::new(DEFAULT_BPM)));

    let mut problems = Vec::new();
    assert!(
        acid_app::sampler_patches::fill_if_silent(
            &shared,
            RATE,
            std::path::Path::new(""),
            &mut problems
        ),
        "the first frame has work to do"
    );
    assert_eq!(
        shared.patch().map(|patch| patch.name.clone()),
        Some("GONE".to_string()),
        "and what it published is silence carrying the name"
    );
    assert!(
        !acid_app::sampler_patches::fill_if_silent(
            &shared,
            RATE,
            std::path::Path::new(""),
            &mut problems
        ),
        "the second frame has nothing to do: the name it was asked for is the name playing"
    );
}

/// The `ZONE` knob cannot name a zone the patch does not have: a file that says 7 opens on the last one, which is what the
/// engine's own `clamp_zone` does when a knob is turned past the end.
#[test]
fn a_zone_index_past_the_patch_is_clamped() {
    let mut state = SavedState {
        devices: vec![a_saved_device(1, "CHOIR", "SAMPLER")],
        ..SavedState::default()
    };
    // `SAMPLER INIT` is one zone over the whole keyboard, so anything past zero clamps to zero.
    state.devices[0].sampler.zone = 7;
    sanitize(&mut state);
    assert_eq!(
        state.devices[0].sampler.zone,
        // The clamp is the patch's own count, asked of the one function that knows it, not a literal written here.
        acid_app::sampler_patches::zone_count("SAMPLER INIT").expect("the first patch ships") as u8
            - 1,
        "a zone past the patch opens on the last one it has"
    );
    // The other direction — two zones, a zone of 1 kept and a zone of 2 clamped — needs a multi-zone patch, and the
    // sixteen of those arrive in Task 8. The count this clamps by is already the patch's, so nothing here changes then.
}

/// The strip's send tap is written as `sends_pre` from version 17, and a version-16 document's `verb_pre` still reads.
///
/// The old name is a contract with every file already on disk: renaming the field without the alias would silently open every
/// saved session on `POST` — the tap the player did not choose. The `#[serde(alias)]` is the whole guard, so this is the test that
/// holds it, in both directions.
#[test]
fn the_send_tap_is_written_as_sends_pre_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = SavedState::default();
    state.devices[0].mix.sends_pre = true;
    save(dir.path(), &state).unwrap();

    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(
        text.contains("\"sends_pre\""),
        "the field is written under the name the Rust field has: {}",
        &text[..text.len().min(200)]
    );
    let back = load(dir.path()).unwrap().unwrap();
    assert!(back.devices[0].mix.sends_pre, "the tap survives a save");
}
/// A pattern's grid travels with it: a thirty-second bar writes thirty-two steps and says which grid they are on.
#[test]
fn a_thirty_second_pattern_writes_thirty_two_steps() {
    let dir = tempfile::tempdir().unwrap();
    let mut written = SavedState::default();
    written.devices[0]
        .bank
        .replace(0, Pattern::empty_in(Grid::ThirtySecond));
    save(dir.path(), &written).unwrap();

    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    let pattern = &document["devices"][0]["bank"]["patterns"][0];
    assert_eq!(pattern["grid"], "1/32");
    assert_eq!(
        pattern["steps"].as_array().unwrap().len(),
        32,
        "one step per slot of the bar"
    );

    let loaded = load(dir.path())
        .expect("a file this build wrote is readable")
        .expect("the file is on disk");
    assert_eq!(loaded.devices[0].bank.get(0).grid, Grid::ThirtySecond);
    assert_eq!(loaded.devices[0].bank.get(0).len(), 32);
}

/// The kit's name is the drum machine's one addition to the session: a device that loaded a kit must come back playing it.
#[test]
fn a_saved_session_names_the_kit_its_device_plays() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = SavedState::default();
    state.devices[0].kit = Some("Acoustic (2)".to_string());
    save(dir.path(), &state).unwrap();
    let loaded = acid_app::persist::load(dir.path()).unwrap().unwrap();
    assert_eq!(
        loaded.devices[0].kit.as_deref(),
        Some("Acoustic (2)"),
        "the kit a session names is the kit it comes back with"
    );
}

/// A device that has loaded no kit has nothing to name: `None` is the default kit, and writing the default kit's own name
/// would make every restart look for a kit folder called `Init`, which no kit folder is.
#[test]
fn a_session_still_on_the_default_kit_names_no_kit() {
    let shared = acid_app::persist::saved_to_shared(&SavedState::default());
    let saved = shared_to_saved(&shared, PatternBank::factory());
    assert_eq!(
        saved.devices[0].kit, None,
        "a device on the default kit has no kit to name"
    );

    let mut kit = acid_core::drums::default_kit();
    kit.name = "Acoustic (2)".to_string();
    shared.set_kit(std::sync::Arc::new(kit));
    let saved = shared_to_saved(&shared, PatternBank::factory());
    assert_eq!(
        saved.devices[0].kit.as_deref(),
        Some("Acoustic (2)"),
        "and a device on a loaded kit names it"
    );
}

/// The masks are the drum pattern, so the file has to carry them both ways. Every other test in this file holds zeros, which
/// is exactly the shape a mask that is written and never read would pass — the player would reopen a song to a silent bar.
#[test]
fn a_drum_step_survives_the_save_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut written = SavedState::default();
    let mut steps = [Step::rest(); acid_core::pattern::PATTERN_SLOTS];
    steps[3].hit(Drum::Kick, false);
    steps[3].hit(Drum::Snare, true);
    steps[7].hit(Drum::Cowbell, true);
    written.devices[0]
        .bank
        .replace(0, Pattern::from_steps(steps));
    save(dir.path(), &written).unwrap();

    let loaded = acid_app::persist::load(dir.path())
        .expect("a file this build wrote is readable")
        .expect("the file is on disk");

    let struck = loaded.devices[0].bank.get(0).steps[3];
    assert!(struck.on, "the step sounds because voices hit it");
    assert!(struck.is_hit(Drum::Kick));
    assert!(
        !struck.is_accented(Drum::Kick),
        "an unaccented strike stayed plain"
    );
    assert!(struck.is_hit(Drum::Snare));
    assert!(struck.is_accented(Drum::Snare), "an accent survived");
    assert!(!struck.is_hit(Drum::Cowbell), "step 4 is another step's");

    let later = loaded.devices[0].bank.get(0).steps[7];
    assert!(later.is_hit(Drum::Cowbell) && later.is_accented(Drum::Cowbell));
    let mut expected = written.clone();
    expected.performance = loaded.performance.clone();
    assert_eq!(
        serde_json::to_vec(&loaded).unwrap(),
        serde_json::to_vec(&expected).unwrap(),
        "the masks come back byte for byte"
    );
}

#[test]
fn save_is_atomic_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    let entries: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(entries.contains(&"state.json".to_string()));
    assert!(
        !entries.iter().any(|n| n.ends_with(".tmp")),
        "left {entries:?}"
    );
}

#[test]
fn a_save_writes_one_file_and_leaves_no_pattern_directory() {
    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState::default();
    saved.devices[0].bank = acid_core::bank::PatternBank::new_empty();
    saved.devices[0].bank.select(3);
    saved.devices[0]
        .bank
        .replace(3, Pattern::from_steps([Step::note(Pitch::A, 0); 16]));
    save(dir.path(), &saved).unwrap();

    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec!["state.json".to_string()],
        "one file, and it is the one load reads"
    );
}

#[test]
fn the_shared_state_survives_a_save_and_restore() {
    let mut saved = SavedState {
        bpm: 155.0,
        ..Default::default()
    };
    saved.devices[0].knobs.cutoff = 0.7;
    saved.devices[0].knobs.waveform = 1;
    saved.devices[0]
        .bank
        .replace(0, Pattern::from_steps([Step::note(Pitch::C, 0); 16]));

    let shared = saved_to_shared(&saved);
    assert!((shared.tempo_bpm.get() - 155.0).abs() < 1e-6);
    assert!((shared.cutoff.get() - 0.7).abs() < 1e-6);
    assert_eq!(shared.waveform(), acid_core::oscillator::Waveform::Square);
    assert!(shared.pattern().steps[0].on);

    let back = shared_to_saved(&shared, SavedState::default().devices[0].bank.clone());
    assert!((back.bpm - 155.0).abs() < 1e-6);
    assert!((back.devices[0].knobs.cutoff - 0.7).abs() < 1e-6);
    assert_eq!(back.devices[0].knobs.waveform, 1);
    assert!(
        back.devices[0].bank.get(0).steps[0].on,
        "the current pattern is captured"
    );
}

/// The knob row's order is the file's order: `positions()` reads the seven tone knobs in `Knob::ALL` order and
/// `from_positions()` puts them back, so a knob cannot be saved into another knob's field.
#[test]
fn the_knob_order_the_file_saves_is_the_panel_order() {
    use acid_app::ui::waveform_position;
    use acid_core::oscillator::Waveform;

    // Every knob at a different position, so a swap of two fields cannot go unnoticed. The waveform is a switch, so its
    // slot has to start on one of its four faces.
    let positions: [f32; 7] = [
        0.11,
        0.22,
        0.33,
        0.44,
        0.55,
        0.66,
        waveform_position(Waveform::Sine),
    ];
    let knobs = Knobs::from_positions(&positions);
    assert_eq!(knobs.positions(), positions, "the file reordered the knobs");
}

/// The rewrite must not move a byte of the file. The struct on the left is built through the catalogue; the one on the
/// right is the hand-written literal this build used before, and is what an older file on disk looks like.
#[test]
fn the_file_knobs_are_in_the_catalogue_order() {
    use acid_app::ui::waveform_position;
    use acid_core::oscillator::Waveform;

    let old = Knobs {
        waveform: 2,
        tuning: 0.1,
        cutoff: 0.2,
        resonance: 0.3,
        env_mod: 0.4,
        decay: 0.5,
        accent: 0.6,
        volume: 0.7,
    };
    let new = Knobs {
        volume: 0.7,
        ..Knobs::from_positions(&[
            0.1,
            0.2,
            0.3,
            0.4,
            0.5,
            0.6,
            waveform_position(Waveform::Sine),
        ])
    };

    assert_eq!(new, old, "the catalogue puts a knob in the wrong field");
    assert_eq!(
        serde_json::to_vec(&new).unwrap(),
        serde_json::to_vec(&old).unwrap(),
        "the field names or their order changed"
    );
}

/// The file and the running app agree knob for knob: what the panel reads is what the file stores, and loading it back
/// moves the same atomics. This is the pair of conversions `main` and a song load both go through.
#[test]
fn the_file_and_the_shared_state_agree_knob_for_knob() {
    use acid_app::knobs::Knob;
    use acid_app::state::SharedState;
    use acid_app::ui::waveform_position;
    use acid_core::oscillator::Waveform;

    let shared = SharedState::new();
    let positions: [f32; 7] = [
        0.15,
        0.25,
        0.35,
        0.45,
        0.65,
        0.75,
        waveform_position(Waveform::Triangle),
    ];
    for (knob, position) in Knob::ALL.iter().zip(positions) {
        knob.publish(&shared, position);
    }
    assert_eq!(
        Knob::ALL.map(|knob| knob.read(&shared)),
        positions,
        "the shared state did not take the positions"
    );

    let saved = shared_to_saved(&shared, SavedState::default().devices[0].bank.clone());
    assert_eq!(
        saved.devices[0].knobs.positions(),
        positions,
        "the file lost a knob or moved it"
    );

    let back = saved_to_shared(&saved);
    for (knob, position) in Knob::ALL.iter().zip(saved.devices[0].knobs.positions()) {
        assert!(
            (knob.read(&back) - position).abs() < 1e-6,
            "{knob:?} came back as {}",
            knob.read(&back)
        );
    }
}

/// Runs in a child process (see the test below) with `TAKKA_ACID_DATA_DIR` set.
#[test]
fn data_dir_probe() {
    if std::env::var_os(ENV_DATA_DIR).is_some() {
        println!("probe: {}", data_dir().display());
    }
}

#[test]
fn data_dir_honours_the_environment_override() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env(ENV_DATA_DIR, "/tmp/takka-acid-test")
        .args(["--exact", "data_dir_probe", "--nocapture"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("probe: /tmp/takka-acid-test"),
        "the override must win: {stdout}"
    );
}

/// Saving is manual unless the player turned autosave on; that choice has to survive a restart, and a file written before
/// the switch existed must come back with it off.
#[test]
fn the_autosave_switch_round_trips_and_an_old_file_gets_it_off() {
    let dir = tempfile::tempdir().unwrap();
    let saved = SavedState {
        autosave: true,
        ..Default::default()
    };
    save(dir.path(), &saved).unwrap();
    assert!(
        load(dir.path()).unwrap().unwrap().autosave,
        "the switch was lost"
    );

    // A file from before the field: take the key out and it must load as manual saving.
    let mut value: serde_json::Value = serde_json::to_value(&saved).unwrap();
    value.as_object_mut().unwrap().remove("autosave");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    let old = load(dir.path()).unwrap().expect("an old file still loads");
    assert!(
        !old.autosave,
        "an old file must not arrive with autosave on"
    );
}

/// A first run is not an empty machine any more: it opens on the single-303 starter, under the name a new song starts with,
/// and marks the session unsaved because nothing of it is on disk.
#[test]
fn a_first_run_opens_on_the_starter_under_a_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let opened = open(dir.path());
    assert!(opened.first_run, "a missing session file is a first run");
    let saved = opened.state;
    assert_eq!(saved.song.as_deref(), Some("New song"));
    assert!(
        saved.devices[0]
            .bank
            .get(0)
            .steps
            .iter()
            .any(|step| step.on),
        "the opening starter plays something"
    );

    save(dir.path(), &saved).unwrap();
    let again = open(dir.path());
    assert!(!again.first_run, "a written session is not a first run");
    assert_eq!(
        again.state.devices[0].bank.get(0),
        saved.devices[0].bank.get(0)
    );
}

/// A song can leave the library and come back: the export is the library format, so the import is a plain copy in.
#[test]
fn a_song_can_leave_the_library_and_come_back() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let saved = SavedState {
        bpm: 137.0,
        ..SavedState::default()
    };
    save_song(dir.path(), "Acid 1", &saved).unwrap();

    let exported = out.path().join("Acid 1.json");
    export_song(&exported, &saved).unwrap();
    assert!(exported.exists(), "the export is a file on disk");

    let other = tempfile::tempdir().unwrap();
    let landed = import_song(&exported, other.path()).unwrap();
    assert_eq!(landed, "Acid 1");
    assert_eq!(list_songs(other.path()), vec!["Acid 1".to_string()]);
    assert_eq!(load_song(other.path(), "Acid 1").unwrap().bpm, 137.0);
}

/// The library is not overwritten by an import: a taken name lands beside its namesake.
#[test]
fn an_import_with_a_taken_name_lands_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let saved = SavedState {
        bpm: 120.0,
        ..SavedState::default()
    };
    save_song(dir.path(), "Acid 1", &saved).unwrap();
    let exported = out.path().join("Acid 1.json");
    let louder = SavedState {
        bpm: 90.0,
        ..SavedState::default()
    };
    export_song(&exported, &louder).unwrap();

    let landed = import_song(&exported, dir.path()).unwrap();
    assert_eq!(landed, "Acid 1 (2)");
    assert_eq!(
        list_songs(dir.path()),
        vec!["Acid 1".to_string(), "Acid 1 (2)".to_string()]
    );
    assert_eq!(
        load_song(dir.path(), "Acid 1").unwrap().bpm,
        120.0,
        "the song that was there keeps its tempo"
    );
    assert_eq!(load_song(dir.path(), "Acid 1 (2)").unwrap().bpm, 90.0);
}

/// A file that is not a song is refused before anything touches the library.
#[test]
fn importing_something_that_is_not_a_song_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let junk = out.path().join("notes.json");
    std::fs::write(&junk, b"not a song at all").unwrap();
    assert!(import_song(&junk, dir.path()).is_err());
    assert!(list_songs(dir.path()).is_empty());
    assert!(!dir.path().join("songs").exists());
}

/// The save button writes in place only when the name has not changed; any other name is a new file, so a save never
/// moves a song out from under its own name.
#[test]
fn a_save_writes_in_place_only_when_the_name_has_not_changed() {
    let same = |name: &str| Some(SaveTarget::InPlace(name.to_string()));
    let new = |name: &str| Some(SaveTarget::NewFile(name.to_string()));
    assert_eq!(save_target(Some("Acid 1"), "Acid 1"), same("Acid 1"));
    assert_eq!(save_target(Some("Acid 1"), "  Acid 1  "), same("Acid 1"));
    assert_eq!(save_target(Some("Acid 1"), "Acid 2"), new("Acid 2"));
    assert_eq!(save_target(None, "Acid 1"), new("Acid 1"));
    // A blank field means "keep the song I am on"; with nothing open there is nothing to keep.
    assert_eq!(save_target(Some("Acid 1"), ""), same("Acid 1"));
    assert_eq!(save_target(None, ""), None);
    assert_eq!(save_target(Some("Acid 1"), "a/b"), same("Acid 1"));
}

#[test]
fn a_rack_built_from_a_session_carries_the_session_into_the_mixer() {
    // `main` hands the bus to the audio thread; a rack of one must publish exactly the session it was built from.
    let saved = acid_app::persist::SavedState::default();
    let rack = acid_app::device::Rack::from_saved(&saved);
    rack.publish();
    let held = rack.hold();
    assert_eq!(held.slots.len(), 1);
    assert_eq!(held.slots[0].tempo_bpm.get(), saved.bpm);
}

/// One device for the file tests, with every field set to something a default would not produce, so a field dropped on the way
/// through the file is a failure rather than a coincidence.
fn a_saved_device(number: usize, name: &str, kind: &str) -> SavedDevice {
    SavedDevice {
        number,
        name: name.to_string(),
        kind: kind.to_string(),
        scheme: "VINYL NOIR".to_string(),
        inputs: SavedInputs {
            ports: Ports::Named(vec![format!("Port {number}")]),
            channel: Channel::One(number as u8),
            role: Role::ControlOnly,
        },
        bank: if number == 1 {
            PatternBank::factory()
        } else {
            PatternBank::new_empty()
        },
        knobs: Knobs {
            cutoff: 0.1 * number as f32,
            ..Knobs::default()
        },
        swing: 0.1 * number as f32,
        kit: (kind == "DRUMS").then(|| "808".to_string()),
        fm: Default::default(),
        junior: Default::default(),
        texzy: Default::default(),
        ceazy: Default::default(),
        corgy: Default::default(),
        replayer: acid_app::persist::SavedRePlayer {
            sample: Some(format!("sound-{number}.wav")),
            start: 0.25 * number as f32,
            repitch: number.is_multiple_of(2),
            restart: !number.is_multiple_of(2),
            // The dedicated v50/v52 round-trips cover the sample-player stretch flags; this helper sets the quality.
            stretch: false,
            stretch_live: number.is_multiple_of(2),
            lfos: [
                SavedLfo {
                    rate: 0.2 * number as f32,
                    shape: Shape::Triangle.index() as u8,
                    dest: Dest::Amp.index() as u8,
                    depth: 0.6,
                    retrigger: 4,
                    on: true,
                },
                SavedLfo::default(),
            ],
        },
        chopper: acid_app::persist::SavedChopper {
            break_name: Some(format!("break-{number}.wav")),
            bar_start: 0.1 * number as f32,
            bar_end: 1.0 * number as f32,
            speed: (number % 3) as u8,
            repeat_random: number.is_multiple_of(2),
            amount: 0.1 * number as f32,
            bars: number.min(16) as u8,
            stretch: number.is_multiple_of(3),
            stretch_live: number.is_multiple_of(3),
            lfos: [
                SavedLfo {
                    rate: 0.35 * number as f32,
                    shape: Shape::Triangle.index() as u8,
                    dest: Dest::Cutoff.index() as u8,
                    depth: 0.5,
                    retrigger: 8,
                    on: true,
                },
                SavedLfo::default(),
            ],
        },
        clip_automation: Vec::new(),
        amp_env: None,
        mix: acid_app::persist::Mix {
            pan: -0.25 * number as f32,
            slots: [
                SavedSlot {
                    kind: EffectKind::Chorus.index() as u8,
                    routing: Routing::Send.index() as u8,
                    sidechain: 0,
                    key_pre: false,
                    on: true,
                    knobs: [
                        0.2 + 0.1 * number as f32,
                        0.5,
                        0.8,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                    ],
                    switches: [true, false],
                    mode: 0,
                    sample: None,
                },
                SavedSlot {
                    kind: EffectKind::Drive.index() as u8,
                    routing: Routing::Send.index() as u8,
                    sidechain: 0,
                    key_pre: false,
                    on: number.is_multiple_of(2),
                    knobs: [0.7, 0.3, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    switches: [false, true],
                    mode: 0,
                    sample: None,
                },
            ],
            sends: [0.15 * number as f32, 0.4],
            global_sends: [0.35, 0.2],
            sends_pre: number.is_multiple_of(2),
            eq_on: true,
            eq_low: 0.7,
            eq_mid: 0.3,
            eq_high: 0.9,
        },
        // A sampler's half, set to something a default would not produce: a named patch and a routed LFO. The `zone` is 0
        // because `SAMPLER INIT` is one zone wide and a load clamps anything else to it.
        sampler: if kind == "SAMPLER" {
            SavedSampler {
                patch: Some("SAMPLER INIT".to_string()),
                zone: 0,
                stretch: !number.is_multiple_of(2),
                stretch_live: !number.is_multiple_of(2),
                lfos: [
                    SavedLfo {
                        rate: 0.4 * number as f32,
                        shape: Shape::Square.index() as u8,
                        dest: Dest::Pan.index() as u8,
                        depth: 0.75,
                        retrigger: 12,
                        on: true,
                    },
                    SavedLfo::default(),
                ],
            }
        } else {
            SavedSampler::default()
        },
        // A machine's mute travels with the song and the session; a v22 file has no field and reads as false.
        muted: number.is_multiple_of(2),
        repeat_random: acid_app::persist::SavedRepeatRandom {
            on: number.is_multiple_of(2),
            bars: (number + 1).min(16) as u8,
        },
        random: acid_app::persist::SavedRandom {
            density: (number % 10) as f32 / 10.0,
            scale: (number % 6) as u8,
            mono: number.is_multiple_of(2),
            force_key: number.is_multiple_of(2),
        },
    }
}

#[test]
fn a_three_device_song_round_trips_every_field() {
    let dir = tempfile::tempdir().unwrap();
    let state = SavedState {
        devices: vec![
            a_saved_device(1, "BASS", "ACID"),
            a_saved_device(2, "DRUMS", "DRUMS"),
            a_saved_device(3, "LEAD", "ACID"),
        ],
        ..SavedState::default()
    };
    save(dir.path(), &state).unwrap();
    let mut loaded = load(dir.path()).unwrap().unwrap();
    sanitize(&mut loaded);

    assert_eq!(
        meaning(&loaded.devices),
        meaning(&state.devices),
        "every field of every device"
    );
}

/// A save writes the pattern the engine is playing, not the copy the bank last stashed. A step typed into the editor lives in
/// `SharedState` — the audio thread reads it there — and the bank only learns of it on a move, a paste or a load, so a save that
/// read the bank alone would silently drop the player's last edit.
#[test]
fn a_save_carries_the_pattern_being_edited() {
    let mut rack = Rack::from_saved(&SavedState::default());
    // A step the pattern is not playing, so turning it on is an edit the bank cannot already have.
    let index = (0..16)
        .find(|index| !rack.state().pattern().steps[*index].on)
        .expect("a pattern with a resting step");
    let mut step = rack.state().pattern().steps[index];
    step.on = true;
    rack.device_mut().state.set_step(index, step);
    assert!(
        !rack.bank().get(0).steps[index].on,
        "the bank has not been told about the edit, which is why the merge is needed"
    );

    let saved = rack_to_saved(&rack);
    assert!(
        saved.devices[0].bank.get(0).steps[index].on,
        "the device in the list carries the edit"
    );
}
#[test]
fn sanitize_repairs_a_devices_list() {
    let mut state = SavedState {
        devices: vec![
            a_saved_device(1, "BASS", "ACID"),
            a_saved_device(2, "BASS", "ACID"),
            // A duplicate number, a blank name and a kind this build does not have, all on one machine. The word is one no
            // catalogue entry spells: `SAMPLER` used to be the unknown one, and it is a kind this build knows now.
            a_saved_device(2, "", "UKULELE"),
            a_saved_device(3, "LEAD", "DRUMS"),
            a_saved_device(4, "PAD", "ACID"),
            // Four more fill the eight-device strip, and the ninth is one the file cannot play.
            a_saved_device(5, "FIFTH", "ACID"),
            a_saved_device(6, "SIXTH", "ACID"),
            a_saved_device(7, "SEVENTH", "ACID"),
            a_saved_device(8, "EIGHTH", "ACID"),
            a_saved_device(9, "NINTH", "ACID"),
        ],
        ..SavedState::default()
    };
    state.devices[0].scheme = "CHROME".to_string();
    state.devices[0].swing = 3.0;
    sanitize(&mut state);

    assert_eq!(state.devices.len(), MAX_DEVICES, "the ninth is dropped");
    let names: Vec<&str> = state.devices.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names[0], "BASS");
    assert_eq!(names[1], "BASS (2)", "a duplicate name is suffixed");
    assert_eq!(
        names[2], "ACID 8",
        "a blank name falls back to the repaired machine's default, built from the repaired number"
    );
    assert_eq!(names[3], "LEAD");
    assert_eq!(state.devices[2].kind, "ACID", "an unknown kind is an acid");
    assert_eq!(
        state.devices[0].scheme, "BLACK",
        "an unknown theme is BLACK"
    );
    assert_eq!(state.devices[0].swing, 1.0, "swing is a 0..=1 position");
    let numbers: Vec<usize> = state.devices.iter().map(|one| one.number).collect();
    let mut distinct = numbers.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), numbers.len(), "a duplicate number is moved");
}

#[test]
fn a_rack_of_two_devices_snapshots_both() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.rename(0, "BASS");
    rack.set_scheme(0, Scheme::VinylNoir);
    // A shuffle of its own, so a field dropped on the way out is caught rather than defaulted.
    rack.device_mut().state.swing.set(0.4);
    let kit = rack.add(DeviceKind::Drums).unwrap();
    rack.rename(kit, "KIT");
    rack.set_scheme(kit, Scheme::FestivalCitrus);
    rack.set_inputs(kit, InputFilter::silent());
    rack.set_tempo_bpm(133.0);

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices.len(), 2);
    assert_eq!(saved.devices[0].name, "BASS");
    assert_eq!(saved.devices[0].scheme, "VINYL NOIR");
    assert_eq!(saved.devices[0].number, 1);
    assert_eq!(
        saved.devices[0].swing, 0.4,
        "a machine's shuffle is its own"
    );
    assert_eq!(saved.devices[1].name, "KIT");
    assert_eq!(saved.devices[1].kind, "DRUMS");
    assert_eq!(saved.devices[1].scheme, "FESTIVAL CITRUS");
    assert_eq!(saved.devices[1].number, 2);
    assert_eq!(
        saved.devices[1].inputs.ports,
        Ports::Named(Vec::new()),
        "a device that hears nothing says so"
    );
    assert_eq!(saved.bpm, 133.0);
}

#[test]
fn a_sessions_kits_are_one_per_drum_machine() {
    let mut nameless = a_saved_device(3, "DRUMS 2", "DRUMS");
    nameless.kit = None;
    let state = SavedState {
        devices: vec![
            a_saved_device(1, "BASS", "ACID"),
            a_saved_device(2, "DRUMS", "DRUMS"),
            nameless,
        ],
        ..SavedState::default()
    };
    assert_eq!(
        wanted_kits(&state),
        vec![
            (1, "808".to_string()),
            // A drum machine that names no kit plays the default one, which is the 808 by name.
            (2, acid_app::kits::default_name().to_string()),
        ],
        "one entry per drum machine, and none for the acid"
    );
}

#[test]
fn a_song_from_another_machine_names_ports_this_one_has_not_got() {
    let mut acid = a_saved_device(1, "BASS", "ACID");
    acid.inputs.ports = Ports::Named(vec!["Launchkey".to_string(), "No Such Port".to_string()]);
    let mut drums = a_saved_device(2, "DRUMS", "DRUMS");
    drums.inputs.ports = Ports::Named(vec!["No Such Port".to_string(), "Keystep".to_string()]);
    let state = SavedState {
        devices: vec![acid, drums],
        ..SavedState::default()
    };
    assert_eq!(
        unopened_ports(&state, &["Launchkey".to_string(), "Keystep".to_string()]),
        vec!["No Such Port".to_string()],
        "named once, in the order it is first met"
    );
    assert!(
        unopened_ports(&SavedState::default(), &[]).is_empty(),
        "a session with no devices names no ports, so nothing is missing"
    );
}

#[test]
fn a_bank_document_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let document = BankDocument::of(&PatternBank::factory(), DeviceKind::Drums, Vec::new());
    save_bank(dir.path(), "Easy", &document).unwrap();

    assert_eq!(list_banks(dir.path()), vec!["Easy".to_string()]);
    assert!(
        bank_path(dir.path(), "Easy").is_file(),
        "a bank is one file, named after itself"
    );
    let loaded = load_bank(dir.path(), "Easy").unwrap();
    assert_eq!(loaded, document, "every field comes back");
    assert_eq!(loaded.kind, "DRUMS");
    assert_eq!(loaded.version, SAVE_VERSION);
}

#[test]
fn a_bank_without_a_usable_name_is_refused_and_a_taken_one_lands_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    let document = BankDocument::of(&PatternBank::factory(), DeviceKind::Acid, Vec::new());
    for bad in ["", "../escape", "a/b", "   "] {
        assert!(
            save_bank(dir.path(), bad, &document).is_err(),
            "{bad:?} is not a file name"
        );
    }
    save_bank(dir.path(), "Easy", &document).unwrap();
    assert_eq!(free_bank_name(dir.path(), "Easy"), "Easy (2)");
    assert_eq!(free_bank_name(dir.path(), "Hard"), "Hard");
}

#[test]
fn deleting_a_bank_removes_its_file_and_refuses_a_bad_name() {
    let dir = tempfile::tempdir().unwrap();
    let document = BankDocument::of(&PatternBank::factory(), DeviceKind::Acid, Vec::new());
    save_bank(dir.path(), "Easy", &document).unwrap();
    delete_bank(dir.path(), "Easy").unwrap();
    assert!(list_banks(dir.path()).is_empty());
    assert!(
        delete_bank(dir.path(), "../escape").is_err(),
        "a stray name can never point out of the banks folder"
    );
}

/// A bank saved under its own name rewrites that one file: the in-place rule, and no `Easy (2)` beside it.
#[test]
fn saving_a_bank_twice_under_its_own_name_rewrites_one_file() {
    let dir = tempfile::tempdir().unwrap();
    let first = BankDocument::of(&PatternBank::factory(), DeviceKind::Acid, Vec::new());
    save_bank(dir.path(), "Easy", &first).unwrap();

    let mut second = first.clone();
    second.bank.select(3);
    let name = match save_target(Some("Easy"), "Easy") {
        Some(SaveTarget::InPlace(name)) => name,
        other => panic!("a bank on its own name writes in place, not {other:?}"),
    };
    save_bank(dir.path(), &name, &second).unwrap();

    assert_eq!(
        list_banks(dir.path()),
        vec!["Easy".to_string()],
        "one file, not a copy beside it"
    );
    assert_eq!(
        load_bank(dir.path(), "Easy").unwrap().bank.current(),
        3,
        "and the file is the second save"
    );
}

/// A bank written on another machine says so once, and names the caption it read — the file travels with the fact, and a
/// mismatch is a warning rather than a refusal because the patterns are all there and simply play nothing.
#[test]
fn a_bank_from_another_kind_is_a_notice_naming_it() {
    assert_eq!(
        bank_kind_notice("ACID", DeviceKind::Acid),
        None,
        "the same machine says nothing"
    );
    let said = bank_kind_notice("DRUMS", DeviceKind::Acid)
        .expect("a drum bank on an acid face is worth a line");
    assert!(
        said.contains("DRUMS") && said.contains("ACID"),
        "the line names both machines: {said}"
    );
    let unknown = bank_kind_notice("GRANDPIANO", DeviceKind::Drums)
        .expect("a caption this build does not know is a notice too");
    assert!(
        unknown.contains("GRANDPIANO"),
        "an unknown caption is kept as read and named: {unknown}"
    );
}

/// A hand-edited bank is repaired on the way in: `load_bank` normalises, so a file holding two patterns still opens with all
/// sixty-four slots and on a pattern that exists. Written after a mutation of `load_bank`'s `normalise` call found nothing that
/// bit — the round trip writes an already-normal bank, so it never asked.
#[test]
fn a_bank_file_with_fewer_patterns_opens_as_sixty_four() {
    let dir = tempfile::tempdir().unwrap();
    let document = BankDocument::of(&PatternBank::factory(), DeviceKind::Drums, Vec::new());
    save_bank(dir.path(), "Easy", &document).unwrap();

    let text = std::fs::read_to_string(bank_path(dir.path(), "Easy")).unwrap();
    let mut hand: serde_json::Value = serde_json::from_str(&text).unwrap();
    hand["bank"]["patterns"].as_array_mut().unwrap().truncate(2);
    hand["bank"]["current"] = serde_json::json!(5);
    std::fs::write(
        bank_path(dir.path(), "Easy"),
        serde_json::to_vec(&hand).unwrap(),
    )
    .unwrap();

    let loaded = load_bank(dir.path(), "Easy").unwrap();
    assert_eq!(
        loaded.bank.pattern_count(),
        64,
        "a bank always holds sixty-four slots"
    );
    assert_eq!(
        loaded.bank.current(),
        1,
        "and it opens on one of the patterns the file actually had"
    );
}

/// A document written by a newer build is **refused**, and the version it named is the answer — not a state relabelled
/// as this build's and quietly rewritten by the next save.
#[test]
fn a_newer_document_is_refused_with_its_version() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();

    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    document["version"] = serde_json::json!(SAVE_VERSION + 1);
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();

    match load(dir.path()) {
        Err(acid_app::persist::LoadError::Newer { version, .. }) => {
            assert_eq!(
                version,
                SAVE_VERSION + 1,
                "the refusal names the file's version"
            );
        }
        other => panic!("a newer document must be refused, got {other:?}"),
    }
}

/// A document this build's age loads as it always did, and one with no `version` field is version 0.
#[test]
fn a_current_and_an_unversioned_document_still_load() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    assert!(
        load(dir.path()).unwrap().is_some(),
        "this build's own file loads"
    );

    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    document.as_object_mut().unwrap().remove("version");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();
    let old = load(dir.path())
        .unwrap()
        .expect("an unversioned document loads");
    assert_eq!(old.version, 0, "no field, no version");
}

/// A file that will not parse is a **broken** file, not somebody else's newer one: the refusal names a version only when
/// it could read one.
#[test]
fn a_truncated_document_is_a_broken_file_not_a_newer_one() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        b"{\"version\": 14, \"bank\": {",
    )
    .unwrap();
    assert!(
        matches!(
            load(dir.path()),
            Err(acid_app::persist::LoadError::Other(_))
        ),
        "a truncated file must not be reported as a newer build's"
    );
}

/// A launch on a newer document refuses it: it answers the version, opens the starter as a first run, and — the part that
/// matters — **leaves the file exactly as it was**.
#[test]
fn a_launch_refuses_a_newer_file_and_does_not_touch_it() {
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    let path = dir.path().join("state.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    document["version"] = serde_json::json!(SAVE_VERSION + 1);
    std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    let before = std::fs::read(&path).unwrap();

    let opened = acid_app::persist::open(dir.path());

    assert_eq!(
        opened.refused,
        Some(SAVE_VERSION + 1),
        "the version it named"
    );
    assert!(opened.first_run, "a refusal opens a first run");
    assert_eq!(
        opened.state,
        acid_app::demo::seed(),
        "and the starter, not the document it could not read"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "the refused file must not be touched"
    );
}

/// A document this build can read opens as it always did: no refusal, not a first run.
#[test]
fn a_launch_on_a_current_file_refuses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let written = SavedState {
        bpm: 137.0,
        ..SavedState::default()
    };
    save(dir.path(), &written).unwrap();

    let opened = acid_app::persist::open(dir.path());

    assert_eq!(opened.refused, None);
    assert!(!opened.first_run);
    assert!((opened.state.bpm - 137.0).abs() < 1e-6);
}

/// The notice a refused launch shows names the version it found and says the file was left alone — the words a player
/// reads, in one place and testable, because `main` is a binary no test can drive.
#[test]
fn the_refusal_notice_names_the_version_and_the_promise() {
    let said = acid_app::persist::refusal_notice(14);
    assert!(said.contains("14"), "the version it found: {said}");
    assert!(
        said.contains(&format!("{SAVE_VERSION}")),
        "and this build's: {said}"
    );
    assert!(
        said.contains("untouched"),
        "and that the file is still there: {said}"
    );
    assert!(said.is_ascii(), "the face may not print a glyph");
}

/// A song from a newer build is refused by the same rule as the save file, and **names its version** — the dialog shows
/// that, and nothing ever lands in the library.
#[test]
fn a_newer_song_is_refused_by_import_and_by_load() {
    let library = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    save_song(library.path(), "Song", &SavedState::default()).unwrap();

    // The song as this build wrote it, carried out and stamped with the next build's version.
    let text =
        std::fs::read_to_string(acid_app::persist::song_path(library.path(), "Song")).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    document["version"] = serde_json::json!(SAVE_VERSION + 1);
    let incoming = elsewhere.path().join("Song.json");
    std::fs::write(&incoming, serde_json::to_vec(&document).unwrap()).unwrap();

    let refused = import_song(&incoming, library.path()).expect_err("a newer song is refused");
    assert!(
        refused
            .to_string()
            .contains(&format!("version {}", SAVE_VERSION + 1)),
        "the refusal names the version it found: {refused}"
    );
    assert_eq!(
        list_songs(library.path()),
        vec!["Song".to_string()],
        "nothing landed"
    );

    let loaded = load_song(library.path(), "Song").expect("a song this build can read still loads");
    assert_eq!(loaded.version, SAVE_VERSION, "the song itself is unchanged");
}

// The rack's own document: the machines, and nothing about the song they were built in.

fn a_rack_document(devices: Vec<SavedDevice>) -> RackDocument {
    RackDocument {
        version: SAVE_VERSION,
        devices,
        // A rack's own mix: the master and the shared reverb, at numbers a default would not produce.
        global: acid_app::persist::GlobalMix {
            master: 0.75,
            eq_on: true,
            eq_low: 0.2,
            eq_mid: 0.8,
            eq_high: 0.4,
            ..acid_app::persist::GlobalMix::default()
        },
        performance: Default::default(),
    }
}

#[test]
fn a_rack_document_round_trips_lists_and_deletes() {
    let dir = tempfile::tempdir().unwrap();
    let document = a_rack_document(vec![
        a_saved_device(1, "BASS", "ACID"),
        a_saved_device(2, "DRUMS", "DRUMS"),
    ]);
    save_rack(dir.path(), "Live", &document).unwrap();
    save_rack(dir.path(), "Another", &document).unwrap();

    assert_eq!(
        list_racks(dir.path()),
        vec!["Another".to_string(), "Live".to_string()],
        "listed by name, sorted"
    );
    let back = load_rack(dir.path(), "Live").unwrap();
    assert_eq!(
        meaning(&back.devices),
        meaning(&document.devices),
        "every field of every machine"
    );
    assert_eq!(back.version, SAVE_VERSION, "the format it was read as");

    // A name already taken is stepped around rather than written over: a save never destroys a rack nobody opened.
    assert_eq!(free_rack_name(dir.path(), "Live"), "Live (2)");

    delete_rack(dir.path(), "Live").unwrap();
    assert_eq!(list_racks(dir.path()), vec!["Another".to_string()]);
}

#[test]
fn a_rack_file_holds_the_machines_and_nothing_else() {
    // A preset that carried a tempo would retune the song it was recalled into, and one that carried the panel state would
    // be a session under another name. The document is the machines and the format, and nothing else.
    let dir = tempfile::tempdir().unwrap();
    save_rack(
        dir.path(),
        "Live",
        &a_rack_document(vec![a_saved_device(1, "BASS", "ACID")]),
    )
    .unwrap();

    let text = std::fs::read_to_string(rack_path(dir.path(), "Live")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["devices", "global", "performance", "version"],
        "a rack document is the machines, the rack's own mix, its performance map and the format: no tempo, song or panel state"
    );
}

#[test]
fn a_newer_rack_file_is_refused_and_a_broken_one_is_not_newer() {
    let dir = tempfile::tempdir().unwrap();
    save_rack(
        dir.path(),
        "Live",
        &a_rack_document(vec![a_saved_device(1, "BASS", "ACID")]),
    )
    .unwrap();
    let path = rack_path(dir.path(), "Live");

    // The rack as this build wrote it, stamped with the next build's version.
    let text = std::fs::read_to_string(&path).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&text).unwrap();
    document["version"] = serde_json::json!(SAVE_VERSION + 1);
    std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    match load_rack(dir.path(), "Live") {
        Err(acid_app::persist::LoadError::Newer { version, .. }) => {
            assert_eq!(version, SAVE_VERSION + 1, "the version it found")
        }
        other => panic!("a newer rack is refused, not parsed: {other:?}"),
    }

    // The rule is one function for every kind of document now, so a file too broken to parse is `Other` everywhere.
    assert!(
        matches!(
            checked_version(b"not a document", &path),
            Err(acid_app::persist::LoadError::Other(_))
        ),
        "a broken file is not somebody's newer one"
    );
    let current = serde_json::to_vec(&serde_json::json!({ "version": SAVE_VERSION })).unwrap();
    assert_eq!(
        checked_version(&current, &path).unwrap(),
        SAVE_VERSION,
        "a document this build can read passes"
    );
}

#[test]
fn a_rack_file_is_repaired_by_the_same_sanitize_as_a_song() {
    // A hand-edited rack is repaired rather than refused: the strip's eight machines at most, numbers and names distinct,
    // a blank name given the kind's own, and a caption this build has never heard of read as the default machine.
    let document = a_rack_document(vec![
        a_saved_device(1, "BASS", "ACID"),
        a_saved_device(1, "BASS", "ACID"),
        a_saved_device(3, "", "BAGPIPES"),
        a_saved_device(4, "LEAD", "ACID"),
        a_saved_device(5, "BASS", "ACID"),
        a_saved_device(6, "SIXTH", "ACID"),
        a_saved_device(7, "SEVENTH", "ACID"),
        a_saved_device(8, "EIGHTH", "ACID"),
        a_saved_device(9, "NINTH", "ACID"),
    ]);
    let saved = document.into_saved();

    assert_eq!(
        saved.devices.len(),
        MAX_DEVICES,
        "the strip's eight slots are the file's limit; the ninth machine is dropped"
    );
    let numbers: Vec<usize> = saved.devices.iter().map(|device| device.number).collect();
    let mut distinct_numbers = numbers.clone();
    distinct_numbers.sort_unstable();
    distinct_numbers.dedup();
    assert_eq!(
        distinct_numbers.len(),
        numbers.len(),
        "numbers are made distinct"
    );

    let mut names: Vec<&str> = saved
        .devices
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), saved.devices.len(), "names are made distinct");
    assert!(
        saved
            .devices
            .iter()
            .all(|device| !device.name.trim().is_empty()),
        "a blank name is given one"
    );
    assert!(
        saved
            .devices
            .iter()
            .all(|device| DeviceKind::from_name(&device.kind).is_some()),
        "a caption this build does not know reads as a machine it has"
    );
    assert_eq!(
        saved.devices[2].kind, "ACID",
        "a machine of no known kind is an acid line"
    );
}

#[test]
fn a_rack_name_must_be_a_name_and_not_a_path() {
    let dir = tempfile::tempdir().unwrap();
    for bad in ["", "   ", "../escape", "a/b", "a\\b", ".hidden"] {
        assert!(
            save_rack(dir.path(), bad, &a_rack_document(vec![])).is_err(),
            "{bad:?} should be refused"
        );
    }
    assert_eq!(
        list_racks(dir.path()),
        Vec::<String>::new(),
        "nothing was written"
    );
}

#[test]
fn sanitize_clamps_a_wild_mix() {
    let mut state = SavedState::default();
    state.devices[0].mix = acid_app::persist::Mix {
        pan: 9.0,
        sends: [-2.0, 12.0],
        global_sends: [40.0, -1.0],
        sends_pre: false,
        slots: [
            acid_app::persist::SavedSlot {
                kind: 0,
                routing: Routing::Send.index() as u8,
                sidechain: 0,
                key_pre: false,
                on: true,
                knobs: [f32::NAN, -1.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                switches: [false, false],
                mode: 0,
                sample: None,
            },
            acid_app::persist::SavedSlot {
                kind: 1,
                routing: Routing::Send.index() as u8,
                sidechain: 0,
                key_pre: false,
                on: true,
                knobs: [5.0, 4.0, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                switches: [true, true],
                mode: 0,
                sample: None,
            },
        ],
        eq_on: true,
        eq_low: -4.0,
        eq_mid: 7.0,
        eq_high: f32::NAN,
    };
    state.global = acid_app::persist::GlobalMix {
        master: 4.0,
        slots: [
            acid_app::persist::SavedSlot {
                kind: 0,
                routing: Routing::Send.index() as u8,
                sidechain: 0,
                key_pre: false,
                on: false,
                knobs: [2.0, f32::NAN, -4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                switches: [false, false],
                mode: 0,
                sample: None,
            },
            acid_app::persist::SavedSlot {
                kind: 1,
                routing: Routing::Send.index() as u8,
                sidechain: 0,
                key_pre: false,
                on: true,
                knobs: [-3.0, 9.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                switches: [false, true],
                mode: 0,
                sample: None,
            },
        ],
        eq_on: true,
        eq_low: 4.0,
        eq_mid: -2.0,
        eq_high: f32::NAN,
    };
    sanitize(&mut state);

    let mix = &state.devices[0].mix;
    assert_eq!(mix.pan, 1.0, "pan is a side, not a multiple of one");
    assert_eq!(mix.sends[0], 0.0, "a NaN send is silence, not a number");
    assert_eq!(mix.global_sends[0], 1.0);
    assert_eq!(
        mix.slots[0].knobs[2], 1.0,
        "a pre-delay past the end is the end"
    );
    assert_eq!(
        mix.slots[1].knobs[1], 0.95,
        "FDBK stops below one, or the echo grows"
    );
    assert_eq!(
        mix.slots[0].knobs[0], 0.5,
        "a NaN is the knob's default, not a mute"
    );
    assert_eq!(
        mix.slots[0].knobs[1], 0.0,
        "a negative damp is the dark end"
    );
    assert_eq!(state.global.master, 1.0, "the master stops at unity");
    assert_eq!(
        state.global.slots[0].knobs[0], 1.0,
        "a size past the end is the end"
    );
    assert_eq!(
        state.global.slots[0].knobs[1], 0.5,
        "a NaN is the default here too"
    );
    // The EQ is a knob position per band, so ±4 dB of travel past the ends is the rail; a NaN is flat, not muted.
    assert_eq!(mix.eq_low, 0.0);
    assert_eq!(mix.eq_mid, 1.0);
    assert_eq!(mix.eq_high, 0.5, "a NaN band is flat, which is the bypass");
    assert_eq!(mix.sends[1], 1.0, "a send past the end is the end");
    assert_eq!(mix.global_sends[1], 0.0);
    // `TIME` is a position in both modes, so it is clamped as one — a free time is derived from it and clamped to the line.
    assert_eq!(mix.slots[1].knobs[0], 1.0);
    assert_eq!(
        mix.slots[1].knobs[1],
        acid_core::delay::MAX_FEEDBACK,
        "the loop may not be asked to run away"
    );
    assert_eq!(mix.slots[1].knobs[2], 0.0);
    assert_eq!(state.global.eq_low, 1.0);
    assert_eq!(state.global.eq_mid, 0.0);
    assert_eq!(state.global.eq_high, 0.5);
    assert_eq!(
        state.global.slots[1].knobs[0], 0.0,
        "a negative time is the shortest"
    );
    assert_eq!(
        state.global.slots[1].knobs[1],
        acid_core::delay::MAX_FEEDBACK
    );
    assert_eq!(state.global.slots[1].knobs[2], 1.0);
}

/// `Mix::default` promises to be the position a fresh device has, and `GlobalMix::default` the rack a new session opens on. The
/// numbers are written twice — once in `SharedState::new` and once in the file's defaults — so this is what holds them together:
/// change either and the version-14 promise ("loads at the sound it had") breaks in one of the two places.
#[test]
fn the_files_defaults_are_the_launch_position() {
    let shared = acid_app::state::SharedState::new();
    assert_eq!(
        acid_app::persist::mix_from(&shared),
        acid_app::persist::Mix::default(),
        "an absent mix is a device nobody has moved"
    );
    let rack = acid_app::device::GlobalMix::default();
    assert_eq!(
        acid_app::persist::global_mix_from(&rack),
        acid_app::persist::GlobalMix::default(),
        "an absent rack mix is the rack a new session opens on"
    );
}

#[test]
fn a_bank_carries_no_mix() {
    // A bank is one machine's patterns and the machine they were written for. The mix is the rack's, so a bank document has no
    // field for it — and its bytes stay the shape they were, which is what an older build reading this one depends on.
    let document = BankDocument::of(&PatternBank::factory(), DeviceKind::Acid, Vec::new());
    let json = serde_json::to_string(&document).unwrap();
    assert!(
        !json.contains("mix"),
        "a bank document has no mix in it: {json}"
    );
    assert!(
        !json.contains("global"),
        "and no rack-wide mix either: {json}"
    );

    // This build reads a bank an older one wrote, and stamps it with its own number.
    let dir = tempfile::tempdir().unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&json).unwrap();
    legacy["version"] = serde_json::json!(14);
    std::fs::create_dir_all(dir.path().join("banks")).unwrap();
    std::fs::write(
        bank_path(dir.path(), "Old"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let back = load_bank(dir.path(), "Old").unwrap();
    assert_eq!(back.version, SAVE_VERSION);
    assert_eq!(back.kind, "ACID");
}

#[test]
fn a_rack_file_carries_the_mix() {
    // A rack document carries the same two mixes a song does: a rack is a console's worth of positions, and recalling one that
    // forgot them would put every fader back at unity.
    let rack = Rack::from_saved(&SavedState::default());
    let mut document = RackDocument::of(&rack);
    document.devices[0].mix.pan = -1.0;
    document.devices[0].mix.global_sends[0] = 0.5;
    document.global.master = 0.25;

    let dir = tempfile::tempdir().unwrap();
    save_rack(dir.path(), "Mix Rack", &document).unwrap();
    let back = load_rack(dir.path(), "Mix Rack").unwrap();
    assert_eq!(
        meaning(&back.devices[0].mix),
        meaning(&document.devices[0].mix)
    );
    assert_eq!(meaning(&back.global), meaning(&document.global));

    // And loading it writes the atomics the mixer reads, not just the document.
    let saved = back.into_saved();
    let rebuilt = Rack::from_saved(&saved);
    assert_eq!(rebuilt.devices()[0].state.pan.get(), -1.0);
    assert_eq!(rebuilt.devices()[0].state.global_sends[0].get(), 0.5);
    assert_eq!(rebuilt.global_arc().master.get(), 0.25);
}
#[test]
fn the_master_and_machine_volumes_survive_a_save_and_load() {
    let rack = Rack::from_saved(&SavedState::default());
    rack.devices()[0].state.volume.set(0.37);
    rack.global_arc().master.set(0.42);
    let saved = rack_to_saved(&rack);
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let back = load(dir.path()).unwrap().unwrap();
    let rebuilt = Rack::from_saved(&back);
    assert_eq!(
        rebuilt.devices()[0].state.volume.get(),
        0.37,
        "the machine's VOLUME survived the load"
    );
    assert_eq!(
        rebuilt.global_arc().master.get(),
        0.42,
        "the master fader survived the load"
    );
}

#[test]
fn solo_is_not_saved_and_a_manual_mute_survives_while_solo_is_on() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let second = rack
        .add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.devices()[0].state.set_mute(true);
    rack.click_solo(second, false);
    let saved = rack_to_saved(&rack);
    assert!(saved.devices[0].muted, "the manual mute is written");
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let back = load(dir.path()).unwrap().unwrap();
    let rebuilt = Rack::from_saved(&back);
    assert!(
        rebuilt.soloed().is_empty(),
        "solo is monitoring, never saved"
    );
    assert!(rebuilt.devices()[0].state.is_muted());
    assert!(!rebuilt.devices()[0].state.solo_active());
    assert!(!rebuilt.devices()[1].state.solo_active());
}

/// What a value says to the file: the fields this build writes.
fn meaning<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).expect("a value the file would carry")
}

#[test]
fn the_current_file_writes_no_legacy_fields() {
    let state = SavedState::default();
    let text = serde_json::to_string(&state).unwrap();
    for legacy in [
        "reverb_on",
        "reverb_size",
        "reverb_damp",
        "reverb_predelay",
        "delay_on",
        "delay_time",
        "delay_free",
        "delay_feedback",
        "delay_tone",
        "delay_pingpong",
        "verb_send",
        "delay_send",
        "verb_pre",
        "cc_map",
        "\"juno\":",
        "\"tx81z\":",
    ] {
        assert!(!text.contains(legacy), "{legacy} is not written");
    }
    // The two scalar rack sends are prefixes of the arrays that replaced them, so they are checked as keys.
    for legacy in ["\"global_send\":", "\"global_delay_send\":"] {
        assert!(!text.contains(legacy), "{legacy} is not written");
    }
    assert!(
        text.contains("\"slots\"")
            && text.contains("\"sends\"")
            && text.contains("\"global_sends\""),
        "and the slots are what it writes"
    );
}
#[test]
fn the_slots_survive_a_round_trip() {
    // A song saved by this build comes back the same, whichever kind each slot holds and whatever the knobs say.
    let mut state = SavedState::default();
    state.devices[0].mix.slots[0] = SavedSlot {
        kind: EffectKind::Delay.index() as u8,
        routing: Routing::Insert.index() as u8,
        sidechain: 0,
        key_pre: false,
        on: true,
        knobs: [0.1, 0.2, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        switches: [true, false],
        mode: 0,
        sample: None,
    };
    state.devices[0].mix.slots[1] = SavedSlot {
        kind: EffectKind::Reverb.index() as u8,
        routing: Routing::Send.index() as u8,
        sidechain: 0,
        key_pre: false,
        on: false,
        knobs: [0.9, 0.8, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        switches: [false, true],
        mode: 0,
        sample: None,
    };
    state.devices[0].mix.sends = [0.25, 0.75];
    state.devices[0].mix.global_sends = [0.5, 0.05];
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.devices[0].mix.slots, state.devices[0].mix.slots);
    assert_eq!(opened.devices[0].mix.sends, state.devices[0].mix.sends);
    assert_eq!(
        opened.devices[0].mix.global_sends,
        state.devices[0].mix.global_sends
    );
}

#[test]
fn a_slot_kind_past_the_catalogue_lands_on_that_rows_own_kind() {
    // A hand-edited or corrupted document may hold any byte. `EffectKind::from_index` clamps a 200 to the last kind, but the row
    // it is on decides the repair: slot 1 is a room's row and slot 2 an echo's, so a wild byte cannot silently turn a strip's room
    // into a crusher. The repaired index is written back, so the next save is honest about what is playing.
    let state = SavedState::default();
    let mut document = serde_json::to_value(&state).expect("the default session serialises");
    document["devices"][0]["mix"]["slots"][0]["kind"] = serde_json::json!(200);
    document["devices"][0]["mix"]["slots"][1]["kind"] = serde_json::json!(200);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[0].mix.slots[0].kind,
        EffectKind::Reverb.index() as u8,
        "slot 1's row is a room"
    );
    assert_eq!(
        opened.devices[0].mix.slots[1].kind,
        EffectKind::Delay.index() as u8,
        "and slot 2's is an echo"
    );
}

#[test]
fn a_wild_routing_byte_is_a_send() {
    let state = SavedState::default();
    let mut document = serde_json::to_value(&state).expect("a document");
    document["devices"][0]["mix"]["slots"][0]["routing"] = serde_json::json!(200);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[0].mix.slots[0].routing,
        Routing::Send.index() as u8
    );
}

#[test]
fn a_rack_slot_never_inserts() {
    // The rack's two slots are fed by every strip's global send; they have no channel to sit in, so a file is repaired rather than
    // honoured.
    let state = SavedState::default();
    let mut document = serde_json::to_value(&state).expect("a document");
    document["global"]["slots"][0]["routing"] = serde_json::json!(Routing::Insert.index());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.global.slots[0].routing, Routing::Send.index() as u8);
    assert_eq!(opened.global.slots[1].routing, Routing::Send.index() as u8);
}

/// A document with the given device numbers, both halves repaired by `sanitize` on load.
fn devices(numbered: &[usize]) -> SavedState {
    let mut state = SavedState::default();
    state.devices = numbered
        .iter()
        .map(|number| {
            let mut device = SavedDevice::default();
            device.number = *number;
            device.name = format!("ACID {number}");
            device
        })
        .collect();
    state
}

#[test]
fn a_sidechain_survives_a_round_trip() {
    // A track slot keyed to the second device, and the rack's first slot keyed to the first: both come back as they were.
    let mut state = devices(&[1, 2]);
    state.devices[0].mix.slots[0].sidechain = 2;
    state.global.slots[0].sidechain = 1;
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.devices[0].mix.slots[0].sidechain, 2);
    assert_eq!(
        opened.global.slots[0].sidechain, 1,
        "the rack may name any track"
    );
}

#[test]
fn a_key_tap_survives_a_round_trip() {
    // The tap is a byte like any other: what the panel writes, the save carries and the load writes back.
    let mut state = devices(&[1, 2]);
    state.devices[0].mix.slots[0].key_pre = true;
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert!(opened.devices[0].mix.slots[0].key_pre);
    assert!(
        !opened.devices[0].mix.slots[1].key_pre,
        "and the slot beside it is untouched"
    );
}

#[test]
fn a_slots_byte_is_what_the_file_carries() {
    // The file's fields and the slots' atomics are one fact: the save reads `slot.sidechain()` and `slot.key_pre()`, and the load writes
    // both back to the slot the mixer reads. `a_sidechain_survives_a_round_trip` and `a_key_tap_survives_a_round_trip` build their
    // `SavedSlot`s by hand, so either wire could be missing and they would still pass.
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Acid)
        .expect("room for a second device");
    let source = rack.devices()[1].number;
    rack.devices()[0]
        .state
        .slots
        .first()
        .expect("two slots")
        .set_sidechain(source);
    rack.devices()[0]
        .state
        .slots
        .first()
        .expect("two slots")
        .set_key_pre(true);
    let mut saved = rack_to_saved(&rack);
    assert_eq!(
        saved.devices[0].mix.slots[0].sidechain, source,
        "the save reads the slot's source byte"
    );
    assert!(
        saved.devices[0].mix.slots[0].key_pre,
        "and the slot's tap byte"
    );
    sanitize(&mut saved);
    let shared = saved_to_shared(&saved);
    assert_eq!(
        shared.slots[0].sidechain(),
        source,
        "and the load writes the source back to the slot the mixer listens to"
    );
    assert!(
        shared.slots[0].key_pre(),
        "and the tap with it, or a player's pre-fader key would come back post-fader"
    );
}

#[test]
fn a_sidechain_to_a_missing_device_is_self() {
    // A number no device owns is repaired to `0` rather than left pointing at nothing.
    let mut state = devices(&[1]);
    state.devices[0].mix.slots[0].sidechain = 9;
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.devices[0].mix.slots[0].sidechain, 0);
}

#[test]
fn a_track_never_keys_itself() {
    // "Self" has one spelling — SELF is `0` — so a track slot naming its own device is repaired to `0`.
    let mut state = devices(&[1]);
    state.devices[0].mix.slots[1].sidechain = 1;
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.devices[0].mix.slots[1].sidechain, 0);
}

#[test]
fn a_device_numbered_zero_is_repaired_so_zero_is_only_self() {
    // `0` is the sentinel for SELF, so a hand-edited document may not number a device `0`: the number is floored.
    let state = devices(&[1]);
    let mut document = serde_json::to_value(&state).expect("a document");
    document["devices"][0]["number"] = serde_json::json!(0);
    document["devices"][0]["mix"]["slots"][0]["sidechain"] = serde_json::json!(0);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert!(
        opened.devices[0].number >= 1,
        "a device may not be numbered zero: {}",
        opened.devices[0].number
    );
    assert_eq!(
        opened.devices[0].mix.slots[0].sidechain, 0,
        "and `0` still means SELF"
    );
}

#[test]
fn midi_slot_kinds_round_trip_through_track_slots() {
    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let acid = Arc::clone(&rack.device().state);
    acid.slots[0].set_kind(EffectKind::MidiDelay);
    acid.slots[0].set_on(true);
    acid.slots[0].set_knob(0, 0.5);
    acid.slots[0].set_knob(1, 0.75);
    acid.slots[0].set_knob(2, 0.25);
    acid.slots[1].set_kind(EffectKind::Chord);
    acid.slots[1].set_on(true);
    acid.slots[1].set_switch(0, true);
    let sampler_index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let sampler = Arc::clone(&rack.devices()[sampler_index].state);
    sampler.slots[0].set_kind(EffectKind::Arpeggiator);
    sampler.slots[0].set_on(true);
    sampler.slots[0].set_knob(2, 1.0);
    sampler.slots[0].set_switch(1, true);

    let saved = rack_to_saved(&rack);
    save(dir.path(), &saved).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.version, SAVE_VERSION);
    assert_eq!(
        opened.devices[0].mix.slots[0].kind,
        EffectKind::MidiDelay.index() as u8
    );
    assert_eq!(
        opened.devices[0].mix.slots[1].kind,
        EffectKind::Chord.index() as u8
    );
    assert_eq!(
        opened.devices[sampler_index].mix.slots[0].kind,
        EffectKind::Arpeggiator.index() as u8
    );
    assert!(opened.devices[0].mix.slots[0].on);
    assert!(opened.devices[0].mix.slots[1].switches[0]);
    assert!(opened.devices[sampler_index].mix.slots[0].switches[1]);

    let rebuilt = Rack::from_saved(&opened);
    let acid = &rebuilt.devices()[0].state;
    assert_eq!(acid.slots[0].kind(), EffectKind::MidiDelay);
    assert_eq!(acid.slots[1].kind(), EffectKind::Chord);
    assert!(acid.slots[0].is_on());
    assert!((acid.slots[0].knob(1) - 0.75).abs() < 1e-6);
    assert!(acid.slots[1].switch(0));
    let sampler = &rebuilt.devices()[sampler_index].state;
    assert_eq!(sampler.slots[0].kind(), EffectKind::Arpeggiator);
    assert!(sampler.slots[0].is_on());
    assert!((sampler.slots[0].knob(2) - 1.0).abs() < 1e-6);
    assert!(sampler.slots[0].switch(1));
}

#[test]
fn a_saved_global_or_drum_midi_kind_is_repaired_to_audio() {
    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let acid = Arc::clone(&rack.device().state);
    acid.slots[0].set_kind(EffectKind::MidiDelay);
    acid.slots[1].set_kind(EffectKind::Chord);
    let drums_index = rack.add(DeviceKind::Drums).expect("drums fits");
    let mut saved = rack_to_saved(&rack);
    saved.global.slots[0].kind = EffectKind::MidiDelay.index() as u8;
    saved.global.slots[1].kind = EffectKind::Chord.index() as u8;
    saved.devices[drums_index].mix.slots[0].kind = EffectKind::Arpeggiator.index() as u8;
    saved.devices[drums_index].mix.slots[1].kind = EffectKind::MidiDelay.index() as u8;
    save(dir.path(), &saved).unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.global.slots[0].kind,
        EffectKind::Reverb.index() as u8,
        "a global MIDI kind is repaired to the slot's default audio kind"
    );
    assert_eq!(opened.global.slots[1].kind, EffectKind::Delay.index() as u8);
    assert_eq!(
        opened.devices[drums_index].mix.slots[0].kind,
        EffectKind::Reverb.index() as u8
    );
    assert_eq!(
        opened.devices[drums_index].mix.slots[1].kind,
        EffectKind::Delay.index() as u8
    );
    assert_eq!(
        opened.devices[0].mix.slots[0].kind,
        EffectKind::MidiDelay.index() as u8,
        "a pitched track keeps its MIDI kinds"
    );
    assert_eq!(
        opened.devices[0].mix.slots[1].kind,
        EffectKind::Chord.index() as u8
    );

    let rebuilt = Rack::from_saved(&opened);
    assert_eq!(rebuilt.global_arc().slots[0].kind(), EffectKind::Reverb);
    assert_eq!(
        rebuilt.devices()[drums_index].state.slots[0].kind(),
        EffectKind::Reverb
    );
    assert_eq!(
        rebuilt.devices()[drums_index].state.slots[1].kind(),
        EffectKind::Delay
    );
    assert_eq!(
        rebuilt.devices()[0].state.slots[0].kind(),
        EffectKind::MidiDelay
    );
}

#[test]
fn a_pump_slot_round_trips_through_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let rack = Rack::from_saved(&SavedState::default());
    let state = Arc::clone(&rack.device().state);
    state.slots[0].set_kind(EffectKind::Pump);
    state.slots[0].set_on(true);
    state.slots[0].set_knob(0, 0.75);
    state.slots[0].set_knob(1, 0.25);
    state.slots[0].set_knob(2, 0.8);
    let saved = rack_to_saved(&rack);
    save(dir.path(), &saved).unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[0].mix.slots[0].kind,
        EffectKind::Pump.index() as u8
    );
    assert!(opened.devices[0].mix.slots[0].on);
    let rebuilt = Rack::from_saved(&opened);
    let slot = &rebuilt.devices()[0].state.slots[0];
    assert_eq!(slot.kind(), EffectKind::Pump);
    assert!(slot.is_on());
    for (index, expected) in [0.75f32, 0.25, 0.8].into_iter().enumerate() {
        assert!(
            (slot.knob(index) - expected).abs() < 1e-6,
            "knob {index}: {} against {expected}",
            slot.knob(index)
        );
    }
}

#[test]
fn an_fm_device_round_trips_kind_patch_and_algo() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Fm).expect("room for FM");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_fm_patch(Some(acid_app::fm_banks::FmVoice::takka("GLASS EP")));
    assert!(acid_app::fm_banks::fill_if_silent_with(&state, &[]));
    state.set_fm_algo(23);
    let saved = rack_to_saved(&rack);
    let fm = saved.devices[index].clone();
    assert_eq!(fm.kind, "FM");
    assert_eq!(fm.fm.patch.as_deref(), Some("GLASS EP"));
    assert_eq!(fm.fm.algo, 23);
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Fm);
    assert_eq!(
        rebuilt_state.want_fm_patch(),
        Some(acid_app::fm_banks::FmVoice::takka("GLASS EP"))
    );
    assert_eq!(rebuilt_state.fm_algo(), 23);
    assert!(acid_app::fm_banks::fill_if_silent_with(rebuilt_state, &[]));
    assert_eq!(rebuilt_state.fm_patch().unwrap().name, "GLASS EP");
    assert_eq!(
        rebuilt_state.fm_algo(),
        23,
        "resolving the saved voice keeps the saved ALGO override"
    );
}

#[test]
fn a_saved_fm_algo_override_survives_resolving_the_default_voice() {
    let mut saved = SavedState::default();
    let mut device = a_saved_device(2, "FM 2", "FM");
    device.fm = acid_app::persist::SavedFm {
        patch: None,
        algo: 23,
        bank: "takka".to_string(),
    };
    saved.devices.push(device);
    let rebuilt = Rack::from_saved(&saved);
    let state = rebuilt
        .devices()
        .iter()
        .find(|d| matches!(d.kind(), DeviceKind::Fm))
        .unwrap();
    assert_eq!(state.state.fm_algo(), 23);
    assert!(acid_app::fm_banks::fill_if_silent_with(&state.state, &[]));
    assert_eq!(state.state.fm_patch().unwrap().name, "FM INIT");
    assert_eq!(
        state.state.fm_algo(),
        23,
        "a saved default voice keeps its saved ALGO override"
    );
}

#[test]
fn out_of_range_fm_algo_is_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let rack = Rack::from_saved(&SavedState::default());
    let mut saved = rack_to_saved(&rack);
    let mut fm_device = a_saved_device(2, "FM 2", "FM");
    fm_device.fm = acid_app::persist::SavedFm {
        patch: None,
        algo: 255,
        bank: "takka".to_string(),
    };
    saved.devices.push(fm_device);
    save(dir.path(), &saved).unwrap();
    let opened = load_or_default(dir.path());
    let fm = opened.devices.iter().find(|d| d.kind == "FM").unwrap();
    assert_eq!(fm.fm.algo, 31);
    let rebuilt = Rack::from_saved(&opened);
    let fm_state = rebuilt
        .devices()
        .iter()
        .find(|d| matches!(d.kind(), DeviceKind::Fm))
        .unwrap();
    assert_eq!(fm_state.state.fm_algo(), 31);
    assert_eq!(fm_state.state.snapshot().fm_algo, 31);
}

#[test]
fn an_unknown_fm_patch_name_falls_back_to_fm_init_with_a_notice() {
    let missing = acid_app::fm_banks::FmVoice::takka("MISSING VOICE");
    let notice = acid_app::fm_banks::missing_notice_with(&missing, &[]).expect("notice");
    assert!(notice.contains("MISSING VOICE"));
    assert!(notice.contains("FM INIT"));
    assert_eq!(
        acid_app::fm_banks::missing_notice_with(
            &acid_app::fm_banks::FmVoice::takka("FM INIT"),
            &[]
        ),
        None
    );
    assert_eq!(
        acid_app::fm_banks::missing_notice_with(
            &acid_app::fm_banks::FmVoice::takka("GLASS EP"),
            &[]
        ),
        None
    );
}

#[test]
fn an_fm_bank_voice_and_algo_override_round_trip() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Fm).expect("room for FM");
    let state = Arc::clone(&rack.devices()[index].state);
    let voice = acid_app::fm_banks::FmVoice {
        bank: "rom2a".to_string(),
        name: "PICCOLO".to_string(),
    };
    state.set_want_fm_patch(Some(voice.clone()));
    assert!(acid_app::fm_banks::fill_if_silent_with(&state, &[]));
    state.set_fm_algo(23);
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].fm.bank, "rom2a");
    assert_eq!(saved.devices[index].fm.patch.as_deref(), Some("PICCOLO"));
    assert_eq!(saved.devices[index].fm.algo, 23);

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.want_fm_patch(), Some(voice));
    assert!(acid_app::fm_banks::fill_if_silent_with(rebuilt_state, &[]));
    assert_eq!(rebuilt_state.fm_voice().unwrap().bank, "rom2a");
    assert_eq!(rebuilt_state.fm_patch().unwrap().name, "PICCOLO");
    assert_eq!(
        rebuilt_state.fm_algo(),
        23,
        "resolving the saved bank voice keeps the saved ALGO override"
    );
}

#[test]
fn duplicate_fm_voice_names_keep_their_banks_through_save_and_load() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Fm).expect("room for FM");
    let state = Arc::clone(&rack.devices()[index].state);
    let rom1a = acid_app::fm_banks::FmVoice {
        bank: "rom1a".to_string(),
        name: "PIANO   1".to_string(),
    };
    state.set_want_fm_patch(Some(rom1a.clone()));
    assert!(acid_app::fm_banks::fill_if_silent_with(&state, &[]));
    state.set_fm_algo(11);
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].fm.bank, "rom1a");
    assert_eq!(saved.devices[index].fm.patch.as_deref(), Some("PIANO   1"));

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.want_fm_patch(), Some(rom1a.clone()));
    assert!(acid_app::fm_banks::fill_if_silent_with(rebuilt_state, &[]));
    assert_eq!(rebuilt_state.fm_voice(), Some(rom1a));
    let first_packed = rebuilt_state.fm_patch().unwrap().to_packed();
    let rom3a = acid_app::fm_banks::FmVoice {
        bank: "rom3a".to_string(),
        name: "PIANO   1".to_string(),
    };
    rebuilt_state.set_want_fm_patch(Some(rom3a.clone()));
    assert!(acid_app::fm_banks::fill_if_silent_with(rebuilt_state, &[]));
    assert_eq!(rebuilt_state.fm_voice(), Some(rom3a));
    assert_ne!(rebuilt_state.fm_patch().unwrap().to_packed(), first_packed);
}

#[test]
fn a_junior_device_round_trips_kind_patch_and_bank() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Junior).expect("room for Junior");
    let state = Arc::clone(&rack.devices()[index].state);
    let name = acid_app::junior_patches::takka_names()[1];
    state.set_want_junior_patch(Some(acid_app::junior_banks::JuniorVoice::takka(name)));
    assert!(acid_app::junior_banks::fill_if_silent_with(&state, &[]));
    let saved = rack_to_saved(&rack);
    let junior = saved.devices[index].clone();
    assert_eq!(junior.kind, "JUNIOR");
    assert_eq!(junior.junior.patch.as_deref(), Some(name));
    assert_eq!(junior.junior.bank, acid_app::junior_banks::JUNIOR_BANK);
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Junior);
    assert_eq!(
        rebuilt_state.want_junior_patch(),
        Some(acid_app::junior_banks::JuniorVoice::takka(name))
    );
    assert!(acid_app::junior_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(rebuilt_state.junior_patch().unwrap().name, name);
    assert_eq!(
        rebuilt_state.junior_voice(),
        Some(acid_app::junior_banks::JuniorVoice::takka(name))
    );
}

#[test]
fn a_texzy_device_round_trips_its_kind_caption_and_init_voice() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Texzy).expect("room for TEXZY");
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].kind, "TEXZY");
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Texzy);
    assert_eq!(
        rebuilt_state.texzy_patch().expect("seeded").name,
        "TEXZY INIT"
    );
    assert_eq!(
        rebuilt_state.texzy_voice().map(|voice| voice.name),
        Some("TEXZY INIT".to_string())
    );
}

#[test]
fn an_imported_junior_voice_keeps_its_bank_through_save_and_load() {
    let imported = acid_app::persist::SavedJunoBank {
        name: "MY JUNIOR".to_string(),
        voices: vec![acid_app::junior_patches::takka_first().to_packed()],
    };
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Junior).expect("room for Junior");
    let state = Arc::clone(&rack.devices()[index].state);
    let voice = acid_app::junior_banks::JuniorVoice {
        bank: "user:MY JUNIOR".to_string(),
        name: acid_app::junior_banks::imported_voice_name(0),
    };
    state.set_want_junior_patch(Some(voice.clone()));
    assert!(acid_app::junior_banks::fill_if_silent_with(
        &state,
        std::slice::from_ref(&imported)
    ));
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].junior.bank, "user:MY JUNIOR");
    assert_eq!(
        saved.devices[index].junior.patch.as_deref(),
        Some(acid_app::junior_banks::imported_voice_name(0).as_str())
    );

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.want_junior_patch(), Some(voice.clone()));
    assert!(acid_app::junior_banks::fill_if_silent_with(
        rebuilt_state,
        std::slice::from_ref(&imported)
    ));
    assert_eq!(rebuilt_state.junior_voice(), Some(voice));
}

#[test]
fn a_junior_factory_section_voice_round_trips_and_a_legacy_factory_bank_normalizes() {
    let voice = |bank: &str, name: &str| acid_app::junior_banks::JuniorVoice {
        bank: bank.to_string(),
        name: name.to_string(),
    };

    // A section-qualified voice survives save, load and fill unchanged.
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Junior).expect("room for Junior");
    let mut saved = rack_to_saved(&rack);
    saved.devices[index].junior = SavedJunior {
        patch: Some("Trumpet".to_string()),
        bank: "factory:brass".to_string(),
    };
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(
        rebuilt_state.want_junior_patch(),
        Some(voice("factory:brass", "Trumpet"))
    );
    assert!(acid_app::junior_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(
        rebuilt_state.junior_voice(),
        Some(voice("factory:brass", "Trumpet"))
    );
    assert_eq!(rebuilt_state.junior_patch().unwrap().name, "Trumpet");

    // The legacy `factory` key is accepted and normalized to the voice's section.
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Junior).expect("room for Junior");
    let mut saved = rack_to_saved(&rack);
    saved.devices[index].junior = SavedJunior {
        patch: Some("Accordion".to_string()),
        bank: "factory".to_string(),
    };
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(
        rebuilt_state.want_junior_patch(),
        Some(voice("factory", "Accordion"))
    );
    assert!(acid_app::junior_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(
        rebuilt_state.junior_voice(),
        Some(voice("factory:winds", "Accordion"))
    );
    assert_eq!(rebuilt_state.junior_patch().unwrap().name, "Accordion");
}

#[test]
fn the_junior_half_is_appended_after_amp_env() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Junior).expect("room for Junior");
    let saved = rack_to_saved(&rack);
    let text = serde_json::to_string(&saved).unwrap();
    let junior_device = text.find("\"kind\":\"JUNIOR\"").unwrap();
    let device = &text[junior_device..];
    let amp_env = device.find("\"amp_env\"").unwrap();
    let junior = device.find("\"junior\"").unwrap();
    assert!(
        amp_env < junior,
        "junior is appended after amp_env so older builds read the prefix unchanged"
    );
}

#[test]
fn a_texzy_device_round_trips_patch_bank_and_algo() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Texzy).expect("room for TEXZY");
    let state = Arc::clone(&rack.devices()[index].state);
    let name = acid_app::texzy_patches::takka_names()[1];
    state.set_want_texzy_patch(Some(acid_app::texzy_banks::TexzyVoice::takka(name)));
    assert!(acid_app::texzy_banks::fill_if_silent_with(&state, &[]));
    state.set_texzy_algo(5);
    let saved = rack_to_saved(&rack);
    let texzy = saved.devices[index].clone();
    assert_eq!(texzy.kind, "TEXZY");
    assert_eq!(texzy.texzy.patch.as_deref(), Some(name));
    assert_eq!(texzy.texzy.bank, acid_app::texzy_banks::TEXZY_BANK);
    assert_eq!(texzy.texzy.algo, 5);

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Texzy);
    assert_eq!(
        rebuilt_state.want_texzy_patch(),
        Some(acid_app::texzy_banks::TexzyVoice::takka(name))
    );
    assert!(acid_app::texzy_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(rebuilt_state.texzy_patch().unwrap().name, name);
    assert_eq!(
        rebuilt_state.texzy_voice(),
        Some(acid_app::texzy_banks::TexzyVoice::takka(name))
    );
    assert_eq!(
        rebuilt_state.texzy_algo(),
        5,
        "resolving the saved TEXZY voice keeps the saved ALGO override"
    );
}

#[test]
fn an_imported_texzy_voice_keeps_its_bank_through_save_and_load() {
    let imported = acid_app::persist::SavedTx81zBank {
        name: "MY TX".to_string(),
        voices: vec![acid_app::texzy_patches::takka_first().to_packed()],
    };
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Texzy).expect("room for TEXZY");
    let state = Arc::clone(&rack.devices()[index].state);
    let voice = acid_app::texzy_banks::TexzyVoice {
        bank: "user:MY TX".to_string(),
        name: "TEXZY INIT".to_string(),
    };
    state.set_want_texzy_patch(Some(voice.clone()));
    assert!(acid_app::texzy_banks::fill_if_silent_with(
        &state,
        std::slice::from_ref(&imported)
    ));
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].texzy.bank, "user:MY TX");
    assert_eq!(
        saved.devices[index].texzy.patch.as_deref(),
        Some("TEXZY INIT")
    );

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.want_texzy_patch(), Some(voice.clone()));
    assert!(acid_app::texzy_banks::fill_if_silent_with(
        rebuilt_state,
        std::slice::from_ref(&imported)
    ));
    assert_eq!(rebuilt_state.texzy_voice(), Some(voice));
}

#[test]
fn the_texzy_half_is_appended_after_junior() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.add(DeviceKind::Texzy).expect("room for TEXZY");
    let saved = rack_to_saved(&rack);
    let text = serde_json::to_string(&saved).unwrap();
    let texzy_device = text.find("\"kind\":\"TEXZY\"").unwrap();
    let device = &text[texzy_device..];
    let junior = device.find("\"junior\"").unwrap();
    let texzy = device.find("\"texzy\"").unwrap();
    assert!(
        junior < texzy,
        "texzy is appended after junior so older builds read the prefix unchanged"
    );
}

#[test]
fn a_ceazy_device_round_trips_its_kind_caption_and_init_voice() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Ceazy).expect("room for CEAZY");
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].kind, "CEAZY");
    assert_eq!(
        saved.devices[index].ceazy.bank,
        acid_app::ceazy_banks::CEAZY_BANK
    );
    assert_eq!(
        saved.devices[index].ceazy.patch.as_deref(),
        Some("CEAZY INIT"),
        "a fresh CEAZY saves its seeded init voice name"
    );
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Ceazy);
    assert_eq!(
        rebuilt_state.ceazy_patch().expect("seeded").name,
        "CEAZY INIT"
    );
    assert_eq!(
        rebuilt_state.ceazy_voice().map(|voice| voice.name),
        Some("CEAZY INIT".to_string())
    );
    assert_eq!(
        rebuilt_state.amp_env(),
        acid_app::ceazy_patches::takka_first().amp_env(),
        "a rebuilt fresh CEAZY starts equal to CEAZY INIT's ADSR seed"
    );
}

#[test]
fn a_ceazy_device_round_trips_patch_bank_and_moved_amp_env() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Ceazy).expect("room for CEAZY");
    let state = Arc::clone(&rack.devices()[index].state);
    let name = acid_app::ceazy_patches::takka_names()[1];
    state.set_want_ceazy_patch(Some(acid_app::ceazy_banks::CeazyVoice::takka(name)));
    assert!(acid_app::ceazy_banks::fill_if_silent_with(&state, &[]));
    let moved = acid_core::adsr::AmpEnvSettings {
        attack: 0.2,
        decay: 0.8,
        sustain: 0.45,
        release: 0.65,
    }
    .clamped();
    state.set_amp_env(moved);
    let saved = rack_to_saved(&rack);
    let ceazy = saved.devices[index].clone();
    assert_eq!(ceazy.kind, "CEAZY");
    assert_eq!(ceazy.ceazy.patch.as_deref(), Some(name));
    assert_eq!(ceazy.ceazy.bank, acid_app::ceazy_banks::CEAZY_BANK);
    assert_eq!(
        ceazy.amp_env,
        Some(acid_app::persist::SavedAmpEnv::from_settings(moved)),
        "the moved ADSR box is saved in amp_env"
    );

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Ceazy);
    assert_eq!(rebuilt_state.amp_env(), moved);
    assert_eq!(
        rebuilt_state.want_ceazy_patch(),
        Some(acid_app::ceazy_banks::CeazyVoice::takka(name))
    );
    assert!(acid_app::ceazy_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(rebuilt_state.ceazy_patch().expect("resolved").name, name);
    assert_eq!(
        rebuilt_state.ceazy_voice(),
        Some(acid_app::ceazy_banks::CeazyVoice::takka(name))
    );
    assert_eq!(
        rebuilt_state.amp_env(),
        moved,
        "fill_if_silent_with resolving the saved voice preserves the moved ADSR box"
    );
}

#[test]
fn the_ceazy_half_is_appended_after_random() {
    let saved = rack_to_saved(&Rack::from_saved(&SavedState::default()));
    let text = serde_json::to_string(&saved).unwrap();
    let random = text.find("\"random\"").unwrap();
    let ceazy = text.find("\"ceazy\"").unwrap();
    assert!(
        random < ceazy,
        "ceazy is appended after random so older builds read the prefix unchanged"
    );
    assert!(
        text.contains("\"ceazy\":{\"patch\":null,\"bank\":\"ceazy\"}"),
        "the default ceazy half names its default bank: {text}"
    );
}

#[test]
fn a_ceazy_device_without_the_field_loads_as_the_default_bank() {
    let mut value = serde_json::to_value(SavedDevice::default()).unwrap();
    value
        .as_object_mut()
        .expect("a saved device object")
        .remove("ceazy");
    let device: SavedDevice = serde_json::from_value(value).expect("older device loads");
    assert_eq!(device.ceazy.patch, None);
    assert_eq!(device.ceazy.bank, "ceazy");
}

#[test]
fn a_corgy_device_round_trips_its_kind_caption_and_init_voice() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Corgy).expect("room for CORGY");
    let saved = rack_to_saved(&rack);
    assert_eq!(saved.devices[index].kind, "CORGY");
    assert_eq!(
        saved.devices[index].corgy.bank,
        acid_app::corgy_banks::CORGY_BANK
    );
    assert_eq!(
        saved.devices[index].corgy.patch.as_deref(),
        Some("CORGY INIT"),
        "a fresh CORGY saves its seeded init voice name"
    );
    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Corgy);
    assert_eq!(
        rebuilt_state.corgy_patch().expect("seeded").name,
        "CORGY INIT"
    );
    assert_eq!(
        rebuilt_state.corgy_voice().map(|voice| voice.name),
        Some("CORGY INIT".to_string())
    );
    assert_eq!(
        rebuilt_state.amp_env(),
        acid_app::corgy_patches::takka_first().amp_env(),
        "a rebuilt fresh CORGY starts equal to CORGY INIT's ADSR seed"
    );
}

#[test]
fn a_corgy_device_round_trips_patch_bank_and_moved_amp_env() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Corgy).expect("room for CORGY");
    let state = Arc::clone(&rack.devices()[index].state);
    let name = acid_app::corgy_patches::takka_names()[1];
    state.set_want_corgy_patch(Some(acid_app::corgy_banks::CorgyVoice::takka(name)));
    assert!(acid_app::corgy_banks::fill_if_silent_with(&state, &[]));
    let moved = acid_core::adsr::AmpEnvSettings {
        attack: 0.2,
        decay: 0.8,
        sustain: 0.45,
        release: 0.65,
    }
    .clamped();
    state.set_amp_env(moved);
    let saved = rack_to_saved(&rack);
    let corgy = saved.devices[index].clone();
    assert_eq!(corgy.kind, "CORGY");
    assert_eq!(corgy.corgy.patch.as_deref(), Some(name));
    assert_eq!(corgy.corgy.bank, acid_app::corgy_banks::CORGY_BANK);
    assert_eq!(
        corgy.amp_env,
        Some(acid_app::persist::SavedAmpEnv::from_settings(moved)),
        "the moved ADSR box is saved in amp_env"
    );

    let rebuilt = Rack::from_saved(&saved);
    let rebuilt_state = &rebuilt.devices()[index].state;
    assert_eq!(rebuilt_state.kind, DeviceKind::Corgy);
    assert_eq!(rebuilt_state.amp_env(), moved);
    assert_eq!(
        rebuilt_state.want_corgy_patch(),
        Some(acid_app::corgy_banks::CorgyVoice::takka(name))
    );
    assert!(acid_app::corgy_banks::fill_if_silent_with(
        rebuilt_state,
        &[]
    ));
    assert_eq!(rebuilt_state.corgy_patch().expect("resolved").name, name);
    assert_eq!(
        rebuilt_state.corgy_voice(),
        Some(acid_app::corgy_banks::CorgyVoice::takka(name))
    );
    assert_eq!(
        rebuilt_state.amp_env(),
        moved,
        "fill_if_silent_with resolving the saved voice preserves the moved ADSR box"
    );
}

#[test]
fn the_corgy_half_is_appended_after_ceazy() {
    let saved = rack_to_saved(&Rack::from_saved(&SavedState::default()));
    let text = serde_json::to_string(&saved).unwrap();
    let ceazy = text.find("\"ceazy\"").unwrap();
    let corgy = text.find("\"corgy\"").unwrap();
    assert!(
        ceazy < corgy,
        "corgy is appended after ceazy so older builds read the prefix unchanged"
    );
    assert!(
        text.contains("\"corgy\":{\"patch\":null,\"bank\":\"corgy\"}"),
        "the default corgy half names its default bank: {text}"
    );
}

#[test]
fn a_corgy_device_without_the_field_loads_as_the_default_bank() {
    let mut value = serde_json::to_value(SavedDevice::default()).unwrap();
    value
        .as_object_mut()
        .expect("a saved device object")
        .remove("corgy");
    let device: SavedDevice = serde_json::from_value(value).expect("older device loads");
    assert_eq!(device.corgy.patch, None);
    assert_eq!(device.corgy.bank, "corgy");
}

#[test]
fn arrangement_round_trips_through_a_song() {
    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState::default();
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    assert!(arrangement.place_bank(1, 0, acid_core::pattern::PatternId { bank: 0, number: 1 }));
    arrangement
        .track_mut_or_insert(1)
        .clips
        .push(acid_app::arrangement::OwnedClip {
            id: acid_app::arrangement::ClipId(2),
            envelopes: Vec::new(),
            pattern: Pattern::empty_in(Grid::ThirtySecond),
        });
    arrangement
        .track_mut_or_insert(1)
        .placements
        .push(acid_app::arrangement::Placement {
            start_bar: 1,
            bars: 2,
            clip: acid_app::arrangement::ClipRef::Owned(acid_app::arrangement::ClipId(2)),
        });
    arrangement.tidy();
    saved.arrangement = arrangement.clone();
    save_song(dir.path(), "Arranged", &saved).unwrap();
    let back = load_song(dir.path(), "Arranged").unwrap();
    assert_eq!(back.arrangement, arrangement);
    save(dir.path(), &saved).unwrap();
    let loaded = load_or_default(dir.path());
    assert_eq!(loaded.arrangement, arrangement);
}

#[test]
fn a_tempo_lane_survives_save_and_load() {
    use acid_app::automation::{AutomationLane, AutomationPoint, AutomationTarget, Curve};

    let dir = tempfile::tempdir().unwrap();
    let mut saved = SavedState::default();
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    lane.points = vec![
        AutomationPoint {
            tick: 0,
            value: 0.25,
            curve: Curve::Linear,
        },
        AutomationPoint {
            tick: 96,
            value: 0.75,
            curve: Curve::Smooth,
        },
    ];
    saved.arrangement.rack_automation = vec![lane.clone()];
    save(dir.path(), &saved).unwrap();
    let text = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(
        text.contains("\"control\": \"tempo\""),
        "the tempo target is written under its wire name"
    );
    let loaded = load_or_default(dir.path());
    assert_eq!(loaded.version, SAVE_VERSION);
    assert_eq!(loaded.arrangement.rack_automation, vec![lane]);
}

#[test]
fn a_version_60_document_loads_with_empty_automation() {
    let dir = tempfile::tempdir().unwrap();
    let mut document = serde_json::to_value(SavedState::default()).unwrap();
    document["version"] = serde_json::json!(60);
    document["arrangement"]
        .as_object_mut()
        .unwrap()
        .remove("rack_automation");
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_string(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.version, SAVE_VERSION,
        "a version-60 file is stamped with the build's format"
    );
    assert!(
        opened.arrangement.rack_automation.is_empty(),
        "an old song opens with no rack automation"
    );
}

#[test]
fn a_version_60_document_with_an_existing_rack_lane_loads_it_unchanged() {
    use acid_app::automation::{AutomationLane, AutomationPoint, AutomationTarget, Curve};

    let dir = tempfile::tempdir().unwrap();
    let lane = AutomationLane {
        target: AutomationTarget::Master,
        points: vec![
            AutomationPoint {
                tick: 0,
                value: 0.25,
                curve: Curve::Linear,
            },
            AutomationPoint {
                tick: 192,
                value: 0.75,
                curve: Curve::Hold,
            },
        ],
        enabled: true,
    };
    let mut document = serde_json::to_value(SavedState::default()).unwrap();
    document["version"] = serde_json::json!(60);
    document["arrangement"]["rack_automation"] = serde_json::to_value(vec![&lane]).unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_string(&document).unwrap(),
    )
    .unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.version, SAVE_VERSION,
        "a version-60 file is stamped with the build's format"
    );
    assert_eq!(
        opened.arrangement.rack_automation,
        vec![lane],
        "a rack lane that already existed in a version-60 file loads unchanged"
    );
}

#[test]
fn a_malformed_arrangement_is_sanitised_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut value = serde_json::to_value(SavedState::default()).unwrap();
    value["version"] = serde_json::json!(SAVE_VERSION);
    value["arrangement"] = serde_json::json!({
        "tracks": [
            {
                "device": 99,
                "placements": [{"start_bar": 0, "bars": 1, "clip": {"kind": "bank", "bank": 0, "number": 0}}],
                "clips": []
            },
            {
                "device": 1,
                "placements": [
                    {"start_bar": 0, "bars": 3, "clip": {"kind": "bank", "bank": 0, "number": 0}},
                    {"start_bar": 2, "bars": 1, "clip": {"kind": "bank", "bank": 0, "number": 1}}
                ],
                "clips": []
            }
        ],
        "loop_in": 5,
        "loop_out": 2,
        "loop_on": true
    });
    std::fs::write(
        dir.path().join("state.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    let loaded = load_or_default(dir.path());
    assert_eq!(
        loaded.arrangement.tracks.len(),
        1,
        "missing device lane dropped"
    );
    assert_eq!(loaded.arrangement.tracks[0].device, 1);
    assert_eq!(loaded.arrangement.tracks[0].placements.len(), 1);
    assert_eq!(loaded.arrangement.tracks[0].placements[0].start_bar, 0);
    assert_eq!(loaded.arrangement.tracks[0].placements[0].bars, 3);
    assert!(loaded.arrangement.loop_out > loaded.arrangement.loop_in);
}

#[test]
fn a_rack_document_writes_an_empty_arrangement_and_a_song_load_restores_it() {
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    assert!(arrangement.place_bank(1, 0, acid_core::pattern::PatternId { bank: 0, number: 1 }));
    let mut saved = SavedState::default();
    saved.arrangement = arrangement.clone();

    let rack = Rack::from_saved(&saved);
    assert_eq!(rack.arrangement(), &arrangement);
    assert_eq!(
        rack_to_saved(&rack).arrangement,
        acid_app::arrangement::Arrangement::default(),
        "a rack document belongs to no song"
    );
    let mut reloaded = Rack::from_saved(&SavedState::default());
    reloaded.replace_from_saved(&saved);
    assert_eq!(reloaded.arrangement(), &arrangement);
}

#[test]
fn sanitize_keeps_drums_without_amp_env() {
    use acid_app::device::DeviceKind;
    use acid_app::persist::SavedAmpEnv;
    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let drums = rack.add(DeviceKind::Drums).expect("room for drums");
    let saved = rack_to_saved(&rack);
    save(dir.path(), &saved).unwrap();
    let opened = load_or_default(dir.path());
    assert!(
        opened.devices[drums].amp_env.is_none(),
        "drums omit the amp-envelope block"
    );

    let mut hand = saved;
    hand.devices[drums].amp_env = Some(SavedAmpEnv {
        attack: 0.1,
        decay: 0.2,
        sustain: 0.3,
        release: 0.4,
    });
    sanitize(&mut hand);
    assert!(
        hand.devices[drums].amp_env.is_none(),
        "drums drops a hand-edited amp-envelope block on sanitize"
    );
}
#[test]
fn amp_env_round_trips_and_sanitizes() {
    use acid_app::device::DeviceKind;
    use acid_app::persist::SavedAmpEnv;
    use acid_core::adsr::AmpEnvSettings;
    let dir = tempfile::tempdir().unwrap();
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for sampler");
    let poly = rack.add(DeviceKind::PolySampler).expect("room for poly");
    let fm = rack.add(DeviceKind::Fm).expect("room for fm");
    let sampler_env = AmpEnvSettings {
        attack: 0.25,
        decay: 0.55,
        sustain: 0.7,
        release: 0.85,
    };
    rack.devices()[sampler].state.set_amp_env(sampler_env);
    rack.devices()[poly].state.set_amp_env(AmpEnvSettings {
        attack: 0.1,
        decay: 0.2,
        sustain: 0.3,
        release: 0.4,
    });
    rack.devices()[fm].state.set_amp_env(AmpEnvSettings {
        attack: 0.3,
        decay: 0.4,
        sustain: 0.45,
        release: 0.5,
    });
    let saved = rack_to_saved(&rack);
    let text = serde_json::to_string(&saved).unwrap();
    let device = text.find("\"clip_automation\"").unwrap();
    let env = text.find("\"amp_env\"").unwrap();
    assert!(device < env, "amp_env is appended after clip_automation");
    save(dir.path(), &saved).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[sampler].amp_env.unwrap().settings(),
        sampler_env
    );
    let rebuilt = Rack::from_saved(&opened);
    assert_eq!(rebuilt.devices()[sampler].state.amp_env(), sampler_env);

    let mut bad = saved.clone();
    bad.devices[sampler].amp_env = Some(SavedAmpEnv {
        attack: 2.0,
        decay: -1.0,
        sustain: f32::NAN,
        release: 1.5,
    });
    let hand_edited_env = SavedAmpEnv {
        attack: 0.1,
        decay: 0.2,
        sustain: 0.3,
        release: 0.4,
    };
    bad.devices[0].amp_env = Some(hand_edited_env);
    acid_app::persist::sanitize(&mut bad);
    let fixed = bad.devices[sampler].amp_env.unwrap();
    assert_eq!(fixed.attack, 1.0);
    assert_eq!(fixed.decay, 0.0);
    assert_eq!(fixed.release, 1.0);
    assert!(fixed.sustain.is_finite());
    assert_eq!(fixed.sustain, AmpEnvSettings::sampler_launch().sustain);
    assert!(
        bad.devices[0].amp_env.is_none(),
        "acid drops a hand-edited amp_env block"
    );
}

#[test]
fn a_vocoder_sample_decodes_at_the_engine_rate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vowel.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&path, acid_app::wav::encode(&tone, 22_050.0)).unwrap();
    let sample = acid_app::persist::load_vocoder_sample(&path, RATE).unwrap();
    assert!(
        sample.len() > 900 && sample.len() < 1_000,
        "a 20 ms 22.05 kHz file resamples to about 960 frames at 48 kHz, got {}",
        sample.len()
    );
    assert!(sample.iter().any(|value| value.abs() > 0.1));

    let missing = acid_app::persist::load_vocoder_sample(&dir.path().join("nope.wav"), RATE);
    assert!(missing.is_err(), "a missing file is a refusal, not a panic");
    let bad = dir.path().join("bad.wav");
    std::fs::write(&bad, b"not a wav").unwrap();
    assert!(
        acid_app::persist::load_vocoder_sample(&bad, RATE).is_err(),
        "a file in no container this build reads is refused"
    );
}

#[test]
fn a_vocoder_sample_loads_an_mp3() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join("tone.mp3");
    let sample =
        acid_app::persist::load_vocoder_sample(&path, RATE).expect("an mp3 this build reads");
    assert!(!sample.is_empty(), "a tone, not silence");
    assert!(sample.iter().any(|value| value.abs() > 0.1));
}

#[test]
fn a_vocoder_sample_name_survives_save_and_load() {
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let source = data.path().join("vowel.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&tone, 22_050.0)).unwrap();

    let stored = acid_app::persist::store_vocoder_sample(&source, "Vowel", data.path()).unwrap();
    assert_eq!(stored, "Vowel", "the stored name is the one asked for");
    assert_eq!(
        acid_app::persist::store_vocoder_sample(&source, "Vowel", data.path()).unwrap(),
        "Vowel (2)",
        "a taken name lands beside it; nothing is overwritten"
    );
    assert!(
        acid_app::persist::vocoder_sample_path(data.path(), &stored)
            .unwrap()
            .is_file(),
        "the stored sample is a file in the vocoder store"
    );
    assert_eq!(
        acid_app::persist::vocoder_sample_path(data.path(), "../escape"),
        None,
        "a name shaped like a path resolves to nothing"
    );
    assert!(
        acid_app::persist::store_vocoder_sample(&source, "../escape", data.path()).is_err(),
        "and a path-shaped name cannot be stored"
    );

    let rack = Rack::from_saved(&SavedState::default());
    let slot = &rack.device().state.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_sample_name(Some(Arc::from(stored.as_str())));
    let saved = rack_to_saved(&rack);
    assert_eq!(
        saved.devices[0].mix.slots[0].sample.as_deref(),
        Some("Vowel"),
        "the save reads the slot's stored sample name"
    );
    save(dir.path(), &saved).unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(opened.version, SAVE_VERSION);
    assert_eq!(
        opened.devices[0].mix.slots[0].sample.as_deref(),
        Some("Vowel"),
        "the name survives the file"
    );
    let shared = saved_to_shared(&opened);
    assert_eq!(
        shared.slots[0].sample_name().as_deref(),
        Some("Vowel"),
        "the load writes the stored name back onto the slot"
    );
    assert!(
        shared.slots[0].sample().is_none(),
        "the decoded sample waits for the frame that knows the rate"
    );
    let notice = acid_app::persist::restore_vocoder_sample(&shared.slots[0], data.path(), RATE);
    assert_eq!(notice, None, "a stored file resolves without a notice");
    assert!(
        shared.slots[0].sample().is_some(),
        "and the decoded modulator lands on the slot the mixer reads"
    );
}

#[test]
fn a_sample_already_in_the_vocoder_store_is_reused_not_copied() {
    let data = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let source = outside.path().join("phrase.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&tone, 22_050.0)).unwrap();
    let stored = acid_app::persist::store_vocoder_sample(&source, "Phrase", data.path()).unwrap();
    assert_eq!(stored, "Phrase");

    let store = acid_app::persist::vocoder_samples_dir(data.path());
    let stored_path = acid_app::persist::vocoder_sample_path(data.path(), &stored).unwrap();
    let before: Vec<String> = std::fs::read_dir(&store)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(before, vec!["Phrase.wav".to_string()]);

    let chosen =
        acid_app::persist::store_vocoder_sample(&stored_path, "Phrase", data.path()).unwrap();
    assert_eq!(
        chosen, "Phrase",
        "a sample already in the store keeps its name"
    );
    let after: Vec<String> = std::fs::read_dir(&store)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(after, before, "selecting it does not copy it beside itself");
    let detour = store.join("..").join("vocoder").join("Phrase.wav");
    assert_eq!(
        acid_app::persist::store_vocoder_sample(&detour, "Phrase", data.path()).unwrap(),
        "Phrase",
        "the same stored file reached by another path is still reused"
    );
    let mp3 = store.join("Voice.mp3");
    std::fs::write(&mp3, b"not a wav").unwrap();
    assert_eq!(
        acid_app::persist::store_vocoder_sample(&mp3, "Voice", data.path()).unwrap(),
        "Voice",
        "a non-.wav dropped in the store is copied to the .wav name the store resolves"
    );
    assert!(
        acid_app::persist::vocoder_sample_path(data.path(), "Voice")
            .unwrap()
            .is_file(),
        "the copied non-.wav source landed as Voice.wav"
    );
    assert_eq!(
        acid_app::persist::store_vocoder_sample(&source, "Phrase", data.path()).unwrap(),
        "Phrase (2)",
        "a file from outside the store still copies beside a taken name"
    );
}

#[test]
fn a_robot_slot_and_its_sample_name_survive_save_and_load() {
    assert_eq!(SAVE_VERSION, 61, "the save version is pinned at 61");
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let source = data.path().join("phrase.wav");
    let tone: Vec<f32> = (0..441)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&tone, 22_050.0)).unwrap();
    let stored = acid_app::persist::store_vocoder_sample(&source, "Phrase", data.path()).unwrap();
    assert_eq!(stored, "Phrase");

    let rack = Rack::from_saved(&SavedState::default());
    let slot = &rack.device().state.slots[0];
    slot.set_kind(EffectKind::Robot);
    slot.set_sample_name(Some(Arc::from(stored.as_str())));
    let saved = rack_to_saved(&rack);
    assert_eq!(
        saved.devices[0].mix.slots[0].kind, 13,
        "ROBOT is stored as its catalogue index"
    );
    assert_eq!(
        saved.devices[0].mix.slots[0].sample.as_deref(),
        Some("Phrase"),
        "the robot slot shares the vocoder sample-name field"
    );
    save(dir.path(), &saved).unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(opened.version, SAVE_VERSION);
    assert_eq!(
        opened.devices[0].mix.slots[0].kind, 13,
        "the kind index survives the file"
    );
    assert_eq!(
        opened.devices[0].mix.slots[0].sample.as_deref(),
        Some("Phrase"),
        "the sample name survives the file"
    );
    let shared = saved_to_shared(&opened);
    assert_eq!(shared.slots[0].kind(), EffectKind::Robot);
    assert_eq!(
        shared.slots[0].play_routing(),
        Routing::Insert,
        "a restored robot is still insert-only"
    );
    assert_eq!(shared.slots[0].sample_name().as_deref(), Some("Phrase"));
    let notice = acid_app::persist::restore_vocoder_sample(&shared.slots[0], data.path(), RATE);
    assert_eq!(
        notice, None,
        "the robot sample resolves from the shared store"
    );
    assert!(
        shared.slots[0].sample().is_some(),
        "and the decoded modulator lands on the robot slot"
    );
}

#[test]
fn the_mutator_slot_round_trips_nine_knobs_mode_and_switch() {
    let rack = Rack::from_saved(&SavedState::default());
    let slot = &rack.device().state.slots[0];
    slot.set_kind(EffectKind::Mutator);
    let knobs = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];
    for (index, value) in knobs.iter().enumerate() {
        slot.set_knob(index, *value);
    }
    slot.set_switch(0, true);
    slot.set_mode(2);
    slot.set_on(true);
    let saved = rack_to_saved(&rack);
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &saved).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[0].mix.slots[0],
        saved.devices[0].mix.slots[0]
    );
    let restored = &opened.devices[0].mix.slots[0];
    assert_eq!(restored.kind, EffectKind::Mutator.index() as u8);
    assert_eq!(restored.knobs, knobs);
    assert_eq!(restored.mode, 2);
    assert!(restored.switches[0]);
    assert!(restored.on);
    let shared = saved_to_shared(&opened);
    assert_eq!(shared.slots[0].kind(), EffectKind::Mutator);
    assert_eq!(shared.slots[0].mode(), 2);
    assert!(shared.slots[0].switch(0));
}

#[test]
fn sanitize_clamps_mutator_mode_and_nan_knobs() {
    let mut state = SavedState::default();
    state.devices[0].mix.slots[0].kind = EffectKind::Mutator.index() as u8;
    state.devices[0].mix.slots[0].mode = 200;
    state.devices[0].mix.slots[0].knobs[7] = f32::NAN;
    state.devices[0].mix.slots[1].kind = EffectKind::Reverb.index() as u8;
    state.devices[0].mix.slots[1].mode = 1;
    sanitize(&mut state);
    assert_eq!(
        state.devices[0].mix.slots[0].mode, 2,
        "a wild mutator destination clamps to VCA"
    );
    assert_eq!(
        state.devices[0].mix.slots[0].knobs[7],
        EffectKind::Mutator.launch()[7],
        "a NaN LFO depth falls back to its launch value"
    );
    assert_eq!(
        state.devices[0].mix.slots[1].mode, 0,
        "a non-mutator slot's mode repairs to 0"
    );
}

#[test]
fn a_missing_vocoder_sample_loads_silent_with_a_notice() {
    let data = tempfile::tempdir().unwrap();
    let mut state = SavedState::default();
    state.devices[0].mix.slots[0].kind = EffectKind::Vocoder.index() as u8;
    state.devices[0].mix.slots[0].sample = Some("Gone".to_string());
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();

    let opened = load_or_default(dir.path());
    assert_eq!(
        opened.devices[0].mix.slots[0].sample.as_deref(),
        Some("Gone"),
        "the file's name is read back for the resolver to try"
    );
    let shared = saved_to_shared(&opened);
    assert_eq!(shared.slots[0].sample_name().as_deref(), Some("Gone"));
    let notice = acid_app::persist::restore_vocoder_sample(&shared.slots[0], data.path(), RATE)
        .expect("a missing file is said, not silently dropped");
    assert!(
        notice.contains("Gone"),
        "the notice names the sample it could not find: {notice}"
    );
    assert!(
        shared.slots[0].sample().is_none(),
        "the modulator is silent rather than a failed load"
    );
    assert!(
        shared.slots[0].sample_name().is_none(),
        "the dead name is forgotten so the next save writes what is heard"
    );
}

#[test]
fn a_save_keeps_referenced_vocoder_samples_and_removes_orphans() {
    let dir = tempfile::tempdir().unwrap();
    let source_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("source.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 0.02, RATE), RATE),
    )
    .unwrap();

    let device_sample =
        acid_app::persist::store_vocoder_sample(&source, "Vowel", dir.path()).unwrap();
    let global_sample =
        acid_app::persist::store_vocoder_sample(&source, "Robot", dir.path()).unwrap();
    assert_eq!(device_sample, "Vowel");
    assert_eq!(global_sample, "Robot");

    let rack = Rack::from_saved(&SavedState::default());
    let slot = &rack.device().state.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_sample_name(Some(Arc::from(device_sample.as_str())));
    let global = rack.global_arc();
    global.slots[0].set_kind(EffectKind::Vocoder);
    global.slots[0].set_sample_name(Some(Arc::from(global_sample.as_str())));
    let saved = rack_to_saved(&rack);
    assert_eq!(
        saved.devices[0].mix.slots[0].sample.as_deref(),
        Some("Vowel")
    );
    assert_eq!(saved.global.slots[0].sample.as_deref(), Some("Robot"));

    let store = acid_app::persist::vocoder_samples_dir(dir.path());
    let orphan = store.join("Orphan.wav");
    std::fs::write(&orphan, b"orphan bytes").unwrap();
    save(dir.path(), &saved).unwrap();

    assert!(
        store.join("Vowel.wav").is_file(),
        "the device slot's sample is kept"
    );
    assert!(
        store.join("Robot.wav").is_file(),
        "the rack global slot's sample is kept"
    );
    assert!(!orphan.exists(), "the unreferenced sample goes");
    assert!(dir.path().join("state.json").is_file(), "the state landed");
    let loaded = load(dir.path()).unwrap().unwrap();
    assert_eq!(
        loaded.devices[0].mix.slots[0].sample.as_deref(),
        Some("Vowel")
    );
    assert_eq!(loaded.global.slots[0].sample.as_deref(), Some("Robot"));
}

#[test]
fn a_save_leaves_unrelated_files_outside_and_inside_the_vocoder_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = acid_app::persist::vocoder_samples_dir(dir.path());
    std::fs::create_dir_all(&store).unwrap();
    let orphan = store.join("Orphan.wav");
    std::fs::write(&orphan, b"orphan bytes").unwrap();
    let notes = store.join("notes.txt");
    std::fs::write(&notes, b"note bytes").unwrap();
    let mp3 = store.join("Voice.mp3");
    std::fs::write(&mp3, b"mp3 bytes").unwrap();
    let padded = store.join(" Padded.wav");
    std::fs::write(&padded, b"padded bytes").unwrap();
    #[cfg(unix)]
    let (link, link_target) = {
        let target = dir.path().join("link-target.wav");
        std::fs::write(&target, b"target bytes").unwrap();
        let link = store.join("Linked.wav");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        (link, target)
    };
    let folder = store.join("Folder.wav");
    std::fs::create_dir_all(&folder).unwrap();
    let nested = folder.join("Keep.wav");
    std::fs::write(&nested, b"nested bytes").unwrap();
    let outside = dir.path().join("outside.wav");
    std::fs::write(&outside, b"outside bytes").unwrap();
    let kits = dir.path().join("kits");
    std::fs::create_dir_all(&kits).unwrap();
    let kit_file = kits.join("Orphan.wav");
    std::fs::write(&kit_file, b"kit bytes").unwrap();

    save(dir.path(), &SavedState::default()).unwrap();

    assert!(!orphan.exists(), "only the canonical orphan is removed");
    assert_eq!(std::fs::read(&notes).unwrap(), b"note bytes");
    assert_eq!(std::fs::read(&mp3).unwrap(), b"mp3 bytes");
    assert_eq!(std::fs::read(&nested).unwrap(), b"nested bytes");
    assert!(folder.is_dir(), "the directory named Folder.wav is kept");
    assert_eq!(std::fs::read(&outside).unwrap(), b"outside bytes");
    assert_eq!(std::fs::read(&kit_file).unwrap(), b"kit bytes");
    assert_eq!(
        std::fs::read(&padded).unwrap(),
        b"padded bytes",
        "a non-canonical .wav name is untouched"
    );
    #[cfg(unix)]
    {
        assert!(
            std::fs::symlink_metadata(&link).is_ok(),
            "a symlink entry in the store is untouched"
        );
        assert_eq!(
            std::fs::read(&link_target).unwrap(),
            b"target bytes",
            "the symlink target is untouched"
        );
    }
}

#[test]
fn a_save_with_a_missing_or_empty_vocoder_store_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let store = acid_app::persist::vocoder_samples_dir(dir.path());
    assert!(!store.exists(), "a first save has no vocoder store yet");
    save(dir.path(), &SavedState::default()).unwrap();
    assert!(
        !store.exists(),
        "a missing store is a no-op and is not created"
    );

    std::fs::create_dir_all(&store).unwrap();
    save(dir.path(), &SavedState::default()).unwrap();
    let entries: Vec<_> = std::fs::read_dir(&store).unwrap().collect();
    assert!(entries.is_empty(), "an empty store stays empty");
}

#[cfg(unix)]
#[test]
fn a_save_does_not_follow_a_symlinked_vocoder_store() {
    let dir = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let outside = target.path().join("Orphan.wav");
    std::fs::write(&outside, b"outside bytes").unwrap();
    let store = acid_app::persist::vocoder_samples_dir(dir.path());
    std::os::unix::fs::symlink(target.path(), &store).unwrap();

    save(dir.path(), &SavedState::default()).unwrap();

    assert!(
        outside.is_file(),
        "a symlinked store directory is not followed and swept"
    );
    assert_eq!(std::fs::read(&outside).unwrap(), b"outside bytes");
}

#[test]
fn a_failed_state_save_does_not_sweep_the_vocoder_store() {
    let dir = tempfile::tempdir().unwrap();
    let source_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("source.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 0.02, RATE), RATE),
    )
    .unwrap();
    let stored = acid_app::persist::store_vocoder_sample(&source, "Live", dir.path()).unwrap();
    assert_eq!(stored, "Live");
    let store = acid_app::persist::vocoder_samples_dir(dir.path());
    let orphan = store.join("Orphan.wav");
    std::fs::write(&orphan, b"orphan bytes").unwrap();
    let live = store.join("Live.wav");
    let live_bytes = std::fs::read(&live).unwrap();

    let rack = Rack::from_saved(&SavedState::default());
    let slot = &rack.device().state.slots[0];
    slot.set_kind(EffectKind::Vocoder);
    slot.set_sample_name(Some(Arc::from(stored.as_str())));
    let saved = rack_to_saved(&rack);
    assert_eq!(
        saved.devices[0].mix.slots[0].sample.as_deref(),
        Some("Live")
    );

    // `write_through` writes `<path>.tmp` before renaming; a directory there makes the state write fail.
    std::fs::create_dir(dir.path().join("state.tmp")).unwrap();
    let error = save(dir.path(), &saved).unwrap_err();
    assert!(
        format!("{error:#}").contains("state"),
        "the error names the failed write: {error:#}"
    );
    assert!(
        !dir.path().join("state.json").exists(),
        "the state file was not written"
    );
    assert!(
        orphan.is_file(),
        "a failed save never sweeps the vocoder store"
    );
    assert_eq!(
        std::fs::read(&live).unwrap(),
        live_bytes,
        "the referenced sample is untouched"
    );
}

#[test]
fn an_unreadable_vocoder_store_is_reported_and_touches_no_files() {
    let dir = tempfile::tempdir().unwrap();
    let blocking = dir.path().join("vocoder");
    std::fs::write(&blocking, b"not a directory").unwrap();

    let error = save(dir.path(), &SavedState::default()).unwrap_err();
    let message = format!("{error:#}");
    assert!(
        message.contains(&blocking.display().to_string()),
        "the error names the store path: {message}"
    );
    assert!(
        dir.path().join("state.json").is_file(),
        "the state write was already committed before the sweep failed"
    );
    assert_eq!(
        std::fs::read(&blocking).unwrap(),
        b"not a directory",
        "the path blocking the store is untouched"
    );
}

/// A mono tone at `rate`, so a sound import has something with a definite peak to normalise.
fn sound_tone(hz: f32, seconds: f32, rate: f32) -> Vec<f32> {
    let count = (seconds * rate) as usize;
    (0..count)
        .map(|at| (hz * at as f32 / rate * std::f32::consts::TAU).sin() * 0.4)
        .collect()
}

#[test]
fn import_sound_decodes_raw_and_stores_the_whole_file() {
    use acid_app::persist::{import_sound, sound_path, sounds_dir};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("long.wav");
    // 12 s is past the sampler's 10 s cap, so the import proves it uses the uncapped decode.
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 12.0, RATE), RATE),
    )
    .unwrap();

    let (name, samples) = import_sound(&source, "long-sine", RATE, data.path()).unwrap();
    assert_eq!(name, "long-sine");
    assert_eq!(
        samples.len(),
        12 * 48_000,
        "the whole 12 s recording is kept"
    );
    let peak = samples
        .iter()
        .fold(0.0f32, |loud, sample| loud.max(sample.abs()));
    assert!(
        (peak - 0.4).abs() < 1e-3,
        "the import stores the file raw at its own amplitude, got {peak}"
    );

    let path = sound_path(data.path(), "long-sine").expect("a stored sound has a path");
    assert_eq!(
        path,
        sounds_dir(data.path())
            .join("long-sine")
            .join("long-sine.wav"),
        "a stored sound lives in its own folder"
    );
    assert!(path.is_file(), "the stored WAV was written atomically");
    let stored = acid_app::wav::decode_full(&std::fs::read(&path).unwrap(), RATE).unwrap();
    assert_eq!(
        stored.len(),
        samples.len(),
        "the stored WAV is the whole file"
    );
    let error = stored
        .iter()
        .zip(samples.iter())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0f32, f32::max);
    assert!(error < 1e-3, "16-bit storage lost {error} of a sample");
    let first_bytes = std::fs::read(&path).unwrap();

    let (second, _) = import_sound(&source, "long-sine", RATE, data.path()).unwrap();
    assert_eq!(
        second, "long-sine",
        "identical audio reuses the stored name"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        first_bytes,
        "the first file is left intact"
    );
}

/// A quiet, high-crest recording: a low-amplitude tone with a few tall spikes, so `MAX` has a body to lift above `STD`.
fn quiet_crest_tone(seconds: f32, rate: f32) -> Vec<f32> {
    let count = (seconds * rate) as usize;
    let mut samples: Vec<f32> = (0..count)
        .map(|at| 0.02 * (std::f32::consts::TAU * 220.0 * at as f32 / rate).sin())
        .collect();
    let stride = count / 8;
    assert!(stride > 0, "a spiky tone is long enough to carry spikes");
    for k in 1..=8 {
        samples[k * stride - 1] = 0.5;
    }
    samples
}

#[test]
fn import_sound_reuses_identical_audio_and_migrates_legacy_flat_files() {
    use acid_app::persist::{
        SoundError, import_sound, load_sound, sound_folder, sound_path, sounds_dir,
    };

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("Tone.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 1.0, RATE), RATE),
    )
    .unwrap();

    let (first, _) = import_sound(&source, "Tone", RATE, data.path()).unwrap();
    assert_eq!(first, "Tone");
    let stored = sound_path(data.path(), "Tone").expect("a stored path");
    assert_eq!(
        stored,
        sound_folder(data.path(), "Tone")
            .expect("a sound folder")
            .join("Tone.wav")
    );
    let bytes = std::fs::read(&stored).unwrap();

    // The same external bytes again reuse the one name and folder.
    let (again, _) = import_sound(&source, "Tone", RATE, data.path()).unwrap();
    assert_eq!(again, "Tone", "identical audio reuses the stored name");
    assert_eq!(std::fs::read(&stored).unwrap(), bytes);
    assert_eq!(
        sounds_folder_count(data.path()),
        1,
        "only one sound folder exists"
    );

    // A source already inside the store folder is reused without copying.
    let (inside, _) = import_sound(&stored, "Tone", RATE, data.path()).unwrap();
    assert_eq!(inside, "Tone", "a stored file is reused by its own name");
    assert_eq!(sounds_folder_count(data.path()), 1);

    // Different audio with the same stem takes the next free name, folder and file both.
    let other_dir = source_dir.path().join("other");
    std::fs::create_dir_all(&other_dir).unwrap();
    let other = other_dir.join("Tone.wav");
    std::fs::write(
        &other,
        acid_app::wav::encode(&sound_tone(440.0, 1.0, RATE), RATE),
    )
    .unwrap();
    let (second, _) = import_sound(&other, "Tone", RATE, data.path()).unwrap();
    assert_eq!(second, "Tone-2");
    assert_eq!(
        sound_path(data.path(), "Tone-2").unwrap(),
        sounds_dir(data.path()).join("Tone-2").join("Tone-2.wav")
    );
    assert!(sound_path(data.path(), "Tone-2").unwrap().is_file());

    // A bad name stays refused without touching the store.
    assert!(matches!(
        import_sound(&other, "../escape", RATE, data.path()),
        Err(SoundError::Name)
    ));

    // A legacy flat `<sounds>/<name>.wav` migrates into its folder on load, leaving no duplicate.
    let legacy = sounds_dir(data.path()).join("legacy.wav");
    let legacy_audio = acid_app::wav::encode(&sound_tone(330.0, 0.5, RATE), RATE);
    std::fs::write(&legacy, &legacy_audio).unwrap();
    let loaded = load_sound("legacy", RATE, data.path()).expect("a legacy flat sound loads");
    assert_eq!(loaded.len(), (0.5 * RATE) as usize);
    assert!(!legacy.exists(), "the flat legacy file moved away");
    let migrated = sound_path(data.path(), "legacy").unwrap();
    assert!(migrated.is_file(), "the file lives in its own folder");
    assert_eq!(std::fs::read(&migrated).unwrap(), legacy_audio);

    // Importing a legacy flat file also migrates it rather than copying.
    let flat = sounds_dir(data.path()).join("flat.wav");
    std::fs::write(&flat, &legacy_audio).unwrap();
    let (flat_name, _) = import_sound(&flat, "flat", RATE, data.path()).unwrap();
    assert_eq!(flat_name, "flat");
    assert!(!flat.exists(), "the flat import source migrated");
    assert!(sound_path(data.path(), "flat").unwrap().is_file());
}

#[test]
fn plain_import_names_stay_within_the_name_limit_when_numbered() {
    use acid_app::persist::{import_sound, sound_path};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let long = "a".repeat(48);
    let first = source_dir.path().join("first.wav");
    let other = source_dir.path().join("other.wav");
    std::fs::write(
        &first,
        acid_app::wav::encode(&sound_tone(220.0, 0.5, RATE), RATE),
    )
    .unwrap();
    std::fs::write(
        &other,
        acid_app::wav::encode(&sound_tone(440.0, 0.5, RATE), RATE),
    )
    .unwrap();

    let (landed, _) = import_sound(&first, &long, RATE, data.path()).unwrap();
    assert_eq!(landed, long, "the first import keeps the wanted name");
    let (second, _) = import_sound(&other, &long, RATE, data.path()).unwrap();
    assert_eq!(
        second,
        format!("{}-2", "a".repeat(46)),
        "the suffix's room comes off the stem so the name stays valid"
    );
    assert_eq!(second.chars().count(), 48);
    assert!(sound_path(data.path(), &second).unwrap().is_file());
}

#[test]
fn import_sound_migrates_a_legacy_flat_duplicate_before_reusing_it() {
    use acid_app::persist::{import_sound, sound_path, sounds_dir};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let audio = acid_app::wav::encode(&sound_tone(330.0, 0.5, RATE), RATE);
    let legacy = sounds_dir(data.path()).join("Tone.wav");
    std::fs::create_dir_all(sounds_dir(data.path())).unwrap();
    std::fs::write(&legacy, &audio).unwrap();

    let source = source_dir.path().join("Tone.wav");
    std::fs::write(&source, &audio).unwrap();
    let (name, _) = import_sound(&source, "Tone", RATE, data.path()).unwrap();

    assert_eq!(
        name, "Tone",
        "identical audio reuses the migrated legacy name"
    );
    assert!(
        !legacy.exists(),
        "the legacy flat file moved into its folder"
    );
    let stored = sound_path(data.path(), "Tone").unwrap();
    assert!(stored.is_file(), "the sound lives in its own folder");
    assert_eq!(std::fs::read(&stored).unwrap(), audio);
    assert_eq!(
        sounds_folder_count(data.path()),
        1,
        "no flat duplicate or second folder"
    );
}

/// How many entries sit directly in `<data>/sounds`: one per stored sound folder.
fn sounds_folder_count(data_dir: &std::path::Path) -> usize {
    std::fs::read_dir(acid_app::persist::sounds_dir(data_dir))
        .map(|entries| entries.filter_map(|entry| entry.ok()).count())
        .unwrap_or(0)
}

#[test]
fn normalise_sound_rewrites_the_stored_file_in_place() {
    use acid_app::normalise::{self, Normalise};
    use acid_app::persist::{import_sound, normalise_sound, sound_path};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("quiet.wav");
    let audio = quiet_crest_tone(12.0, RATE);
    std::fs::write(&source, acid_app::wav::encode(&audio, RATE)).unwrap();

    let (name, raw) = import_sound(&source, "quiet", RATE, data.path()).unwrap();
    assert_eq!(name, "quiet");
    assert_eq!(raw.len(), 12 * 48_000, "the whole file is kept");
    let raw_peak = raw
        .iter()
        .fold(0.0_f32, |loud, value| loud.max(value.abs()));
    assert!(
        (raw_peak - 0.5).abs() < 1e-3,
        "the import is raw, got {raw_peak}"
    );
    let path = sound_path(data.path(), "quiet").expect("a stored path");
    let folders_before = sounds_folder_count(data.path());

    let rms = |samples: &[f32]| -> f32 {
        (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
    };
    let peak = |samples: &[f32]| -> f32 {
        samples
            .iter()
            .fold(0.0_f32, |loud, value| loud.max(value.abs()))
    };

    let standard = normalise_sound("quiet", RATE, data.path(), Normalise::Standard)
        .expect("Standard normalises");
    assert_eq!(standard.len(), 12 * 48_000);
    assert_eq!(sound_path(data.path(), "quiet").unwrap(), path);
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1,
        "the sound folder still holds one WAV"
    );
    assert_eq!(sounds_folder_count(data.path()), folders_before);
    let standard_peak = peak(&standard);
    assert!(
        standard_peak <= normalise::CEILING + 1e-4
            && (standard_peak - normalise::CEILING).abs() < 0.002,
        "Standard peaks at the ceiling, got {standard_peak}"
    );
    let standard_rms = rms(&standard);
    let stored_standard = acid_app::wav::decode_full(&std::fs::read(&path).unwrap(), RATE).unwrap();
    assert!(
        (rms(&stored_standard) - standard_rms).abs() < 1e-3,
        "the stored WAV matches the returned samples"
    );

    let maximum =
        normalise_sound("quiet", RATE, data.path(), Normalise::Max).expect("Max normalises");
    assert_eq!(maximum.len(), 12 * 48_000);
    let max_rms = rms(&maximum);
    assert!(
        max_rms > standard_rms + 0.05,
        "MAX lifts the whole file: STD {standard_rms}, MAX {max_rms}"
    );
    assert!(peak(&maximum) <= normalise::CEILING + 1e-4);
    let stored_max = acid_app::wav::decode_full(&std::fs::read(&path).unwrap(), RATE).unwrap();
    assert_eq!(stored_max.len(), maximum.len());
    let error = stored_max
        .iter()
        .zip(maximum.iter())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        error < 1e-3,
        "the stored WAV matches the returned samples, lost {error}"
    );
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1,
        "still one WAV after Max"
    );
}

#[test]
fn load_sound_reads_the_store_and_refuses_bad_names() {
    use acid_app::persist::{SoundError, import_sound, load_sound, sound_path};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("tone.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(330.0, 1.0, RATE), RATE),
    )
    .unwrap();
    import_sound(&source, "Tone", RATE, data.path()).unwrap();

    let loaded = load_sound("Tone", RATE, data.path()).expect("the stored sound loads");
    assert_eq!(loaded.len(), 48_000);
    assert!(matches!(
        load_sound("../x", RATE, data.path()),
        Err(SoundError::Name)
    ));
    assert!(matches!(
        load_sound("missing", RATE, data.path()),
        Err(SoundError::Read(_))
    ));
    for bad in ["../x", "a/b", "", ".hidden", "a\\b"] {
        assert_eq!(
            sound_path(data.path(), bad),
            None,
            "{bad:?} is not a usable sound name"
        );
    }
    assert!(sound_path(data.path(), "Tone").is_some());
}

#[test]
fn import_sound_rejects_empty_or_undecodable_audio() {
    use acid_app::persist::{SOUNDS_DIR, SoundError, import_sound, sounds_dir};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();

    let empty = source_dir.path().join("empty.wav");
    std::fs::write(&empty, acid_app::wav::encode(&[], RATE)).unwrap();
    assert!(matches!(
        import_sound(&empty, "empty", RATE, data.path()),
        Err(SoundError::Empty)
    ));

    let silent = source_dir.path().join("silent.wav");
    std::fs::write(&silent, acid_app::wav::encode(&[0.0; 480], RATE)).unwrap();
    assert!(matches!(
        import_sound(&silent, "silent", RATE, data.path()),
        Err(SoundError::Empty)
    ));

    let garbage = source_dir.path().join("garbage.wav");
    std::fs::write(&garbage, b"not audio at all, just bytes").unwrap();
    assert!(matches!(
        import_sound(&garbage, "garbage", RATE, data.path()),
        Err(SoundError::Decode(_))
    ));

    let good = source_dir.path().join("good.wav");
    std::fs::write(
        &good,
        acid_app::wav::encode(&sound_tone(220.0, 0.1, RATE), RATE),
    )
    .unwrap();
    assert!(matches!(
        import_sound(&good, "../escape", RATE, data.path()),
        Err(SoundError::Name)
    ));

    let written = std::fs::read_dir(sounds_dir(data.path()))
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(
        written, 0,
        "a refused import writes nothing into {SOUNDS_DIR}"
    );
}

#[test]
fn the_replayer_half_round_trips_and_keeps_long_notes() {
    use acid_core::lfo::Setting;
    use acid_core::pattern::Note;

    let rack = Rack::from_saved(&SavedState::default());
    let mut rack = rack;
    let index = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_replayer_sound(Some("tone.wav".to_string()));
    state.set_replayer_start(1.25);
    state.set_replayer_repitch(false);
    state.set_replayer_restart(false);
    state.set_lfo(
        0,
        Setting {
            rate: 0.6,
            shape: Shape::Square,
            dest: Dest::Amp,
            depth: 0.8,
            retrigger: 7,
            on: true,
        },
    );
    state.set_lfo(
        1,
        Setting {
            rate: 0.3,
            shape: Shape::Triangle,
            dest: Dest::Cutoff,
            depth: 0.4,
            retrigger: 0,
            on: true,
        },
    );
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 3, 100, false, 1, 300))
        .expect("room for the long note");
    state.set_pattern(Arc::new(pattern));

    let saved = acid_app::persist::saved_device_from(&rack.devices()[index]);
    assert_eq!(saved.kind, "RE-PLAYER");
    assert_eq!(saved.replayer.sample.as_deref(), Some("tone.wav"));
    assert_eq!(saved.replayer.start, 1.25);
    assert!(!saved.replayer.repitch);
    assert!(!saved.replayer.restart);
    assert_eq!(saved.replayer.lfos[0].shape, Shape::Square.index() as u8);
    assert_eq!(saved.replayer.lfos[0].dest, Dest::Amp.index() as u8);
    assert_eq!(saved.replayer.lfos[1].shape, Shape::Triangle.index() as u8);
    assert_eq!(saved.replayer.lfos[1].retrigger, 0);
    assert_eq!(
        saved
            .bank
            .current_pattern()
            .notes()
            .next()
            .map(|n| n.length),
        Some(300),
        "a >255-cell note survives the save half"
    );

    let round_tripped: SavedDevice =
        serde_json::from_value(serde_json::to_value(&saved).expect("a device serialises"))
            .expect("the device reads back");
    assert_eq!(round_tripped, saved);

    let rebuilt = saved_device_to_shared(&round_tripped, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt.replayer_start(), 1.25);
    assert!(!rebuilt.replayer_repitch());
    assert!(!rebuilt.replayer_restart());
    assert_eq!(rebuilt.want_replayer_sound().as_deref(), Some("tone.wav"));
    assert_eq!(rebuilt.lfo(0).shape, Shape::Square);
    assert_eq!(rebuilt.lfo(0).dest, Dest::Amp);
    assert_eq!(rebuilt.lfo(1).shape, Shape::Triangle);
    assert_eq!(
        rebuilt.pattern().notes().next().map(|n| n.length),
        Some(300),
        "the widened note length survives the load half"
    );
    assert_eq!(SAVE_VERSION, 61);

    let text = serde_json::to_string(&saved).unwrap();
    assert!(
        text.find("\"texzy\"").unwrap() < text.find("\"replayer\"").unwrap(),
        "the replayer half is appended after texzy"
    );
}

#[test]
fn load_sound_round_trips_a_saved_replayer_name() {
    use acid_app::persist::{fill_replayer_samples, import_sound};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("tone.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 1.0, RATE), RATE),
    )
    .unwrap();
    let (name, _) = import_sound(&source, "Tone", RATE, data.path()).unwrap();

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_replayer_sound(Some(name.clone()));
    let notices = fill_replayer_samples(&rack, RATE, data.path());
    assert!(
        notices.is_empty(),
        "a stored sound loads cleanly: {notices:?}"
    );
    assert_eq!(state.want_replayer_sound(), None, "the wait is cleared");
    let sound = state.replayer_sound().expect("the sample is published");
    assert_eq!(sound.name, name);
    assert_eq!(sound.sample.len(), 48_000);
    assert!((sound.duration_seconds - 1.0).abs() < 1e-3);
    assert_eq!(
        acid_app::persist::saved_device_from(&rack.devices()[index])
            .replayer
            .sample
            .as_deref(),
        Some("Tone")
    );

    // A missing file publishes the name with an empty sample, keeps the name and returns one notice — no panic.
    state.set_want_replayer_sound(Some("gone".to_string()));
    let notices = fill_replayer_samples(&rack, RATE, data.path());
    assert_eq!(notices.len(), 1, "one missing sound gives one notice");
    assert!(
        notices[0].contains("gone"),
        "the notice names the sound: {}",
        notices[0]
    );
    let sound = state
        .replayer_sound()
        .expect("a missing sound is still named");
    assert_eq!(sound.name, "gone");
    assert!(sound.sample.is_empty());
    assert_eq!(sound.duration_seconds, 0.0);
    assert_eq!(
        state.want_replayer_sound(),
        None,
        "a bad file is not re-read every frame"
    );
    assert_eq!(
        acid_app::persist::saved_device_from(&rack.devices()[index])
            .replayer
            .sample
            .as_deref(),
        Some("gone"),
        "a missing file keeps its saved name"
    );
    assert!(
        fill_replayer_samples(&rack, RATE, data.path()).is_empty(),
        "nothing is waiting on the next frame"
    );
}

#[test]
fn republish_replayer_samples_reloads_at_a_new_rate() {
    use acid_app::persist::{fill_replayer_samples, import_sound, republish_replayer_samples};

    let source_dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("tone.wav");
    std::fs::write(
        &source,
        acid_app::wav::encode(&sound_tone(220.0, 1.0, RATE), RATE),
    )
    .unwrap();
    let (name, _) = import_sound(&source, "Tone", RATE, data.path()).unwrap();

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_replayer_sound(Some(name));
    fill_replayer_samples(&rack, RATE, data.path());
    state.set_replayer_start(0.5);
    let before = state.replayer_sound().expect("loaded at 48 kHz");
    let length_before = before.sample.len();
    let duration_before = before.duration_seconds;

    let notices = republish_replayer_samples(&rack, 96_000.0, data.path());
    assert!(
        notices.is_empty(),
        "the stored sound re-decodes: {notices:?}"
    );
    let after = state.replayer_sound().expect("republished at 96 kHz");
    assert_eq!(
        after.sample.len(),
        length_before * 2,
        "96 kHz holds twice the samples for the same recording"
    );
    assert!(
        (after.duration_seconds - duration_before).abs() < 1e-3,
        "the duration is re-derived as len / rate and stays the recording's own length"
    );
    assert!((after.duration_seconds - after.sample.len() as f32 / 96_000.0).abs() < 1e-4);
    assert_eq!(state.replayer_start(), 0.5, "START stays in seconds");

    // A START past the recording clamps to the duration the reload derived.
    state.set_replayer_start(1.5);
    republish_replayer_samples(&rack, 24_000.0, data.path());
    assert!(
        (state.replayer_start() - 1.0).abs() < 1e-3,
        "START clamps to the new duration"
    );

    // A missing file keeps the saved name, publishes an empty sample and returns one notice.
    let second = rack.add(DeviceKind::RePlayer).expect("room for another");
    let missing = Arc::clone(&rack.devices()[second].state);
    missing.set_want_replayer_sound(Some("gone".to_string()));
    fill_replayer_samples(&rack, RATE, data.path());
    let notices = republish_replayer_samples(&rack, 96_000.0, data.path());
    assert_eq!(
        notices.len(),
        1,
        "only the missing sound complains: {notices:?}"
    );
    let sound = missing.replayer_sound().expect("the name is kept");
    assert_eq!(sound.name, "gone");
    assert!(sound.sample.is_empty());
    assert_eq!(
        acid_app::persist::saved_device_from(&rack.devices()[second])
            .replayer
            .sample
            .as_deref(),
        Some("gone")
    );
}

/// The CHOPPER half round-trips at version 49: the break's name, both bar markers, `SPEED`, `REPEAT RANDOM`, `AMOUNT`,
/// both LFOs, `BARS` and `STRETCH` survive a save and a load, and the half is appended after the RE-PLAYER half so a
/// version-46 build reads its prefix unchanged.
#[test]
fn the_chopper_round_trips_stretch() {
    use acid_core::lfo::Setting;

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    let state = Arc::clone(&rack.devices()[index].state);
    state.set_want_chopper_break(Some("break.wav".to_string()));
    state.set_chopper_break("break.wav".to_string(), Arc::from(Vec::new()), 0.4, 1.3);
    state.set_chopper_speed(2);
    state.set_repeat_random(true);
    state.set_repeat_random_bars(8);
    state.set_chopper_amount(0.6);
    state.set_chopper_stretch(true);
    state.set_lfo(
        0,
        Setting {
            rate: 0.6,
            shape: Shape::Square,
            dest: Dest::Amp,
            depth: 0.8,
            retrigger: 7,
            on: true,
        },
    );
    state.set_lfo(
        1,
        Setting {
            rate: 0.3,
            shape: Shape::Triangle,
            dest: Dest::Cutoff,
            depth: 0.4,
            retrigger: 4,
            on: true,
        },
    );

    let saved = acid_app::persist::saved_device_from(&rack.devices()[index]);
    assert_eq!(saved.kind, "CHOPPER");
    assert_eq!(
        saved.repeat_random,
        SavedRepeatRandom::default(),
        "the chopper keeps REPEAT RANDOM and BARS in its own half"
    );
    assert_eq!(saved.chopper.break_name.as_deref(), Some("break.wav"));
    assert_eq!(saved.chopper.bar_start, 0.4);
    assert_eq!(saved.chopper.bar_end, 1.3);
    assert_eq!(saved.chopper.speed, 2);
    assert!(saved.chopper.repeat_random);
    assert_eq!(saved.chopper.bars, 8);
    assert!(
        saved.chopper.stretch,
        "STRETCH is saved on the chopper half"
    );
    assert_eq!(saved.chopper.amount, 0.6);
    assert_eq!(saved.chopper.lfos[0].shape, Shape::Square.index() as u8);
    assert_eq!(saved.chopper.lfos[0].dest, Dest::Amp.index() as u8);
    assert_eq!(saved.chopper.lfos[0].depth, 0.8);
    assert_eq!(saved.chopper.lfos[1].shape, Shape::Triangle.index() as u8);
    assert_eq!(saved.chopper.lfos[1].dest, Dest::Cutoff.index() as u8);
    assert_eq!(saved.chopper.lfos[1].retrigger, 4);

    let round_tripped: SavedDevice =
        serde_json::from_value(serde_json::to_value(&saved).expect("a device serialises"))
            .expect("the device reads back");
    assert_eq!(round_tripped, saved);

    let rebuilt = saved_device_to_shared(&round_tripped, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt.want_chopper_break().as_deref(), Some("break.wav"));
    let brk = rebuilt.chopper_break();
    assert_eq!(brk.name, "break.wav");
    assert_eq!(brk.bar_start, 0.4);
    assert_eq!(brk.bar_end, 1.3);
    assert_eq!(rebuilt.chopper_speed(), 2);
    assert!(rebuilt.repeat_random());
    assert_eq!(rebuilt.repeat_random_bars(), 8);
    assert_eq!(rebuilt.chopper_amount(), 0.6);
    assert!(rebuilt.chopper_stretch(), "STRETCH reloads on the chopper");
    assert_eq!(rebuilt.lfo(0).shape, Shape::Square);
    assert_eq!(rebuilt.lfo(0).dest, Dest::Amp);
    assert_eq!(rebuilt.lfo(0).depth, 0.8);
    assert_eq!(rebuilt.lfo(1).shape, Shape::Triangle);
    assert_eq!(rebuilt.lfo(1).dest, Dest::Cutoff);
    assert_eq!(rebuilt.lfo(1).retrigger, 4);

    let text = serde_json::to_string(&saved).unwrap();
    assert!(
        text.find("\"replayer\"").unwrap() < text.find("\"chopper\"").unwrap(),
        "the chopper half is appended after the replayer half"
    );
    let chopper_text = serde_json::to_string(&saved.chopper).unwrap();
    assert!(
        chopper_text.find("\"bars\"").unwrap() < chopper_text.find("\"stretch\"").unwrap(),
        "STRETCH is appended after BARS in the chopper half"
    );
}

/// The sample-player `STRETCH` flag round-trips at version 50 for `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`, is written on
/// `SavedSampler` and `SavedRePlayer` after `lfos`, and only those kinds write or read it.
#[test]
fn the_sampler_and_replayer_round_trip_stretch() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("room for POLYSAMPLER");
    let replayer = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    let chopper = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    rack.devices()[sampler].state.set_stretch(true);
    rack.devices()[poly].state.set_stretch(true);
    rack.devices()[replayer].state.set_stretch(true);
    // The CHOPPER shares the backing atomic but keeps its own saved half.
    rack.devices()[chopper].state.set_chopper_stretch(true);

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.version, SAVE_VERSION);
    assert!(
        saved.devices[sampler].sampler.stretch,
        "SAMPLER writes stretch"
    );
    assert!(
        saved.devices[poly].sampler.stretch,
        "POLYSAMPLER writes stretch"
    );
    assert!(
        saved.devices[replayer].replayer.stretch,
        "RE-PLAYER writes stretch"
    );
    assert!(
        !saved.devices[chopper].sampler.stretch,
        "a CHOPPER's stretch stays in its own half"
    );
    assert!(
        !saved.devices[chopper].replayer.stretch,
        "a CHOPPER writes no replayer stretch"
    );
    assert!(saved.devices[chopper].chopper.stretch);
    assert!(
        !saved.devices[0].sampler.stretch,
        "the ACID mirror writes no stretch"
    );
    assert!(
        !saved.devices[0].replayer.stretch,
        "the ACID mirror writes no replayer stretch"
    );

    let sampler_text = serde_json::to_string(&saved.devices[sampler].sampler).unwrap();
    assert!(
        sampler_text.find("\"lfos\"").unwrap() < sampler_text.find("\"stretch\"").unwrap(),
        "STRETCH is appended after lfos in the sampler half"
    );
    let replayer_text = serde_json::to_string(&saved.devices[replayer].replayer).unwrap();
    assert!(
        replayer_text.find("\"lfos\"").unwrap() < replayer_text.find("\"stretch\"").unwrap(),
        "STRETCH is appended after lfos in the replayer half"
    );

    let round_tripped: SavedState =
        serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    for index in [sampler, poly, replayer] {
        let rebuilt = saved_device_to_shared(
            &round_tripped.devices[index],
            Arc::new(AtomicF32::new(DEFAULT_BPM)),
        );
        assert!(
            rebuilt.stretch(),
            "STRETCH round-trips on {}",
            round_tripped.devices[index].kind
        );
    }
    let rebuilt_chopper = saved_device_to_shared(
        &round_tripped.devices[chopper],
        Arc::new(AtomicF32::new(DEFAULT_BPM)),
    );
    assert!(
        rebuilt_chopper.chopper_stretch(),
        "the CHOPPER's own STRETCH round-trips"
    );
}

/// The CHOPPER quality flag round-trips at version 51: `stretch_live` is written on the chopper half after `stretch`
/// for a CHOPPER only, and the other kinds leave their chopper half's copy false.
#[test]
fn the_chopper_round_trips_stretch_live() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let chopper = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    let sampler = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("room for POLYSAMPLER");
    let replayer = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    for index in [chopper, sampler, poly, replayer, 0] {
        rack.devices()[index].state.set_chopper_live(true);
    }
    rack.devices()[chopper].state.set_chopper_stretch(true);

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.version, SAVE_VERSION);
    assert!(
        saved.devices[chopper].chopper.stretch,
        "STRETCH is saved on the chopper half"
    );
    assert!(
        saved.devices[chopper].chopper.stretch_live,
        "LIVE is saved on the chopper half"
    );
    for index in [sampler, poly, replayer, 0] {
        assert!(
            !saved.devices[index].chopper.stretch_live,
            "only a CHOPPER writes stretch_live in its chopper half"
        );
    }

    let round_tripped: SavedDevice = serde_json::from_value(
        serde_json::to_value(&saved.devices[chopper]).expect("a device serialises"),
    )
    .expect("the device reads back");
    let rebuilt = saved_device_to_shared(&round_tripped, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert!(rebuilt.chopper_stretch(), "STRETCH reloads on the chopper");
    assert!(
        rebuilt.chopper_live(),
        "stretch_live reloads on the chopper"
    );

    let chopper_text = serde_json::to_string(&saved.devices[chopper].chopper).unwrap();
    assert!(
        chopper_text.find("\"stretch\"").unwrap() < chopper_text.find("\"stretch_live\"").unwrap(),
        "stretch_live is appended after stretch in the chopper half"
    );
}

/// The three pitched sample players' `STRETCH` quality round-trips at version 52: `stretch_live` is written after
/// `stretch` on `SavedSampler` and `SavedRePlayer` for their kinds, the other kinds write the default `LIVE`, and the
/// CHOPPER's own `stretch_live` in its half keeps its version-51 meaning.
#[test]
fn the_sampler_and_replayer_round_trip_stretch_live() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("room for POLYSAMPLER");
    let replayer = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    let chopper = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    for index in [sampler, poly, replayer] {
        rack.devices()[index].state.set_stretch(true);
        rack.devices()[index].state.set_stretch_live(false);
    }
    rack.devices()[chopper].state.set_chopper_stretch(true);
    rack.devices()[chopper].state.set_chopper_live(true);

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.version, SAVE_VERSION);
    assert!(
        !saved.devices[sampler].sampler.stretch_live,
        "HI-Q is saved on the SAMPLER half"
    );
    assert!(
        !saved.devices[poly].sampler.stretch_live,
        "HI-Q is saved on the POLYSAMPLER half"
    );
    assert!(
        !saved.devices[replayer].replayer.stretch_live,
        "HI-Q is saved on the RE-PLAYER half"
    );
    for index in [0usize, chopper] {
        assert_eq!(
            saved.devices[index].sampler.stretch_live,
            acid_app::state::DEFAULT_SAMPLE_LIVE,
            "a non-sample kind writes the sampler half's default"
        );
        assert_eq!(
            saved.devices[index].replayer.stretch_live,
            acid_app::state::DEFAULT_SAMPLE_LIVE,
            "a non-sample kind writes the replayer half's default"
        );
    }
    assert!(
        saved.devices[chopper].chopper.stretch_live,
        "the CHOPPER's own stretch_live is unchanged"
    );
    assert!(
        SavedSampler::default().stretch_live,
        "a default sampler half is LIVE"
    );
    assert!(
        acid_app::persist::SavedRePlayer::default().stretch_live,
        "a default replayer half is LIVE"
    );

    let sampler_text = serde_json::to_string(&saved.devices[sampler].sampler).unwrap();
    assert!(
        sampler_text.find("\"stretch\"").unwrap() < sampler_text.find("\"stretch_live\"").unwrap(),
        "stretch_live is appended after stretch in the sampler half"
    );
    let replayer_text = serde_json::to_string(&saved.devices[replayer].replayer).unwrap();
    assert!(
        replayer_text.find("\"stretch\"").unwrap()
            < replayer_text.find("\"stretch_live\"").unwrap(),
        "stretch_live is appended after stretch in the replayer half"
    );

    for index in [sampler, poly, replayer] {
        let round_tripped: SavedDevice = serde_json::from_value(
            serde_json::to_value(&saved.devices[index]).expect("a device serialises"),
        )
        .expect("the device reads back");
        let rebuilt = saved_device_to_shared(&round_tripped, Arc::new(AtomicF32::new(DEFAULT_BPM)));
        assert!(
            rebuilt.stretch(),
            "STRETCH round-trips on {}",
            round_tripped.kind
        );
        assert!(
            !rebuilt.stretch_live(),
            "HI-Q round-trips on {}",
            round_tripped.kind
        );
    }
    let chopper_round: SavedDevice = serde_json::from_value(
        serde_json::to_value(&saved.devices[chopper]).expect("a device serialises"),
    )
    .expect("the device reads back");
    let rebuilt_chopper =
        saved_device_to_shared(&chopper_round, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert!(
        rebuilt_chopper.chopper_live(),
        "the CHOPPER's LIVE quality round-trips"
    );
}

/// A saved ACID device with a stretched sampler or replayer half opens with `STRETCH` off: only the three sample-player
/// kinds read the flag.
#[test]
fn a_non_sample_device_takes_no_stretch_from_the_sampler_or_replayer_halves() {
    let mut saved = a_saved_device(1, "BASS", "ACID");
    saved.sampler.stretch = true;
    saved.replayer.stretch = true;
    saved.chopper.stretch = true;
    let shared = saved_device_to_shared(&saved, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert!(
        !shared.stretch(),
        "an ACID device ignores the sample-player STRETCH halves"
    );
}

/// The shared `STRETCH` learn target round-trips through the save file, appended after the existing variants so every
/// older target's serialized bytes are unchanged.
#[test]
fn the_stretch_target_round_trips_and_leaves_older_target_bytes_pinned() {
    use acid_app::midi::performance::{
        Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceTarget,
    };
    use acid_app::persist::{SavedDeviceScope, SavedPerformance, SavedTarget};

    // Older targets serialize exactly as they did before the append.
    assert_eq!(
        serde_json::to_string(&SavedTarget::BarForward).unwrap(),
        "\"BarForward\""
    );
    assert_eq!(
        serde_json::to_string(&SavedTarget::Chopper {
            device: SavedDeviceScope::Focused,
            control: 3,
        })
        .unwrap(),
        r#"{"Chopper":{"device":"Focused","control":3}}"#
    );
    assert_eq!(
        serde_json::to_string(&SavedTarget::Stretch {
            device: SavedDeviceScope::Device(2),
        })
        .unwrap(),
        r#"{"Stretch":{"device":{"Device":2}}}"#,
        "the appended target is written by name after the older variants"
    );

    let target = PerformanceTarget::Stretch {
        device: DeviceScope::Device(2),
    };
    let saved = saved_performance_from_map(&PerformanceMap {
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
        SavedTarget::Stretch {
            device: SavedDeviceScope::Device(2),
        }
    );
    let json = serde_json::to_vec(&saved).unwrap();
    let loaded: SavedPerformance = serde_json::from_slice(&json).unwrap();
    assert_eq!(
        performance_from_saved(&loaded).bindings[0].target,
        target,
        "the stretch target round-trips through the save file"
    );
}

/// The RANDOM box's learnable controls round-trip per device, pin their control byte order, clamp a stray byte, and
/// leave the old CHOPPER REPEAT target loadable and applicable with a distinct label.
#[test]
fn the_random_box_targets_round_trip_pin_their_bytes_and_keep_chopper_repeat_loadable() {
    use acid_app::chopper_control::ChopperControl;
    use acid_app::midi::message::MidiEvent;
    use acid_app::midi::performance::{
        Binding, DeviceScope, MidiInput, PerformanceMap, PerformanceTarget,
    };
    use acid_app::persist::{SavedDeviceScope, SavedPerformance, SavedTarget};
    use acid_app::random_control::RandomBoxControl;

    assert_eq!(
        serde_json::to_string(&SavedTarget::RandomBox {
            device: SavedDeviceScope::Focused,
            control: 0,
        })
        .unwrap(),
        r#"{"RandomBox":{"device":"Focused","control":0}}"#,
        "the appended target is written by name after STRETCH"
    );

    for (control, byte) in [
        (RandomBoxControl::RepeatRandom, 0u8),
        (RandomBoxControl::Bars, 1),
        (RandomBoxControl::Now, 2),
        (RandomBoxControl::Density, 3),
        (RandomBoxControl::Scale, 4),
        (RandomBoxControl::Mode, 5),
        (RandomBoxControl::Swap, 6),
        (RandomBoxControl::SwapReset, 7),
        (RandomBoxControl::Key, 8),
        (RandomBoxControl::ForceNow, 9),
    ] {
        for (device, saved_device) in [
            (DeviceScope::Focused, SavedDeviceScope::Focused),
            (DeviceScope::Device(2), SavedDeviceScope::Device(2)),
        ] {
            let target = PerformanceTarget::RandomBox { device, control };
            let saved = saved_performance_from_map(&PerformanceMap {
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
                SavedTarget::RandomBox {
                    device: saved_device,
                    control: byte,
                },
                "saved RANDOM control bytes keep their order: {control:?}"
            );
            let json = serde_json::to_vec(&saved).unwrap();
            let loaded: SavedPerformance = serde_json::from_slice(&json).unwrap();
            assert_eq!(
                performance_from_saved(&loaded).bindings[0].target,
                target,
                "the RANDOM box target round-trips through the save file"
            );
        }
    }

    // A control byte past the catalogue clamps to the last control rather than refusing the file.
    let clamped: SavedPerformance = serde_json::from_value(serde_json::json!({
        "bindings": [{
            "input": { "kind": "cc", "channel": null, "cc": 1 },
            "target": { "RandomBox": { "device": "Focused", "control": 99 } }
        }]
    }))
    .unwrap();
    assert_eq!(
        performance_from_saved(&clamped).bindings[0].target,
        PerformanceTarget::RandomBox {
            device: DeviceScope::Focused,
            control: RandomBoxControl::ForceNow,
        }
    );

    // No shipped template binds the drum SWAP controls; they are learnable targets only.
    for template in acid_app::midi::templates::templates() {
        for binding in template.bindings {
            let target = match binding.target {
                acid_app::midi::templates::TemplateTarget::Direct(target)
                | acid_app::midi::templates::TemplateTarget::TrackAt { target, .. } => target,
            };
            assert!(
                !matches!(
                    target,
                    PerformanceTarget::RandomBox {
                        control: RandomBoxControl::Swap | RandomBoxControl::SwapReset,
                        ..
                    }
                ),
                "{} binds a drum SWAP control",
                template.name
            );
        }
    }

    // An older save's CHOPPER REPEAT target still decodes, still toggles REPEAT RANDOM, and reads distinctly from the
    // shared RANDOM box REPEAT RANDOM target.
    let old: SavedPerformance = serde_json::from_value(serde_json::json!({
        "bindings": [{
            "input": { "kind": "cc", "channel": null, "cc": 2 },
            "target": { "Chopper": { "device": "Focused", "control": 1 } }
        }]
    }))
    .unwrap();
    let live = performance_from_saved(&old);
    let old_target = live.bindings[0].target;
    assert_eq!(
        old_target,
        PerformanceTarget::Chopper {
            device: DeviceScope::Focused,
            control: ChopperControl::RepeatRandom,
        }
    );
    assert_eq!(old_target.label(), "CHOPPER REPEAT");
    assert_eq!(old_target.mapping_label(|_| None), "FOCUSED CHOPPER REPEAT");
    assert_ne!(
        old_target.label(),
        PerformanceTarget::RandomBox {
            device: DeviceScope::Focused,
            control: RandomBoxControl::RepeatRandom,
        }
        .label()
    );
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.set_inputs(0, InputFilter::everything());
    rack.performance().install(live);
    let shared = Arc::clone(&rack.devices()[0].state);
    let bus = rack.hold();
    assert!(acid_app::midi::performance::apply(
        rack.performance(),
        &bus,
        "any",
        MidiEvent::ControlChange {
            channel: 0,
            cc: 2,
            value: 127,
        }
    ));
    assert!(
        shared.repeat_random(),
        "the old CHOPPER REPEAT binding still toggles REPEAT RANDOM"
    );
}

/// The generic `REPEAT RANDOM` half round-trips on the base `SavedDevice.repeat_random` fields for a non-chopper kind:
/// `on` and `bars` survive, and the per-device `RANDOM` dials travel in their own `random` block.
#[test]
fn repeat_random_round_trips_on_the_base_half_for_non_chopper_kinds() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let indices = [0usize, sampler];
    for &index in &indices {
        let state = &rack.devices()[index].state;
        state.set_repeat_random(true);
        state.set_repeat_random_bars(4);
        state.set_random_density(0.75);
        state.set_random_scale(Scale::Minor);
    }

    for &index in &indices {
        let saved = acid_app::persist::saved_device_from(&rack.devices()[index]);
        assert_eq!(
            saved.repeat_random,
            SavedRepeatRandom { on: true, bars: 4 },
            "{} writes the generic repeat-random half",
            saved.kind
        );
        assert_eq!(
            saved.chopper,
            acid_app::persist::SavedChopper::default(),
            "{} leaves the chopper half at its default",
            saved.kind
        );

        let mut round_tripped: SavedDevice =
            serde_json::from_value(serde_json::to_value(&saved).expect("a device serialises"))
                .expect("the device reads back");
        assert_eq!(round_tripped, saved);
        // A poisoned chopper half on a non-chopper device must be ignored on load.
        round_tripped.chopper.repeat_random = false;
        round_tripped.chopper.bars = 16;

        let rebuilt = saved_device_to_shared(&round_tripped, Arc::new(AtomicF32::new(DEFAULT_BPM)));
        assert!(
            rebuilt.repeat_random(),
            "{} reloads REPEAT RANDOM on",
            saved.kind
        );
        assert_eq!(
            rebuilt.repeat_random_bars(),
            4,
            "{} reloads BARS 4",
            saved.kind
        );
        assert!(
            (rebuilt.random_density() - 0.75).abs() < 1e-6,
            "{} reloads its own density",
            saved.kind
        );
        assert_eq!(
            rebuilt.random_scale(),
            Scale::Minor,
            "{} reloads its own scale",
            saved.kind
        );
    }
}

#[test]
fn sanitize_clamps_hand_edited_repeat_random_bars() {
    let mut state = SavedState::default();
    let mut device = SavedDevice::default();
    device.repeat_random.bars = 3;
    device.chopper.bars = 12;
    state.devices = vec![device];
    sanitize(&mut state);
    assert_eq!(state.devices[0].repeat_random.bars, 3, "3 stays 3");
    assert_eq!(state.devices[0].chopper.bars, 12, "12 stays 12");

    state.devices[0].repeat_random.bars = 0;
    state.devices[0].chopper.bars = 99;
    sanitize(&mut state);
    assert_eq!(state.devices[0].repeat_random.bars, 1, "0 clamps to 1");
    assert_eq!(state.devices[0].chopper.bars, 16, "99 clamps to 16");
    for bars in 1..=16u8 {
        state.devices[0].repeat_random.bars = bars;
        state.devices[0].chopper.bars = bars;
        sanitize(&mut state);
        assert_eq!(state.devices[0].repeat_random.bars, bars);
        assert_eq!(state.devices[0].chopper.bars, bars);
    }
}

/// A saved CHOPPER carries no RE-PLAYER state: a poisoned `replayer` half in the document does not land `START`,
/// `REPITCH`, `RESTART`, a replayer sample or the replayer's LFO copy on the chopper's state, and the chopper's own LFOs
/// win. The rack's reload path applies the same rule.
#[test]
fn a_saved_chopper_gets_no_replayer_fields() {
    use acid_app::persist::{SavedChopper, SavedRePlayer};

    let mut saved = a_saved_device(1, "CHOPPER", "CHOPPER");
    saved.replayer = SavedRePlayer {
        sample: Some("sound.wav".to_string()),
        start: 0.75,
        repitch: false,
        restart: false,
        stretch: false,
        stretch_live: true,
        lfos: std::array::from_fn(|_| SavedLfo {
            rate: 0.9,
            shape: Shape::Square.index() as u8,
            dest: Dest::Amp.index() as u8,
            depth: 0.9,
            retrigger: 5,
            on: true,
        }),
    };
    saved.chopper = SavedChopper {
        break_name: Some("break.wav".to_string()),
        bar_start: 0.25,
        bar_end: 1.0,
        speed: 2,
        repeat_random: true,
        amount: 0.6,
        bars: 4,
        stretch: true,
        stretch_live: true,
        lfos: [
            SavedLfo {
                rate: 0.35,
                shape: Shape::Triangle.index() as u8,
                dest: Dest::Cutoff.index() as u8,
                depth: 0.5,
                retrigger: 8,
                on: true,
            },
            SavedLfo::default(),
        ],
    };

    let shared = saved_device_to_shared(&saved, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(
        shared.want_replayer_sound(),
        None,
        "a chopper never asks for a RE-PLAYER sample"
    );
    assert_eq!(shared.replayer_start(), 0.0, "START is untouched");
    assert!(shared.replayer_repitch(), "REPITCH stays at its default");
    assert!(shared.replayer_restart(), "RESTART stays at its default");
    assert!(
        shared.replayer_sound().is_none(),
        "no RE-PLAYER sample is published"
    );
    // The chopper's own half still lands, including the LFOs the poisoned RE-PLAYER copy would have overwritten.
    assert_eq!(shared.want_chopper_break().as_deref(), Some("break.wav"));
    assert_eq!(shared.chopper_speed(), 2);
    assert!(shared.repeat_random());
    assert_eq!(shared.repeat_random_bars(), 4);
    assert_eq!(shared.chopper_amount(), 0.6);
    assert!(shared.chopper_stretch(), "the saved STRETCH lands");
    assert!(shared.chopper_live(), "the saved stretch_live lands");
    assert_eq!(shared.lfo(0).shape, Shape::Triangle);
    assert_eq!(shared.lfo(0).dest, Dest::Cutoff);
    assert_eq!(shared.lfo(0).depth, 0.5);
    assert_eq!(shared.lfo(1).depth, 0.0, "the second LFO is flat");

    // The same document through the rack's reload path: a CHOPPER keeps default RE-PLAYER state there too.
    let rack = Rack::from_saved(&SavedState {
        devices: vec![saved],
        ..SavedState::default()
    });
    let state = &rack.devices()[0].state;
    assert_eq!(state.want_replayer_sound(), None);
    assert_eq!(state.replayer_start(), 0.0);
    assert!(state.replayer_repitch());
    assert!(state.replayer_restart());
}

/// A version-53 document round-trips the LFO on switch for the sampler, chopper and RE-PLAYER kinds, and writes `on`
/// after `retrigger` so a version-52 build reads its prefix unchanged.
#[test]
fn the_lfos_round_trip_on() {
    use acid_core::lfo::Setting;

    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let chopper = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    let replayer = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    for index in [sampler, chopper, replayer] {
        rack.devices()[index].state.set_lfo(
            0,
            Setting {
                on: false,
                ..Setting::default()
            },
        );
    }

    let saved = rack_to_saved(&rack);
    assert_eq!(saved.version, SAVE_VERSION);
    for (index, lfos) in [
        (sampler, &saved.devices[sampler].sampler.lfos[..]),
        (chopper, &saved.devices[chopper].chopper.lfos[..]),
        (replayer, &saved.devices[replayer].replayer.lfos[..]),
    ] {
        assert!(!lfos[0].on, "LFO 1's off survives on device {index}");
        assert!(lfos[1].on, "LFO 2 stays on for device {index}");
        let text = serde_json::to_string(&lfos[0]).unwrap();
        assert!(
            text.find("\"retrigger\"").unwrap() < text.find("\"on\"").unwrap(),
            "`on` is appended after `retrigger`: {text}"
        );
    }

    let round_tripped: SavedState =
        serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    let rebuilt = Rack::from_saved(&round_tripped);
    for index in [sampler, chopper, replayer] {
        let state = &rebuilt.devices()[index].state;
        assert!(
            !state.lfo_on(0),
            "LFO 1 stays off on {}",
            round_tripped.devices[index].kind
        );
        assert!(!state.lfo(0).on);
        assert!(state.lfo_on(1), "LFO 2 stays on");
    }
}

/// The file's default LFO is the machine's default LFO, switch included.
#[test]
fn saved_lfo_default_matches_setting_default() {
    use acid_core::lfo::Setting;

    assert!(SavedLfo::default().on, "a default saved LFO is on");
    let from_setting: SavedLfo = Setting::default().into();
    assert_eq!(SavedLfo::default(), from_setting);
    let back: Setting = (&SavedLfo::default()).into();
    assert_eq!(back, Setting::default());
}

/// An old or stripped document is read with serde defaults: removed fields are ignored, absent modern fields default,
/// and an empty device list becomes one usable default 303.
#[test]
fn a_stripped_old_document_loads_with_defaults_and_ignores_legacy_fields() {
    let legacy = serde_json::json!({
        "version": 14,
        "bpm": 130.0,
        "bank": "a flat mirror this build no longer reads",
        "knobs": { "cutoff": 0.9, "waveform": 2 },
        "swing": 0.5,
        "kit": "808",
        "cc_map": [20, 3, 22],
        "density": 0.8,
        "scale": 3,
        "reverb_on": true,
        "reverb_size": 0.4,
        "delay_on": true,
        "delay_time": 0.6,
        "verb_pre": true,
        "devices": [],
        "global": {
            "master": 0.8,
            "reverb_on": true,
            "delay_feedback": 0.9
        }
    });
    let bytes = serde_json::to_vec(&legacy).unwrap();
    let path = std::path::Path::new("old-state.json");
    let mut state = acid_app::persist::load_document(&bytes, path).expect("old fields are ignored");
    sanitize(&mut state);

    assert_eq!(state.version, SAVE_VERSION);
    assert!((state.bpm - 130.0).abs() < 1e-6);
    assert_eq!(
        state.devices.len(),
        1,
        "empty devices becomes one default machine"
    );
    assert_eq!(state.devices[0].kind, "ACID");
    assert_eq!(state.devices[0].name, "ACID 1");
    assert_eq!(state.devices[0].kit, None);
    assert_eq!(state.devices[0].knobs, Knobs::default());
    assert_eq!(state.devices[0].mix, acid_app::persist::Mix::default());
    assert!((state.global.master - 0.8).abs() < 1e-6);
    assert_eq!(state.devices[0].bank, PatternBank::factory());

    let rack = Rack::from_saved(&state);
    assert_eq!(rack.devices().len(), 1);
    assert_eq!(rack.device().kind(), DeviceKind::Acid);
    assert!(rack.state().pattern().steps.iter().any(|step| step.on));
}

/// A document from before the rename opens safely: its retired kind words become the default machine and its old
/// `juno`/`tx81z` halves are ignored, because there are no legacy aliases (phase 61's whole-format ruling).
#[test]
fn a_pre_rename_document_opens_safely_without_legacy_aliases() {
    let old_device = |kind: &str, new_key: &str, old_key: &str, old_half: serde_json::Value| {
        let mut device = serde_json::to_value(SavedDevice::default()).unwrap();
        device["kind"] = serde_json::json!(kind);
        let fields = device.as_object_mut().expect("a saved device object");
        fields.remove(new_key);
        fields.insert(old_key.to_string(), old_half);
        device
    };
    let mut legacy = serde_json::to_value(SavedState::default()).unwrap();
    legacy["version"] = serde_json::json!(55);
    legacy["devices"] = serde_json::json!([
        old_device(
            "JUNO",
            "junior",
            "juno",
            serde_json::json!({"patch": "JUNO INIT", "bank": "juno"})
        ),
        old_device(
            "TX81Z",
            "texzy",
            "tx81z",
            serde_json::json!({"patch": "TX81Z INIT", "algo": 3, "bank": "tx81z"})
        )
    ]);
    let bytes = serde_json::to_vec(&legacy).unwrap();
    let mut saved = acid_app::persist::load_document(&bytes, std::path::Path::new("v55.json"))
        .expect("a pre-rename document opens safely");
    sanitize(&mut saved);
    assert_eq!(saved.devices.len(), 2);
    for device in &saved.devices {
        assert_eq!(
            device.kind, "ACID",
            "a retired kind falls back to the default device"
        );
        assert_eq!(
            device.junior,
            Default::default(),
            "the old juno half is ignored"
        );
        assert_eq!(
            device.texzy,
            Default::default(),
            "the old tx81z half is ignored"
        );
    }
}

/// The smallest old document with only a version and tempo still opens on a safe default rack.
#[test]
fn a_tempo_only_document_opens_safely() {
    let bytes = br#"{"version": 0, "bpm": 120.0}"#;
    let mut state =
        acid_app::persist::load_document(bytes, std::path::Path::new("minimal.json")).unwrap();
    sanitize(&mut state);
    assert_eq!(state.version, SAVE_VERSION);
    assert_eq!(state.devices.len(), 1);
    assert_eq!(state.devices[0].kind, "ACID");
    let rack = Rack::from_saved(&state);
    assert_eq!(rack.devices().len(), 1);
    assert_eq!(rack.device().kind(), DeviceKind::Acid);
}

/// An empty `devices` list from a very old flat file builds the default single Acid device everywhere: directly in
/// `Rack::from_saved`, through `sanitize`, and into shared state, with no panic.
#[test]
fn a_document_with_empty_devices_yields_a_default_acid_device() {
    let mut state = SavedState {
        devices: Vec::new(),
        ..SavedState::default()
    };
    let rack = Rack::from_saved(&state);
    assert_eq!(rack.devices().len(), 1);
    assert_eq!(rack.device().kind(), DeviceKind::Acid);
    assert_eq!(rack.device().number, 1);
    assert!(rack.state().pattern().steps.iter().any(|step| step.on));
    let shared = saved_to_shared(&state);
    assert!(shared.pattern().steps.iter().any(|step| step.on));

    sanitize(&mut state);
    assert_eq!(state.devices.len(), 1);
    assert_eq!(state.devices[0].kind, "ACID");
    assert_eq!(state.devices[0].bank, PatternBank::factory());
}

/// Legacy target shapes are not migrated: a document carrying one is a clean parse error, never a panic.
#[test]
fn legacy_target_shapes_are_refused_cleanly() {
    let legacy = serde_json::json!({
        "version": 55,
        "bpm": 120.0,
        "devices": [],
        "performance": {
            "bindings": [
                {
                    "input": { "kind": "cc", "channel": null, "cc": 1 },
                    "target": "EffectOn"
                }
            ]
        }
    });
    let bytes = serde_json::to_vec(&legacy).unwrap();
    let result =
        acid_app::persist::load_document(&bytes, std::path::Path::new("legacy-target.json"));
    assert!(
        matches!(result, Err(acid_app::persist::LoadError::Other(_))),
        "a legacy target shape is a clean error"
    );
}

/// Malformed data returns a clean `LoadError` and never panics; `open` falls back to a demo and says so.
#[test]
fn malformed_old_data_is_a_clean_error_and_opens_a_demo() {
    for bytes in [
        &b"not json at all"[..],
        &b"{\"version\": 55, \"devices\": \"not a list\"}"[..],
        &b"{\"version\": 55, \"devices\": [{\"number\": \"one\"}]}"[..],
    ] {
        let result = acid_app::persist::load_document(bytes, std::path::Path::new("broken.json"));
        assert!(
            matches!(result, Err(acid_app::persist::LoadError::Other(_))),
            "malformed data must be a clean error"
        );
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("state.json"),
        b"{\"version\": 55, \"devices\": []}",
    )
    .unwrap();
    let opened = open(dir.path());
    assert!(!opened.first_run);
    assert_eq!(opened.state.devices.len(), 1);
    assert_eq!(opened.state.devices[0].kind, "ACID");
}

/// A device document captured from a live rack device.
fn capture_device(rack: &Rack, index: usize) -> SavedDevice {
    acid_app::persist::saved_device_from(&rack.devices()[index])
}

/// The custom LFO setting a kind-change carry test writes and reads back.
fn carried_lfo(index: usize) -> Setting {
    if index == 0 {
        Setting {
            rate: 0.61,
            shape: Shape::Square,
            dest: Dest::Amp,
            depth: 0.82,
            retrigger: 5,
            on: true,
        }
    } else {
        Setting {
            rate: 0.27,
            shape: Shape::Triangle,
            dest: Dest::Cutoff,
            depth: 0.43,
            retrigger: 2,
            on: true,
        }
    }
}

/// `change_saved_kind` carries identity, mix and the sound state both kinds share, while resetting the old kind's own
/// halves to their document defaults.
#[test]
fn change_saved_kind_carries_shared_sound_state() {
    use acid_app::knobs::Knob;
    use acid_app::ui::randomise::RandomMode;

    let mut rack = Rack::from_saved(&SavedState::default());
    rack.rename(0, "BASS");
    rack.set_scheme(0, Scheme::SynthNeon);
    rack.set_inputs(
        0,
        InputFilter {
            ports: Ports::Named(vec!["My Port".to_string()]),
            channel: Channel::One(1),
            role: Role::PlayAndControl,
        },
    );
    rack.click_mute(0, false);
    rack.bank_mut().select(5);
    let state = Arc::clone(&rack.devices()[0].state);
    Knob::Cutoff.publish(&state, 0.83);
    Knob::Resonance.publish(&state, 0.27);
    state.volume.set(0.42);
    state.swing.set(0.6);
    state.pan.set(0.3);
    state.sends[0].set(0.25);
    state.slots[0].set_knob(0, 0.7);
    state
        .eq_on
        .store(true, std::sync::atomic::Ordering::Relaxed);
    state.eq_low.set(0.75);
    state.set_random_density(0.7);
    state.set_random_scale(Scale::from_index(2));
    state.set_random_mode(RandomMode::Mono);
    state.set_force_key(true);

    let before = capture_device(&rack, 0);
    let changed =
        acid_app::persist::change_saved_kind(before.clone(), DeviceKind::Acid, DeviceKind::Fm);
    assert_eq!(changed.kind, "FM");
    assert_eq!(changed.number, before.number);
    assert_eq!(changed.name, before.name);
    assert_eq!(changed.scheme, before.scheme);
    assert_eq!(changed.inputs, before.inputs);
    assert_eq!(changed.mix, before.mix);
    assert_eq!(changed.muted, before.muted);
    assert_eq!(changed.swing, before.swing);
    assert_eq!(changed.random, before.random);
    assert_eq!(
        changed.bank, before.bank,
        "the bank and its selection travel"
    );
    assert_eq!(changed.knobs, before.knobs, "both kinds have a tone stage");
    assert_eq!(changed.fm, SavedFm::default());
    assert_eq!(changed.sampler.lfos, before.sampler.lfos);
    assert!(
        changed.amp_env.is_none(),
        "Acid has no amp envelope to carry"
    );

    let rebuilt = saved_device_to_shared(&changed, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt.kind, DeviceKind::Fm);
    assert!((Knob::Cutoff.read(&rebuilt) - 0.83).abs() < 1e-6);
    assert!((Knob::Resonance.read(&rebuilt) - 0.27).abs() < 1e-6);
    assert!((rebuilt.volume.get() - 0.42).abs() < 1e-6);
    assert!((rebuilt.swing.get() - 0.6).abs() < 1e-6);
    assert!((rebuilt.pan.get() - 0.3).abs() < 1e-6);
    assert!((rebuilt.sends[0].get() - 0.25).abs() < 1e-6);
    assert!((rebuilt.eq_low.get() - 0.75).abs() < 1e-6);
    assert!(rebuilt.is_muted());
    assert!((rebuilt.random_density() - 0.7).abs() < 1e-6);
    assert_eq!(rebuilt.random_mode(), RandomMode::Mono);
    assert!(rebuilt.force_key());

    // Drums has no tone stage: changing to Drums resets the seven dials, keeping only the volume.
    let to_drums =
        acid_app::persist::change_saved_kind(before.clone(), DeviceKind::Acid, DeviceKind::Drums);
    assert_eq!(
        to_drums.knobs,
        Knobs {
            volume: before.knobs.volume,
            ..Knobs::default()
        },
        "only the volume is a shared dial across a kind without a tone stage"
    );
    let drums_to_acid =
        acid_app::persist::change_saved_kind(to_drums.clone(), DeviceKind::Drums, DeviceKind::Acid);
    assert_eq!(drums_to_acid.knobs, to_drums.knobs);
}

/// Both LFOs, the amp envelope and the pitched sampler's patch/zone/stretch travel only between kinds that have them;
/// the RE-PLAYER and CHOPPER halves receive the carried LFOs when they are a target.
#[test]
fn change_saved_kind_carries_lfos_amp_env_and_patch_only_where_shared() {
    use acid_core::adsr::AmpEnvSettings;

    let mut rack = Rack::from_saved(&SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    let state = Arc::clone(&rack.devices()[index].state);
    let custom_env = AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    }
    .clamped();
    state.set_amp_env(custom_env);
    state.set_lfo(0, carried_lfo(0));
    state.set_lfo(1, carried_lfo(1));
    state.set_want_patch(Some("GRAND PIANO".to_string()));
    state.set_zone(3);
    state.set_stretch(true);
    state.set_stretch_live(false);

    let before = capture_device(&rack, index);

    // Sampler -> PolySampler: patches, LFOs and amp envelope all shared.
    let poly = acid_app::persist::change_saved_kind(
        before.clone(),
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
    );
    assert_eq!(poly.sampler.patch.as_deref(), Some("GRAND PIANO"));
    assert_eq!(poly.sampler.zone, 3);
    assert!(poly.sampler.stretch);
    assert!(!poly.sampler.stretch_live);
    assert_eq!(poly.sampler.lfos, before.sampler.lfos);
    assert_eq!(poly.amp_env, before.amp_env);
    let rebuilt = saved_device_to_shared(&poly, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt.lfo(0), carried_lfo(0));
    assert_eq!(rebuilt.lfo(1), carried_lfo(1));
    assert_eq!(rebuilt.amp_env(), custom_env);
    assert_eq!(rebuilt.want_patch().as_deref(), Some("GRAND PIANO"));

    // Sampler -> Fm: LFOs and amp envelope shared, patch half reset because Fm has no patch.
    let fm =
        acid_app::persist::change_saved_kind(before.clone(), DeviceKind::Sampler, DeviceKind::Fm);
    assert_eq!(fm.sampler.patch, None);
    assert_eq!(fm.sampler.zone, 0);
    assert_eq!(fm.sampler.stretch, SavedSampler::default().stretch);
    assert_eq!(
        fm.sampler.stretch_live,
        SavedSampler::default().stretch_live
    );
    assert_eq!(fm.sampler.lfos, before.sampler.lfos);
    assert_eq!(fm.amp_env, before.amp_env);
    let rebuilt_fm = saved_device_to_shared(&fm, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_fm.lfo(0), carried_lfo(0));
    assert_eq!(rebuilt_fm.lfo(1), carried_lfo(1));
    assert_eq!(rebuilt_fm.amp_env(), custom_env);
    assert_eq!(rebuilt_fm.want_patch(), None);

    // Sampler -> Acid: no LFOs, no amp envelope, no patch.
    let acid =
        acid_app::persist::change_saved_kind(before.clone(), DeviceKind::Sampler, DeviceKind::Acid);
    assert_eq!(acid.sampler.patch, None);
    assert_eq!(acid.amp_env, None);
    assert_eq!(acid.sampler.lfos[0], SavedLfo::default());
    assert_eq!(acid.sampler.lfos[1], SavedLfo::default());
    let rebuilt_acid = saved_device_to_shared(&acid, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_acid.lfo(0), Setting::default());
    assert_eq!(rebuilt_acid.amp_env(), AmpEnvSettings::fm_launch());

    // Fm -> Chopper: LFOs carried into the CHOPPER half, which is the copy `apply_chopper` pours.
    let mut fm_rack = Rack::from_saved(&SavedState::default());
    let fm_index = fm_rack.add(DeviceKind::Fm).expect("room for FM");
    let fm_state = Arc::clone(&fm_rack.devices()[fm_index].state);
    fm_state.set_lfo(0, carried_lfo(0));
    fm_state.set_lfo(1, carried_lfo(1));
    let fm_saved = capture_device(&fm_rack, fm_index);
    let chopper =
        acid_app::persist::change_saved_kind(fm_saved, DeviceKind::Fm, DeviceKind::Chopper);
    assert_eq!(chopper.chopper.lfos, before.sampler.lfos);
    assert_eq!(chopper.chopper.break_name, None);
    assert_eq!(chopper.repeat_random, SavedRepeatRandom::default());
    let rebuilt_chopper = saved_device_to_shared(&chopper, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_chopper.lfo(0), carried_lfo(0));
    assert_eq!(rebuilt_chopper.lfo(1), carried_lfo(1));

    // And RePlayer: LFOs carried into the RE-PLAYER half.
    let replayer = acid_app::persist::change_saved_kind(
        acid_app::persist::change_saved_kind(
            before.clone(),
            DeviceKind::Sampler,
            DeviceKind::PolySampler,
        ),
        DeviceKind::PolySampler,
        DeviceKind::RePlayer,
    );
    assert_eq!(replayer.replayer.lfos, before.sampler.lfos);
    assert_eq!(replayer.replayer.sample, None);
    let rebuilt_replayer = saved_device_to_shared(&replayer, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_replayer.lfo(0), carried_lfo(0));
    assert_eq!(rebuilt_replayer.lfo(1), carried_lfo(1));
}

/// Changing away and back never resurrects an old kind's patch, kit, sample or break; `repeat_random` travels between
/// non-chopper kinds and resets when either kind is the chopper.
#[test]
fn change_saved_kind_never_resurrects_old_halves_and_keeps_repeat_random_off_the_chopper() {
    // Fm voice: Fm -> Acid -> Fm starts Fm's half from its default.
    let mut rack = Rack::from_saved(&SavedState::default());
    let fm_index = rack.add(DeviceKind::Fm).expect("room for FM");
    rack.devices()[fm_index]
        .state
        .set_want_fm_patch(Some(FmVoice {
            bank: "takka".to_string(),
            name: "VOICE".to_string(),
        }));
    let fm_saved = capture_device(&rack, fm_index);
    assert!(fm_saved.fm.patch.is_some());
    let to_acid = acid_app::persist::change_saved_kind(fm_saved, DeviceKind::Fm, DeviceKind::Acid);
    assert_eq!(to_acid.fm, SavedFm::default());
    let back_to_fm =
        acid_app::persist::change_saved_kind(to_acid, DeviceKind::Acid, DeviceKind::Fm);
    assert_eq!(back_to_fm.fm, SavedFm::default());
    let rebuilt_fm = saved_device_to_shared(&back_to_fm, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_fm.want_fm_patch(), None);

    // Sampler patch: Sampler -> Acid -> Sampler starts the sampler half from its default.
    let mut rack = Rack::from_saved(&SavedState::default());
    let sampler_index = rack.add(DeviceKind::Sampler).expect("room for SAMPLER");
    rack.devices()[sampler_index]
        .state
        .set_want_patch(Some("GRAND PIANO".to_string()));
    rack.devices()[sampler_index].state.set_zone(2);
    let sampler_saved = capture_device(&rack, sampler_index);
    let to_acid =
        acid_app::persist::change_saved_kind(sampler_saved, DeviceKind::Sampler, DeviceKind::Acid);
    assert_eq!(to_acid.sampler.patch, None);
    let back = acid_app::persist::change_saved_kind(to_acid, DeviceKind::Acid, DeviceKind::Sampler);
    assert_eq!(back.sampler.patch, None);
    assert_eq!(back.sampler.zone, 0);

    // Drum kit: Drums -> Acid -> Drums carries no kit name.
    let mut rack = Rack::from_saved(&SavedState::default());
    let drums_index = rack.add(DeviceKind::Drums).expect("room for DRUMS");
    let mut kit = acid_core::drums::default_kit();
    kit.name = "808".to_string();
    rack.devices()[drums_index].state.adopt_kit(kit);
    let drums_saved = capture_device(&rack, drums_index);
    assert_eq!(drums_saved.kit.as_deref(), Some("808"));
    let to_acid =
        acid_app::persist::change_saved_kind(drums_saved, DeviceKind::Drums, DeviceKind::Acid);
    assert_eq!(to_acid.kit, None);
    let back = acid_app::persist::change_saved_kind(to_acid, DeviceKind::Acid, DeviceKind::Drums);
    assert_eq!(back.kit, None);
    let rebuilt_drums = saved_device_to_shared(&back, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert_eq!(rebuilt_drums.kit().name, acid_core::drums::DEFAULT_KIT_NAME);

    // RE-PLAYER sample and CHOPPER break reset to defaults.
    let mut rack = Rack::from_saved(&SavedState::default());
    let replayer_index = rack.add(DeviceKind::RePlayer).expect("room for RE-PLAYER");
    rack.devices()[replayer_index]
        .state
        .set_want_replayer_sound(Some("tone.wav".to_string()));
    rack.devices()[replayer_index].state.set_replayer_start(1.5);
    let replayer_saved = capture_device(&rack, replayer_index);
    assert_eq!(replayer_saved.replayer.sample.as_deref(), Some("tone.wav"));
    let to_chopper = acid_app::persist::change_saved_kind(
        replayer_saved,
        DeviceKind::RePlayer,
        DeviceKind::Chopper,
    );
    assert_eq!(to_chopper.replayer.sample, None);
    assert_eq!(to_chopper.replayer.start, 0.0);
    assert_eq!(to_chopper.chopper.break_name, None);

    let mut rack = Rack::from_saved(&SavedState::default());
    let chopper_index = rack.add(DeviceKind::Chopper).expect("room for CHOPPER");
    rack.devices()[chopper_index]
        .state
        .set_want_chopper_break(Some("break.wav".to_string()));
    rack.devices()[chopper_index].state.set_repeat_random(true);
    let chopper_saved = capture_device(&rack, chopper_index);
    assert_eq!(
        chopper_saved.chopper.break_name.as_deref(),
        Some("break.wav")
    );
    let to_acid =
        acid_app::persist::change_saved_kind(chopper_saved, DeviceKind::Chopper, DeviceKind::Acid);
    assert_eq!(to_acid.chopper.break_name, None);
    assert_eq!(to_acid.repeat_random, SavedRepeatRandom::default());

    // `repeat_random` travels between non-chopper kinds.
    let rack = Rack::from_saved(&SavedState::default());
    rack.devices()[0].state.set_repeat_random(true);
    rack.devices()[0].state.set_repeat_random_bars(8);
    let acid_saved = capture_device(&rack, 0);
    let to_fm = acid_app::persist::change_saved_kind(acid_saved, DeviceKind::Acid, DeviceKind::Fm);
    assert!(to_fm.repeat_random.on);
    assert_eq!(to_fm.repeat_random.bars, 8);
    let rebuilt_fm = saved_device_to_shared(&to_fm, Arc::new(AtomicF32::new(DEFAULT_BPM)));
    assert!(rebuilt_fm.repeat_random());
    assert_eq!(rebuilt_fm.repeat_random_bars(), 8);
}
