//! DX7-voice-compatible six-operator FM synthesis.
//!
//! Port reference: Apache-2.0 MSFA-derived code from M-VAVE `fm1_open`
//! commit 1c93fc6b3cf8a121b0cd1f96c117583972779087, itself derived from
//! Google MSFA. See the crate `NOTICE` for full attribution.

pub mod core;
pub mod env;
pub mod lfo;
pub mod machine;
pub mod pitchenv;
pub mod sysex;
pub mod tables;
pub mod voice;

pub use core::{ALGORITHMS, FmCtrl, FmNote, FmVoiceCore, algorithm_flags};
pub use env::FmEnvelope;
pub use lfo::FmLfo;
pub use machine::{Fm, FmMachine};
pub use pitchenv::FmPitchEnvelope;
pub use sysex::SysexError;
pub use voice::{FmPatch, Operator, PackedVoice};

/// Short attribution string carried by the module and checked with the notice.
pub const ATTRIBUTION: &str = "FM engine ported from Apache-2.0 MSFA-derived code in m-vave/fm1_open commit \
1c93fc6b3cf8a121b0cd1f96c117583972779087 (Google MSFA / M-VAVE modifications); Apache-2.0.";
