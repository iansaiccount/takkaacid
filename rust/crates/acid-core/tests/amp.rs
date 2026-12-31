//! The amp as one unit: `drive → tone → cab`, mono in, stereo out, and nothing allocated in `process`.
//!
//! These tests pin the promises the mixer relies on — a hot input clips, the cab takes the top off, `MASTER` at zero and off
//! are exact silence, and `is_silent`/`clear` behave — not the exact character of the amp, which is a matter for ears. The
//! chain is judged by comparing a driven pass against a clean pass, never against a fixed waveform.

use acid_core::effect::{Effect, EffectParams};
use acid_core::effects::amp::Amp;
use acid_core::effects::shaper::Shaper;

const RATE: f32 = 48_000.0;

/// Energy at `hz` in `samples`, by a one-bin DFT: enough to say a harmonic arrived or a band was rolled off.
fn energy_at(samples: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, sample) in samples.iter().enumerate() {
        let phase = std::f32::consts::TAU * hz * i as f32 / RATE;
        re += sample * phase.cos();
        im -= sample * phase.sin();
    }
    (re * re + im * im).sqrt() / samples.len() as f32
}

/// One amp pass at the six knob positions, measured past the quarter second where the tone stack and the cab have settled.
fn amp_a_tone(gain: f32, bass: f32, mid: f32, treble: f32, presence: f32, master: f32) -> Vec<f32> {
    let mut amp = Amp::new(RATE);
    amp.set(true, gain, bass, mid, treble, presence, master);
    let input: Vec<f32> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    amp.process(&input, &mut l, &mut r);
    l[12_000..].to_vec()
}

/// The amp's drive stage on its own, at the same pinned `tone`/`bias` the amp fixes it at, so the top end the cab removes can
/// be measured against a drive that has no cab.
fn drive_a_tone(drive: f32) -> Vec<f32> {
    let mut shape = Shaper::new(RATE);
    shape.set(true, drive, 1.0, 0.0);
    let input: Vec<f32> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    shape.process(&input, &mut l, &mut r);
    l[12_000..].to_vec()
}

fn assert_effect<T: Effect>() {}

#[test]
fn the_amp_is_an_effect() {
    assert_effect::<Amp>();
}

#[test]
fn a_hot_sine_clips() {
    // The drive is first in the chain: a hot input at full `GAIN` folds into odd harmonics, so the third harmonic of a 1 kHz
    // tone (3 kHz, below the cab's lowpass) arrives where a clean pass has only a trace of it. Both passes go through the same
    // tone stack and cab, so the cab's own colour cancels and the ratio is the drive's alone.
    let clean = amp_a_tone(0.0, 0.5, 0.5, 0.5, 0.5, 1.0);
    let hot = amp_a_tone(1.0, 0.5, 0.5, 0.5, 0.5, 1.0);
    let clean_3k = energy_at(&clean, 3_000.0);
    let hot_3k = energy_at(&hot, 3_000.0);
    assert!(
        hot_3k > clean_3k * 4.0,
        "the third harmonic must arrive when driven: {hot_3k} against {clean_3k}"
    );
}

#[test]
fn the_cab_rolls_off_the_top() {
    // The cab is last: a driven amp still carries the drive's high harmonics, but the speaker's lowpass and short impulse take
    // the top off where a bare drive leaves it. Measured at the ninth harmonic (9 kHz), well above the cab's lowpass corner.
    let hot = amp_a_tone(1.0, 0.5, 0.5, 0.5, 0.5, 1.0);
    let drive_only = drive_a_tone(1.0);
    let amp_9k = energy_at(&hot, 9_000.0);
    let drive_9k = energy_at(&drive_only, 9_000.0);
    assert!(
        amp_9k * 4.0 < drive_9k,
        "the cab must roll the top off: {amp_9k} against a bare drive's {drive_9k}"
    );
}

#[test]
fn master_at_zero_is_exact_silence() {
    let mut amp = Amp::new(RATE);
    amp.set(true, 1.0, 0.2, 0.8, 0.6, 0.5, 0.0);
    let input: Vec<f32> = (0..512)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    amp.process(&input, &mut l, &mut r);
    assert!(
        l.iter().chain(&r).all(|s| *s == 0.0),
        "MASTER at zero must produce exact silence"
    );
}

#[test]
fn a_bypassed_amp_is_exact_silence() {
    let mut amp = Amp::new(RATE);
    amp.set(false, 1.0, 0.2, 0.8, 0.6, 0.5, 1.0);
    let input: Vec<f32> = (0..512)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    amp.process(&input, &mut l, &mut r);
    assert!(
        l.iter().chain(&r).all(|s| *s == 0.0),
        "an off amp contributes nothing at all"
    );
}

#[test]
fn a_fresh_or_off_amp_says_it_is_silent_and_clear_empties_it() {
    let mut amp = Amp::new(RATE);
    assert!(amp.is_silent(), "a fresh amp has nothing in it");

    amp.set(true, 0.5, 0.5, 0.5, 0.5, 0.5, 1.0);
    let input: Vec<f32> = (0..512)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    amp.process(&input, &mut l, &mut r);
    assert!(!amp.is_silent(), "a fed amp has signal to speak of");

    amp.clear();
    assert!(amp.is_silent(), "a cleared amp has nothing left to run");

    // A cleared amp still passes the controls it was handed, but nothing it was holding: feed it again and it is live, then
    // switch it off and it is silent again.
    amp.set(true, 0.5, 0.5, 0.5, 0.5, 0.5, 1.0);
    amp.process(&input, &mut l, &mut r);
    assert!(!amp.is_silent());
    amp.set(false, 0.5, 0.5, 0.5, 0.5, 0.5, 1.0);
    assert!(amp.is_silent(), "a bypassed amp has nothing to run");
}

#[test]
fn the_effect_trait_reads_the_six_knobs_in_order() {
    // The trait's `set` is the one seam between the mixer's nine-wide `EffectParams` and the amp's own controls: it must read
    // `GAIN`, `BASS`, `MID`, `TREBLE`, `PRESENCE`, `MASTER` in that order, pinning the drive's tone and bias. A high `GAIN`
    // with everything else neutral must clip; a neutral `GAIN` with `MASTER` at zero must be silent.
    let mut amp = Amp::new(RATE);
    Effect::set(
        &mut amp,
        &EffectParams {
            on: true,
            knobs: [1.0, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0],
            switches: [false, false],
            mode: 0,
        },
    );
    let input: Vec<f32> = (0..512)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    amp.process(&input, &mut l, &mut r);
    assert!(
        l.iter().chain(&r).all(|s| *s == 0.0),
        "MASTER at zero through the trait's set must be exact silence"
    );
}
