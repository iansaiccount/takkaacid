//! TEXZY 4-op FM voice engine (inspired by the Yamaha TX81Z): the patch type, the
//! VCED/ACED/VMEM SysEx codec, the seven generated waveform tables, the
//! four-operator core with its eight algorithms, and the polyphonic machine.
//!
//! The byte layouts are pinned from the Yamaha TX81Z Owner's Manual, "System
//! Exclusive Data Format" (pp. 67-75), and cross-checked against the TEXZY
//! firmware's `LOAD_VOICE`/`SEND_SYSEX_VMEM` routines (raybellis/TX81Z) and
//! the factory bank in `acid-app/texzy_banks/tx81z-factory-d.syx`. The
//! engine's fixed-point scaffolding follows the same Apache-2.0 MSFA-derived
//! reference as `acid_core::fm` (see `NOTICE`), and its operator frequency
//! mapping follows the TX81Z firmware's ratio display routine (`SHOW_FREQUENCY`).

pub mod core;
pub mod machine;
pub mod patch;
pub mod sysex;
pub mod wave;

pub use core::{
    ALGORITHMS, TexzyNote, TexzyOpParams, TexzyVoiceCore, algorithm_flags, texzy_core_compute_64,
};
pub use machine::{Texzy, TexzyMachine};
pub use patch::{
    ACED_LEN, PackedTexzyVoice, TexzyOperator, TexzyPatch, TexzyWave, VCED_LEN, VMEM_LEN,
    default_patch,
};
pub use sysex::{
    ImportedTx81zVoices, SysexError, encode_aced, encode_bank, encode_vced, parse_sysex,
};
pub use wave::mk_wave;
