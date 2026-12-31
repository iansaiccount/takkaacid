//! The Mutator engine: dual resonant low-pass pair, envelope follower, 4-waveform LFO and VCA.
//!
//! These tests pin the control mappings, the stereo/gate/LFO routing promises and the no-allocation contract the
//! mixer relies on, judging the filter pair by level and high-frequency energy rather than a fixed waveform.

use acid_core::effect::{Effect, EffectCtx, EffectParams, MAX_KNOBS};
use acid_core::mutator::{
    Destination, MAX_LFO_HZ, MAX_LFO_OCTAVES, MIN_CUTOFF_HZ, MIN_LFO_HZ, Mutator, Waveform,
    attack_ms, cutoff_hz, env_sweep_octaves, lfo_rate_hz, release_ms, sensitivity_gain,
};
use acid_core::pump::Beat;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn count() -> usize {
    COUNT.with(|count| count.get())
}

fn reset() {
    COUNT.with(|count| count.set(0));
}

const RATE: f32 = 48_000.0;
const BLOCK: usize = 512;

const CUTOFF: usize = 0;
const RESO: usize = 1;
const ENV_SWP: usize = 2;
const SENS: usize = 3;
const ATTACK: usize = 4;
const RELEASE: usize = 5;
const RATE_KNOB: usize = 6;
const LFO_DEP: usize = 7;
const WAVE: usize = 8;

fn defaults() -> [f32; MAX_KNOBS] {
    [0.45, 0.35, 0.65, 0.5, 0.15, 0.15, 0.4, 0.25, 0.0]
}

fn build(
    on: bool,
    knobs: [f32; MAX_KNOBS],
    switches: [bool; 2],
    destination: Destination,
) -> Mutator {
    let mut mutator = Mutator::new(RATE);
    mutator.set(on, knobs, switches, destination);
    mutator
}

fn render(mutator: &mut Mutator, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0; input.len()];
    let mut right = vec![0.0; input.len()];
    mutator.process(input, &mut left, &mut right);
    (left, right)
}

fn tone(hz: f32, amplitude: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let t = i as f32 / RATE;
            amplitude * (std::f32::consts::TAU * hz * t).sin()
        })
        .collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |max, s| max.max(s.abs()))
}

/// Sum of squared sample-to-sample differences: a cheap high-frequency energy measure.
fn high_energy(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| {
            let d = pair[1] - pair[0];
            d * d
        })
        .sum()
}

/// The RATE knob position that yields `hz`, by inverting the log mapping.
fn rate_knob_for(hz: f32) -> f32 {
    (hz / MIN_LFO_HZ).ln() / (MAX_LFO_HZ / MIN_LFO_HZ).ln()
}

/// The controls most tests use for a clean, open follower and a fixed cutoff.
fn open_filter() -> [f32; MAX_KNOBS] {
    let mut knobs = defaults();
    knobs[CUTOFF] = 0.8;
    knobs[RESO] = 0.0;
    knobs[ENV_SWP] = 0.5;
    knobs[SENS] = 1.0;
    knobs[ATTACK] = 0.0;
    knobs[RELEASE] = 0.0;
    knobs[LFO_DEP] = 0.0;
    knobs
}

#[test]
fn off_is_exact_silence() {
    let mut mutator = build(false, defaults(), [false; 2], Destination::Vcf);
    let input = tone(400.0, 0.5, BLOCK);
    let (left, right) = render(&mut mutator, &input);
    assert!(left.iter().all(|&s| s == 0.0));
    assert!(right.iter().all(|&s| s == 0.0));
    assert!(mutator.is_silent());
}

#[test]
fn mappings_span_and_clamp() {
    assert!((cutoff_hz(0.0) - 30.0).abs() < 1e-4);
    assert!((cutoff_hz(1.0) - 12_000.0).abs() < 1e-2);

    assert_eq!(env_sweep_octaves(0.0), -4.0);
    assert_eq!(env_sweep_octaves(0.5), 0.0);
    assert_eq!(env_sweep_octaves(1.0), 4.0);

    assert!((lfo_rate_hz(0.0) - 0.1).abs() < 1e-6);
    assert!((lfo_rate_hz(1.0) - 100.0).abs() < 1e-3);

    assert!((attack_ms(0.0) - 1.0).abs() < 1e-4);
    assert!((attack_ms(1.0) - 2_000.0).abs() < 1e-2);

    assert!((release_ms(0.0) - 10.0).abs() < 1e-4);
    assert!((release_ms(1.0) - 5_000.0).abs() < 1e-2);

    assert!((sensitivity_gain(0.0) - 0.5).abs() < 1e-5);
    assert!((sensitivity_gain(1.0) - 64.0).abs() < 1e-3);

    assert_eq!(env_sweep_octaves(-1.0), -4.0);
    assert_eq!(env_sweep_octaves(2.0), 4.0);

    // Out-of-range positions clamp to the same ends.
    type Mapping = (fn(f32) -> f32, f32, f32);
    let mappings: [Mapping; 5] = [
        (cutoff_hz, 30.0, 12_000.0),
        (lfo_rate_hz, 0.1, 100.0),
        (attack_ms, 1.0, 2_000.0),
        (release_ms, 10.0, 5_000.0),
        (sensitivity_gain, 0.5, 64.0),
    ];
    for (mapping, low, high) in mappings {
        assert!((mapping(-1.0) - low).abs() < 1e-4, "low clamp: {low}");
        assert!((mapping(2.0) - high).abs() < 1e-4, "high clamp: {high}");
    }
}

#[test]
fn cutoff_darkens_a_bright_tone() {
    let mut knobs = defaults();
    knobs[ENV_SWP] = 0.5;
    knobs[LFO_DEP] = 0.0;
    knobs[SENS] = 1.0;
    knobs[ATTACK] = 0.0;
    knobs[RELEASE] = 0.0;
    knobs[RESO] = 0.0;

    let settled_rms = |cutoff: f32| {
        let mut knobs = knobs;
        knobs[CUTOFF] = cutoff;
        let mut mutator = build(true, knobs, [false; 2], Destination::Vcf);
        let input = tone(2_000.0, 0.5, 4 * BLOCK);
        let (left, _) = render(&mut mutator, &input);
        rms(&left[left.len() - 2 * BLOCK..])
    };

    let low = settled_rms(0.0);
    let high = settled_rms(0.9);
    assert!(
        low < 0.2 * high,
        "a closed cutoff darkens a 2 kHz tone: low {low}, high {high}"
    );
}

#[test]
fn env_sweep_is_bipolar() {
    let measure = |sweep: f32| {
        let mut knobs = defaults();
        knobs[CUTOFF] = 0.45;
        knobs[RESO] = 0.0;
        knobs[ENV_SWP] = sweep;
        knobs[SENS] = 1.0;
        knobs[ATTACK] = 0.0;
        knobs[RELEASE] = 0.0;
        knobs[LFO_DEP] = 0.0;
        let mut mutator = build(true, knobs, [false; 2], Destination::Vcf);
        let input = tone(2_000.0, 0.5, 4 * BLOCK);
        let (left, _) = render(&mut mutator, &input);
        high_energy(&left[left.len() - 2 * BLOCK..])
    };

    let positive = measure(0.85);
    let negative = measure(0.15);
    assert!(
        positive > 2.0 * negative,
        "positive sweep opens the filter, negative closes it: +{positive} vs -{negative}"
    );
}

#[test]
fn gate_closes_below_the_sensitivity_threshold() {
    // SENS 0.5 is a gain of 0.5 * sqrt(128) ~= 5.66, so a drive of 1 (the gate threshold) sits near 0.177 amplitude.
    let mut knobs = open_filter();
    knobs[SENS] = 0.5;

    let quiet = tone(400.0, 0.05, 8 * BLOCK);
    let mut env = build(true, knobs, [false, false], Destination::Vcf);
    let mut gate = build(true, knobs, [true, false], Destination::Vcf);
    let (env_left, _) = render(&mut env, &quiet);
    let (gate_left, _) = render(&mut gate, &quiet);
    let env_peak = peak(&env_left[quiet.len() - 2 * BLOCK..]);
    let gate_peak = peak(&gate_left[quiet.len() - 2 * BLOCK..]);
    assert!(
        env_peak > 1e-3,
        "ENV keeps the quiet tone audible: {env_peak}"
    );
    assert!(
        gate_peak < 0.01 * env_peak,
        "GATE closes below the threshold: {gate_peak} vs ENV {env_peak}"
    );

    let loud = tone(400.0, 0.4, 8 * BLOCK);
    let mut env = build(true, knobs, [false, false], Destination::Vcf);
    let mut gate = build(true, knobs, [true, false], Destination::Vcf);
    let (env_left, _) = render(&mut env, &loud);
    let (gate_left, _) = render(&mut gate, &loud);
    let env_peak = peak(&env_left[loud.len() - 2 * BLOCK..]);
    let gate_peak = peak(&gate_left[loud.len() - 2 * BLOCK..]);
    assert!(
        gate_peak > 0.01,
        "GATE opens above the threshold: {gate_peak}"
    );
    assert!(
        gate_peak < 2.0 * env_peak && env_peak < 2.0 * gate_peak,
        "open GATE tracks ENV: gate {gate_peak}, env {env_peak}"
    );
}

#[test]
fn attack_and_release_shape_the_follower() {
    let base = open_filter();

    // Attack: one block of a loud tone. A 1 ms attack reaches full level; a 2 s attack barely moves.
    let mut short_attack = base;
    short_attack[ATTACK] = 0.0;
    let mut long_attack = base;
    long_attack[ATTACK] = 1.0;
    let loud = tone(400.0, 0.4, BLOCK);
    let mut short = build(true, short_attack, [false, false], Destination::Vcf);
    let mut long = build(true, long_attack, [false, false], Destination::Vcf);
    let (short_left, _) = render(&mut short, &loud);
    let (long_left, _) = render(&mut long, &loud);
    let short_peak = peak(&short_left);
    let long_peak = peak(&long_left);
    assert!(
        short_peak > 2.0 * long_peak,
        "a short attack rises faster: {short_peak} vs {long_peak}"
    );

    // Release: four loud blocks charge the follower, then a quiet stretch lets it fall. Compare the tail block
    // once the 10 ms release has settled to the quiet drive and the 5 s release is still near full.
    let mut short_release = base;
    short_release[ATTACK] = 0.0;
    short_release[RELEASE] = 0.0;
    let mut long_release = base;
    long_release[ATTACK] = 0.0;
    long_release[RELEASE] = 1.0;
    let loud = tone(400.0, 0.4, 4 * BLOCK);
    let quiet = tone(400.0, 0.001, 8 * BLOCK);
    let tail_peak = |knobs: [f32; MAX_KNOBS]| {
        let mut mutator = build(true, knobs, [false, false], Destination::Vcf);
        let _ = render(&mut mutator, &loud);
        let (left, _) = render(&mut mutator, &quiet);
        peak(&left[quiet.len() - BLOCK..])
    };
    let short_peak = tail_peak(short_release);
    let long_peak = tail_peak(long_release);
    assert!(
        long_peak > 2.0 * short_peak,
        "a long release holds the quiet tail: {long_peak} vs {short_peak}"
    );
}

#[test]
fn resonance_lifts_the_corner() {
    let corner = cutoff_hz(defaults()[CUTOFF]);
    let settled_rms = |resonance: f32, amplitude: f32| {
        let mut knobs = defaults();
        knobs[RESO] = resonance;
        knobs[ENV_SWP] = 0.5;
        knobs[SENS] = 1.0;
        knobs[ATTACK] = 0.0;
        knobs[RELEASE] = 0.0;
        knobs[LFO_DEP] = 0.0;
        let mut mutator = build(true, knobs, [false; 2], Destination::Vcf);
        let input = tone(corner, amplitude, 8 * BLOCK);
        let (left, _) = render(&mut mutator, &input);
        rms(&left[left.len() - 2 * BLOCK..])
    };

    let flat = settled_rms(0.05, 0.5);
    let peaky = settled_rms(0.95, 0.5);
    assert!(
        peaky > 1.5 * flat,
        "resonance lifts the corner: flat {flat}, resonant {peaky}"
    );

    // Full resonance stays finite and bounded on a loud input.
    let mut knobs = defaults();
    knobs[RESO] = 1.0;
    knobs[ENV_SWP] = 0.5;
    knobs[SENS] = 1.0;
    knobs[ATTACK] = 0.0;
    knobs[RELEASE] = 0.0;
    knobs[LFO_DEP] = 0.0;
    let mut mutator = build(true, knobs, [false; 2], Destination::Vcf);
    let loud = tone(corner, 1.0, 4 * BLOCK);
    let (left, right) = render(&mut mutator, &loud);
    assert!(left.iter().all(|s| s.is_finite()));
    assert!(right.iter().all(|s| s.is_finite()));
    assert!(
        peak(&left) < 100.0,
        "full resonance stays bounded: {}",
        peak(&left)
    );
}

#[test]
fn the_lfo_runs_the_right_side_inverted() {
    let mut knobs = open_filter();
    knobs[LFO_DEP] = 1.0;
    knobs[WAVE] = Waveform::Square.position();
    knobs[RATE_KNOB] = rate_knob_for(3.0);

    // A 3 Hz LFO has a 16 000-sample period; block 2 sits in the first half (+1) and block 18 in the second (-1).
    let input = tone(400.0, 0.5, BLOCK);
    let mut mutator = build(true, knobs, [false; 2], Destination::Vca);
    let mut first_half = None;
    let mut second_half = None;
    for block in 0..20 {
        let (left, right) = render(&mut mutator, &input);
        if block == 2 {
            first_half = Some((rms(&left), rms(&right)));
        }
        if block == 18 {
            second_half = Some((rms(&left), rms(&right)));
        }
    }
    let (left, right) = first_half.expect("rendered block 2");
    assert!(
        left > 10.0 * right && left > 1e-3,
        "first half drives left: left {left}, right {right}"
    );
    let (left, right) = second_half.expect("rendered block 18");
    assert!(
        right > 10.0 * left && right > 1e-3,
        "second half drives right: left {left}, right {right}"
    );
}

#[test]
fn destination_selects_cutoff_vca_or_both() {
    let mut knobs = open_filter();
    knobs[CUTOFF] = 0.15;
    knobs[LFO_DEP] = 1.0;
    knobs[WAVE] = Waveform::Square.position();
    knobs[RATE_KNOB] = 0.0; // 0.1 Hz: the whole render sits in the LFO's first half (+1)

    let tone_2k = tone(2_000.0, 0.5, 8 * BLOCK);
    let settled = |destination: Destination| {
        let mut mutator = build(true, knobs, [false; 2], destination);
        let (left, right) = render(&mut mutator, &tone_2k);
        (
            rms(&left[left.len() - BLOCK..]),
            rms(&right[right.len() - BLOCK..]),
        )
    };

    let (vcf_left, vcf_right) = settled(Destination::Vcf);
    assert!(
        vcf_left > 2.0 * vcf_right,
        "Vcf sweeps the filter: left {vcf_left}, right {vcf_right}"
    );
    assert!(
        vcf_right > 0.0,
        "VCA is open on both sides under Vcf: right {vcf_right}"
    );

    let (vca_left, vca_right) = settled(Destination::Vca);
    assert!(
        vca_left < 0.5 * vcf_left,
        "Vca leaves the filter dark: vca {vca_left}, vcf {vcf_left}"
    );
    assert!(
        vca_right < 0.01 * vca_left,
        "Vca pans left in the first half: left {vca_left}, right {vca_right}"
    );

    let (both_left, both_right) = settled(Destination::Both);
    assert!(
        both_left > 1e-3,
        "Both keeps the left side audible: {both_left}"
    );
    assert!(
        both_right < 0.01 * both_left,
        "Both pans left in the first half: left {both_left}, right {both_right}"
    );
}

#[test]
fn waveform_and_destination_catalogues() {
    assert_eq!(
        Waveform::ALL,
        [
            Waveform::Triangle,
            Waveform::Square,
            Waveform::RampUp,
            Waveform::RampDown,
        ]
    );
    let labels = ["TRI", "SQR", "RAMP+", "RAMP-"];
    for (wave, label) in Waveform::ALL.iter().zip(labels) {
        assert_eq!(wave.label(), label);
        assert!(wave.label().is_ascii());
    }

    for (index, wave) in Waveform::ALL.into_iter().enumerate() {
        assert_eq!(wave.index(), index);
        let position = wave.position();
        assert!((position - index as f32 / 3.0).abs() < 1e-6);
        let round = Waveform::from_position(position);
        assert!((round.position() - position).abs() < 1e-6);
    }
    assert!((Waveform::from_position(0.0).position() - 0.0).abs() < 1e-6);
    assert!((Waveform::from_position(1.0 / 3.0).position() - 1.0 / 3.0).abs() < 1e-6);
    assert!((Waveform::from_position(2.0 / 3.0).position() - 2.0 / 3.0).abs() < 1e-6);
    assert!((Waveform::from_position(1.0).position() - 1.0).abs() < 1e-6);
    assert_eq!(Waveform::from_index(200), Waveform::RampDown);

    // The waveform values at the two anchor phases, as the module documents them.
    assert!((Waveform::Triangle.at(0.0) - 0.0).abs() < 1e-6);
    assert!((Waveform::Triangle.at(0.5) - 0.0).abs() < 1e-6);
    assert!((Waveform::Square.at(0.0) - 1.0).abs() < 1e-6);
    assert!((Waveform::Square.at(0.5) + 1.0).abs() < 1e-6);
    assert!((Waveform::RampUp.at(0.0) + 1.0).abs() < 1e-6);
    assert!((Waveform::RampUp.at(0.5) - 0.0).abs() < 1e-6);
    assert!((Waveform::RampDown.at(0.0) - 1.0).abs() < 1e-6);
    assert!((Waveform::RampDown.at(0.5) - 0.0).abs() < 1e-6);
    assert!((MAX_LFO_OCTAVES - 4.0).abs() < 1e-6);
    assert!((MIN_CUTOFF_HZ - 30.0).abs() < 1e-6);

    assert_eq!(
        Destination::ALL,
        [Destination::Vcf, Destination::Both, Destination::Vca]
    );
    let labels = ["VCF", "BOTH", "VCA"];
    for (destination, label) in Destination::ALL.iter().zip(labels) {
        assert_eq!(destination.label(), label);
        assert!(destination.label().is_ascii());
    }
    for (index, destination) in Destination::ALL.into_iter().enumerate() {
        assert_eq!(destination.index(), index);
    }
    assert_eq!(Destination::from_index(200), Destination::Vca);
}

#[test]
fn switching_off_clears_the_tail() {
    let mut knobs = open_filter();
    knobs[CUTOFF] = 0.8;
    knobs[RELEASE] = 1.0; // a long release, so an uncleared follower would still be open

    let loud = tone(400.0, 0.5, BLOCK);
    let mut mutator = build(true, knobs, [false; 2], Destination::Vcf);
    let _ = render(&mut mutator, &loud);
    let _ = render(&mut mutator, &loud);

    mutator.set(false, knobs, [false; 2], Destination::Vcf);
    let (left, right) = render(&mut mutator, &[0.0; BLOCK]);
    assert!(left.iter().all(|&s| s == 0.0));
    assert!(right.iter().all(|&s| s == 0.0));

    mutator.set(true, knobs, [false; 2], Destination::Vcf);
    let quiet = tone(400.0, 0.001, 2 * BLOCK);
    let (left, right) = render(&mut mutator, &quiet);

    let mut fresh = build(true, knobs, [false; 2], Destination::Vcf);
    let (fresh_left, fresh_right) = render(&mut fresh, &quiet);
    assert_eq!(left, fresh_left, "a cleared Mutator restarts clean");
    assert_eq!(right, fresh_right, "a cleared Mutator restarts clean");
}

#[test]
fn effect_trait_delegates() {
    let input = tone(400.0, 0.5, BLOCK);
    let params = EffectParams {
        on: true,
        knobs: defaults(),
        switches: [false; 2],
        mode: Destination::Both.index() as u8,
    };

    let mut direct = build(true, defaults(), [false; 2], Destination::Both);
    let (expected_left, expected_right) = render(&mut direct, &input);

    let mut trait_mutator = Mutator::new(RATE);
    Effect::set(&mut trait_mutator, &params);
    let mut left = vec![0.0; input.len()];
    let mut right = vec![0.0; input.len()];
    Effect::process(
        &mut trait_mutator,
        &input,
        &mut left,
        &mut right,
        &EffectCtx {
            key: &[],
            beat: Beat::default(),
        },
    );
    assert_eq!(left, expected_left);
    assert_eq!(right, expected_right);
    assert_eq!(Effect::is_silent(&trait_mutator), direct.is_silent());
    Effect::clear(&mut trait_mutator);
    assert!(
        Effect::is_silent(&trait_mutator),
        "cleared Mutator reports silence"
    );
}

#[test]
fn process_allocates_nothing() {
    let mut mutator = build(true, defaults(), [false; 2], Destination::Vcf);
    let input = tone(400.0, 0.5, BLOCK);
    let mut out_l = vec![0.0; BLOCK];
    let mut out_r = vec![0.0; BLOCK];
    mutator.process(&input, &mut out_l, &mut out_r); // warm up

    reset();
    for _ in 0..16 {
        mutator.process(&input, &mut out_l, &mut out_r);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "Mutator::process allocated {allocated} times while rendering"
    );
}
