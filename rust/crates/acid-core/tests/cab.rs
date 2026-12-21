//! The amp's `CAB` on its own: a 64-tap speaker impulse that is DC-blocked, and a `PRESENCE` shelf that is flat at the
//! centre.
//!
//! These tests pin the promises the mixer relies on — off is exact silence, a constant settles to zero, the centre passes a
//! mid frequency at about unity, `MASTER` at zero is exact silence, and a dead cab says so — not the exact character of the
//! speaker, which is a matter for ears.

use acid_core::cab::{Cab, FIR_LEN};

const RATE: f32 = 48_000.0;

/// How many samples of settling `through` gives the cab before it measures: the FIR is 64 taps and the biquads settle within
/// a few of their own periods, so a quarter second is comfortably past the transient.
const SETTLE: usize = 12_000;

/// The window `through` measures, in samples: a whole number of periods of the mid frequency below (1 kHz is 48 samples at
/// 48 kHz), so the buffer is continuous end to end.
const WINDOW: usize = 4_800;

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// A sine at `hz` through the cab, measured after it has settled.
fn through(cab: &mut Cab, hz: f32) -> f32 {
    let mut block: Vec<f32> = (0..SETTLE + WINDOW)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / RATE).sin() * 0.5)
        .collect();
    cab.process(&mut block);
    rms(&block[SETTLE..])
}

#[test]
fn the_impulse_is_sixty_four_taps() {
    // The tap count is part of the cab's contract: a fixed windowed speaker impulse, not a full IR.
    assert_eq!(FIR_LEN, 64);
}

#[test]
fn a_constant_input_settles_to_zero() {
    // A zero-mean impulse has a zero at DC, so a constant in — a bias, a DC offset — must not reach the master's headroom.
    let mut cab = Cab::new(RATE);
    cab.set(true, 0.5, 1.0);
    let mut block = vec![0.25f32; 4_096];
    cab.process(&mut block);
    let worst = block[512..].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        worst < 1e-3,
        "a constant in must settle to zero, got {worst}"
    );
}

#[test]
fn centred_presence_passes_a_mid_frequency_at_about_unity() {
    // `PRESENCE` at the centre (0.5) is a flat shelf, and the impulse is normalised so a mid-frequency sine comes out at
    // about the level it went in — within ±3 dB, the point of the normalisation.
    let mut cab = Cab::new(RATE);
    cab.set(true, 0.5, 1.0);
    let out = through(&mut cab, 1_000.0);
    let input = 0.5 / std::f32::consts::SQRT_2; // RMS of a 0.5-amplitude sine
    let db = 20.0 * (out / input).log10();
    assert!(
        db.abs() < 3.0,
        "the centre must pass about unity, got {db} dB"
    );
}

#[test]
fn master_at_zero_is_exact_silence() {
    let mut cab = Cab::new(RATE);
    cab.set(true, 0.5, 0.0);
    let mut block = vec![0.5f32; 512];
    cab.process(&mut block);
    assert!(
        block.iter().all(|s| *s == 0.0),
        "MASTER at zero must produce exact zero"
    );
}

#[test]
fn a_bypassed_cab_is_exact_silence() {
    let mut cab = Cab::new(RATE);
    cab.set(false, 0.5, 1.0);
    let mut block = vec![0.5f32; 512];
    cab.process(&mut block);
    assert!(
        block.iter().all(|s| *s == 0.0),
        "an off cab contributes nothing at all"
    );
}

#[test]
fn a_fresh_or_off_cab_says_it_is_silent() {
    let mut cab = Cab::new(RATE);
    assert!(cab.is_silent(), "a fresh cab has nothing in it");

    cab.set(true, 0.5, 1.0);
    let block: Vec<f32> = (0..512)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let mut out = block.clone();
    cab.process(&mut out);
    assert!(!cab.is_silent(), "a fed cab has signal to speak of");

    cab.set(false, 0.5, 1.0);
    assert!(cab.is_silent(), "a bypassed cab has nothing to run");
}
