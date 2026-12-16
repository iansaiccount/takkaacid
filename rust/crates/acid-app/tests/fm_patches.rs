use acid_app::fm_patches::{
    FACTORY_COUNT, factory_names, factory_voice, first, first_name, is_factory, resolve_factory,
};
use acid_core::fm::PackedVoice;

#[test]
fn the_factory_bank_has_thirty_two_unique_ascii_voices_starting_with_fm_init() {
    let names = factory_names();
    assert_eq!(names.len(), FACTORY_COUNT);
    assert_eq!(FACTORY_COUNT, 32);
    assert_eq!(first_name(), "FM INIT");
    assert_eq!(names[0], "FM INIT");
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "voice names must be unique");
    for name in names {
        assert!(!name.is_empty());
        assert!(name.len() <= 10, "{name} exceeds the 10-char DX7 name");
        assert!(name.bytes().all(|b| (0x20..=0x7e).contains(&b)));
    }
}

#[test]
fn every_factory_voice_packs_and_unpacks_identically() {
    for name in factory_names() {
        let patch = factory_voice(name).expect("factory voice");
        assert_eq!(patch.name, name);
        let packed: PackedVoice = patch.to_packed();
        assert_eq!(
            acid_core::fm::FmPatch::from_packed(&packed),
            patch,
            "{name}"
        );
    }
}

#[test]
fn factory_voices_cover_a_spread_of_algorithms_and_are_non_silent() {
    let mut algorithms = std::collections::BTreeSet::new();
    for name in factory_names() {
        let patch = factory_voice(name).unwrap();
        algorithms.insert(patch.algorithm);
        assert!(
            patch.operators.iter().any(|op| op.output_level > 0),
            "{name} has no audible operator"
        );
        assert!(patch.operators.iter().all(|op| op.output_level <= 99));
        assert!(patch.operators.iter().all(|op| match op.osc_mode {
            0 => op.freq_coarse <= 31,
            1 => op.freq_coarse <= 3,
            _ => false,
        }));
    }
    assert!(algorithms.len() >= 16, "expected a spread of algorithms");
    assert!(algorithms.iter().any(|&a| a > 0));
}

#[test]
fn resolve_factory_falls_back_to_fm_init_for_unknown_names() {
    assert!(is_factory("GLASS EP"));
    assert!(!is_factory("NOT A VOICE"));
    assert_eq!(first().name, "FM INIT");
    assert_eq!(resolve_factory(None).name, "FM INIT");
    assert_eq!(resolve_factory(Some("NOPE")).name, "FM INIT");
    assert_eq!(resolve_factory(Some("GLASS EP")).name, "GLASS EP");
}

#[test]
fn importing_a_syx_bank_writes_a_unique_bank_the_library_lists() {
    let voice = first().to_packed();
    let source_dir = tempfile::tempdir().unwrap();
    let single_path = source_dir.path().join("MyLead.syx");
    std::fs::write(
        &single_path,
        acid_core::fm::sysex::encode_single_voice(&voice),
    )
    .unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let first_import = acid_app::persist::import_fm_sysex(data_dir.path(), &single_path)
        .expect("single voice imports");
    assert_eq!(first_import.voices, vec![voice]);
    assert!(!first_import.name.is_empty());
    assert!(acid_app::persist::fm_banks_dir(data_dir.path()).exists());
    let listed = acid_app::persist::list_fm_banks(data_dir.path());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].voices, vec![voice]);

    let second = acid_app::persist::import_fm_sysex(data_dir.path(), &single_path)
        .expect("duplicate import gets a unique name");
    assert_ne!(second.name, first_import.name);
    assert_eq!(acid_app::persist::list_fm_banks(data_dir.path()).len(), 2);

    let mut voices = [PackedVoice([0; 128]); 32];
    for (i, slot) in voices.iter_mut().enumerate() {
        let mut b = voice.0;
        b[118..128].copy_from_slice(format!("BANKV{i:02}   ").as_bytes());
        *slot = PackedVoice(b);
    }
    let bank_path = source_dir.path().join("MyBank.syx");
    std::fs::write(&bank_path, acid_core::fm::sysex::encode_bank(&voices)).unwrap();
    let bank = acid_app::persist::import_fm_sysex(data_dir.path(), &bank_path)
        .expect("32-voice bank imports");
    assert_eq!(bank.voices.len(), 32);
    assert_eq!(bank.voices, voices.to_vec());
}

#[test]
fn a_malformed_syx_file_reports_an_error_and_writes_nothing() {
    let source_dir = tempfile::tempdir().unwrap();
    let data_dir = tempfile::tempdir().unwrap();
    let source = source_dir.path().join("broken.syx");
    std::fs::write(&source, [0x01, 0x02, 0x03, 0x04]).unwrap();
    assert!(acid_app::persist::import_fm_sysex(data_dir.path(), &source).is_err());
    assert!(acid_app::persist::list_fm_banks(data_dir.path()).is_empty());
    assert!(
        !acid_app::persist::fm_banks_dir(data_dir.path())
            .read_dir()
            .is_ok_and(|mut d| d.next().is_some())
    );

    let mut raw = acid_core::fm::sysex::encode_single_voice(&first().to_packed());
    raw[100] ^= 0x01;
    let bad_checksum = source_dir.path().join("checksum.syx");
    std::fs::write(&bad_checksum, raw).unwrap();
    assert!(acid_app::persist::import_fm_sysex(data_dir.path(), &bad_checksum).is_err());
    assert!(acid_app::persist::list_fm_banks(data_dir.path()).is_empty());
}

#[test]
fn resolve_lists_factory_then_imported_and_selects_imported_voice() {
    let mut packed = first().to_packed();
    packed.0[118..128].copy_from_slice(b"USER VOICE");
    let bank = acid_app::persist::SavedFmBank {
        name: "MY BANK".to_string(),
        voices: vec![packed],
    };
    let banks = vec![bank];
    let names = acid_app::fm_patches::all_names(&banks);
    assert_eq!(names[0], "FM INIT");
    assert!(names.iter().any(|name| name == "GLASS EP"));
    assert_eq!(names.last().map(String::as_str), Some("USER VOICE"));
    let patch = acid_app::fm_patches::resolve(Some("USER VOICE"), &banks);
    assert_eq!(patch.name, "USER VOICE");
    assert_eq!(
        acid_app::fm_patches::resolve(Some("NOPE"), &banks).name,
        "FM INIT"
    );
    assert_eq!(
        acid_app::fm_patches::missing_notice_with("USER VOICE", &banks),
        None
    );
    assert!(acid_app::fm_patches::missing_notice_with("NOPE", &banks).is_some());

    let state = acid_app::state::SharedState::for_kind(acid_app::device::DeviceKind::Fm);
    state.set_want_fm_patch(Some("USER VOICE".to_string()));
    assert!(acid_app::fm_patches::fill_if_silent_with(&state, &banks));
    assert_eq!(state.fm_patch().unwrap().name, "USER VOICE");
}
