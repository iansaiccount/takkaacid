//! Yamaha TX81Z 4-op FM voice data: the patch type and the VCED/ACED/VMEM
//! SysEx codec.
//!
//! The byte layouts are pinned from the Yamaha TX81Z Owner's Manual, "System
//! Exclusive Data Format" (pp. 67-75), and cross-checked against the TX81Z
//! firmware's `LOAD_VOICE`/`SEND_SYSEX_VMEM` routines (raybellis/TX81Z) and
//! the factory bank in `acid-app/tx81z_banks/tx81z-factory-d.syx`.

pub mod patch;
pub mod sysex;

pub use patch::{
    ACED_LEN, PackedTx81zVoice, Tx81zOperator, Tx81zPatch, Tx81zWave, VCED_LEN, VMEM_LEN,
    default_patch,
};
pub use sysex::{
    ImportedTx81zVoices, SysexError, encode_aced, encode_bank, encode_vced, parse_sysex,
};
