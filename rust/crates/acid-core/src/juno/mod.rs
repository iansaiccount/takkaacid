//! Roland Juno-106 subtractive-analog voice: its patch format and SysEx codec.
//!
//! The single-patch SysEx layout is pinned from the three fetched specs —
//! `hinzen.de/midi/juno-106/howto-02.html`, `sid6581.net/synths/juno/j106sysex.txt`,
//! and `shorepine/amy` `amy/juno.py` — and recorded in `tests/juno_voice.rs`.

pub mod patch;
pub mod sysex;

pub use patch::{Chorus, JunoPatch, PackedJunoVoice, Wave, default_patch};
pub use sysex::{ImportedJunoVoices, SysexError, encode_single_voice, parse_sysex};
