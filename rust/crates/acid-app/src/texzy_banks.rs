//! The TEXZY bank catalogue and voice resolution.
//!
//! Provenance: `TakkaTexzy` is **original data authored for takka-acid** (`texzy_patches`); the
//! four bundled factory banks A–D are the Yamaha TX81Z factory preset banks — their source and
//! licence are recorded in `texzy_banks/CREDITS.md` (they are Yamaha's factory data, bundled at
//! the project owner's direction, not CC0). Imported banks come from the player's
//! `tx81z/*.json` folder and are the third source. Unlike the Juno-106 patch dump, a TEXZY VMEM
//! voice carries its name inline, so an imported voice is identified by the name the voice
//! itself carries.

use std::sync::{Arc, OnceLock};

use acid_core::texzy::{PackedTexzyVoice, TexzyPatch};

use crate::patch::PatchBank;
use crate::persist::SavedTx81zBank;
use crate::texzy_patches;

/// The bank key of the self-authored `TakkaTexzy` starter bank.
pub const TEXZY_BANK: &str = "texzy";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaTexzy";

/// One TEXZY voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TexzyVoice {
    pub bank: String,
    pub name: String,
}

impl TexzyVoice {
    /// A voice in the self-authored `TakkaTexzy` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: TEXZY_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// The self-authored `TakkaTexzy` starter bank.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: TEXZY_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: texzy_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

/// A bundled TEXZY bank: a `.syx` file whose VMEM voices carry their own names.
struct BuiltInTexzyBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
}

const BUILT_IN_TEXZY_BANKS: [BuiltInTexzyBank; 4] = [
    BuiltInTexzyBank {
        key: "factory-a",
        title: "Factory A",
        bytes: include_bytes!("../texzy_banks/tx81z-factory-a.syx"),
    },
    BuiltInTexzyBank {
        key: "factory-b",
        title: "Factory B",
        bytes: include_bytes!("../texzy_banks/tx81z-factory-b.syx"),
    },
    BuiltInTexzyBank {
        key: "factory-c",
        title: "Factory C",
        bytes: include_bytes!("../texzy_banks/tx81z-factory-c.syx"),
    },
    BuiltInTexzyBank {
        key: "factory-d",
        title: "Factory D",
        bytes: include_bytes!("../texzy_banks/tx81z-factory-d.syx"),
    },
];

/// A parsed bundled bank, cached once.
struct ParsedTexzyBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<PackedTexzyVoice>,
    names: Vec<String>,
}

fn built_in() -> &'static [ParsedTexzyBank] {
    static PARSED: OnceLock<Vec<ParsedTexzyBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_TEXZY_BANKS
            .iter()
            .map(|bank| {
                let parsed = acid_core::texzy::parse_sysex(bank.bytes)
                    .expect("a bundled TEXZY bank is a valid 32-voice VMEM SysEx");
                let voices = parsed.voices;
                let names = voices
                    .iter()
                    .map(|voice| TexzyPatch::from_packed(voice).name)
                    .collect();
                ParsedTexzyBank {
                    key: bank.key,
                    title: bank.title,
                    voices,
                    names,
                }
            })
            .collect()
    })
}

/// Every bank on offer: `TakkaTexzy`, the four bundled factory banks, then imported user banks in list order.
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
                .map(|voice| TexzyPatch::from_packed(voice).name)
                .collect(),
        });
    }
    out
}

fn find_identity(want: &TexzyVoice, imported: &[SavedTx81zBank]) -> Option<TexzyVoice> {
    if want.bank == TEXZY_BANK {
        return texzy_patches::is_takka(&want.name).then(|| want.clone());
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
        .any(|voice| TexzyPatch::from_packed(voice).name == want.name)
        .then(|| want.clone())
}

fn patch_for(identity: &TexzyVoice, imported: &[SavedTx81zBank]) -> Option<Arc<TexzyPatch>> {
    if identity.bank == TEXZY_BANK {
        let patch = texzy_patches::takka_voice(&identity.name)?;
        return Some(if identity.name == texzy_patches::takka_first_name() {
            texzy_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == identity.bank) {
        let index = bank.names.iter().position(|name| name == &identity.name)?;
        return Some(Arc::new(TexzyPatch::from_packed(&bank.voices[index])));
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let packed = bank
        .voices
        .iter()
        .find(|voice| TexzyPatch::from_packed(voice).name == identity.name)?;
    Some(Arc::new(TexzyPatch::from_packed(packed)))
}

fn default_voice() -> TexzyVoice {
    TexzyVoice::takka(texzy_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaTexzy`'s `TEXZY INIT`; a missing or unknown bank/voice falls back there too.
pub fn resolve(
    want: Option<&TexzyVoice>,
    imported: &[SavedTx81zBank],
) -> (TexzyVoice, Arc<TexzyPatch>) {
    let Some(want) = want else {
        return (default_voice(), texzy_patches::takka_first());
    };
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), texzy_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), texzy_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &TexzyVoice, imported: &[SavedTx81zBank]) -> bool {
    find_identity(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &TexzyVoice, imported: &[SavedTx81zBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "TEXZY voice {} not found; playing {}",
            want.name,
            texzy_patches::takka_first_name()
        ))
    }
}

/// Fill one TEXZY device against the built-in and imported banks.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedTx81zBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Texzy) {
        return false;
    }
    let keep_algo = state.take_texzy_algo_saved();
    let wanted = state.want_texzy_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.texzy_voice() {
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
    state.set_texzy_patch(patch, identity.clone());
    if known {
        if wanted.is_some() && wanted.as_ref() != Some(&identity) {
            state.set_want_texzy_patch(Some(identity));
        }
        if !keep_algo {
            state.set_texzy_algo(algo);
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
        assert_eq!(listed[0].key, TEXZY_BANK);
        assert_eq!(listed[0].title, TAKKA_TITLE);
        assert_eq!(listed[0].voices.len(), texzy_patches::TEXZY_COUNT);
        assert_eq!(listed[0].voices[0], texzy_patches::takka_first_name());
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
                Some(&TexzyVoice {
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
