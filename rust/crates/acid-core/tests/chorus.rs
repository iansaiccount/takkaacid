//! The chorus by ear's own terms: it is a *short modulated delay*, so the tests ask what a delay can be asked — is it silent when
//! off, do the two sides differ, does `DEPTH` actually move the lag, and does a tail decay to silence.
//!
//! Every probe is a sine, because a chorus is a pitch-modulation effect: its fingerprint is what it does to a steady tone.

use acid_core::chorus::Chorus;

const RATE: f32 = 48_000.0;

/// A 1 kHz sine at half scale: loud enough to correlate against, quiet enough to never clip a feedback path.
fn a_tone(samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect()
}

/// The wet path of one setting, both sides.
fn through(rate: f32, depth: f32) -> (Vec<f32>, Vec<f32>) {
    let mut chorus = Chorus::new(RATE);
    chorus.set(true, rate, depth, 1.0);
    let input = a_tone(24_000);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chorus.process(&input, &mut l, &mut r);
    (l, r)
}

/// Where the wet signal sits against the dry one, at `lag` samples: a fixed lag lines up, a moving one does not.
fn correlation_at(lag: usize) -> f32 {
    let (l, _) = through(0.4, 0.0);
    let input = a_tone(24_000);
    l.iter()
        .skip(lag)
        .zip(&input)
        .map(|(wet, dry)| wet * dry)
        .sum::<f32>()
        / (24_000 - lag) as f32
}

#[test]
fn a_bypassed_chorus_is_exact_silence() {
    let mut chorus = Chorus::new(RATE);
    chorus.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 1_024], vec![0.0; 1_024]);
    chorus.process(&vec![0.3f32; 1_024], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}

#[test]
fn the_two_sides_differ() {
    // The width is the reason to have a chorus: the strip's send is mono, and this is what comes back from it.
    let (l, r) = through(0.4, 0.6);
    let difference: f32 = l.iter().zip(&r).map(|(a, b)| (a - b).abs()).sum();
    assert!(
        difference > 1.0,
        "the two sides are one signal: {difference}"
    );
}

#[test]
fn depth_moves_the_lag_and_none_does_not() {
    // With DEPTH at zero the wet is a fixed short delay, so it correlates with the input at that lag; the more the lag moves,
    // the less it correlates. The lag probed is the chorus's own base, which is where zero depth puts it.
    let base = (RATE * acid_core::chorus::BASE_SECONDS) as usize;
    let fixed = correlation_at(base);
    let (l, _) = through(0.4, 1.0);
    let input = a_tone(24_000);
    let moving = l
        .iter()
        .skip(base)
        .zip(&input)
        .map(|(wet, dry)| wet * dry)
        .sum::<f32>()
        / (24_000 - base) as f32;
    assert!(
        fixed > moving.abs() * 1.5,
        "DEPTH must move the lag: {fixed} against {moving}"
    );
}

#[test]
fn a_feeding_chorus_is_not_silent_and_a_decayed_one_is() {
    // `is_silent` is what lets the mixer skip the call: it must be false while the line holds something and true once the line
    // has emptied, or a slot reports itself dead while it is still shifting pitch.
    let mut chorus = Chorus::new(RATE);
    chorus.set(true, 0.5, 0.5, 1.0);
    let input = a_tone(4_800);
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    chorus.process(&input, &mut l, &mut r);
    assert!(!chorus.is_silent(), "the line is holding a tone");
    for _ in 0..40 {
        chorus.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(chorus.is_silent());
}

#[test]
fn the_rate_knob_is_hertz_and_covers_the_drift_to_the_shimmer() {
    // `RATE` is hertz, not a division of the tempo — the delay owns the synced clock, and a chorus that followed it would be a
    // second thing to learn. The travel is logarithmic, so the slow end is a drift and the fast end a shimmer.
    let slow = acid_core::chorus::rate_hz(0.0);
    let fast = acid_core::chorus::rate_hz(1.0);
    assert!(
        (slow - acid_core::chorus::MIN_RATE_HZ).abs() < 1e-4,
        "{slow}"
    );
    assert!(
        (fast - acid_core::chorus::MAX_RATE_HZ).abs() < 1e-2,
        "{fast}"
    );
    let half = acid_core::chorus::rate_hz(0.5);
    assert!(
        acid_core::chorus::rate_hz(0.25) < half && half < acid_core::chorus::rate_hz(0.75),
        "the travel must climb"
    );
}
