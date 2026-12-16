use acid_core::fm::sysex::{encode_bank, encode_single_voice, parse_sysex};
use acid_core::fm::{PackedVoice, SysexError};

fn voice(seed: u8) -> PackedVoice {
    let mut b = [0u8; 128];
    for op in 0..6 {
        let base = op * 17;
        for i in 0..17 {
            b[base + i] = ((seed as usize + op * 13 + i * 7) & 0x7f) as u8;
        }
        b[base + 11] &= 0x0f; // two 2-bit curves
        b[base + 12] = (b[base + 12] & 0x07) | ((b[base + 12] & 0x78) & 0x78); // rs + detune
        b[base + 13] &= 0x1f; // 2-bit ams + 3-bit kvs
        b[base + 15] &= 0x3f; // mode + 5-bit coarse
    }
    for byte in &mut b[102..110] {
        *byte &= 0x7f;
    }
    b[110] &= 0x1f; // algorithm
    b[111] &= 0x0f; // feedback + osc key sync
    for byte in &mut b[112..116] {
        *byte &= 0x7f;
    }
    b[116] &= 0x7f; // sync + waveform + pitch mod sensitivity
    b[117] &= 0x7f;
    b[118..128].copy_from_slice(&[
        b'A' + seed % 26,
        b'V',
        b'O',
        b'I',
        b'C',
        b'E',
        b' ',
        b' ',
        b' ',
        b' ',
    ]);
    PackedVoice(b)
}

#[test]
fn single_voice_and_bank_sysex_parse_and_reject_bad_input() {
    let one = voice(3);
    let single = encode_single_voice(&one);
    assert_eq!(single.len(), 163);
    assert_eq!(&single[..6], &[0xF0, 0x43, 0x00, 0x00, 0x01, 0x1B]);
    assert_eq!(single[162], 0xF7);

    let parsed = parse_sysex(&single).expect("single voice parses");
    assert_eq!(parsed.voices, vec![one]);

    let mut voices = [PackedVoice([0; 128]); 32];
    for (i, slot) in voices.iter_mut().enumerate() {
        *slot = voice(i as u8);
    }
    let bank = encode_bank(&voices);
    assert_eq!(bank.len(), 4104);
    assert_eq!(&bank[..6], &[0xF0, 0x43, 0x00, 0x09, 0x20, 0x00]);
    assert_eq!(bank[4103], 0xF7);
    let parsed_bank = parse_sysex(&bank).expect("bank parses");
    assert_eq!(parsed_bank.voices, voices.to_vec());

    assert_eq!(parse_sysex(&[]), Err(SysexError::Empty));
    assert_eq!(parse_sysex(&[0x01, 0x02, 0x03]), Err(SysexError::NotSysex));

    let mut wrong_manufacturer = single.clone();
    wrong_manufacturer[1] = 0x41;
    assert_eq!(
        parse_sysex(&wrong_manufacturer),
        Err(SysexError::WrongManufacturer)
    );

    let mut unsupported = single.clone();
    unsupported[3..6].copy_from_slice(&[0x08, 0x11, 0x22]);
    assert_eq!(
        parse_sysex(&unsupported),
        Err(SysexError::UnsupportedFormat)
    );

    assert_eq!(parse_sysex(&single[..162]), Err(SysexError::WrongLength));

    let mut bad_checksum = single.clone();
    bad_checksum[100] ^= 0x01;
    assert_eq!(parse_sysex(&bad_checksum), Err(SysexError::Checksum));

    let mut bad_end = single.clone();
    bad_end[162] = 0x00;
    assert_eq!(parse_sysex(&bad_end), Err(SysexError::NotSysex));
}

#[test]
fn the_fm_module_names_its_apache_attribution() {
    let notice = include_str!("../NOTICE");
    for text in [acid_core::fm::ATTRIBUTION, notice] {
        assert!(text.contains("MSFA"));
        assert!(text.contains("1c93fc6b3cf8a121b0cd1f96c117583972779087"));
        assert!(text.contains("Apache-2.0"));
    }
}
