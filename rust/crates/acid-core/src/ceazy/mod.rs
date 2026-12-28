//! CEAZY: a Casio CZ-101/1000-style phase-distortion voice.
//!
//! This module owns the packed 128-byte voice, the 256-nibble SysEx codec
//! (`patch`, `sysex`), and the functional phase-distortion engine (`env`, `pd`,
//! `vibrato`, `machine`).

pub mod env;
pub mod machine;
pub mod patch;
pub mod pd;
pub mod sysex;
pub mod vibrato;

pub use env::{EnvelopeKind, EnvelopeRunner, dca_rate_scale, dco_semitones, dcw_effect_scale};
pub use machine::{Ceazy, CeazyMachine};
pub use patch::{
    CeazyPatch, LineSelect, Modulation, PATCH_LEN, PackedCeazyVoice, Step, StepEnvelope,
    VibratoWave, Waveform, default_patch,
};
pub use pd::PdOscillator;
pub use sysex::{ImportedCeazyVoices, SysexError, encode_bank, encode_single_voice, parse_sysex};
pub use vibrato::VibratoLfo;
