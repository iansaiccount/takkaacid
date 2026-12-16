//! DX7 SysEx single-voice and 32-voice bank parsing/encoding for FM voices.

use super::voice::{FmPatch, PackedVoice, expanded_to_packed, packed_to_expanded};
use std::fmt;

/// Errors from a DX7 `.syx` message.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SysexError {
    Empty,
    NotSysex,
    WrongLength,
    WrongManufacturer,
    Checksum,
    UnsupportedFormat,
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SysexError::Empty => write!(f, "the file is empty"),
            SysexError::NotSysex => write!(f, "not a MIDI SysEx message"),
            SysexError::WrongLength => write!(f, "a truncated or wrong-sized SysEx message"),
            SysexError::WrongManufacturer => write!(f, "not a Yamaha SysEx message"),
            SysexError::Checksum => write!(f, "the SysEx checksum is wrong"),
            SysexError::UnsupportedFormat => write!(f, "unsupported DX7 SysEx format"),
        }
    }
}

impl std::error::Error for SysexError {}

/// Voices parsed from a `.syx` message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedVoices {
    /// The voice name (single-voice message), or empty for a bank (the
    /// importer supplies the bank name from the file).
    pub name: String,
    pub voices: Vec<PackedVoice>,
}

const MANUFACTURER: u8 = 0x43;
const SINGLE_LEN: usize = 163;
const BANK_LEN: usize = 4104;
const SINGLE_FORMAT: [u8; 3] = [0x00, 0x01, 0x1b];
const BANK_FORMAT: [u8; 3] = [0x09, 0x20, 0x00];

fn checksum(data: &[u8]) -> u8 {
    let sum: u8 = data.iter().fold(0u8, |acc, &b| acc.wrapping_add(b & 0x7f));
    (!sum).wrapping_add(1) & 0x7f
}

/// Parse a DX7 single-voice (163-byte) or 32-voice bank (4104-byte) message.
pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedVoices, SysexError> {
    if bytes.is_empty() {
        return Err(SysexError::Empty);
    }
    if bytes[0] != 0xf0 {
        return Err(SysexError::NotSysex);
    }
    if bytes.len() < 8 {
        return Err(SysexError::WrongLength);
    }
    if bytes[1] != MANUFACTURER {
        return Err(SysexError::WrongManufacturer);
    }
    let format = [bytes[3], bytes[4], bytes[5]];
    let expected_len = if format == SINGLE_FORMAT {
        SINGLE_LEN
    } else if format == BANK_FORMAT {
        BANK_LEN
    } else {
        return Err(SysexError::UnsupportedFormat);
    };
    if bytes.len() != expected_len {
        return Err(SysexError::WrongLength);
    }
    if bytes[expected_len - 1] != 0xf7 {
        return Err(SysexError::NotSysex);
    }
    let payload_end = expected_len - 2;
    let data = &bytes[6..payload_end];
    if checksum(data) != bytes[payload_end] {
        return Err(SysexError::Checksum);
    }

    if format == SINGLE_FORMAT {
        let mut expanded = [0u8; 155];
        expanded.copy_from_slice(data);
        let packed = expanded_to_packed(&expanded);
        let name = FmPatch::from_packed(&packed).name;
        Ok(ImportedVoices {
            name,
            voices: vec![packed],
        })
    } else {
        let mut voices = Vec::with_capacity(32);
        for chunk in data.as_chunks::<128>().0 {
            voices.push(PackedVoice(*chunk));
        }
        Ok(ImportedVoices {
            name: String::new(),
            voices,
        })
    }
}

fn wrap(data: &[u8], format: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 8);
    out.push(0xf0);
    out.push(MANUFACTURER);
    out.push(0x00); // channel / unit
    out.extend_from_slice(&format);
    out.extend_from_slice(data);
    out.push(checksum(data));
    out.push(0xf7);
    out
}

/// Encode one packed voice as a standard 163-byte DX7 single-voice `.syx` message.
pub fn encode_single_voice(voice: &PackedVoice) -> Vec<u8> {
    let expanded = packed_to_expanded(voice);
    wrap(&expanded, SINGLE_FORMAT)
}

/// Encode 32 packed voices as a standard 4104-byte DX7 bank `.syx` message.
pub fn encode_bank(voices: &[PackedVoice; 32]) -> Vec<u8> {
    let mut data = Vec::with_capacity(4096);
    for voice in voices {
        data.extend_from_slice(&voice.0);
    }
    wrap(&data, BANK_FORMAT)
}
