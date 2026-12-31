//! The Acoustic bank: sixteen patches built over keys, guitars, strings and winds.
//!
//! The grand piano register set backs `GRAND PIANO`, `PIANO SOFT` and `PIANO BRIGHT`; the nylon set backs
//! `NYLON GUITAR` and `CLASSIC GTR`; `DAN TRANH` and `ELECTRIC BASS` reuse the Dan Tranh and electric bass recordings
//! already in the pool. Every patch covers MIDI 0..=127 without a gap and keeps each zone's root inside its range.

use acid_core::sampler::Tone;

use crate::sampler_patches::{PatchSpec, SampleSource, ZoneSpec};

/// The shared two-register grand piano set used by the three piano patches.
const PIANO_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("piano-low"),
        root_hz: 130.81,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("piano-high"),
        root_hz: 523.25,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

/// The shared two-register nylon guitar set.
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

/// The two-register steel guitar set.
const STEEL_ZONES: [ZoneSpec; 2] = [
    ZoneSpec {
        sample: SampleSource::Bundled("steel-low"),
        root_hz: 130.81,
        key_low: 0,
        key_high: 59,
        level: 1.0,
        looped: false,
    },
    ZoneSpec {
        sample: SampleSource::Bundled("steel-high"),
        root_hz: 523.25,
        key_low: 60,
        key_high: 127,
        level: 1.0,
        looped: false,
    },
];

pub const GRAND_PIANO: PatchSpec = PatchSpec {
    name: "GRAND PIANO",
    zones: &PIANO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.78,
        resonance: 0.18,
        env_mod: 0.42,
        decay: 0.62,
        accent: 0.38,
    },
};

pub const PIANO_SOFT: PatchSpec = PatchSpec {
    name: "PIANO SOFT",
    zones: &PIANO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.42,
        resonance: 0.12,
        env_mod: 0.22,
        decay: 0.8,
        accent: 0.15,
    },
};

pub const PIANO_BRIGHT: PatchSpec = PatchSpec {
    name: "PIANO BRIGHT",
    zones: &PIANO_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.88,
        resonance: 0.25,
        env_mod: 0.62,
        decay: 0.5,
        accent: 0.55,
    },
};

pub const UPRIGHT_PIANO: PatchSpec = PatchSpec {
    name: "UPRIGHT PIANO",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("upright-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.62,
        resonance: 0.22,
        env_mod: 0.35,
        decay: 0.68,
        accent: 0.3,
    },
};

pub const NYLON_GUITAR: PatchSpec = PatchSpec {
    name: "NYLON GUITAR",
    zones: &NYLON_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.58,
        resonance: 0.28,
        env_mod: 0.48,
        decay: 0.45,
        accent: 0.4,
    },
};

pub const STEEL_GUITAR: PatchSpec = PatchSpec {
    name: "STEEL GUITAR",
    zones: &STEEL_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.72,
        resonance: 0.3,
        env_mod: 0.55,
        decay: 0.4,
        accent: 0.5,
    },
};

pub const CLASSIC_GTR: PatchSpec = PatchSpec {
    name: "CLASSIC GTR",
    zones: &NYLON_ZONES,
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.46,
        resonance: 0.24,
        env_mod: 0.36,
        decay: 0.55,
        accent: 0.32,
    },
};

pub const ELECTRIC_BASS: PatchSpec = PatchSpec {
    name: "ELECTRIC BASS",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("bass-round"),
        root_hz: 64.45,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.4,
        resonance: 0.35,
        env_mod: 0.55,
        decay: 0.4,
        accent: 0.45,
    },
};

pub const CONCERT_HARP: PatchSpec = PatchSpec {
    name: "CONCERT HARP",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("harp-mid"),
        root_hz: 293.66,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.68,
        resonance: 0.25,
        env_mod: 0.4,
        decay: 0.55,
        accent: 0.32,
    },
};

pub const HARPSICHORD: PatchSpec = PatchSpec {
    name: "HARPSICHORD",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("harpsichord-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.85,
        resonance: 0.35,
        env_mod: 0.6,
        decay: 0.35,
        accent: 0.58,
    },
};

pub const HARMONICA: PatchSpec = PatchSpec {
    name: "HARMONICA",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("harmonica-mid"),
        root_hz: 523.25,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: true,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.55,
        resonance: 0.25,
        env_mod: 0.35,
        decay: 0.75,
        accent: 0.3,
    },
};

pub const OCARINA: PatchSpec = PatchSpec {
    name: "OCARINA",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("ocarina-mid"),
        root_hz: 1046.50,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: true,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.6,
        resonance: 0.18,
        env_mod: 0.28,
        decay: 0.8,
        accent: 0.22,
    },
};

pub const UKULELE: PatchSpec = PatchSpec {
    name: "UKULELE",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("ukulele-mid"),
        root_hz: 261.63,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: false,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.74,
        resonance: 0.32,
        env_mod: 0.52,
        decay: 0.38,
        accent: 0.5,
    },
};

pub const HANG_DRUM: PatchSpec = PatchSpec {
    name: "HANG DRUM",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("hang-mid"),
        root_hz: 293.66,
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
        decay: 0.66,
        accent: 0.38,
    },
};

pub const TENOR_SAX: PatchSpec = PatchSpec {
    name: "TENOR SAX",
    zones: &[ZoneSpec {
        sample: SampleSource::Bundled("sax-mid"),
        root_hz: 523.25,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        looped: true,
    }],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.5,
        resonance: 0.32,
        env_mod: 0.45,
        decay: 0.72,
        accent: 0.34,
    },
};

pub const DAN_TRANH: PatchSpec = PatchSpec {
    name: "DAN TRANH",
    zones: &[
        ZoneSpec {
            sample: SampleSource::Bundled("koto-low"),
            root_hz: 486.33,
            key_low: 0,
            key_high: 76,
            level: 1.0,
            looped: false,
        },
        ZoneSpec {
            sample: SampleSource::Bundled("koto-high"),
            root_hz: 987.30,
            key_low: 77,
            key_high: 127,
            level: 1.0,
            looped: false,
        },
    ],
    launch: Tone {
        tuning: 0.5,
        cutoff: 0.66,
        resonance: 0.32,
        env_mod: 0.5,
        decay: 0.45,
        accent: 0.5,
    },
};

/// The `Acoustic` bank's sixteen patches, in the order the patch card offers them.
///
/// All multisamples rather than a keyboard split: the splits live in the Electronic and Vocal banks, and here the
/// registers belong to one instrument each.
pub const PATCHES: [PatchSpec; 16] = [
    GRAND_PIANO,
    PIANO_SOFT,
    PIANO_BRIGHT,
    UPRIGHT_PIANO,
    NYLON_GUITAR,
    STEEL_GUITAR,
    CLASSIC_GTR,
    ELECTRIC_BASS,
    CONCERT_HARP,
    HARPSICHORD,
    HARMONICA,
    OCARINA,
    UKULELE,
    HANG_DRUM,
    TENOR_SAX,
    DAN_TRANH,
];
