//! The CORGY bank catalogue, sample bank and imported-bank naming.

use acid_app::corgy_banks::{
    CORGY_BANK, CorgyVoice, TAKKA_TITLE, banks, fill_if_silent_with, has_voice,
    imported_voice_names, missing_notice_with, resolve, takka_bank,
};
use acid_app::corgy_patches;
use acid_app::corgy_samples;
use acid_app::persist::SavedCorgyBank;
use acid_core::corgy::{
    CorgyMachine, Multisound, PROGRAM_LEN, PackedCorgyProgram, default_patch, encode_all,
    encode_single, pack,
};
use std::sync::Arc;

fn named_program(name: &str) -> PackedCorgyProgram {
    let mut patch = default_patch();
    patch.set_program_name(name);
    patch.to_packed()
}

fn raw_named(bytes: &[u8]) -> PackedCorgyProgram {
    let mut raw = [0u8; PROGRAM_LEN];
    for (slot, byte) in raw.iter_mut().zip(bytes) {
        *slot = *byte;
    }
    PackedCorgyProgram(raw)
}

#[test]
fn the_sample_bank_compiles_at_both_rates_and_covers_every_multisound() {
    for rate in [44_100.0_f32, 48_000.0_f32] {
        let bank = corgy_samples::bank(rate);
        for sound in Multisound::ALL {
            let zones = bank.zones(sound);
            assert!(!zones.is_empty(), "{} has no zones", sound.name());
            for midi in 0..=127u8 {
                assert!(
                    zones.iter().any(|zone| zone.covers(midi)),
                    "{} does not cover MIDI {midi} at {rate}",
                    sound.name()
                );
            }
            for zone in zones {
                assert!(
                    !zone.sample.is_empty(),
                    "{} has an empty zone",
                    sound.name()
                );
                assert!(zone.root_hz.is_finite() && zone.root_hz > 0.0);
                assert!(zone.key_low <= zone.key_high);
                assert!(zone.level.is_finite() && zone.level > 0.0);
                let len = zone.sample.len() as f32;
                assert!(zone.region.start >= 0.0 && zone.region.end <= len);
                assert!(zone.region.start < zone.region.end);
                if let Some(loop_region) = zone.region.sustain {
                    assert!(loop_region.start >= 0.0 && loop_region.end <= len);
                    assert!(loop_region.start < loop_region.end);
                }
            }
        }

        for sustained in [
            Multisound::Organ1,
            Multisound::Organ2,
            Multisound::Strings,
            Multisound::Flute,
            Multisound::SquareWave,
            Multisound::SawWave,
            Multisound::Pulse25,
            Multisound::Brass1,
            Multisound::Choir,
        ] {
            assert!(
                bank.zones(sustained).iter().any(|zone| zone.looped()),
                "{} should loop",
                sustained.name()
            );
        }
        for struck in [
            Multisound::APiano,
            Multisound::Kick,
            Multisound::Bell,
            Multisound::Guitar1,
        ] {
            assert!(
                bank.zones(struck).iter().all(|zone| !zone.looped()),
                "{} should be one-shot",
                struck.name()
            );
        }
    }
}

#[test]
fn every_multisound_renders_non_silent_at_c4() {
    let rate = 48_000.0;
    let bank = corgy_samples::bank(rate);
    for sound in Multisound::ALL {
        let mut patch = default_patch();
        patch.set_osc1_multisound(sound.m1_slot());
        let mut machine = CorgyMachine::new(rate, Arc::new(patch), Arc::clone(&bank));
        machine.note_on(60, 1.0);
        let mut out = vec![0.0f32; 4_096];
        machine.render(&mut out);
        let peak = out
            .iter()
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        assert!(
            peak > 1e-4,
            "{} rendered silence at C4 (peak {peak})",
            sound.name()
        );
    }
}

#[test]
fn every_takka_corgy_voice_renders_non_silent_at_c4() {
    let rate = 48_000.0;
    let bank = corgy_samples::bank(rate);
    for name in corgy_patches::takka_names() {
        let patch = corgy_patches::takka_voice(name).expect("starter voice");
        let mut machine = CorgyMachine::new(rate, Arc::new(patch), Arc::clone(&bank));
        machine.note_on(60, 1.0);
        let mut out = vec![0.0f32; 48_000];
        machine.render(&mut out);
        let peak = out
            .iter()
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak > 1e-4, "{name} rendered silence at C4 (peak {peak})");
    }
}

#[test]
fn the_credit_file_records_provenance_and_the_non_affiliation_disclaimer() {
    let credits = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/corgy_banks/CREDITS.md"
    ))
    .expect("CREDITS.md exists");
    for needle in [
        "self-authored",
        "procedural",
        "CC0",
        "VCSL",
        "Versilian Community Sample Library",
        "https://github.com/sgossner/vcsl",
        "Sonic Pi",
        "https://github.com/smpldsnds/sonic-pi-samples",
        "kits/CREDITS.md",
        "Korg",
        "M1",
        "not affiliated",
        "ROM",
        "factory",
        "player-supplied",
        "organ-low",
        "rhodes-mid",
        "glass-bell-low",
        "808/KICK.wav",
        "808/SHK.wav",
        "41 programs",
        "SITAR",
        "TABLA BAY",
        "TABLA DAY",
        "TANPURA",
        "RAVE PIANO",
        "SOLO PIANO",
        "TRIP KEYS",
        "SOUL KEYS",
        "MOTOWN",
    ] {
        assert!(credits.contains(needle), "CREDITS.md missing {needle}");
    }
}

#[test]
fn the_starter_bank_is_first_and_imported_banks_follow() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), 1);
    let starter = takka_bank();
    assert_eq!(starter, listed[0]);
    assert_eq!(starter.key, CORGY_BANK);
    assert_eq!(starter.key, "corgy");
    assert_eq!(starter.title, TAKKA_TITLE);
    assert_eq!(starter.title, "TakkaCorgy");
    assert_eq!(starter.voices.len(), corgy_patches::CORGY_COUNT);
    assert_eq!(starter.voices.len(), 41);
    let expected: Vec<String> = corgy_patches::takka_names()
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(starter.voices, expected);
    assert_eq!(starter.voices[0], "CORGY INIT");
    for name in [
        "SITAR",
        "TABLA BAY",
        "TABLA DAY",
        "TANPURA",
        "RAVE PIANO",
        "SOLO PIANO",
        "TRIP KEYS",
        "SOUL KEYS",
        "MOTOWN",
    ] {
        assert!(
            starter.voices.iter().any(|voice| voice == name),
            "TakkaCorgy is missing {name}"
        );
    }

    let imported = vec![SavedCorgyBank {
        name: "MY BANK".to_string(),
        voices: vec![named_program("MY LEAD"), named_program("MY BASS")],
    }];
    let listed = banks(&imported);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].key, "user:MY BANK");
    assert_eq!(listed[1].title, "MY BANK");
    assert_eq!(listed[1].voices, vec!["MY LEAD", "MY BASS"]);
}

#[test]
fn imported_voice_names_sanitise_fall_back_and_dedupe() {
    let programs = vec![
        named_program("MY LEAD"),
        raw_named(b"  MY  BAND"),
        raw_named(&[0x01, b'X', 0x02]),
        raw_named(b"          "),
        named_program("MY LEAD"),
        named_program("MY LEAD"),
    ];
    let names = imported_voice_names(&programs);
    assert_eq!(
        names,
        vec![
            "MY LEAD".to_string(),
            "MY BAND".to_string(),
            "X".to_string(),
            "VOICE 04".to_string(),
            "MY LEAD 2".to_string(),
            "MY LEAD 3".to_string(),
        ]
    );
}

#[test]
fn voices_resolve_by_bank_and_name_with_missing_fallback() {
    let lead = named_program("MY LEAD");
    let lead2 = named_program("MY LEAD");
    let bank = SavedCorgyBank {
        name: "MY BANK".to_string(),
        voices: vec![lead, lead2],
    };
    let imported = std::slice::from_ref(&bank);

    let want = CorgyVoice::takka("HOUSE ORG");
    assert!(has_voice(&want, &[]));
    let (identity, patch) = resolve(Some(&want), &[]);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "HOUSE ORG");
    assert_eq!(*patch, corgy_patches::takka_voice("HOUSE ORG").unwrap());
    assert!(missing_notice_with(&want, &[]).is_none());

    let user = CorgyVoice {
        bank: "user:MY BANK".to_string(),
        name: "MY LEAD 2".to_string(),
    };
    assert!(has_voice(&user, imported));
    let (identity, patch) = resolve(Some(&user), imported);
    assert_eq!(identity, user);
    assert_eq!(patch.name, "MY LEAD 2");
    assert_eq!(patch.program_name(), "MY LEAD");
    assert_eq!(patch.to_packed(), lead2);

    let missing = CorgyVoice {
        bank: "user:MY BANK".to_string(),
        name: "NO SUCH".to_string(),
    };
    assert!(!has_voice(&missing, imported));
    let (identity, patch) = resolve(Some(&missing), imported);
    assert_eq!(identity, CorgyVoice::takka("CORGY INIT"));
    assert_eq!(*patch, default_patch());
    let notice = missing_notice_with(&missing, imported).expect("notice");
    assert!(notice.contains("NO SUCH"), "{notice}");
    assert!(notice.contains("CORGY INIT"), "{notice}");

    let unknown_bank = CorgyVoice {
        bank: "missing-bank".to_string(),
        name: "MY LEAD".to_string(),
    };
    assert!(!has_voice(&unknown_bank, imported));

    // An imported bank named like the built-in key cannot shadow TakkaCorgy.
    let shadow = SavedCorgyBank {
        name: "corgy".to_string(),
        voices: vec![named_program("MY LEAD")],
    };
    let listed = banks(std::slice::from_ref(&shadow));
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].key, "user:corgy");
    let (identity, _) = resolve(
        Some(&CorgyVoice::takka("HOUSE ORG")),
        std::slice::from_ref(&shadow),
    );
    assert_eq!(identity, CorgyVoice::takka("HOUSE ORG"));

    let (no_want, patch) = resolve(None, imported);
    assert_eq!(no_want, CorgyVoice::takka("CORGY INIT"));
    assert_eq!(*patch, default_patch());
}

#[test]
fn a_saved_corgy_bank_round_trips_through_json() {
    let bank = SavedCorgyBank {
        name: "MY BANK".to_string(),
        voices: vec![
            named_program("MY LEAD"),
            corgy_patches::takka_first().to_packed(),
        ],
    };
    let json = serde_json::to_string(&bank).expect("serialises");
    let restored: SavedCorgyBank = serde_json::from_str(&json).expect("deserialises");
    assert_eq!(restored, bank);
}

#[test]
fn a_fresh_corgy_device_seeds_its_amp_env_from_corgy_init() {
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Corgy);
    assert_eq!(state.corgy_patch().expect("seeded").name, "CORGY INIT");
    assert_eq!(state.corgy_voice(), Some(CorgyVoice::takka("CORGY INIT")));
    assert_eq!(state.want_corgy_patch(), None);
    assert_eq!(
        state.amp_env(),
        corgy_patches::takka_first().amp_env(),
        "a fresh CORGY seeds the shared ADSR box from CORGY INIT's OSC1 VDA EG"
    );
    assert!(!fill_if_silent_with(&state, &[]));
    assert_eq!(state.amp_env(), corgy_patches::takka_first().amp_env());
    assert_eq!(state.corgy_voice(), Some(CorgyVoice::takka("CORGY INIT")));

    // A non-CORGY state is never filled by the CORGY bank resolver.
    let acid = SharedState::for_kind(DeviceKind::Acid);
    assert!(!fill_if_silent_with(&acid, &[]));
}

#[test]
fn resolving_a_wanted_corgy_voice_from_an_unmoved_state_seeds_its_amp_env() {
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Corgy);
    let want = CorgyVoice::takka("RAVE PIANO");
    let (_, patch) = resolve(Some(&want), &[]);
    assert_ne!(
        patch.amp_env(),
        state.amp_env(),
        "RAVE PIANO has its own envelope seed"
    );
    state.set_want_corgy_patch(Some(want.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.corgy_voice(), Some(want));
    assert_eq!(state.corgy_patch().expect("resolved").name, "RAVE PIANO");
    assert_eq!(
        state.amp_env(),
        patch.amp_env().clamped(),
        "an unmoved box takes the resolved preset's envelope seed"
    );
}

#[test]
fn filling_a_corgy_voice_preserves_a_moved_amp_env() {
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;
    use acid_core::adsr::AmpEnvSettings;

    let state = SharedState::for_kind(DeviceKind::Corgy);
    let moved = AmpEnvSettings {
        attack: 0.25,
        decay: 0.75,
        sustain: 0.4,
        release: 0.6,
    }
    .clamped();
    state.set_amp_env(moved);

    let want = CorgyVoice::takka("HOUSE ORG");
    state.set_want_corgy_patch(Some(want.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.corgy_voice(), Some(want));
    assert_eq!(state.corgy_patch().expect("resolved").name, "HOUSE ORG");
    assert_eq!(
        state.amp_env(),
        moved,
        "resolving a saved voice preserves the device's moved ADSR box"
    );
    assert!(!fill_if_silent_with(&state, &[]));

    // A missing voice falls back to `CORGY INIT`, keeps its want pending, and still preserves the moved box.
    let missing = CorgyVoice::takka("MISSING VOICE");
    state.set_want_corgy_patch(Some(missing.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.corgy_patch().expect("fallback").name, "CORGY INIT");
    assert_eq!(state.want_corgy_patch(), Some(missing));
    assert_eq!(state.amp_env(), moved);
    assert!(!fill_if_silent_with(&state, &[]));
}

#[test]
fn the_corgy_bank_fills_when_the_rate_arrives() {
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Corgy);
    assert!(
        state.corgy_bank().is_none(),
        "a fresh CORGY waits for the rate"
    );
    assert!(corgy_samples::fill_bank(&state, 48_000.0));
    let first = state.corgy_bank().expect("filled");
    assert!(
        !corgy_samples::fill_bank(&state, 48_000.0),
        "same rate is a no-op"
    );
    assert!(Arc::ptr_eq(&first, &state.corgy_bank().expect("held")));
    assert!(corgy_samples::fill_bank(&state, 44_100.0));
    let second = state.corgy_bank().expect("refilled");
    assert!(
        !Arc::ptr_eq(&first, &second),
        "a new rate compiles a new bank"
    );

    let acid = SharedState::for_kind(DeviceKind::Acid);
    assert!(!corgy_samples::fill_bank(&acid, 48_000.0));
    assert!(acid.corgy_bank().is_none());
}

fn all_data_dump(programs: &[PackedCorgyProgram]) -> Vec<u8> {
    const GLOBAL_LEN: usize = 861;
    const COMBI_LEN: usize = 124;
    const COMBIS: usize = 100;
    const ALL_DATA_LEN: usize = 43_559;
    let programs_offset = GLOBAL_LEN + COMBIS * COMBI_LEN;
    let mut raw = vec![0u8; ALL_DATA_LEN];
    for (index, program) in programs.iter().enumerate() {
        let start = programs_offset + index * PROGRAM_LEN;
        raw[start..start + PROGRAM_LEN].copy_from_slice(&program.0);
    }
    let mut out = vec![0xf0, 0x42, 0x30, 0x19, 0x50, 0x00, 0x00, 0x00];
    out.extend_from_slice(&pack(&raw));
    out.push(0xf7);
    out
}

#[test]
fn importing_a_corgy_syx_round_trips_program_all_program_and_all_data_dumps() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let lead = named_program("MY LEAD");
    let bass = raw_named(&[
        b'M', b'Y', b' ', b'B', b'A', b'S', b'S', b' ', b' ', b' ', 0x11, 0x22, 0x33,
    ]);

    let single = source_dir.path().join("my lead!.syx");
    std::fs::write(&single, encode_single(&lead)).unwrap();
    let first = acid_app::persist::import_corgy_sysex(data_dir.path(), &single)
        .expect("a 170-byte program dump imports");
    assert_eq!(first.name, "MY LEAD");
    assert_eq!(first.voices, vec![lead]);
    assert!(acid_app::persist::corgy_banks_dir(data_dir.path()).exists());
    assert_eq!(
        acid_app::persist::list_corgy_banks(data_dir.path()),
        vec![first.clone()]
    );
    assert_eq!(
        acid_app::persist::list_corgy_banks(data_dir.path())[0].voices[0],
        lead,
        "imported raw program bytes are preserved"
    );

    // A taken bank name lands beside the first and never overwrites it.
    let second = acid_app::persist::import_corgy_sysex(data_dir.path(), &single)
        .expect("a taken name lands beside it");
    assert_eq!(second.name, "MY LEAD 2");
    let listed = acid_app::persist::list_corgy_banks(data_dir.path());
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], first);
    assert_eq!(listed[1], second);

    // A concatenated sequence of single-program messages lands in one bank in order.
    let mut concat = encode_single(&lead).to_vec();
    concat.extend_from_slice(&encode_single(&bass));
    let concat_path = source_dir.path().join("Two Voices.syx");
    std::fs::write(&concat_path, &concat).unwrap();
    let two = acid_app::persist::import_corgy_sysex(data_dir.path(), &concat_path)
        .expect("concatenated messages import");
    assert_eq!(two.name, "TWO VOICES");
    assert_eq!(two.voices, vec![lead, bass]);

    // An all-program dump (0x4C) always carries 100 programs.
    let all_path = source_dir.path().join("AllProgram.syx");
    std::fs::write(&all_path, encode_all(&[lead, bass])).unwrap();
    let all = acid_app::persist::import_corgy_sysex(data_dir.path(), &all_path)
        .expect("a 0x4C dump imports");
    assert_eq!(all.voices.len(), 100);
    assert_eq!(&all.voices[..2], &[lead, bass]);

    // A synthetic standard-layout all-data dump (0x50) extracts its 100 programs.
    let data_path = source_dir.path().join("AllData.syx");
    std::fs::write(&data_path, all_data_dump(&[bass, lead])).unwrap();
    let data = acid_app::persist::import_corgy_sysex(data_dir.path(), &data_path)
        .expect("a 0x50 dump imports");
    assert_eq!(data.voices.len(), 100);
    assert_eq!(&data.voices[..2], &[bass, lead]);
}

#[test]
fn a_foreign_or_malformed_corgy_syx_is_rejected_and_writes_nothing() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let program = named_program("MY LEAD");
    let good = encode_single(&program);

    assert!(matches!(
        acid_app::persist::import_corgy_sysex(
            data_dir.path(),
            &source_dir.path().join("missing.syx")
        ),
        Err(acid_app::persist::CorgyImportError::Read(_))
    ));

    // Roland (0x41) and Yamaha (0x43) headers are rejected, never cross-parsed.
    for (name, manufacturer) in [("roland", 0x41u8), ("yamaha", 0x43u8)] {
        let mut foreign = good;
        foreign[1] = manufacturer;
        let source = source_dir.path().join(format!("{name}.syx"));
        std::fs::write(&source, foreign).unwrap();
        assert!(
            matches!(
                acid_app::persist::import_corgy_sysex(data_dir.path(), &source),
                Err(acid_app::persist::CorgyImportError::Parsed(
                    acid_core::corgy::SysexError::WrongManufacturer
                ))
            ),
            "{name} is rejected as a foreign manufacturer"
        );
    }

    let mut wrong_family = good;
    wrong_family[3] = 0x18;
    let mut wrong_function = good;
    wrong_function[4] = 0x10;
    let mut bad_packing = good;
    bad_packing[5] = 0x80;
    let truncated = &good[..100];
    for (name, bytes) in [
        ("family", wrong_family.to_vec()),
        ("function", wrong_function.to_vec()),
        ("packing", bad_packing.to_vec()),
        ("truncated", truncated.to_vec()),
        ("broken", vec![0x01, 0x02, 0x03, 0x04]),
    ] {
        let source = source_dir.path().join(format!("{name}.syx"));
        std::fs::write(&source, bytes).unwrap();
        assert!(
            matches!(
                acid_app::persist::import_corgy_sysex(data_dir.path(), &source),
                Err(acid_app::persist::CorgyImportError::Parsed(_))
            ),
            "{name} is rejected"
        );
    }

    assert!(acid_app::persist::list_corgy_banks(data_dir.path()).is_empty());
    assert!(
        !acid_app::persist::corgy_banks_dir(data_dir.path())
            .read_dir()
            .is_ok_and(|mut dir| dir.next().is_some())
    );
}

#[test]
fn corgy_imports_list_by_name_and_name_voices_from_their_program_bytes() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let mut body = named_program("MY LEAD");
    body.0[100] = 0x5a;
    body.0[142] = 0xa5;
    let programs = vec![body, raw_named(b"          "), raw_named(b"MY LEAD   ")];
    let mut concat = Vec::new();
    for program in &programs {
        concat.extend_from_slice(&encode_single(program));
    }

    for stem in ["Zeta", "Alpha"] {
        let source = source_dir.path().join(format!("{stem}.syx"));
        std::fs::write(&source, &concat).unwrap();
        acid_app::persist::import_corgy_sysex(data_dir.path(), &source).expect("imports");
    }
    let listed = acid_app::persist::list_corgy_banks(data_dir.path());
    let names: Vec<&str> = listed.iter().map(|bank| bank.name.as_str()).collect();
    assert_eq!(names, ["ALPHA", "ZETA"]);

    let imported = std::slice::from_ref(&listed[0]);
    let want = CorgyVoice {
        bank: "user:ALPHA".to_string(),
        name: "MY LEAD".to_string(),
    };
    assert!(has_voice(&want, imported));
    let (identity, patch) = resolve(Some(&want), imported);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "MY LEAD");
    assert_eq!(
        patch.to_packed(),
        programs[0],
        "raw program bytes round-trip untouched"
    );

    let listed_card = banks(&listed);
    assert_eq!(listed_card.len(), 3);
    assert_eq!(listed_card[1].key, "user:ALPHA");
    assert_eq!(
        listed_card[1].voices,
        vec![
            "MY LEAD".to_string(),
            "VOICE 02".to_string(),
            "MY LEAD 2".to_string()
        ]
    );
    assert_eq!(listed_card[2].key, "user:ZETA");

    let deduped = CorgyVoice {
        bank: "user:ALPHA".to_string(),
        name: "MY LEAD 2".to_string(),
    };
    let (identity, patch) = resolve(Some(&deduped), imported);
    assert_eq!(identity, deduped);
    assert_eq!(patch.to_packed(), programs[2]);
}
