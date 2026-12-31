//! The sampler bank catalogue: which banks the patch card lists, their order and the user bank's conditional presence.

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
    assert_eq!(all_patches().count(), 16);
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
