//! The CEAZY bank catalogue and voice resolution.
//!
//! Provenance: `TakkaCeazy` is **original data authored for takka-acid** (`ceazy_patches`);
//! the ten bundled banks (`bass`, `lead`, `organ`, `keys-pluck`, `bells-mallets`,
//! `pads-strings`, `brass-horns`, `drums-percussion`, `sound-fx`, `user-misc`) are 232 voices
//! from the public SynthLib CZ patch library, bundled at the project owner's direction as a
//! documented exception (not CC0); their source URL, contributor per voice and the exception are
//! recorded in `ceazy_banks/CREDITS.md`. Imported banks come from the player's `ceazy/*.json`
//! folder and are the third source. A CZ SysEx voice carries no name, so an imported voice is
//! named by its 1-based position in its bank (`VOICE 01`, `VOICE 02`, ...); a built-in voice is
//! identified by its name.

use std::sync::{Arc, OnceLock};

use acid_core::ceazy::{CeazyPatch, PackedCeazyVoice};

use crate::ceazy_patches;
use crate::patch::PatchBank;
use crate::persist::SavedCeazyBank;

/// The bank key of the self-authored `TakkaCeazy` starter bank.
pub const CEAZY_BANK: &str = "ceazy";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaCeazy";

/// One CEAZY voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeazyVoice {
    pub bank: String,
    pub name: String,
}

impl CeazyVoice {
    /// A voice in the self-authored `TakkaCeazy` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: CEAZY_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// The display name of an imported CEAZY voice: the SysEx carries none, so the card names
/// each by its 1-based position in the bank.
pub fn imported_voice_name(index: usize) -> String {
    format!("VOICE {:02}", index + 1)
}

/// The self-authored `TakkaCeazy` starter bank.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: CEAZY_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: ceazy_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

/// A bundled CEAZY bank: a `.syx` file and the per-voice names the SysEx cannot carry.
struct BuiltInCeazyBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
    names: &'static str,
}

const BUILT_IN_CEAZY_BANKS: [BuiltInCeazyBank; 10] = [
    BuiltInCeazyBank {
        key: "bass",
        title: "Bass",
        bytes: include_bytes!("../ceazy_banks/bass.syx"),
        names: include_str!("../ceazy_banks/bass.names"),
    },
    BuiltInCeazyBank {
        key: "lead",
        title: "Lead",
        bytes: include_bytes!("../ceazy_banks/lead.syx"),
        names: include_str!("../ceazy_banks/lead.names"),
    },
    BuiltInCeazyBank {
        key: "organ",
        title: "Organ",
        bytes: include_bytes!("../ceazy_banks/organ.syx"),
        names: include_str!("../ceazy_banks/organ.names"),
    },
    BuiltInCeazyBank {
        key: "keys-pluck",
        title: "Keys & Pluck",
        bytes: include_bytes!("../ceazy_banks/keys-pluck.syx"),
        names: include_str!("../ceazy_banks/keys-pluck.names"),
    },
    BuiltInCeazyBank {
        key: "bells-mallets",
        title: "Bells & Mallets",
        bytes: include_bytes!("../ceazy_banks/bells-mallets.syx"),
        names: include_str!("../ceazy_banks/bells-mallets.names"),
    },
    BuiltInCeazyBank {
        key: "pads-strings",
        title: "Pads & Strings",
        bytes: include_bytes!("../ceazy_banks/pads-strings.syx"),
        names: include_str!("../ceazy_banks/pads-strings.names"),
    },
    BuiltInCeazyBank {
        key: "brass-horns",
        title: "Brass & Horns",
        bytes: include_bytes!("../ceazy_banks/brass-horns.syx"),
        names: include_str!("../ceazy_banks/brass-horns.names"),
    },
    BuiltInCeazyBank {
        key: "drums-percussion",
        title: "Drums & Percussion",
        bytes: include_bytes!("../ceazy_banks/drums-percussion.syx"),
        names: include_str!("../ceazy_banks/drums-percussion.names"),
    },
    BuiltInCeazyBank {
        key: "sound-fx",
        title: "Sound FX",
        bytes: include_bytes!("../ceazy_banks/sound-fx.syx"),
        names: include_str!("../ceazy_banks/sound-fx.names"),
    },
    BuiltInCeazyBank {
        key: "user-misc",
        title: "User & Misc",
        bytes: include_bytes!("../ceazy_banks/user-misc.syx"),
        names: include_str!("../ceazy_banks/user-misc.names"),
    },
];

/// A parsed bundled bank, cached once.
struct ParsedCeazyBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<PackedCeazyVoice>,
    names: Vec<String>,
}

fn built_in() -> &'static [ParsedCeazyBank] {
    static PARSED: OnceLock<Vec<ParsedCeazyBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_CEAZY_BANKS
            .iter()
            .map(|bank| {
                let parsed = acid_core::ceazy::parse_sysex(bank.bytes)
                    .expect("a bundled CEAZY bank is valid single-voice SysEx");
                let voices = parsed.voices;
                let names: Vec<String> = bank.names.lines().map(String::from).collect();
                assert_eq!(voices.len(), names.len(), "{}", bank.title);
                ParsedCeazyBank {
                    key: bank.key,
                    title: bank.title,
                    voices,
                    names,
                }
            })
            .collect()
    })
}

/// Every bank on offer: `TakkaCeazy`, the ten bundled SynthLib banks, then imported user banks
/// in list order.
pub fn banks(imported: &[SavedCeazyBank]) -> Vec<PatchBank> {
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

fn find_identity(want: &CeazyVoice, imported: &[SavedCeazyBank]) -> Option<CeazyVoice> {
    if want.bank == CEAZY_BANK {
        return ceazy_patches::is_takka(&want.name).then(|| want.clone());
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

fn patch_for(identity: &CeazyVoice, imported: &[SavedCeazyBank]) -> Option<Arc<CeazyPatch>> {
    if identity.bank == CEAZY_BANK {
        let patch = ceazy_patches::takka_voice(&identity.name)?;
        return Some(if identity.name == ceazy_patches::takka_first_name() {
            ceazy_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == identity.bank) {
        let index = bank.names.iter().position(|name| name == &identity.name)?;
        let mut patch = CeazyPatch::from_packed(&bank.voices[index]);
        patch.name = identity.name.clone();
        return Some(Arc::new(patch));
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let index =
        (0..bank.voices.len()).find(|index| imported_voice_name(*index) == identity.name)?;
    let mut patch = CeazyPatch::from_packed(&bank.voices[index]);
    patch.name = identity.name.clone();
    Some(Arc::new(patch))
}

fn default_voice() -> CeazyVoice {
    CeazyVoice::takka(ceazy_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaCeazy`'s `CEAZY INIT`; a missing or unknown bank/voice falls back
/// there too.
pub fn resolve(
    want: Option<&CeazyVoice>,
    imported: &[SavedCeazyBank],
) -> (CeazyVoice, Arc<CeazyPatch>) {
    let Some(want) = want else {
        return (default_voice(), ceazy_patches::takka_first());
    };
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), ceazy_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), ceazy_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &CeazyVoice, imported: &[SavedCeazyBank]) -> bool {
    find_identity(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &CeazyVoice, imported: &[SavedCeazyBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "CEAZY voice {} not found; playing {}",
            want.name,
            ceazy_patches::takka_first_name()
        ))
    }
}

/// Fill one CEAZY device against the built-in and imported banks.
///
/// Resolving a saved or wanted voice preserves the device's already-applied `amp_env` when it has
/// been moved away from the current patch's seed (the loaded `SavedDevice.amp_env`), so a moved ADSR
/// box survives save/load. An unmoved box — a fresh device seeded from `CEAZY INIT`, or a device
/// whose box still matches its current patch — takes the resolved patch's envelope seed.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedCeazyBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Ceazy) {
        return false;
    }
    let wanted = state.want_ceazy_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.ceazy_voice() {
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
    let amp_env = state.amp_env();
    let moved = state
        .ceazy_patch()
        .is_some_and(|patch| amp_env != patch.amp_env().clamped());
    let (identity, patch) = resolve(wanted.as_ref(), imported);
    state.set_ceazy_patch(patch, identity.clone());
    if moved {
        state.set_amp_env(amp_env);
    }
    if known && wanted.is_some() && wanted.as_ref() != Some(&identity) {
        state.set_want_ceazy_patch(Some(identity));
    }
    true
}
