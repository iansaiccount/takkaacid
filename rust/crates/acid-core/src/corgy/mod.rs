//! CORGY: the M1-style PCM workstation voice program model and SysEx codec.
//!
//! [`program`] owns the packed 143-byte program layout and typed accessors,
//! [`multisound`] the 48-entry multisound catalogue and M1 slot mapping, and
//! [`sysex`] the 7-in-8 Korg framing for program, all-program and all-data
//! dumps.

pub mod engine;
pub mod machine;
pub mod multisound;
pub mod program;
pub mod sysex;

pub use engine::CorgyBank;
pub use machine::{Corgy, CorgyMachine};
pub use multisound::Multisound;
pub use program::{
    CorgyPatch, MgWave, Octave, OscMode, Oscillator, PROGRAM_LEN, PackedCorgyProgram, default_patch,
};
pub use sysex::{
    ImportedCorgyPrograms, SysexError, encode_all, encode_single, pack, parse_sysex, unpack,
};
