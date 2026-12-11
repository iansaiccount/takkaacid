//! The three-band console EQ on its own: three RBJ bands, and a wire when every band is at the centre.
//!
//! The test that matters most is `three_bands_at_the_centre_are_bit_identical`: `assert_eq!` and not a tolerance, because
//! the default console has to be the sound phase 10 left behind and a flat EQ that rounds is a flat EQ that is not flat.

use acid_core::eq::{Eq, HIGH_HZ, LOW_HZ, MAX_DB, MID_HZ, gain_db};

const RATE: f32 = 48_000.0;

/// How many windows of settling `through` gives a band before it measures. ±[`MAX_DB`] at
/// `MAX_STEP_DB_PER_BLOCK` a block needs ten, so twelve is the rail with an edge.
const SETTLE: usize = 12;

/// The window `through` measures, in samples: fifty milliseconds at 48 kHz, and a whole number of periods of every
/// frequency these tests use.
const WINDOW: usize = 2_400;

fn noise(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (i as f32 * 12_989.123).sin() * 0.5)
        .collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// A sine at `hz` through the EQ, measured after it has settled.
///
/// The bands slew — that is the whole point of `MAX_STEP_DB_PER_BLOCK` — so a knob at a rail is about a hundred
/// milliseconds arriving, and a measurement taken halfway would be of a band that is not at its knob.
///
/// One long sine, run once: every frequency the tests ask for divides [`WINDOW`] exactly (120 Hz is 400 samples of 48 kHz,
/// 1 kHz is 48), so the buffer is continuous end to end. Replaying a buffer through the filter would feed it its own
/// output, and a low shelf's 5.6× at the bottom would compound pass by pass — a filter measured that way diverges, and it
/// is the measurement that would be wrong.
fn through(mut eq: Eq, knobs: [f32; 3], hz: f32) -> f32 {
    eq.set(true, knobs);
    let mut block: Vec<f32> = (0..SETTLE * WINDOW + WINDOW)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / RATE).sin() * 0.5)
        .collect();
    eq.process(&mut block);
    rms(&block[SETTLE * WINDOW..])
}

#[test]
fn three_bands_at_the_centre_are_bit_identical() {
    let input = noise(2_048);
    let mut eq = Eq::new(RATE);
    eq.set(true, [0.5, 0.5, 0.5]);
    let mut out = input.clone();
    eq.process(&mut out);
    assert_eq!(out, input, "a flat EQ must be the wire it sits in");
}

#[test]
fn each_band_moves_its_own_frequency_and_leaves_the_others() {
    let flat = [0.5, 0.5, 0.5];
    let mut low = flat;
    low[0] = 1.0;
    assert!(
        through(Eq::new(RATE), low, LOW_HZ) > through(Eq::new(RATE), flat, LOW_HZ) * 2.0,
        "+15 dB is about 5.6x at the shelf's own corner"
    );
    let leak = through(Eq::new(RATE), low, HIGH_HZ) / through(Eq::new(RATE), flat, HIGH_HZ);
    assert!(
        leak < 1.1,
        "the low shelf moved the top of the range by {leak}"
    );

    let mut mid = flat;
    mid[1] = 1.0;
    assert!(through(Eq::new(RATE), mid, MID_HZ) > through(Eq::new(RATE), flat, MID_HZ) * 2.0);
    assert!(through(Eq::new(RATE), mid, LOW_HZ).abs() / through(Eq::new(RATE), flat, LOW_HZ) < 1.1);

    let mut high = flat;
    high[2] = 1.0;
    assert!(through(Eq::new(RATE), high, HIGH_HZ) > through(Eq::new(RATE), flat, HIGH_HZ) * 2.0);
}

#[test]
fn a_band_turned_off_is_the_wire_again() {
    let input = noise(1_024);
    let mut eq = Eq::new(RATE);
    eq.set(true, [1.0, 1.0, 1.0]);
    let mut warm = input.clone();
    eq.process(&mut warm);
    eq.set(false, [0.5, 0.5, 0.5]);
    let mut out = input.clone();
    eq.process(&mut out);
    assert_eq!(out, input, "ON off is bypass, not a very small EQ");
}

#[test]
fn a_full_sweep_never_steps_the_output() {
    // The knob moves from flat to +15 dB in one block: the coefficients may not jump, so the output may not either.
    let mut eq = Eq::new(RATE);
    eq.set(true, [0.5, 0.5, 0.5]);
    let mut previous = 0.0f32;
    let mut biggest = 0.0f32;
    // One continuous sine across the whole sweep: a fresh waveform in every block would measure the phase jump at each
    // block boundary, which is the test's own arithmetic and not the EQ's.
    for block in 0..12 {
        let mut samples: Vec<f32> = (0..512)
            .map(|i| {
                let n = (block * 512 + i) as f32;
                (std::f32::consts::TAU * 1_000.0 * n / RATE).sin() * 0.5
            })
            .collect();
        eq.set(true, [1.0, 0.5, 0.5]);
        eq.process(&mut samples);
        for sample in &samples {
            biggest = biggest.max((sample - previous).abs());
            previous = *sample;
        }
    }
    // A sine of 0.5 at 1 kHz steps by at most 0.066 per sample at 48 kHz; a coefficient jump would show as far more.
    assert!(biggest < 0.1, "the sweep stepped the output by {biggest}");
}

#[test]
fn gain_db_is_zero_at_the_centre_and_fifteen_at_the_ends() {
    assert_eq!(gain_db(0.5), 0.0);
    assert!((gain_db(1.0) - MAX_DB).abs() < 1e-4);
    assert!((gain_db(0.0) + MAX_DB).abs() < 1e-4);
}
