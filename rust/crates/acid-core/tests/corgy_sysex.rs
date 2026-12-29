//! CORGY SysEx codec tests: Korg 7-in-8 packing, single program (0x40),
//! all-program (0x4C) and all-data (0x50) messages, concatenated dumps, and
//! rejection of foreign/malformed input. All programs and all-data payloads
//! here are synthetic, built from our own test data; no Korg factory bytes or
//! external fixture is used.
use acid_core::corgy::{
    ImportedCorgyPrograms, PROGRAM_LEN, PackedCorgyProgram, SysexError, encode_all, encode_single,
    pack, parse_sysex, unpack,
};

const ALL_DATA_LEN: usize = 43_559;
const ALL_DATA_PROGRAMS_OFFSET: usize = 861 + 100 * 124;

fn test_program(seed: u8) -> PackedCorgyProgram {
    let mut raw = [0u8; PROGRAM_LEN];
    for (i, byte) in raw.iter_mut().enumerate() {
        *byte = seed.wrapping_mul(31).wrapping_add(i as u8).wrapping_mul(7) ^ 0xA5;
    }
    raw[0] = b'P';
    raw[1] = b'R';
    raw[2] = b'O';
    raw[3] = b'G';
    raw[4] = b'0' + (seed % 10);
    PackedCorgyProgram(raw)
}

fn test_programs() -> Vec<PackedCorgyProgram> {
    (0..100u8).map(test_program).collect()
}

fn encode_all_data(programs: &[PackedCorgyProgram]) -> Vec<u8> {
    assert_eq!(programs.len(), 100);
    let mut data = vec![0u8; ALL_DATA_LEN];
    for (i, byte) in data.iter_mut().enumerate() {
        *byte = (i as u32).wrapping_mul(13).wrapping_add(7) as u8;
    }
    for (i, program) in programs.iter().enumerate() {
        let start = ALL_DATA_PROGRAMS_OFFSET + i * PROGRAM_LEN;
        data[start..start + PROGRAM_LEN].copy_from_slice(&program.0);
    }
    let packed = pack(&data);
    assert_eq!(packed.len(), 49_782);
    let mut message = vec![0xF0, 0x42, 0x30, 0x19, 0x50, 0x00, 0x00, 0x00];
    message.extend_from_slice(&packed);
    message.push(0xF7);
    assert_eq!(message.len(), 49_791);
    message
}

#[test]
fn seven_in_eight_pack_round_trips_and_puts_msbs_in_the_header() {
    for len in [0usize, 1, 2, 3, 6, 7, 8, 13, 14, 143, 14_300, ALL_DATA_LEN] {
        let data: Vec<u8> = (0..len)
            .map(|i| (i.wrapping_mul(37).wrapping_add(11)) as u8)
            .collect();
        let packed = pack(&data);
        assert_eq!(packed.len(), len + len.div_ceil(7), "len {len}");
        assert!(packed.iter().all(|&byte| byte <= 0x7F));
        assert_eq!(unpack(&packed).expect("unpacks"), data, "len {len}");
    }

    // Header bit 0 is the first data byte's MSB; bit 1 the second's, etc.
    let packed = pack(&[0x80, 0x00, 0x81, 0x7F, 0x00, 0x00, 0x00]);
    assert_eq!(
        packed,
        vec![0b0000_0101, 0x00, 0x00, 0x01, 0x7F, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        unpack(&packed).unwrap(),
        vec![0x80, 0x00, 0x81, 0x7F, 0x00, 0x00, 0x00]
    );
}

#[test]
fn unpack_rejects_bad_packing() {
    // A data byte or header byte above 0x7F is not SysEx-safe.
    assert_eq!(unpack(&[0x80]), Err(SysexError::BadPacking));
    assert_eq!(
        unpack(&[0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
        Err(SysexError::BadPacking)
    );
    // A lone header with no data bytes.
    assert_eq!(unpack(&[0x00]), Err(SysexError::BadPacking));
    // A short final group whose header sets bits for absent bytes.
    assert_eq!(unpack(&[0x04, 0x00, 0x00]), Err(SysexError::BadPacking));
}

#[test]
fn a_0x40_program_dump_encodes_and_parses_byte_for_byte() {
    // Include every byte value 0..=255 across the raw 143 bytes.
    let mut raw = [0u8; PROGRAM_LEN];
    for (i, byte) in raw.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(2) ^ 0xA5;
    }
    let program = PackedCorgyProgram(raw);
    let message = encode_single(&program);
    assert_eq!(message.len(), 170);
    assert_eq!(&message[..5], &[0xF0, 0x42, 0x30, 0x19, 0x40]);
    assert_eq!(message[169], 0xF7);
    assert_eq!(
        parse_sysex(&message),
        Ok(ImportedCorgyPrograms {
            programs: vec![program],
        })
    );

    // Any MIDI channel nibble 0..=15 in byte 2 is accepted.
    for channel in 0..=15u8 {
        let mut msg = message;
        msg[2] = 0x30 | channel;
        assert_eq!(parse_sysex(&msg).unwrap().programs, vec![program]);
    }

    let init = acid_core::corgy::default_patch().to_packed();
    let msg = encode_single(&init);
    assert_eq!(parse_sysex(&msg).unwrap().programs, vec![init]);
}

#[test]
fn a_0x4c_all_program_dump_encodes_and_parses_100_programs() {
    let programs = test_programs();
    let message = encode_all(&programs);
    assert_eq!(message.len(), 16_350);
    assert_eq!(&message[..6], &[0xF0, 0x42, 0x30, 0x19, 0x4C, 0x00]);
    assert_eq!(message[16_349], 0xF7);
    assert_eq!(parse_sysex(&message).unwrap().programs, programs);
}

#[test]
fn a_synthetic_0x50_all_data_dump_extracts_the_100_programs_at_the_layout_offset() {
    let programs = test_programs();
    let message = encode_all_data(&programs);
    let parsed = parse_sysex(&message).expect("synthetic all-data dump parses");
    assert_eq!(parsed.programs, programs);

    // The payload in the global/combi/sequence sections is not mistaken for programs.
    assert_ne!(&parsed.programs[0].0[..], &[0u8; PROGRAM_LEN]);
}

#[test]
fn concatenated_single_all_program_and_all_data_messages_parse_in_order() {
    let single = test_program(7);
    let all_first = test_programs();
    let all_second: Vec<_> = (0..100u8).map(|i| test_program(100 + i)).collect();

    let mut file = Vec::new();
    file.extend_from_slice(&encode_single(&single));
    file.extend_from_slice(&encode_all(&all_first));
    file.extend_from_slice(&encode_all_data(&all_second));
    file.extend_from_slice(&encode_single(&test_program(9)));

    let parsed = parse_sysex(&file).expect("concatenated messages parse");
    assert_eq!(parsed.programs.len(), 1 + 100 + 100 + 1);
    assert_eq!(parsed.programs[0], single);
    assert_eq!(&parsed.programs[1..101], all_first.as_slice());
    assert_eq!(&parsed.programs[101..201], all_second.as_slice());
    assert_eq!(parsed.programs[201], test_program(9));
}

#[test]
fn foreign_manufacturers_and_wrong_family_are_rejected() {
    let good = encode_single(&test_program(1));

    let mut roland = good;
    roland[1] = 0x41;
    assert_eq!(parse_sysex(&roland), Err(SysexError::WrongManufacturer));

    let mut yamaha = good;
    yamaha[1] = 0x43;
    assert_eq!(parse_sysex(&yamaha), Err(SysexError::WrongManufacturer));

    let mut other_family = good;
    other_family[3] = 0x18;
    assert_eq!(parse_sysex(&other_family), Err(SysexError::NotM1));

    let mut bad_channel = good;
    bad_channel[2] = 0x20;
    assert_eq!(
        parse_sysex(&bad_channel),
        Err(SysexError::UnsupportedFormat)
    );
}

#[test]
fn malformed_and_unsupported_messages_are_rejected() {
    let program = test_program(2);
    let good_single = encode_single(&program);
    let good_all = encode_all(&test_programs());

    assert_eq!(parse_sysex(&[]), Err(SysexError::Empty));
    assert_eq!(parse_sysex(&[0x01, 0x02, 0x03]), Err(SysexError::NotSysex));
    assert_eq!(parse_sysex(&[0xF0]), Err(SysexError::WrongLength));

    // Unsupported function.
    let mut unsupported = good_single;
    unsupported[4] = 0x10;
    assert_eq!(
        parse_sysex(&unsupported),
        Err(SysexError::UnsupportedFormat)
    );

    // 0x4C's fixed preamble byte after the function must be 0x00.
    let mut bad_all_preamble = good_all.clone();
    bad_all_preamble[5] = 0x01;
    assert_eq!(
        parse_sysex(&bad_all_preamble),
        Err(SysexError::UnsupportedFormat)
    );

    // Missing terminator.
    let mut missing_f7 = good_single;
    missing_f7[169] = 0x00;
    assert_eq!(parse_sysex(&missing_f7), Err(SysexError::NotSysex));
    let mut missing_all_f7 = good_all.clone();
    missing_all_f7[16_349] = 0x00;
    assert_eq!(parse_sysex(&missing_all_f7), Err(SysexError::NotSysex));

    // Truncated messages and trailing non-message bytes.
    assert_eq!(
        parse_sysex(&good_single[..169]),
        Err(SysexError::WrongLength)
    );
    assert_eq!(
        parse_sysex(&good_all[..16_349]),
        Err(SysexError::WrongLength)
    );
    let mut trailing = good_single.to_vec();
    trailing.push(0x00);
    assert_eq!(parse_sysex(&trailing), Err(SysexError::WrongLength));

    // Bad 7-in-8 packing inside a valid header: header high bit and data high bit.
    let mut bad_header = good_single;
    bad_header[5] = 0x80;
    assert_eq!(parse_sysex(&bad_header), Err(SysexError::BadPacking));
    let mut bad_data = good_single;
    bad_data[6] = 0x80;
    assert_eq!(parse_sysex(&bad_data), Err(SysexError::BadPacking));
}

#[test]
fn malformed_all_data_layouts_are_rejected() {
    // A well-packed but non-standard-size all-data payload.
    let small_data = vec![0x11u8; 256];
    let mut small = vec![0xF0, 0x42, 0x30, 0x19, 0x50, 0x00, 0x00, 0x00];
    small.extend_from_slice(&pack(&small_data));
    small.push(0xF7);
    assert_eq!(parse_sysex(&small), Err(SysexError::AllDataLayout));

    // A truncated all-data message without its terminator.
    let good = encode_all_data(&test_programs());
    assert_eq!(
        parse_sysex(&good[..good.len() - 1]),
        Err(SysexError::WrongLength)
    );

    // A non-zero preamble byte with a high bit is not SysEx-safe packing.
    let mut bad_preamble = good;
    bad_preamble[5] = 0x80;
    assert_eq!(parse_sysex(&bad_preamble), Err(SysexError::BadPacking));
}
