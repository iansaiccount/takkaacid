use acid_core::param::*;

#[test]
fn endpoints_are_exact() {
    assert_eq!(tuning_semitones(0.0), -12.0);
    assert_eq!(tuning_semitones(0.5), 0.0);
    assert_eq!(tuning_semitones(1.0), 12.0);
    assert!((cutoff_hz(0.0) - 80.0).abs() < 0.01);
    assert!((cutoff_hz(1.0) - 8000.0).abs() < 0.01);
    assert!((decay_seconds(0.0) - 0.03).abs() < 1e-6);
    assert!((decay_seconds(1.0) - 2.0).abs() < 1e-6);
}

#[test]
fn pitch_semitones_adds_transpose_and_ratio_is_octaves() {
    assert_eq!(pitch_semitones(0.5, 0), 0.0);
    assert_eq!(pitch_semitones(0.5, 12), 12.0);
    assert_eq!(pitch_semitones(1.0, -12), 0.0);
    assert!((pitch_ratio(0.5, 0) - 1.0).abs() < 1e-6);
    assert!((pitch_ratio(0.5, 12) - 2.0).abs() < 1e-5);
    assert!((pitch_ratio(1.0, 0) - 2.0).abs() < 1e-5);
    assert!((pitch_ratio(0.0, 0) - 0.5).abs() < 1e-5);
}

#[test]
fn cutoff_midpoint_is_geometric() {
    // sqrt(80 * 8000) = 800 Hz
    assert!((cutoff_hz(0.5) - 800.0).abs() < 0.5);
}

#[test]
fn knob_positions_are_clamped() {
    assert_eq!(tuning_semitones(-2.0), -12.0);
    assert!((cutoff_hz(9.0) - 8000.0).abs() < 0.01);
    assert!((master_volume(2.0) - 1.0).abs() < 1e-6);
}

#[test]
fn smoothing_approaches_its_target_without_overshoot() {
    let mut s = Smooth::new(0.0, 20.0, 48_000.0);
    let mut last = 0.0;
    for _ in 0..(48_000 / 2) {
        last = s.process(1.0);
        assert!(last <= 1.0 + 1e-6, "overshoot: {last}");
    }
    assert!(last > 0.99);
}

#[test]
fn a_free_delay_time_runs_from_ten_milliseconds_to_one_second() {
    // The other half of the `TIME` knob: a free time is 10 ms at the bottom and 1 s at the top, logarithmically, and neither end
    // drifts. A time longer than the line is clamped by the delay itself, which is what a free time means.
    assert!((acid_core::param::free_delay_seconds(0.0) - 0.010).abs() < 1e-6);
    assert!((acid_core::param::free_delay_seconds(1.0) - 1.0).abs() < 1e-6);
    // The middle is the geometric mean, not the arithmetic one: 100 ms.
    assert!((acid_core::param::free_delay_seconds(0.5) - 0.1).abs() < 1e-3);
    // And it only ever grows.
    let mut previous = 0.0;
    for step in 0..=20 {
        let now = acid_core::param::free_delay_seconds(step as f32 / 20.0);
        assert!(now > previous, "a free time must not fall back: {now}");
        previous = now;
    }
}
