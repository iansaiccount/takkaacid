//! The Crazy bank: sixteen texture and foley patches over glitches, found sounds, bowed glass and drones.
//!
//! `BOWED GLASS` reuses the looped wine-glass pair already in the pool; the other fifteen patches draw on Sonic Pi's
//! glitch and vinyl one-shots, VCSL's toy train whistle, flexatone, siren, didgeridoo and ocean drum, VSCO-2-CE's
//! Miscellania Raw and bowed suspended cymbal, Producer Space's Computer World voices and FreePats' sweep pad. The
//! sustained textures loop; the glitch, whistle, scrape and computer phrases are unpitched one-shot zones with nominal
//! roots where they play at recorded speed.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The robotic glitch texture, unpitched with a nominal root at middle C.
const GLITCH_ROBOT_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("glitch-robot"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The falling toy train whistle, unpitched with a nominal root at D#3.
const TRAIN_WHISTLE_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("train-whistle"),
    root_hz: 155.56,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The brick scrape, unpitched with a nominal root at middle C.
const BRICK_SCRAPE_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("brick-scrape"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The computer "access denied" voice, unpitched with a nominal root at middle C.
const ACCESS_DENIED_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("access-denied"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The siren whistle, unpitched with a nominal root at middle C.
const SIREN_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("siren-whoop"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The wobbly flexatone, unpitched with a nominal root at middle C.
const FLEXATONE_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("flexatone-wobble"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The water bubbles, unpitched with a nominal root at middle C.
const BUBBLES_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("bubbles"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The electric zap, unpitched with a nominal root at middle C.
const ZAP_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("zap"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The alien voice texture, unpitched with a nominal root at middle C.
const ALIEN_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("alien"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The vinyl crackle and hiss, unpitched with a nominal root at middle C.
const VINYL_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vinyl-hiss"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The two rubbed wine-glass sustains already in the pool, low and high registers.
const BOWED_GLASS_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("glass-wash-low"),
        root_hz: 735.35,
        key_low: 0,
        key_high: 81,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("glass-wash-high"),
        root_hz: 1177.73,
        key_low: 82,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The sustained didgeridoo drone, rooted at its measured fundamental.
const DIDGERIDOO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("didgeridoo-sus"),
    root_hz: 69.30,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The sustained ocean-drum surf, unpitched with a nominal root at F2.
const OCEAN_DRUM_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("ocean-drum"),
    root_hz: 87.31,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The bowed suspended cymbal, rooted at its measured partial.
const BOWED_CYMBAL_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("bowed-cymbal"),
    root_hz: 554.37,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The sustained sci-fi sweep pad, rooted at its measured fundamental.
const SCIFI_SWEEP_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("scifi-sweep"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The computer "please try again" phrase, unpitched with a nominal root at middle C.
const ROBOT_SPEAK_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("robot-speak"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

pub const GLITCH_ROBOT: PatchSpec = PatchSpec {
    name: "GLITCH ROBOT",
    zones: &GLITCH_ROBOT_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.45,
        env_mod: 0.6,
        decay: 0.3,
        accent: 0.6,
    },
};

pub const TRAIN_WHISTLE: PatchSpec = PatchSpec {
    name: "TRAIN WHISTLE",
    zones: &TRAIN_WHISTLE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.55,
        env_mod: 0.5,
        decay: 0.5,
        accent: 0.45,
    },
};

pub const BRICK_SCRAPE: PatchSpec = PatchSpec {
    name: "BRICK SCRAPE",
    zones: &BRICK_SCRAPE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.82,
        resonance: 0.4,
        env_mod: 0.55,
        decay: 0.3,
        accent: 0.55,
    },
};

pub const ACCESS_DENIED: PatchSpec = PatchSpec {
    name: "ACCESS DENIED",
    zones: &ACCESS_DENIED_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.65,
        resonance: 0.5,
        env_mod: 0.35,
        decay: 0.4,
        accent: 0.4,
    },
};

pub const SIREN: PatchSpec = PatchSpec {
    name: "SIREN",
    zones: &SIREN_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.75,
        resonance: 0.6,
        env_mod: 0.6,
        decay: 0.55,
        accent: 0.5,
    },
};

pub const FLEXATONE: PatchSpec = PatchSpec {
    name: "FLEXATONE",
    zones: &FLEXATONE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.5,
        env_mod: 0.45,
        decay: 0.6,
        accent: 0.4,
    },
};

pub const BUBBLES: PatchSpec = PatchSpec {
    name: "BUBBLES",
    zones: &BUBBLES_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.48,
        env_mod: 0.5,
        decay: 0.45,
        accent: 0.42,
    },
};

pub const ZAP: PatchSpec = PatchSpec {
    name: "ZAP",
    zones: &ZAP_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.88,
        resonance: 0.52,
        env_mod: 0.7,
        decay: 0.28,
        accent: 0.65,
    },
};

pub const ALIEN: PatchSpec = PatchSpec {
    name: "ALIEN",
    zones: &ALIEN_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.58,
        env_mod: 0.5,
        decay: 0.6,
        accent: 0.45,
    },
};

pub const VINYL: PatchSpec = PatchSpec {
    name: "VINYL",
    zones: &VINYL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.35,
        env_mod: 0.3,
        decay: 0.55,
        accent: 0.35,
    },
};

pub const BOWED_GLASS: PatchSpec = PatchSpec {
    name: "BOWED GLASS",
    zones: &BOWED_GLASS_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.65,
        resonance: 0.28,
        env_mod: 0.25,
        decay: 0.85,
        accent: 0.25,
    },
};

pub const DIDGERIDOO: PatchSpec = PatchSpec {
    name: "DIDGERIDOO",
    zones: &DIDGERIDOO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.35,
        env_mod: 0.3,
        decay: 0.9,
        accent: 0.2,
    },
};

pub const OCEAN_DRUM: PatchSpec = PatchSpec {
    name: "OCEAN DRUM",
    zones: &OCEAN_DRUM_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.5,
        resonance: 0.25,
        env_mod: 0.2,
        decay: 0.92,
        accent: 0.2,
    },
};

pub const BOWED_CYMBAL: PatchSpec = PatchSpec {
    name: "BOWED CYMBAL",
    zones: &BOWED_CYMBAL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.3,
        env_mod: 0.28,
        decay: 0.88,
        accent: 0.24,
    },
};

pub const SCIFI_SWEEP: PatchSpec = PatchSpec {
    name: "SCIFI SWEEP",
    zones: &SCIFI_SWEEP_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.42,
        env_mod: 0.5,
        decay: 0.75,
        accent: 0.3,
    },
};

pub const ROBOT_SPEAK: PatchSpec = PatchSpec {
    name: "ROBOT SPEAK",
    zones: &ROBOT_SPEAK_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.45,
        env_mod: 0.4,
        decay: 0.35,
        accent: 0.45,
    },
};

/// The `Crazy` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    GLITCH_ROBOT,
    TRAIN_WHISTLE,
    BRICK_SCRAPE,
    ACCESS_DENIED,
    SIREN,
    FLEXATONE,
    BUBBLES,
    ZAP,
    ALIEN,
    VINYL,
    BOWED_GLASS,
    DIDGERIDOO,
    OCEAN_DRUM,
    BOWED_CYMBAL,
    SCIFI_SWEEP,
    ROBOT_SPEAK,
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
    fn the_crazy_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "GLITCH ROBOT",
                "TRAIN WHISTLE",
                "BRICK SCRAPE",
                "ACCESS DENIED",
                "SIREN",
                "FLEXATONE",
                "BUBBLES",
                "ZAP",
                "ALIEN",
                "VINYL",
                "BOWED GLASS",
                "DIDGERIDOO",
                "OCEAN DRUM",
                "BOWED CYMBAL",
                "SCIFI SWEEP",
                "ROBOT SPEAK",
            ]
        );
    }

    #[test]
    fn the_foley_textures_are_unpitched_one_shot_zones() {
        for patch in [
            &GLITCH_ROBOT,
            &TRAIN_WHISTLE,
            &BRICK_SCRAPE,
            &ACCESS_DENIED,
            &SIREN,
            &FLEXATONE,
            &BUBBLES,
            &ZAP,
            &ALIEN,
            &VINYL,
            &ROBOT_SPEAK,
        ] {
            assert_eq!(patch.zones.len(), 1, "{}", patch.name);
            let zone = &patch.zones[0];
            assert!(!zone.looped, "{}", patch.name);
            assert!(
                !pitched_of(sample_name(zone)),
                "{} must be marked unpitched",
                patch.name
            );
        }
        assert_ne!(
            sample_name(&ACCESS_DENIED.zones[0]),
            sample_name(&ROBOT_SPEAK.zones[0]),
            "ACCESS DENIED and ROBOT SPEAK use distinct recordings"
        );
    }

    #[test]
    fn the_bowed_glass_reuses_the_pool_glass_pair_in_two_looped_zones() {
        assert_eq!(BOWED_GLASS.zones.len(), 2);
        assert_eq!(sample_name(&BOWED_GLASS.zones[0]), "glass-wash-low");
        assert_eq!(sample_name(&BOWED_GLASS.zones[1]), "glass-wash-high");
        assert!(BOWED_GLASS.zones.iter().all(|zone| zone.looped));
    }

    #[test]
    fn the_sustained_textures_loop_and_the_pitched_ones_are_rooted() {
        for patch in [&DIDGERIDOO, &BOWED_CYMBAL, &SCIFI_SWEEP, &OCEAN_DRUM] {
            assert_eq!(patch.zones.len(), 1, "{}", patch.name);
            let zone = &patch.zones[0];
            assert!(zone.looped, "{}", patch.name);
            assert_eq!(
                pitched_of(sample_name(zone)),
                patch.name != "OCEAN DRUM",
                "{}",
                patch.name
            );
        }
    }
}
