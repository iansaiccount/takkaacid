use acid_app::corgy_patches::{
    CORGY_COUNT, is_takka, takka_first, takka_first_name, takka_names, takka_voice,
};
use acid_core::corgy::{CorgyPatch, Multisound, OscMode, Oscillator, PROGRAM_LEN, default_patch};
use std::collections::BTreeSet;

#[test]
fn the_takka_bank_has_forty_one_unique_ascii_voices_starting_with_corgy_init() {
    let names = takka_names();
    assert_eq!(names.len(), CORGY_COUNT);
    assert_eq!(CORGY_COUNT, 41);
    assert_eq!(takka_first_name(), "CORGY INIT");
    assert_eq!(names[0], "CORGY INIT");
    for required in [
        "HOUSE ORG",
        "PIANO STAB",
        "STARFIELD",
        "SITAR",
        "TABLA BAY",
        "TABLA DAY",
        "TANPURA",
        "RAVE PIANO",
        "SOLO PIANO",
        "TRIP KEYS",
        "SOUL KEYS",
        "MOTOWN",
    ] {
        assert!(names.contains(&required), "{required} is missing");
    }
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), names.len(), "voice names must be unique");
    for name in names {
        assert!(!name.is_empty());
        assert!(name.len() <= 10, "{name} is longer than 10 characters");
        assert!(
            name.bytes().all(|b| (0x20..=0x7e).contains(&b)),
            "{name} is not printable ASCII"
        );
    }
}

#[test]
fn the_first_voice_is_the_engine_init_patch() {
    assert_eq!(*takka_first(), default_patch());
    assert_eq!(takka_voice("CORGY INIT"), Some(default_patch()));
    assert_eq!(takka_first().name, "CORGY INIT");
    assert!(is_takka("CORGY INIT"));
    assert!(!is_takka("MISSING VOICE"));
}

#[test]
fn every_takka_voice_compiles_to_a_corgy_patch_in_the_m1_layout() {
    for name in takka_names() {
        let patch = takka_voice(name).expect("starter voice");
        assert_eq!(patch.display_name(), name);
        assert_eq!(patch.name, name);
        assert_eq!(patch.program_name(), name);
        let packed = patch.to_packed();
        assert_eq!(packed.0.len(), PROGRAM_LEN);
        let raw_name = String::from_utf8(packed.0[..10].to_vec()).expect("ASCII name bytes");
        assert_eq!(raw_name.trim_end(), name);
        let unpacked = CorgyPatch::from_packed(&packed);
        assert_eq!(
            unpacked.to_packed(),
            packed,
            "{name} does not survive the round-trip"
        );

        for slot in [patch.osc1_multisound(), patch.osc2_multisound()] {
            assert!(
                Multisound::ALL.iter().any(|sound| sound.m1_slot() == slot),
                "{name} has multisound slot {slot}, which is not a catalogue slot"
            );
        }
        assert!((-12..=12).contains(&patch.osc2_interval()));
        assert!((-50..=50).contains(&patch.osc2_detune()));
        for osc in Oscillator::ALL {
            assert!(patch.vdf_cutoff(osc) <= 99);
            assert!(patch.vdf_kbd_center(osc) <= 99);
            assert!((-99..=99).contains(&patch.vdf_eg_intensity(osc)));
            assert!(patch.vda_level(osc) <= 99);
            assert!(patch.vda_eg_attack_time(osc) <= 99);
            assert!(patch.vda_eg_decay_time(osc) <= 99);
            assert!(patch.vda_eg_sustain_level(osc) <= 99);
            assert!(patch.vda_eg_release_time(osc) <= 99);
        }
        if name != "CORGY INIT" {
            assert_ne!(patch, default_patch(), "{name} duplicates CORGY INIT");
        }
    }
}

#[test]
fn house_org_is_modelled_on_organ_2_and_piano_stab_on_piano_16_and_starfield_is_a_pad() {
    let house = takka_voice("HOUSE ORG").expect("HOUSE ORG is in the starter bank");
    assert_eq!(house.osc1_multisound(), Multisound::Organ2.m1_slot());
    assert_eq!(house.osc_mode(), OscMode::Double);
    assert!(house.vda_eg_sustain_level(Oscillator::One) > 0);

    let piano = takka_voice("PIANO STAB").expect("PIANO STAB is in the starter bank");
    assert_eq!(piano.osc1_multisound(), Multisound::APiano.m1_slot());
    assert!(piano.vda_eg_decay_time(Oscillator::One) > 0);
    assert!(piano.vdf_eg_intensity(Oscillator::One) > 0);

    let starfield = takka_voice("STARFIELD").expect("STARFIELD is in the starter bank");
    assert_eq!(starfield.osc_mode(), OscMode::Double);
    assert!(starfield.vda_eg_attack_time(Oscillator::One) > 30);
    assert!(starfield.vda_eg_release_time(Oscillator::One) > 50);
    assert!(starfield.pitch_mg_intensity() > 0);
    assert!(starfield.vdf_mg_intensity() > 0);
    for osc in Oscillator::ALL {
        let slot = match osc {
            Oscillator::One => starfield.osc1_multisound(),
            Oscillator::Two => starfield.osc2_multisound(),
        };
        let sound = Multisound::for_m1_slot(slot);
        assert!(
            matches!(
                sound,
                Multisound::Strings | Multisound::Voices | Multisound::Choir
            ),
            "STARFIELD uses {}",
            sound.name()
        );
    }
}

#[test]
fn the_indian_voices_use_their_multisounds_and_envelopes() {
    let sitar = takka_voice("SITAR").expect("SITAR is in the starter bank");
    assert_eq!(sitar.osc_mode(), OscMode::Single);
    assert_eq!(sitar.osc1_multisound(), Multisound::Sitar1.m1_slot());
    assert!(sitar.vda_eg_decay_time(Oscillator::One) > 0);
    assert!(sitar.vdf_eg_intensity(Oscillator::One) > 0);
    assert!(sitar.pitch_mg_intensity() > 0);
    assert!(sitar.vda_velocity_sens(Oscillator::One) > 0);

    let bay = takka_voice("TABLA BAY").expect("TABLA BAY is in the starter bank");
    assert_eq!(bay.osc_mode(), OscMode::Single);
    let bay_sound = Multisound::for_m1_slot(bay.osc1_multisound());
    assert!(
        matches!(bay_sound, Multisound::CongaLow | Multisound::TomLow),
        "TABLA BAY uses {}",
        bay_sound.name()
    );
    assert_eq!(bay.vda_eg_sustain_level(Oscillator::One), 0);
    assert!(bay.vda_eg_decay_time(Oscillator::One) < 30);
    assert!(bay.assign_mono());

    let day = takka_voice("TABLA DAY").expect("TABLA DAY is in the starter bank");
    assert_eq!(day.osc_mode(), OscMode::Double);
    let day_sounds = [day.osc1_multisound(), day.osc2_multisound()].map(Multisound::for_m1_slot);
    assert!(
        day_sounds
            .iter()
            .any(|sound| matches!(sound, Multisound::CongaHigh | Multisound::Clave)),
        "TABLA DAY uses {:?}",
        day_sounds.map(Multisound::name)
    );
    assert_eq!(day.vda_eg_sustain_level(Oscillator::One), 0);
    assert!(day.vda_eg_decay_time(Oscillator::One) < 25);
    assert!(
        day.vda_velocity_sens(Oscillator::One) > bay.vda_velocity_sens(Oscillator::One),
        "TABLA DAY is more velocity-sensitive than TABLA BAY"
    );
    assert!(day.assign_mono());

    let tanpura = takka_voice("TANPURA").expect("TANPURA is in the starter bank");
    assert_eq!(tanpura.osc_mode(), OscMode::Double);
    for slot in [tanpura.osc1_multisound(), tanpura.osc2_multisound()] {
        let sound = Multisound::for_m1_slot(slot);
        assert!(
            matches!(
                sound,
                Multisound::Strings | Multisound::Voices | Multisound::KotoTrem
            ),
            "TANPURA uses {}",
            sound.name()
        );
    }
    assert!(tanpura.vda_eg_attack_time(Oscillator::One) > 30);
    assert!(tanpura.vda_eg_sustain_level(Oscillator::One) > 80);
    assert!(tanpura.vda_eg_release_time(Oscillator::One) > 50);
    assert!(tanpura.pitch_mg_intensity() > 0);
}

#[test]
fn the_phase_69_voices_use_their_multisounds_and_envelopes() {
    let rave_piano = takka_voice("RAVE PIANO").expect("RAVE PIANO is in the starter bank");
    assert_eq!(rave_piano.osc_mode(), OscMode::Double);
    assert_eq!(rave_piano.osc1_multisound(), Multisound::APiano.m1_slot());
    assert!(rave_piano.vda_eg_decay_time(Oscillator::One) < 40);
    assert!(rave_piano.vda_eg_sustain_level(Oscillator::One) < 30);
    assert!(rave_piano.vdf_eg_intensity(Oscillator::One) > 0);
    assert!(rave_piano.vda_velocity_sens(Oscillator::One) > 0);

    let solo_piano = takka_voice("SOLO PIANO").expect("SOLO PIANO is in the starter bank");
    assert_eq!(solo_piano.osc_mode(), OscMode::Double);
    assert_eq!(solo_piano.osc1_multisound(), Multisound::APiano.m1_slot());
    assert_eq!(solo_piano.osc2_multisound(), Multisound::APiano.m1_slot());
    assert!(solo_piano.vda_eg_decay_time(Oscillator::One) > 50);
    assert!(solo_piano.vda_eg_sustain_level(Oscillator::One) > 55);
    assert!(solo_piano.vda_eg_release_time(Oscillator::One) > 45);

    let trip_keys = takka_voice("TRIP KEYS").expect("TRIP KEYS is in the starter bank");
    assert_eq!(trip_keys.osc_mode(), OscMode::Double);
    let trip_sounds =
        [trip_keys.osc1_multisound(), trip_keys.osc2_multisound()].map(Multisound::for_m1_slot);
    assert!(
        trip_sounds
            .iter()
            .any(|sound| matches!(sound, Multisound::EPiano1 | Multisound::EPiano2)),
        "TRIP KEYS uses {:?}",
        trip_sounds.map(Multisound::name)
    );
    assert!(trip_keys.osc2_detune() < 0, "TRIP KEYS is detuned");
    assert!(
        trip_keys.vdf_cutoff(Oscillator::One) < 60,
        "TRIP KEYS is dark"
    );
    assert!(trip_keys.vdf_mg_intensity() > 0);

    let soul_keys = takka_voice("SOUL KEYS").expect("SOUL KEYS is in the starter bank");
    assert_eq!(soul_keys.osc_mode(), OscMode::Single);
    assert_eq!(soul_keys.osc1_multisound(), Multisound::EPiano1.m1_slot());
    assert!(
        soul_keys.vdf_cutoff(Oscillator::One) < 70,
        "SOUL KEYS is mellow"
    );
    assert!(soul_keys.pitch_mg_intensity() > 0);
    assert!(soul_keys.vda_velocity_sens(Oscillator::One) > 0);

    let motown = takka_voice("MOTOWN").expect("MOTOWN is in the starter bank");
    assert_eq!(motown.osc_mode(), OscMode::Single);
    assert_eq!(motown.osc1_multisound(), Multisound::APiano.m1_slot());
    assert!(motown.vda_eg_decay_time(Oscillator::One) < 30);
    assert!(motown.vda_eg_sustain_level(Oscillator::One) < 15);
    assert!(motown.vdf_cutoff(Oscillator::One) > 80, "MOTOWN is bright");
    assert!(motown.vda_velocity_sens(Oscillator::One) > 0);

    // The five new programs are pairwise distinct and distinct from the rest of the bank.
    let new_names = [
        "RAVE PIANO",
        "SOLO PIANO",
        "TRIP KEYS",
        "SOUL KEYS",
        "MOTOWN",
    ];
    let mut new_bytes = BTreeSet::new();
    for name in new_names {
        assert!(
            new_bytes.insert(takka_voice(name).unwrap().to_packed().0),
            "{name} duplicates another new voice"
        );
    }
    for existing in takka_names() {
        if new_names.contains(&existing) {
            continue;
        }
        let packed = takka_voice(existing).unwrap().to_packed().0;
        assert!(
            !new_bytes.contains(&packed),
            "{existing} duplicates a new voice"
        );
    }
}

#[test]
fn takka_programs_are_distinct_original_data() {
    let mut bytes = BTreeSet::new();
    for name in takka_names() {
        let packed = takka_voice(name).unwrap().to_packed();
        assert_eq!(packed.0.len(), PROGRAM_LEN);
        assert!(
            packed.0.iter().any(|&byte| byte != 0),
            "{name} is an empty program"
        );
        assert!(bytes.insert(packed.0), "{name} duplicates another program");
    }
    assert_eq!(bytes.len(), CORGY_COUNT);

    let default_packed = default_patch().to_packed();
    assert_eq!(
        takka_voice("CORGY INIT").unwrap().to_packed(),
        default_packed
    );
    for name in takka_names().into_iter().skip(1) {
        assert_ne!(
            takka_voice(name).unwrap().to_packed(),
            default_packed,
            "{name} duplicates CORGY INIT"
        );
    }

    let source = include_str!("../src/corgy_patches.rs");
    for needle in [
        "original data written for takka-acid",
        "No Korg factory",
        "TakkaCorgy",
    ] {
        assert!(
            source.contains(needle),
            "missing provenance phrase: {needle}"
        );
    }
    for korg_name in ["UNIVERSE", "PIANO 16", "ORGAN 2"] {
        assert!(
            !takka_names().contains(&korg_name),
            "Korg factory program name {korg_name} copied"
        );
    }
}
