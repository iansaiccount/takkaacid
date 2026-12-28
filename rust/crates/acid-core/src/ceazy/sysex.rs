//! CZ-101/1000 SysEx voice dump parsing and encoding.
//!
//! The framing is pinned from the Casio CZ MIDI guide (`CZ.sysex.txt`), the
//! `CZ101_SYSEX_FORMAT.md` cross-check, real SynthLib/VirtualCZ dumps, and the
//! MIDIApps issue #56 hardware quirk:
//!
//! ```text
//! dump to CZ    (264 bytes): F0 44 00 00 70+ch 20 <program> <256 nibbles> F7
//! dump from CZ  (263 bytes): F0 44 00 00 70+ch 30 <256 nibbles> F7
//! ```
//!
//! A voice is 128 logical bytes transmitted as 256 nibble bytes, low nibble
//! first then high (`0x5F -> 0F 05`). There is no checksum and no bank message:
//! a bank is concatenation of single-voice messages, which this parser accepts
//! in either form, message by message. Other manufacturers' formats (Roland
//! `0x41`, Yamaha `0x43`) are rejected rather than guessed at.

use super::patch::{PATCH_LEN, PackedCeazyVoice};
use std::fmt;

/// Errors from a CEAZY `.syx` file.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SysexError {
    /// The file is empty.
    Empty,
    /// Not a MIDI SysEx message: no leading `F0` or a missing `F7` terminator.
    NotSysex,
    /// A truncated message or trailing bytes that do not form a message.
    WrongLength,
    /// A SysEx message from a manufacturer other than Casio (`0x44`).
    WrongManufacturer,
    /// The Casio header, command, channel or program byte is malformed, or the
    /// command is not one of the two voice-dump forms.
    UnsupportedFormat,
    /// A payload byte has a nibble above `0x0f`.
    Nibble,
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SysexError::Empty => write!(f, "the file is empty"),
            SysexError::NotSysex => write!(f, "not a MIDI SysEx message"),
            SysexError::WrongLength => write!(f, "a truncated or wrong-sized SysEx message"),
            SysexError::WrongManufacturer => write!(f, "not a Casio SysEx message"),
            SysexError::UnsupportedFormat => write!(f, "unsupported CEAZY SysEx format"),
            SysexError::Nibble => write!(f, "a CEAZY payload byte is not a nibble"),
        }
    }
}

impl std::error::Error for SysexError {}

/// Voices parsed from a CEAZY `.syx` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedCeazyVoices {
    pub voices: Vec<PackedCeazyVoice>,
}

const MANUFACTURER: u8 = 0x44;
const CHANNEL_MASK: u8 = 0x70;
const COMMAND_DUMP_TO_CZ: u8 = 0x20;
const COMMAND_DUMP_FROM_CZ: u8 = 0x30;
/// Canonical dump-to-CZ program byte: the temporary/edit buffer.
const CANONICAL_PROGRAM: u8 = 0x60;
const HEADER_LEN: usize = 7;
const NIBBLE_LEN: usize = PATCH_LEN * 2;
const MESSAGE_LEN_TO_CZ: usize = HEADER_LEN + NIBBLE_LEN + 1;
const MESSAGE_LEN_FROM_CZ: usize = 6 + NIBBLE_LEN + 1;

fn unpack_nibbles(nibbles: &[u8]) -> Result<PackedCeazyVoice, SysexError> {
    if nibbles.iter().any(|&byte| byte > 0x0f) {
        return Err(SysexError::Nibble);
    }
    let mut packed = [0u8; PATCH_LEN];
    for (index, byte) in packed.iter_mut().enumerate() {
        *byte = (nibbles[index * 2 + 1] << 4) | nibbles[index * 2];
    }
    Ok(PackedCeazyVoice(packed))
}

fn pack_nibbles(voice: &PackedCeazyVoice) -> [u8; NIBBLE_LEN] {
    let mut nibbles = [0u8; NIBBLE_LEN];
    for (index, &byte) in voice.0.iter().enumerate() {
        nibbles[index * 2] = byte & 0x0f;
        nibbles[index * 2 + 1] = byte >> 4;
    }
    nibbles
}

/// Parse one CEAZY voice dump or a file of concatenated 263/264-byte dumps.
///
/// Both the dump-to-CZ (264 bytes, command `0x20`) and dump-from-CZ (263 bytes,
/// command `0x30`) forms are accepted, in any order in one bank; the program
/// slot byte of a 264-byte dump is informational. Malformed, truncated, nibble
/// -invalid and other manufacturers' messages are rejected.
pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedCeazyVoices, SysexError> {
    if bytes.is_empty() {
        return Err(SysexError::Empty);
    }
    if bytes[0] != 0xf0 {
        return Err(SysexError::NotSysex);
    }
    let mut voices = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        let message = &bytes[offset..];
        if message[0] != 0xf0 {
            return Err(if voices.is_empty() {
                SysexError::NotSysex
            } else {
                SysexError::WrongLength
            });
        }
        if message.len() < 6 {
            return Err(SysexError::WrongLength);
        }
        if message[1] != MANUFACTURER {
            return Err(SysexError::WrongManufacturer);
        }
        if message[2] != 0x00 || message[3] != 0x00 || message[4] & 0xf0 != CHANNEL_MASK {
            return Err(SysexError::UnsupportedFormat);
        }
        let (message_len, data_start, has_program) = match message[5] {
            COMMAND_DUMP_TO_CZ => (MESSAGE_LEN_TO_CZ, 7usize, true),
            COMMAND_DUMP_FROM_CZ => (MESSAGE_LEN_FROM_CZ, 6usize, false),
            _ => return Err(SysexError::UnsupportedFormat),
        };
        if remaining < message_len {
            return Err(SysexError::WrongLength);
        }
        let program = if has_program { Some(message[6]) } else { None };
        if let Some(program) = program
            && program >= 0x80
        {
            return Err(SysexError::UnsupportedFormat);
        }
        if message[message_len - 1] != 0xf7 {
            return Err(SysexError::NotSysex);
        }
        let nibbles = &message[data_start..data_start + NIBBLE_LEN];
        voices.push(unpack_nibbles(nibbles)?);
        offset += message_len;
    }
    Ok(ImportedCeazyVoices { voices })
}

/// Encode one voice as a canonical 264-byte dump-to-CZ message (channel 0,
/// edit-buffer slot `0x60`).
pub fn encode_single_voice(voice: &PackedCeazyVoice) -> [u8; MESSAGE_LEN_TO_CZ] {
    let mut message = [0u8; MESSAGE_LEN_TO_CZ];
    message[0] = 0xf0;
    message[1] = MANUFACTURER;
    message[4] = CHANNEL_MASK;
    message[5] = COMMAND_DUMP_TO_CZ;
    message[6] = CANONICAL_PROGRAM;
    message[7..7 + NIBBLE_LEN].copy_from_slice(&pack_nibbles(voice));
    message[MESSAGE_LEN_TO_CZ - 1] = 0xf7;
    message
}

/// Encode a bank as concatenated canonical 264-byte single-voice messages.
pub fn encode_bank(voices: &[PackedCeazyVoice]) -> Vec<u8> {
    let mut out = Vec::with_capacity(voices.len() * MESSAGE_LEN_TO_CZ);
    for voice in voices {
        out.extend_from_slice(&encode_single_voice(voice));
    }
    out
}
