//! The JUNIOR bank catalogue and voice resolution.
//!
//! Provenance: `TakkaJunior` is **original data authored for takka-acid** (`junior_patches`); the one
//! bundled bank, `Factory`, is the Roland Juno-106 factory preset bank, converted from a
//! Java-librarian `.106` download to single-patch SysEx — its source and licence are recorded in
//! `junior_banks/CREDITS.md` (it is Roland's factory data, bundled at the project owner's direction,
//! not CC0). Imported banks come from the player's `juno/*.json` folder and are the third source.
//! A Juno-106 patch dump carries no voice name, so an imported voice is named by its 1-based
//! position in its bank (`VOICE 01`, `VOICE 02`, ...); a built-in voice is identified by its name.

use std::sync::{Arc, OnceLock};

use acid_core::junior::{JuniorPatch, PackedJuniorVoice};

use crate::junior_patches;
use crate::patch::PatchBank;
use crate::persist::SavedJunoBank;

/// The bank key of the self-authored `TakkaJunior` starter bank.
pub const JUNIOR_BANK: &str = "junior";
/// The title the self-authored bank shows in the picker.
pub const JUNIOR_TITLE: &str = "TakkaJunior";
/// The bank key of the bundled Roland factory bank.
pub const FACTORY_BANK: &str = "factory";
/// The title the bundled factory bank shows in the picker.
pub const FACTORY_TITLE: &str = "Factory";

/// One JUNIOR voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JuniorVoice {
    pub bank: String,
    pub name: String,
}

impl JuniorVoice {
    /// A voice in the self-authored `TakkaJunior` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: JUNIOR_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// The display name of an imported Junior voice: the SysEx carries none, so the card names each by its 1-based position
/// in the bank.
pub fn imported_voice_name(index: usize) -> String {
    format!("VOICE {:02}", index + 1)
}

/// The self-authored `TakkaJunior` starter bank.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: JUNIOR_BANK.to_string(),
        title: JUNIOR_TITLE.to_string(),
        voices: junior_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

/// A bundled Junior bank: a `.syx` file and the per-voice names the SysEx cannot carry.
struct BuiltInJuniorBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
    names: &'static str,
}

const BUILT_IN_JUNIOR_BANKS: [BuiltInJuniorBank; 1] = [BuiltInJuniorBank {
    key: FACTORY_BANK,
    title: FACTORY_TITLE,
    bytes: include_bytes!("../junior_banks/juno-106-factory.syx"),
    names: include_str!("../junior_banks/juno-106-factory.names"),
}];

/// A parsed bundled bank, cached once.
struct ParsedJuniorBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<PackedJuniorVoice>,
    names: Vec<String>,
}

fn built_in() -> &'static [ParsedJuniorBank] {
    static PARSED: OnceLock<Vec<ParsedJuniorBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_JUNIOR_BANKS
            .iter()
            .map(|bank| {
                let parsed = acid_core::junior::parse_sysex(bank.bytes)
                    .expect("a bundled Junior bank is valid single-patch SysEx");
                let voices = parsed.voices;
                let names: Vec<String> = bank.names.lines().map(String::from).collect();
                assert_eq!(voices.len(), names.len(), "{}", bank.title);
                ParsedJuniorBank {
                    key: bank.key,
                    title: bank.title,
                    voices,
                    names,
                }
            })
            .collect()
    })
}

/// Every bank on offer: `TakkaJunior`, the bundled `Factory` bank, then imported user banks in list order.
pub fn banks(imported: &[SavedJunoBank]) -> Vec<PatchBank> {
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
            voices: (0..bank.voices.len()).map(imported_voice_name).collect(),
        });
    }
    out
}

fn find_identity(want: &JuniorVoice, imported: &[SavedJunoBank]) -> Option<JuniorVoice> {
    if want.bank == JUNIOR_BANK {
        return junior_patches::is_takka(&want.name).then(|| want.clone());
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
    (0..bank.voices.len())
        .any(|index| imported_voice_name(index) == want.name)
        .then(|| want.clone())
}

fn patch_for(identity: &JuniorVoice, imported: &[SavedJunoBank]) -> Option<Arc<JuniorPatch>> {
    if identity.bank == JUNIOR_BANK {
        let patch = junior_patches::takka_voice(&identity.name)?;
        return Some(if identity.name == junior_patches::takka_first_name() {
            junior_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == identity.bank) {
        let index = bank.names.iter().position(|name| name == &identity.name)?;
        let mut patch = JuniorPatch::from_packed(&bank.voices[index]);
        patch.name = identity.name.clone();
        return Some(Arc::new(patch));
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let index =
        (0..bank.voices.len()).find(|index| imported_voice_name(*index) == identity.name)?;
    let mut patch = JuniorPatch::from_packed(&bank.voices[index]);
    patch.name = identity.name.clone();
    Some(Arc::new(patch))
}

fn default_voice() -> JuniorVoice {
    JuniorVoice::takka(junior_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaJunior`'s `JUNIOR INIT`; a missing or unknown bank/voice falls back there too.
pub fn resolve(
    want: Option<&JuniorVoice>,
    imported: &[SavedJunoBank],
) -> (JuniorVoice, Arc<JuniorPatch>) {
    let Some(want) = want else {
        return (default_voice(), junior_patches::takka_first());
    };
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), junior_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), junior_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &JuniorVoice, imported: &[SavedJunoBank]) -> bool {
    find_identity(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &JuniorVoice, imported: &[SavedJunoBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "Junior voice {} not found; playing {}",
            want.name,
            junior_patches::takka_first_name()
        ))
    }
}

/// Fill one Junior device against the built-in and imported banks.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedJunoBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Junior) {
        return false;
    }
    let wanted = state.want_junior_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.junior_voice() {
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
    state.set_junior_patch(patch, identity.clone());
    if known && wanted.is_some() && wanted.as_ref() != Some(&identity) {
        state.set_want_junior_patch(Some(identity));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banks_list_the_starter_then_the_bundled_factory_bank() {
        let listed = banks(&[]);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].key, JUNIOR_BANK);
        assert_eq!(listed[0].title, JUNIOR_TITLE);
        assert_eq!(listed[0].voices.len(), junior_patches::JUNIOR_COUNT);
        assert_eq!(listed[0].voices[0], junior_patches::takka_first_name());
        assert_eq!(listed[1].key, FACTORY_BANK);
        assert_eq!(listed[1].title, FACTORY_TITLE);
        assert_eq!(listed[1].voices.len(), 128);
        assert_eq!(listed[1].voices[0], "Accordion");
        assert_eq!(listed[1].voices[127], "Xylophone");
    }

    #[test]
    fn the_factory_bank_resolves_to_a_named_patch() {
        let (identity, patch) = resolve(
            Some(&JuniorVoice {
                bank: FACTORY_BANK.to_string(),
                name: "Trumpet".to_string(),
            }),
            &[],
        );
        assert_eq!(identity.bank, FACTORY_BANK);
        assert_eq!(identity.name, "Trumpet");
        assert_eq!(patch.name, "Trumpet");
    }
}
