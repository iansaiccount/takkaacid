use acid_app::ceazy_patches::{
    CEAZY_COUNT, is_takka, takka_first, takka_first_name, takka_names, takka_voice,
};
use acid_core::ceazy::{
    CeazyMachine, CeazyPatch, LineSelect, Modulation, VibratoWave, Waveform, default_patch,
};
use std::collections::BTreeSet;
use std::sync::Arc;

const SR: f32 = 48_000.0;

#[test]
fn the_takka_bank_has_thirty_two_unique_ascii_voices_starting_with_ceazy_init() {
    let names = takka_names();
    assert_eq!(names.len(), CEAZY_COUNT);
    assert_eq!(CEAZY_COUNT, 32);
    assert_eq!(takka_first_name(), "CEAZY INIT");
    assert_eq!(names[0], "CEAZY INIT");
    assert!(names.contains(&"RAVE ORGAN"), "RAVE ORGAN is missing");
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "voice names must be unique");
    for name in names {
        assert!(!name.is_empty());
        assert!(name.bytes().all(|b| (0x20..=0x7e).contains(&b)));
    }
}

#[test]
fn the_first_voice_is_the_engine_init_patch() {
    assert_eq!(*takka_first(), default_patch());
    assert_eq!(takka_voice("CEAZY INIT"), Some(default_patch()));
    assert_eq!(takka_first().name, "CEAZY INIT");
    assert!(is_takka("CEAZY INIT"));
    assert!(!is_takka("MISSING VOICE"));
}

#[test]
fn rave_organ_is_a_two_line_detuned_organ() {
    let organ = takka_voice("RAVE ORGAN").expect("RAVE ORGAN is in the starter bank");
    assert_eq!(organ.line_select(), LineSelect::OnePlusOne);
    assert!(
        organ.detune_fine() > 0 || organ.detune_note() > 0 || organ.detune_octave() > 0,
        "RAVE ORGAN must be detuned"
    );
    assert_eq!(organ.line1_first_wave(), Waveform::Square);
    assert_eq!(organ.line2_first_wave(), Waveform::Square);
    assert!(organ.vibrato_depth() > 0, "RAVE ORGAN has vibrato");
    assert_ne!(organ, default_patch());
}

#[test]
fn every_takka_voice_compiles_to_a_ceazy_patch() {
    for name in takka_names() {
        let patch = takka_voice(name).expect("starter voice");
        assert_eq!(patch.name, name);
        let packed = patch.to_packed();
        assert_eq!(packed.0.len(), acid_core::ceazy::PATCH_LEN);
        let unpacked = CeazyPatch::from_packed(&packed);
        assert_eq!(
            unpacked.to_packed(),
            packed,
            "{name} does not survive the round-trip"
        );
        if name != "CEAZY INIT" {
            assert_ne!(patch, default_patch(), "{name} duplicates CEAZY INIT");
        }
    }
}

#[test]
fn takka_voices_span_the_ceazy_timbre_and_are_non_silent() {
    let mut line_selects = BTreeSet::new();
    let mut waveforms = BTreeSet::new();
    let mut modulations = BTreeSet::new();
    let mut vibrato_waves = BTreeSet::new();
    let mut octaves = BTreeSet::new();
    for name in takka_names() {
        let patch = takka_voice(name).unwrap();
        line_selects.insert(patch.line_select().index());
        for wave in [
            Some(patch.line1_first_wave()),
            patch.line1_second_wave(),
            Some(patch.line2_first_wave()),
            patch.line2_second_wave(),
        ]
        .into_iter()
        .flatten()
        {
            waveforms.insert(wave.index());
        }
        modulations.insert(patch.line1_modulation().index());
        vibrato_waves.insert(patch.vibrato_wave().index());
        octaves.insert(patch.octave());

        let mut machine = CeazyMachine::new(SR, Arc::new(patch));
        machine.note_on(60, 1.0);
        let mut out = vec![0.0f32; 9_600];
        machine.render(&mut out);
        assert!(
            out.iter().any(|sample| sample.abs() > 0.0),
            "{name} rendered silence"
        );
    }
    assert_eq!(line_selects.len(), LineSelect::ALL.len());
    assert_eq!(waveforms.len(), Waveform::ALL.len());
    assert_eq!(modulations.len(), Modulation::ALL.len());
    assert_eq!(vibrato_waves.len(), VibratoWave::ALL.len());
    assert_eq!(octaves, BTreeSet::from([-1, 0, 1]));
}

#[test]
fn the_starter_bank_states_its_original_provenance() {
    let source = include_str!("../src/ceazy_patches.rs");
    for needle in [
        "original data written for takka-acid",
        "SynthLib patch bytes",
        "Casio ROM or factory bytes",
        "CZ-101 preset #6",
        "ELEC. ORGAN",
    ] {
        assert!(
            source.contains(needle),
            "missing provenance phrase: {needle}"
        );
    }
}
