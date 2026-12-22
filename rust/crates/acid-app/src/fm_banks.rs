//! The FM bank catalogue and voice resolution.
//!
//! `TakkaAcid` is the self-authored bank in `fm_patches`; the twenty built-in banks — the eight DX7 ROMs and the twelve DX7II VRC cartridges — are bundled `.syx` files whose
//! source and licence are recorded in `fm_banks/CREDITS.md`; imported banks come from the player's `fm/*.json` folder.
//! A voice is identified by its bank and name, because real DX7 banks repeat names across banks.

use std::sync::{Arc, OnceLock};

use acid_core::fm::{FmPatch, PackedVoice, sysex};

use crate::fm_patches;
use crate::patch::PatchBank;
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

/// A bundled `.syx` bank and the labels the picker uses for it.
struct BuiltInBank {
    key: &'static str,
    title: &'static str,
    bytes: &'static [u8],
}

const BUILT_IN_BANKS: [BuiltInBank; 20] = [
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
    BuiltInBank {
        key: "vrc1a",
        title: "Pianos & Mallets",
        bytes: include_bytes!("../fm_banks/vrc1001_a32.syx"),
    },
    BuiltInBank {
        key: "vrc1a2",
        title: "Guitars & Basses",
        bytes: include_bytes!("../fm_banks/vrc1001_a64.syx"),
    },
    BuiltInBank {
        key: "vrc1b",
        title: "Plucked & Bells",
        bytes: include_bytes!("../fm_banks/vrc1001_b32.syx"),
    },
    BuiltInBank {
        key: "vrc1b2",
        title: "Harps & Chimes",
        bytes: include_bytes!("../fm_banks/vrc1001_b64.syx"),
    },
    BuiltInBank {
        key: "vrc2a",
        title: "Brass & Strings",
        bytes: include_bytes!("../fm_banks/vrc1002_a32.syx"),
    },
    BuiltInBank {
        key: "vrc2a2",
        title: "Brass & Woodwinds",
        bytes: include_bytes!("../fm_banks/vrc1002_a64.syx"),
    },
    BuiltInBank {
        key: "vrc2b",
        title: "Flutes & Leads",
        bytes: include_bytes!("../fm_banks/vrc1002_b32.syx"),
    },
    BuiltInBank {
        key: "vrc2b2",
        title: "Strings & Orchestra",
        bytes: include_bytes!("../fm_banks/vrc1002_b64.syx"),
    },
    BuiltInBank {
        key: "vrc3a",
        title: "Drums & Percussion",
        bytes: include_bytes!("../fm_banks/vrc1003_a32.syx"),
    },
    BuiltInBank {
        key: "vrc3a2",
        title: "Cymbals & Gongs",
        bytes: include_bytes!("../fm_banks/vrc1003_a64.syx"),
    },
    BuiltInBank {
        key: "vrc3b",
        title: "Taiko & Effects",
        bytes: include_bytes!("../fm_banks/vrc1003_b32.syx"),
    },
    BuiltInBank {
        key: "vrc3b2",
        title: "Sound Effects",
        bytes: include_bytes!("../fm_banks/vrc1003_b64.syx"),
    },
];

/// A parsed bank, cached once.
struct ParsedBank {
    key: &'static str,
    title: &'static str,
    voices: Vec<PackedVoice>,
    names: Vec<String>,
}

fn built_in() -> &'static [ParsedBank] {
    static PARSED: OnceLock<Vec<ParsedBank>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN_BANKS
            .iter()
            .map(|bank| {
                let parsed = sysex::parse_sysex(bank.bytes)
                    .expect("a bundled factory bank is a valid DX7 32-voice SysEx");
                let voices = parsed.voices;
                let names = voices
                    .iter()
                    .map(|voice| FmPatch::from_packed(voice).name)
                    .collect();
                ParsedBank {
                    key: bank.key,
                    title: bank.title,
                    voices,
                    names,
                }
            })
            .collect()
    })
}

/// Every bank on offer: `TakkaAcid`, the twenty built-in banks (eight DX7 ROMs, twelve DX7II VRC cartridges), then imported user banks in list order.
pub fn banks(imported: &[SavedFmBank]) -> Vec<PatchBank> {
    let mut out = Vec::with_capacity(1 + built_in().len() + imported.len());
    out.push(PatchBank {
        key: TAKKA_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: fm_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    });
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
                .map(|voice| FmPatch::from_packed(voice).name)
                .collect(),
        });
    }
    out
}

/// Whether a packed voice carries `name`, matching the codec's trim rule without building a patch.
fn packed_name_matches(packed: &PackedVoice, name: &str) -> bool {
    let mapped = |byte: u8| {
        if (0x20..=0x7e).contains(&byte) {
            byte
        } else {
            b' '
        }
    };
    let bytes = &packed.0[118..128];
    let mut start = 0;
    while start < bytes.len() && mapped(bytes[start]) == b' ' {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && mapped(bytes[end - 1]) == b' ' {
        end -= 1;
    }
    end - start == name.len()
        && bytes[start..end]
            .iter()
            .zip(name.bytes())
            .all(|(&byte, wanted)| mapped(byte) == wanted)
}

fn find_identity(want: &FmVoice, imported: &[SavedFmBank]) -> Option<FmVoice> {
    if want.bank == TAKKA_BANK {
        if fm_patches::is_takka(&want.name) {
            return Some(want.clone());
        }
        // Pre-v29 files had no bank field and resolved imported voices by name through the TakkaAcid bank slot.
        for bank in imported {
            if bank
                .voices
                .iter()
                .any(|packed| packed_name_matches(packed, &want.name))
            {
                return Some(FmVoice {
                    bank: format!("user:{}", bank.name),
                    name: want.name.clone(),
                });
            }
        }
        return None;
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
        .any(|packed| packed_name_matches(packed, &want.name))
        .then(|| want.clone())
}

fn patch_for(identity: &FmVoice, imported: &[SavedFmBank]) -> Option<Arc<FmPatch>> {
    if identity.bank == TAKKA_BANK {
        let patch = fm_patches::takka_voice(&identity.name)?;
        return Some(if patch.name == fm_patches::takka_first_name() {
            fm_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    if let Some(bank) = built_in().iter().find(|bank| bank.key == identity.bank) {
        let index = bank.names.iter().position(|name| name == &identity.name)?;
        return Some(Arc::new(FmPatch::from_packed(&bank.voices[index])));
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let packed = bank
        .voices
        .iter()
        .find(|packed| packed_name_matches(packed, &identity.name))?;
    Some(Arc::new(FmPatch::from_packed(packed)))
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
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), fm_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), fm_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &FmVoice, imported: &[SavedFmBank]) -> bool {
    find_identity(voice, imported).is_some()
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
        if wanted.is_some() && wanted.as_ref() != Some(&identity) {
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
        assert_eq!(parsed.len(), 20);
        for bank in parsed {
            assert_eq!(bank.voices.len(), 32, "{}", bank.title);
        }
        let banks = banks(&[]);
        assert_eq!(banks.len(), 21);
        assert_eq!(banks[0].key, TAKKA_BANK);
        assert_eq!(banks[0].title, TAKKA_TITLE);
        assert_eq!(banks[0].voices.len(), fm_patches::TAKKA_COUNT);
    }
}
