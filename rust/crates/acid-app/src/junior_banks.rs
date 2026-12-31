//! The JUNIOR bank catalogue and voice resolution.
//!
//! Provenance: `TakkaJunior` is **original data authored for takka-acid** (`junior_patches`); the
//! bundled factory presets are the Roland Juno-106 factory preset bank, converted from a
//! Java-librarian `.106` download to single-patch SysEx — its source and licence are recorded in
//! `junior_banks/CREDITS.md` (it is Roland's factory data, bundled at the project owner's direction,
//! not CC0), split into ten instrument-type sections by [`FACTORY_SECTIONS`]. Imported banks come
//! from the player's `juno/*.json` folder and are the third source. A Juno-106 patch dump carries no
//! voice name, so an imported voice is named by its 1-based position in its bank (`VOICE 01`,
//! `VOICE 02`, ...); a built-in voice is identified by its name.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use acid_core::junior::{JuniorPatch, PackedJuniorVoice};

use crate::junior_patches;
use crate::patch::PatchBank;
use crate::persist::SavedJunoBank;

/// The bank key of the self-authored `TakkaJunior` starter bank.
pub const JUNIOR_BANK: &str = "junior";
/// The title the self-authored bank shows in the picker.
pub const JUNIOR_TITLE: &str = "TakkaJunior";
/// The legacy bank key of the bundled Roland factory presets, accepted from old saved sessions and
/// normalized to the voice's section key.
pub const FACTORY_BANK: &str = "factory";

/// One instrument-type section of the bundled Roland factory bank.
#[derive(Clone, Copy, Debug)]
struct FactorySection {
    /// The stable bank key `factory:<slug>` this section lists under.
    pub key: &'static str,
    /// The title the picker shows for this section.
    pub title: &'static str,
    /// The factory voice names in this section, in display order.
    pub voices: &'static [&'static str],
}

/// The ten factory sections, covering all 128 factory presets exactly once.
const FACTORY_SECTIONS: [FactorySection; 10] = [
    FactorySection {
        key: "factory:bass",
        title: "Factory Bass",
        voices: &[
            "Bass Pluck",
            "OW Bass",
            "Synth Bass I (unison)",
            "Synth Bass II",
        ],
    },
    FactorySection {
        key: "factory:brass",
        title: "Factory Brass",
        voices: &[
            "Brass",
            "Brass & Strings",
            "Brass Ensemble (A)",
            "Brass Ensemble (B)",
            "Brass III",
            "Brass Set 1",
            "Brass Swell",
            "Fanfare",
            "Meow Brass",
            "Piccolo Trumpet",
            "Trumpet",
        ],
    },
    FactorySection {
        key: "factory:keys",
        title: "Factory Keys",
        voices: &[
            "Chorus Funk",
            "Clav (A)",
            "Clav (B)",
            "Dark Synth Piano",
            "E. Piano with Tremolo",
            "Elect. Piano I",
            "Elect. Piano II",
            "Funky I",
            "Funky II",
            "Funky III",
            "Harpsichord 1",
            "Harpsichord 2",
            "Piano I",
            "Piano II",
            "Resonance Funk",
            "Toy Rhodes",
        ],
    },
    FactorySection {
        key: "factory:plucked",
        title: "Factory Plucked",
        voices: &[
            "Bright Pluck",
            "Dark Pluck",
            "Donald Pluck",
            "Guitar",
            "Koto",
            "Lute",
            "Nylon Guitar",
            "Pizzicato",
            "Pluck Sweep",
            "Surf's Up",
        ],
    },
    FactorySection {
        key: "factory:organ",
        title: "Factory Organ",
        voices: &[
            "Brassy Organ",
            "Calliope",
            "Combo Organ",
            "Frontier Organ",
            "Organ 1",
            "Organ 2",
            "Organ Bell",
            "Organ I",
            "Organ II",
            "Owgan",
            "Reedy Organ",
        ],
    },
    FactorySection {
        key: "factory:strings",
        title: "Factory Strings",
        voices: &[
            "Cello",
            "High Strings (A)",
            "High Strings (B)",
            "Low Dark Strings",
            "Moving Strings",
            "String III",
            "Strings",
            "Violin",
            "Violin (high)",
        ],
    },
    FactorySection {
        key: "factory:winds",
        title: "Factory Winds",
        voices: &[
            "Accordion",
            "Bass clarinet",
            "Bassoon",
            "Clarinet",
            "English Horn",
            "Flute / Horn",
            "Flutes",
            "Piccolo",
            "Recorder",
            "Sharp Reed",
        ],
    },
    FactorySection {
        key: "factory:percussion",
        title: "Factory Percussion",
        voices: &[
            "Celeste* (1 oct.up)",
            "Chorus Bell 2",
            "Chorus Vibes",
            "Chorused Bell",
            "Clock Chimes* (1 oct. up)",
            "Drum Booms* (1 oct. down)",
            "Gong (play low chords)",
            "Hand Claps",
            "High Bells",
            "Melodic Taps",
            "Perc. Pluck",
            "Ping Bell",
            "Pluck Bell",
            "Shaker",
            "Snare Drum (unison)",
            "Space Chimes",
            "Steel Drums",
            "Timpani (unison)",
            "Tom Toms (unison)",
            "Xylophone",
        ],
    },
    FactorySection {
        key: "factory:synth",
        title: "Factory Synth & Pads",
        voices: &[
            "Caverns",
            "Choir",
            "Dark Ensemble",
            "Ethereal",
            "Forbidden Planet",
            "Lead I",
            "Lead II",
            "Lead III",
            "Orchestral Pad",
            "Phase Ensemble",
            "Repeater",
            "Rocket Men (A)",
            "Rocket Men (B)",
            "Sustainer",
            "Synth Pad",
            "Tomita",
        ],
    },
    FactorySection {
        key: "factory:effects",
        title: "Factory Effects",
        voices: &[
            "Auto Release Noise Sweep",
            "Blizzard",
            "Contact Wah",
            "Dust Storm",
            "FX Rise 1",
            "FX Rise 2",
            "FX Sweep",
            "FX Sweep 1",
            "Froggy",
            "Glassy Wah",
            "Going Up",
            "Helicopter",
            "Noise Sweep",
            "Noise Sweep 2",
            "Resonant Rise",
            "Rolling Wah",
            "Sweep I",
            "Sweep II",
            "Thud Wah",
            "Thunder",
            "Wah Release",
        ],
    },
];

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

/// The display name of an imported JUNIOR voice: the SysEx carries none, so the card names each by its 1-based position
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

/// The bundled factory `.syx` and the per-voice names the SysEx cannot carry.
const FACTORY_SYX: &[u8] = include_bytes!("../junior_banks/juno-106-factory.syx");
const FACTORY_NAMES: &str = include_str!("../junior_banks/juno-106-factory.names");

/// The parsed factory presets, cached once.
struct ParsedFactory {
    voices: Vec<PackedJuniorVoice>,
    names: Vec<String>,
}

fn factory() -> &'static ParsedFactory {
    static PARSED: OnceLock<ParsedFactory> = OnceLock::new();
    PARSED.get_or_init(|| {
        let parsed = acid_core::junior::parse_sysex(FACTORY_SYX)
            .expect("the bundled Junior factory bank is valid single-patch SysEx");
        let voices = parsed.voices;
        let names: Vec<String> = FACTORY_NAMES.lines().map(String::from).collect();
        assert_eq!(voices.len(), names.len(), "the bundled Junior factory bank");
        validate_sections(&names);
        ParsedFactory { voices, names }
    })
}

/// Assert the section catalogue covers every parsed factory name exactly once.
fn validate_sections(names: &[String]) {
    let parsed: HashSet<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(parsed.len(), names.len(), "factory voice names are unique");
    let mut sectioned: HashSet<&str> = HashSet::new();
    for section in &FACTORY_SECTIONS {
        assert!(!section.voices.is_empty(), "{} is empty", section.title);
        for name in section.voices {
            assert!(
                sectioned.insert(name),
                "{} lists {name} twice",
                section.title
            );
            assert!(
                parsed.contains(name),
                "{} lists {name}, which is not a factory voice",
                section.title
            );
        }
    }
    assert_eq!(
        sectioned.len(),
        parsed.len(),
        "every factory voice belongs to exactly one section"
    );
}

fn section_with_key(key: &str) -> Option<&'static FactorySection> {
    FACTORY_SECTIONS.iter().find(|section| section.key == key)
}

fn section_of(name: &str) -> Option<&'static FactorySection> {
    FACTORY_SECTIONS
        .iter()
        .find(|section| section.voices.contains(&name))
}

fn is_factory_key(key: &str) -> bool {
    key == FACTORY_BANK || section_with_key(key).is_some()
}

/// Every bank on offer: `TakkaJunior`, the ten factory sections in catalogue order, then imported user banks.
pub fn banks(imported: &[SavedJunoBank]) -> Vec<PatchBank> {
    factory();
    let mut out = Vec::with_capacity(1 + FACTORY_SECTIONS.len() + imported.len());
    out.push(takka_bank());
    for section in &FACTORY_SECTIONS {
        out.push(PatchBank {
            key: section.key.to_string(),
            title: section.title.to_string(),
            voices: section
                .voices
                .iter()
                .map(|name| (*name).to_string())
                .collect(),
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
    if want.bank == FACTORY_BANK {
        let section = section_of(&want.name)?;
        return Some(JuniorVoice {
            bank: section.key.to_string(),
            name: want.name.clone(),
        });
    }
    if let Some(section) = section_with_key(&want.bank) {
        return section
            .voices
            .contains(&want.name.as_str())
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
    if is_factory_key(&identity.bank) {
        let factory = factory();
        let index = factory
            .names
            .iter()
            .position(|name| name == &identity.name)?;
        let mut patch = JuniorPatch::from_packed(&factory.voices[index]);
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
            "JUNIOR voice {} not found; playing {}",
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
    fn the_banks_list_the_starter_then_the_factory_sections() {
        let listed = banks(&[]);
        assert_eq!(listed.len(), 1 + FACTORY_SECTIONS.len());
        assert_eq!(listed[0].key, JUNIOR_BANK);
        assert_eq!(listed[0].title, JUNIOR_TITLE);
        assert_eq!(listed[0].voices.len(), junior_patches::JUNIOR_COUNT);
        assert_eq!(listed[0].voices[0], junior_patches::takka_first_name());
        for (bank, section) in listed[1..].iter().zip(FACTORY_SECTIONS.iter()) {
            assert_eq!(bank.key, section.key);
            assert_eq!(bank.title, section.title);
            assert_eq!(bank.voices.len(), section.voices.len());
            assert_eq!(
                bank.voices,
                section
                    .voices
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect::<Vec<_>>()
            );
        }
        assert_eq!(
            listed[1..].first().map(|bank| bank.key.as_str()),
            Some("factory:bass")
        );
        assert_eq!(
            listed[1..].last().map(|bank| bank.key.as_str()),
            Some("factory:effects")
        );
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
        assert_eq!(identity.bank, "factory:brass");
        assert_eq!(identity.name, "Trumpet");
        assert_eq!(patch.name, "Trumpet");

        let section = JuniorVoice {
            bank: "factory:brass".to_string(),
            name: "Trumpet".to_string(),
        };
        assert!(has_voice(&section, &[]));
        let (identity, patch) = resolve(Some(&section), &[]);
        assert_eq!(identity, section);
        assert_eq!(patch.name, "Trumpet");

        let wrong = JuniorVoice {
            bank: "factory:bass".to_string(),
            name: "Trumpet".to_string(),
        };
        assert!(!has_voice(&wrong, &[]));
    }
}
