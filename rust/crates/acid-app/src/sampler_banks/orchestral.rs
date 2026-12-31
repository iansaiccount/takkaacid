//! The Orchestral bank: sixteen patches built over strings, brass, winds, timpani and orchestral harp.
//!
//! `STRINGS FULL` and `STRINGS PIZZ` each map three register zones across the keyboard; the low cello and cello pizz
//! recordings are shared with `CELLO` and `CELLO PIZZ`. The sustained strings, brass and winds loop their VSCO-2-CE
//! recordings; the pizzicato, timpani and harp one-shots play once and fade. `TIMPANI` and `ORCH HARP` are three-zone
//! one-shot patches, the harp sharing the VSCO harp recording already in the pool for its middle register.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The string ensemble's three-register sustained set: cello section low, violin section middle and high.
const STRINGS_FULL_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("strings-ens-low"),
        root_hz: 65.41,
        key_low: 0,
        key_high: 48,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("strings-ens-mid"),
        root_hz: 293.66,
        key_low: 49,
        key_high: 73,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("strings-ens-high"),
        root_hz: 1174.66,
        key_low: 74,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The string ensemble's three-register pizzicato set; the low cello pizz is shared with `CELLO PIZZ`.
const STRINGS_PIZZ_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("strings-pizz-low"),
        root_hz: 65.41,
        key_low: 0,
        key_high: 45,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("strings-pizz-mid"),
        root_hz: 220.00,
        key_low: 46,
        key_high: 65,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("strings-pizz-high"),
        root_hz: 587.33,
        key_low: 66,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The solo violin's looped arco sustain.
const SOLO_VIOLIN_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("violin-mid"),
    root_hz: 523.25,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The cello section's looped sustain, shared with the low zone of `STRINGS FULL`.
const CELLO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("strings-ens-low"),
    root_hz: 65.41,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The cello section's pizzicato one-shot, shared with the low zone of `STRINGS PIZZ`.
const CELLO_PIZZ_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("strings-pizz-low"),
    root_hz: 65.41,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The solo contrabass's looped sustain.
const CONTRABASS_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("contrabass-mid"),
    root_hz: 65.41,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The trumpet's two-register sustained set.
const TRUMPET_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("trumpet-low"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 71,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("trumpet-high"),
        root_hz: 1046.50,
        key_low: 72,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The french horn's two-register sustained set.
const FRENCH_HORN_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("horn-low"),
        root_hz: 65.41,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("horn-high"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The tenor trombone's two-register sustained set.
const TROMBONE_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("trombone-low"),
        root_hz: 146.83,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("trombone-high"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The tuba's two-register sustained set.
const TUBA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("tuba-low"),
        root_hz: 87.31,
        key_low: 0,
        key_high: 49,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("tuba-high"),
        root_hz: 146.83,
        key_low: 50,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The orchestral flute's two-register sustained set.
const FLUTE_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("flute-orch-low"),
        root_hz: 523.25,
        key_low: 0,
        key_high: 77,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("flute-orch-high"),
        root_hz: 1046.50,
        key_low: 78,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The oboe's two-register sustained set.
const OBOE_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("oboe-low"),
        root_hz: 293.66,
        key_low: 0,
        key_high: 73,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("oboe-high"),
        root_hz: 1174.66,
        key_low: 74,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The clarinet's two-register sustained set.
const CLARINET_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("clarinet-low"),
        root_hz: 293.66,
        key_low: 0,
        key_high: 73,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("clarinet-high"),
        root_hz: 1174.66,
        key_low: 74,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The bassoon's two-register sustained set.
const BASSOON_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("bassoon-low"),
        root_hz: 130.81,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("bassoon-high"),
        root_hz: 261.63,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The timpani's three drums, one-shot.
const TIMPANI_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("timpani-low"),
        root_hz: 30.23,
        key_low: 0,
        key_high: 30,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("timpani-mid"),
        root_hz: 60.29,
        key_low: 31,
        key_high: 38,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("timpani-high"),
        root_hz: 91.20,
        key_low: 39,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The orchestral harp's three-register plucked set; its middle recording is the pool's existing `harp-mid`.
const ORCH_HARP_ZONES: [ZoneSpec; 3] = [
    ZoneSpec {
        sample: SampleSource::Bundled("harp-low"),
        root_hz: 73.42,
        key_low: 0,
        key_high: 51,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("harp-mid"),
        root_hz: 293.66,
        key_low: 52,
        key_high: 74,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("harp-high"),
        root_hz: 1174.66,
        key_low: 75,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

pub const STRINGS_FULL: PatchSpec = PatchSpec {
    name: "STRINGS FULL",
    zones: &STRINGS_FULL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.45,
        resonance: 0.18,
        env_mod: 0.15,
        decay: 0.85,
        accent: 0.15,
    },
};

pub const STRINGS_PIZZ: PatchSpec = PatchSpec {
    name: "STRINGS PIZZ",
    zones: &STRINGS_PIZZ_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.66,
        resonance: 0.35,
        env_mod: 0.58,
        decay: 0.34,
        accent: 0.48,
    },
};

pub const SOLO_VIOLIN: PatchSpec = PatchSpec {
    name: "SOLO VIOLIN",
    zones: &SOLO_VIOLIN_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.5,
        resonance: 0.22,
        env_mod: 0.2,
        decay: 0.82,
        accent: 0.18,
    },
};

pub const CELLO: PatchSpec = PatchSpec {
    name: "CELLO",
    zones: &CELLO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.22,
        env_mod: 0.18,
        decay: 0.86,
        accent: 0.16,
    },
};

pub const CELLO_PIZZ: PatchSpec = PatchSpec {
    name: "CELLO PIZZ",
    zones: &CELLO_PIZZ_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.38,
        env_mod: 0.55,
        decay: 0.36,
        accent: 0.45,
    },
};

pub const CONTRABASS: PatchSpec = PatchSpec {
    name: "CONTRABASS",
    zones: &CONTRABASS_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.36,
        resonance: 0.2,
        env_mod: 0.15,
        decay: 0.88,
        accent: 0.14,
    },
};

pub const TRUMPET: PatchSpec = PatchSpec {
    name: "TRUMPET",
    zones: &TRUMPET_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.28,
        env_mod: 0.42,
        decay: 0.72,
        accent: 0.4,
    },
};

pub const FRENCH_HORN: PatchSpec = PatchSpec {
    name: "FRENCH HORN",
    zones: &FRENCH_HORN_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.56,
        resonance: 0.22,
        env_mod: 0.3,
        decay: 0.78,
        accent: 0.26,
    },
};

pub const TROMBONE: PatchSpec = PatchSpec {
    name: "TROMBONE",
    zones: &TROMBONE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.64,
        resonance: 0.26,
        env_mod: 0.38,
        decay: 0.72,
        accent: 0.38,
    },
};

pub const TUBA: PatchSpec = PatchSpec {
    name: "TUBA",
    zones: &TUBA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.24,
        env_mod: 0.22,
        decay: 0.84,
        accent: 0.2,
    },
};

pub const FLUTE: PatchSpec = PatchSpec {
    name: "FLUTE",
    zones: &FLUTE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.12,
        env_mod: 0.28,
        decay: 0.82,
        accent: 0.22,
    },
};

pub const OBOE: PatchSpec = PatchSpec {
    name: "OBOE",
    zones: &OBOE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.66,
        resonance: 0.35,
        env_mod: 0.32,
        decay: 0.78,
        accent: 0.3,
    },
};

pub const CLARINET: PatchSpec = PatchSpec {
    name: "CLARINET",
    zones: &CLARINET_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.52,
        resonance: 0.22,
        env_mod: 0.26,
        decay: 0.82,
        accent: 0.24,
    },
};

pub const BASSOON: PatchSpec = PatchSpec {
    name: "BASSOON",
    zones: &BASSOON_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.48,
        resonance: 0.3,
        env_mod: 0.3,
        decay: 0.78,
        accent: 0.28,
    },
};

pub const TIMPANI: PatchSpec = PatchSpec {
    name: "TIMPANI",
    zones: &TIMPANI_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.3,
        env_mod: 0.45,
        decay: 0.7,
        accent: 0.4,
    },
};

pub const ORCH_HARP: PatchSpec = PatchSpec {
    name: "ORCH HARP",
    zones: &ORCH_HARP_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.28,
        env_mod: 0.46,
        decay: 0.5,
        accent: 0.36,
    },
};

/// The `Orchestral` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    STRINGS_FULL,
    STRINGS_PIZZ,
    SOLO_VIOLIN,
    CELLO,
    CELLO_PIZZ,
    CONTRABASS,
    TRUMPET,
    FRENCH_HORN,
    TROMBONE,
    TUBA,
    FLUTE,
    OBOE,
    CLARINET,
    BASSOON,
    TIMPANI,
    ORCH_HARP,
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_name(zone: &ZoneSpec) -> &'static str {
        match zone.sample {
            SampleSource::Bundled(name) => name,
        }
    }

    #[test]
    fn the_orchestral_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "STRINGS FULL",
                "STRINGS PIZZ",
                "SOLO VIOLIN",
                "CELLO",
                "CELLO PIZZ",
                "CONTRABASS",
                "TRUMPET",
                "FRENCH HORN",
                "TROMBONE",
                "TUBA",
                "FLUTE",
                "OBOE",
                "CLARINET",
                "BASSOON",
                "TIMPANI",
                "ORCH HARP",
            ]
        );
    }

    #[test]
    fn the_string_sections_use_three_register_sets_with_looped_sustains_and_one_shot_pizz() {
        assert_eq!(STRINGS_FULL.zones.len(), 3);
        assert!(STRINGS_FULL.zones.iter().all(|zone| zone.looped));
        assert_eq!(STRINGS_PIZZ.zones.len(), 3);
        assert!(STRINGS_PIZZ.zones.iter().all(|zone| !zone.looped));
        for patch in [&STRINGS_FULL, &STRINGS_PIZZ] {
            let mut names: Vec<&str> = patch.zones.iter().map(sample_name).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(
                names.len(),
                3,
                "{} reuses one recording across registers",
                patch.name
            );
        }
    }

    #[test]
    fn cello_and_cello_pizz_share_the_low_string_zones() {
        assert_eq!(
            sample_name(&CELLO.zones[0]),
            sample_name(&STRINGS_FULL.zones[0])
        );
        assert!(CELLO.zones[0].looped);
        assert_eq!(
            sample_name(&CELLO_PIZZ.zones[0]),
            sample_name(&STRINGS_PIZZ.zones[0])
        );
        assert!(!CELLO_PIZZ.zones[0].looped);
    }

    #[test]
    fn the_sustained_strings_brass_and_winds_loop_their_recordings() {
        for patch in [
            &STRINGS_FULL,
            &SOLO_VIOLIN,
            &CELLO,
            &CONTRABASS,
            &TRUMPET,
            &FRENCH_HORN,
            &TROMBONE,
            &TUBA,
            &FLUTE,
            &OBOE,
            &CLARINET,
            &BASSOON,
        ] {
            assert!(
                patch.zones.iter().all(|zone| zone.looped),
                "{} holds a zone that is not looped",
                patch.name
            );
        }
    }

    #[test]
    fn the_brass_and_winds_span_two_to_three_registers() {
        for patch in [
            &TRUMPET,
            &FRENCH_HORN,
            &TROMBONE,
            &TUBA,
            &FLUTE,
            &OBOE,
            &CLARINET,
            &BASSOON,
        ] {
            let zones = patch.zones.len();
            assert!(
                (2..=3).contains(&zones),
                "{} has {zones} zones, outside the two-to-three register range",
                patch.name
            );
            let mut names: Vec<&str> = patch.zones.iter().map(sample_name).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(
                names.len(),
                zones,
                "{} reuses one recording across its registers",
                patch.name
            );
        }
    }

    #[test]
    fn timpani_and_orch_harp_are_three_zone_one_shots_and_the_harp_reuses_the_pool_middle() {
        for patch in [&TIMPANI, &ORCH_HARP] {
            assert_eq!(patch.zones.len(), 3, "{}", patch.name);
            assert!(
                patch.zones.iter().all(|zone| !zone.looped),
                "{} holds a looped one-shot zone",
                patch.name
            );
        }
        assert_eq!(
            sample_name(&ORCH_HARP.zones[1]),
            "harp-mid",
            "the harp shares the orchestral harp already in the pool"
        );
    }
}
