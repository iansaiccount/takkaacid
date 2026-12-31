//! The CORGY bank catalogue and voice resolution.
//!
//! Provenance: `TakkaCorgy` is **original data authored for takka-acid** (`corgy_patches`); there
//! is no bundled third-party bank. Imported banks come from the player's `corgy/*.json` folder and
//! are player-supplied; a CORGY program carries its own 10-character name in its packed bytes, so
//! an imported voice is named from that programme name (sanitised) with a unique fallback.

use std::collections::BTreeSet;
use std::sync::Arc;

use acid_core::corgy::{CorgyPatch, PackedCorgyProgram};

use crate::corgy_patches;
use crate::patch::PatchBank;
use crate::persist::SavedCorgyBank;

/// The bank key of the self-authored `TakkaCorgy` starter bank.
pub const CORGY_BANK: &str = "corgy";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaCorgy";

/// One CORGY voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorgyVoice {
    pub bank: String,
    pub name: String,
}

impl CorgyVoice {
    /// A voice in the self-authored `TakkaCorgy` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: CORGY_BANK.to_string(),
            name: name.into(),
        }
    }
}

/// The usable display name carried by one imported program, or `None` when nothing printable is left.
fn sanitise_voice_name(raw: &str) -> Option<String> {
    let mut folded = String::with_capacity(raw.len());
    for character in raw.chars() {
        if (0x20..=0x7e).contains(&(character as u32)) {
            folded.push(character);
        } else {
            folded.push(' ');
        }
    }
    let collapsed = folded.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

/// The unique display names of an imported bank's programs.
///
/// Each program's 10-character name is sanitised to printable ASCII with runs of spaces collapsed;
/// an unusable or empty name falls back to `VOICE nn` (1-based position in the bank). A repeated
/// name takes the first free numeric suffix (`NAME 2`, `NAME 3`, ...).
pub fn imported_voice_names(programs: &[PackedCorgyProgram]) -> Vec<String> {
    let mut used = BTreeSet::new();
    let mut names = Vec::with_capacity(programs.len());
    for (index, program) in programs.iter().enumerate() {
        let raw = CorgyPatch::from_packed(program).program_name();
        let base = sanitise_voice_name(&raw).unwrap_or_else(|| format!("VOICE {:02}", index + 1));
        let mut candidate = base.clone();
        let mut number = 2usize;
        while !used.insert(candidate.clone()) {
            candidate = format!("{base} {number}");
            number += 1;
        }
        names.push(candidate);
    }
    names
}

/// The self-authored `TakkaCorgy` starter bank.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: CORGY_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: corgy_patches::takka_names()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

/// Every bank on offer: `TakkaCorgy`, then imported user banks in list order.
pub fn banks(imported: &[SavedCorgyBank]) -> Vec<PatchBank> {
    let mut out = Vec::with_capacity(1 + imported.len());
    out.push(takka_bank());
    for bank in imported {
        out.push(PatchBank {
            key: format!("user:{}", bank.name),
            title: bank.name.clone(),
            voices: imported_voice_names(&bank.voices),
        });
    }
    out
}

fn find_identity(want: &CorgyVoice, imported: &[SavedCorgyBank]) -> Option<CorgyVoice> {
    if want.bank == CORGY_BANK {
        return corgy_patches::is_takka(&want.name).then(|| want.clone());
    }
    let bank_name = want.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    imported_voice_names(&bank.voices)
        .iter()
        .any(|name| name == &want.name)
        .then(|| want.clone())
}

fn patch_for(identity: &CorgyVoice, imported: &[SavedCorgyBank]) -> Option<Arc<CorgyPatch>> {
    if identity.bank == CORGY_BANK {
        let patch = corgy_patches::takka_voice(&identity.name)?;
        return Some(if identity.name == corgy_patches::takka_first_name() {
            corgy_patches::takka_first()
        } else {
            Arc::new(patch)
        });
    }
    let bank_name = identity.bank.strip_prefix("user:")?;
    let bank = imported.iter().find(|bank| bank.name == bank_name)?;
    let names = imported_voice_names(&bank.voices);
    let index = names.iter().position(|name| name == &identity.name)?;
    let mut patch = CorgyPatch::from_packed(&bank.voices[index]);
    patch.name = identity.name.clone();
    Some(Arc::new(patch))
}

fn default_voice() -> CorgyVoice {
    CorgyVoice::takka(corgy_patches::takka_first_name())
}

/// Resolve a requested voice, returning its normalized identity and compiled patch.
///
/// `None` resolves to `TakkaCorgy`'s `CORGY INIT`; a missing or unknown bank/voice falls back
/// there too.
pub fn resolve(
    want: Option<&CorgyVoice>,
    imported: &[SavedCorgyBank],
) -> (CorgyVoice, Arc<CorgyPatch>) {
    let Some(want) = want else {
        return (default_voice(), corgy_patches::takka_first());
    };
    let Some(identity) = find_identity(want, imported) else {
        return (default_voice(), corgy_patches::takka_first());
    };
    let Some(patch) = patch_for(&identity, imported) else {
        return (default_voice(), corgy_patches::takka_first());
    };
    (identity, patch)
}

/// Whether this bank-qualified voice resolves to a real voice.
pub fn has_voice(voice: &CorgyVoice, imported: &[SavedCorgyBank]) -> bool {
    find_identity(voice, imported).is_some()
}

/// A notice for a requested voice that does not resolve, or `None` when it does.
pub fn missing_notice_with(want: &CorgyVoice, imported: &[SavedCorgyBank]) -> Option<String> {
    if has_voice(want, imported) {
        None
    } else {
        Some(format!(
            "CORGY voice {} not found; playing {}",
            want.name,
            corgy_patches::takka_first_name()
        ))
    }
}

/// Fill one CORGY device against the starter and imported banks.
///
/// Resolving a saved or wanted voice preserves the device's already-applied `amp_env` when it has
/// been moved away from the current patch's seed (the loaded `SavedDevice.amp_env`), so a moved ADSR
/// box survives save/load. An unmoved box — a fresh device seeded from `CORGY INIT`, or a device
/// whose box still matches its current patch — takes the resolved patch's envelope seed.
pub fn fill_if_silent_with(state: &crate::state::SharedState, imported: &[SavedCorgyBank]) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Corgy) {
        return false;
    }
    let wanted = state.want_corgy_patch();
    let default = default_voice();
    let desired = wanted.clone().unwrap_or_else(|| default.clone());
    if let Some(current) = state.corgy_voice() {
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
        .corgy_patch()
        .is_some_and(|patch| amp_env != patch.amp_env().clamped());
    let (identity, patch) = resolve(wanted.as_ref(), imported);
    state.set_corgy_patch(patch, identity.clone());
    if moved {
        state.set_amp_env(amp_env);
    }
    if known && wanted.is_some() && wanted.as_ref() != Some(&identity) {
        state.set_want_corgy_patch(Some(identity));
    }
    true
}
