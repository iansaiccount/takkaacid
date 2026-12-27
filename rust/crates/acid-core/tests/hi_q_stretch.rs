//! Engine-level tests for the pure-Rust spectral stretch engine behind `LiveStretch`.

use std::f32::consts::PI;

use acid_core::hi_q_stretch::HiqStretch;
use acid_core::live_stretch::{LiveStretch, SampleWindow, StretchSample};
use acid_core::sampler::{Loop, Region};

const SR: f32 = 48_000.0;
/// The 10 ms fade the tape path uses for loop wraps and one-shot ends.
const FADE: f32 = 0.010 * SR;

fn assert_send<T: Send>() {}

fn sine(len: usize, freq: f32, amp: f32) -> Vec<f32> {
    (0..len)
        .map(|i| amp * (2.0 * PI * freq * i as f32 / SR).sin())
        .collect()
}

/// Pull a one-shot note through a fresh engine until it reports finished.
fn render(sample: &[f32], region: Region, tempo: f32, pitch: f32) -> Vec<f32> {
    let window = SampleWindow::new(sample, region, FADE);
    let mut engine = HiqStretch::new(SR);
    render_with(&mut engine, &window, tempo, pitch, 500_000)
}

/// Pull a one-shot note from `engine` until it reports finished, with a bound on samples.
fn render_with(
    engine: &mut HiqStretch,
    window: &SampleWindow<'_>,
    tempo: f32,
    pitch: f32,
    bound: usize,
) -> Vec<f32> {
    let mut out = Vec::new();
    loop {
        let tick: StretchSample = engine.next_sample(window, tempo, pitch);
        out.push(tick.sample);
        if tick.finished {
            break;
        }
        assert!(
            out.len() < bound,
            "engine did not finish within {bound} samples"
        );
    }
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    out
}

/// Dominant frequency estimated by counting zero crossings over the interior 80%.
fn dominant_hz(samples: &[f32]) -> f32 {
    let margin = samples.len() / 10;
    let slice = &samples[margin..samples.len() - margin];
    let mut crossings = 0usize;
    let mut prev = slice[0];
    for &value in &slice[1..] {
        if (prev <= 0.0 && value > 0.0) || (prev >= 0.0 && value < 0.0) {
            crossings += 1;
        }
        prev = value;
    }
    crossings as f32 * SR / (2.0 * slice.len() as f32)
}

fn rms(samples: &[f32]) -> f64 {
    (samples
        .iter()
        .map(|v| (*v as f64) * (*v as f64))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

fn burst_onset(samples: &[f32]) -> usize {
    samples
        .iter()
        .position(|v| v.abs() > 0.05)
        .unwrap_or(samples.len())
}

#[test]
fn hiq_stretch_is_send() {
    assert_send::<HiqStretch>();
}

#[test]
fn hiq_stretch_keeps_pitch_while_tempo_changes_duration() {
    let source = sine(48_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    for (tempo, expected_len) in [(1.0, 48_000usize), (2.0, 24_000), (0.5, 96_000)] {
        let out = render(&source, region, tempo, 1.0);
        assert!(
            out.len().abs_diff(expected_len) <= 2,
            "tempo {tempo}: {} samples, expected {expected_len}",
            out.len()
        );
        let hz = dominant_hz(&out);
        assert!((hz - 600.0).abs() <= 30.0, "tempo {tempo}: {hz} Hz");
        assert!(rms(&out) > 0.25, "tempo {tempo}: rms {}", rms(&out));
    }
}

#[test]
fn hiq_stretch_pitch_leaves_duration_to_tempo() {
    let source = sine(48_000, 600.0, 0.8);
    let region = Region::whole(source.len());

    let high = render(&source, region, 1.0, 2.0);
    assert!(high.len().abs_diff(48_000) <= 2, "high len {}", high.len());
    let hz = dominant_hz(&high);
    assert!((hz - 1200.0).abs() <= 60.0, "pitch 2.0: {hz} Hz");
    assert!(rms(&high) > 0.25, "pitch 2.0: rms {}", rms(&high));

    let low = render(&source, region, 1.0, 0.5);
    assert!(low.len().abs_diff(48_000) <= 2, "low len {}", low.len());
    let hz = dominant_hz(&low);
    assert!((hz - 300.0).abs() <= 30.0, "pitch 0.5: {hz} Hz");
    assert!(rms(&low) > 0.25, "pitch 0.5: rms {}", rms(&low));
}

#[test]
fn hiq_stretch_attack_lands_at_the_stretched_time() {
    // A 440 Hz burst from 0.25 s to 0.5 s in a 1 s source.
    let mut burst = vec![0.0f32; 48_000];
    for (i, slot) in burst.iter_mut().enumerate().skip(12_000).take(12_000) {
        *slot = 0.8 * (2.0 * PI * 440.0 * (i - 12_000) as f32 / SR).sin();
    }
    let region = Region::whole(burst.len());
    let tolerance = (0.030 * SR) as usize;

    let out = render(&burst, region, 2.0, 1.0);
    let onset = burst_onset(&out);
    let target = (0.125 * SR) as usize;
    assert!(
        onset.abs_diff(target) <= tolerance,
        "tempo 2 onset {onset} vs {target}"
    );

    let out = render(&burst, region, 0.5, 1.0);
    let onset = burst_onset(&out);
    let target = (0.5 * SR) as usize;
    assert!(
        onset.abs_diff(target) <= tolerance,
        "tempo 0.5 onset {onset} vs {target}"
    );
}

#[test]
fn hiq_stretch_one_shot_finishes_and_is_silent_after() {
    let source = sine(48_000, 600.0, 0.8);
    let window = SampleWindow::new(&source, Region::whole(source.len()), FADE);
    let mut engine = HiqStretch::new(SR);
    let out = render_with(&mut engine, &window, 2.0, 1.0, 100_000);
    assert!(
        out.len().abs_diff(24_000) <= 2,
        "rendered {} samples, expected 24000",
        out.len()
    );

    let tail: Vec<f32> = (0..4_800)
        .map(|_| {
            let tick = engine.next_sample(&window, 2.0, 1.0);
            assert!(tick.finished);
            tick.sample
        })
        .collect();
    assert!(tail.iter().all(|v| v.is_finite()));
    assert!(rms(&tail) < 0.005, "tail rms {}", rms(&tail));
}

#[test]
fn hiq_stretch_one_shot_stop_fade_reaches_near_zero() {
    let source = sine(24_000, 600.0, 0.8);
    for tempo in [0.5f32, 1.0, 2.0] {
        let out = render(&source, Region::whole(source.len()), tempo, 1.0);
        let last = *out.last().unwrap();
        assert!(last.abs() < 0.02, "tempo {tempo}: final sample {last}");
    }
}

#[test]
fn hiq_stretch_sustain_loop_runs_forever_and_wraps() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region {
        start: 0.0,
        end: source.len() as f32,
        sustain: Some(Loop {
            start: 4_000.0,
            end: 12_000.0,
        }),
    };
    let window = SampleWindow::new(&source, region, FADE);
    let mut engine = HiqStretch::new(SR);
    let out: Vec<f32> = (0..96_000)
        .map(|_| {
            let tick = engine.next_sample(&window, 1.0, 1.0);
            assert!(!tick.finished, "a sustain loop must not finish");
            tick.sample
        })
        .collect();
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    assert!(rms(&out[..48_000]) > 0.2, "first half silent");
    assert!(rms(&out[48_000..]) > 0.2, "second half silent");
    let jump = out
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 0.5, "loop wrap jump {jump}");
}

#[test]
fn hiq_stretch_follows_live_tempo_and_pitch_changes() {
    let source = sine(48_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    let window = SampleWindow::new(&source, region, FADE);

    // Tempo doubling mid-stream shortens the remaining duration.
    let mut engine = HiqStretch::new(SR);
    let mut out = Vec::new();
    for _ in 0..12_000 {
        let tick = engine.next_sample(&window, 1.0, 1.0);
        assert!(!tick.finished);
        out.push(tick.sample);
    }
    let rest = render_with(&mut engine, &window, 2.0, 1.0, 100_000);
    out.extend_from_slice(&rest);
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    assert!(
        out.len() > 29_000 && out.len() < 31_000,
        "tempo change length {} (expected near 30000)",
        out.len()
    );

    // A pitch change shifts frequency but leaves duration to tempo.
    let mut engine = HiqStretch::new(SR);
    let mut out = Vec::new();
    for _ in 0..24_000 {
        let tick = engine.next_sample(&window, 1.0, 1.0);
        assert!(!tick.finished);
        out.push(tick.sample);
    }
    let before = out.len();
    let rest = render_with(&mut engine, &window, 1.0, 2.0, 200_000);
    out.extend_from_slice(&rest);
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    assert!(
        out.len().abs_diff(48_000) <= 2,
        "pitch change altered duration: {}",
        out.len()
    );
    let first_hz = dominant_hz(&out[..before - 6_000]);
    assert!((first_hz - 600.0).abs() <= 30.0, "before: {first_hz} Hz");
    let after = &out[before + 12_000..out.len() - 6_000];
    let after_hz = dominant_hz(after);
    assert!((after_hz - 1200.0).abs() <= 80.0, "after: {after_hz} Hz");
}

#[test]
fn hiq_stretch_handles_short_malformed_and_empty_sources() {
    // Empty file and zero-length region finish immediately with finite output.
    let empty: Vec<f32> = Vec::new();
    let out = render(&empty, Region::whole(0), 1.0, 1.0);
    assert!(
        out.len() <= 4,
        "empty source rendered {} samples",
        out.len()
    );
    assert!(out.iter().all(|v| v.is_finite()));

    let source = sine(48_000, 600.0, 0.8);
    let zero_span = Region {
        start: 100.0,
        end: 100.0,
        sustain: None,
    };
    let out = render(&source, zero_span, 1.0, 1.0);
    assert!(out.len() <= 4, "zero span rendered {} samples", out.len());
    assert!(out.iter().all(|v| v.is_finite()));

    // A 16-sample one-shot finishes and stays finite.
    let short = sine(16, 600.0, 0.8);
    let out = render(&short, Region::whole(short.len()), 1.0, 1.0);
    assert!(
        out.len() <= 64,
        "short source rendered {} samples",
        out.len()
    );
    assert!(out.iter().all(|v| v.is_finite()));

    // NaN region bounds behave as an empty region.
    let malformed = Region {
        start: f32::NAN,
        end: f32::NAN,
        sustain: None,
    };
    let out = render(&source, malformed, 1.0, 1.0);
    assert!(out.len() <= 4, "malformed region rendered {}", out.len());
    assert!(out.iter().all(|v| v.is_finite()));

    // A malformed sustain loop reads nothing but still finishes and stays finite.
    let malformed_loop = Region {
        start: 0.0,
        end: source.len() as f32,
        sustain: Some(Loop {
            start: f32::NAN,
            end: 100.0,
        }),
    };
    let out = render(&source, malformed_loop, 1.0, 1.0);
    assert!(out.iter().all(|v| v.is_finite()));

    // NaN samples inside the file sanitise to silence.
    let mut nan_source = source.clone();
    for i in (0..nan_source.len()).step_by(97) {
        nan_source[i] = f32::NAN;
    }
    let out = render(&nan_source, Region::whole(nan_source.len()), 1.0, 1.0);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(!out.is_empty());
}

#[test]
fn hiq_stretch_reset_restarts_cleanly() {
    let source = sine(48_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    let window = SampleWindow::new(&source, region, FADE);
    let mut engine = HiqStretch::new(SR);

    let first = render_with(&mut engine, &window, 1.0, 1.0, 100_000);
    engine.reset();
    let second = render_with(&mut engine, &window, 1.0, 1.0, 100_000);

    assert_eq!(first.len(), second.len());
    assert!(first.len().abs_diff(48_000) <= 2);
    assert!(rms(&first) > 0.25 && rms(&second) > 0.25);
}
