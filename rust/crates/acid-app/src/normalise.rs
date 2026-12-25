//! The level a sample lands at when it is imported: peak-normalised to [`CEILING`], and optionally lifted to
//! [`MAX_RMS`] through an offline lookahead limiter that never lets a sample past the ceiling.
//!
//! One module owns the number and both algorithms, so the samplers' ten-second slice and the RE-PLAYER's whole file
//! cannot drift apart.

use std::collections::VecDeque;

/// The two normalise choices an import door offers, in the order the sample browser's key cycles them.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Normalise {
    /// Peak-normalise to [`CEILING`]: the existing import behaviour.
    #[default]
    Standard,
    /// Peak-normalise to [`CEILING`], then raise a quiet body to [`MAX_RMS`] under a limiter.
    Max,
}

impl Normalise {
    /// Every mode, in the order the key cycles them.
    pub const ALL: [Normalise; 2] = [Normalise::Standard, Normalise::Max];

    /// Where this mode sits in [`Self::ALL`] — derived, never a second positional list.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|mode| *mode == self)
            .expect("every mode is in ALL")
    }

    /// The word the face and the notices spell: `STD` or `MAX`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "STD",
            Self::Max => "MAX",
        }
    }

    /// The next mode the key selects.
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }
}

/// The peak every imported sample is held under.
pub const CEILING: f32 = 0.89;

/// The RMS [`Normalise::Max`] lifts a quieter body to (`-12 dBFS`).
pub const MAX_RMS: f32 = 0.25;

/// The lookahead half-window, in seconds: 5 ms either side of each sample.
const LOOKAHEAD_SECONDS: f32 = 0.005;

/// Normalise `samples` in place to `mode` at `rate`, answering `false` — and leaving the slice untouched — for an
/// empty slice, a slice holding a non-finite sample, or one with no finite positive peak to scale.
pub fn apply(samples: &mut [f32], rate: f32, mode: Normalise) -> bool {
    if samples.is_empty() || samples.iter().any(|value| !value.is_finite()) {
        return false;
    }
    let peak = samples
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if peak <= 0.0 {
        return false;
    }
    let gain = CEILING / peak;
    if !gain.is_finite() {
        return false;
    }
    for value in samples.iter_mut() {
        *value *= gain;
    }
    match mode {
        Normalise::Standard => true,
        Normalise::Max => {
            limit_to_target_rms(samples, rate);
            true
        }
    }
}

/// Raise a peak-normalised slice to [`MAX_RMS`] when its RMS is below that, holding every sample under [`CEILING`].
///
/// A slice already at or above the target — measured after the peak scale — is left exactly as `Standard` left it.
fn limit_to_target_rms(samples: &mut [f32], rate: f32) {
    let count = samples.len() as f64;
    let energy: f64 = samples
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum();
    let rms = (energy / count).sqrt();
    if !rms.is_finite() || rms >= f64::from(MAX_RMS) {
        return;
    }
    let gain = f64::from(MAX_RMS) / rms;
    if !gain.is_finite() {
        return;
    }
    let gain = gain as f32;
    if !gain.is_finite() {
        return;
    }
    for value in samples.iter_mut() {
        *value *= gain;
    }

    // The gain each sample may take and still sit at the ceiling, then the symmetric sliding minimum held for the
    // lookahead window either side, then the average of that minimum — so the envelope never exceeds any peak's gain
    // inside its own window and the ceiling cannot be crossed. The final clamp is only the float-rounding guard.
    let desired: Vec<f32> = samples
        .iter()
        .map(|value| {
            let magnitude = value.abs();
            if magnitude > CEILING {
                CEILING / magnitude
            } else {
                1.0
            }
        })
        .collect();
    let radius = lookahead_radius(rate, samples.len());
    let min_env = sliding_min(&desired, radius);
    let mut prefix = Vec::with_capacity(samples.len() + 1);
    prefix.push(0.0_f64);
    for value in &min_env {
        let next = prefix[prefix.len() - 1] + f64::from(*value);
        prefix.push(next);
    }
    let last = samples.len() - 1;
    for (index, value) in samples.iter_mut().enumerate() {
        let low = index.saturating_sub(radius);
        let high = (index + radius).min(last);
        let average = (prefix[high + 1] - prefix[low]) / (high - low + 1) as f64;
        *value = (*value * average as f32).clamp(-CEILING, CEILING);
    }
}

/// The lookahead half-window in samples: 5 ms at `rate`, at least one sample and never wider than the slice.
fn lookahead_radius(rate: f32, len: usize) -> usize {
    let rate = rate.max(1.0);
    ((LOOKAHEAD_SECONDS * rate).round() as usize)
        .min(len)
        .max(1)
}

/// The minimum of `values` over the symmetric window `index - radius ..= index + radius`, clamped to the slice, in
/// O(n) with a monotonic deque of indices.
fn sliding_min(values: &[f32], radius: usize) -> Vec<f32> {
    let mut out = vec![1.0_f32; values.len()];
    let mut window: VecDeque<usize> = VecDeque::new();
    let mut next = 0usize;
    let last = values.len() - 1;
    for (index, slot) in out.iter_mut().enumerate() {
        let high = (index + radius).min(last);
        while next <= high {
            while window.back().is_some_and(|&at| values[at] >= values[next]) {
                window.pop_back();
            }
            window.push_back(next);
            next += 1;
        }
        let low = index.saturating_sub(radius);
        while window.front().is_some_and(|&at| at < low) {
            window.pop_front();
        }
        if let Some(&at) = window.front() {
            *slot = values[at];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn sine(hz: f32, seconds: f32, amplitude: f32) -> Vec<f32> {
        let count = (seconds * RATE) as usize;
        (0..count)
            .map(|at| amplitude * (core::f32::consts::TAU * hz * at as f32 / RATE).sin())
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples
            .iter()
            .fold(0.0_f32, |worst, value| worst.max(value.abs()))
    }

    /// A quiet body with a few high peaks: a crest factor well over 20 dB, so `STD` leaves the body low.
    fn high_crest(seconds: f32) -> Vec<f32> {
        let mut samples = sine(220.0, seconds, 0.02);
        let stride = samples.len() / 8;
        for k in 1..=8 {
            samples[k * stride - 1] = 0.5;
        }
        samples
    }

    #[test]
    fn the_mode_catalogue_is_consistent() {
        assert_eq!(Normalise::ALL.len(), 2, "two modes");
        for (at, mode) in Normalise::ALL.iter().enumerate() {
            assert_eq!(mode.index(), at, "index derives from ALL");
            assert_eq!(
                mode.next().index(),
                (at + 1) % Normalise::ALL.len(),
                "next walks ALL in order"
            );
        }
        assert_eq!(Normalise::Standard.label(), "STD");
        assert_eq!(Normalise::Max.label(), "MAX");
        assert_ne!(Normalise::Standard.label(), Normalise::Max.label());
    }

    #[test]
    fn standard_peak_normalises_to_the_ceiling() {
        let mut samples = sine(220.0, 1.0, 0.2);
        assert!(apply(&mut samples, RATE, Normalise::Standard));
        let loudest = peak(&samples);
        assert!(
            (loudest - CEILING).abs() < 1e-6,
            "peak is {loudest}, not {CEILING}"
        );
        assert!(samples.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn max_lifts_a_quiet_high_crest_signal_and_never_exceeds_the_ceiling() {
        let original = high_crest(1.0);
        let mut standard = original.clone();
        let mut maximum = original.clone();
        assert!(apply(&mut standard, RATE, Normalise::Standard));
        assert!(apply(&mut maximum, RATE, Normalise::Max));

        let std_rms = rms(&standard);
        let max_rms = rms(&maximum);
        assert!(std_rms > 0.0);
        assert!(
            max_rms > std_rms * 10f32.powf(2.0 / 20.0),
            "MAX should lift the body by at least 2 dB: STD {std_rms}, MAX {max_rms}"
        );
        assert!(
            max_rms > std_rms + 0.05,
            "MAX body {max_rms} against STD body {std_rms}"
        );
        assert!(maximum.iter().all(|value| value.is_finite()));
        let loudest = peak(&maximum);
        assert!(
            loudest <= CEILING,
            "a MAX sample reached {loudest}, above {CEILING}"
        );

        // STD is exactly the plain peak scale, untouched by the MAX pass.
        let scale = CEILING / peak(&original);
        for (value, expected) in standard.iter().zip(original.iter()) {
            assert!(
                (value - expected * scale).abs() < 1e-6,
                "STD sample {value} is not {expected} * {scale}"
            );
        }
    }

    #[test]
    fn max_leaves_an_already_loud_signal_at_the_standard_result() {
        let original = sine(100.0, 1.0, 1.0);
        let mut standard = original.clone();
        let mut maximum = original.clone();
        assert!(apply(&mut standard, RATE, Normalise::Standard));
        assert!(
            rms(&standard) >= MAX_RMS,
            "the test signal should already sit above the target: {}",
            rms(&standard)
        );
        assert!(apply(&mut maximum, RATE, Normalise::Max));
        assert_eq!(maximum, standard, "MAX leaves a loud signal alone");
    }

    #[test]
    fn silence_empty_and_non_finite_inputs_are_refused() {
        let mut empty: [f32; 0] = [];
        for mode in Normalise::ALL {
            assert!(!apply(&mut empty, RATE, mode), "an empty slice is refused");
        }

        let silence = vec![0.0_f32; 64];
        for mode in Normalise::ALL {
            let mut copy = silence.clone();
            assert!(!apply(&mut copy, RATE, mode), "silence is refused");
            assert_eq!(copy, silence, "silence is left untouched");
        }

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let original = [0.5_f32, bad, 0.25_f32];
            for mode in Normalise::ALL {
                let mut copy = original;
                assert!(!apply(&mut copy, RATE, mode), "{bad} is refused");
                assert_eq!(copy[0], 0.5, "the slice is left untouched");
                assert_eq!(copy[2], 0.25, "the slice is left untouched");
                assert_eq!(copy[1].is_nan(), bad.is_nan(), "{bad} stays as it came");
                if !bad.is_nan() {
                    assert_eq!(copy[1], bad);
                }
            }
        }

        // Short and odd lengths do not panic and stay under the ceiling.
        let one = [0.5_f32];
        for mode in Normalise::ALL {
            let mut copy = one;
            assert!(
                apply(&mut copy, RATE, mode),
                "a one-sample input is applied"
            );
            assert!(copy[0].is_finite() && copy[0].abs() <= CEILING);
        }
        let odd: Vec<f32> = (0..999).map(|at| 0.3 * (at as f32 * 0.37).sin()).collect();
        for mode in Normalise::ALL {
            let mut copy = odd.clone();
            assert!(apply(&mut copy, RATE, mode), "an odd length is applied");
            assert!(
                copy.iter()
                    .all(|value| value.is_finite() && value.abs() <= CEILING),
                "an odd length stays finite and under the ceiling"
            );
        }
    }

    #[test]
    fn the_limiter_keeps_a_single_spike_under_the_ceiling() {
        let mut original = vec![0.01_f32; 48_000];
        original[24_000] = 1.0;
        let mut standard = original.clone();
        let mut maximum = original.clone();
        assert!(apply(&mut standard, RATE, Normalise::Standard));
        assert!(apply(&mut maximum, RATE, Normalise::Max));

        assert!(maximum.iter().all(|value| value.is_finite()));
        for value in &maximum {
            assert!(value.abs() <= CEILING, "a MAX sample reached {value}");
        }
        assert!(
            maximum[100] > standard[100] + 0.05,
            "the body is lifted: STD {}, MAX {}",
            standard[100],
            maximum[100]
        );
        assert!(
            maximum[24_000].abs() <= CEILING,
            "the spike is held under the ceiling: {}",
            maximum[24_000]
        );
    }

    #[test]
    fn a_very_short_rate_still_limits_under_the_ceiling() {
        let mut samples = vec![0.001_f32; 64];
        samples[32] = 1.0;
        assert!(apply(&mut samples, 1.0, Normalise::Max));
        assert!(
            samples
                .iter()
                .all(|value| value.is_finite() && value.abs() <= CEILING),
            "a short rate is finite and under the ceiling"
        );
    }
}
