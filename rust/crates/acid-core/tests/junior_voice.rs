//! Juno-106 patch codec tests, with the payload offsets pinned from the specs.
use acid_core::junior::{Chorus, JuniorPatch, PackedJuniorVoice, Wave, default_patch};

// The 18 payload offsets inside the Juno-106 single-patch SysEx body (absolute
// message bytes 5..=22), pinned before the decoder was written from:
//   - hinzen.de/midi/juno-106/howto-02.html (control list 00..=11 hex)
//   - sid6581.net/synths/juno/j106sysex.txt (Cassidy/Savoie 16+2 byte listing)
//   - github.com/shorepine/amy amy/juno.py (`FIELDS` + `BITS1` + `BITS2`)
const LFO_RATE: usize = 0;
const LFO_DELAY: usize = 1;
const DCO_LFO: usize = 2;
const DCO_PWM: usize = 3;
const DCO_NOISE: usize = 4;
const VCF_FREQ: usize = 5;
const VCF_RES: usize = 6;
const VCF_ENV: usize = 7;
const VCF_LFO: usize = 8;
const VCF_KEY: usize = 9;
const VCA_LEVEL: usize = 10;
const ENV_A: usize = 11;
const ENV_D: usize = 12;
const ENV_S: usize = 13;
const ENV_R: usize = 14;
const DCO_SUB: usize = 15;
const SWITCH_1: usize = 16;
const SWITCH_2: usize = 17;

const SWITCH1_RANGE_8FT: u8 = 1 << 1;
const SWITCH1_PULSE: u8 = 1 << 3;
const SWITCH1_SAW: u8 = 1 << 4;
const SWITCH1_CHORUS_MASK: u8 = 0b0110_0000;
const SWITCH2_DEFAULT: u8 = 0b0001_1000;

fn packed_fixture() -> PackedJuniorVoice {
    let mut b = [0u8; 18];
    b[LFO_RATE] = 11;
    b[LFO_DELAY] = 22;
    b[DCO_LFO] = 33;
    b[DCO_PWM] = 44;
    b[DCO_NOISE] = 55;
    b[VCF_FREQ] = 66;
    b[VCF_RES] = 77;
    b[VCF_ENV] = 88;
    b[VCF_LFO] = 99;
    b[VCF_KEY] = 110;
    b[VCA_LEVEL] = 105;
    b[ENV_A] = 4;
    b[ENV_D] = 15;
    b[ENV_S] = 26;
    b[ENV_R] = 37;
    b[DCO_SUB] = 48;
    b[SWITCH_1] = SWITCH1_RANGE_8FT | SWITCH1_SAW | (0b10 << 5); // 8', saw, chorus I
    b[SWITCH_2] = SWITCH2_DEFAULT;
    PackedJuniorVoice(b)
}

fn packed_fixture_patch() -> JuniorPatch {
    JuniorPatch::from_packed(&packed_fixture())
}

#[test]
fn a_packed_junior_voice_round_trips_through_the_18_byte_layout() {
    let packed = packed_fixture();
    let patch = JuniorPatch::from_packed(&packed);

    assert_eq!(patch.lfo_rate, 11);
    assert_eq!(patch.lfo_delay, 22);
    assert_eq!(patch.dco_lfo, 33);
    assert_eq!(patch.pwm, 44);
    assert_eq!(patch.noise, 55);
    assert_eq!(patch.vcf_freq, 66);
    assert_eq!(patch.vcf_res, 77);
    assert_eq!(patch.vcf_env, 88);
    assert_eq!(patch.vcf_lfo, 99);
    assert_eq!(patch.vcf_key, 110);
    assert_eq!(patch.level, 105);
    assert_eq!(patch.attack, 4);
    assert_eq!(patch.decay, 15);
    assert_eq!(patch.sustain, 26);
    assert_eq!(patch.release, 37);
    assert_eq!(patch.sub, 48);
    assert_eq!(patch.wave, Wave::Saw);
    assert_eq!(patch.chorus, Chorus::One);
    assert_eq!(patch.name, "");

    assert_eq!(patch.to_packed(), packed);
}

#[test]
fn chorus_and_wave_decode_the_documented_switch_bits() {
    // Switch byte 1 bits 5+6: 00 = II, 01 = off, 10 = I, 11 = off.
    for (bits, expected) in [
        (0b00, Chorus::Two),
        (0b01, Chorus::Off),
        (0b10, Chorus::One),
        (0b11, Chorus::Off),
    ] {
        let mut b = packed_fixture().0;
        b[SWITCH_1] = (b[SWITCH_1] & !SWITCH1_CHORUS_MASK) | (bits << 5);
        assert_eq!(
            JuniorPatch::from_packed(&PackedJuniorVoice(b)).chorus,
            expected
        );
    }

    let mut b = packed_fixture().0;
    b[SWITCH_1] = SWITCH1_RANGE_8FT | SWITCH1_PULSE; // pulse on, saw off
    let patch = JuniorPatch::from_packed(&PackedJuniorVoice(b));
    assert_eq!(patch.wave, Wave::Pulse);
    assert_eq!(patch.to_packed().0[SWITCH_1], b[SWITCH_1]);
}

#[test]
fn every_wave_and_chorus_mode_round_trips() {
    for wave in [Wave::Saw, Wave::Pulse] {
        for chorus in [Chorus::Off, Chorus::One, Chorus::Two] {
            let mut patch = packed_fixture_patch();
            patch.wave = wave;
            patch.chorus = chorus;
            let packed = patch.to_packed();
            assert_eq!(JuniorPatch::from_packed(&packed), patch);
        }
    }
}

#[test]
fn the_init_patch_names_itself_and_packs_as_a_valid_junior_voice() {
    let init = default_patch();
    assert_eq!(init.name, "JUNIOR INIT");
    assert_eq!(init.wave, Wave::Saw);

    let packed = init.to_packed();
    assert!(packed.0.iter().all(|&byte| byte < 0x80));
    let mut decoded = JuniorPatch::from_packed(&packed);
    assert_eq!(decoded.name, "");
    decoded.name = init.name.clone();
    assert_eq!(decoded, init);
}

#[cfg(feature = "serde")]
#[test]
fn a_junior_patch_round_trips_through_json() {
    let patch = packed_fixture_patch();
    let json = serde_json::to_string(&patch).expect("serialises");
    let back: JuniorPatch = serde_json::from_str(&json).expect("deserialises");
    assert_eq!(back, patch);
}
