//! Roland Juno-106 subtractive-analog voice: its patch format, SysEx codec,
//! and the polyphonic engine (PWM DCO, cascaded-OTA low-pass, two-mode chorus,
//! six-voice machine).
//!
//! The single-patch SysEx layout is pinned from the three fetched specs —
//! `hinzen.de/midi/juno-106/howto-02.html`, `sid6581.net/synths/juno/j106sysex.txt`,
//! and `shorepine/amy` `amy/juno.py` — and recorded in `tests/junior_voice.rs`.
//! The OTA filter, PWM DCO and chorus are functional models, not
//! component-level emulations of the IR3109/BBD hardware.

pub mod chorus;
pub mod dco;
pub mod machine;
pub mod ota;
pub mod patch;
pub mod sysex;

pub use chorus::{ChorusMode, JuniorChorus};
pub use dco::Dco;
pub use machine::{Junior, JuniorMachine};
pub use ota::OtaFilter;
pub use patch::{Chorus, JuniorPatch, PackedJuniorVoice, Wave, default_patch};
pub use sysex::{ImportedJunoVoices, SysexError, encode_single_voice, parse_sysex};
