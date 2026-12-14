//! A `Voice` is fed by one of two sources: the 303's `Oscillator`, or a sample reader.
//!
//! The sample arm is pitched by the note against the file's root, and it sits behind exactly the tone stage the oscillator
//! sits behind — same filter, same envelope, same glide — because the sampler's whole premise is that its tone is the 303's.
//! The third test is the refactor's own guard: the oscillator arm must still render the bytes it rendered before [`Source`]
//! existed.

use std::sync::Arc;

use acid_core::analysis::{dominant_hz, peak};
use acid_core::sampler::Region;
use acid_core::sequencer::Performer;
use acid_core::voice::Voice;

/// A sine at `hz`, `seconds` long, at `sample_rate` — the "sampled" file these tests read.
fn sine(hz: f32, sample_rate: f32, seconds: f32) -> Vec<f32> {
    let n = (sample_rate * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * hz * i as f32 / sample_rate).sin())
        .collect()
}

/// The tone stage is not what these tests are about: park the filter wide open and still, so what comes out is the file.
fn open_the_filter(voice: &mut Voice) {
    voice.set_cutoff_knob(1.0);
    voice.set_env_mod_knob(0.0);
}

#[test]
fn a_sample_voice_plays_the_note_its_root_is_tuned_to() {
    let sample_rate = 48_000.0;
    // A 1 kHz sine, its root at A4: a note at A4 reads the file at its own speed and the output is the file's pitch.
    let sample: Arc<[f32]> = sine(1_000.0, sample_rate, 1.0).into();
    let region = Region::whole(sample.len());
    let mut voice = Voice::sample(sample_rate, Arc::clone(&sample), 440.0, region);
    open_the_filter(&mut voice);
    voice.note_on(440.0, false);

    let mut buf = vec![0.0f32; 12_000];
    voice.render(&mut buf);
    assert!(voice.level() > 0.0, "the note never sounded");

    let got = dominant_hz(&buf[8_000..], sample_rate);
    assert!(
        (got - 1_000.0).abs() < 20.0,
        "expected the file's 1000 Hz at unity ratio, got {got}"
    );
}

#[test]
fn a_sample_voice_is_pitched_by_the_note_against_its_root() {
    let sample_rate = 48_000.0;
    let sample: Arc<[f32]> = sine(500.0, sample_rate, 2.0).into();
    let region = Region::whole(sample.len());
    let mut voice = Voice::sample(sample_rate, Arc::clone(&sample), 440.0, region);
    open_the_filter(&mut voice);
    // An octave above the root: twice the file's speed, twice its pitch.
    voice.note_on(880.0, false);

    let mut buf = vec![0.0f32; 12_000];
    voice.render(&mut buf);
    let got = dominant_hz(&buf[8_000..], sample_rate);
    assert!(
        (got - 1_000.0).abs() < 20.0,
        "an octave above the root should double the pitch to 1000 Hz, got {got}"
    );
}

#[test]
fn a_sample_voice_glides_between_notes() {
    let sample_rate = 48_000.0;
    // 500 Hz at a root of A4: A4 sounds at 500 Hz, an octave up at 1000 Hz.
    let sample: Arc<[f32]> = sine(500.0, sample_rate, 2.0).into();
    let region = Region::whole(sample.len());
    let mut voice = Voice::sample(sample_rate, Arc::clone(&sample), 440.0, region);
    open_the_filter(&mut voice);
    voice.note_on(440.0, false);
    voice.render(&mut vec![0.0f32; 4_800]);

    // SLIDE: the ratio follows the glide, so the pitch sweeps rather than jumping.
    voice.glide_to(880.0);
    let mut buf = vec![0.0f32; 12_000];
    voice.render(&mut buf);

    let windows: Vec<f32> = buf
        .chunks(3_000)
        .map(|w| dominant_hz(w, sample_rate))
        .collect();
    for pair in windows.windows(2) {
        assert!(
            pair[1] > pair[0],
            "the glide should rise at every window: {windows:?}"
        );
    }
    let late = *windows.last().expect("four windows");
    assert!(
        (late - 1_000.0).abs() < 30.0,
        "the glide should arrive an octave up, got {late} from {windows:?}"
    );
}

#[test]
fn a_sample_voice_dies_away_past_the_end_of_its_file() {
    let sample_rate = 48_000.0;
    // A tenth of a second of file, then nothing: past its end the reader contributes silence, not the last sample again.
    let sample: Arc<[f32]> = sine(500.0, sample_rate, 0.1).into();
    let region = Region::whole(sample.len());
    let mut voice = Voice::sample(sample_rate, Arc::clone(&sample), 440.0, region);
    open_the_filter(&mut voice);
    // No resonance, so what is left after the file ends is the filter's own decay and not a ringing that is the tone's
    // business rather than the reader's.
    voice.set_resonance_knob(0.0);
    voice.set_decay_knob(1.0); // a long note, so what is measured is the file running out and not the envelope
    voice.note_on(440.0, false);

    voice.render(&mut vec![0.0f32; 4_800]);
    let mut buf = vec![0.0f32; 4_800];
    voice.render(&mut buf);
    // The file ran out 4,800 samples ago. What is left is the filter's tail, which decays rather than holding the last
    // sample of the file — a held sample is a click, a decay is a note ending.
    let settled = peak(&buf[2_400..]);
    assert!(
        settled < 1e-4,
        "past the end of the file the voice should have died away, peaked at {settled}"
    );
}

#[test]
fn an_oscillator_voice_is_the_303_still() {
    // Captured from the build before `Voice` gained a source: the first 64 samples of a plain 55 Hz note at 48 kHz,
    // accent off, as bit patterns so not one bit of the 303's rendering can move unnoticed.
    const EXPECTED_BITS: [u32; 64] = [
        0xb196d8f2, 0xb3ae37e4, 0xb5182db0, 0xb622a1f3, 0xb7007c43, 0xb7a5c3b9, 0xb8392410,
        0xb8b9bc66, 0xb92b84ee, 0xb9944cda, 0xb9f311d8, 0xba3e87f9, 0xba8fd6f2, 0xbad24bc6,
        0xbb157d2a, 0xbb4f5fe6, 0xbb8cbd89, 0xbbbb5995, 0xbbf50d45, 0xbc1db93b, 0xbc4815fb,
        0xbc7a6e1c, 0xbc9ac69f, 0xbcbd19a3, 0xbce486c4, 0xbd08abd6, 0xbd21e282, 0xbd3df92d,
        0xbd5cf4ed, 0xbd7ecc0e, 0xbd91b206, 0xbda547d6, 0xbdba06bf, 0xbdcfc33a, 0xbde6469f,
        0xbdfd4f0e, 0xbe0a47d8, 0xbe15d8b3, 0xbe212a11, 0xbe2c0839, 0xbe363d06, 0xbe3f914e,
        0xbe47cec0, 0xbe4ec1e1, 0xbe543c78, 0xbe581809, 0xbe5a3879, 0xbe5a8ea7, 0xbe5935c1,
        0xbe5668a0, 0xbe52618e, 0xbe4d6130, 0xbe47ac83, 0xbe418a6f, 0xbe3b419b, 0xbe35163b,
        0xbe2f4830, 0xbe2a1149, 0xbe25a3e2, 0xbe2229c6, 0xbe1fc361, 0xbe1e874f, 0xbe1e8234,
        0xbe1fb6ef,
    ];

    let mut voice = Voice::oscillator(48_000.0);
    voice.note_on(55.0, false);
    let mut buf = vec![0.0f32; 64];
    voice.render(&mut buf);
    let got: Vec<u32> = buf.iter().map(|s| s.to_bits()).collect();
    assert_eq!(got, EXPECTED_BITS);
}
