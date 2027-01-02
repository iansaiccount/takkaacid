//! The sampler's bank catalogue: the factory banks a patch can come from, and the player's own bank.
//!
//! [`BANKS`] is the only list of factory sampler patches. A patch spec is code in [`crate::sampler_patches`]; a bank is the
//! order and title the patch card shows it under. [`crate::sampler_patches`]'s lookups search every bank through
//! [`all_patches`], so a patch is named in exactly one place — its own bank entry.

use crate::patch::PatchBank;
use crate::sampler_patches::PatchSpec;

/// One factory bank: its stable key, displayed title and patches in bank order.
pub struct SamplerBankSpec {
    pub key: &'static str,
    pub title: &'static str,
    pub patches: &'static [PatchSpec],
}

/// The bank key of the self-authored first bank, `TakkaSampler`.
///
/// `"sampler"`, not `"takka"`: FM's first bank is `"takka"`, and an adapter's first-bank identity guard must not mistake
/// one catalogue for the other.
pub const TAKKA_BANK: &str = "sampler";
/// The key of the player's own patches when the patch card lists them.
pub const USER_BANK: &str = "user";
/// The title the player's own bank shows in the bank selector.
pub const USER_TITLE: &str = "Your Patches";

pub mod acoustic;
pub mod crazy;
pub mod electronic;
pub mod forro;
pub mod orchestral;
pub mod percussion;
pub mod vocal;

/// Every factory bank, in the order the bank selector offers them.
pub static BANKS: &[SamplerBankSpec] = &[
    SamplerBankSpec {
        key: TAKKA_BANK,
        title: "TakkaSampler",
        patches: &crate::sampler_patches::TAKKA_PATCHES,
    },
    SamplerBankSpec {
        key: "acoustic",
        title: "Acoustic",
        patches: &acoustic::PATCHES,
    },
    SamplerBankSpec {
        key: "electronic",
        title: "Electronic",
        patches: &electronic::PATCHES,
    },
    SamplerBankSpec {
        key: "vocal",
        title: "Vocal",
        patches: &vocal::PATCHES,
    },
    SamplerBankSpec {
        key: "orchestral",
        title: "Orchestral",
        patches: &orchestral::PATCHES,
    },
    SamplerBankSpec {
        key: "percussion",
        title: "Percussion",
        patches: &percussion::PATCHES,
    },
    SamplerBankSpec {
        key: "crazy",
        title: "Crazy",
        patches: &crazy::PATCHES,
    },
    SamplerBankSpec {
        key: "forro",
        title: "Forro",
        patches: &forro::PATCHES,
    },
];

/// Every factory bank in `BANKS` order, then the player's own bank when `user_patches` is non-empty.
pub fn banks(user_patches: &[String]) -> Vec<PatchBank> {
    let mut out: Vec<PatchBank> = BANKS
        .iter()
        .map(|bank| PatchBank {
            key: bank.key.to_string(),
            title: bank.title.to_string(),
            voices: bank
                .patches
                .iter()
                .map(|patch| patch.name.to_string())
                .collect(),
        })
        .collect();
    if !user_patches.is_empty() {
        out.push(PatchBank {
            key: USER_BANK.to_string(),
            title: USER_TITLE.to_string(),
            voices: user_patches.to_vec(),
        });
    }
    out
}

/// The key of the first factory bank whose patches contain `name`, or `None`.
pub fn bank_of(name: &str) -> Option<&'static str> {
    BANKS
        .iter()
        .find(|bank| bank.patches.iter().any(|patch| patch.name == name))
        .map(|bank| bank.key)
}

/// Every factory patch, bank by bank in `BANKS` order.
pub fn all_patches() -> impl Iterator<Item = &'static PatchSpec> {
    BANKS.iter().flat_map(|bank| bank.patches.iter())
}
