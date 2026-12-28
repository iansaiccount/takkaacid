//! CEAZY patch codec tests: the 128-byte voice layout, the three envelope
//! encodings, the vibrato/key-follow/detune tables, and the real SynthLib
//! `METAL_BASS_1` fixture pinned against its published parameter sheet.
use acid_core::ceazy::{
    CeazyPatch, LineSelect, Modulation, PATCH_LEN, PackedCeazyVoice, Step, StepEnvelope,
    VibratoWave, Waveform, default_patch, encode_single_voice, parse_sysex,
};

// SynthLib patch `cz-metal-bass-1-cz-1000`, contributor Neutrikk:
// https://synthlib.com/brands/casio/instruments/casio-cz/patches/cz-metal-bass-1-cz-1000
// The 264-byte dump-to-CZ message as downloaded (program slot 0x60, channel 0).
const METAL_BASS_1_SYX: [u8; 264] = [
    0xF0, 0x44, 0x00, 0x00, 0x70, 0x20, 0x60, 0x07, 0x00, 0x01, 0x00, 0x08, 0x00, 0x0C, 0x00, 0x08,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x00, 0x08, 0x01, 0x00, 0x06, 0x00, 0x0A, 0x03, 0x08, 0x00, 0x02, 0x09, 0x02,
    0x00, 0x02, 0x07, 0x0F, 0x07, 0x06, 0x0B, 0x01, 0x07, 0x0D, 0x03, 0x0B, 0x07, 0x0C, 0x0B, 0x00,
    0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C, 0x03, 0x00,
    0x00, 0x02, 0x00, 0x06, 0x07, 0x0F, 0x07, 0x0E, 0x0B, 0x00, 0x02, 0x04, 0x04, 0x05, 0x04, 0x04,
    0x0C, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04,
    0x04, 0x00, 0x00, 0x02, 0x00, 0x0F, 0x07, 0x0A, 0x05, 0x0F, 0x0F, 0x00, 0x00, 0x0F, 0x07, 0x00,
    0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00,
    0x00, 0x00, 0x04, 0x00, 0x00, 0x06, 0x04, 0x00, 0x00, 0x06, 0x00, 0x0A, 0x03, 0x08, 0x00, 0x02,
    0x09, 0x02, 0x00, 0x0A, 0x06, 0x0F, 0x07, 0x00, 0x0B, 0x01, 0x07, 0x0A, 0x0B, 0x00, 0x00, 0x0C,
    0x03, 0x00, 0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C, 0x03, 0x00, 0x00, 0x0C,
    0x03, 0x00, 0x00, 0x02, 0x00, 0x0A, 0x07, 0x0F, 0x07, 0x0A, 0x0B, 0x00, 0x02, 0x02, 0x0C, 0x00,
    0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x04, 0x00,
    0x00, 0x04, 0x04, 0x00, 0x00, 0x02, 0x00, 0x0F, 0x07, 0x0F, 0x04, 0x0F, 0x0F, 0x00, 0x00, 0x0F,
    0x07, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
    0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0xF7,
];

fn metal_bass_1_voice() -> PackedCeazyVoice {
    let parsed = parse_sysex(&METAL_BASS_1_SYX).expect("METAL_BASS_1 parses");
    assert_eq!(parsed.voices.len(), 1);
    let voice = parsed.voices[0];
    assert_eq!(encode_single_voice(&voice), METAL_BASS_1_SYX);
    voice
}

fn step(rate: u8, level: u8, falling: bool) -> Step {
    Step {
        rate,
        level,
        falling,
        sustain: false,
    }
}

#[test]
fn metal_bass_1_decodes_the_published_parameter_sheet() {
    let voice = metal_bass_1_voice();
    let patch = CeazyPatch::from_packed(&voice);
    assert_eq!(patch.name, "");

    assert_eq!(patch.line_select(), LineSelect::OnePlusTwo);
    assert_eq!(patch.octave(), 1);

    assert!(patch.detune_down());
    assert_eq!(patch.detune_octave(), 1);
    assert_eq!(patch.detune_note(), 0);
    assert_eq!(patch.detune_fine(), 2);

    assert_eq!(patch.vibrato_wave(), VibratoWave::Triangle);
    assert_eq!(patch.vibrato_delay(), 0);
    assert_eq!(patch.vibrato_rate(), 0);
    assert_eq!(patch.vibrato_depth(), 0);

    assert_eq!(patch.line1_first_wave(), Waveform::DoubleSine);
    assert_eq!(patch.line1_second_wave(), None);
    assert_eq!(patch.line1_modulation(), Modulation::Off);
    assert_eq!(patch.line2_first_wave(), Waveform::Pulse);
    assert_eq!(patch.line2_second_wave(), Some(Waveform::Square));

    assert_eq!(patch.line1_dca_key_follow(), 6);
    assert_eq!(patch.line1_dcw_key_follow(), 8);
    assert_eq!(patch.line2_dca_key_follow(), 6);
    assert_eq!(patch.line2_dcw_key_follow(), 8);

    let dca1 = patch.line1_dca_envelope();
    assert_eq!(dca1.end_step, 3);
    assert_eq!(dca1.steps[0], step(95, 99, false));
    assert_eq!(dca1.steps[1], step(45, 85, true));
    assert_eq!(dca1.steps[2], step(51, 95, false));

    let dcw1 = patch.line1_dcw_envelope();
    assert_eq!(dcw1.end_step, 3);
    assert_eq!(dcw1.steps[0], step(92, 99, false));
    assert_eq!(dcw1.steps[1], step(45, 25, true));
    assert_eq!(dcw1.steps[2], step(50, 54, false));

    let dco1 = patch.line1_dco_envelope();
    assert_eq!(dco1.end_step, 3);
    assert_eq!(dco1.steps[0], step(99, 86, false));
    assert_eq!(dco1.steps[1], step(99, 0, true));
    assert_eq!(dco1.steps[2], step(99, 0, false));

    let dca2 = patch.line2_dca_envelope();
    assert_eq!(dca2.end_step, 3);
    assert_eq!(dca2.steps[0], step(89, 99, false));
    assert_eq!(dca2.steps[1], step(40, 85, true));
    assert_eq!(dca2.steps[2], step(49, 0, true));

    let dcw2 = patch.line2_dcw_envelope();
    assert_eq!(dcw2.end_step, 3);
    assert_eq!(dcw2.steps[0], step(95, 99, false));
    assert_eq!(dcw2.steps[1], step(42, 25, true));
    assert_eq!(dcw2.steps[2], step(49, 0, true));

    let dco2 = patch.line2_dco_envelope();
    assert_eq!(dco2.end_step, 3);
    assert_eq!(dco2.steps[0], step(99, 75, false));
    assert_eq!(dco2.steps[1], step(99, 0, true));
    assert_eq!(dco2.steps[2], step(99, 0, false));

    assert_eq!(patch.to_packed(), voice);
    assert_eq!(PATCH_LEN, 128);
}

#[test]
fn rewriting_the_fixture_envelopes_keeps_the_raw_bytes() {
    let voice = metal_bass_1_voice();
    let patch = CeazyPatch::from_packed(&voice);
    let mut rewritten = patch.clone();
    rewritten.set_line1_dca_envelope(&patch.line1_dca_envelope());
    rewritten.set_line1_dcw_envelope(&patch.line1_dcw_envelope());
    rewritten.set_line1_dco_envelope(&patch.line1_dco_envelope());
    rewritten.set_line2_dca_envelope(&patch.line2_dca_envelope());
    rewritten.set_line2_dcw_envelope(&patch.line2_dcw_envelope());
    rewritten.set_line2_dco_envelope(&patch.line2_dco_envelope());
    assert_eq!(rewritten.to_packed(), voice);
}

#[test]
fn line_select_and_octave_preserve_the_undocumented_pflag_bits() {
    // Real SynthLib dumps carry non-zero high bits in pflag (e.g. 0xAB).
    let mut b = [0u8; PATCH_LEN];
    b[0] = 0xA3;
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice(b));
    assert_eq!(patch.line_select(), LineSelect::OnePlusTwo);
    assert_eq!(patch.octave(), 0);
    patch.set_line_select(LineSelect::Two);
    assert_eq!(patch.to_packed().0[0], 0xA1);
    patch.set_octave(-1);
    assert_eq!(patch.to_packed().0[0], 0xA9);

    for line in LineSelect::ALL {
        patch.set_line_select(line);
        assert_eq!(patch.line_select(), line);
        assert_eq!(patch.to_packed().0[0] & 0xF0, 0xA0);
    }
    for (raw, octave) in [(0u8, 0i8), (1, 1), (2, -1)] {
        let mut b = [0u8; PATCH_LEN];
        b[0] = raw << 2;
        let patch = CeazyPatch::from_packed(&PackedCeazyVoice(b));
        assert_eq!(patch.octave(), octave);
    }
}

#[test]
fn waveform_catalogue_round_trips_on_both_lines() {
    assert_eq!(Waveform::ALL.len(), 8);
    for (i, wave) in Waveform::ALL.iter().copied().enumerate() {
        assert_eq!(wave.index(), i);
        assert_eq!(Waveform::from_index(i), wave);
        assert!(!wave.name().is_empty());
        assert!(wave.name().is_ascii());
    }
    for wave in Waveform::ALL {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_line1_first_wave(wave);
        assert_eq!(patch.line1_first_wave(), wave);
        patch.set_line1_second_wave(Some(wave));
        assert_eq!(patch.line1_second_wave(), Some(wave));
        patch.set_line2_first_wave(wave);
        assert_eq!(patch.line2_first_wave(), wave);
        patch.set_line2_second_wave(Some(wave));
        assert_eq!(patch.line2_second_wave(), Some(wave));

        patch.set_line1_second_wave(None);
        assert_eq!(patch.line1_second_wave(), None);
        patch.set_line2_second_wave(None);
        assert_eq!(patch.line2_second_wave(), None);
    }
}

#[test]
fn waveform_resonance_uses_the_window_bits_and_preserves_other_bits() {
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
    patch.set_line1_first_wave(Waveform::Resonance2);
    let bytes = patch.to_packed().0;
    assert_eq!(bytes[14] >> 5, 0b110);
    // window 2 = byte 2 bits 7:6 == 0b10, byte 1 bit 0 clear.
    assert_eq!(bytes[15] >> 6, 2);
    assert_eq!(bytes[14] & 1, 0);
    assert_eq!(patch.line1_first_wave(), Waveform::Resonance2);

    // A line 2 second waveform can be resonant while line 1's stays intact.
    patch.set_line2_second_wave(Some(Waveform::Resonance3));
    let bytes = patch.to_packed().0;
    assert_eq!((bytes[71] >> 2) & 7, 0b110);
    assert_eq!((bytes[71] >> 1) & 1, 1);
    assert_eq!(bytes[72] >> 6, 3);
    assert_eq!(patch.line2_second_wave(), Some(Waveform::Resonance3));

    // Changing the first wave to a non-resonant one leaves the shared window
    // bits alone, even though they belong to a resonant second waveform.
    patch.set_line2_first_wave(Waveform::Saw);
    assert_eq!(patch.line2_second_wave(), Some(Waveform::Resonance3));
}

#[test]
fn modulation_reads_and_writes_the_documented_bits() {
    for modulation in Modulation::ALL {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_line1_modulation(modulation);
        assert_eq!(patch.line1_modulation(), modulation);
    }
    // Keep the window, unused and output bits to prove the modulation setter
    // owns only bits 5:3 of the line 1 waveform's second byte.
    let mut b = [0u8; PATCH_LEN];
    b[15] = 0b1100_0101;
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice(b));
    patch.set_line1_modulation(Modulation::Ring);
    assert_eq!(patch.to_packed().0[15], 0b1110_0101);
    assert_eq!(patch.line1_modulation(), Modulation::Ring);
    patch.set_line1_modulation(Modulation::Noise);
    assert_eq!(patch.to_packed().0[15], 0b1101_1101);
    assert_eq!(patch.line1_modulation(), Modulation::Noise);
    patch.set_line1_modulation(Modulation::Off);
    assert_eq!(patch.to_packed().0[15], 0b1100_0101);
    assert_eq!(patch.line1_modulation(), Modulation::Off);
}

#[test]
fn detune_fine_and_coarse_use_the_real_machine_encoding() {
    // The fine field is stored as its documented 6-bit nibble value left
    // shifted by two; SynthLib's METAL_BASS_1 sheet reads 0x08 as fine 2.
    for (fine, byte) in [(0u8, 0x00u8), (2, 0x08), (18, 0x4C), (34, 0x90), (60, 0xFC)] {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_detune_fine(fine);
        assert_eq!(patch.to_packed().0[2], byte);
        assert_eq!(patch.detune_fine(), fine);
    }
    for fine in 0..=60u8 {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_detune_fine(fine);
        assert_eq!(patch.detune_fine(), fine);
    }
    // Coarse field: octave * 12 + note, including octaves above the manual's 0..3
    // that real SynthLib dumps carry.
    for (octave, note, byte) in [(1u8, 0u8, 0x0Cu8), (7, 11, 0x5Fu8), (3, 7, 0x2Bu8)] {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_detune_octave(octave);
        patch.set_detune_note(note);
        assert_eq!(patch.to_packed().0[3], byte);
        assert_eq!(patch.detune_octave(), octave);
        assert_eq!(patch.detune_note(), note);
    }
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
    patch.set_detune_down(true);
    assert_eq!(patch.to_packed().0[1], 0x01);
    assert!(patch.detune_down());
    patch.set_detune_down(false);
    assert_eq!(patch.to_packed().0[1], 0x00);
    assert!(!patch.detune_down());
}

#[test]
fn vibrato_tables_encode_the_documented_triples_and_round_trip() {
    for (wave, byte) in [
        (VibratoWave::Triangle, 0x08u8),
        (VibratoWave::SawUp, 0x04),
        (VibratoWave::SawDown, 0x20),
        (VibratoWave::Square, 0x02),
    ] {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_vibrato_wave(wave);
        assert_eq!(patch.to_packed().0[4], byte);
        assert_eq!(patch.vibrato_wave(), wave);
    }

    let delay_cases = [
        (0u8, [0x00u8, 0x00, 0x00]),
        (25, [0x19, 0x19, 0x00]),
        (50, [0x32, 0x4B, 0x00]),
        (99, [0x63, 0x7F, 0x02]),
    ];
    let rate_cases = [
        (0u8, [0x00u8, 0x20, 0x00]),
        (25, [0x19, 0x40, 0x03]),
        (50, [0x32, 0xE0, 0x09]),
        (99, [0x63, 0xE0, 0x53]),
    ];
    let depth_cases = [
        (0u8, [0x00u8, 0x01, 0x00]),
        (25, [0x19, 0x1A, 0x00]),
        (50, [0x32, 0x4F, 0x00]),
        (99, [0x63, 0x00, 0x03]),
    ];
    for (value, expected) in delay_cases {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_vibrato_delay(value);
        assert_eq!(&patch.to_packed().0[5..8], &expected);
        assert_eq!(patch.vibrato_delay(), value);
    }
    for (value, expected) in rate_cases {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_vibrato_rate(value);
        assert_eq!(&patch.to_packed().0[8..11], &expected);
        assert_eq!(patch.vibrato_rate(), value);
    }
    for (value, expected) in depth_cases {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_vibrato_depth(value);
        assert_eq!(&patch.to_packed().0[11..14], &expected);
        assert_eq!(patch.vibrato_depth(), value);
    }

    for value in 0..=99u8 {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_vibrato_delay(value);
        patch.set_vibrato_rate(value);
        patch.set_vibrato_depth(value);
        assert_eq!(patch.vibrato_delay(), value);
        assert_eq!(patch.vibrato_rate(), value);
        assert_eq!(patch.vibrato_depth(), value);
    }
}

#[test]
fn key_follow_writes_both_bytes_from_the_documented_table() {
    let dca_table = [0x00u8, 0x08, 0x11, 0x1A, 0x24, 0x2F, 0x3A, 0x45, 0x52, 0x5F];
    let dcw_table = [0x00u8, 0x1F, 0x2C, 0x39, 0x46, 0x53, 0x60, 0x6E, 0x92, 0xFF];
    for value in 0..=9u8 {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        patch.set_line1_dca_key_follow(value);
        patch.set_line1_dcw_key_follow(value);
        patch.set_line2_dca_key_follow(value);
        patch.set_line2_dcw_key_follow(value);
        let b = patch.to_packed().0;
        assert_eq!((b[16], b[17]), (value, dca_table[value as usize]));
        assert_eq!((b[18], b[19]), (value, dcw_table[value as usize]));
        assert_eq!((b[73], b[74]), (value, dca_table[value as usize]));
        assert_eq!((b[75], b[76]), (value, dcw_table[value as usize]));
        assert_eq!(patch.line1_dca_key_follow(), value);
        assert_eq!(patch.line1_dcw_key_follow(), value);
        assert_eq!(patch.line2_dca_key_follow(), value);
        assert_eq!(patch.line2_dcw_key_follow(), value);
    }
}

#[test]
fn envelope_encodings_pin_the_machine_values() {
    fn round_trip(kind: usize, step: Step) -> Step {
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        let mut env = StepEnvelope {
            steps: [Step::default(); 8],
            end_step: 1,
        };
        env.steps[0] = step;
        match kind {
            0 => {
                patch.set_line1_dca_envelope(&env);
                patch.line1_dca_envelope().steps[0]
            }
            1 => {
                patch.set_line1_dcw_envelope(&env);
                patch.line1_dcw_envelope().steps[0]
            }
            _ => {
                patch.set_line1_dco_envelope(&env);
                patch.line1_dco_envelope().steps[0]
            }
        }
    }
    fn check(kind: usize, rate: u8, level: u8, raw_rate: u8, raw_level: u8) {
        let back = round_trip(
            kind,
            Step {
                rate,
                level,
                falling: false,
                sustain: false,
            },
        );
        assert_eq!((back.rate, back.level), (rate, level));
        let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
        let mut env = StepEnvelope {
            steps: [Step::default(); 8],
            end_step: 1,
        };
        env.steps[0] = Step {
            rate,
            level,
            falling: false,
            sustain: false,
        };
        match kind {
            0 => patch.set_line1_dca_envelope(&env),
            1 => patch.set_line1_dcw_envelope(&env),
            _ => patch.set_line1_dco_envelope(&env),
        }
        let steps_offset = match kind {
            0 => 21,
            1 => 38,
            _ => 55,
        };
        assert_eq!(patch.to_packed().0[steps_offset], raw_rate);
        assert_eq!(patch.to_packed().0[steps_offset + 1], raw_level);
    }

    // DCA: rate byte 0..119 = 99, level byte 0 or human + 28.
    check(0, 0, 0, 0x00, 0x00);
    check(0, 45, 85, 0x36, 0x71);
    check(0, 95, 95, 0x72, 0x7B);
    check(0, 99, 99, 0x77, 0x7F);
    // DCW: rate byte + 8, level as 0..127.
    check(1, 0, 0, 0x08, 0x00);
    check(1, 92, 99, 0x76, 0x7F);
    check(1, 45, 25, 0x3E, 0x20);
    check(1, 99, 54, 0x7F, 0x45);
    // DCO: rate as 0..127, level has the 0x40..0x43 gap.
    check(2, 0, 0, 0x00, 0x00);
    check(2, 99, 63, 0x7F, 0x3F);
    check(2, 99, 64, 0x7F, 0x44);
    check(2, 99, 86, 0x7F, 0x5A);
    check(2, 99, 75, 0x7F, 0x4F);

    // The direction bit is rate bit 7 and the sustain bit is level bit 7.
    let mut patch = CeazyPatch::from_packed(&PackedCeazyVoice([0; PATCH_LEN]));
    let mut env = StepEnvelope {
        steps: [Step::default(); 8],
        end_step: 1,
    };
    env.steps[0] = Step {
        rate: 45,
        level: 25,
        falling: true,
        sustain: true,
    };
    patch.set_line1_dcw_envelope(&env);
    assert_eq!(patch.to_packed().0[38], 0x80 | 0x3E);
    assert_eq!(patch.to_packed().0[39], 0x80 | 0x20);
    let decoded = patch.line1_dcw_envelope();
    assert!(decoded.steps[0].falling);
    assert!(decoded.steps[0].sustain);
    assert_eq!(decoded.sustain_step(), 1);

    // End step is stored 0-based (step 1..8 -> bytes 0..7).
    for end in 1..=8u8 {
        let mut env = StepEnvelope {
            steps: [Step::default(); 8],
            end_step: end,
        };
        env.steps[0] = Step {
            rate: 99,
            level: 0,
            falling: false,
            sustain: false,
        };
        patch.set_line1_dca_envelope(&env);
        assert_eq!(patch.to_packed().0[20], end - 1);
        assert_eq!(patch.line1_dca_envelope().end_step, end);
        let back = patch.line1_dca_envelope();
        assert_eq!(back.sustain_step(), end);
    }
}

#[test]
fn the_init_patch_names_itself_and_packs_as_a_valid_voice() {
    let init = default_patch();
    assert_eq!(init.name, "CEAZY INIT");
    assert_eq!(init.line_select(), LineSelect::One);
    assert_eq!(init.octave(), 0);
    assert_eq!(init.line1_first_wave(), Waveform::Saw);
    assert_eq!(init.line1_modulation(), Modulation::Off);

    let packed = init.to_packed();
    let mut decoded = CeazyPatch::from_packed(&packed);
    assert_eq!(decoded.name, "");
    decoded.name = init.name.clone();
    assert_eq!(decoded, init);

    let amp_env = init.amp_env();
    assert_eq!(
        amp_env,
        acid_core::adsr::AmpEnvSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 1.0 - 70.0 / 99.0,
        }
    );
}

#[cfg(feature = "serde")]
#[test]
fn a_ceazy_patch_round_trips_through_json() {
    let patch = CeazyPatch::from_packed(&metal_bass_1_voice());
    let json = serde_json::to_string(&patch).expect("serialises");
    let back: CeazyPatch = serde_json::from_str(&json).expect("deserialises");
    assert_eq!(back, patch);
}
