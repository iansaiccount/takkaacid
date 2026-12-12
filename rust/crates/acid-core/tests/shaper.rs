//! The console's `DRIVE` by ear's own terms: a waveshaper is judged by the harmonics it adds and the ones it does not.
//!
//! A symmetric clip makes odd harmonics only; an offset input makes the evens too, which is the difference between a grinder and
//! a valve. Every probe is a one-bin DFT of a steady tone, so the test asks the same question an ear does — what arrived.
//!
//! **The 303's own drive stage is a different effect** (`acid_core::drive`): it is one machine's dirt, mono, before the limiter.
//! This one is a console slot — a send and a return — so it has its own module and its own controls, and the two reuse the one
//! `soft_clip`.

use acid_core::shaper::Shaper;

const RATE: f32 = 48_000.0;

/// Energy at `hz` in `samples`, by a one-bin DFT: enough to say a harmonic arrived.
fn energy_at(samples: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, sample) in samples.iter().enumerate() {
        let phase = std::f32::consts::TAU * hz * i as f32 / RATE;
        re += sample * phase.cos();
        im -= sample * phase.sin();
    }
    (re * re + im * im).sqrt() / samples.len() as f32
}

/// The wet path of one setting, past the quarter second where the tone filter has settled.
fn drive_a_tone(drive: f32, tone: f32, bias: f32) -> Vec<f32> {
    let mut shape = Shaper::new(RATE);
    shape.set(true, drive, tone, bias);
    let input: Vec<f32> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    shape.process(&input, &mut l, &mut r);
    l[12_000..].to_vec()
}

#[test]
fn drive_brings_harmonics_and_none_does_not() {
    let clean = energy_at(&drive_a_tone(0.0, 1.0, 0.0), 3_000.0);
    let dirty = energy_at(&drive_a_tone(1.0, 1.0, 0.0), 3_000.0);
    assert!(
        dirty > clean * 4.0,
        "the third harmonic must arrive: {dirty} against {clean}"
    );
}

#[test]
fn bias_brings_the_even_harmonics() {
    // A symmetric clip makes odd harmonics only; BIAS offsets the input so the second arrives, which is what makes it sound
    // like a valve rather than a fuzz.
    let symmetric = energy_at(&drive_a_tone(1.0, 1.0, 0.0), 2_000.0);
    let asymmetric = energy_at(&drive_a_tone(1.0, 1.0, 1.0), 2_000.0);
    assert!(
        asymmetric > symmetric * 2.0,
        "BIAS is what adds the evens: {asymmetric} against {symmetric}"
    );
}

#[test]
fn tone_darkens_what_the_clip_made() {
    // `TONE` sits after the clip, so it is the only control that can take the fizz off without changing how hard it bites.
    let bright = energy_at(&drive_a_tone(1.0, 1.0, 0.0), 3_000.0);
    let dark = energy_at(&drive_a_tone(1.0, 0.0, 0.0), 3_000.0);
    assert!(
        bright > dark * 3.0,
        "TONE must darken the harmonics it is after: {bright} against {dark}"
    );
}

#[test]
fn full_drive_is_loud_and_finite() {
    // The bus may not carry a NaN: a waveshaper that runs away is a dead console, and this one is fed by a send at unity.
    let samples = drive_a_tone(1.0, 1.0, 1.0);
    assert!(
        samples
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() < 4.0),
        "the ceiling must hold"
    );
}

#[test]
fn a_bypassed_drive_is_exact_silence() {
    let mut shape = Shaper::new(RATE);
    shape.set(false, 1.0, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    shape.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}

#[test]
fn a_feeding_drive_is_not_silent_and_a_decayed_one_is() {
    // `is_silent` is what lets the mixer skip the call. A drive has no line, so "decayed" means its filters have settled to
    // nothing — which must happen, or a silent send would keep a slot awake for ever.
    let mut shape = Shaper::new(RATE);
    shape.set(true, 1.0, 0.5, 1.0);
    let input: Vec<f32> = (0..4_800)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    shape.process(&input, &mut l, &mut r);
    assert!(!shape.is_silent(), "the tone is being shaped");
    for _ in 0..40 {
        shape.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(shape.is_silent());
}

#[test]
fn both_sides_are_the_same_signal() {
    // The drive is a mix colour, not a widener: its input is one mono send and its output is that one signal. The width a
    // player hears from a drive is the pan and the other returns around it.
    let mut shape = Shaper::new(RATE);
    shape.set(true, 0.8, 0.5, 0.3);
    let input: Vec<f32> = (0..2_000)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.6)
        .collect();
    let (mut l, mut r) = (vec![0.0; 2_000], vec![0.0; 2_000]);
    shape.process(&input, &mut l, &mut r);
    assert!(
        l.iter().zip(&r).all(|(a, b)| a == b),
        "the two sides must be one signal"
    );
}

#[test]
fn the_bias_does_not_walk_the_output() {
    // The bias is a DC offset before the clip, so it must be taken back out after it: a return with a constant on it eats the
    // master's headroom and thumps when the slot is switched off.
    let samples = drive_a_tone(0.6, 1.0, 1.0);
    let mean: f32 = samples.iter().sum::<f32>() / samples.len() as f32;
    assert!(mean.abs() < 1e-3, "the bias left DC on the return: {mean}");
}
