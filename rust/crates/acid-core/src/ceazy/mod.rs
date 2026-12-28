//! CEAZY: a Casio CZ-101/1000-style phase-distortion voice.
//!
//! This module owns the packed 128-byte voice, the 256-nibble SysEx codec
//! (`patch`, `sysex`), and the functional phase-distortion engine and
//! polyphonic machine added by the engine task.

pub mod patch;
pub mod sysex;

pub use patch::{
    CeazyPatch, LineSelect, Modulation, PATCH_LEN, PackedCeazyVoice, Step, StepEnvelope,
    VibratoWave, Waveform, default_patch,
};
pub use sysex::{ImportedCeazyVoices, SysexError, encode_bank, encode_single_voice, parse_sysex};
