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
