//! The phaser by ear's own terms: a swept notch is heard as movement, so the tests ask what moves.
//!
//! A four-stage allpass chain summed with its own input cancels at the frequencies where the chain's phase turns 180° — notches.
//! Sweep the chain's corner and the notches sweep with it; that is the whole effect, and it is measured the way an ear hears it:
//! the level of one steady tone rising and falling over an LFO cycle.

use acid_core::phaser::Phaser;

const RATE: f32 = 48_000.0;

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// The wet's loudest window over its quietest across one LFO cycle: a sweeping notch makes the level rise and fall, and a
/// stationary filter would give 1.0.
fn sweep_ratio_at(rate: f32, depth: f32, feedback: f32) -> f32 {
    let mut phaser = Phaser::new(RATE);
    phaser.set(true, rate, depth, feedback);
    let input: Vec<f32> = (0..48_000)
        .map(|i| (std::f32::consts::TAU * 800.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    phaser.process(&input, &mut l, &mut r);
    // A window shorter than the fastest LFO's own period, or the average hides the sweep: at `RATE`'s top the corner moves a
    // whole cycle in 6 000 samples, so a tenth-of-a-second window would average the notch away and every setting would look
    // stationary.
    let window = 480;
    let levels: Vec<f32> = l[window..].chunks(window).map(rms).collect();
    let high = levels.iter().cloned().fold(0.0f32, f32::max);
    let low = levels.iter().cloned().fold(f32::MAX, f32::min);
    high / low.max(1e-9)
}

fn sweep_ratio(rate: f32, depth: f32) -> f32 {
    sweep_ratio_at(rate, depth, 0.5)
}

#[test]
fn the_sweep_moves_a_notch() {
    assert!(
        sweep_ratio(2.0, 0.8) > 2.0,
        "a phaser must sweep: {}",
        sweep_ratio(2.0, 0.8)
    );
}

#[test]
fn depth_opens_the_sweep_and_none_closes_it() {
    let closed = sweep_ratio(2.0, 0.0);
    let open = sweep_ratio(2.0, 1.0);
    assert!(
        open > closed * 1.5,
        "DEPTH is the sweep's reach: {open} against {closed}"
    );
}

#[test]
fn feedback_deepens_the_notch() {
    // The feedback path is what makes a phaser whistle instead of swoosh: it sharpens the notches it passes through, so the
    // same sweep has a louder top and a quieter bottom.
    let plain = sweep_ratio_at(2.0, 0.8, 0.0);
    let resonant = sweep_ratio_at(2.0, 0.8, 0.9);
    assert!(
        resonant > plain * 1.2,
        "FDBK must sharpen the notches: {resonant} against {plain}"
    );
}

#[test]
fn the_two_sides_differ() {
    // A mono send comes back wide because the two sweeps are a quarter cycle apart, exactly as the chorus's two taps are.
    let mut phaser = Phaser::new(RATE);
    phaser.set(true, 0.5, 1.0, 0.5);
    let input: Vec<f32> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 800.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    phaser.process(&input, &mut l, &mut r);
    let difference: f32 = l.iter().zip(&r).map(|(a, b)| (a - b).abs()).sum();
    assert!(
        difference > 1.0,
        "the two sides are one signal: {difference}"
    );
}

#[test]
fn a_bypassed_phaser_is_exact_silence() {
    let mut phaser = Phaser::new(RATE);
    phaser.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    phaser.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    phaser.set(true, 0.5, 0.5, 0.5);
    phaser.clear();
    for _ in 0..40 {
        phaser.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(phaser.is_silent());
}

#[test]
fn a_feeding_phaser_is_not_silent() {
    // `is_silent` is what lets the mixer skip the call, so it must not report a dead return while the sweep is still moving.
    let mut phaser = Phaser::new(RATE);
    phaser.set(true, 0.5, 0.6, 0.4);
    let input: Vec<f32> = (0..4_800)
        .map(|i| (std::f32::consts::TAU * 800.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    phaser.process(&input, &mut l, &mut r);
    assert!(!phaser.is_silent());
}

#[test]
fn the_output_stays_bounded_with_the_feedback_open() {
    // The loop gain is a fraction of an allpass's own unity, so it can never run away however the three knobs are set: a
    // console whose return can explode is a console that is off.
    let mut phaser = Phaser::new(RATE);
    phaser.set(true, 1.0, 1.0, 1.0);
    let input: Vec<f32> = (0..96_000)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.9)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    phaser.process(&input, &mut l, &mut r);
    assert!(
        l.iter()
            .chain(&r)
            .all(|sample| sample.is_finite() && sample.abs() < 4.0),
        "the feedback must not run away"
    );
}
