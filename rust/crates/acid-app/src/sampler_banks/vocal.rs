//! The Vocal bank: sixteen patches built over choir sustains, sung stabs and phrases, and unpitched vocal one-shots.
//!
//! `CHOIR AAH`, `CHOIR OOH` and `VOCAL PAD` loop sustained choir and vowel recordings; the stabs, house and trance vocals,
//! ad-libs, whispers, breath, growls, spoken word and robot voice are one-shot zones. `VOCAL GRUNT` reuses the growl
//! recording with a tighter launch. `VOCAL PERC`, `WHISPER`, `VOX BREATH`, `SPOKEN WORD`, `ROBOT VOICE` and the short
//! `VOCAL STAB` have no stable periodic root, so they carry nominal roots and are marked unpitched in the pool.
//! `CHOIR SPLIT` is a two-zone keyboard split: the choir below and including D#5, the vocal stab above it.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// One looped choir aah recording, shared by `CHOIR AAH` and the low half of `CHOIR SPLIT`.
const CHOIR_AAH_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("choir-aah"),
    root_hz: 622.25,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// One looped choir ooh recording.
const CHOIR_OOH_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("choir-ooh"),
    root_hz: 554.37,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// One looped vowel pad recording.
const VOCAL_PAD_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-pad"),
    root_hz: 493.88,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The short "ah" vocal stab, unpitched with a nominal root at middle C.
const VOCAL_STAB_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-stab"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The sung "hey" diva stab.
const DIVA_STAB_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-diva"),
    root_hz: 329.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The sung house vocal phrase.
const HOUSE_VOX_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-house"),
    root_hz: 392.00,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The sung trance vocal phrase.
const TRANCE_VOX_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-trance"),
    root_hz: 207.65,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The sung trance ad-lib.
const AD_LIB_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-adlib"),
    root_hz: 269.42,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The whispered word, unpitched with a nominal root at A4.
const WHISPER_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-whisper"),
    root_hz: 440.00,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The beatbox kick, unpitched with a nominal root at C3.
const VOCAL_PERC_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-perc"),
    root_hz: 130.81,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The inhaled breath, unpitched with a nominal root at middle C.
const VOX_BREATH_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-breath"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The growled vowel, shared by `GROWL` and `VOCAL GRUNT` with different launches.
const GROWL_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-growl"),
    root_hz: 392.00,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The spoken quote, unpitched with a nominal root at middle C.
const SPOKEN_WORD_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-spoken"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The computer voice warning, unpitched with a nominal root at middle C.
const ROBOT_VOICE_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("vox-robot"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The choir-low, vocal-stab-high keyboard split: the looped choir to D#5, the short stab above it.
const CHOIR_SPLIT_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("choir-aah"),
        root_hz: 622.25,
        key_low: 0,
        key_high: 75,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("vox-stab"),
        root_hz: 698.46,
        key_low: 76,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

pub const CHOIR_AAH: PatchSpec = PatchSpec {
    name: "CHOIR AAH",
    zones: &CHOIR_AAH_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.45,
        resonance: 0.2,
        env_mod: 0.15,
        decay: 0.9,
        accent: 0.12,
    },
};

pub const CHOIR_OOH: PatchSpec = PatchSpec {
    name: "CHOIR OOH",
    zones: &CHOIR_OOH_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.38,
        resonance: 0.18,
        env_mod: 0.12,
        decay: 0.92,
        accent: 0.1,
    },
};

pub const VOCAL_PAD: PatchSpec = PatchSpec {
    name: "VOCAL PAD",
    zones: &VOCAL_PAD_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.25,
        env_mod: 0.1,
        decay: 0.95,
        accent: 0.1,
    },
};

pub const VOCAL_STAB: PatchSpec = PatchSpec {
    name: "VOCAL STAB",
    zones: &VOCAL_STAB_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.35,
        env_mod: 0.7,
        decay: 0.25,
        accent: 0.55,
    },
};

pub const DIVA_STAB: PatchSpec = PatchSpec {
    name: "DIVA STAB",
    zones: &DIVA_STAB_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.82,
        resonance: 0.4,
        env_mod: 0.65,
        decay: 0.3,
        accent: 0.6,
    },
};

pub const HOUSE_VOX: PatchSpec = PatchSpec {
    name: "HOUSE VOX",
    zones: &HOUSE_VOX_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.65,
        resonance: 0.25,
        env_mod: 0.45,
        decay: 0.5,
        accent: 0.4,
    },
};

pub const TRANCE_VOX: PatchSpec = PatchSpec {
    name: "TRANCE VOX",
    zones: &TRANCE_VOX_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.3,
        env_mod: 0.5,
        decay: 0.55,
        accent: 0.45,
    },
};

pub const AD_LIB: PatchSpec = PatchSpec {
    name: "AD LIB",
    zones: &AD_LIB_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.28,
        env_mod: 0.5,
        decay: 0.5,
        accent: 0.42,
    },
};

pub const WHISPER: PatchSpec = PatchSpec {
    name: "WHISPER",
    zones: &WHISPER_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.35,
        resonance: 0.15,
        env_mod: 0.2,
        decay: 0.6,
        accent: 0.15,
    },
};

pub const VOCAL_PERC: PatchSpec = PatchSpec {
    name: "VOCAL PERC",
    zones: &VOCAL_PERC_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.7,
        resonance: 0.3,
        env_mod: 0.6,
        decay: 0.3,
        accent: 0.5,
    },
};

pub const VOX_BREATH: PatchSpec = PatchSpec {
    name: "VOX BREATH",
    zones: &VOX_BREATH_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.48,
        resonance: 0.18,
        env_mod: 0.25,
        decay: 0.7,
        accent: 0.15,
    },
};

pub const GROWL: PatchSpec = PatchSpec {
    name: "GROWL",
    zones: &GROWL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.65,
        env_mod: 0.6,
        decay: 0.55,
        accent: 0.5,
    },
};

pub const VOCAL_GRUNT: PatchSpec = PatchSpec {
    name: "VOCAL GRUNT",
    zones: &GROWL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.75,
        env_mod: 0.7,
        decay: 0.35,
        accent: 0.65,
    },
};

pub const SPOKEN_WORD: PatchSpec = PatchSpec {
    name: "SPOKEN WORD",
    zones: &SPOKEN_WORD_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.2,
        env_mod: 0.3,
        decay: 0.7,
        accent: 0.25,
    },
};

pub const ROBOT_VOICE: PatchSpec = PatchSpec {
    name: "ROBOT VOICE",
    zones: &ROBOT_VOICE_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.8,
        env_mod: 0.55,
        decay: 0.45,
        accent: 0.5,
    },
};

pub const CHOIR_SPLIT: PatchSpec = PatchSpec {
    name: "CHOIR SPLIT",
    zones: &CHOIR_SPLIT_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.25,
        env_mod: 0.2,
        decay: 0.8,
        accent: 0.2,
    },
};

/// The `Vocal` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    CHOIR_AAH,
    CHOIR_OOH,
    VOCAL_PAD,
    VOCAL_STAB,
    DIVA_STAB,
    HOUSE_VOX,
    TRANCE_VOX,
    AD_LIB,
    WHISPER,
    VOCAL_PERC,
    VOX_BREATH,
    GROWL,
    VOCAL_GRUNT,
    SPOKEN_WORD,
    ROBOT_VOICE,
    CHOIR_SPLIT,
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

    fn midi_of(hz: f32) -> i32 {
        (69.0 + 12.0 * (hz / 440.0).log2()).round() as i32
    }

    #[test]
    fn the_vocal_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "CHOIR AAH",
                "CHOIR OOH",
                "VOCAL PAD",
                "VOCAL STAB",
                "DIVA STAB",
                "HOUSE VOX",
                "TRANCE VOX",
                "AD LIB",
                "WHISPER",
                "VOCAL PERC",
                "VOX BREATH",
                "GROWL",
                "VOCAL GRUNT",
                "SPOKEN WORD",
                "ROBOT VOICE",
                "CHOIR SPLIT",
            ]
        );
    }

    #[test]
    fn the_sustained_patches_loop_their_recordings() {
        for patch in [&CHOIR_AAH, &CHOIR_OOH, &VOCAL_PAD] {
            assert!(
                patch.zones.iter().all(|zone| zone.looped),
                "{} holds a zone that is not looped",
                patch.name
            );
        }
    }

    #[test]
    fn choir_split_splits_the_keyboard_between_the_choir_and_the_vocal_stab() {
        assert_eq!(CHOIR_SPLIT.zones.len(), 2);
        let choir = &CHOIR_SPLIT.zones[0];
        let stab = &CHOIR_SPLIT.zones[1];
        assert_eq!((choir.key_low, choir.key_high), (0, 75));
        assert_eq!((stab.key_low, stab.key_high), (76, 127));
        assert_eq!(sample_name(choir), "choir-aah");
        assert_eq!(sample_name(stab), "vox-stab");
        assert!(choir.looped);
        assert!(!stab.looped);
        for zone in CHOIR_SPLIT.zones {
            let root = midi_of(zone.root_hz);
            assert!(root >= zone.key_low as i32 && root <= zone.key_high as i32);
        }
    }

    #[test]
    fn unpitched_one_shots_carry_nominal_roots_inside_their_zones() {
        for patch in [
            &VOCAL_STAB,
            &WHISPER,
            &VOCAL_PERC,
            &VOX_BREATH,
            &SPOKEN_WORD,
            &ROBOT_VOICE,
        ] {
            for zone in patch.zones {
                let name = sample_name(zone);
                let entry = POOL
                    .iter()
                    .find(|entry| entry.name == name)
                    .unwrap_or_else(|| panic!("{} names {name}, missing from POOL", patch.name));
                assert!(!entry.pitched, "{name} is an unpitched vocal one-shot");
                let root = midi_of(zone.root_hz);
                assert!(
                    root >= zone.key_low as i32 && root <= zone.key_high as i32,
                    "{patch}'s nominal root {root} sits outside its zone",
                    patch = patch.name
                );
            }
        }
    }

    #[test]
    fn growl_and_grunt_share_one_recording() {
        assert_eq!(
            sample_name(&GROWL.zones[0]),
            sample_name(&VOCAL_GRUNT.zones[0])
        );
    }
}
