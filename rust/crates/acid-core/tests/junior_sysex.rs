//! Juno-106 SysEx message parsing/encoding tests, header and offsets pinned
//! from hinzen.de howto-02, j106sysex.txt, and amy/juno.py.
use acid_core::junior::{
    Chorus, ImportedJunoVoices, JuniorPatch, PackedJuniorVoice, SysexError, Wave,
    encode_single_voice, parse_sysex,
};

// Pinned header: F0 (SysEx), 41 (Roland), 30 (bank/patch change), 0n (channel-1),
// pp (patch number), 18 parameter bytes (0..=127), F7. 24 bytes total, no checksum.
const HEADER: [u8; 5] = [0xF0, 0x41, 0x30, 0x00, 0x00];

fn payload() -> [u8; 18] {
    let mut b = [0u8; 18];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = (i as u8 + 1) * 5;
    }
    b[16] = (1 << 1) | (1 << 4) | (0b10 << 5); // 8', saw, chorus I
    b[17] = 0b0001_1000;
    b
}

#[test]
fn a_single_patch_dump_parses_and_encodes_as_24_bytes() {
    let voice = PackedJuniorVoice(payload());
    let msg = encode_single_voice(&voice);
    assert_eq!(msg.len(), 24);
    assert_eq!(&msg[..5], &HEADER);
    assert_eq!(&msg[5..23], &payload());
    assert_eq!(msg[23], 0xF7);

    let parsed = parse_sysex(&msg).expect("junior patch parses");
    assert_eq!(
        parsed,
        ImportedJunoVoices {
            name: String::new(),
            voices: vec![voice],
        }
    );

    // The channel nibble and patch number are accepted but not used by a receiving synth.
    let mut other_channel = msg.clone();
    other_channel[3] = 0x0f;
    other_channel[4] = 0x7f;
    assert_eq!(parse_sysex(&other_channel).unwrap().voices, vec![voice]);
}

// Factory patch A11 "Brass Set 1" from amy/juno.py `_PATCHES[0]`: the 18
// published payload bytes, used to check the pinned offsets against real data.
const A11_BRASS_SET_1: [u8; 18] = [
    20, 49, 0, 102, 0, 35, 13, 58, 0, 86, 108, 3, 49, 45, 32, 0, 81, 17,
];

#[test]
fn a_published_factory_patch_decodes_at_the_pinned_offsets() {
    let patch = JuniorPatch::from_packed(&PackedJuniorVoice(A11_BRASS_SET_1));
    assert_eq!(patch.lfo_rate, 20);
    assert_eq!(patch.lfo_delay, 49);
    assert_eq!(patch.dco_lfo, 0);
    assert_eq!(patch.pwm, 102);
    assert_eq!(patch.noise, 0);
    assert_eq!(patch.vcf_freq, 35);
    assert_eq!(patch.vcf_res, 13);
    assert_eq!(patch.vcf_env, 58);
    assert_eq!(patch.vcf_lfo, 0);
    assert_eq!(patch.vcf_key, 86);
    assert_eq!(patch.level, 108);
    assert_eq!(patch.attack, 3);
    assert_eq!(patch.decay, 49);
    assert_eq!(patch.sustain, 45);
    assert_eq!(patch.release, 32);
    assert_eq!(patch.sub, 0);
    assert_eq!(patch.wave, Wave::Saw);
    assert_eq!(patch.chorus, Chorus::One);
}

#[test]
fn a_file_of_concatenated_single_patch_dumps_parses_each_voice() {
    let first = payload();
    let mut second = payload();
    second[0] = 99;
    let mut file = encode_single_voice(&PackedJuniorVoice(first));
    file.extend_from_slice(&encode_single_voice(&PackedJuniorVoice(second)));

    let parsed = parse_sysex(&file).expect("two patch dumps parse");
    assert_eq!(
        parsed.voices,
        vec![PackedJuniorVoice(first), PackedJuniorVoice(second)]
    );

    // The FM reader never claims a Junior message (and a Roland ID is not Yamaha's).
    assert_eq!(
        acid_core::fm::sysex::parse_sysex(&file[..24]),
        Err(acid_core::fm::SysexError::WrongManufacturer)
    );
}

#[test]
fn malformed_messages_are_rejected() {
    let good = encode_single_voice(&PackedJuniorVoice(payload()));

    assert_eq!(parse_sysex(&[]), Err(SysexError::Empty));
    assert_eq!(parse_sysex(&[0x01, 0x02, 0x03]), Err(SysexError::NotSysex));

    let mut wrong_manufacturer = good.clone();
    wrong_manufacturer[1] = 0x43; // Yamaha, not Roland
    assert_eq!(
        parse_sysex(&wrong_manufacturer),
        Err(SysexError::WrongManufacturer)
    );

    let mut control_change = good.clone();
    control_change[2] = 0x32; // single-controller control change, not a patch dump
    assert_eq!(
        parse_sysex(&control_change),
        Err(SysexError::UnsupportedFormat)
    );

    let mut bad_channel = good.clone();
    bad_channel[3] = 0x10;
    assert_eq!(
        parse_sysex(&bad_channel),
        Err(SysexError::UnsupportedFormat)
    );

    let mut high_bit = good.clone();
    high_bit[5] = 0x80;
    assert_eq!(parse_sysex(&high_bit), Err(SysexError::DataByte));

    let mut bad_end = good.clone();
    bad_end[23] = 0x00;
    assert_eq!(parse_sysex(&bad_end), Err(SysexError::NotSysex));

    assert_eq!(parse_sysex(&good[..23]), Err(SysexError::WrongLength));
    let mut trailing = good.clone();
    trailing.push(0x00);
    assert_eq!(parse_sysex(&trailing), Err(SysexError::WrongLength));
}
