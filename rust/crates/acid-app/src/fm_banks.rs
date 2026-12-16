//! The FM bank catalogue and voice resolution.
//!
//! `TakkaAcid` is the self-authored bank in `fm_patches`; the eight built-in ROM banks are bundled `.syx` files whose
//! source and licence are recorded in `fm_banks/CREDITS.md`; imported banks come from the player's `fm/*.json` folder.
//! A voice is identified by its bank and name, because real DX7 banks repeat names across banks.

use std::sync::{Arc, OnceLock};

use acid_core::fm::{FmPatch, sysex};

use crate::fm_patches;
use crate::persist::SavedFmBank;

/// The bank key of the self-authored `TakkaAcid` bank.
pub const TAKKA_BANK: &str = "takka";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaAcid";

/// One FM voice, identified by its bank and DX7 name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FmVoice {
    pub bank: String,
    pub name: String,
}

impl FmVoice {
    /// A voice in the `TakkaAcid` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: TAKKA_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// One bank in the picker: stable key, displayed title and voices in bank order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FmBank {
    pub key: String,
    pub title: String,
    pub voices: Vec<String>,
}

/// A bundled `.syx` bank and the labels the picker uses for it.
struct BuiltInBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
}

const BUILT_IN_BANKS: [BuiltInBank; 8] = [
    BuiltInBank {
        key: "rom1a",
        title: "Master (EU/JP)",
        bytes: include_bytes!("../fm_banks/rom1a.syx"),
    },
    BuiltInBank {
        key: "rom1b",
        title: "Keyboard & Plucked",
        bytes: include_bytes!("../fm_banks/rom1b.syx"),
    },
    BuiltInBank {
        key: "rom2a",
        title: "Orchestral & Percussive",
        bytes: include_bytes!("../fm_banks/rom2a.syx"),
    },
    BuiltInBank {
        key: "rom2b",
        title: "Synth, Complex & Effects",
        bytes: include_bytes!("../fm_banks/rom2b.syx"),
    },
    BuiltInBank {
        key: "rom3a",
        title: "Master (US)",
        bytes: include_bytes!("../fm_banks/rom3a.syx"),
    },
    BuiltInBank {
        key: "rom3b",
        title: "Keyboard & Plucked (2)",
        bytes: include_bytes!("../fm_banks/rom3b.syx"),
    },
    BuiltInBank {
        key: "rom4a",
        title: "Orchestral & Percussive (2)",
        bytes: include_bytes!("../fm_banks/rom4a.syx"),
    },
    BuiltInBank {
        key: "rom4b",
        title: "Synth, Complex & Effects (2)",
        bytes: include_bytes!("../fm_banks/rom4b.syx"),
    },
];

/// A parsed bank, cached once.
struct ParsedBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<acid_core::fm::PackedVoice>,
}

fn built_in() -> &'static [ParsedBank] {
    static PARSED: OnceLock<Vec<ParsedBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_BANKS
            .iter()
            .map(|bank| {
                let parsed = sysex::parse_sysex(bank.bytes)
                    .expect("a bundled factory bank is a valid DX7 32-voice SysEx");
                ParsedBank {
                    key: bank.key,
                    title: bank.title,
                    voices: parsed.voices,
                }
            })
            .collect()
    })
}

fn voice_from_packed(packed: &acid_core::fm::PackedVoice) -> FmPatch {
    FmPatch::from_packed(packed)
}

/// Every bank on offer: `TakkaAcid`, the eight built-in factory banks, then imported user banks in list order.
pub fn banks(imported: &[SavedFmBank]) -> Vec<FmBank> {
    let mut out = Vec::with_capacity(1 + built_in().len() + imported.len());
    out.push(FmBank {
        key: TAKKA_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: fm_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    });
    for bank in built_in() {
        out.push(FmBank {
            key: bank.key.to_string(),
            title: bank.title.to_string(),
            voices: bank
                .voices
                .iter()
                .map(|voice| voice_from_packed(voice).name)
                .collect(),
        });
    }
    for bank in imported {
        out.push(FmBank {
            key: format!("user:{}", bank.name),
            title: bank.name.clone(),
            voices: bank
                .voices
                .iter()
                .map(|voice| voice_from_packed(voice).name)
                .collect(),
        });
    }
    out
}

fn takka_voice(want: &FmVoice) -> Option<Arc<FmPatch>> {
    let patch = fm_patches::takka_voice(&want.name)?;
    Some(if patch.name == fm_patches::takka_first_name() {
        fm_patches::takka_first()
    } else {
        Arc::new(patch)
    })
}

fn built_in_voice(want: &FmVoice) -> Option<Arc<FmPatch>> {
    let bank = built_in().iter().find(|bank| bank.key == want.bank)?;
    bank.voices.iter().find_map(|packed| {
        let patch = voice_from_packed(packed);
        (patch.name == want.name).then_some(Arc::new(patch))
    })
}

fn imported_voice(want: &FmVoice, imported: &[SavedFmBank]) -> Option<Arc<FmPatch>> {
    let bank_name = want.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    bank.voices.iter().find_map(|packed| {
        let patch = voice_from_packed(packed);
        (patch.name == want.name).then_some(Arc::new(patch))
    })
}

fn find(want: &FmVoice, imported: &[SavedFmBank]) -> Option<(FmVoice, Arc<FmPatch>)> {
    if want.bank == TAKKA_BANK {
        if let Some(patch) = takka_voice(want) {
            return Some((want.clone(), patch));
        }
        // Pre-v29 files had no bank field and resolved imported voices by name through the TakkaAcid bank slot.
        for bank in imported {
            for packed in &bank.voices {
                let patch = voice_from_packed(packed);
                if patch.name == want.name {
                    return Some((
                        FmVoice {
                            bank: format!("user:{}", bank.name),
                            name: patch.name.clone(),
                        },
                        Arc::new(patch),
                    ));
                }
            }
        }
        return None;
    }
    if let Some(patch) = built_in_voice(want) {
        return Some((want.clone(), patch));
    }
    imported_voice(want, imported).map(|patch| (want.clone(), patch))
}

fn default_voice() -> FmVoice {
    FmVoice::takka(fm_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaAcid`'s `FM INIT`; a missing or unknown bank/voice falls back there too. A legacy request
/// carrying the `takka` bank for a name that is not a `TakkaAcid` voice searches imported banks by name, preserving
/// v28 behaviour.
pub fn resolve(want: Option<&FmVoice>, imported: &[SavedFmBank]) -> (FmVoice, Arc<FmPatch>) {
    let Some(want) = want else {
        return (default_voice(), fm_patches::takka_first());
    };
    find(want, imported).unwrap_or_else(|| (default_voice(), fm_patches::takka_first()))
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &FmVoice, imported: &[SavedFmBank]) -> bool {
    find(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &FmVoice, imported: &[SavedFmBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "FM voice {} not found; playing {}",
            want.name,
            fm_patches::takka_first_name()
        ))
    }
}

/// Fill one FM device against the built-in and imported banks, keeping a saved `ALGO` override.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedFmBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Fm) {
        return false;
    }
    let keep_algo = state.take_fm_algo_saved();
    let wanted = state.want_fm_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.fm_voice() {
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
    state.set_fm_patch(patch, identity.clone());
    if known {
        if wanted.as_ref() != Some(&identity) {
            state.set_want_fm_patch(Some(identity));
        }
        if !keep_algo {
            state.set_fm_algo(algo);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_banks_parse_to_thirty_two_voices_each() {
        let parsed = built_in();
        assert_eq!(parsed.len(), 8);
        for bank in parsed {
            assert_eq!(bank.voices.len(), 32, "{}", bank.title);
        }
        let banks = banks(&[]);
        assert_eq!(banks.len(), 9);
        assert_eq!(banks[0].key, TAKKA_BANK);
        assert_eq!(banks[0].title, TAKKA_TITLE);
        assert_eq!(banks[0].voices.len(), fm_patches::TAKKA_COUNT);
    }
}
