//! Korg M1-layout SysEx program codec for CORGY.
//!
//! Framing follows the M1 Program Parameter Dump and All Data Dump layouts
//! (Korg M1 MIDI implementation; Patchwork MIT reference; MAME `korgm1.cpp`
//! BSD-3-Clause — see `NOTICE`). Korg's 7-in-8 packing sends up to seven
//! 8-bit data bytes as one header byte (whose bit `i` is data byte `i`'s
//! most-significant bit) followed by the data bytes with bit 7 cleared:
//!
//! ```text
//! program dump    (170 bytes):  F0 42 3n 19 40 <164 packed> F7
//! all-program     (16350):      F0 42 3n 19 4C 00 <16343 packed> F7
//! all-data        (variable):   F0 42 3n 19 50 <3 preamble> <packed> F7
//! ```
//!
//! A single program is 143 raw bytes (packed to 164), an all-program dump is
//! 100 programs (14300 raw -> 16343 packed), and an all-data dump's standard
//! full layout is 43559 raw bytes: 861 global bytes, 100 combis of 124 bytes,
//! then 100 programs of 143 bytes at offset 13261, then sequence data. Only
//! the 100 programs are extracted; the rest of an all-data dump is validated
//! for the standard size and discarded.
//!
//! Other manufacturers, non-M1 families, unsupported functions, wrong sizes,
//! bad packing and non-standard all-data layouts are rejected with a typed
//! error and never cross-parsed.

use super::program::{PROGRAM_LEN, PackedCorgyProgram};
use std::fmt;

/// Errors from parsing a CORGY SysEx file.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SysexError {
    /// The input is empty.
    Empty,
    /// Not a MIDI SysEx message: no leading `F0` or a missing `F7` terminator.
    NotSysex,
    /// A SysEx message from a manufacturer other than Korg (`0x42`).
    WrongManufacturer,
    /// A Korg message whose family byte is not the M1 family (`0x19`).
    NotM1,
    /// A malformed header or an unsupported function byte.
    UnsupportedFormat,
    /// A truncated message, wrong payload size, or trailing non-message bytes.
    WrongLength,
    /// A 7-in-8 group is malformed or a data byte has bit 7 set.
    BadPacking,
    /// A well-packed all-data dump whose unpacked payload is not the standard
    /// full-size layout.
    AllDataLayout,
}

impl fmt::Display for SysexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SysexError::Empty => write!(f, "the file is empty"),
            SysexError::NotSysex => write!(f, "not a MIDI SysEx message"),
            SysexError::WrongManufacturer => write!(f, "not a Korg SysEx message"),
            SysexError::NotM1 => write!(f, "not an M1-family SysEx message"),
            SysexError::UnsupportedFormat => write!(f, "unsupported CORGY SysEx format"),
            SysexError::WrongLength => write!(f, "a truncated or wrong-sized SysEx message"),
            SysexError::BadPacking => write!(f, "a CORGY payload has bad 7-in-8 packing"),
            SysexError::AllDataLayout => {
                write!(f, "a CORGY all-data dump has a non-standard layout")
            }
        }
    }
}

impl std::error::Error for SysexError {}

/// Programs parsed from a CORGY `.syx` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedCorgyPrograms {
    pub programs: Vec<PackedCorgyProgram>,
}

const MANUFACTURER: u8 = 0x42;
const FAMILY: u8 = 0x19;
const CHANNEL_MASK: u8 = 0x30;
const FUNC_PROGRAM: u8 = 0x40;
const FUNC_ALL_PROGRAM: u8 = 0x4c;
const FUNC_ALL_DATA: u8 = 0x50;
const SYSEX_START: u8 = 0xf0;
const SYSEX_END: u8 = 0xf7;

const HEADER_LEN: usize = 5;
const PACK_GROUP: usize = 7;

const SINGLE_PACKED_LEN: usize = 164;
const SINGLE_MESSAGE_LEN: usize = HEADER_LEN + SINGLE_PACKED_LEN + 1;

const PROGRAM_COUNT: usize = 100;
const ALL_PROGRAM_RAW_LEN: usize = PROGRAM_COUNT * PROGRAM_LEN;
const ALL_PROGRAM_PACKED_LEN: usize = 16_343;
const ALL_PROGRAM_MESSAGE_LEN: usize = 6 + ALL_PROGRAM_PACKED_LEN + 1;

const ALL_DATA_PREAMBLE_LEN: usize = 3;
const ALL_DATA_PAYLOAD_START: usize = HEADER_LEN + ALL_DATA_PREAMBLE_LEN;
const ALL_DATA_GLOBAL_LEN: usize = 861;
const ALL_DATA_COMBIS: usize = 100;
const ALL_DATA_COMBI_LEN: usize = 124;
const ALL_DATA_PROGRAMS_OFFSET: usize = ALL_DATA_GLOBAL_LEN + ALL_DATA_COMBIS * ALL_DATA_COMBI_LEN;
const ALL_DATA_LEN: usize = 43_559;

/// Pack 8-bit data bytes into Korg 7-in-8 form.
///
/// Each group takes up to seven data bytes and emits one header byte whose
/// bit `i` is data byte `i`'s bit 7, followed by the data bytes masked to
/// seven bits. Every emitted byte is `<= 0x7F`.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len().div_ceil(PACK_GROUP));
    for chunk in data.chunks(PACK_GROUP) {
        let mut header = 0u8;
        for (i, &byte) in chunk.iter().enumerate() {
            if byte & 0x80 != 0 {
                header |= 1 << i;
            }
        }
        out.push(header);
        for &byte in chunk {
            out.push(byte & 0x7f);
        }
    }
    out
}

/// Unpack Korg 7-in-8 bytes back into 8-bit data bytes.
///
/// Rejects a header or data byte with bit 7 set, a lone header with no data,
/// and a short final group whose header sets bits for absent data bytes.
pub fn unpack(packed: &[u8]) -> Result<Vec<u8>, SysexError> {
    let mut out = Vec::with_capacity(packed.len());
    let mut index = 0usize;
    while index < packed.len() {
        let header = packed[index];
        if header > 0x7f {
            return Err(SysexError::BadPacking);
        }
        index += 1;
        let remaining = packed.len() - index;
        let take = remaining.min(PACK_GROUP);
        if take == 0 {
            return Err(SysexError::BadPacking);
        }
        if header >> take != 0 {
            return Err(SysexError::BadPacking);
        }
        for bit in 0..take {
            let byte = packed[index + bit];
            if byte > 0x7f {
                return Err(SysexError::BadPacking);
            }
            out.push(byte | (((header >> bit) & 1) << 7));
        }
        index += take;
    }
    Ok(out)
}

fn program_from_data(data: &[u8]) -> PackedCorgyProgram {
    let mut raw = [0u8; PROGRAM_LEN];
    raw.copy_from_slice(data);
    PackedCorgyProgram(raw)
}

/// Parse one or more concatenated CORGY SysEx messages.
///
/// Accepts 0x40 program dumps (143 raw -> 164 packed), 0x4C all-program dumps
/// (100 programs) and 0x50 all-data dumps (extracting the standard-layout 100
/// programs), in any order in one file. Other manufacturers, families,
/// functions, lengths, bad packing and non-standard all-data layouts are
/// rejected.
pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedCorgyPrograms, SysexError> {
    if bytes.is_empty() {
        return Err(SysexError::Empty);
    }
    let mut programs = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let message = &bytes[offset..];
        if message[0] != SYSEX_START {
            return Err(if offset == 0 {
                SysexError::NotSysex
            } else {
                SysexError::WrongLength
            });
        }
        if message.len() < HEADER_LEN + 1 {
            return Err(SysexError::WrongLength);
        }
        if message[1] != MANUFACTURER {
            return Err(SysexError::WrongManufacturer);
        }
        if message[2] & 0xf0 != CHANNEL_MASK {
            return Err(SysexError::UnsupportedFormat);
        }
        if message[3] != FAMILY {
            return Err(SysexError::NotM1);
        }
        let message_len = match message[4] {
            FUNC_PROGRAM => {
                if message.len() < SINGLE_MESSAGE_LEN {
                    return Err(SysexError::WrongLength);
                }
                if message[SINGLE_MESSAGE_LEN - 1] != SYSEX_END {
                    return Err(SysexError::NotSysex);
                }
                let payload = &message[HEADER_LEN..HEADER_LEN + SINGLE_PACKED_LEN];
                let data = unpack(payload)?;
                if data.len() != PROGRAM_LEN {
                    return Err(SysexError::WrongLength);
                }
                programs.push(program_from_data(&data));
                SINGLE_MESSAGE_LEN
            }
            FUNC_ALL_PROGRAM => {
                if message.len() < ALL_PROGRAM_MESSAGE_LEN {
                    return Err(SysexError::WrongLength);
                }
                if message[HEADER_LEN] != 0x00 {
                    return Err(SysexError::UnsupportedFormat);
                }
                if message[ALL_PROGRAM_MESSAGE_LEN - 1] != SYSEX_END {
                    return Err(SysexError::NotSysex);
                }
                let payload = &message[HEADER_LEN + 1..HEADER_LEN + 1 + ALL_PROGRAM_PACKED_LEN];
                let data = unpack(payload)?;
                if data.len() != ALL_PROGRAM_RAW_LEN {
                    return Err(SysexError::WrongLength);
                }
                for index in 0..PROGRAM_COUNT {
                    let start = index * PROGRAM_LEN;
                    programs.push(program_from_data(&data[start..start + PROGRAM_LEN]));
                }
                ALL_PROGRAM_MESSAGE_LEN
            }
            FUNC_ALL_DATA => {
                if message.len() <= ALL_DATA_PAYLOAD_START {
                    return Err(SysexError::WrongLength);
                }
                if message[HEADER_LEN..ALL_DATA_PAYLOAD_START]
                    .iter()
                    .any(|&byte| byte > 0x7f)
                {
                    return Err(SysexError::BadPacking);
                }
                let end = message[ALL_DATA_PAYLOAD_START..]
                    .iter()
                    .position(|&byte| byte == SYSEX_END)
                    .map(|position| ALL_DATA_PAYLOAD_START + position)
                    .ok_or(SysexError::WrongLength)?;
                let payload = &message[ALL_DATA_PAYLOAD_START..end];
                let data = unpack(payload)?;
                if data.len() != ALL_DATA_LEN {
                    return Err(SysexError::AllDataLayout);
                }
                for index in 0..PROGRAM_COUNT {
                    let start = ALL_DATA_PROGRAMS_OFFSET + index * PROGRAM_LEN;
                    programs.push(program_from_data(&data[start..start + PROGRAM_LEN]));
                }
                end + 1
            }
            _ => return Err(SysexError::UnsupportedFormat),
        };
        offset += message_len;
    }
    Ok(ImportedCorgyPrograms { programs })
}

/// Encode one program as a canonical 170-byte program dump (channel 0,
/// function `0x40`).
pub fn encode_single(program: &PackedCorgyProgram) -> [u8; SINGLE_MESSAGE_LEN] {
    let packed = pack(&program.0);
    let mut message = [0u8; SINGLE_MESSAGE_LEN];
    message[0] = SYSEX_START;
    message[1] = MANUFACTURER;
    message[2] = CHANNEL_MASK;
    message[3] = FAMILY;
    message[4] = FUNC_PROGRAM;
    message[HEADER_LEN..HEADER_LEN + SINGLE_PACKED_LEN].copy_from_slice(&packed);
    message[SINGLE_MESSAGE_LEN - 1] = SYSEX_END;
    message
}

/// Encode up to 100 programs as a canonical 16350-byte all-program dump
/// (channel 0, function `0x4C`, leading `0x00`). A shorter slice is padded
/// with empty programs; a longer slice's first 100 programs are used.
pub fn encode_all(programs: &[PackedCorgyProgram]) -> Vec<u8> {
    let mut raw = vec![0u8; ALL_PROGRAM_RAW_LEN];
    for (index, program) in programs.iter().take(PROGRAM_COUNT).enumerate() {
        let start = index * PROGRAM_LEN;
        raw[start..start + PROGRAM_LEN].copy_from_slice(&program.0);
    }
    let packed = pack(&raw);
    let mut out = Vec::with_capacity(ALL_PROGRAM_MESSAGE_LEN);
    out.extend_from_slice(&[
        SYSEX_START,
        MANUFACTURER,
        CHANNEL_MASK,
        FAMILY,
        FUNC_ALL_PROGRAM,
        0x00,
    ]);
    out.extend_from_slice(&packed);
    out.push(SYSEX_END);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_sizes_match_the_m1_wire_layout() {
        assert_eq!(pack(&[0u8; PROGRAM_LEN]).len(), SINGLE_PACKED_LEN);
        assert_eq!(
            pack(&[0u8; ALL_PROGRAM_RAW_LEN]).len(),
            ALL_PROGRAM_PACKED_LEN
        );
        assert_eq!(pack(&[0u8; ALL_DATA_LEN]).len(), 49_782);
        assert_eq!(encode_single(&PackedCorgyProgram::default()).len(), 170);
        assert_eq!(encode_all(&[]).len(), 16_350);
    }
}
