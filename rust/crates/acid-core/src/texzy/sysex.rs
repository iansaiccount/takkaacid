//! TEXZY SysEx bank parsing/encoding and VCED/ACED bulk-message building.
//!
//! The formats are pinned from the Yamaha TX81Z Owner's Manual, "System
//! Exclusive Data Format" (pp. 67-75):
//!
//! ```text
//! VCED bulk:    F0 43 0n 03 00 5D  <93 bytes>                   checksum F7  (101 bytes)
//! ACED bulk:    F0 43 0n 7E 00 21  "LM  8976AE" <23 bytes>      checksum F7  (41 bytes)
//! VMEM bank:    F0 43 0n 04 20 00  <32 x 128 bytes = 4096>       checksum F7  (4104 bytes)
//! ```
//!
//! The `0x20 0x00` size field of the VMEM bank is the 7-bit encoding of 4096
//! (the manual's printed `10 00` is a typo; the factory bank carries `20 00`).
//! The ACED bulk size `0x00 0x21` counts the 10-byte ASCII header plus the 23
//! ACED bytes (33), so the whole message is 6 + 33 + 2 = 41 bytes; the header
//! is included in the checksum. The checksum is the two's complement of the
//! lower 7 bits of the sum of all data bytes.

use super::patch::{ACED_LEN, PackedTexzyVoice, TexzyPatch, VMEM_LEN};
use std::fmt;

/// Errors from a TEXZY `.syx` message.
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
            SysexError::UnsupportedFormat => write!(f, "unsupported TEXZY SysEx format"),
        }
    }
}

impl std::error::Error for SysexError {}

/// Voices parsed from a TEXZY `.syx` message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedTx81zVoices {
    /// The voice name (single-voice message), or empty for a bank (the
    /// importer supplies the bank name from the file).
    pub name: String,
    pub voices: Vec<PackedTexzyVoice>,
}

const MANUFACTURER: u8 = 0x43;
const VCED_FORMAT: [u8; 3] = [0x03, 0x00, 0x5d];
const ACED_FORMAT: [u8; 3] = [0x7e, 0x00, 0x21];
const VMEM_FORMAT: [u8; 3] = [0x04, 0x20, 0x00];
const ACED_HEADER: &[u8; 10] = b"LM  8976AE";
const BANK_VOICES: usize = 32;
const BANK_MESSAGE_LEN: usize = 6 + BANK_VOICES * VMEM_LEN + 2;

fn checksum(data: &[u8]) -> u8 {
    let sum: u8 = data.iter().fold(0u8, |acc, &b| acc.wrapping_add(b & 0x7f));
    (!sum).wrapping_add(1) & 0x7f
}

/// Parse a TEXZY 32-voice VMEM bank dump (4104 bytes) into its 32 packed voices.
///
/// Only the VMEM bank format is accepted: a single-voice VCED/ACED pair is
/// not a bank, and an FM or Junior dump is rejected by its format triple.
pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedTx81zVoices, SysexError> {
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
    if format != VMEM_FORMAT {
        return Err(SysexError::UnsupportedFormat);
    }
    if bytes.len() != BANK_MESSAGE_LEN {
        return Err(SysexError::WrongLength);
    }
    if bytes[BANK_MESSAGE_LEN - 1] != 0xf7 {
        return Err(SysexError::NotSysex);
    }
    let payload_end = BANK_MESSAGE_LEN - 2;
    let data = &bytes[6..payload_end];
    if checksum(data) != bytes[payload_end] {
        return Err(SysexError::Checksum);
    }

    let mut voices = Vec::with_capacity(BANK_VOICES);
    for chunk in data.as_chunks::<{ VMEM_LEN }>().0 {
        voices.push(PackedTexzyVoice(*chunk));
    }
    Ok(ImportedTx81zVoices {
        name: String::new(),
        voices,
    })
}

fn wrap(data: &[u8], format: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 8);
    out.push(0xf0);
    out.push(MANUFACTURER);
    out.push(0x00); // channel / unit 1
    out.extend_from_slice(&format);
    out.extend_from_slice(data);
    out.push(checksum(data));
    out.push(0xf7);
    out
}

/// Encode 32 packed voices as a 4104-byte TEXZY VMEM bank `.syx` message.
pub fn encode_bank(voices: &[PackedTexzyVoice; BANK_VOICES]) -> Vec<u8> {
    let mut data = Vec::with_capacity(BANK_VOICES * VMEM_LEN);
    for voice in voices {
        data.extend_from_slice(&voice.0);
    }
    wrap(&data, VMEM_FORMAT)
}

/// Encode one patch's VCED payload as a 101-byte VCED bulk `.syx` message.
pub fn encode_vced(patch: &TexzyPatch) -> Vec<u8> {
    let (vced, _) = patch.to_vced_aced();
    wrap(&vced, VCED_FORMAT)
}

/// Encode one patch's ACED payload as a 41-byte ACED bulk `.syx` message.
pub fn encode_aced(patch: &TexzyPatch) -> Vec<u8> {
    let (_, aced) = patch.to_vced_aced();
    let mut data = Vec::with_capacity(10 + ACED_LEN);
    data.extend_from_slice(ACED_HEADER);
    data.extend_from_slice(&aced);
    wrap(&data, ACED_FORMAT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texzy::patch::{VCED_LEN, default_patch};

    const VCED_MESSAGE_BYTES: usize = 101;
    const ACED_MESSAGE_BYTES: usize = 41;
    const BANK_MESSAGE_BYTES: usize = 4104;
    const BANK_PAYLOAD_BYTES: usize = 4096;
    const ACED_HEADER_MAX: usize = 10;
    const ACED_PAYLOAD_BYTES: usize = 33;

    fn fixture_voices() -> [PackedTexzyVoice; 32] {
        let mut voices = [PackedTexzyVoice::default(); 32];
        for (slot, voice) in voices.iter_mut().enumerate() {
            let mut patch = default_patch();
            patch.name = format!("VOICE {:02}", slot + 1);
            patch.algorithm = (slot % 8) as u8;
            patch.feedback = (slot % 7) as u8;
            patch.transpose = (slot as u8) % 49;
            for (op_slot, op) in patch.operators.iter_mut().enumerate() {
                op.output_level = 10 + ((slot + op_slot) % 90) as u8;
                op.waveform = crate::texzy::patch::TexzyWave::ALL[(slot + op_slot) % 8];
            }
            *voice = patch.to_packed();
            voice.0[slot] = slot as u8;
        }
        voices
    }

    #[test]
    fn the_bank_envelope_is_pinned() {
        let voices = fixture_voices();
        let bank = encode_bank(&voices);
        assert_eq!(bank.len(), BANK_MESSAGE_BYTES);
        assert_eq!(&bank[..6], &[0xf0, 0x43, 0x00, 0x04, 0x20, 0x00]);
        assert_eq!(bank[BANK_MESSAGE_BYTES - 1], 0xf7);
        // 0x20 0x00 is 7-bit encoding of 4096.
        assert_eq!(
            (usize::from(bank[4]) << 7) | usize::from(bank[5]),
            BANK_PAYLOAD_BYTES
        );
        let sum: u8 = bank[6..BANK_MESSAGE_BYTES - 2]
            .iter()
            .fold(0u8, |acc, &b| acc.wrapping_add(b & 0x7f));
        assert_eq!(bank[BANK_MESSAGE_BYTES - 2], (!sum).wrapping_add(1) & 0x7f);
    }

    #[test]
    fn a_bank_round_trips_parse_encode_parse() {
        let voices = fixture_voices();
        let encoded = encode_bank(&voices);
        let parsed = parse_sysex(&encoded).unwrap();
        assert_eq!(parsed.name, "");
        assert_eq!(parsed.voices, voices);

        let reencoded = encode_bank(&parsed.voices.clone().try_into().unwrap());
        assert_eq!(reencoded, encoded);
        assert_eq!(parse_sysex(&reencoded).unwrap(), parsed);
    }

    #[test]
    fn vced_bulk_envelope_is_pinned() {
        let patch = default_patch();
        let msg = encode_vced(&patch);
        assert_eq!(msg.len(), VCED_MESSAGE_BYTES);
        assert_eq!(&msg[..6], &[0xf0, 0x43, 0x00, 0x03, 0x00, 0x5d]);
        assert_eq!(msg[VCED_MESSAGE_BYTES - 1], 0xf7);
        let (vced, _) = patch.to_vced_aced();
        assert_eq!(&msg[6..6 + VCED_LEN], &vced);
        let payload = &msg[6..6 + VCED_LEN];
        let sum: u8 = payload
            .iter()
            .fold(0u8, |acc, &b| acc.wrapping_add(b & 0x7f));
        assert_eq!(msg[VCED_MESSAGE_BYTES - 2], (!sum).wrapping_add(1) & 0x7f);
    }

    #[test]
    fn aced_bulk_envelope_is_pinned() {
        let patch = default_patch();
        let msg = encode_aced(&patch);
        assert_eq!(msg.len(), ACED_MESSAGE_BYTES);
        assert_eq!(&msg[..6], &[0xf0, 0x43, 0x00, 0x7e, 0x00, 0x21]);
        assert_eq!(&msg[6..6 + ACED_HEADER_MAX], b"LM  8976AE");
        // The header (10) + ACED payload (23) = 33 = 0x21, the size field's value.
        assert_eq!(10 + ACED_LEN, ACED_PAYLOAD_BYTES);
        assert_eq!(
            (usize::from(msg[4]) << 7) | usize::from(msg[5]),
            ACED_PAYLOAD_BYTES
        );
        assert_eq!(msg[ACED_MESSAGE_BYTES - 1], 0xf7);
        let (_, aced) = patch.to_vced_aced();
        assert_eq!(&msg[16..16 + ACED_LEN], &aced);
        let payload = &msg[6..16 + ACED_LEN];
        let sum: u8 = payload
            .iter()
            .fold(0u8, |acc, &b| acc.wrapping_add(b & 0x7f));
        assert_eq!(msg[ACED_MESSAGE_BYTES - 2], (!sum).wrapping_add(1) & 0x7f);
    }

    #[test]
    fn malformed_messages_are_rejected() {
        assert_eq!(parse_sysex(&[]), Err(SysexError::Empty));
        assert_eq!(parse_sysex(&[0x00; 4104]), Err(SysexError::NotSysex));

        let mut bank = encode_bank(&fixture_voices());
        let mut wrong_manufacturer = bank.clone();
        wrong_manufacturer[1] = 0x41; // Roland
        assert_eq!(
            parse_sysex(&wrong_manufacturer),
            Err(SysexError::WrongManufacturer)
        );

        let mut wrong_format = bank.clone();
        wrong_format[3..6].copy_from_slice(&[0x09, 0x20, 0x00]); // DX7 bank
        assert_eq!(
            parse_sysex(&wrong_format),
            Err(SysexError::UnsupportedFormat)
        );

        let it = bank.clone();
        assert_eq!(
            parse_sysex(&it[..BANK_MESSAGE_BYTES - 1]),
            Err(SysexError::WrongLength)
        );

        let mut bad_checksum = bank.clone();
        bad_checksum[BANK_MESSAGE_BYTES - 2] ^= 0x01;
        assert_eq!(parse_sysex(&bad_checksum), Err(SysexError::Checksum));

        let mut no_eox = bank.clone();
        no_eox[BANK_MESSAGE_BYTES - 1] = 0x00;
        assert_eq!(parse_sysex(&no_eox), Err(SysexError::NotSysex));

        bank.truncate(7);
        assert_eq!(parse_sysex(&bank), Err(SysexError::WrongLength));
    }
}
