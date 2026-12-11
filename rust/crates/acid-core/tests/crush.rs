//! The crush by its own terms: it is the one deliberately ugly effect, so the tests count the mess.
//!
//! Three things make a bit-crusher, and each is measured separately: how many levels a sample may land on (`BITS`), how long each
//! sample is held (`RATE`), and how much of the fizz that creates is taken back off (`TONE`).

use acid_core::crush::Crush;

const RATE: f32 = 48_000.0;

/// A ramp past every level, for counting what survives quantisation.
fn a_ramp(samples: usize) -> Vec<f32> {
    (0..samples).map(|i| i as f32 / samples as f32).collect()
}

/// The level a steady input settles on: `TONE` is a one-pole, so a constant through it converges onto the level the quantiser
/// chose. That is how this test reads the grid without reaching inside the effect.
fn settled_level(amplitude: f32, bits: f32) -> f32 {
    let mut crush = Crush::new(RATE);
    crush.set(true, bits, 0.0, 1.0);
    let input = vec![amplitude; 4_800];
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    crush.process(&input, &mut l, &mut r);
    l[4_799]
}

#[test]
fn the_crush_quantises_to_the_bits_it_says() {
    // A steady input settles onto the level it was quantised to, so a sweep of steady inputs shows the grid: at four bits a
    // hundred steps of amplitude can only land on the sixteen levels the knob names.
    let mut levels: Vec<f32> = (0..=100)
        .map(|step| settled_level(step as f32 / 100.0, 0.0))
        .collect();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    assert!(
        levels.len() <= 32,
        "fewest BITS is at most 32 levels: {}",
        levels.len()
    );
    assert!(
        levels.len() > 4,
        "and more than a handful: {}",
        levels.len()
    );
}

#[test]
fn more_bits_means_more_levels() {
    // `BITS` must be a knob and not a switch: the clean end has to have more levels than the dirty one, or the caption lies.
    let levels = |bits: f32| {
        let mut crush = Crush::new(RATE);
        crush.set(true, bits, 0.0, 1.0);
        let input = a_ramp(4_800);
        let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
        crush.process(&input, &mut l, &mut r);
        let mut found = l.clone();
        found.sort_by(f32::total_cmp);
        found.dedup();
        found.len()
    };
    assert!(
        levels(1.0) as f32 > levels(0.0) as f32 * 4.0,
        "{} against {}",
        levels(1.0),
        levels(0.0)
    );
}

#[test]
fn rate_holds_each_sample() {
    let changes = |rate: f32| {
        let mut crush = Crush::new(RATE);
        crush.set(true, 0.5, rate, 1.0);
        let input: Vec<f32> = (0..4_800).map(|i| (i as f32 * 0.7).sin()).collect();
        let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
        crush.process(&input, &mut l, &mut r);
        l.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    assert!(
        changes(0.0) as f32 > changes(1.0) as f32 * 4.0,
        "the hold must thin the changes out"
    );
}

#[test]
fn the_held_samples_are_held_not_smoothed() {
    // A hold is a sample-and-hold: the same value repeated, not an average of the group. A ramp makes that visible — every
    // group of `hold` samples is one number.
    let mut crush = Crush::new(RATE);
    crush.set(true, 1.0, 1.0, 1.0);
    let input = a_ramp(4_800);
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    crush.process(&input, &mut l, &mut r);
    let runs = l.windows(2).filter(|pair| pair[0] == pair[1]).count();
    assert!(
        runs > 4_000,
        "the hold must repeat its sample: {runs} repeats"
    );
}

#[test]
fn tone_takes_the_fizz_back_off() {
    // `TONE` sits after the quantiser, so it is the control that makes the crush a texture rather than a hiss.
    let rms = |tone: f32| {
        let mut crush = Crush::new(RATE);
        // No hold and an alternation at Nyquist: what `TONE` can and cannot pass, with the quantiser's own fizz on top.
        crush.set(true, 0.5, 0.0, tone);
        let input: Vec<f32> = (0..4_800)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
        crush.process(&input, &mut l, &mut r);
        let tail = &l[2_400..];
        (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt()
    };
    let bright = rms(1.0);
    let dark = rms(0.0);
    assert!(
        bright > dark * 2.0,
        "TONE must darken the fizz: {bright} against {dark}"
    );
}

#[test]
fn a_bypassed_crush_is_exact_silence() {
    let mut crush = Crush::new(RATE);
    crush.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    crush.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}

#[test]
fn a_feeding_crush_is_not_silent_and_a_decayed_one_is() {
    let mut crush = Crush::new(RATE);
    crush.set(true, 0.5, 0.5, 0.5);
    let input: Vec<f32> = (0..4_800)
        .map(|i| (std::f32::consts::TAU * 800.0 * i as f32 / RATE).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    crush.process(&input, &mut l, &mut r);
    assert!(!crush.is_silent());
    for _ in 0..40 {
        crush.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(crush.is_silent());
}

#[test]
fn both_sides_are_the_same_signal() {
    // A crush is per-sample arithmetic, not a widener: one mono send in, that one signal out.
    let mut crush = Crush::new(RATE);
    crush.set(true, 0.3, 0.6, 0.4);
    let input: Vec<f32> = (0..2_000)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.6)
        .collect();
    let (mut l, mut r) = (vec![0.0; 2_000], vec![0.0; 2_000]);
    crush.process(&input, &mut l, &mut r);
    assert!(
        l.iter().zip(&r).all(|(a, b)| a == b),
        "the two sides must be one signal"
    );
}
