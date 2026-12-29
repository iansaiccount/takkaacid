//! CORGY program model tests: the packed 143-byte M1-layout program, its typed
//! accessors/setters (offsets, ranges, signed levels, both oscillators), the
//! `Multisound` catalogue and its M1 slot mapping, and the `amp_env()` seed.
//!
//! All raw programs here are synthetic test data; no Korg factory/firmware
//! bytes or names are used.
use acid_core::adsr::AmpEnvSettings;
use acid_core::corgy::{
    CorgyPatch, MgWave, Multisound, Octave, OscMode, Oscillator, PROGRAM_LEN, PackedCorgyProgram,
    default_patch,
};

fn patch_from(bytes: [u8; PROGRAM_LEN]) -> CorgyPatch {
    CorgyPatch::from_packed(&PackedCorgyProgram(bytes))
}

#[test]
fn default_patch_is_named_corgy_init_and_round_trips_its_bytes() {
    let init = default_patch();
    assert_eq!(init.name, "CORGY INIT");
    assert_eq!(init.display_name(), "CORGY INIT");
    assert_eq!(init.program_name(), "CORGY INIT");
    let packed = init.to_packed();
    assert_eq!(&packed.0[0..10], b"CORGY INIT");
    assert_eq!(init.osc_mode(), OscMode::Single);
    assert_eq!(init.osc1_octave(), Octave::Normal8);
    assert_eq!(init.osc2_octave(), Octave::Normal8);

    let reparsed = CorgyPatch::from_packed(&packed);
    assert_eq!(reparsed.name, "CORGY INIT");
    assert_eq!(reparsed.to_packed(), packed);

    assert_eq!(PackedCorgyProgram::default().0, [0u8; PROGRAM_LEN]);
    assert_eq!(PROGRAM_LEN, 143);
}

#[test]
fn catalogues_have_all_index_from_index_and_ascii_names() {
    for (i, mode) in OscMode::ALL.iter().copied().enumerate() {
        assert_eq!(mode.index(), i);
        assert_eq!(OscMode::from_index(i), mode);
        assert!(!mode.name().is_empty() && mode.name().is_ascii());
    }
    assert_eq!(OscMode::from_index(99), *OscMode::ALL.last().unwrap());
    assert_eq!(OscMode::Single.name(), "SINGLE");
    assert_eq!(OscMode::Double.name(), "DOUBLE");

    for (i, octave) in Octave::ALL.iter().copied().enumerate() {
        assert_eq!(octave.index(), i);
        assert_eq!(Octave::from_index(i), octave);
        assert!(!octave.name().is_empty() && octave.name().is_ascii());
    }
    assert_eq!(Octave::from_index(99), *Octave::ALL.last().unwrap());
    assert_eq!(Octave::Down16.name(), "16'");
    assert_eq!(Octave::Normal8.name(), "8'");
    assert_eq!(Octave::Up4.name(), "4'");

    for (i, wave) in MgWave::ALL.iter().copied().enumerate() {
        assert_eq!(wave.index(), i);
        assert_eq!(MgWave::from_index(i), wave);
        assert!(!wave.name().is_empty() && wave.name().is_ascii());
    }
    assert_eq!(MgWave::from_index(99), *MgWave::ALL.last().unwrap());
    let mut wave_names = std::collections::BTreeSet::new();
    for wave in MgWave::ALL {
        assert!(wave_names.insert(wave.name()));
    }

    for (i, osc) in Oscillator::ALL.iter().copied().enumerate() {
        assert_eq!(osc.index(), i);
        assert_eq!(Oscillator::from_index(i), osc);
        assert!(!osc.name().is_empty() && osc.name().is_ascii());
    }
    assert_eq!(Oscillator::from_index(99), *Oscillator::ALL.last().unwrap());
}

#[test]
fn name_setter_writes_ten_space_padded_ascii_bytes_and_trims_on_read() {
    let mut patch = patch_from([0; PROGRAM_LEN]);
    patch.set_program_name("BASS");
    assert_eq!(&patch.to_packed().0[0..10], b"BASS      ");
    assert_eq!(patch.program_name(), "BASS");
    assert_eq!(patch.name, "BASS");

    patch.set_program_name("LONGPROGNAME");
    assert_eq!(&patch.to_packed().0[0..10], b"LONGPROGNA");
    assert_eq!(patch.program_name(), "LONGPROGNA");

    // Trailing NUL padding and trailing spaces both trim; the raw bytes stay put.
    let mut raw = [0u8; PROGRAM_LEN];
    raw[0..6].copy_from_slice(b"PIANO\0");
    let decoded = patch_from(raw);
    assert_eq!(decoded.program_name(), "PIANO");
    assert_eq!(decoded.name, "PIANO");
}

#[test]
fn global_setters_pin_the_documented_offsets_and_ranges() {
    let mut patch = patch_from([0; PROGRAM_LEN]);

    patch.set_osc_mode(OscMode::Double);
    assert_eq!(patch.to_packed().0[10], 1);
    assert_eq!(patch.osc_mode(), OscMode::Double);
    patch.set_osc_mode(OscMode::Single);
    assert_eq!(patch.to_packed().0[10], 0);
    assert_eq!(patch.osc_mode(), OscMode::Single);

    // Assign byte: bit 0 mono, bit 1 hold, other bits preserved.
    let mut raw = [0u8; PROGRAM_LEN];
    raw[11] = 0xFC;
    let mut patch = patch_from(raw);
    assert!(!patch.assign_mono());
    assert!(!patch.assign_hold());
    patch.set_assign_hold(true);
    assert_eq!(patch.to_packed().0[11], 0xFE);
    assert!(patch.assign_hold());
    patch.set_assign_mono(true);
    assert_eq!(patch.to_packed().0[11], 0xFF);
    assert!(patch.assign_mono());
    assert!(patch.assign_hold());
    patch.set_assign_mono(false);
    assert_eq!(patch.to_packed().0[11], 0xFE);
    assert!(!patch.assign_mono());
    assert!(patch.assign_hold());
    patch.set_assign_hold(false);
    assert_eq!(patch.to_packed().0[11], 0xFC);
    assert!(!patch.assign_hold());

    patch.set_osc1_multisound(5);
    assert_eq!(patch.to_packed().0[12], 5);
    assert_eq!(patch.osc1_multisound(), 5);
    patch.set_osc1_multisound(200);
    assert_eq!(patch.osc1_multisound(), 99);

    for (octave, code) in [
        (Octave::Down16, 0u8),
        (Octave::Normal8, 1),
        (Octave::Up4, 2),
    ] {
        patch.set_osc1_octave(octave);
        assert_eq!(patch.to_packed().0[13], code);
        assert_eq!(patch.osc1_octave(), octave);
    }

    patch.set_osc2_multisound(7);
    assert_eq!(patch.to_packed().0[14], 7);
    assert_eq!(patch.osc2_multisound(), 7);
    patch.set_osc2_octave(Octave::Up4);
    assert_eq!(patch.to_packed().0[15], 2);
    assert_eq!(patch.osc2_octave(), Octave::Up4);
    patch.set_osc2_octave(Octave::Down16);
    assert_eq!(patch.osc2_octave(), Octave::Down16);

    patch.set_osc2_interval(-12);
    assert_eq!(patch.to_packed().0[16], (-12i8) as u8);
    assert_eq!(patch.osc2_interval(), -12);
    patch.set_osc2_interval(12);
    assert_eq!(patch.osc2_interval(), 12);
    patch.set_osc2_interval(50);
    assert_eq!(patch.osc2_interval(), 12);
    patch.set_osc2_interval(-50);
    assert_eq!(patch.osc2_interval(), -12);

    patch.set_osc2_detune(-50);
    assert_eq!(patch.to_packed().0[17], (-50i8) as u8);
    assert_eq!(patch.osc2_detune(), -50);
    patch.set_osc2_detune(50);
    assert_eq!(patch.osc2_detune(), 50);
    patch.set_osc2_detune(99);
    assert_eq!(patch.osc2_detune(), 50);
    patch.set_osc2_detune(-99);
    assert_eq!(patch.osc2_detune(), -50);

    patch.set_osc2_delay(42);
    assert_eq!(patch.to_packed().0[18], 42);
    assert_eq!(patch.osc2_delay(), 42);
    patch.set_osc2_delay(200);
    assert_eq!(patch.osc2_delay(), 99);
}

#[test]
fn mg_flags_frequency_delay_and_intensity_pin_their_offsets_and_bits() {
    // Reserved high bits of both MG flag bytes must survive every typed setter.
    let mut raw = [0u8; PROGRAM_LEN];
    raw[19] = 0xC0; // pitch MG flags reserved bits
    raw[23] = 0xA0; // VDF MG flags reserved bits
    let mut patch = patch_from(raw);

    for (wave, code) in [
        (MgWave::Triangle, 0u8),
        (MgWave::SawUp, 1),
        (MgWave::SawDown, 2),
        (MgWave::Square, 3),
    ] {
        patch.set_pitch_mg_wave(wave);
        assert_eq!(patch.to_packed().0[19], 0xC0 | code);
        assert_eq!(patch.pitch_mg_wave(), wave);
    }
    patch.set_pitch_mg_wave(MgWave::Triangle);
    patch.set_pitch_mg_osc1(true);
    patch.set_pitch_mg_osc2(true);
    patch.set_pitch_mg_key_sync(true);
    assert_eq!(patch.to_packed().0[19], 0xC0 | 0b11100);
    assert!(patch.pitch_mg_osc1());
    assert!(patch.pitch_mg_osc2());
    assert!(patch.pitch_mg_key_sync());
    patch.set_pitch_mg_osc1(false);
    assert_eq!(patch.to_packed().0[19], 0xC0 | 0b11000);
    patch.set_pitch_mg_osc2(false);
    patch.set_pitch_mg_key_sync(false);
    assert_eq!(patch.to_packed().0[19], 0xC0);

    patch.set_pitch_mg_freq(11);
    patch.set_pitch_mg_delay(22);
    patch.set_pitch_mg_intensity(33);
    assert_eq!(&patch.to_packed().0[20..=22], &[11, 22, 33]);
    assert_eq!(patch.pitch_mg_freq(), 11);
    assert_eq!(patch.pitch_mg_delay(), 22);
    assert_eq!(patch.pitch_mg_intensity(), 33);
    patch.set_pitch_mg_freq(200);
    patch.set_pitch_mg_delay(200);
    patch.set_pitch_mg_intensity(200);
    assert_eq!(
        &patch.to_packed().0[20..=22],
        &[99, 99, 99],
        "MG frequency/delay/intensity clamp to 0..=99"
    );

    for (wave, code) in [
        (MgWave::Triangle, 0u8),
        (MgWave::SawUp, 1),
        (MgWave::SawDown, 2),
        (MgWave::Square, 3),
    ] {
        patch.set_vdf_mg_wave(wave);
        assert_eq!(patch.to_packed().0[23], 0xA0 | code);
        assert_eq!(patch.vdf_mg_wave(), wave);
    }
    patch.set_vdf_mg_wave(MgWave::Triangle);
    patch.set_vdf_mg_osc1(true);
    patch.set_vdf_mg_osc2(true);
    patch.set_vdf_mg_key_sync(true);
    assert_eq!(patch.to_packed().0[23], 0xA0 | 0b11100);
    assert!(patch.vdf_mg_osc1());
    assert!(patch.vdf_mg_osc2());
    assert!(patch.vdf_mg_key_sync());
    patch.set_vdf_mg_osc1(false);
    patch.set_vdf_mg_osc2(false);
    patch.set_vdf_mg_key_sync(false);
    assert_eq!(patch.to_packed().0[23], 0xA0);

    patch.set_vdf_mg_freq(44);
    patch.set_vdf_mg_delay(55);
    patch.set_vdf_mg_intensity(66);
    assert_eq!(&patch.to_packed().0[24..=26], &[44, 55, 66]);
    assert_eq!(patch.vdf_mg_freq(), 44);
    assert_eq!(patch.vdf_mg_delay(), 55);
    assert_eq!(patch.vdf_mg_intensity(), 66);
    patch.set_vdf_mg_freq(200);
    patch.set_vdf_mg_delay(200);
    patch.set_vdf_mg_intensity(200);
    assert_eq!(&patch.to_packed().0[24..=26], &[99, 99, 99]);
}

#[test]
fn voice_fields_pin_both_oscillator_bases_and_every_offset() {
    for (osc, base) in [(Oscillator::One, 63usize), (Oscillator::Two, 103usize)] {
        let mut patch = patch_from([0; PROGRAM_LEN]);
        let before = patch.to_packed();

        // Pitch EG: 8 bytes, base + 0..=7.
        patch.set_pitch_eg_start_level(osc, -50);
        patch.set_pitch_eg_attack_time(osc, 10);
        patch.set_pitch_eg_attack_level(osc, 60);
        patch.set_pitch_eg_decay_time(osc, 20);
        patch.set_pitch_eg_release_time(osc, 30);
        patch.set_pitch_eg_release_level(osc, -70);
        patch.set_pitch_eg_time_key_track(osc, 40);
        patch.set_pitch_eg_intensity(osc, 80);
        assert_eq!(
            &patch.to_packed().0[base..base + 8],
            &[(-50i8) as u8, 10, 60, 20, 30, (-70i8) as u8, 40, 80]
        );
        assert_eq!(patch.pitch_eg_start_level(osc), -50);
        assert_eq!(patch.pitch_eg_attack_time(osc), 10);
        assert_eq!(patch.pitch_eg_attack_level(osc), 60);
        assert_eq!(patch.pitch_eg_decay_time(osc), 20);
        assert_eq!(patch.pitch_eg_release_time(osc), 30);
        assert_eq!(patch.pitch_eg_release_level(osc), -70);
        assert_eq!(patch.pitch_eg_time_key_track(osc), 40);
        assert_eq!(patch.pitch_eg_intensity(osc), 80);

        // VDF: 7 bytes, base + 8..=14.
        patch.set_vdf_cutoff(osc, 70);
        patch.set_vdf_kbd_center(osc, 60);
        patch.set_vdf_cutoff_kbd_track(osc, -40);
        patch.set_vdf_eg_intensity(osc, 55);
        patch.set_vdf_eg_time_kbd_track(osc, -20);
        patch.set_vdf_eg_time_vel_sens(osc, 15);
        patch.set_vdf_eg_intensity_vel_sens(osc, -35);
        assert_eq!(
            &patch.to_packed().0[base + 8..base + 15],
            &[70, 60, (-40i8) as u8, 55, (-20i8) as u8, 15, (-35i8) as u8]
        );
        assert_eq!(patch.vdf_cutoff(osc), 70);
        assert_eq!(patch.vdf_kbd_center(osc), 60);
        assert_eq!(patch.vdf_cutoff_kbd_track(osc), -40);
        assert_eq!(patch.vdf_eg_intensity(osc), 55);
        assert_eq!(patch.vdf_eg_time_kbd_track(osc), -20);
        assert_eq!(patch.vdf_eg_time_vel_sens(osc), 15);
        assert_eq!(patch.vdf_eg_intensity_vel_sens(osc), -35);

        // VDF EG: 8 bytes, base + 15..=22.
        patch.set_vdf_eg_attack_time(osc, 1);
        patch.set_vdf_eg_attack_level(osc, 2);
        patch.set_vdf_eg_break_point(osc, 3);
        patch.set_vdf_eg_decay_time(osc, 4);
        patch.set_vdf_eg_decay_level(osc, 5);
        patch.set_vdf_eg_sustain_level(osc, 6);
        patch.set_vdf_eg_release_time(osc, 7);
        patch.set_vdf_eg_release_level(osc, 8);
        assert_eq!(
            &patch.to_packed().0[base + 15..base + 23],
            &[1, 2, 3, 4, 5, 6, 7, 8]
        );
        assert_eq!(patch.vdf_eg_attack_time(osc), 1);
        assert_eq!(patch.vdf_eg_attack_level(osc), 2);
        assert_eq!(patch.vdf_eg_break_point(osc), 3);
        assert_eq!(patch.vdf_eg_decay_time(osc), 4);
        assert_eq!(patch.vdf_eg_decay_level(osc), 5);
        assert_eq!(patch.vdf_eg_sustain_level(osc), 6);
        assert_eq!(patch.vdf_eg_release_time(osc), 7);
        assert_eq!(patch.vdf_eg_release_level(osc), 8);

        // VDA: 6 bytes, base + 23..=28.
        patch.set_vda_level(osc, 90);
        patch.set_vda_kbd_center(osc, 60);
        patch.set_vda_kbd_track(osc, -30);
        patch.set_vda_velocity_sens(osc, 45);
        patch.set_vda_eg_time_kbd_track(osc, -10);
        patch.set_vda_eg_time_vel_sens(osc, 25);
        assert_eq!(
            &patch.to_packed().0[base + 23..base + 29],
            &[90, 60, (-30i8) as u8, 45, (-10i8) as u8, 25]
        );
        assert_eq!(patch.vda_level(osc), 90);
        assert_eq!(patch.vda_kbd_center(osc), 60);
        assert_eq!(patch.vda_kbd_track(osc), -30);
        assert_eq!(patch.vda_velocity_sens(osc), 45);
        assert_eq!(patch.vda_eg_time_kbd_track(osc), -10);
        assert_eq!(patch.vda_eg_time_vel_sens(osc), 25);

        // VDA EG: 7 bytes, base + 29..=35.
        patch.set_vda_eg_attack_time(osc, 11);
        patch.set_vda_eg_attack_level(osc, 22);
        patch.set_vda_eg_break_point(osc, 33);
        patch.set_vda_eg_decay_time(osc, 44);
        patch.set_vda_eg_decay_level(osc, 55);
        patch.set_vda_eg_sustain_level(osc, 66);
        patch.set_vda_eg_release_time(osc, 77);
        assert_eq!(
            &patch.to_packed().0[base + 29..base + 36],
            &[11, 22, 33, 44, 55, 66, 77]
        );
        assert_eq!(patch.vda_eg_attack_time(osc), 11);
        assert_eq!(patch.vda_eg_attack_level(osc), 22);
        assert_eq!(patch.vda_eg_break_point(osc), 33);
        assert_eq!(patch.vda_eg_decay_time(osc), 44);
        assert_eq!(patch.vda_eg_decay_level(osc), 55);
        assert_eq!(patch.vda_eg_sustain_level(osc), 66);
        assert_eq!(patch.vda_eg_release_time(osc), 77);

        // EG time switches: 4 bytes, base + 36..=39.
        patch.set_vdf_eg_time_kbd_track_switch(osc, true);
        patch.set_vdf_eg_time_vel_sens_switch(osc, false);
        patch.set_vda_eg_time_kbd_track_switch(osc, true);
        patch.set_vda_eg_time_vel_sens_switch(osc, true);
        assert_eq!(&patch.to_packed().0[base + 36..base + 40], &[1, 0, 1, 1]);
        assert!(patch.vdf_eg_time_kbd_track_switch(osc));
        assert!(!patch.vdf_eg_time_vel_sens_switch(osc));
        assert!(patch.vda_eg_time_kbd_track_switch(osc));
        assert!(patch.vda_eg_time_vel_sens_switch(osc));
        patch.set_vdf_eg_time_kbd_track_switch(osc, false);
        patch.set_vdf_eg_time_vel_sens_switch(osc, true);
        patch.set_vda_eg_time_kbd_track_switch(osc, false);
        patch.set_vda_eg_time_vel_sens_switch(osc, false);
        assert_eq!(&patch.to_packed().0[base + 36..base + 40], &[0, 1, 0, 0]);
        assert!(!patch.vdf_eg_time_kbd_track_switch(osc));
        assert!(patch.vdf_eg_time_vel_sens_switch(osc));
        assert!(!patch.vda_eg_time_kbd_track_switch(osc));
        assert!(!patch.vda_eg_time_vel_sens_switch(osc));

        // Editing one oscillator's 40-byte block leaves the other untouched.
        let other_base = match osc {
            Oscillator::One => 103usize,
            Oscillator::Two => 63usize,
        };
        assert_eq!(
            &patch.to_packed().0[other_base..other_base + 40],
            &before.0[other_base..other_base + 40],
            "editing {osc:?} spilled into the other oscillator's block"
        );
    }
}

#[test]
fn velocity_and_signed_ranges_clamp() {
    let mut patch = patch_from([0; PROGRAM_LEN]);
    let osc = Oscillator::One;
    patch.set_pitch_eg_start_level(osc, -120);
    assert_eq!(patch.pitch_eg_start_level(osc), -99);
    assert_eq!(patch.to_packed().0[63], (-99i8) as u8);
    patch.set_pitch_eg_start_level(osc, 120);
    assert_eq!(patch.pitch_eg_start_level(osc), 99);
    assert_eq!(patch.to_packed().0[63], 99);

    patch.set_vdf_cutoff_kbd_track(osc, -120);
    assert_eq!(patch.vdf_cutoff_kbd_track(osc), -99);
    patch.set_vdf_cutoff_kbd_track(osc, 120);
    assert_eq!(patch.vdf_cutoff_kbd_track(osc), 99);

    patch.set_vda_eg_time_vel_sens(osc, -120);
    assert_eq!(patch.vda_eg_time_vel_sens(osc), -99);

    patch.set_vda_eg_attack_time(osc, 150);
    assert_eq!(patch.vda_eg_attack_time(osc), 99);
    patch.set_vdf_cutoff(osc, 150);
    assert_eq!(patch.vdf_cutoff(osc), 99);
}

#[test]
fn synthetic_program_round_trips_every_typed_field_without_touching_raw_bytes() {
    // Start from the default program and write deterministic non-zero bytes
    // into the preserved-only sections (aftertouch, joystick, effects) and
    // high reserved bits of the MG flag bytes.
    let mut bytes = default_patch().to_packed().0;
    for (i, byte) in bytes.iter_mut().enumerate().take(63).skip(27) {
        *byte = (i as u8).wrapping_mul(19).wrapping_add(3);
    }
    bytes[19] |= 0xE0;
    bytes[23] |= 0xE0;
    let original = bytes;

    let mut patch = patch_from(bytes);
    patch.set_program_name("ABCDEFGHIJ");
    patch.set_osc_mode(OscMode::Double);
    patch.set_assign_mono(true);
    patch.set_assign_hold(true);
    patch.set_osc1_multisound(13);
    patch.set_osc1_octave(Octave::Up4);
    patch.set_osc2_multisound(17);
    patch.set_osc2_octave(Octave::Down16);
    patch.set_osc2_interval(-7);
    patch.set_osc2_detune(23);
    patch.set_osc2_delay(42);
    patch.set_pitch_mg_wave(MgWave::SawDown);
    patch.set_pitch_mg_osc1(true);
    patch.set_pitch_mg_osc2(true);
    patch.set_pitch_mg_key_sync(true);
    patch.set_pitch_mg_freq(31);
    patch.set_pitch_mg_delay(41);
    patch.set_pitch_mg_intensity(51);
    patch.set_vdf_mg_wave(MgWave::Square);
    patch.set_vdf_mg_osc1(true);
    patch.set_vdf_mg_osc2(false);
    patch.set_vdf_mg_key_sync(true);
    patch.set_vdf_mg_freq(21);
    patch.set_vdf_mg_delay(22);
    patch.set_vdf_mg_intensity(23);
    for osc in Oscillator::ALL {
        patch.set_pitch_eg_start_level(osc, -12);
        patch.set_pitch_eg_attack_time(osc, 13);
        patch.set_pitch_eg_attack_level(osc, 14);
        patch.set_pitch_eg_decay_time(osc, 15);
        patch.set_pitch_eg_release_time(osc, 16);
        patch.set_pitch_eg_release_level(osc, -17);
        patch.set_pitch_eg_time_key_track(osc, 18);
        patch.set_pitch_eg_intensity(osc, 19);
        patch.set_vdf_cutoff(osc, 61);
        patch.set_vdf_kbd_center(osc, 62);
        patch.set_vdf_cutoff_kbd_track(osc, -63);
        patch.set_vdf_eg_intensity(osc, -64);
        patch.set_vdf_eg_time_kbd_track(osc, 65);
        patch.set_vdf_eg_time_vel_sens(osc, -66);
        patch.set_vdf_eg_intensity_vel_sens(osc, 67);
        patch.set_vdf_eg_attack_time(osc, 1);
        patch.set_vdf_eg_attack_level(osc, 2);
        patch.set_vdf_eg_break_point(osc, 3);
        patch.set_vdf_eg_decay_time(osc, 4);
        patch.set_vdf_eg_decay_level(osc, 5);
        patch.set_vdf_eg_sustain_level(osc, 6);
        patch.set_vdf_eg_release_time(osc, 7);
        patch.set_vdf_eg_release_level(osc, 8);
        patch.set_vda_level(osc, 71);
        patch.set_vda_kbd_center(osc, 72);
        patch.set_vda_kbd_track(osc, -73);
        patch.set_vda_velocity_sens(osc, 74);
        patch.set_vda_eg_time_kbd_track(osc, -75);
        patch.set_vda_eg_time_vel_sens(osc, 76);
        patch.set_vda_eg_attack_time(osc, 21);
        patch.set_vda_eg_attack_level(osc, 22);
        patch.set_vda_eg_break_point(osc, 23);
        patch.set_vda_eg_decay_time(osc, 24);
        patch.set_vda_eg_decay_level(osc, 25);
        patch.set_vda_eg_sustain_level(osc, 26);
        patch.set_vda_eg_release_time(osc, 27);
        patch.set_vdf_eg_time_kbd_track_switch(osc, true);
        patch.set_vdf_eg_time_vel_sens_switch(osc, false);
        patch.set_vda_eg_time_kbd_track_switch(osc, true);
        patch.set_vda_eg_time_vel_sens_switch(osc, false);
    }

    let pinned = patch.to_packed();
    // Untouched sections 27..=62 and reserved high flag bits are byte-exact.
    assert_eq!(&pinned.0[27..=62], &original[27..=62]);
    assert_eq!(pinned.0[19] & 0xE0, 0xE0);
    assert_eq!(pinned.0[23] & 0xE0, 0xE0);

    // Read every field and write it back; nothing moves.
    let mut rewritten = CorgyPatch::from_packed(&pinned);
    rewritten.set_program_name(&patch.program_name());
    rewritten.set_osc_mode(patch.osc_mode());
    rewritten.set_assign_mono(patch.assign_mono());
    rewritten.set_assign_hold(patch.assign_hold());
    rewritten.set_osc1_multisound(patch.osc1_multisound());
    rewritten.set_osc1_octave(patch.osc1_octave());
    rewritten.set_osc2_multisound(patch.osc2_multisound());
    rewritten.set_osc2_octave(patch.osc2_octave());
    rewritten.set_osc2_interval(patch.osc2_interval());
    rewritten.set_osc2_detune(patch.osc2_detune());
    rewritten.set_osc2_delay(patch.osc2_delay());
    rewritten.set_pitch_mg_wave(patch.pitch_mg_wave());
    rewritten.set_pitch_mg_osc1(patch.pitch_mg_osc1());
    rewritten.set_pitch_mg_osc2(patch.pitch_mg_osc2());
    rewritten.set_pitch_mg_key_sync(patch.pitch_mg_key_sync());
    rewritten.set_pitch_mg_freq(patch.pitch_mg_freq());
    rewritten.set_pitch_mg_delay(patch.pitch_mg_delay());
    rewritten.set_pitch_mg_intensity(patch.pitch_mg_intensity());
    rewritten.set_vdf_mg_wave(patch.vdf_mg_wave());
    rewritten.set_vdf_mg_osc1(patch.vdf_mg_osc1());
    rewritten.set_vdf_mg_osc2(patch.vdf_mg_osc2());
    rewritten.set_vdf_mg_key_sync(patch.vdf_mg_key_sync());
    rewritten.set_vdf_mg_freq(patch.vdf_mg_freq());
    rewritten.set_vdf_mg_delay(patch.vdf_mg_delay());
    rewritten.set_vdf_mg_intensity(patch.vdf_mg_intensity());
    for osc in Oscillator::ALL {
        rewritten.set_pitch_eg_start_level(osc, patch.pitch_eg_start_level(osc));
        rewritten.set_pitch_eg_attack_time(osc, patch.pitch_eg_attack_time(osc));
        rewritten.set_pitch_eg_attack_level(osc, patch.pitch_eg_attack_level(osc));
        rewritten.set_pitch_eg_decay_time(osc, patch.pitch_eg_decay_time(osc));
        rewritten.set_pitch_eg_release_time(osc, patch.pitch_eg_release_time(osc));
        rewritten.set_pitch_eg_release_level(osc, patch.pitch_eg_release_level(osc));
        rewritten.set_pitch_eg_time_key_track(osc, patch.pitch_eg_time_key_track(osc));
        rewritten.set_pitch_eg_intensity(osc, patch.pitch_eg_intensity(osc));
        rewritten.set_vdf_cutoff(osc, patch.vdf_cutoff(osc));
        rewritten.set_vdf_kbd_center(osc, patch.vdf_kbd_center(osc));
        rewritten.set_vdf_cutoff_kbd_track(osc, patch.vdf_cutoff_kbd_track(osc));
        rewritten.set_vdf_eg_intensity(osc, patch.vdf_eg_intensity(osc));
        rewritten.set_vdf_eg_time_kbd_track(osc, patch.vdf_eg_time_kbd_track(osc));
        rewritten.set_vdf_eg_time_vel_sens(osc, patch.vdf_eg_time_vel_sens(osc));
        rewritten.set_vdf_eg_intensity_vel_sens(osc, patch.vdf_eg_intensity_vel_sens(osc));
        rewritten.set_vdf_eg_attack_time(osc, patch.vdf_eg_attack_time(osc));
        rewritten.set_vdf_eg_attack_level(osc, patch.vdf_eg_attack_level(osc));
        rewritten.set_vdf_eg_break_point(osc, patch.vdf_eg_break_point(osc));
        rewritten.set_vdf_eg_decay_time(osc, patch.vdf_eg_decay_time(osc));
        rewritten.set_vdf_eg_decay_level(osc, patch.vdf_eg_decay_level(osc));
        rewritten.set_vdf_eg_sustain_level(osc, patch.vdf_eg_sustain_level(osc));
        rewritten.set_vdf_eg_release_time(osc, patch.vdf_eg_release_time(osc));
        rewritten.set_vdf_eg_release_level(osc, patch.vdf_eg_release_level(osc));
        rewritten.set_vda_level(osc, patch.vda_level(osc));
        rewritten.set_vda_kbd_center(osc, patch.vda_kbd_center(osc));
        rewritten.set_vda_kbd_track(osc, patch.vda_kbd_track(osc));
        rewritten.set_vda_velocity_sens(osc, patch.vda_velocity_sens(osc));
        rewritten.set_vda_eg_time_kbd_track(osc, patch.vda_eg_time_kbd_track(osc));
        rewritten.set_vda_eg_time_vel_sens(osc, patch.vda_eg_time_vel_sens(osc));
        rewritten.set_vda_eg_attack_time(osc, patch.vda_eg_attack_time(osc));
        rewritten.set_vda_eg_attack_level(osc, patch.vda_eg_attack_level(osc));
        rewritten.set_vda_eg_break_point(osc, patch.vda_eg_break_point(osc));
        rewritten.set_vda_eg_decay_time(osc, patch.vda_eg_decay_time(osc));
        rewritten.set_vda_eg_decay_level(osc, patch.vda_eg_decay_level(osc));
        rewritten.set_vda_eg_sustain_level(osc, patch.vda_eg_sustain_level(osc));
        rewritten.set_vda_eg_release_time(osc, patch.vda_eg_release_time(osc));
        rewritten.set_vdf_eg_time_kbd_track_switch(osc, patch.vdf_eg_time_kbd_track_switch(osc));
        rewritten.set_vdf_eg_time_vel_sens_switch(osc, patch.vdf_eg_time_vel_sens_switch(osc));
        rewritten.set_vda_eg_time_kbd_track_switch(osc, patch.vda_eg_time_kbd_track_switch(osc));
        rewritten.set_vda_eg_time_vel_sens_switch(osc, patch.vda_eg_time_vel_sens_switch(osc));
    }
    assert_eq!(rewritten.to_packed(), pinned);
}

#[test]
fn drums_mode_byte_is_preserved_and_reads_as_single() {
    let mut raw = [0u8; PROGRAM_LEN];
    raw[10] = 2;
    let patch = patch_from(raw);
    assert_eq!(patch.osc_mode(), OscMode::Single);
    assert_eq!(patch.to_packed().0[10], 2);

    let mut edited = patch.clone();
    edited.set_osc1_multisound(3);
    assert_eq!(edited.to_packed().0[10], 2);
    edited.set_osc_mode(OscMode::Double);
    assert_eq!(edited.to_packed().0[10], 1);
}

// The exact 48 Multisound variants and their M1 internal slot numbers, pinned
// by the plan (32 pitched then 16 percussion).
const PINNED_MULTISOUNDS: [(Multisound, u8); 48] = [
    (Multisound::APiano, 0),
    (Multisound::EPiano1, 1),
    (Multisound::EPiano2, 2),
    (Multisound::Organ1, 5),
    (Multisound::Organ2, 6),
    (Multisound::MagicOrgan, 7),
    (Multisound::Guitar1, 8),
    (Multisound::Sitar1, 11),
    (Multisound::ABass, 13),
    (Multisound::PickBass, 14),
    (Multisound::Fretless, 16),
    (Multisound::SynthBass1, 17),
    (Multisound::Vibes, 19),
    (Multisound::Bell, 20),
    (Multisound::Tubular, 21),
    (Multisound::Karimba, 23),
    (Multisound::SynMallet, 25),
    (Multisound::Flute, 26),
    (Multisound::PanFlute, 27),
    (Multisound::Voices, 29),
    (Multisound::Choir, 30),
    (Multisound::Strings, 31),
    (Multisound::Brass1, 32),
    (Multisound::Brass2, 33),
    (Multisound::TenorSax, 34),
    (Multisound::KotoTrem, 39),
    (Multisound::DwgsPiano, 80),
    (Multisound::DwgsBass, 83),
    (Multisound::DwgsBell, 85),
    (Multisound::SquareWave, 89),
    (Multisound::SawWave, 91),
    (Multisound::Pulse25, 93),
    (Multisound::Kick, 41),
    (Multisound::Snare, 42),
    (Multisound::Rim, 43),
    (Multisound::Clap, 44),
    (Multisound::ClosedHat, 46),
    (Multisound::OpenHat, 47),
    (Multisound::TomLow, 48),
    (Multisound::TomMid, 49),
    (Multisound::TomHigh, 50),
    (Multisound::Crash, 51),
    (Multisound::Ride, 52),
    (Multisound::Cowbell, 54),
    (Multisound::CongaLow, 56),
    (Multisound::CongaHigh, 58),
    (Multisound::Clave, 60),
    (Multisound::Shaker, 61),
];

#[test]
fn multisound_catalogue_has_48_distinct_ascii_names_and_unique_slots() {
    assert_eq!(Multisound::ALL.len(), 48);
    let mut names = std::collections::BTreeSet::new();
    let mut slots = std::collections::BTreeSet::new();
    for (sound, slot) in PINNED_MULTISOUNDS {
        assert!(Multisound::ALL.contains(&sound));
        assert_eq!(
            sound.index(),
            Multisound::ALL.iter().position(|s| *s == sound).unwrap()
        );
        assert_eq!(Multisound::from_index(sound.index()), sound);
        assert!(
            names.insert(sound.name()),
            "duplicate multisound name {}",
            sound.name()
        );
        assert!(!sound.name().is_empty());
        assert!(sound.name().is_ascii());
        assert_eq!(sound.m1_slot(), slot);
        assert!(slots.insert(slot), "duplicate M1 slot {slot}");
    }
    assert_eq!(names.len(), 48);
    assert_eq!(slots.len(), 48);
    assert_eq!(
        Multisound::from_index(usize::MAX),
        *Multisound::ALL.last().unwrap()
    );
}

#[test]
fn for_m1_slot_maps_every_variant_slot_exactly_and_covers_all_byte_values() {
    for (sound, slot) in PINNED_MULTISOUNDS {
        assert_eq!(Multisound::for_m1_slot(slot), sound);
    }
    for slot in 0..=127u8 {
        let sound = Multisound::for_m1_slot(slot);
        assert!(sound.index() < Multisound::ALL.len());
    }
}

#[test]
fn amp_env_maps_osc1_vda_eg_fields_divided_by_99() {
    let mut patch = patch_from([0; PROGRAM_LEN]);
    // Give OSC2 deliberately different VDA EG values to prove OSC1 is the seed.
    patch.set_vda_eg_attack_time(Oscillator::Two, 1);
    patch.set_vda_eg_decay_time(Oscillator::Two, 2);
    patch.set_vda_eg_sustain_level(Oscillator::Two, 3);
    patch.set_vda_eg_release_time(Oscillator::Two, 4);

    patch.set_vda_eg_attack_time(Oscillator::One, 18);
    patch.set_vda_eg_decay_time(Oscillator::One, 36);
    patch.set_vda_eg_sustain_level(Oscillator::One, 54);
    patch.set_vda_eg_release_time(Oscillator::One, 72);

    let got = patch.amp_env();
    let want = AmpEnvSettings {
        attack: 18.0 / 99.0,
        decay: 36.0 / 99.0,
        sustain: 54.0 / 99.0,
        release: 72.0 / 99.0,
    };
    assert!((got.attack - want.attack).abs() < 1e-6);
    assert!((got.decay - want.decay).abs() < 1e-6);
    assert!((got.sustain - want.sustain).abs() < 1e-6);
    assert!((got.release - want.release).abs() < 1e-6);

    let init_env = default_patch().amp_env();
    let init_patch = default_patch();
    assert!(
        (init_env.attack - f32::from(init_patch.vda_eg_attack_time(Oscillator::One)) / 99.0).abs()
            < 1e-6
    );
    assert!(
        (init_env.decay - f32::from(init_patch.vda_eg_decay_time(Oscillator::One)) / 99.0).abs()
            < 1e-6
    );
    assert!(
        (init_env.sustain - f32::from(init_patch.vda_eg_sustain_level(Oscillator::One)) / 99.0)
            .abs()
            < 1e-6
    );
    assert!(
        (init_env.release - f32::from(init_patch.vda_eg_release_time(Oscillator::One)) / 99.0)
            .abs()
            < 1e-6
    );
}

#[cfg(feature = "serde")]
#[test]
fn a_corgy_patch_round_trips_through_json() {
    let patch = default_patch();
    let json = serde_json::to_string(&patch).expect("serialises");
    let back: CorgyPatch = serde_json::from_str(&json).expect("deserialises");
    assert_eq!(back, patch);

    let packed = PackedCorgyProgram([7u8; PROGRAM_LEN]);
    let json = serde_json::to_string(&packed).expect("serialises packed");
    let back: PackedCorgyProgram = serde_json::from_str(&json).expect("deserialises packed");
    assert_eq!(back, packed);
}
