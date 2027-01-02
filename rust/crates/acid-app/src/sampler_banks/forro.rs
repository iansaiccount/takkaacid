//! The Forro bank: sixteen patches built over dry-tuned accordion, rabeca, cavaquinho, acoustic bass, nylon guitar,
//! forró percussion and the pool's flute and choir recordings.
//!
//! `SANFONA`, `SANFONA WARM`, `RABECA`, `RABECA SOFT`, `FLAUTA` and `CORO` loop their sustained recordings;
//! `SANFONA BASS` reuses the low accordion recording at its true root across the keyboard, looped. `VIOLAO`, `VIOLAO DARK`, `CAVAQUINHO`,
//! `BAIXO`, `BAIXO DEEP` and the four percussion patches play one-shots. The four percussion recordings have no stable
//! periodic root, so they carry nominal roots and are marked unpitched in the pool. Every patch covers MIDI 0..=127
//! without a gap and keeps each zone's root inside its range.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The dry accordion's two-register looped set: low reed below middle C, high reed above it.
const SANFONA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("sanfona-low"),
        root_hz: 220.0,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("sanfona-high"),
        root_hz: 880.0,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The accordion bass: the low reed at its true root across the keyboard, resampling down for the bass register.
const SANFONA_BASS_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("sanfona-low"),
    root_hz: 220.0,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

/// The rabeca's two-register looped set: low reed below middle C, high reed above it.
const RABECA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("rabeca-low"),
        root_hz: 220.0,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("rabeca-high"),
        root_hz: 880.0,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The nylon-string guitar's two-register one-shot set, shared by `VIOLAO` and `VIOLAO DARK`.
const NYLON_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("nylon-low"),
        root_hz: 130.81,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("nylon-high"),
        root_hz: 523.25,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The cavaquinho's bright steel pluck.
const CAVAQUINHO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("cavaquinho-mid"),
    root_hz: 523.25,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The plucked acoustic bass, shared by `BAIXO` and `BAIXO DEEP`.
const BAIXO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("baixo-pizz"),
    root_hz: 73.42,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The open triangle, unpitched with a nominal root at C6.
const TRIANGULO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("triangle-open"),
    root_hz: 1046.50,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The open zabumba mallet, unpitched with a nominal root at C2.
const ZABUMBA_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("zabumba-low"),
    root_hz: 65.41,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The bacalhau stick and buzz, unpitched with a nominal root at middle C.
const ZABUMBA_STICK_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("zabumba-stick"),
    root_hz: 261.63,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The open pandeiro, unpitched with a nominal root at C5.
const PANDEIRO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("pandeiro-open"),
    root_hz: 523.25,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: false,
}];

/// The recorder's two-register looped set, the same `FLUTE SOLO` from the `TakkaSampler` bank.
const FLAUTA_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("flute-low"),
        root_hz: 524.41,
        key_low: 0,
        key_high: 77,
        level: 1.0,
        looped: true,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("flute-high"),
        root_hz: 1045.90,
        key_low: 78,
        key_high: 127,
        level: 1.0,
        looped: true,
    },
];

/// The wordless choir's looped ooh sustain.
const CORO_ZONES: [ZoneSpec; 1] = [ZoneSpec {
    sample: SampleSource::Bundled("choir-ooh"),
    root_hz: 554.37,
    key_low: 0,
    key_high: 127,
    level: 1.0,
    looped: true,
}];

pub const SANFONA: PatchSpec = PatchSpec {
    name: "SANFONA",
    zones: &SANFONA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.56,
        resonance: 0.22,
        env_mod: 0.28,
        decay: 0.8,
        accent: 0.22,
    },
};

pub const SANFONA_WARM: PatchSpec = PatchSpec {
    name: "SANFONA WARM",
    zones: &SANFONA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.18,
        env_mod: 0.18,
        decay: 0.85,
        accent: 0.16,
    },
};

pub const SANFONA_BASS: PatchSpec = PatchSpec {
    name: "SANFONA BASS",
    zones: &SANFONA_BASS_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.36,
        resonance: 0.25,
        env_mod: 0.35,
        decay: 0.75,
        accent: 0.3,
    },
};

pub const RABECA: PatchSpec = PatchSpec {
    name: "RABECA",
    zones: &RABECA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.3,
        env_mod: 0.3,
        decay: 0.82,
        accent: 0.22,
    },
};

pub const RABECA_SOFT: PatchSpec = PatchSpec {
    name: "RABECA SOFT",
    zones: &RABECA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.44,
        resonance: 0.24,
        env_mod: 0.2,
        decay: 0.86,
        accent: 0.16,
    },
};

pub const VIOLAO: PatchSpec = PatchSpec {
    name: "VIOLAO",
    zones: &NYLON_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.22,
        env_mod: 0.42,
        decay: 0.55,
        accent: 0.3,
    },
};

pub const VIOLAO_DARK: PatchSpec = PatchSpec {
    name: "VIOLAO DARK",
    zones: &NYLON_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.38,
        resonance: 0.3,
        env_mod: 0.35,
        decay: 0.62,
        accent: 0.25,
    },
};

pub const CAVAQUINHO: PatchSpec = PatchSpec {
    name: "CAVAQUINHO",
    zones: &CAVAQUINHO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.74,
        resonance: 0.3,
        env_mod: 0.6,
        decay: 0.32,
        accent: 0.5,
    },
};

pub const BAIXO: PatchSpec = PatchSpec {
    name: "BAIXO",
    zones: &BAIXO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.25,
        env_mod: 0.45,
        decay: 0.55,
        accent: 0.35,
    },
};

pub const BAIXO_DEEP: PatchSpec = PatchSpec {
    name: "BAIXO DEEP",
    zones: &BAIXO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.28,
        resonance: 0.2,
        env_mod: 0.3,
        decay: 0.72,
        accent: 0.22,
    },
};

pub const TRIANGULO: PatchSpec = PatchSpec {
    name: "TRIANGULO",
    zones: &TRIANGULO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.25,
        env_mod: 0.4,
        decay: 0.5,
        accent: 0.35,
    },
};

pub const ZABUMBA: PatchSpec = PatchSpec {
    name: "ZABUMBA",
    zones: &ZABUMBA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.48,
        resonance: 0.25,
        env_mod: 0.45,
        decay: 0.5,
        accent: 0.4,
    },
};

pub const ZABUMBA_STICK: PatchSpec = PatchSpec {
    name: "ZABUMBA STICK",
    zones: &ZABUMBA_STICK_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.66,
        resonance: 0.35,
        env_mod: 0.55,
        decay: 0.35,
        accent: 0.5,
    },
};

pub const PANDEIRO: PatchSpec = PatchSpec {
    name: "PANDEIRO",
    zones: &PANDEIRO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.3,
        env_mod: 0.5,
        decay: 0.42,
        accent: 0.42,
    },
};

pub const FLAUTA: PatchSpec = PatchSpec {
    name: "FLAUTA",
    zones: &FLAUTA_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.58,
        resonance: 0.15,
        env_mod: 0.3,
        decay: 0.8,
        accent: 0.25,
    },
};

pub const CORO: PatchSpec = PatchSpec {
    name: "CORO",
    zones: &CORO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.38,
        resonance: 0.18,
        env_mod: 0.12,
        decay: 0.92,
        accent: 0.1,
    },
};

/// The `Forro` bank's sixteen patches, in the order the patch card offers them.
pub const PATCHES: [PatchSpec; 16] = [
    SANFONA,
    SANFONA_WARM,
    SANFONA_BASS,
    RABECA,
    RABECA_SOFT,
    VIOLAO,
    VIOLAO_DARK,
    CAVAQUINHO,
    BAIXO,
    BAIXO_DEEP,
    TRIANGULO,
    ZABUMBA,
    ZABUMBA_STICK,
    PANDEIRO,
    FLAUTA,
    CORO,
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
    fn the_forro_patches_are_in_card_order() {
        let names: Vec<&str> = PATCHES.iter().map(|patch| patch.name).collect();
        assert_eq!(
            names,
            [
                "SANFONA",
                "SANFONA WARM",
                "SANFONA BASS",
                "RABECA",
                "RABECA SOFT",
                "VIOLAO",
                "VIOLAO DARK",
                "CAVAQUINHO",
                "BAIXO",
                "BAIXO DEEP",
                "TRIANGULO",
                "ZABUMBA",
                "ZABUMBA STICK",
                "PANDEIRO",
                "FLAUTA",
                "CORO",
            ]
        );
    }

    #[test]
    fn the_sustained_patches_loop_their_recordings() {
        for patch in [
            &SANFONA,
            &SANFONA_WARM,
            &SANFONA_BASS,
            &RABECA,
            &RABECA_SOFT,
            &FLAUTA,
            &CORO,
        ] {
            assert!(
                patch.zones.iter().all(|zone| zone.looped),
                "{} holds a zone that is not looped",
                patch.name
            );
        }
    }

    #[test]
    fn the_plucked_and_percussion_patches_use_one_shots() {
        for patch in [
            &VIOLAO,
            &VIOLAO_DARK,
            &CAVAQUINHO,
            &BAIXO,
            &BAIXO_DEEP,
            &TRIANGULO,
            &ZABUMBA,
            &ZABUMBA_STICK,
            &PANDEIRO,
        ] {
            assert!(
                patch.zones.iter().all(|zone| !zone.looped),
                "{} holds a looped zone",
                patch.name
            );
        }
    }

    #[test]
    fn every_zone_root_sits_inside_its_key_range() {
        for patch in &PATCHES {
            for zone in patch.zones {
                let root = midi_of(zone.root_hz);
                assert!(
                    root >= zone.key_low as i32 && root <= zone.key_high as i32,
                    "{}'s zone {}..={} is rooted at {} Hz (midi {root}), outside itself",
                    patch.name,
                    zone.key_low,
                    zone.key_high,
                    zone.root_hz
                );
            }
        }
    }

    #[test]
    fn the_unpitched_percussion_zones_name_unpitched_pool_recordings() {
        for patch in [&TRIANGULO, &ZABUMBA, &ZABUMBA_STICK, &PANDEIRO] {
            for zone in patch.zones {
                let name = sample_name(zone);
                let entry = POOL
                    .iter()
                    .find(|entry| entry.name == name)
                    .unwrap_or_else(|| panic!("{} names {name}, missing from POOL", patch.name));
                assert!(!entry.pitched, "{name} is an unpitched forró one-shot");
            }
        }
    }
}
