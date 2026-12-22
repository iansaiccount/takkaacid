//! The FM bank catalogue: built-in banks, bank-qualified identity and resolution.

use acid_app::device::DeviceKind;
use acid_app::fm_banks::{
    FmVoice, TAKKA_BANK, TAKKA_TITLE, banks, fill_if_silent_with, has_voice, missing_notice_with,
    resolve,
};
use acid_app::fm_patches;
use acid_app::persist::SavedFmBank;
use acid_app::state::SharedState;

const EXPECTED_KEYS_TITLES: [(&str, &str); 21] = [
    ("takka", "TakkaAcid"),
    ("rom1a", "Master (EU/JP)"),
    ("rom1b", "Keyboard & Plucked"),
    ("rom2a", "Orchestral & Percussive"),
    ("rom2b", "Synth, Complex & Effects"),
    ("rom3a", "Master (US)"),
    ("rom3b", "Keyboard & Plucked (2)"),
    ("rom4a", "Orchestral & Percussive (2)"),
    ("rom4b", "Synth, Complex & Effects (2)"),
    ("vrc1a", "Pianos & Mallets"),
    ("vrc1a2", "Guitars & Basses"),
    ("vrc1b", "Plucked & Bells"),
    ("vrc1b2", "Harps & Chimes"),
    ("vrc2a", "Brass & Strings"),
    ("vrc2a2", "Brass & Woodwinds"),
    ("vrc2b", "Flutes & Leads"),
    ("vrc2b2", "Strings & Orchestra"),
    ("vrc3a", "Drums & Percussion"),
    ("vrc3a2", "Cymbals & Gongs"),
    ("vrc3b", "Taiko & Effects"),
    ("vrc3b2", "Sound Effects"),
];

fn imported_bank(name: &str, voice_name: &str) -> SavedFmBank {
    let mut packed = fm_patches::takka_first().to_packed();
    packed.0[118..128].fill(b' ');
    packed.0[118..118 + voice_name.len()].copy_from_slice(voice_name.as_bytes());
    SavedFmBank {
        name: name.to_string(),
        voices: vec![packed],
    }
}

#[test]
fn the_twenty_one_builtin_banks_are_in_order_and_every_bank_parses() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), EXPECTED_KEYS_TITLES.len());
    for (bank, (key, title)) in listed.iter().zip(EXPECTED_KEYS_TITLES) {
        assert_eq!(bank.key, key);
        assert_eq!(bank.title, title);
        assert_eq!(bank.voices.len(), fm_patches::TAKKA_COUNT, "{key}");
        for name in &bank.voices {
            assert!(!name.is_empty(), "{key} has an empty voice name");
            assert!(name.len() <= 10, "{key}/{name} exceeds a DX7 name");
            assert!(name.bytes().all(|b| (0x20..=0x7e).contains(&b)));
        }
    }
    assert_eq!(listed[0].key, TAKKA_BANK);
    assert_eq!(listed[0].title, TAKKA_TITLE);
    assert_eq!(
        listed[0].voices,
        fm_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
    );
    assert_eq!(listed[0].voices[0], "FM INIT");
    assert_eq!(listed[1].voices[0], "BRASS   1");
    assert_eq!(listed[2].voices[0], "PIANO   4");
    assert_eq!(listed[3].voices[0], "PICCOLO");
    assert_eq!(listed[8].voices[0], "CLAV-E.PNO");
}

#[test]
fn duplicate_voice_names_resolve_inside_their_own_bank() {
    let banks = banks(&[]);
    let rom1a = banks.iter().find(|bank| bank.key == "rom1a").unwrap();
    let rom3a = banks.iter().find(|bank| bank.key == "rom3a").unwrap();
    assert!(rom1a.voices.iter().any(|name| name == "PIANO   1"));
    assert!(rom3a.voices.iter().any(|name| name == "PIANO   1"));

    let first = FmVoice {
        bank: "rom1a".to_string(),
        name: "PIANO   1".to_string(),
    };
    let second = FmVoice {
        bank: "rom3a".to_string(),
        name: "PIANO   1".to_string(),
    };
    let (first_identity, first_patch) = resolve(Some(&first), &[]);
    let (second_identity, second_patch) = resolve(Some(&second), &[]);
    assert_eq!(first_identity, first);
    assert_eq!(second_identity, second);
    assert_eq!(first_patch.name, "PIANO   1");
    assert_eq!(second_patch.name, "PIANO   1");
    assert_ne!(first_patch.to_packed(), second_patch.to_packed());
}

#[test]
fn imported_banks_follow_the_builtins_and_use_user_keys() {
    let bank = imported_bank("MY BANK", "USER VOICE");
    let listed = banks(std::slice::from_ref(&bank));
    assert_eq!(listed.len(), 22);
    let last = &listed[21];
    assert_eq!(last.key, "user:MY BANK");
    assert_eq!(last.title, "MY BANK");
    assert_eq!(last.voices, vec!["USER VOICE".to_string()]);

    // An imported bank whose name matches a built-in key is still a user bank and cannot shadow it.
    let shadow = imported_bank("rom1a", "SHADOW");
    let listed = banks(&[shadow]);
    assert_eq!(listed.len(), 22);
    assert_eq!(listed[21].key, "user:rom1a");
    let built_in = resolve(
        Some(&FmVoice {
            bank: "rom1a".to_string(),
            name: "BRASS   1".to_string(),
        }),
        &[],
    );
    assert_eq!(built_in.0.bank, "rom1a");
    assert_eq!(built_in.1.name, "BRASS   1");
}

#[test]
fn unknown_bank_or_voice_falls_back_and_legacy_import_lookup_works() {
    let bank = imported_bank("MY BANK", "USER VOICE");
    let imported = std::slice::from_ref(&bank);
    let user = FmVoice {
        bank: "user:MY BANK".to_string(),
        name: "USER VOICE".to_string(),
    };
    assert!(has_voice(&user, imported));
    let (resolved, patch) = resolve(Some(&user), imported);
    assert_eq!(resolved, user);
    assert_eq!(patch.name, "USER VOICE");

    // A v28 file had no bank field and resolved an imported name through the TakkaAcid slot.
    let legacy = FmVoice::takka("USER VOICE");
    assert!(has_voice(&legacy, imported));
    let (normalized, legacy_patch) = resolve(Some(&legacy), imported);
    assert_eq!(normalized, user);
    assert_eq!(legacy_patch.name, "USER VOICE");

    let missing = FmVoice {
        bank: "user:missing".to_string(),
        name: "NOPE".to_string(),
    };
    let notice = missing_notice_with(&missing, imported).expect("notice");
    assert!(notice.contains("NOPE"));
    assert!(notice.contains("FM INIT"));
    let (fallback, fallback_patch) = resolve(Some(&missing), imported);
    assert_eq!(fallback, FmVoice::takka("FM INIT"));
    assert_eq!(fallback_patch.name, "FM INIT");
    assert_eq!(
        missing_notice_with(&FmVoice::takka("FM INIT"), imported),
        None
    );
    assert_eq!(
        missing_notice_with(&FmVoice::takka("GLASS EP"), imported),
        None
    );
}

#[test]
fn filling_a_device_compares_bank_identity_and_preserves_a_saved_algo() {
    let state = SharedState::for_kind(DeviceKind::Fm);
    let first = FmVoice {
        bank: "rom1a".to_string(),
        name: "PIANO   1".to_string(),
    };
    state.set_want_fm_patch(Some(first.clone()));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_voice(), Some(first));
    let first_packed = state.fm_patch().unwrap().to_packed();
    assert!(!fill_if_silent_with(&state, &[]));

    let second = FmVoice {
        bank: "rom3a".to_string(),
        name: "PIANO   1".to_string(),
    };
    state.set_want_fm_patch(Some(second.clone()));
    assert!(
        fill_if_silent_with(&state, &[]),
        "the same voice name in another bank must reload"
    );
    assert_eq!(state.fm_voice(), Some(second));
    assert_ne!(state.fm_patch().unwrap().to_packed(), first_packed);

    state.set_fm_algo(17);
    state.mark_fm_algo_saved();
    state.set_want_fm_patch(Some(FmVoice::takka("GLASS EP")));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_patch().unwrap().name, "GLASS EP");
    assert_eq!(
        state.fm_algo(),
        17,
        "a saved ALGO override survives resolving a bank-qualified voice"
    );

    state.set_want_fm_patch(Some(FmVoice::takka("MISSING VOICE")));
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_patch().unwrap().name, "FM INIT");
    assert!(!fill_if_silent_with(&state, &[]));
}

#[test]
fn the_takka_bank_is_unchanged() {
    assert_eq!(fm_patches::TAKKA_COUNT, 32);
    assert_eq!(fm_patches::takka_first_name(), "FM INIT");
    let expected = [
        ("FM INIT", 0u8),
        ("GLASS EP", 1),
        ("TINE BELL", 2),
        ("RUBBERBASS", 3),
        ("BRASS HALL", 4),
        ("DRAWBAR", 5),
        ("STRING PAD", 6),
        ("CITY PLUCK", 7),
        ("CLAV FUNK", 8),
        ("WOODMARIMB", 9),
        ("METAL HIT", 10),
        ("SOFT LEAD", 11),
        ("DIGI HORN", 12),
        ("AIR CHOIR", 13),
        ("SYNTH KOTO", 14),
        ("PULSE ORG", 15),
        ("HOLLOWBEL", 16),
        ("FROST PAD", 17),
        ("PICK BASS", 18),
        ("HARD BRASS", 19),
        ("VIBE ORGAN", 20),
        ("SLAP CLAV", 21),
        ("BELLCHOIR", 22),
        ("WIRE LEAD", 23),
        ("STONEMARIM", 24),
        ("FAR HORN", 25),
        ("LOW BREATH", 26),
        ("GLASS HARP", 27),
        ("TINE ORGAN", 28),
        ("BENT BRASS", 29),
        ("MUTED LEAD", 30),
        ("SPACEDRONE", 31),
    ];
    assert_eq!(fm_patches::takka_names().len(), expected.len());
    for (name, algorithm) in expected {
        let patch = fm_patches::takka_voice(name).expect("takka voice");
        assert_eq!(patch.algorithm, algorithm, "{name}");
    }
}

#[test]
fn the_credit_file_names_all_twenty_banks_and_cc0() {
    let credits =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/fm_banks/CREDITS.md"))
            .expect("CREDITS.md exists");
    assert!(credits.contains("CC0 1.0 Universal"));
    assert!(credits.contains("Yamaha Black Boxes"));
    assert!(
        credits.contains("https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/")
    );
    for bank in [
        "rom1a.syx",
        "rom1b.syx",
        "rom2a.syx",
        "rom2b.syx",
        "rom3a.syx",
        "rom3b.syx",
        "rom4a.syx",
        "rom4b.syx",
        "vrc1001_a32.syx",
        "vrc1001_a64.syx",
        "vrc1001_b32.syx",
        "vrc1001_b64.syx",
        "vrc1002_a32.syx",
        "vrc1002_a64.syx",
        "vrc1002_b32.syx",
        "vrc1002_b64.syx",
        "vrc1003_a32.syx",
        "vrc1003_a64.syx",
        "vrc1003_b32.syx",
        "vrc1003_b64.syx",
    ] {
        assert!(credits.contains(bank), "CREDITS missing {bank}");
    }
    assert!(credits.contains("Master (EU/JP)"));
    assert!(credits.contains("Keyboard & Plucked (2)"));
    assert!(credits.contains("Orchestral & Percussive (2)"));
    assert!(credits.contains("Synth, Complex & Effects (2)"));
}

#[test]
fn filling_a_default_fm_voice_leaves_no_pending_want() {
    let state = SharedState::for_kind(DeviceKind::Fm);
    assert_eq!(state.want_fm_patch(), None);
    assert!(fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_voice(), Some(FmVoice::takka("FM INIT")));
    assert_eq!(
        state.want_fm_patch(),
        None,
        "a default fill must not start a per-frame bank read"
    );
    assert!(!fill_if_silent_with(&state, &[]));
}
