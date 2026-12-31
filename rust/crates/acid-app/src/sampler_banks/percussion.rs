//! The Percussion bank: sixteen patches built over mallets, hand drums and unpitched percussion one-shots.
//!
//! `MARIMBA` reuses the VCSL hard-mallet register set already in the pool; the vibraphone, xylophone, glockenspiel and
//! kalimba carry measured roots from their own shaped recordings. The tabla, darbuka, bongos and congas map a low and a
//! high drum across the keyboard. `WOODBLOCK`, `CLAVES`, `ANVIL`, `BRAKE DRUM`, `SHAKER`, the darbuka tak and the four
//! `ACOUSTIC KIT` hits are unpitched one-shots with nominal roots where they play at recorded speed; the gong is a
//! struck one-shot with its measured root. `ACOUSTIC KIT` maps its four hits across the keyboard with each nominal root
//! at the start of its zone.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The VCSL hard-mallet marimba set already in the pool, shared with `TakkaSampler`'s `MARIMBA HARD`.
const MARIMBA_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("marimba-hard-low"),
        root_hz: 87.89,
        key_low: 0,
        key_high: 55,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("marimba-hard-mid"),
        root_hz: 524.41,
        key_low: 56,
        key_high: 77,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("marimba-hard-high"),
        root_hz: 2091.80,
        key_low: 78,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The vibraphone's two soft-mallet registers.
const VIBRAPHONE_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("vibraphone-low"),
        root_hz: 235.36,
        key_low: 0,
        key_high: 65,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("vibraphone-high"),
        root_hz: 1046.40,
        key_low: 66,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The xylophone's two hard-mallet registers.
const XYLOPHONE_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("xylophone-low"),
        root_hz: 389.69,
        key_low: 0,
        key_high: 75,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("xylophone-high"),
        root_hz: 1052.88,
        key_low: 76,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The glockenspiel's two soft-mallet registers.
const GLOCKENSPIEL_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("glockenspiel-low"),
        root_hz: 1053.21,
        key_low: 0,
        key_high: 89,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("glockenspiel-high"),
        root_hz: 2077.74,
        key_low: 90,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// One plucked kalimba recording across the keyboard.
const KALIMBA_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("kalimba-mid"),
    root_hz: 431.54,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The tabla's low bayan and high dayan strokes.
const TABLA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("tabla-low"),
        root_hz: 132.44,
        key_low: 0,
        key_high: 55,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("tabla-high"),
        root_hz: 305.75,
        key_low: 56,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The darbuka's low doom and high tak strokes; the tak is unpitched with a nominal root at D3.
const DARBUKA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("darbuka-low"),
        root_hz: 132.83,
        key_low: 0,
        key_high: 48,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("darbuka-high"),
        root_hz: 146.83,
        key_low: 49,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The bongos' low and high drums.
const BONGOS_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("bongos-low"),
        root_hz: 258.12,
        key_low: 0,
        key_high: 60,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("bongos-high"),
        root_hz: 300.86,
        key_low: 61,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The congas' tumba (low) and quinto (high) open tones.
const CONGAS_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("congas-low"),
        root_hz: 70.21,
        key_low: 0,
        key_high: 40,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("congas-high"),
        root_hz: 108.63,
        key_low: 41,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The woodblock one-shot, unpitched with a nominal root at middle C.
const WOODBLOCK_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("woodblock-hit"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The claves one-shot, unpitched with a nominal root at middle C.
const CLAVES_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("claves-hit"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The anvil one-shot, unpitched with a nominal root at middle C.
const ANVIL_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("anvil-hit"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The brake-drum hammer hit, unpitched with a nominal root at middle C.
const BRAKE_DRUM_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("brake-drum-hit"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The struck gong, rooted at its measured low partial.
const GONG_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("gong-hit"),
    root_hz: 141.57,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The egg shaker, unpitched with a nominal root at middle C.
const SHAKER_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("shaker-hit"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The four-zone acoustic kit: kick, snare, closed hat and hand clap, each root at its zone's first key.
const ACOUSTIC_KIT_ZONES: [ZoneSpec; 4] = [
    ZoneSpec {
        sample: SampleSource::Bundled("acoustic-kick"),
        root_hz: 8.18,
        key_low: 0,
        key_high: 35,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("acoustic-snare"),
        root_hz: 65.41,
        key_low: 36,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("acoustic-hat"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 83,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("acoustic-clap"),
        root_hz: 1046.50,
        key_low: 84,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

pub const MARIMBA: PatchSpec = PatchSpec {
    name: "MARIMBA",
    zones: &MARIMBA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.28,
        env_mod: 0.58,
        decay: 0.45,
        accent: 0.46,
    },
};

pub const VIBRAPHONE: PatchSpec = PatchSpec {
    name: "VIBRAPHONE",
    zones: &VIBRAPHONE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.2,
        env_mod: 0.35,
        decay: 0.75,
        accent: 0.3,
    },
};

pub const XYLOPHONE: PatchSpec = PatchSpec {
    name: "XYLOPHONE",
    zones: &XYLOPHONE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.32,
        env_mod: 0.72,
        decay: 0.36,
        accent: 0.58,
    },
};

pub const GLOCKENSPIEL: PatchSpec = PatchSpec {
    name: "GLOCKENSPIEL",
    zones: &GLOCKENSPIEL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.85,
        resonance: 0.25,
        env_mod: 0.5,
        decay: 0.7,
        accent: 0.4,
    },
};

pub const KALIMBA: PatchSpec = PatchSpec {
    name: "KALIMBA",
    zones: &KALIMBA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.3,
        env_mod: 0.45,
        decay: 0.55,
        accent: 0.4,
    },
};

pub const TABLA: PatchSpec = PatchSpec {
    name: "TABLA",
    zones: &TABLA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.42,
        env_mod: 0.55,
        decay: 0.42,
        accent: 0.5,
    },
};

pub const DARBUKA: PatchSpec = PatchSpec {
    name: "DARBUKA",
    zones: &DARBUKA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.66,
        resonance: 0.4,
        env_mod: 0.5,
        decay: 0.4,
        accent: 0.5,
    },
};

pub const BONGOS: PatchSpec = PatchSpec {
    name: "BONGOS",
    zones: &BONGOS_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.38,
        env_mod: 0.58,
        decay: 0.36,
        accent: 0.52,
    },
};

pub const CONGAS: PatchSpec = PatchSpec {
    name: "CONGAS",
    zones: &CONGAS_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.34,
        env_mod: 0.48,
        decay: 0.48,
        accent: 0.46,
    },
};

pub const WOODBLOCK: PatchSpec = PatchSpec {
    name: "WOODBLOCK",
    zones: &WOODBLOCK_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.82,
        resonance: 0.35,
        env_mod: 0.68,
        decay: 0.28,
        accent: 0.6,
    },
};

pub const CLAVES: PatchSpec = PatchSpec {
    name: "CLAVES",
    zones: &CLAVES_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.86,
        resonance: 0.3,
        env_mod: 0.72,
        decay: 0.24,
        accent: 0.62,
    },
};

pub const ANVIL: PatchSpec = PatchSpec {
    name: "ANVIL",
    zones: &ANVIL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.9,
        resonance: 0.3,
        env_mod: 0.7,
        decay: 0.4,
        accent: 0.58,
    },
};

pub const BRAKE_DRUM: PatchSpec = PatchSpec {
    name: "BRAKE DRUM",
    zones: &BRAKE_DRUM_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.8,
        resonance: 0.4,
        env_mod: 0.62,
        decay: 0.36,
        accent: 0.56,
    },
};

pub const GONG: PatchSpec = PatchSpec {
    name: "GONG",
    zones: &GONG_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.48,
        resonance: 0.25,
        env_mod: 0.25,
        decay: 0.92,
        accent: 0.22,
    },
};

pub const SHAKER: PatchSpec = PatchSpec {
    name: "SHAKER",
    zones: &SHAKER_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.9,
        resonance: 0.2,
        env_mod: 0.65,
        decay: 0.22,
        accent: 0.5,
    },
};

pub const ACOUSTIC_KIT: PatchSpec = PatchSpec {
    name: "ACOUSTIC KIT",
    zones: &ACOUSTIC_KIT_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.25,
        env_mod: 0.55,
        decay: 0.4,
        accent: 0.5,
    },
};

/// The `Percussion` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    MARIMBA,
    VIBRAPHONE,
    XYLOPHONE,
    GLOCKENSPIEL,
    KALIMBA,
    TABLA,
    DARBUKA,
    BONGOS,
    CONGAS,
    WOODBLOCK,
    CLAVES,
    ANVIL,
    BRAKE_DRUM,
    GONG,
    SHAKER,
    ACOUSTIC_KIT,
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

    fn pitched_of(name: &str) -> bool {
        POOL.iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("no pool entry {name}"))
            .pitched
    }

    #[test]
    fn the_percussion_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "MARIMBA",
                "VIBRAPHONE",
                "XYLOPHONE",
                "GLOCKENSPIEL",
                "KALIMBA",
                "TABLA",
                "DARBUKA",
                "BONGOS",
                "CONGAS",
                "WOODBLOCK",
                "CLAVES",
                "ANVIL",
                "BRAKE DRUM",
                "GONG",
                "SHAKER",
                "ACOUSTIC KIT",
            ]
        );
    }

    #[test]
    fn the_pitched_mallets_reuse_the_marimba_set_and_span_two_registers() {
        assert_eq!(MARIMBA.zones.len(), 3);
        assert_eq!(sample_name(&MARIMBA.zones[0]), "marimba-hard-low");
        for patch in [&VIBRAPHONE, &XYLOPHONE, &GLOCKENSPIEL] {
            assert_eq!(patch.zones.len(), 2, "{}", patch.name);
            assert!(
                patch
                    .zones
                    .iter()
                    .all(|zone| !zone.looped && pitched_of(sample_name(zone))),
                "{} must use pitched one-shot recordings",
                patch.name
            );
        }
        assert_eq!(KALIMBA.zones.len(), 1);
        assert!(pitched_of(sample_name(&KALIMBA.zones[0])));
    }

    #[test]
    fn the_hand_drums_use_two_zones_each() {
        for patch in [&TABLA, &DARBUKA, &BONGOS, &CONGAS] {
            assert_eq!(patch.zones.len(), 2, "{}", patch.name);
            assert!(patch.zones.iter().all(|zone| !zone.looped));
        }
    }

    #[test]
    fn the_unpitched_hits_are_one_shot_zones_with_nominal_roots() {
        for patch in [&WOODBLOCK, &CLAVES, &ANVIL, &BRAKE_DRUM, &SHAKER] {
            assert_eq!(patch.zones.len(), 1, "{}", patch.name);
            let zone = &patch.zones[0];
            assert!(!zone.looped, "{}", patch.name);
            assert!(
                !pitched_of(sample_name(zone)),
                "{} must be marked unpitched",
                patch.name
            );
        }
        let darbuka_high = &DARBUKA.zones[1];
        assert!(!pitched_of(sample_name(darbuka_high)));
    }

    #[test]
    fn the_gong_is_a_struck_one_shot_with_a_measured_root() {
        assert_eq!(GONG.zones.len(), 1);
        assert!(!GONG.zones[0].looped);
        assert!(pitched_of(sample_name(&GONG.zones[0])));
    }

    #[test]
    fn the_acoustic_kit_maps_four_unpitched_zones_with_roots_at_zone_starts() {
        assert_eq!(ACOUSTIC_KIT.zones.len(), 4);
        let expected = [
            ("acoustic-kick", 0u8, 35u8, 8.18f32),
            ("acoustic-snare", 36, 59, 65.41),
            ("acoustic-hat", 60, 83, 261.63),
            ("acoustic-clap", 84, 127, 1046.50),
        ];
        for (zone, (name, low, high, root)) in ACOUSTIC_KIT.zones.iter().zip(expected) {
            assert_eq!(sample_name(zone), name);
            assert_eq!((zone.key_low, zone.key_high), (low, high));
            assert_eq!(zone.root_hz, root);
            assert!(!zone.looped);
            assert!(!pitched_of(name), "{name} must be marked unpitched");
        }
    }
}
