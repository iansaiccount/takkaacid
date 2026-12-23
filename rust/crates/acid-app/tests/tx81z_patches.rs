use acid_app::tx81z_patches::{
    TX81Z_COUNT, takka_first, takka_first_name, takka_names, takka_voice,
};
use acid_core::tx81z::{
    Tx81zPatch, Tx81zVoiceCore, Tx81zWave, default_patch, encode_bank, parse_sysex,
};
use std::collections::BTreeSet;

#[test]
fn the_takka_bank_has_thirty_two_unique_ascii_voices_starting_with_tx81z_init() {
    let names = takka_names();
    assert_eq!(names.len(), TX81Z_COUNT);
    assert_eq!(TX81Z_COUNT, 32);
    assert_eq!(takka_first_name(), "TX81Z INIT");
    assert_eq!(names[0], "TX81Z INIT");
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "voice names must be unique");
    for name in names {
        assert!(!name.is_empty());
        assert!(name.len() <= 10, "{name} exceeds the 10-char VMEM name");
        assert!(name.bytes().all(|b| (0x20..=0x7e).contains(&b)));
    }
}

#[test]
fn the_first_voice_is_the_engine_init_patch() {
    assert_eq!(*takka_first(), default_patch());
    assert_eq!(takka_voice("TX81Z INIT"), Some(default_patch()));
    assert_eq!(takka_first().name, "TX81Z INIT");
}

#[test]
fn every_takka_voice_packs_and_unpacks_identically() {
    for name in takka_names() {
        let patch = takka_voice(name).expect("starter voice");
        assert_eq!(patch.name, name);
        let packed = patch.to_packed();
        assert_eq!(
            Tx81zPatch::from_packed(&packed),
            patch,
            "{name} does not survive the VMEM round-trip"
        );
    }
}

#[test]
fn takka_voices_span_the_tx81z_timbre_and_are_non_silent() {
    let mut algorithms = BTreeSet::new();
    let mut waveforms = BTreeSet::new();
    let mut feedbacks = BTreeSet::new();
    for name in takka_names() {
        let patch = takka_voice(name).unwrap();
        algorithms.insert(patch.algorithm);
        feedbacks.insert(patch.feedback);
        for op in &patch.operators {
            waveforms.insert(op.waveform.index());
            assert!(op.output_level <= 99, "{name} operator level out of range");
            assert!(op.ratio_coarse <= 63, "{name} coarse out of range");
            assert!(op.freq_fine <= 15, "{name} fine out of range");
            assert!(op.detune <= 6, "{name} detune out of range");
            assert!(op.eg_level <= 15, "{name} EG level out of range");
            assert!(op.eg_shift <= 3, "{name} EG shift out of range");
            for (rate, max) in op.eg_rates.iter().zip([31, 31, 31, 15]) {
                assert!(*rate <= max, "{name} EG rate out of range");
            }
        }
        let mut core = Tx81zVoiceCore::new(44_100.0);
        core.set_patch(&patch);
        core.note_on(60, 100);
        let mut out = vec![0i32; 4096];
        core.render_raw(&mut out);
        assert!(
            out.iter().any(|&sample| sample != 0),
            "{name} rendered silence"
        );
    }
    assert_eq!(algorithms.len(), 8, "expected all eight algorithms");
    assert_eq!(
        waveforms.len(),
        Tx81zWave::ALL.len(),
        "expected all eight waveforms"
    );
    assert!(feedbacks.len() >= 6, "expected a spread of feedback");
}

#[test]
fn the_self_authored_bank_survives_a_vmem_bank_round_trip() {
    let mut voices = [acid_core::tx81z::PackedTx81zVoice::default(); 32];
    for (slot, name) in takka_names().into_iter().enumerate() {
        voices[slot] = takka_voice(name).unwrap().to_packed();
    }
    let encoded = encode_bank(&voices);
    let parsed = parse_sysex(&encoded).expect("the bank encodes to a valid VMEM dump");
    assert_eq!(parsed.voices, voices);
    let names: Vec<String> = parsed
        .voices
        .iter()
        .map(|voice| Tx81zPatch::from_packed(voice).name)
        .collect();
    assert_eq!(names, takka_names());
}
