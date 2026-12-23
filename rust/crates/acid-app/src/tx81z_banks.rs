//! The TX81Z bank catalogue and voice resolution.
//!
//! Provenance: `TakkaTX81Z` is **original data authored for takka-acid** (`tx81z_patches`); the
//! four bundled factory banks A–D are the Yamaha TX81Z factory preset banks — their source and
//! licence are recorded in `tx81z_banks/CREDITS.md` (they are Yamaha's factory data, bundled at
//! the project owner's direction, not CC0). Imported banks come from the player's
//! `tx81z/*.json` folder and are the third source. Unlike the Juno-106 patch dump, a TX81Z VMEM
//! voice carries its name inline, so an imported voice is identified by the name the voice
//! itself carries.

use std::sync::{Arc, OnceLock};

use acid_core::tx81z::{PackedTx81zVoice, Tx81zPatch};

use crate::patch::PatchBank;
use crate::persist::SavedTx81zBank;
use crate::tx81z_patches;

/// The bank key of the self-authored `TakkaTX81Z` starter bank.
pub const TX81Z_BANK: &str = "tx81z";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaTX81Z";

/// One TX81Z voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tx81zVoice {
    pub bank: String,
    pub name: String,
}

impl Tx81zVoice {
    /// A voice in the self-authored `TakkaTX81Z` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: TX81Z_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// The self-authored `TakkaTX81Z` starter bank.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: TX81Z_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: tx81z_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

/// A bundled TX81Z bank: a `.syx` file whose VMEM voices carry their own names.
struct BuiltInTx81zBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
}

const BUILT_IN_TX81Z_BANKS: [BuiltInTx81zBank; 4] = [
    BuiltInTx81zBank {
        key: "factory-a",
        title: "Factory A",
        bytes: include_bytes!("../tx81z_banks/tx81z-factory-a.syx"),
    },
    BuiltInTx81zBank {
        key: "factory-b",
        title: "Factory B",
        bytes: include_bytes!("../tx81z_banks/tx81z-factory-b.syx"),
    },
    BuiltInTx81zBank {
        key: "factory-c",
        title: "Factory C",
        bytes: include_bytes!("../tx81z_banks/tx81z-factory-c.syx"),
    },
    BuiltInTx81zBank {
        key: "factory-d",
        title: "Factory D",
        bytes: include_bytes!("../tx81z_banks/tx81z-factory-d.syx"),
    },
];

/// A parsed bundled bank, cached once.
struct ParsedTx81zBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<PackedTx81zVoice>,
    names: Vec<String>,
}

fn built_in() -> &'static [ParsedTx81zBank] {
    static PARSED: OnceLock<Vec<ParsedTx81zBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_TX81Z_BANKS
            .iter()
            .map(|bank| {
                let parsed = acid_core::tx81z::parse_sysex(bank.bytes)
                    .expect("a bundled TX81Z bank is a valid 32-voice VMEM SysEx");
                let voices = parsed.voices;
                let names = voices
                    .iter()
                    .map(|voice| Tx81zPatch::from_packed(voice).name)
                    .collect();
                ParsedTx81zBank {
                    key: bank.key,
                    title: bank.title,
                    voices,
                    names,
                }
            })
            .collect()
    })
}

/// Every bank on offer: `TakkaTX81Z`, the four bundled factory banks, then imported user banks in list order.
pub fn banks(imported: &[SavedTx81zBank]) -> Vec<PatchBank> {
    let mut out = Vec::with_capacity(1 + built_in().len() + imported.len());
    out.push(takka_bank());
    for bank in built_in() {
        out.push(PatchBank {
            key: bank.key.to_string(),
            title: bank.title.to_string(),
            voices: bank.names.clone(),
        });
    }
    for bank in imported {
        out.push(PatchBank {
            key: format!("user:{}", bank.name),
            title: bank.name.clone(),
            voices: bank
                .voices
                .iter()
                .map(|voice| Tx81zPatch::from_packed(voice).name)
                .collect(),
        });
    }
    out
}

fn find_identity(want: &Tx81zVoice, imported: &[SavedTx81zBank]) -> Option<Tx81zVoice> {
    if want.bank == TX81Z_BANK {
        return tx81z_patches::is_takka(&want.name).then(|| want.clone());
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == want.bank) {
        return bank
            .names
            .iter()
            .any(|name| name == &want.name)
            .then(|| want.clone());
    }
    let bank_name = want.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    bank.voices
        .iter()
        .any(|voice| Tx81zPatch::from_packed(voice).name == want.name)
        .then(|| want.clone())
}

fn patch_for(identity: &Tx81zVoice, imported: &[SavedTx81zBank]) -> Option<Arc<Tx81zPatch>> {
    if identity.bank == TX81Z_BANK {
        let patch = tx81z_patches::takka_voice(&identity.name)?;
        return Some(if identity.name == tx81z_patches::takka_first_name() {
            tx81z_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == identity.bank) {
        let index = bank.names.iter().position(|name| name == &identity.name)?;
        return Some(Arc::new(Tx81zPatch::from_packed(&bank.voices[index])));
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let packed = bank
        .voices
        .iter()
        .find(|voice| Tx81zPatch::from_packed(voice).name == identity.name)?;
    Some(Arc::new(Tx81zPatch::from_packed(packed)))
}

fn default_voice() -> Tx81zVoice {
    Tx81zVoice::takka(tx81z_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaTX81Z`'s `TX81Z INIT`; a missing or unknown bank/voice falls back there too.
pub fn resolve(
    want: Option<&Tx81zVoice>,
    imported: &[SavedTx81zBank],
) -> (Tx81zVoice, Arc<Tx81zPatch>) {
    let Some(want) = want else {
        return (default_voice(), tx81z_patches::takka_first());
    };
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), tx81z_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), tx81z_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &Tx81zVoice, imported: &[SavedTx81zBank]) -> bool {
    find_identity(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &Tx81zVoice, imported: &[SavedTx81zBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "TX81Z voice {} not found; playing {}",
            want.name,
            tx81z_patches::takka_first_name()
        ))
    }
}

/// Fill one TX81Z device against the built-in and imported banks.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedTx81zBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Tx81z) {
        return false;
    }
    let keep_algo = state.take_tx81z_algo_saved();
    let wanted = state.want_tx81z_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.tx81z_voice() {
        if current == desired {
            return false;
        }
        if wanted.is_some() && !has_voice(&desired, imported) && current == default {
            return false;
        }
    }
    let known = wanted.is_none()
        || wanted
            .as_ref()
            .is_some_and(|voice| has_voice(voice, imported));
    let (identity, patch) = resolve(wanted.as_ref(), imported);
    let algo = patch.algorithm;
    state.set_tx81z_patch(patch, identity.clone());
    if known {
        if wanted.is_some() && wanted.as_ref() != Some(&identity) {
            state.set_want_tx81z_patch(Some(identity));
        }
        if !keep_algo {
            state.set_tx81z_algo(algo);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banks_list_the_starter_then_the_bundled_factory_banks() {
        let listed = banks(&[]);
        assert_eq!(listed.len(), 5);
        assert_eq!(listed[0].key, TX81Z_BANK);
        assert_eq!(listed[0].title, TAKKA_TITLE);
        assert_eq!(listed[0].voices.len(), tx81z_patches::TX81Z_COUNT);
        assert_eq!(listed[0].voices[0], tx81z_patches::takka_first_name());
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
    }

    #[test]
    fn each_factory_bank_resolves_to_a_named_patch() {
        for (key, first) in [
            ("factory-a", "GrandPiano"),
            ("factory-b", "Trumpet81Z"),
            ("factory-c", "NylonGuit"),
            ("factory-d", "BaadBreath"),
        ] {
            let (identity, patch) = resolve(
                Some(&Tx81zVoice {
                    bank: key.to_string(),
                    name: first.to_string(),
                }),
                &[],
            );
            assert_eq!(identity.bank, key);
            assert_eq!(identity.name, first);
            assert_eq!(patch.name, first);
        }
    }
}
