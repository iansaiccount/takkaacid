//! Juno-106 SysEx single-patch parsing and encoding.
//!
//! The format is pinned from `hinzen.de/midi/juno-106/howto-02.html`,
//! `sid6581.net/synths/juno/j106sysex.txt`, and `shorepine/amy` `amy/juno.py`:
//! a single-patch dump is 24 bytes,
//!
//! ```text
//! F0  41  30  0n  pp  <18 parameter bytes, each 0..=127>  F7
//! ```
//!
//! `0x30` is the patch/bank-change message type, `0n` is the MIDI channel minus
//! one, and `pp` is the patch number (0..=63 bank A, 64..=127 bank B) which a
//! receiving Junior ignores. The `0x32` message type is the separate single-control
//! change (`F0 41 32 0n cc vv F7`), not a patch dump. There is no checksum.

use super::patch::{PATCH_LEN, PackedJuniorVoice};
use std::fmt;

/// Errors from a Juno-106 `.syx` message.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SysexError {
    Empty,
    NotSysex,
    WrongLength,
    WrongManufacturer,
    UnsupportedFormat,
    /// A payload byte has its top bit set; SysEx data bytes are 0..=127.
    DataByte,
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SysexError::Empty => write!(f, "the file is empty"),
            SysexError::NotSysex => write!(f, "not a MIDI SysEx message"),
            SysexError::WrongLength => write!(f, "a truncated or wrong-sized SysEx message"),
            SysexError::WrongManufacturer => write!(f, "not a Roland SysEx message"),
            SysexError::UnsupportedFormat => write!(f, "unsupported Juno-106 SysEx format"),
            SysexError::DataByte => {
                write!(f, "a Juno-106 parameter byte has its top bit set")
            }
        }
    }
}

impl std::error::Error for SysexError {}

/// Voices parsed from a Juno-106 `.syx` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedJunoVoices {
    /// Always empty: the Juno-106 patch dump carries no voice name.
    pub name: String,
    pub voices: Vec<PackedJuniorVoice>,
}

const MANUFACTURER: u8 = 0x41;
const MESSAGE_TYPE: u8 = 0x30;
/// `F0 41 30 0n pp` (5) + 18 payload bytes + `F7` (1).
const MESSAGE_LEN: usize = 5 + PATCH_LEN + 1;

fn parse_message(chunk: &[u8]) -> Result<PackedJuniorVoice, SysexError> {
    if chunk[0] != 0xf0 {
        return Err(SysexError::NotSysex);
    }
    if chunk[1] != MANUFACTURER {
        return Err(SysexError::WrongManufacturer);
    }
    if chunk[2] != MESSAGE_TYPE {
        return Err(SysexError::UnsupportedFormat);
    }
    if chunk[3] & 0xf0 != 0 {
        return Err(SysexError::UnsupportedFormat);
    }
    if chunk[4] >= 0x80 {
        return Err(SysexError::UnsupportedFormat);
    }
    if chunk[MESSAGE_LEN - 1] != 0xf7 {
        return Err(SysexError::NotSysex);
    }
    let data = &chunk[5..5 + PATCH_LEN];
    if data.iter().any(|&byte| byte >= 0x80) {
        return Err(SysexError::DataByte);
    }
    let mut packed = [0u8; PATCH_LEN];
    packed.copy_from_slice(data);
    Ok(PackedJuniorVoice(packed))
}

/// Parse one Juno-106 single-patch dump, or a file of concatenated single-patch
/// dumps (how a Junior librarian stores a bank: the Juno-106 has no bank dump).
pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedJunoVoices, SysexError> {
    if bytes.is_empty() {
        return Err(SysexError::Empty);
    }
    if bytes[0] != 0xf0 {
        return Err(SysexError::NotSysex);
    }
    if bytes.len() < MESSAGE_LEN || !bytes.len().is_multiple_of(MESSAGE_LEN) {
        return Err(SysexError::WrongLength);
    }
    let mut voices = Vec::with_capacity(bytes.len() / MESSAGE_LEN);
    for chunk in bytes.as_chunks::<MESSAGE_LEN>().0 {
        voices.push(parse_message(chunk)?);
    }
    Ok(ImportedJunoVoices {
        name: String::new(),
        voices,
    })
}

/// Encode one packed voice as a 24-byte Juno-106 single-patch `.syx` message
/// (channel nibble 0 = MIDI channel 1, patch number 0).
pub fn encode_single_voice(voice: &PackedJuniorVoice) -> Vec<u8> {
    let mut out = Vec::with_capacity(MESSAGE_LEN);
    out.extend_from_slice(&[0xf0, MANUFACTURER, MESSAGE_TYPE, 0x00, 0x00]);
    out.extend_from_slice(&voice.0);
    out.push(0xf7);
    out
}
