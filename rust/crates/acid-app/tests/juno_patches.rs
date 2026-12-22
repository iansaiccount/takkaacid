use acid_app::juno_patches::{JUNO_COUNT, takka_first, takka_first_name, takka_names, takka_voice};
use acid_core::juno::{Chorus, JunoPatch, PackedJunoVoice, Wave, default_patch};
use std::collections::BTreeSet;

#[test]
fn the_takka_bank_has_thirty_two_unique_ascii_voices_starting_with_juno_init() {
    let names = takka_names();
    assert_eq!(names.len(), JUNO_COUNT);
    assert_eq!(JUNO_COUNT, 32);
    assert_eq!(takka_first_name(), "JUNO INIT");
    assert_eq!(names[0], "JUNO INIT");
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "voice names must be unique");
    for name in names {
        assert!(!name.is_empty());
        assert!(name.len() <= 12, "{name} exceeds the 12-char card name");
        assert!(name.bytes().all(|b| (0x20..=0x7e).contains(&b)));
    }
}

#[test]
fn the_first_voice_is_the_engine_init_patch() {
    assert_eq!(*takka_first(), default_patch());
    assert_eq!(takka_voice("JUNO INIT"), Some(default_patch()));
    assert_eq!(takka_first().name, "JUNO INIT");
}

#[test]
fn every_takka_voice_packs_and_unpacks_identically() {
    for name in takka_names() {
        let patch = takka_voice(name).expect("starter voice");
        assert_eq!(patch.name, name);
        let packed = patch.to_packed();
        assert_eq!(packed.0.len(), acid_core::juno::patch::PATCH_LEN);
        let unpacked = JunoPatch::from_packed(&packed);
        assert_eq!(
            JunoPatch {
                name: name.to_string(),
                ..unpacked
            },
            patch,
            "{name}"
        );
    }
}

#[test]
fn takka_voices_span_the_juno_timbre_and_are_non_silent() {
    let mut waves = BTreeSet::new();
    let mut choruses = BTreeSet::new();
    let mut cutoffs = BTreeSet::new();
    let mut saw_sub = false;
    let mut saw_noise = false;
    for name in takka_names() {
        let patch = takka_voice(name).unwrap();
        waves.insert(patch.wave.index());
        choruses.insert(patch.chorus.index());
        cutoffs.insert(patch.vcf_freq);
        saw_sub |= patch.sub > 0;
        saw_noise |= patch.noise > 0;
        assert!(patch.level > 0, "{name} is silent");
        assert!(patch.vcf_freq >= 60, "{name} is fully closed");
    }
    assert_eq!(waves.len(), Wave::ALL.len(), "both waves are used");
    assert_eq!(
        choruses.len(),
        Chorus::ALL.len(),
        "all three chorus settings are used"
    );
    assert!(cutoffs.len() >= 8, "expected a spread of cut-offs");
    assert!(saw_sub, "expected voices with sub-oscillator");
    assert!(saw_noise, "expected voices with noise");
}

#[test]
fn importing_a_syx_bank_writes_a_unique_bank_the_library_lists() {
    let voice = takka_first().to_packed();
    let source_dir = tempfile::tempdir().unwrap();
    let single_path = source_dir.path().join("MyLead.syx");
    std::fs::write(&single_path, acid_core::juno::encode_single_voice(&voice)).unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let first_import = acid_app::persist::import_juno_sysex(data_dir.path(), &single_path)
        .expect("single voice imports");
    assert_eq!(first_import.voices, vec![voice]);
    assert!(!first_import.name.is_empty());
    assert!(acid_app::persist::juno_banks_dir(data_dir.path()).exists());
    let listed = acid_app::persist::list_juno_banks(data_dir.path());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].voices, vec![voice]);

    let second = acid_app::persist::import_juno_sysex(data_dir.path(), &single_path)
        .expect("duplicate import gets a unique name");
    assert_ne!(second.name, first_import.name);
    assert_eq!(acid_app::persist::list_juno_banks(data_dir.path()).len(), 2);

    // A librarian file is concatenated single-patch messages: its voices all land in one bank.
    let mut messages = Vec::new();
    for patch in ["GLASS EP", "CITY PLUCK", "STRING PAD"] {
        let packed = takka_voice(patch).unwrap().to_packed();
        messages.extend(acid_core::juno::encode_single_voice(&packed));
    }
    let bank_path = source_dir.path().join("MyBank.syx");
    std::fs::write(&bank_path, messages).unwrap();
    let bank = acid_app::persist::import_juno_sysex(data_dir.path(), &bank_path)
        .expect("librarian file imports");
    assert_eq!(bank.voices.len(), 3);
    assert_eq!(bank.voices[0], takka_voice("GLASS EP").unwrap().to_packed());
}

#[test]
fn a_malformed_syx_file_reports_an_error_and_writes_nothing() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("broken.syx");
    std::fs::write(&source, [0x01, 0x02, 0x03, 0x04]).unwrap();
    assert!(acid_app::persist::import_juno_sysex(data_dir.path(), &source).is_err());
    assert!(acid_app::persist::list_juno_banks(data_dir.path()).is_empty());
    assert!(
        !acid_app::persist::juno_banks_dir(data_dir.path())
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );

    let mut raw = acid_core::juno::encode_single_voice(&PackedJunoVoice([64; 18]));
    raw[10] = 0x80;
    let bad_data = source_dir.path().join("data.syx");
    std::fs::write(&bad_data, raw).unwrap();
    assert!(acid_app::persist::import_juno_sysex(data_dir.path(), &bad_data).is_err());
    assert!(acid_app::persist::list_juno_banks(data_dir.path()).is_empty());
}
