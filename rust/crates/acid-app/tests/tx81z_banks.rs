//! The TX81Z bank catalogue: the self-authored starter bank, the four bundled factory banks,
//! imported banks, identity and resolution.

use acid_app::device::DeviceKind;
use acid_app::persist::SavedTx81zBank;
use acid_app::state::SharedState;
use acid_app::tx81z_banks::{
    TAKKA_TITLE, TX81Z_BANK, Tx81zVoice, banks, fill_if_silent_with, has_voice,
    missing_notice_with, resolve, takka_bank,
};
use acid_app::tx81z_patches;
use acid_core::tx81z::default_patch;

fn imported_bank(name: &str, voices: &[&str]) -> SavedTx81zBank {
    SavedTx81zBank {
        name: name.to_string(),
        voices: voices
            .iter()
            .map(|voice| tx81z_patches::takka_voice(voice).unwrap().to_packed())
            .collect(),
    }
}

#[test]
fn the_starter_bank_is_first_and_the_factory_banks_follow() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), 5);
    let starter = takka_bank();
    assert_eq!(starter, listed[0]);
    assert_eq!(starter.key, TX81Z_BANK);
    assert_eq!(starter.title, TAKKA_TITLE);
    assert_eq!(starter.voices.len(), tx81z_patches::TX81Z_COUNT);
    assert_eq!(starter.voices[0], "TX81Z INIT");
    let expected = [
        ("factory-a", "Factory A", "GrandPiano", "Squeezebox"),
        ("factory-b", "Factory B", "Trumpet81Z", "BreathOrgn"),
        ("factory-c", "Factory C", "NylonGuit", "DigiAnnie"),
        ("factory-d", "Factory D", "BaadBreath", "Efem Toms"),
    ];
    for (index, (key, title, first, last)) in expected.into_iter().enumerate() {
        let bank = &listed[index + 1];
        assert_eq!(bank.key, key);
        assert_eq!(bank.title, title);
        assert_eq!(bank.voices.len(), 32);
        assert_eq!(bank.voices[0], first);
        assert_eq!(bank.voices[31], last);
    }
    for bank in &listed {
        for name in &bank.voices {
            assert!(!name.is_empty(), "{} has an empty voice name", bank.key);
            assert!(
                name.len() <= 10,
                "{}/{} exceeds a TX81Z name",
                bank.key,
                name
            );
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
fn a_self_authored_voice_resolves_to_a_non_default_patch() {
    let want = Tx81zVoice::takka("LATE BASS");
    assert!(has_voice(&want, &[]));
    let (identity, patch) = resolve(Some(&want), &[]);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "LATE BASS");
    assert_eq!(*patch, tx81z_patches::takka_voice("LATE BASS").unwrap());
    assert_ne!(*patch, default_patch());
    assert!(missing_notice_with(&want, &[]).is_none());
}

#[test]
fn a_factory_voice_resolves_by_its_inline_vmem_name() {
    let want = Tx81zVoice {
        bank: "factory-d".to_string(),
        name: "Bass Drum".to_string(),
    };
    assert!(has_voice(&want, &[]));
    let (identity, patch) = resolve(Some(&want), &[]);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "Bass Drum");
    assert_ne!(*patch, default_patch());
    assert_eq!(
        acid_core::tx81z::Tx81zPatch::from_packed(&patch.to_packed()).name,
        "Bass Drum"
    );
}

#[test]
fn unknown_voice_or_bank_falls_back_to_tx81z_init_with_a_notice() {
    let fallback = Tx81zVoice::takka(tx81z_patches::takka_first_name());
    for wrong in [
        Tx81zVoice::takka("MISSING VOICE"),
        Tx81zVoice {
            bank: "factory-d".to_string(),
            name: "NO SUCH VOICE".to_string(),
        },
        Tx81zVoice {
            bank: "rom1a".to_string(),
            name: "PIANO   1".to_string(),
        },
    ] {
        assert!(!has_voice(&wrong, &[]), "{wrong:?}");
        let (identity, patch) = resolve(Some(&wrong), &[]);
        assert_eq!(identity, fallback);
        assert_eq!(*patch, default_patch());
        let notice = missing_notice_with(&wrong, &[]).expect("notice");
        assert!(notice.contains(&wrong.name), "{notice}");
        assert!(notice.contains("TX81Z INIT"), "{notice}");
    }
    assert!(missing_notice_with(&fallback, &[]).is_none());
    let (no_want, patch) = resolve(None, &[]);
    assert_eq!(no_want, fallback);
    assert_eq!(*patch, default_patch());
}

#[test]
fn imported_banks_follow_the_builtins_and_use_user_keys() {
    let bank = imported_bank("MY BANK", &["GLASS EP", "DIGI PLUCK"]);
    let listed = banks(std::slice::from_ref(&bank));
    assert_eq!(listed.len(), 6);
    assert_eq!(listed[5].key, "user:MY BANK");
    assert_eq!(listed[5].title, "MY BANK");
    assert_eq!(listed[5].voices, vec!["GLASS EP", "DIGI PLUCK"]);

    let imported = std::slice::from_ref(&bank);
    let want = Tx81zVoice {
        bank: "user:MY BANK".to_string(),
        name: "DIGI PLUCK".to_string(),
    };
    assert!(has_voice(&want, imported));
    let (identity, patch) = resolve(Some(&want), imported);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "DIGI PLUCK");
    assert_eq!(*patch, tx81z_patches::takka_voice("DIGI PLUCK").unwrap());

    // An imported bank whose name matches a built-in key is still a user bank and cannot shadow it.
    let shadow = imported_bank("factory", &["GLASS EP"]);
    let listed = banks(&[shadow]);
    assert_eq!(listed[5].key, "user:factory");
    let factory = Tx81zVoice {
        bank: "factory-d".to_string(),
        name: "BaadBreath".to_string(),
    };
    let (identity, patch) = resolve(Some(&factory), &[]);
    assert_eq!(identity, factory);
    assert_eq!(patch.name, "BaadBreath");

    let missing_user = Tx81zVoice {
        bank: "user:MISSING".to_string(),
        name: "VOICE 01".to_string(),
    };
    assert!(!has_voice(&missing_user, &[]));
}

#[test]
fn filling_a_default_tx81z_voice_leaves_no_pending_want() {
    let state = SharedState::for_kind(DeviceKind::Tx81z);
    assert_eq!(state.want_tx81z_patch(), None);
    assert!(!fill_if_silent_with(&state, &[]));
    assert_eq!(state.tx81z_voice(), Some(Tx81zVoice::takka("TX81Z INIT")));
    assert_eq!(state.want_tx81z_patch(), None);
    assert!(!fill_if_silent_with(&state, &[]));
}

#[test]
fn filling_a_tx81z_voice_sets_its_algorithm_and_preserves_a_saved_algo() {
    let state = SharedState::for_kind(DeviceKind::Tx81z);
    let wire = Tx81zVoice::takka("WIRE LEAD");
    state.set_want_tx81z_patch(Some(wire.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.tx81z_voice(), Some(wire));
    assert_eq!(state.tx81z_patch().unwrap().name, "WIRE LEAD");
    assert_eq!(
        state.tx81z_algo(),
        tx81z_patches::takka_voice("WIRE LEAD").unwrap().algorithm
    );
    assert!(!fill_if_silent_with(&state, &[]));

    // A saved ALGO override survives resolving a bank-qualified voice.
    state.set_tx81z_algo(2);
    state.mark_tx81z_algo_saved();
    state.set_want_tx81z_patch(Some(Tx81zVoice::takka("DIGI PLUCK")));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.tx81z_patch().unwrap().name, "DIGI PLUCK");
    assert_eq!(state.tx81z_algo(), 2);

    // A missing voice falls back to the first voice and its want stays pending.
    let missing = Tx81zVoice::takka("MISSING VOICE");
    state.set_want_tx81z_patch(Some(missing.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.tx81z_patch().unwrap().name, "TX81Z INIT");
    assert_eq!(state.want_tx81z_patch(), Some(missing));
    assert!(!fill_if_silent_with(&state, &[]));
}

#[test]
fn importing_a_tx81z_syx_bank_writes_a_unique_bank_and_resolves_its_voice() {
    let mut voices = [default_patch().to_packed(); 32];
    voices[0] = tx81z_patches::takka_voice("GLASS EP").unwrap().to_packed();
    voices[1] = tx81z_patches::takka_voice("DIGI PLUCK")
        .unwrap()
        .to_packed();
    let source_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("MyTx.syx");
    std::fs::write(&source, acid_core::tx81z::encode_bank(&voices)).unwrap();
    let data_dir = tempfile::tempdir().unwrap();

    let first =
        acid_app::persist::import_tx81z_sysex(data_dir.path(), &source).expect("a bank imports");
    assert_eq!(first.voices.len(), 32);
    assert_eq!(first.voices[0], voices[0]);
    assert_eq!(first.voices[1], voices[1]);
    assert!(!first.name.is_empty());
    let listed = acid_app::persist::list_tx81z_banks(data_dir.path());
    assert_eq!(listed, vec![first.clone()]);

    let second = acid_app::persist::import_tx81z_sysex(data_dir.path(), &source)
        .expect("duplicate import gets a unique name");
    assert_ne!(second.name, first.name);
    assert_eq!(
        acid_app::persist::list_tx81z_banks(data_dir.path()).len(),
        2
    );

    let want = Tx81zVoice {
        bank: format!("user:{}", first.name),
        name: "GLASS EP".to_string(),
    };
    assert!(has_voice(&want, &listed));
    let (identity, patch) = resolve(Some(&want), &listed);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "GLASS EP");
    assert_eq!(*patch, tx81z_patches::takka_voice("GLASS EP").unwrap());
}

#[test]
fn a_malformed_tx81z_syx_reports_an_error_and_writes_nothing() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("broken.syx");
    std::fs::write(&source, [0x01, 0x02, 0x03, 0x04]).unwrap();
    assert!(acid_app::persist::import_tx81z_sysex(data_dir.path(), &source).is_err());
    assert!(acid_app::persist::list_tx81z_banks(data_dir.path()).is_empty());
    assert!(
        !acid_app::persist::tx81z_banks_dir(data_dir.path())
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );
}

#[test]
fn the_bank_module_states_its_original_provenance() {
    let source = include_str!("../src/tx81z_banks.rs");
    assert!(source.contains("original data authored for takka-acid"));
    assert!(source.contains("Yamaha TX81Z factory preset bank"));
    assert!(source.contains("tx81z_banks/CREDITS.md"));
    assert!(source.contains("not CC0"));
}

#[test]
fn the_credit_file_records_the_factory_provenance_and_exception() {
    let credits = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tx81z_banks/CREDITS.md"
    ))
    .expect("CREDITS.md exists");
    assert!(credits.contains("tx81z-factory-a.syx"));
    assert!(credits.contains("tx81z-factory-d.syx"));
    assert!(credits.contains("GrandPiano"));
    assert!(credits.contains("Squeezebox"));
    assert!(credits.contains("BaadBreath"));
    assert!(credits.contains("Efem Toms"));
    assert!(credits.contains("sysexdb.com"));
    assert!(credits.contains("1758.syx"));
    assert!(credits.contains("1761.syx"));
    assert!(credits.contains("not CC0"));
    assert!(credits.contains("© Yamaha"));
    assert!(credits.contains("documented exception"));
}
