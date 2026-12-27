use acid_core::analysis::{dominant_hz, rms};
use acid_core::stretch::stretch_offline;

const RATE: f32 = 48_000.0;

fn sine_440(seconds: f32) -> Vec<f32> {
    let n = (seconds * RATE) as usize;
    (0..n)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / RATE).sin() * 0.5)
        .collect()
}

fn burst_at(start_s: f32, end_s: f32) -> Vec<f32> {
    let n = RATE as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE;
            if t >= start_s && t < end_s {
                (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5
            } else {
                0.0
            }
        })
        .collect()
}

fn first_above(samples: &[f32], threshold: f32) -> Option<usize> {
    samples.iter().position(|s| s.abs() > threshold)
}

#[test]
fn half_speed_doubles_duration_and_keeps_pitch() {
    let input = sine_440(1.0);
    let out = stretch_offline(&input, RATE, 0.5);
    assert!(
        (out.len() as i64 - 96_000).abs() <= 2,
        "expected ~96000 samples, got {}",
        out.len()
    );
    let hz = dominant_hz(&out[4_800..], RATE);
    assert!(
        (430.0..=450.0).contains(&hz),
        "expected 440 Hz, got {hz} Hz"
    );
    assert!(
        rms(&out) > 0.05,
        "expected audible output, rms {}",
        rms(&out)
    );
}

#[test]
fn double_speed_halves_duration_and_keeps_pitch() {
    let input = sine_440(1.0);
    let out = stretch_offline(&input, RATE, 2.0);
    assert!(
        (out.len() as i64 - 24_000).abs() <= 2,
        "expected ~24000 samples, got {}",
        out.len()
    );
    let hz = dominant_hz(&out[4_800..], RATE);
    assert!(
        (430.0..=450.0).contains(&hz),
        "expected 440 Hz, got {hz} Hz"
    );
}

#[test]
fn a_burst_lands_at_the_scaled_time() {
    let input = burst_at(0.25, 0.5);

    let half = stretch_offline(&input, RATE, 0.5);
    let half_hit = first_above(&half, 0.05).expect("half-speed burst should be audible");
    let half_expected = (0.5 * RATE) as i64;
    assert!(
        (half_hit as i64 - half_expected).abs() <= (0.030 * RATE) as i64,
        "half-speed burst at sample {half_hit}, expected ~{half_expected}"
    );

    let double = stretch_offline(&input, RATE, 2.0);
    let double_hit = first_above(&double, 0.05).expect("double-speed burst should be audible");
    let double_expected = (0.125 * RATE) as i64;
    assert!(
        (double_hit as i64 - double_expected).abs() <= (0.030 * RATE) as i64,
        "double-speed burst at sample {double_hit}, expected ~{double_expected}"
    );
}

#[test]
fn norm_is_a_bit_exact_copy_and_bad_inputs_do_not_panic() {
    let input = sine_440(0.25);
    assert_eq!(stretch_offline(&input, RATE, 1.0), input);

    let empty: Vec<f32> = Vec::new();
    assert_eq!(stretch_offline(&empty, RATE, 0.5), empty);

    for bad_rate in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(stretch_offline(&input, RATE, bad_rate), input);
    }
    for bad_sr in [0.0, -48_000.0, f32::NAN, f32::INFINITY] {
        assert_eq!(stretch_offline(&input, bad_sr, 0.5), input);
    }

    let out = stretch_offline(&input, RATE, 0.5);
    assert!(out.iter().all(|s| s.is_finite()), "output must be finite");
    let out = stretch_offline(&input, RATE, 0.5);
    assert!(out.iter().all(|s| s.is_finite()), "output must be finite");
}

#[test]
fn a_short_input_uses_the_padding_path_and_trims_to_the_expected_length() {
    for len in [64usize, 256, 2_000] {
        let input: Vec<f32> = (0..len)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / RATE).sin() * 0.5)
            .collect();
        for (rate, expected) in [
            (0.5, (len as f64 / 0.5).round() as usize),
            (2.0, (len as f64 / 2.0).round() as usize),
        ] {
            let out = stretch_offline(&input, RATE, rate);
            assert_eq!(
                out.len(),
                expected,
                "len {len} rate {rate}: expected {expected}"
            );
            assert!(
                out.iter().all(|s| s.is_finite()),
                "len {len} rate {rate}: output must be finite"
            );
        }
    }
}
