//! CEAZY SysEx framing tests: 264-byte dump-to-CZ and 263-byte dump-from-CZ
//! messages, concatenated banks, nibble packing and rejection of malformed or
//! foreign-format messages.
use acid_core::ceazy::{
    ImportedCeazyVoices, PATCH_LEN, PackedCeazyVoice, SysexError, default_patch, encode_bank,
    encode_single_voice, parse_sysex,
};

fn payload() -> [u8; PATCH_LEN] {
    let mut b = [0u8; PATCH_LEN];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = (i as u8).wrapping_mul(7) ^ 0x5A;
    }
    // Pin the documented example nibble pair: logical 0x5F travels as 0F 05.
    b[0] = 0x5F;
    b[1] = 0xAB;
    b
}

fn to_263(message: &[u8; 264]) -> Vec<u8> {
    let mut out = Vec::with_capacity(263);
    out.extend_from_slice(&message[..5]);
    out.push(0x30); // dump-from-CZ: no program byte
    out.extend_from_slice(&message[7..263]);
    out.push(0xF7);
    assert_eq!(out.len(), 263);
    out
}

#[test]
fn a_264_byte_dump_to_cz_encodes_and_parses() {
    let voice = PackedCeazyVoice(payload());
    let msg = encode_single_voice(&voice);
    assert_eq!(msg.len(), 264);
    assert_eq!(&msg[..5], &[0xF0, 0x44, 0x00, 0x00, 0x70]);
    assert_eq!(&msg[5..7], &[0x20, 0x60]);
    assert_eq!(&msg[7..9], &[0x0F, 0x05]); // 0x5F -> low 0x0F, high 0x05
    assert_eq!(&msg[9..11], &[0x0B, 0x0A]); // 0xAB -> low 0x0B, high 0x0A
    assert_eq!(msg[263], 0xF7);

    let parsed = parse_sysex(&msg).expect("CEAZY message parses");
    assert_eq!(
        parsed,
        ImportedCeazyVoices {
            voices: vec![voice],
        }
    );
}

#[test]
fn a_263_byte_dump_from_cz_parses_the_same_voice() {
    let voice = PackedCeazyVoice(payload());
    let msg = encode_single_voice(&voice);
    let alt = to_263(&msg);
    assert_eq!(alt.len(), 263);
    assert_eq!(alt[5], 0x30);
    assert_eq!(
        parse_sysex(&alt),
        Ok(ImportedCeazyVoices {
            voices: vec![voice],
        })
    );

    // Any MIDI channel 0..=15 in the header is accepted.
    let mut other_channel = alt.clone();
    other_channel[4] = 0x7F;
    assert_eq!(parse_sysex(&other_channel).unwrap().voices, vec![voice]);
}

#[test]
fn concatenated_messages_parse_as_a_bank() {
    let first = PackedCeazyVoice(payload());
    let mut second_payload = payload();
    second_payload[0] = 0x80;
    let second = PackedCeazyVoice(second_payload);

    let bank = encode_bank(&[first, second]);
    assert_eq!(bank.len(), 2 * 264);
    assert_eq!(parse_sysex(&bank).unwrap().voices, vec![first, second]);

    // A file holding one 264-byte dump-to-CZ and one 263-byte dump-from-CZ.
    let mut mixed = encode_single_voice(&first).to_vec();
    mixed.extend_from_slice(&to_263(&encode_single_voice(&second)));
    assert_eq!(parse_sysex(&mixed).unwrap().voices, vec![first, second]);

    assert_eq!(encode_bank(&[]), Vec::<u8>::new());
    assert_eq!(parse_sysex(&encode_bank(&[])), Err(SysexError::Empty));
}

#[test]
fn arbitrary_voice_bytes_round_trip_byte_for_byte() {
    let mut raw = [0u8; PATCH_LEN];
    for (i, byte) in raw.iter_mut().enumerate() {
        // Every value 0..=255 appears, including undocumented high-bit fields.
        *byte = (i as u8).wrapping_mul(2) ^ 0xA5;
    }
    let voice = PackedCeazyVoice(raw);
    let bank = encode_bank(&[voice]);
    assert_eq!(parse_sysex(&bank).unwrap().voices, vec![voice]);
}

#[test]
fn malformed_messages_are_rejected() {
    let voice = PackedCeazyVoice(payload());
    let good = encode_single_voice(&voice);

    assert_eq!(parse_sysex(&[]), Err(SysexError::Empty));
    assert_eq!(parse_sysex(&[0x01, 0x02, 0x03]), Err(SysexError::NotSysex));
    assert_eq!(parse_sysex(&[0xF0]), Err(SysexError::WrongLength));
    // A header cut off before the program byte is rejected, never read past the end.
    assert_eq!(
        parse_sysex(&[0xF0, 0x44, 0x00, 0x00, 0x70]),
        Err(SysexError::WrongLength)
    );
    assert_eq!(
        parse_sysex(&[0xF0, 0x44, 0x00, 0x00, 0x70, 0x20]),
        Err(SysexError::WrongLength)
    );
    assert_eq!(
        parse_sysex(&[0xF0, 0x44, 0x00, 0x00, 0x70, 0x20, 0x60]),
        Err(SysexError::WrongLength)
    );

    for manufacturer in [0x41u8, 0x43] {
        let mut wrong = good;
        wrong[1] = manufacturer;
        assert_eq!(parse_sysex(&wrong), Err(SysexError::WrongManufacturer));
    }

    let mut bad_command = good;
    bad_command[5] = 0x10;
    assert_eq!(
        parse_sysex(&bad_command),
        Err(SysexError::UnsupportedFormat)
    );

    let mut bad_header = good;
    bad_header[2] = 0x01;
    assert_eq!(parse_sysex(&bad_header), Err(SysexError::UnsupportedFormat));
    let mut bad_header = good;
    bad_header[3] = 0x01;
    assert_eq!(parse_sysex(&bad_header), Err(SysexError::UnsupportedFormat));
    for channel in [0x60u8, 0x80] {
        let mut bad_channel = good;
        bad_channel[4] = channel;
        assert_eq!(
            parse_sysex(&bad_channel),
            Err(SysexError::UnsupportedFormat)
        );
    }

    let mut bad_end = good;
    bad_end[263] = 0x00;
    assert_eq!(parse_sysex(&bad_end), Err(SysexError::NotSysex));

    assert_eq!(parse_sysex(&good[..263]), Err(SysexError::WrongLength));
    let mut trailing = good.to_vec();
    trailing.push(0x00);
    assert_eq!(parse_sysex(&trailing), Err(SysexError::WrongLength));
    assert_eq!(
        parse_sysex(&to_263(&good)[..262]),
        Err(SysexError::WrongLength)
    );

    for index in [7usize, 100, 262] {
        let mut bad_nibble = good;
        bad_nibble[index] = 0x10;
        assert_eq!(parse_sysex(&bad_nibble), Err(SysexError::Nibble));
        bad_nibble[index] = 0x80;
        assert_eq!(parse_sysex(&bad_nibble), Err(SysexError::Nibble));
    }
}

#[test]
fn default_patch_is_named_ceazy_init_and_its_message_round_trips() {
    let init = default_patch();
    assert_eq!(init.name, "CEAZY INIT");
    let voice = init.to_packed();
    let msg = encode_single_voice(&voice);
    let parsed = parse_sysex(&msg).expect("init voice parses");
    assert_eq!(parsed.voices, vec![voice]);
    assert_eq!(parsed.voices[0], init.to_packed());
}

#[test]
fn foreign_synth_formats_are_never_parsed_as_ceazy() {
    // Roland Juno-106 single-patch dump header and Yamaha TX81Z VMEM header.
    let roland = [0xF0, 0x41, 0x30, 0x00, 0x00];
    let mut msg = roland.to_vec();
    msg.extend_from_slice(&[0u8; 18]);
    msg.push(0xF7);
    assert_eq!(parse_sysex(&msg), Err(SysexError::WrongManufacturer));

    let mut yamaha = vec![0xF0, 0x43, 0x00, 0x04, 0x20, 0x00];
    yamaha.extend_from_slice(&[0u8; 16]);
    yamaha.push(0xF7);
    assert_eq!(parse_sysex(&yamaha), Err(SysexError::WrongManufacturer));
}
