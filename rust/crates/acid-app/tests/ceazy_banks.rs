//! The CEAZY bank catalogue: the self-authored starter bank, the ten bundled
//! SynthLib banks, imported banks, identity and resolution.

use acid_app::ceazy_banks::{
    CEAZY_BANK, CeazyVoice, TAKKA_TITLE, banks, has_voice, imported_voice_name,
    missing_notice_with, resolve, takka_bank,
};
use acid_app::ceazy_patches;
use acid_app::persist::SavedCeazyBank;
use acid_core::ceazy::{default_patch, encode_bank, encode_single_voice, parse_sysex};
use std::collections::BTreeSet;

const BUILT_INS: [(&str, &str, &[u8], &str, usize); 10] = [
    (
        "bass",
        "Bass",
        include_bytes!("../ceazy_banks/bass.syx"),
        include_str!("../ceazy_banks/bass.names"),
        70,
    ),
    (
        "lead",
        "Lead",
        include_bytes!("../ceazy_banks/lead.syx"),
        include_str!("../ceazy_banks/lead.names"),
        22,
    ),
    (
        "organ",
        "Organ",
        include_bytes!("../ceazy_banks/organ.syx"),
        include_str!("../ceazy_banks/organ.names"),
        3,
    ),
    (
        "keys-pluck",
        "Keys & Pluck",
        include_bytes!("../ceazy_banks/keys-pluck.syx"),
        include_str!("../ceazy_banks/keys-pluck.names"),
        10,
    ),
    (
        "bells-mallets",
        "Bells & Mallets",
        include_bytes!("../ceazy_banks/bells-mallets.syx"),
        include_str!("../ceazy_banks/bells-mallets.names"),
        10,
    ),
    (
        "pads-strings",
        "Pads & Strings",
        include_bytes!("../ceazy_banks/pads-strings.syx"),
        include_str!("../ceazy_banks/pads-strings.names"),
        11,
    ),
    (
        "brass-horns",
        "Brass & Horns",
        include_bytes!("../ceazy_banks/brass-horns.syx"),
        include_str!("../ceazy_banks/brass-horns.names"),
        2,
    ),
    (
        "drums-percussion",
        "Drums & Percussion",
        include_bytes!("../ceazy_banks/drums-percussion.syx"),
        include_str!("../ceazy_banks/drums-percussion.names"),
        39,
    ),
    (
        "sound-fx",
        "Sound FX",
        include_bytes!("../ceazy_banks/sound-fx.syx"),
        include_str!("../ceazy_banks/sound-fx.names"),
        55,
    ),
    (
        "user-misc",
        "User & Misc",
        include_bytes!("../ceazy_banks/user-misc.syx"),
        include_str!("../ceazy_banks/user-misc.names"),
        10,
    ),
];

fn imported_bank(name: &str, voices: &[&str]) -> SavedCeazyBank {
    SavedCeazyBank {
        name: name.to_string(),
        voices: voices
            .iter()
            .map(|voice| ceazy_patches::takka_voice(voice).unwrap().to_packed())
            .collect(),
    }
}

#[test]
fn the_starter_bank_is_first_and_the_ten_synthlib_banks_follow() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), 11);
    let starter = takka_bank();
    assert_eq!(starter, listed[0]);
    assert_eq!(starter.key, CEAZY_BANK);
    assert_eq!(starter.key, "ceazy");
    assert_eq!(starter.title, TAKKA_TITLE);
    assert_eq!(starter.title, "TakkaCeazy");
    assert_eq!(starter.voices.len(), ceazy_patches::CEAZY_COUNT);
    assert_eq!(starter.voices.len(), 32);
    assert_eq!(starter.voices[0], "CEAZY INIT");

    for (index, (key, title, _bytes, names, count)) in BUILT_INS.into_iter().enumerate() {
        let bank = &listed[index + 1];
        assert_eq!(bank.key, key);
        assert_eq!(bank.title, title);
        assert_eq!(bank.voices.len(), count, "{}", bank.key);
        let expected: Vec<String> = names.lines().map(String::from).collect();
        assert_eq!(bank.voices, expected, "{} names", bank.key);
        assert_eq!(bank.voices.len(), expected.len(), "{} count", bank.key);
        for name in &bank.voices {
            assert!(!name.is_empty(), "{} has an empty voice name", bank.key);
            assert!(
                name.bytes().all(|b| (0x20..=0x7e).contains(&b)),
                "{}/{} is not ASCII",
                bank.key,
                name
            );
        }
    }
}

#[test]
fn every_synthlib_voice_parses_and_round_trips_its_raw_bytes() {
    let mut total = 0;
    for (key, _title, bytes, names, count) in BUILT_INS {
        let parsed = parse_sysex(bytes).unwrap_or_else(|error| panic!("{key}: {error}"));
        assert_eq!(parsed.voices.len(), count, "{key}");
        assert_eq!(bytes.len(), count * 264, "{key}");
        let names: Vec<String> = names.lines().map(String::from).collect();
        assert_eq!(names.len(), parsed.voices.len(), "{key}");
        for (index, voice) in parsed.voices.iter().enumerate() {
            let raw = &bytes[index * 264..(index + 1) * 264];
            assert_eq!(
                parse_sysex(raw).expect("single message parses").voices,
                vec![*voice],
                "{key} voice {index}"
            );
            // The prepared banks carry two source downloads at their original program slot
            // byte; canonical encoding writes 0x60 there and keeps every other byte and all
            // 128 logical voice bytes identical.
            let message = encode_single_voice(voice);
            assert_eq!(&message[..6], &raw[..6], "{key} voice {index} header");
            assert_eq!(message[6], 0x60, "{key} voice {index} program slot");
            assert_eq!(&message[7..], &raw[7..], "{key} voice {index} body");

            let want = CeazyVoice {
                bank: key.to_string(),
                name: names[index].clone(),
            };
            assert!(has_voice(&want, &[]), "{key}/{index}");
            let (identity, patch) = resolve(Some(&want), &[]);
            assert_eq!(identity, want);
            assert_eq!(patch.name, names[index]);
            assert_eq!(patch.to_packed(), *voice, "{key}/{index}");
        }
        total += parsed.voices.len();
    }
    assert_eq!(total, 232);
}

#[test]
fn metal_bass_1_is_in_the_bass_bank() {
    let names: Vec<&str> = BUILT_INS[0].3.lines().collect();
    assert!(names.contains(&"METAL BASS 1"));
    let want = CeazyVoice {
        bank: "bass".to_string(),
        name: "METAL BASS 1".to_string(),
    };
    assert!(has_voice(&want, &[]));
    let (identity, patch) = resolve(Some(&want), &[]);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "METAL BASS 1");
    assert_ne!(*patch, default_patch());
}

#[test]
fn metal_bass_1_releases_to_silence_after_note_off() {
    let want = CeazyVoice {
        bank: "bass".to_string(),
        name: "METAL BASS 1".to_string(),
    };
    let (_, patch) = resolve(Some(&want), &[]);
    let mut machine = acid_core::ceazy::Ceazy::new(48_000.0, patch);
    machine.note_on(57, 0.9);
    let mut held = vec![0.0f32; 4_800];
    machine.render(&mut held);
    assert!(held.iter().any(|x| x.abs() > 0.01), "held note sounds");
    assert_eq!(machine.sounding(), 1);
    machine.note_off(57);
    let mut released = vec![0.0f32; 48_000];
    machine.render(&mut released);
    assert_eq!(
        machine.sounding(),
        0,
        "METAL BASS 1's non-zero end level must release to silence"
    );
    let tail_peak = released[released.len() - 2_400..]
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    assert!(
        tail_peak < 1e-3,
        "released tail is silent, peak {tail_peak}"
    );
}

#[test]
fn the_starter_bank_shares_no_bytes_with_the_synthlib_banks() {
    let starter: BTreeSet<[u8; 128]> = ceazy_patches::takka_names()
        .into_iter()
        .map(|name| ceazy_patches::takka_voice(name).unwrap().to_packed().0)
        .collect();
    assert_eq!(starter.len(), ceazy_patches::CEAZY_COUNT);
    for (key, _title, bytes, _names, _count) in BUILT_INS {
        let parsed = parse_sysex(bytes).expect("bundled bank parses");
        for (index, voice) in parsed.voices.iter().enumerate() {
            assert!(
                !starter.contains(&voice.0),
                "{key}/{index} duplicates a TakkaCeazy voice"
            );
        }
    }
}

#[test]
fn a_self_authored_voice_resolves_to_a_non_default_patch() {
    let want = CeazyVoice::takka("RAVE ORGAN");
    assert!(has_voice(&want, &[]));
    let (identity, patch) = resolve(Some(&want), &[]);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "RAVE ORGAN");
    assert_eq!(*patch, ceazy_patches::takka_voice("RAVE ORGAN").unwrap());
    assert_ne!(*patch, default_patch());
    assert!(missing_notice_with(&want, &[]).is_none());
}

#[test]
fn unknown_voice_or_bank_falls_back_to_ceazy_init_with_a_notice() {
    let fallback = CeazyVoice::takka(ceazy_patches::takka_first_name());
    assert_eq!(fallback, CeazyVoice::takka("CEAZY INIT"));
    for wrong in [
        CeazyVoice::takka("MISSING VOICE"),
        CeazyVoice {
            bank: "bass".to_string(),
            name: "NO SUCH VOICE".to_string(),
        },
        CeazyVoice {
            bank: "rom1a".to_string(),
            name: "PIANO 1".to_string(),
        },
    ] {
        assert!(!has_voice(&wrong, &[]), "{wrong:?}");
        let (identity, patch) = resolve(Some(&wrong), &[]);
        assert_eq!(identity, fallback);
        assert_eq!(*patch, default_patch());
        let notice = missing_notice_with(&wrong, &[]).expect("notice");
        assert!(notice.contains(&wrong.name), "{notice}");
        assert!(notice.contains("CEAZY INIT"), "{notice}");
    }
    assert!(missing_notice_with(&fallback, &[]).is_none());
    let (no_want, patch) = resolve(None, &[]);
    assert_eq!(no_want, fallback);
    assert_eq!(*patch, default_patch());
}

#[test]
fn imported_banks_follow_the_builtins_and_resolve_by_position() {
    let bank = imported_bank("MY BANK", &["RAVE ORGAN", "GLASS EP"]);
    let imported = std::slice::from_ref(&bank);
    let listed = banks(imported);
    assert_eq!(listed.len(), 12);
    assert_eq!(listed[11].key, "user:MY BANK");
    assert_eq!(listed[11].title, "MY BANK");
    assert_eq!(listed[11].voices, vec!["VOICE 01", "VOICE 02"]);
    assert_eq!(imported_voice_name(0), "VOICE 01");
    assert_eq!(imported_voice_name(9), "VOICE 10");

    let want = CeazyVoice {
        bank: "user:MY BANK".to_string(),
        name: "VOICE 02".to_string(),
    };
    assert!(has_voice(&want, imported));
    let (identity, patch) = resolve(Some(&want), imported);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "VOICE 02");
    assert_eq!(
        patch.to_packed(),
        ceazy_patches::takka_voice("GLASS EP").unwrap().to_packed()
    );

    // An imported bank named after the built-in key is still a user bank and cannot shadow it.
    let shadow = imported_bank("ceazy", &["RAVE ORGAN"]);
    let listed = banks(std::slice::from_ref(&shadow));
    assert_eq!(listed[11].key, "user:ceazy");
    let starter = CeazyVoice::takka("RAVE ORGAN");
    let (identity, patch) = resolve(Some(&starter), &[shadow]);
    assert_eq!(identity, starter);
    assert_eq!(patch.name, "RAVE ORGAN");

    let missing_user = CeazyVoice {
        bank: "user:MISSING".to_string(),
        name: "VOICE 01".to_string(),
    };
    assert!(!has_voice(&missing_user, &[]));
    let wrong_name = CeazyVoice {
        bank: "user:MY BANK".to_string(),
        name: "RAVE ORGAN".to_string(),
    };
    assert!(!has_voice(&wrong_name, imported));
}

#[test]
fn a_saved_ceazy_bank_round_trips_through_json() {
    let bank = imported_bank("MY BANK", &["RAVE ORGAN", "GLASS EP"]);
    let json = serde_json::to_string(&bank).expect("serialises");
    let restored: SavedCeazyBank = serde_json::from_str(&json).expect("deserialises");
    assert_eq!(restored, bank);
}

#[test]
fn the_bank_module_states_its_provenance() {
    let source = include_str!("../src/ceazy_banks.rs");
    for needle in [
        "original data authored for takka-acid",
        "SynthLib",
        "ceazy_banks/CREDITS.md",
        "documented exception",
        "not CC0",
        "VOICE 01",
    ] {
        assert!(
            source.contains(needle),
            "missing provenance phrase: {needle}"
        );
    }
}

#[test]
fn the_credit_file_records_the_synthlib_provenance_and_exception() {
    let credits = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/ceazy_banks/CREDITS.md"
    ))
    .expect("CREDITS.md exists");
    for needle in [
        "SynthLib",
        "https://synthlib.com/brands/casio/instruments/casio-cz",
        "project owner's direction",
        "documented",
        "exception",
        "CC0",
        "232",
        "Neutrikk",
        "METAL BASS 1",
        "bass.syx",
        "lead.syx",
        "organ.syx",
        "keys-pluck.syx",
        "bells-mallets.syx",
        "pads-strings.syx",
        "brass-horns.syx",
        "drums-percussion.syx",
        "sound-fx.syx",
        "user-misc.syx",
    ] {
        assert!(credits.contains(needle), "CREDITS.md missing {needle}");
    }
}

#[test]
fn a_fresh_ceazy_device_seeds_its_amp_env_from_ceazy_init() {
    use acid_app::ceazy_banks::fill_if_silent_with;
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Ceazy);
    assert_eq!(state.ceazy_patch().expect("seeded").name, "CEAZY INIT");
    assert_eq!(state.ceazy_voice(), Some(CeazyVoice::takka("CEAZY INIT")));
    assert_eq!(state.want_ceazy_patch(), None);
    assert_eq!(
        state.amp_env(),
        ceazy_patches::takka_first().amp_env(),
        "a fresh CEAZY seeds the shared ADSR box from CEAZY INIT's line-1 DCA projection"
    );
    assert!(!fill_if_silent_with(&state, &[]));
    assert_eq!(state.amp_env(), ceazy_patches::takka_first().amp_env());
    assert_eq!(state.ceazy_voice(), Some(CeazyVoice::takka("CEAZY INIT")));
}

#[test]
fn picking_a_ceazy_voice_seeds_the_amp_env_from_that_voice() {
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Ceazy);
    let want = CeazyVoice::takka("RAVE ORGAN");
    let (identity, patch) = resolve(Some(&want), &[]);
    let expected = patch.amp_env();
    assert_ne!(expected, state.amp_env(), "RAVE ORGAN has its own seed");
    state.set_ceazy_patch(patch, identity);
    assert_eq!(state.ceazy_voice(), Some(want));
    assert_eq!(state.amp_env(), expected);
}

#[test]
fn resolving_a_wanted_ceazy_voice_from_an_unmoved_state_seeds_its_amp_env() {
    use acid_app::ceazy_banks::fill_if_silent_with;
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;

    let state = SharedState::for_kind(DeviceKind::Ceazy);
    let want = CeazyVoice::takka("RAVE ORGAN");
    let (_, patch) = resolve(Some(&want), &[]);
    assert_ne!(
        patch.amp_env(),
        state.amp_env(),
        "RAVE ORGAN has its own envelope seed"
    );
    state.set_want_ceazy_patch(Some(want.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.ceazy_voice(), Some(want));
    assert_eq!(state.ceazy_patch().expect("resolved").name, "RAVE ORGAN");
    assert_eq!(
        state.amp_env(),
        patch.amp_env().clamped(),
        "an unmoved box takes the resolved preset's envelope seed"
    );
}

#[test]
fn filling_a_ceazy_voice_preserves_a_moved_amp_env() {
    use acid_app::ceazy_banks::fill_if_silent_with;
    use acid_app::device::DeviceKind;
    use acid_app::state::SharedState;
    use acid_core::adsr::AmpEnvSettings;

    let state = SharedState::for_kind(DeviceKind::Ceazy);
    let moved = AmpEnvSettings {
        attack: 0.25,
        decay: 0.75,
        sustain: 0.4,
        release: 0.6,
    }
    .clamped();
    state.set_amp_env(moved);

    let want = CeazyVoice::takka("RAVE ORGAN");
    state.set_want_ceazy_patch(Some(want.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.ceazy_voice(), Some(want));
    assert_eq!(state.ceazy_patch().expect("resolved").name, "RAVE ORGAN");
    assert_eq!(
        state.amp_env(),
        moved,
        "resolving a saved voice preserves the device's moved ADSR box"
    );
    assert!(!fill_if_silent_with(&state, &[]));

    // A missing voice falls back to `CEAZY INIT`, keeps its want pending, and still preserves the moved box.
    let missing = CeazyVoice::takka("MISSING VOICE");
    state.set_want_ceazy_patch(Some(missing.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.ceazy_patch().expect("fallback").name, "CEAZY INIT");
    assert_eq!(state.want_ceazy_patch(), Some(missing));
    assert_eq!(state.amp_env(), moved);
    assert!(!fill_if_silent_with(&state, &[]));
}

fn to_263(message: &[u8; 264]) -> Vec<u8> {
    let mut out = Vec::with_capacity(263);
    out.extend_from_slice(&message[..5]);
    out.push(0x30);
    out.extend_from_slice(&message[7..263]);
    out.push(0xF7);
    assert_eq!(out.len(), 263);
    out
}

#[test]
fn importing_a_ceazy_syx_round_trips_single_263_and_concatenated_banks() {
    let voice = ceazy_patches::takka_voice("RAVE ORGAN")
        .unwrap()
        .to_packed();
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();

    let single = source_dir.path().join("my lead!.syx");
    std::fs::write(&single, encode_single_voice(&voice)).unwrap();
    let first = acid_app::persist::import_ceazy_sysex(data_dir.path(), &single)
        .expect("a 264-byte single dump imports");
    assert_eq!(first.name, "MY LEAD");
    assert_eq!(first.voices, vec![voice]);
    assert!(acid_app::persist::ceazy_banks_dir(data_dir.path()).exists());
    assert_eq!(
        acid_app::persist::list_ceazy_banks(data_dir.path()),
        vec![first.clone()]
    );

    let second = acid_app::persist::import_ceazy_sysex(data_dir.path(), &single)
        .expect("a taken name lands beside it");
    assert_eq!(second.name, "MY LEAD 2");
    assert_eq!(second.voices, vec![voice]);
    assert_eq!(
        acid_app::persist::list_ceazy_banks(data_dir.path()).len(),
        2
    );

    // A 263-byte dump-from-CZ message carries the same voice.
    let from_cz = source_dir.path().join("FromCz.syx");
    std::fs::write(&from_cz, to_263(&encode_single_voice(&voice))).unwrap();
    let third = acid_app::persist::import_ceazy_sysex(data_dir.path(), &from_cz)
        .expect("a 263-byte dump imports");
    assert_eq!(third.name, "FROMCZ");
    assert_eq!(third.voices, vec![voice]);

    // Concatenated single-voice messages land in one bank in order.
    let voices: Vec<_> = ["RAVE ORGAN", "GLASS EP", "SUB BASS"]
        .into_iter()
        .map(|name| ceazy_patches::takka_voice(name).unwrap().to_packed())
        .collect();
    let bank_path = source_dir.path().join("MyBank.syx");
    std::fs::write(&bank_path, encode_bank(&voices)).unwrap();
    let bank = acid_app::persist::import_ceazy_sysex(data_dir.path(), &bank_path)
        .expect("a concatenated bank imports");
    assert_eq!(bank.name, "MYBANK");
    assert_eq!(bank.voices, voices);
    assert_eq!(
        acid_app::persist::list_ceazy_banks(data_dir.path()).len(),
        4
    );
}

#[test]
fn ceazy_imports_list_by_name_and_resolve_voice_positions() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let voices: Vec<_> = ["RAVE ORGAN", "SUB BASS"]
        .into_iter()
        .map(|name| ceazy_patches::takka_voice(name).unwrap().to_packed())
        .collect();

    for stem in ["Zeta", "Alpha"] {
        let source = source_dir.path().join(format!("{stem}.syx"));
        std::fs::write(&source, encode_bank(&voices)).unwrap();
        acid_app::persist::import_ceazy_sysex(data_dir.path(), &source).expect("imports");
    }
    let listed = acid_app::persist::list_ceazy_banks(data_dir.path());
    let names: Vec<&str> = listed.iter().map(|bank| bank.name.as_str()).collect();
    assert_eq!(names, ["ALPHA", "ZETA"]);

    let imported = std::slice::from_ref(&listed[0]);
    let want = CeazyVoice {
        bank: "user:ALPHA".to_string(),
        name: "VOICE 02".to_string(),
    };
    assert!(has_voice(&want, imported));
    let (identity, patch) = resolve(Some(&want), imported);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "VOICE 02");
    assert_eq!(patch.to_packed(), voices[1]);

    let listed_card = banks(&listed);
    assert_eq!(listed_card.len(), 13);
    assert_eq!(listed_card[11].key, "user:ALPHA");
    assert_eq!(listed_card[11].voices, vec!["VOICE 01", "VOICE 02"]);
    assert_eq!(listed_card[12].key, "user:ZETA");
}

#[test]
fn a_foreign_or_malformed_ceazy_syx_reports_an_error_and_writes_nothing() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();

    // Roland (0x41) and Yamaha (0x43) headers are rejected, never cross-parsed.
    let good = encode_single_voice(&ceazy_patches::takka_first().to_packed());
    for (name, manufacturer) in [("roland", 0x41u8), ("yamaha", 0x43u8)] {
        let mut foreign = good;
        foreign[1] = manufacturer;
        let source = source_dir.path().join(format!("{name}.syx"));
        std::fs::write(&source, foreign).unwrap();
        assert!(
            matches!(
                acid_app::persist::import_ceazy_sysex(data_dir.path(), &source),
                Err(acid_app::persist::CeazyImportError::Parsed(
                    acid_core::ceazy::SysexError::WrongManufacturer
                ))
            ),
            "{name} is rejected as a foreign manufacturer"
        );
    }

    let truncated = source_dir.path().join("truncated.syx");
    std::fs::write(&truncated, &good[..263]).unwrap();
    assert!(
        acid_app::persist::import_ceazy_sysex(data_dir.path(), &truncated).is_err(),
        "a truncated message is rejected"
    );

    let broken = source_dir.path().join("broken.syx");
    std::fs::write(&broken, [0x01, 0x02, 0x03, 0x04]).unwrap();
    assert!(acid_app::persist::import_ceazy_sysex(data_dir.path(), &broken).is_err());

    assert!(acid_app::persist::list_ceazy_banks(data_dir.path()).is_empty());
    assert!(
        !acid_app::persist::ceazy_banks_dir(data_dir.path())
            .read_dir()
            .is_ok_and(|mut dir| dir.next().is_some())
    );
}
