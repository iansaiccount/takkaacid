//! The Electronic bank: sixteen patches built over FM pianos, synth basses and leads, pads and a synth drum kit.
//!
//! `FM PIANO` and `FM KEYS` share the TX81Z FM piano register set already in the pool; `SYNTH BASS` and `ACID BASS` use
//! the FreePats synth bass sets; `BASS AND LEAD` is a real keyboard split with the electric bass below middle C and the
//! synth lead above it. `SYNTH STRINGS`, `SYNTH CHOIR` and `SYNTH PAD` loop their sustained FreePats recordings.
//! `ELECTRO KIT` maps four unpitched drum-machine one-shots across the keyboard, with each nominal root at the start of
//! its zone so every key plays at or above the recorded speed.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The shared three-register TX81Z FM piano set, the same recordings `TakkaSampler`'s FM patches use.
const FM_PIANO_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("rhodes-low"),
        root_hz: 32.23,
        key_low: 0,
        key_high: 41,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("rhodes-mid"),
        root_hz: 260.74,
        key_low: 42,
        key_high: 71,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("rhodes-high"),
        root_hz: 1045.90,
        key_low: 72,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The synth lead recording, shared by `SYNTH LEAD` and `SAW LEAD` with different tone launches.
const LEAD_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("synth-lead-mid"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The bass-low, lead-high keyboard split: the electric bass below middle C, the synth lead above it.
const BASS_AND_LEAD_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("bass-round"),
        root_hz: 64.45,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("synth-lead-mid"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The synth choir register shared by `SYNTH CHOIR` and `SYNTH PAD`: one looped choir pad.
const CHOIR_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("choir-mid"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The four-zone electro kit, each zone rooted at the key where its one-shot plays at recorded speed.
const ELECTRO_KIT_ZONES: [ZoneSpec; 4] = [
    ZoneSpec {
        sample: SampleSource::Bundled("kit-kick"),
        root_hz: 8.18,
        key_low: 0,
        key_high: 35,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("kit-snare"),
        root_hz: 65.41,
        key_low: 36,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("kit-hat"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 83,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("kit-clap"),
        root_hz: 1046.50,
        key_low: 84,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

pub const FM_PIANO: PatchSpec = PatchSpec {
    name: "FM PIANO",
    zones: &FM_PIANO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.8,
        resonance: 0.18,
        env_mod: 0.45,
        decay: 0.6,
        accent: 0.4,
    },
};

pub const FM_KEYS: PatchSpec = PatchSpec {
    name: "FM KEYS",
    zones: &FM_PIANO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.22,
        env_mod: 0.32,
        decay: 0.72,
        accent: 0.3,
    },
};

pub const TX_CLAVISYNTH: PatchSpec = PatchSpec {
    name: "TX CLAVISYNTH",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("clavisynth-mid"),
        root_hz: 1046.50,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.3,
        env_mod: 0.5,
        decay: 0.55,
        accent: 0.42,
    },
};

pub const SYNTH_BASS: PatchSpec = PatchSpec {
    name: "SYNTH BASS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("synth-bass-mid"),
        root_hz: 65.41,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.4,
        env_mod: 0.55,
        decay: 0.5,
        accent: 0.45,
    },
};

pub const ACID_BASS: PatchSpec = PatchSpec {
    name: "ACID BASS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("acid-bass-mid"),
        root_hz: 65.41,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.3,
        resonance: 0.82,
        env_mod: 0.72,
        decay: 0.35,
        accent: 0.7,
    },
};

pub const SYNTH_LEAD: PatchSpec = PatchSpec {
    name: "SYNTH LEAD",
    zones: &LEAD_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.35,
        env_mod: 0.5,
        decay: 0.45,
        accent: 0.5,
    },
};

pub const SQUARE_LEAD: PatchSpec = PatchSpec {
    name: "SQUARE LEAD",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("square-lead-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.28,
        env_mod: 0.42,
        decay: 0.5,
        accent: 0.45,
    },
};

pub const SAW_LEAD: PatchSpec = PatchSpec {
    name: "SAW LEAD",
    zones: &LEAD_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.82,
        resonance: 0.32,
        env_mod: 0.55,
        decay: 0.42,
        accent: 0.52,
    },
};

pub const BASS_AND_LEAD: PatchSpec = PatchSpec {
    name: "BASS AND LEAD",
    zones: &BASS_AND_LEAD_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.45,
        env_mod: 0.55,
        decay: 0.45,
        accent: 0.55,
    },
};

pub const SYNTH_BRASS: PatchSpec = PatchSpec {
    name: "SYNTH BRASS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("synth-brass-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.3,
        env_mod: 0.48,
        decay: 0.58,
        accent: 0.42,
    },
};

pub const SYNTH_STRINGS: PatchSpec = PatchSpec {
    name: "SYNTH STRINGS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("synth-strings-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: true,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.45,
        resonance: 0.2,
        env_mod: 0.15,
        decay: 0.85,
        accent: 0.15,
    },
};

pub const SYNTH_CHOIR: PatchSpec = PatchSpec {
    name: "SYNTH CHOIR",
    zones: &CHOIR_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.22,
        env_mod: 0.12,
        decay: 0.88,
        accent: 0.12,
    },
};

pub const SYNTH_PAD: PatchSpec = PatchSpec {
    name: "SYNTH PAD",
    zones: &CHOIR_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.34,
        resonance: 0.28,
        env_mod: 0.1,
        decay: 0.92,
        accent: 0.1,
    },
};

pub const SYNTH_BELL: PatchSpec = PatchSpec {
    name: "SYNTH BELL",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("bell-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.86,
        resonance: 0.28,
        env_mod: 0.5,
        decay: 0.55,
        accent: 0.4,
    },
};

pub const FIFTHS: PatchSpec = PatchSpec {
    name: "FIFTHS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("fifths-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.3,
        env_mod: 0.45,
        decay: 0.5,
        accent: 0.45,
    },
};

pub const ELECTRO_KIT: PatchSpec = PatchSpec {
    name: "ELECTRO KIT",
    zones: &ELECTRO_KIT_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.28,
        env_mod: 0.15,
        decay: 0.5,
        accent: 0.35,
    },
};

/// The `Electronic` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    FM_PIANO,
    FM_KEYS,
    TX_CLAVISYNTH,
    SYNTH_BASS,
    ACID_BASS,
    SYNTH_LEAD,
    SQUARE_LEAD,
    SAW_LEAD,
    BASS_AND_LEAD,
    SYNTH_BRASS,
    SYNTH_STRINGS,
    SYNTH_CHOIR,
    SYNTH_PAD,
    SYNTH_BELL,
    FIFTHS,
    ELECTRO_KIT,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler_patches::POOL;

    fn sample_name(zone: &ZoneSpec) -> &'static str {
        match zone.sample {
            SampleSource::Bundled(name) => name,
        }
    }

    #[test]
    fn the_electronic_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "FM PIANO",
                "FM KEYS",
                "TX CLAVISYNTH",
                "SYNTH BASS",
                "ACID BASS",
                "SYNTH LEAD",
                "SQUARE LEAD",
                "SAW LEAD",
                "BASS AND LEAD",
                "SYNTH BRASS",
                "SYNTH STRINGS",
                "SYNTH CHOIR",
                "SYNTH PAD",
                "SYNTH BELL",
                "FIFTHS",
                "ELECTRO KIT",
            ]
        );
    }

    #[test]
    fn fm_piano_and_fm_keys_share_the_three_register_fm_piano_set() {
        assert_eq!(FM_PIANO.zones.len(), 3);
        assert_eq!(FM_KEYS.zones.len(), 3);
        for (piano, keys) in FM_PIANO.zones.iter().zip(FM_KEYS.zones) {
            assert_eq!(sample_name(piano), sample_name(keys));
            assert_eq!(piano.key_low, keys.key_low);
            assert_eq!(piano.key_high, keys.key_high);
            assert_eq!(piano.root_hz, keys.root_hz);
        }
    }

    #[test]
    fn bass_and_lead_splits_the_keyboard_below_middle_c() {
        assert_eq!(BASS_AND_LEAD.zones.len(), 2);
        let bass = &BASS_AND_LEAD.zones[0];
        let lead = &BASS_AND_LEAD.zones[1];
        assert_eq!((bass.key_low, bass.key_high), (0, 59));
        assert_eq!((lead.key_low, lead.key_high), (60, 127));
        assert_eq!(sample_name(bass), "bass-round");
        assert_eq!(sample_name(lead), "synth-lead-mid");
        assert_ne!(sample_name(bass), sample_name(lead));
    }

    #[test]
    fn the_sustained_patches_loop_their_recordings() {
        for patch in [&SYNTH_STRINGS, &SYNTH_CHOIR, &SYNTH_PAD] {
            assert!(
                patch.zones.iter().all(|zone| zone.looped),
                "{} holds a zone that is not looped",
                patch.name
            );
        }
    }

    #[test]
    fn electro_kit_is_four_unpitched_zones_rooted_at_their_starts() {
        assert_eq!(ELECTRO_KIT.zones.len(), 4);
        for (index, zone) in ELECTRO_KIT.zones.iter().enumerate() {
            let name = sample_name(zone);
            let entry = POOL
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| panic!("ELECTRO KIT names {name}, missing from POOL"));
            assert!(
                !entry.pitched,
                "{name} is a drum one-shot, not a pitched note"
            );
            let start_hz = 440.0 * 2.0_f32.powf((zone.key_low as f32 - 69.0) / 12.0);
            assert!(
                (zone.root_hz - start_hz).abs() < 0.05,
                "{name} is rooted at {:.2} Hz, not at its zone start {start_hz:.2} Hz",
                zone.root_hz
            );
            let expected_high = if index == ELECTRO_KIT.zones.len() - 1 {
                127
            } else {
                ELECTRO_KIT.zones[index + 1].key_low - 1
            };
            assert_eq!(
                zone.key_high, expected_high,
                "{name} leaves a gap in the kit"
            );
        }
        assert_eq!(ELECTRO_KIT.zones[0].key_low, 0);
    }
}
