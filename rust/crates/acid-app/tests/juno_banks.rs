//! The Juno bank catalogue: the self-authored starter bank, imported banks, identity and resolution.

use acid_app::device::DeviceKind;
use acid_app::juno_banks::{
    FACTORY_BANK, FACTORY_TITLE, JUNO_BANK, JUNO_TITLE, JunoVoice, banks, fill_if_silent_with,
    has_voice, imported_voice_name, missing_notice_with, resolve, takka_bank,
};
use acid_app::juno_patches;
use acid_app::persist::SavedJunoBank;
use acid_app::state::SharedState;

fn imported_bank(name: &str, voices: &[&str]) -> SavedJunoBank {
    SavedJunoBank {
        name: name.to_string(),
        voices: voices
            .iter()
            .map(|voice| juno_patches::takka_voice(voice).unwrap().to_packed())
            .collect(),
    }
}

#[test]
fn the_starter_bank_is_first_and_the_factory_bank_follows() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), 2);
    let starter = takka_bank();
    assert_eq!(starter, listed[0]);
    assert_eq!(starter.key, JUNO_BANK);
    assert_eq!(starter.title, JUNO_TITLE);
    assert_eq!(starter.voices.len(), juno_patches::JUNO_COUNT);
    assert_eq!(starter.voices[0], "JUNO INIT");
    assert_eq!(listed[1].key, FACTORY_BANK);
    assert_eq!(listed[1].title, FACTORY_TITLE);
    assert_eq!(listed[1].voices.len(), 128);
    assert_eq!(listed[1].voices[0], "Accordion");
    assert_eq!(listed[1].voices[127], "Xylophone");
}

#[test]
fn imported_banks_follow_the_builtin_and_use_user_keys() {
    let bank = imported_bank("MY BANK", &["GLASS EP", "CITY PLUCK"]);
    let listed = banks(std::slice::from_ref(&bank));
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[2].key, "user:MY BANK");
    assert_eq!(listed[2].title, "MY BANK");
    assert_eq!(
        listed[2].voices,
        vec![imported_voice_name(0), imported_voice_name(1)]
    );
    assert_eq!(listed[2].voices, vec!["VOICE 01", "VOICE 02"]);

    // An imported bank named after the built-in key is still a user bank and cannot shadow it.
    let shadow = imported_bank("juno", &["GLASS EP"]);
    let listed = banks(&[shadow]);
    assert_eq!(listed[2].key, "user:juno");
    let (identity, patch) = resolve(Some(&JunoVoice::takka("GLASS EP")), &[]);
    assert_eq!(identity, JunoVoice::takka("GLASS EP"));
    assert_eq!(patch.name, "GLASS EP");
}

#[test]
fn an_imported_voice_resolves_by_its_position_in_the_bank() {
    let bank = imported_bank("MY BANK", &["GLASS EP", "CITY PLUCK"]);
    let imported = std::slice::from_ref(&bank);
    let want = JunoVoice {
        bank: "user:MY BANK".to_string(),
        name: "VOICE 02".to_string(),
    };
    assert!(has_voice(&want, imported));
    let (identity, patch) = resolve(Some(&want), imported);
    assert_eq!(identity, want);
    assert_eq!(patch.name, "VOICE 02");
    let source = juno_patches::takka_voice("CITY PLUCK").unwrap();
    assert_eq!(patch.wave, source.wave);
    assert_eq!(patch.vcf_freq, source.vcf_freq);
    assert_eq!(patch.to_packed(), source.to_packed());

    // A name that is not one of the bank's positions, a missing bank, or an unknown starter voice all fall back.
    let fallback = JunoVoice::takka(juno_patches::takka_first_name());
    for wrong in [
        JunoVoice {
            bank: "user:MY BANK".to_string(),
            name: "GLASS EP".to_string(),
        },
        JunoVoice {
            bank: "user:MISSING".to_string(),
            name: "VOICE 01".to_string(),
        },
        JunoVoice::takka("MISSING"),
        JunoVoice {
            bank: "rom1a".to_string(),
            name: "PIANO   1".to_string(),
        },
    ] {
        assert!(!has_voice(&wrong, imported), "{wrong:?}");
        let (identity, patch) = resolve(Some(&wrong), imported);
        assert_eq!(identity, fallback);
        assert_eq!(patch.name, "JUNO INIT");
    }
    let notice = missing_notice_with(&JunoVoice::takka("MISSING"), imported).expect("notice");
    assert!(notice.contains("MISSING"), "{notice}");
    assert!(missing_notice_with(&fallback, imported).is_none());
}

#[test]
fn filling_a_default_juno_voice_leaves_no_pending_want() {
    let state = SharedState::for_kind(DeviceKind::Juno);
    assert_eq!(state.juno_voice(), Some(JunoVoice::takka("JUNO INIT")));
    assert_eq!(state.juno_patch().unwrap().name, "JUNO INIT");
    assert!(!fill_if_silent_with(&state, &[]));
    assert_eq!(state.want_juno_patch(), None);

    state.set_want_juno_patch(Some(JunoVoice::takka("GLASS EP")));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.juno_patch().unwrap().name, "GLASS EP");
    assert_eq!(state.juno_voice(), Some(JunoVoice::takka("GLASS EP")));
    assert_eq!(
        state.want_juno_patch(),
        Some(JunoVoice::takka("GLASS EP")),
        "a known want stays pending so the saved document keeps it"
    );
    assert!(!fill_if_silent_with(&state, &[]));

    state.set_want_juno_patch(Some(JunoVoice::takka("MISSING VOICE")));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.juno_patch().unwrap().name, "JUNO INIT");
    assert!(!fill_if_silent_with(&state, &[]));

    // Another kind is left alone by the Juno fill.
    let acid = SharedState::for_kind(DeviceKind::Acid);
    acid.set_want_juno_patch(Some(JunoVoice::takka("GLASS EP")));
    assert!(!fill_if_silent_with(&acid, &[]));
    assert!(acid.juno_patch().is_none());
}

#[test]
fn the_bank_module_states_its_original_provenance() {
    let source = include_str!("../src/juno_banks.rs");
    assert!(source.contains("original data authored for takka-acid"));
    assert!(source.contains("Roland Juno-106 factory preset bank"));
    assert!(source.contains("juno_banks/CREDITS.md"));
    assert!(source.contains("not CC0"));
}
