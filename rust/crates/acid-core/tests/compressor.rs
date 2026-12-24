//! The console's `COMPRESSOR`: a peak detector, a hard-knee curve, and optionally a key input instead of the signal — so one strip can
//! duck another.
//!
//! The numbers here are the design's: `THRESH` at the left is 0 dBFS (nothing reaches it) and at the right −48 dBFS; `RATIO` is 1:1…20:1
//! logarithmically; `RELEASE` 30 ms…1 s; the attack is 5 ms (`FAST`) or 35 ms (`SLOW`). Every test drives the engine directly, with no
//! mixer, because the curve is what is being measured.

use acid_core::compressor::{Compressor, MAX_MAKEUP_DB, MIN_MAKEUP_DB};

const RATE: f32 = 48_000.0;
const BLOCK: usize = 512;

/// A block of a 440 Hz sine at `level` — the material every test here compresses.
fn tone(level: f32) -> Vec<f32> {
    (0..BLOCK)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / RATE).sin() * level)
        .collect()
}

/// A compressor with the slot's first three knobs, its attack switch and unity makeup already set.
fn compressor(thresh: f32, ratio: f32, release: f32, fast: bool) -> Compressor {
    let mut compressor = Compressor::new(RATE);
    compressor.set(true, thresh, ratio, release, fast, 0.0);
    compressor
}

/// One block through the left channel, with an optional key.
fn render(compressor: &mut Compressor, input: &[f32], key: &[f32]) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    compressor.process(input, key, &mut l, &mut r);
    assert_eq!(l, r, "a compressor is one signal on both sides");
    l
}

/// Eight blocks, returning the last: the detector has charged, so what comes back is the settled curve and not the attack.
fn settled(compressor: &mut Compressor, input: &[f32], key: &[f32]) -> Vec<f32> {
    let mut out = Vec::new();
    for _ in 0..8 {
        out = render(compressor, input, key);
    }
    out
}

fn peak(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn below_the_threshold_it_is_a_wire() {
    // `THRESH` at the **left** is 0 dBFS: nothing a 0.25 tone does can reach it, so the gain never moves.
    let mut compressor = compressor(0.0, 0.5, 0.5, false);
    assert!(
        (compressor.gain() - 1.0).abs() < 1e-6,
        "an untouched comp is a wire"
    );
    let out = settled(&mut compressor, &tone(0.25), &[]);
    assert!(
        (peak(&out) - 0.25).abs() < 1e-3,
        "the block must come back as it went in: {}",
        peak(&out)
    );
    assert!((compressor.gain() - 1.0).abs() < 1e-6);
}

#[test]
fn above_the_threshold_it_falls_by_the_ratio() {
    // A 0.6 tone against a threshold a third of the way up: well over, so it comes out quieter — and it still comes out.
    let mut compressor = compressor(0.6, 0.5, 0.2, true);
    let out = settled(&mut compressor, &tone(0.6), &[]);
    assert!(peak(&out) < 0.6 * 0.75, "it must compress: {}", peak(&out));
    assert!(
        peak(&out) > 0.6 * 0.02,
        "and it must not mute: {}",
        peak(&out)
    );
}

#[test]
fn a_long_release_recovers_later_than_a_short_one() {
    // Charge the detector with a loud block, then feed a near-silent one and read where the gain has got to: the long release is
    // still holding the gain down, the short one has let go.
    let recovery = |release: f32| -> f32 {
        let mut compressor = compressor(0.5, 0.9, release, true);
        for _ in 0..8 {
            render(&mut compressor, &tone(0.9), &[]);
        }
        render(&mut compressor, &tone(0.001), &[]);
        compressor.gain()
    };
    let long = recovery(0.95);
    let short = recovery(0.05);
    assert!(
        long < short,
        "the long release must still be holding it: {long} against {short}"
    );
}

#[test]
fn fast_attack_catches_what_slow_lets_through() {
    // A two-millisecond burst: the 5 ms attack has already moved, the 35 ms one has barely started.
    let after_a_burst = |fast: bool| -> f32 {
        let mut compressor = compressor(0.5, 0.9, 0.5, fast);
        let burst: Vec<f32> = tone(0.9).into_iter().take(96).collect();
        render(&mut compressor, &burst, &[]);
        compressor.gain()
    };
    let fast = after_a_burst(true);
    let slow = after_a_burst(false);
    assert!(
        fast < slow,
        "the fast attack must be the one that has caught it: {fast} against {slow}"
    );
}

#[test]
fn the_key_ducks_an_input_the_detector_never_hears() {
    // The signal is below the threshold and would not compress at all; the key is loud. With the key the output is quieter —
    // the sidechain is a real second input and not a label.
    let input = tone(0.02);
    let mut own = compressor(0.6, 0.6, 0.2, true);
    let mut keyed = compressor(0.6, 0.6, 0.2, true);
    let plain = settled(&mut own, &input, &[]);
    let ducked = settled(&mut keyed, &input, &tone(0.9));
    assert!(
        peak(&ducked) < peak(&plain) * 0.5,
        "the key must duck it: {} against {}",
        peak(&ducked),
        peak(&plain)
    );
}

#[test]
fn an_idle_compressor_says_it_is_silent() {
    // Nothing has been through it, and it holds no tail: a send's return is skipped until it is fed.
    let mut compressor = compressor(0.5, 0.5, 0.5, false);
    assert!(
        compressor.is_silent(),
        "a fresh compressor has nothing to say"
    );
    for _ in 0..8 {
        render(&mut compressor, &tone(0.9), &[]);
    }
    assert!(
        !compressor.is_silent(),
        "a fed compressor is not silent — the mixer must keep running it"
    );
    for _ in 0..8 {
        render(&mut compressor, &vec![0.0; BLOCK], &[]);
    }
    assert!(
        compressor.is_silent(),
        "and silence in makes silence out, which it must be allowed to say"
    );
}

#[test]
fn clear_forgets_the_detector() {
    let mut compressor = compressor(0.5, 0.8, 0.2, true);
    settled(&mut compressor, &tone(0.9), &[]);
    assert!(compressor.gain() < 0.5, "it was working before the clear");
    compressor.clear();
    assert!((compressor.gain() - 1.0).abs() < 1e-6);
}

#[test]
fn makeup_at_the_right_is_twenty_four_decibels_above_unity() {
    // The same compressed tone with `MAKEUP` at the left and at the right: `0.0` is unity and `1.0` is +24 dB, a factor of
    // `10^(24/20)`. The compression gain is the same both times — makeup is a multiply after the curve, not a different curve.
    let input = tone(0.6);
    let mut unity = compressor(0.6, 0.5, 0.2, true);
    let mut boosted = Compressor::new(RATE);
    boosted.set(true, 0.6, 0.5, 0.2, true, 1.0);
    let plain = peak(&settled(&mut unity, &input, &[]));
    let loud = peak(&settled(&mut boosted, &input, &[]));
    let expected = 10f32.powf((MAX_MAKEUP_DB - MIN_MAKEUP_DB) / 20.0);
    let ratio = loud / plain;
    assert!(
        (ratio / expected - 1.0).abs() < 0.01,
        "makeup at the right should be +24 dB: ratio {ratio} against {expected}"
    );
    assert!(
        (unity.gain() - boosted.gain()).abs() < 1e-6,
        "the compression gain is untouched by makeup: {} against {}",
        unity.gain(),
        boosted.gain()
    );
}

#[test]
fn makeup_at_the_left_leaves_a_constant_input_unchanged() {
    // `0.0` is unity: a level well below the threshold passes through a settled detector exactly as it went in.
    let input = vec![0.25; BLOCK];
    let mut compressor = compressor(0.0, 0.5, 0.5, false);
    let out = settled(&mut compressor, &input, &[]);
    assert!(
        out.iter().all(|sample| (sample - 0.25).abs() < 1e-6),
        "unity makeup must leave the input unchanged: {:?}",
        peak(&out)
    );
}

#[test]
fn every_knob_at_its_ends_is_finite() {
    for thresh in [0.0, 1.0] {
        for ratio in [0.0, 1.0] {
            for release in [0.0, 1.0] {
                let mut compressor = compressor(thresh, ratio, release, true);
                let out = settled(&mut compressor, &tone(1.0), &[]);
                assert!(
                    out.iter().all(|sample| sample.is_finite()),
                    "a knob at its end left a number that is not: {thresh} {ratio} {release}"
                );
                assert!(
                    out.iter().all(|sample| sample.abs() <= 1.0),
                    "a compressor only ever turns things down: {thresh} {ratio} {release}"
                );
            }
        }
    }
}
