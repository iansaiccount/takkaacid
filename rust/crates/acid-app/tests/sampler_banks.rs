//! The sampler bank catalogue: which banks the patch card lists, their order and the user bank's conditional presence.

use std::collections::BTreeSet;

use acid_app::sampler_banks::{BANKS, TAKKA_BANK, USER_BANK, all_patches, bank_of, banks};
use acid_app::sampler_patches;

#[test]
fn takka_sampler_is_first_and_holds_the_existing_sixteen() {
    let listed = banks(&[]);
    assert_eq!(listed[0].key, TAKKA_BANK);
    assert_eq!(listed[0].key, "sampler");
    assert_eq!(listed[0].title, "TakkaSampler");
    assert_eq!(listed[0].voices.len(), 16);
    assert_eq!(listed[0].voices[0], "SAMPLER INIT");
    assert_eq!(sampler_patches::first_name(), "SAMPLER INIT");
    let bank = &BANKS[0];
    assert_eq!(bank.key, TAKKA_BANK);
    assert_eq!(bank.patches.len(), 16);
    assert_eq!(
        all_patches().count(),
        BANKS.iter().map(|bank| bank.patches.len()).sum::<usize>(),
        "all_patches yields every factory patch"
    );
    for patch in bank.patches {
        assert_eq!(bank_of(patch.name), Some(TAKKA_BANK));
        assert!(sampler_patches::ships(patch.name));
    }
}

#[test]
fn the_user_bank_is_listed_only_when_the_player_has_patches() {
    assert!(banks(&[]).iter().all(|bank| bank.key != USER_BANK));
    let listed = banks(&["MY PATCH".to_string()]);
    let user = listed.last().expect("user bank appended");
    assert_eq!(user.key, USER_BANK);
    assert_eq!(user.title, "Your Patches");
    assert_eq!(user.voices, vec!["MY PATCH".to_string()]);
}

#[test]
fn the_eight_factory_banks_are_in_order_with_sixteen_patches_each() {
    let listed = banks(&[]);
    assert_eq!(listed.len(), 8, "the eight factory banks and no user bank");
    let keys: Vec<&str> = BANKS.iter().map(|bank| bank.key).collect();
    assert_eq!(
        keys,
        [
            "sampler",
            "acoustic",
            "electronic",
            "vocal",
            "orchestral",
            "percussion",
            "crazy",
            "forro",
        ]
    );
    let titles: Vec<&str> = BANKS.iter().map(|bank| bank.title).collect();
    assert_eq!(
        titles,
        [
            "TakkaSampler",
            "Acoustic",
            "Electronic",
            "Vocal",
            "Orchestral",
            "Percussion",
            "Crazy",
            "Forro",
        ]
    );
    let listed_keys: Vec<&str> = listed.iter().map(|bank| bank.key.as_str()).collect();
    assert_eq!(listed_keys, keys);
    for bank in &listed {
        assert_eq!(bank.voices.len(), 16, "{}", bank.key);
    }
    let mut names = BTreeSet::new();
    for patch in all_patches() {
        assert!(
            names.insert(patch.name),
            "factory patch name {} is not globally unique",
            patch.name
        );
    }
    assert_eq!(names.len(), 128, "eight banks of sixteen patches");
}

#[test]
fn the_forro_bank_resolves_every_patch() {
    assert_eq!(bank_of("SANFONA"), Some("forro"));
    for patch in &acid_app::sampler_banks::forro::PATCHES {
        assert_eq!(bank_of(patch.name), Some("forro"), "{}", patch.name);
        assert!(sampler_patches::named(patch.name, 48_000.0).is_some());
    }
}

#[test]
fn every_factory_bank_resolves_through_every_lookup_and_is_credited() {
    for bank in BANKS {
        assert_eq!(bank.patches.len(), 16, "{}", bank.key);
        assert_eq!(bank_of(bank.patches[0].name), Some(bank.key));
        for patch in bank.patches {
            assert!(sampler_patches::named(patch.name, 48_000.0).is_some());
            assert!(sampler_patches::launch(patch.name).is_some());
            assert_eq!(
                sampler_patches::zone_count(patch.name),
                Some(patch.zones.len())
            );
            assert!(sampler_patches::preview_sample(patch.name, 48_000.0).is_some());
        }
    }
    let credits =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/kits/CREDITS.md")).unwrap();
    for needle in [
        "VCSL",
        "VSCO-2-CE",
        "Sonic Pi",
        "Meta Open Sound",
        "FreePats",
        "Producer Space",
        "Karoryfer 272 Merry Orks",
        "CC0",
    ] {
        assert!(credits.contains(needle), "CREDITS.md missing {needle}");
    }
    for entry in &sampler_patches::POOL {
        assert!(
            credits.contains(entry.name),
            "CREDITS.md missing pool entry {}",
            entry.name
        );
    }
}
