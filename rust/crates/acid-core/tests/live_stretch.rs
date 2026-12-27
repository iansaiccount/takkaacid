//! Engine-level tests for the live stretch seam and the pure-Rust WSOLA engine.

use std::f32::consts::PI;
use std::sync::Arc;

use acid_core::live_stretch::{LiveStretch, SampleWindow, StretchSample, Wsola, tempo_speed};
use acid_core::sampler::{Loop, Region};
use acid_core::sequencer::Performer;
use acid_core::voice::Voice;

mod common;
use common::amplitude_at;

const SR: f32 = 48_000.0;
/// The 10 ms fade the tape path uses for loop wraps and one-shot ends.
const FADE: f32 = 0.010 * SR;

fn sine(len: usize, freq: f32, amp: f32) -> Vec<f32> {
    (0..len)
        .map(|i| amp * (2.0 * PI * freq * i as f32 / SR).sin())
        .collect()
}

/// Pull a one-shot note until the engine reports it finished. Asserts the
/// output is finite and that the render terminates.
fn render(sample: &[f32], region: Region, tempo: f32, pitch: f32) -> Vec<f32> {
    let window = SampleWindow::new(sample, region, FADE);
    let mut engine = Wsola::new(SR);
    let mut out = Vec::new();
    let mut guard = 0;
    loop {
        let tick: StretchSample = engine.next_sample(&window, tempo, pitch);
        out.push(tick.sample);
        if tick.finished {
            break;
        }
        guard += 1;
        assert!(guard < 500_000, "engine did not finish");
    }
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    out
}

/// Pull a fixed number of samples, for loops that never finish.
fn render_for(sample: &[f32], region: Region, tempo: f32, pitch: f32, samples: usize) -> Vec<f32> {
    let window = SampleWindow::new(sample, region, FADE);
    let mut engine = Wsola::new(SR);
    let out: Vec<f32> = (0..samples)
        .map(|_| engine.next_sample(&window, tempo, pitch).sample)
        .collect();
    assert!(out.iter().all(|v| v.is_finite()), "non-finite output");
    out
}

/// Dominant frequency estimated by counting zero crossings over the interior
/// 80%, away from attack and end fades.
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

/// RMS of a sine at the given peak amplitude: a 0.8-amplitude sine is about 0.566.
fn sine_rms(amp: f64) -> f64 {
    amp / 2.0_f64.sqrt()
}

fn burst_onset(samples: &[f32]) -> usize {
    samples
        .iter()
        .position(|v| v.abs() > 0.05)
        .unwrap_or(samples.len())
}

fn last_audible_over(samples: &[f32], threshold: f32) -> usize {
    samples
        .iter()
        .rposition(|value| value.abs() > threshold)
        .map_or(0, |index| index + 1)
}

#[test]
fn voice_quality_selects_hi_q_or_wsola_and_stretch_off_is_tape() {
    let source: Arc<[f32]> = sine(48_000, 600.0, 0.8).into();
    let region = Region::whole(source.len());
    let run = |with_hi_q: bool, live: bool, stretch: bool| -> Vec<f32> {
        let mut voice = if with_hi_q {
            Voice::sample_with_hi_q(SR, Arc::clone(&source), 440.0, region)
        } else {
            Voice::sample(SR, Arc::clone(&source), 440.0, region)
        };
        voice.set_cutoff_knob(1.0);
        voice.set_env_mod_knob(0.0);
        voice.set_stretch(stretch);
        voice.set_live(live);
        // An octave above the root: pitch ratio 2 -> 1200 Hz, duration still the 1 s span.
        voice.note_at(880.0, false, 127);
        let mut out = vec![0.0f32; 72_000];
        voice.render(&mut out);
        out
    };

    let live = run(true, true, true);
    let live_only = run(false, true, true);
    assert_eq!(
        live, live_only,
        "LIVE quality plays the same WSOLA engine as a WSOLA-only voice"
    );
    assert_eq!(
        run(false, false, true),
        live_only,
        "a WSOLA-only voice falls back to LIVE when HI-Q is requested"
    );

    let hi_q = run(true, false, true);
    assert!(hi_q.iter().all(|value| value.is_finite()));
    assert!(
        hi_q != live,
        "HI-Q runs the spectral engine, so its output differs from WSOLA"
    );
    for (name, out) in [("LIVE", &live), ("HI-Q", &hi_q)] {
        let hz = dominant_hz(&out[4_000..20_000]);
        assert!(
            (hz - 1_200.0).abs() <= 60.0,
            "{name} at pitch 2 should sound 1200 Hz, got {hz}"
        );
        let len = last_audible_over(out, 1e-3);
        assert!(
            len.abs_diff(48_000) <= 2_500,
            "{name} at tempo 1 should last the 1 s span, got {len}"
        );
    }

    let tape_hi_q = run(true, false, false);
    let tape_live = run(true, true, false);
    let tape_only = run(false, true, false);
    assert_eq!(
        tape_hi_q, tape_live,
        "STRETCH off is the tape path in both qualities"
    );
    assert_eq!(tape_hi_q, tape_only, "STRETCH off is the tape path");
    let tape_len = last_audible_over(&tape_hi_q, 1e-3);
    assert!(
        tape_len.abs_diff(24_000) <= 2_500,
        "tape at pitch 2 halves the 1 s span to ~24000, got {tape_len}"
    );
}

#[test]
fn tempo_speed_is_bpm_over_130_and_invalid_falls_back() {
    assert!((tempo_speed(130.0) - 1.0).abs() < 1e-6);
    assert!((tempo_speed(260.0) - 2.0).abs() < 1e-6);
    assert!((tempo_speed(65.0) - 0.5).abs() < 1e-6);
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -10.0] {
        assert_eq!(tempo_speed(invalid), 1.0, "invalid {invalid}");
    }
    // Clamped to the panel's 40..300 BPM range.
    assert!((tempo_speed(1_000.0) - 300.0 / 130.0).abs() < 1e-6);
    assert!((tempo_speed(1.0) - 40.0 / 130.0).abs() < 1e-6);
}

#[test]
fn tempo_speed_scales_duration_at_fixed_pitch() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    for (tempo, expected_len) in [(1.0, 24_000usize), (2.0, 12_000), (0.5, 48_000)] {
        let out = render(&source, region, tempo, 1.0);
        assert!(
            out.len().abs_diff(expected_len) <= 2,
            "tempo {tempo}: {} samples, expected {expected_len}",
            out.len()
        );
        let hz = dominant_hz(&out);
        assert!((hz - 600.0).abs() <= 20.0, "tempo {tempo}: {hz} Hz");
        let level = rms(&out);
        assert!(
            (level - sine_rms(0.8)).abs() < 0.06,
            "tempo {tempo}: rms {level}"
        );
    }
}

#[test]
fn pitch_ratio_changes_pitch_at_fixed_duration() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region::whole(source.len());

    let high = render(&source, region, 1.0, 2.0);
    assert!(high.len().abs_diff(24_000) <= 2, "high len {}", high.len());
    let hz = dominant_hz(&high);
    assert!((hz - 1200.0).abs() <= 50.0, "pitch 2.0: {hz} Hz");
    let level = rms(&high);
    assert!(
        (level - sine_rms(0.8)).abs() < 0.06,
        "pitch 2.0: rms {level}"
    );

    let low = render(&source, region, 1.0, 0.5);
    assert!(low.len().abs_diff(24_000) <= 2, "low len {}", low.len());
    let hz = dominant_hz(&low);
    assert!((hz - 300.0).abs() <= 20.0, "pitch 0.5: {hz} Hz");
    let level = rms(&low);
    assert!(
        (level - sine_rms(0.8)).abs() < 0.06,
        "pitch 0.5: rms {level}"
    );

    let both = render(&source, region, 2.0, 2.0);
    assert!(both.len().abs_diff(12_000) <= 2, "both len {}", both.len());
    let hz = dominant_hz(&both);
    assert!((hz - 1200.0).abs() <= 50.0, "tempo 2 + pitch 2: {hz} Hz");
    let level = rms(&both);
    assert!(
        (level - sine_rms(0.8)).abs() < 0.06,
        "tempo 2 + pitch 2: rms {level}"
    );
}

#[test]
fn a_burst_lands_at_the_scaled_time_and_attack_starts_on_the_first_tick() {
    // A source audible from the top starts on tick 0, with no pre-roll.
    let loud = sine(24_000, 600.0, 0.8);
    let out = render(&loud, Region::whole(loud.len()), 1.0, 1.0);
    let first_audible = out
        .iter()
        .position(|v| v.abs() > 0.01)
        .expect("output is audible");
    assert!(first_audible < 48, "first audible at {first_audible}");

    // A burst from 0.25 s to 0.5 s lands at the scaled time.
    let mut burst = vec![0.0f32; 24_000];
    for (i, slot) in burst.iter_mut().enumerate().skip(12_000) {
        *slot = 0.8 * (2.0 * PI * 600.0 * (i - 12_000) as f32 / SR).sin();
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
fn sustain_loop_wraps_without_going_silent_or_clicking() {
    let source = sine(24_000, 600.0, 0.8);
    let loops = [(4_000.0, 8_000.0), (2_000.0, 2_500.0), (10_000.0, 22_000.0)];
    for (start, end) in loops {
        let region = Region {
            start: 0.0,
            end: source.len() as f32,
            sustain: Some(Loop { start, end }),
        };
        for tempo in [1.0f32, 2.0] {
            let out = render_for(&source, region, tempo, 1.0, 48_000);
            assert!(
                rms(&out) > 0.2,
                "loop {start}..{end} tempo {tempo}: rms {}",
                rms(&out)
            );
            let jump = out
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max);
            assert!(jump < 0.5, "loop {start}..{end} tempo {tempo}: jump {jump}");
        }
    }
}

#[test]
fn live_tempo_change_continues_from_the_current_position() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    let window = SampleWindow::new(&source, region, FADE);
    let mut engine = Wsola::new(SR);
    let mut out = Vec::new();

    for _ in 0..12_000 {
        let tick = engine.next_sample(&window, 1.0, 1.0);
        assert!(!tick.finished);
        out.push(tick.sample);
    }
    let mut guard = 0;
    loop {
        let tick = engine.next_sample(&window, 2.0, 1.0);
        out.push(tick.sample);
        if tick.finished {
            break;
        }
        guard += 1;
        assert!(guard < 100_000, "engine did not finish");
    }

    let expected = (0.75 * 24_000.0) as usize;
    assert!(out.len().abs_diff(expected) <= 4, "len {}", out.len());
    let hz = dominant_hz(&out);
    assert!((hz - 600.0).abs() <= 20.0, "{hz} Hz");
}

#[test]
fn live_pitch_change_does_not_change_remaining_duration() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    let window = SampleWindow::new(&source, region, FADE);
    let mut engine = Wsola::new(SR);
    let mut out = Vec::new();

    for _ in 0..12_000 {
        let tick = engine.next_sample(&window, 1.0, 1.0);
        assert!(!tick.finished);
        out.push(tick.sample);
    }
    let mut guard = 0;
    loop {
        let tick = engine.next_sample(&window, 1.0, 2.0);
        out.push(tick.sample);
        if tick.finished {
            break;
        }
        guard += 1;
        assert!(guard < 100_000, "engine did not finish");
    }

    assert!(out.len().abs_diff(24_000) <= 2, "len {}", out.len());
    let before = dominant_hz(&out[..10_000]);
    let after = dominant_hz(&out[12_000..22_000]);
    assert!((before - 600.0).abs() <= 20.0, "before {before} Hz");
    assert!((after - 1200.0).abs() <= 50.0, "after {after} Hz");
}

#[test]
fn short_malformed_and_empty_sources_stay_finite_and_do_not_panic() {
    // Empty sample.
    let empty: [f32; 0] = [];
    let out = render(&empty, Region::whole(0), 1.0, 1.0);
    assert!(out.iter().all(|v| v.is_finite()));
    assert_eq!(*out.last().unwrap(), 0.0);

    // One-sample region.
    let one = [0.5f32];
    let out = render(&one, Region::whole(1), 1.0, 1.0);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(out.len() <= 4, "one-sample len {}", out.len());

    // NaN and infinite sample values.
    let bad: Vec<f32> = (0..1024)
        .map(|i| match i % 4 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            _ => 0.5,
        })
        .collect();
    let out = render(&bad, Region::whole(bad.len()), 1.0, 1.0);
    assert!(out.iter().all(|v| v.is_finite()));
    assert!(out.len().abs_diff(1024) <= 2);

    // Non-positive and non-finite controls.
    let source = sine(4096, 600.0, 0.8);
    let region = Region::whole(source.len());
    for (tempo, pitch) in [
        (0.0, 1.0),
        (-1.0, 1.0),
        (f32::NAN, 1.0),
        (f32::INFINITY, 1.0),
        (1.0, 0.0),
        (1.0, -2.0),
        (1.0, f32::NAN),
        (1.0, f32::INFINITY),
    ] {
        let out = render(&source, region, tempo, pitch);
        assert!(
            out.iter().all(|v| v.is_finite()),
            "tempo {tempo} pitch {pitch}"
        );
        assert!(
            out.len().abs_diff(4096) <= 2,
            "tempo {tempo} pitch {pitch}: len {}",
            out.len()
        );
    }
}

#[test]
fn sample_window_matches_tape_region_loop_and_fade_rules() {
    let sample: Vec<f32> = (0..1000).map(|i| (i as f32 / 1000.0) + 1.0).collect();

    // One-shot region: logical position 0 is region.start, fractional linear
    // interpolation, and an end fade that reaches zero at the region end.
    let region = Region {
        start: 100.0,
        end: 900.0,
        sustain: None,
    };
    let window = SampleWindow::new(&sample, region, 100.0);
    assert_eq!(window.span(), 800.0);
    assert!(!window.is_looped());
    assert_eq!(window.read(0.0), Some(sample[100]));
    let expected = sample[110] + (sample[111] - sample[110]) * 0.25;
    assert_eq!(window.read(10.25), Some(expected));
    let near_end = window.read(800.0 - 1.0).unwrap();
    assert!(near_end > 0.0 && near_end < 0.05, "near end {near_end}");
    assert_eq!(window.read(800.0), None);
    assert_eq!(window.read(801.0), None);
    assert_eq!(window.read(-0.5), None);

    // Sustain loop: wraps at the loop end and crossfades across the seam
    // toward the material before the loop start.
    let looped = Region {
        start: 0.0,
        end: 1000.0,
        sustain: Some(Loop {
            start: 200.0,
            end: 400.0,
        }),
    };
    let window = SampleWindow::new(&sample, looped, 20.0);
    assert!(window.is_looped());
    assert_eq!(window.span(), 1000.0);
    assert_eq!(window.read(10.0), Some(sample[10]));
    assert_eq!(window.read(250.0), Some(sample[250]));
    // Loop length 200: position 450 wraps to 250.
    assert_eq!(window.read(450.0), Some(sample[250]));
    let seam = window.read(390.0).unwrap();
    let expected = sample[390] * 0.5 + sample[190] * 0.5;
    assert!(
        (seam - expected).abs() < 1e-5,
        "seam {seam} expected {expected}"
    );

    // A sustain starting at 0 has no material before the loop start to crossfade with.
    let zero_start = Region {
        start: 0.0,
        end: 1000.0,
        sustain: Some(Loop {
            start: 0.0,
            end: 100.0,
        }),
    };
    let window = SampleWindow::new(&sample, zero_start, 20.0);
    assert!(window.is_looped());
    assert_eq!(window.read(50.0), Some(sample[50]));
    assert_eq!(window.read(150.0), Some(sample[50]));

    // Malformed sustain loops (empty or reversed) read nothing rather than wrapping.
    for sustain in [
        Loop {
            start: 400.0,
            end: 400.0,
        },
        Loop {
            start: 400.0,
            end: 300.0,
        },
    ] {
        let malformed = Region {
            start: 0.0,
            end: 1000.0,
            sustain: Some(sustain),
        };
        let window = SampleWindow::new(&sample, malformed, 20.0);
        assert!(!window.is_looped());
        assert_eq!(window.read(10.0), None);
    }
}
#[test]
fn sample_window_fades_are_exact_f64_values_rounded_once() {
    // One-shot end fade: the rule was refactored out of the old f32 `voice.rs::read_sample`
    // One-shot end fade: the rule was refactored out of the old f32 `voice.rs::read_sample`
    // into `f64` intermediates rounded once. 0.1f32 is chosen so the f32 and f64 products round
    // differently, pinning the single-rounding result so the arithmetic cannot drift.
    let sample = vec![0.1f32; 100];
    let one_shot = SampleWindow::new(
        &sample,
        Region {
            start: 0.0,
            end: 100.0,
            sustain: None,
        },
        10.0,
    );
    assert_eq!(
        one_shot.read(90.0),
        Some(0.1f32),
        "fade starts at full level"
    );
    assert_eq!(
        one_shot.read(97.0),
        Some(((0.1f32 as f64) * (3.0f64 / 10.0)) as f32),
        "one-shot end fade is value * remaining / fade_len"
    );
    assert_eq!(
        one_shot.read(99.0),
        Some(((0.1f32 as f64) * (1.0f64 / 10.0)) as f32),
        "one-shot end fade approaches zero at the region end"
    );

    // Loop crossfade: the last 10 ms blends the loop's end toward the material one loop
    // length before it, with the same f64 mix rule.
    let mut looped_sample = vec![0.7f32; 200];
    looped_sample[43] = 0.2f32;
    looped_sample[49] = 0.2f32;
    let looped = SampleWindow::new(
        &looped_sample,
        Region {
            start: 0.0,
            end: 200.0,
            sustain: Some(Loop {
                start: 50.0,
                end: 100.0,
            }),
        },
        10.0,
    );
    assert_eq!(
        looped.read(90.0),
        Some(0.7f32),
        "loop fade starts in the loop"
    );
    let weight = 3.0f64 / 10.0;
    let expected_loop = ((0.7f32 as f64) * (1.0 - weight) + (0.2f32 as f64) * weight) as f32;
    assert_eq!(
        looped.read(93.0),
        Some(expected_loop),
        "loop crossfade blends toward the material before the loop start"
    );
    assert_eq!(
        looped.read(99.0),
        Some(((0.7f32 as f64) * (1.0 - 9.0f64 / 10.0) + (0.2f32 as f64) * (9.0f64 / 10.0)) as f32),
        "loop crossfade approaches the behind material at the loop end"
    );
}

#[test]
fn reset_rearms_the_attack() {
    let source = sine(24_000, 600.0, 0.8);
    let region = Region::whole(source.len());
    let window = SampleWindow::new(&source, region, FADE);
    let mut engine = Wsola::new(SR);

    let first: Vec<f32> = (0..500)
        .map(|_| engine.next_sample(&window, 1.0, 1.0).sample)
        .collect();
    for _ in 0..5_000 {
        engine.next_sample(&window, 1.0, 1.0);
    }
    engine.reset();
    let again: Vec<f32> = (0..500)
        .map(|_| engine.next_sample(&window, 1.0, 1.0).sample)
        .collect();
    assert_eq!(first, again);

    let mut fresh = Wsola::new(SR);
    let fresh_first: Vec<f32> = (0..500)
        .map(|_| fresh.next_sample(&window, 1.0, 1.0).sample)
        .collect();
    assert_eq!(first, fresh_first);
    assert!(again.iter().take(48).any(|v| v.abs() > 0.01));
}

#[test]
fn one_shot_tail_is_read_when_tempo_exceeds_pitch() {
    // A loud marker in the last 10 ms of the source must reach the output at tempo 2 / pitch 1,
    // where the truncated final grain would otherwise start past the source end.
    let mut source = vec![0.0f32; 24_000];
    let marker_start = source.len() - 480;
    for slot in source.iter_mut().skip(marker_start) {
        *slot = 0.8;
    }
    let out = render(&source, Region::whole(source.len()), 2.0, 1.0);
    assert!(out.len().abs_diff(12_000) <= 2, "len {}", out.len());
    let tail_peak = out[out.len() - 480..]
        .iter()
        .fold(0.0f32, |peak, value| peak.max(value.abs()));
    assert!(tail_peak > 0.02, "tail marker missing, peak {tail_peak}");
}

#[test]
fn one_shot_stop_fade_reaches_near_zero() {
    let source = sine(24_000, 600.0, 0.8);
    for tempo in [0.5f32, 1.0, 2.0] {
        let out = render(&source, Region::whole(source.len()), tempo, 1.0);
        let last = *out.last().unwrap();
        assert!(last.abs() < 0.02, "tempo {tempo}: final sample {last}");
    }
}

#[test]
fn wsola_new_survives_invalid_sample_rates() {
    let source = sine(2048, 600.0, 0.8);
    let window = SampleWindow::new(&source, Region::whole(source.len()), FADE);
    for sample_rate in [
        0.0f32,
        -48_000.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut engine = Wsola::new(sample_rate);
        let mut finished = false;
        for _ in 0..10_000 {
            let tick = engine.next_sample(&window, 1.0, 1.0);
            assert!(tick.sample.is_finite(), "sample rate {sample_rate}");
            if tick.finished {
                finished = true;
                break;
            }
        }
        assert!(finished, "sample rate {sample_rate} did not finish");
    }
}

/// Deterministic white noise, so non-periodic cases are reproducible.
fn noise(len: usize) -> Vec<f32> {
    let mut state = 0x1234_5678u32;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state as f32 / u32::MAX as f32) * 2.0 - 1.0
        })
        .collect()
}

/// A three-tone, non-periodic-across-grains source (950 Hz is not harmonically related to 300/600).
fn multi_tone(len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let t = i as f32 / SR;
            0.5 * (2.0 * PI * 300.0 * t).sin()
                + 0.3 * (2.0 * PI * 600.0 * t).sin()
                + 0.2 * (2.0 * PI * 950.0 * t).sin()
        })
        .collect()
}

fn max_jump(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max)
}

fn short_rms_range(samples: &[f32], window: usize) -> (f64, f64) {
    let values: Vec<f64> = samples.chunks(window).map(rms).collect();
    let low = values.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let high = values.iter().fold(0.0f64, |a, &b| a.max(b));
    (low, high)
}

fn last_audible(samples: &[f32]) -> usize {
    samples
        .iter()
        .rposition(|value| value.abs() > 0.05)
        .map_or(0, |index| index + 1)
}

#[test]
fn non_periodic_noise_keeps_length_level_and_overlap_continuity() {
    let source = noise(24_000);
    let base_rms = rms(&source);
    let base_jump = max_jump(&source);
    for (tempo, pitch) in [(2.0f32, 1.0f32), (1.0, 2.0), (0.5, 1.0)] {
        let out = render(&source, Region::whole(source.len()), tempo, pitch);
        let expected = (source.len() as f64 / f64::from(tempo)) as usize;
        assert!(
            out.len().abs_diff(expected) <= 2,
            "tempo {tempo} pitch {pitch}: len {} expected {expected}",
            out.len()
        );
        let middle = &out[out.len() / 10..out.len() * 9 / 10];
        let level = rms(middle);
        // Overlapping uncorrelated grains lower RMS by about 0.87 (-1.2 dB): bounded, never silent, never louder.
        assert!(
            level > base_rms * 0.8 && level < base_rms * 1.05,
            "tempo {tempo} pitch {pitch}: rms {level} vs source {base_rms}"
        );
        let (low, high) = short_rms_range(middle, 480);
        assert!(
            low > base_rms * 0.65 && high < base_rms * 1.1,
            "tempo {tempo} pitch {pitch}: short-window rms {low}..{high} vs source {base_rms}"
        );
        assert!(
            max_jump(&out) <= base_jump * 1.1,
            "tempo {tempo} pitch {pitch}: jump {} vs source {base_jump}",
            max_jump(&out)
        );
    }
}

#[test]
fn non_periodic_multitone_keeps_its_spectral_peaks() {
    let source = multi_tone(24_000);
    let base_rms = rms(&source);
    for (tempo, pitch) in [(2.0f32, 1.0f32), (1.0, 2.0), (0.5, 1.0)] {
        let out = render(&source, Region::whole(source.len()), tempo, pitch);
        let expected = (source.len() as f64 / f64::from(tempo)) as usize;
        assert!(
            out.len().abs_diff(expected) <= 2,
            "tempo {tempo} pitch {pitch}: len {} expected {expected}",
            out.len()
        );
        let middle = &out[out.len() / 10..out.len() * 9 / 10];
        for (source_hz, expected_amp) in [(300.0f32, 0.5f32), (600.0, 0.3), (950.0, 0.2)] {
            let measured = amplitude_at(middle, source_hz * pitch);
            assert!(
                (measured - expected_amp).abs() < 0.03,
                "tempo {tempo} pitch {pitch}: {} Hz amp {measured} expected {expected_amp}",
                source_hz * pitch
            );
        }
        assert!(
            (rms(middle) - base_rms).abs() < 0.03,
            "tempo {tempo} pitch {pitch}: rms {} vs {base_rms}",
            rms(middle)
        );
    }
}

#[test]
fn non_periodic_burst_starts_and_ends_at_the_scaled_time() {
    // A burst of noise from 0.25 s to 0.333 s in a 0.5 s file. With pitch independent of duration, the burst's
    // output time is `source / tempo`, including at pitch 2 where the waveform itself is resampled faster.
    let mut source = vec![0.0f32; 24_000];
    let noise = noise(24_000);
    source[12_000..16_000].copy_from_slice(&noise[12_000..16_000]);
    let tolerance = 900usize;
    for (tempo, pitch) in [(2.0f32, 1.0f32), (1.0, 2.0), (0.5, 1.0)] {
        let out = render(&source, Region::whole(source.len()), tempo, pitch);
        let onset = out
            .iter()
            .position(|value| value.abs() > 0.05)
            .unwrap_or(out.len());
        let ended = last_audible(&out);
        let expected_onset = (12_000.0 / f64::from(tempo)) as usize;
        let expected_end = (16_000.0 / f64::from(tempo)) as usize;
        assert!(
            onset.abs_diff(expected_onset) <= tolerance,
            "tempo {tempo} pitch {pitch}: onset {onset} expected {expected_onset}"
        );
        assert!(
            ended.abs_diff(expected_end) <= tolerance,
            "tempo {tempo} pitch {pitch}: end {ended} expected {expected_end}"
        );
    }
}

#[test]
fn region_is_looped_rejects_malformed_sustain_loops() {
    assert!(!Region::whole(1000).is_looped());
    let valid = Region {
        start: 0.0,
        end: 1000.0,
        sustain: Some(Loop {
            start: 200.0,
            end: 400.0,
        }),
    };
    assert!(valid.is_looped());
    for sustain in [
        Loop {
            start: 400.0,
            end: 400.0,
        },
        Loop {
            start: 400.0,
            end: 300.0,
        },
        Loop {
            start: f32::NAN,
            end: 400.0,
        },
        Loop {
            start: 100.0,
            end: f32::INFINITY,
        },
    ] {
        let malformed = Region {
            start: 0.0,
            end: 1000.0,
            sustain: Some(sustain),
        };
        assert!(!malformed.is_looped(), "malformed {sustain:?}");
        assert!(!SampleWindow::new(&[0.0; 1000], malformed, 20.0).is_looped());
    }
}
