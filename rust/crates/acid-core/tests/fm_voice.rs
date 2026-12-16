//! DX7 packed voice codec tests.
use acid_core::fm::{FmPatch, PackedVoice};

fn packed_fixture() -> PackedVoice {
    let mut b = [0u8; 128];
    // Operator 0, bytes 0..17, laid out per the DX7 128-byte VMEM format.
    b[0] = 1; // R1
    b[1] = 2; // R2
    b[2] = 3; // R3
    b[3] = 4; // R4
    b[4] = 5; // L1
    b[5] = 6; // L2
    b[6] = 7; // L3
    b[7] = 8; // L4
    b[8] = 9; // break point
    b[9] = 10; // left depth
    b[10] = 11; // right depth
    b[11] = 1 | (2 << 2); // left curve 1, right curve 2
    b[12] = 3 | (9 << 3); // rate scaling 3, detune 9
    b[13] = 2 | (5 << 2); // amp mod sensitivity 2, key velocity sensitivity 5
    b[14] = 42; // output level
    b[15] = 1 | (17 << 1); // fixed mode, coarse 17
    b[16] = 33; // fine
    // Global bytes 102..128.
    b[102..106].copy_from_slice(&[21, 22, 23, 24]); // pitch rates
    b[106..110].copy_from_slice(&[25, 26, 27, 28]); // pitch levels
    b[110] = 19; // algorithm
    b[111] = 5 | (1 << 3); // feedback 5, osc key sync on
    b[112..116].copy_from_slice(&[31, 32, 33, 34]); // LFO speed, delay, pmd, amd
    b[116] = 1 | (3 << 1) | (6 << 4); // lfo sync, waveform 3, pitch mod sens 6
    b[117] = 12; // transpose
    b[118..128].copy_from_slice(b"TESTVOICE!");
    PackedVoice(b)
}

#[test]
fn a_packed_voice_round_trips_through_the_dx7_layout() {
    let packed = packed_fixture();
    let patch = FmPatch::from_packed(&packed);

    assert_eq!(patch.name, "TESTVOICE!");
    assert_eq!(patch.algorithm, 19);
    assert_eq!(patch.feedback, 5);
    assert!(patch.osc_key_sync);
    assert_eq!(patch.pitch_rates, [21, 22, 23, 24]);
    assert_eq!(patch.pitch_levels, [25, 26, 27, 28]);
    assert_eq!(patch.lfo_speed, 31);
    assert_eq!(patch.lfo_delay, 32);
    assert_eq!(patch.lfo_pmd, 33);
    assert_eq!(patch.lfo_amd, 34);
    assert!(patch.lfo_sync);
    assert_eq!(patch.lfo_waveform, 3);
    assert_eq!(patch.pitch_mod_sensitivity, 6);
    assert_eq!(patch.transpose, 12);

    let op = patch.operators[0];
    assert_eq!(op.rates, [1, 2, 3, 4]);
    assert_eq!(op.levels, [5, 6, 7, 8]);
    assert_eq!(op.break_point, 9);
    assert_eq!(op.left_depth, 10);
    assert_eq!(op.right_depth, 11);
    assert_eq!(op.left_curve, 1);
    assert_eq!(op.right_curve, 2);
    assert_eq!(op.rate_scaling, 3);
    assert_eq!(op.detune, 9);
    assert_eq!(op.amp_mod_sensitivity, 2);
    assert_eq!(op.key_velocity_sensitivity, 5);
    assert_eq!(op.output_level, 42);
    assert_eq!(op.osc_mode, 1);
    assert_eq!(op.freq_coarse, 17);
    assert_eq!(op.freq_fine, 33);

    assert_eq!(patch.to_packed(), packed);
}

#[test]
fn names_are_trimmed_to_printable_ascii_and_differently_padded_on_pack() {
    let mut b = [0u8; 128];
    b[118..128].copy_from_slice(b"ABC       ");
    let patch = FmPatch::from_packed(&PackedVoice(b));
    assert_eq!(patch.name, "ABC");
    assert_eq!(&patch.to_packed().0[118..128], b"ABC       ");

    let mut messy = [0u8; 128];
    messy[118..128].copy_from_slice(&[0x01, b'X', 0x7f, b'Y', 0, b'Z', b' ', b' ', b' ', b' ']);
    let patch = FmPatch::from_packed(&PackedVoice(messy));
    assert_eq!(patch.name, "X Y Z");
    assert!(patch.name.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
}
