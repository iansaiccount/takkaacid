//! The Juno-106's 24 dB/oct cascaded-OTA low-pass: four one-pole stages in
//! series with a resonance feedback path from the last stage.
//!
//! This is deliberately a different filter from [`crate::filter::LadderFilter`]:
//! that one solves a zero-delay-feedback (TPT) ladder in closed form, while
//! this is the straightforward cascade plus feedback the OTA topology gives —
//! each stage is a one-pole low-pass and the feedback uses the previous output.
//! The feedback gain is bounded by an OTA-style saturation so the delayed
//! feedback path cannot run away near the top of the cutoff range.

use crate::filter::MIN_CUTOFF_HZ;

/// Feedback at `resonance = 1.0`. The four-pole cascade's phase reaches 180°
/// at a gain of 1/4, so a feedback below 4 is what makes the resonance a peak
/// rather than self-oscillation.
const MAX_FEEDBACK: f32 = 3.5;

/// The feedback current is clamped to this magnitude, standing in for the OTA
/// saturating when the loop is driven hard. It bounds the cascade near
/// Nyquist, where the one-sample feedback delay otherwise reduces the
/// stability margin.
const MAX_FEEDBACK_CURRENT: f32 = 4.0;

/// The Juno-106 24 dB/oct low-pass: a four-stage one-pole cascade with a
/// resonance feedback path.
pub struct OtaFilter {
    sample_rate: f32,
    cutoff_hz: f32,
    resonance: f32,
    /// One-pole coefficient for every stage, rebuilt when the cutoff is set.
    g: f32,
    /// Resonance feedback gain, `0.0..=MAX_FEEDBACK`.
    k: f32,
    /// Stage state, one per pole; `z[3]` is the cascade's previous output and
    /// the feedback source.
    z: [f32; 4],
}

impl OtaFilter {
    pub fn new(sample_rate: f32) -> Self {
        let mut filter = Self {
            sample_rate: sample_rate.max(1.0),
            cutoff_hz: 1_000.0,
            resonance: 0.0,
            g: 0.0,
            k: 0.0,
            z: [0.0; 4],
        };
        filter.set_cutoff_hz(1_000.0);
        filter
    }

    /// Cutoff in hertz, clamped to the same usable range the ladder uses:
    /// [`MIN_CUTOFF_HZ`] to `0.45 * sample_rate`.
    pub fn set_cutoff_hz(&mut self, hz: f32) {
        let max = 0.45 * self.sample_rate;
        let hz = hz.clamp(MIN_CUTOFF_HZ, max.max(MIN_CUTOFF_HZ));
        self.cutoff_hz = hz;
        self.g = 1.0 - (-core::f32::consts::TAU * hz / self.sample_rate).exp();
    }

    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    /// Resonance in `0.0..=1.0`; the top of the range lifts the cutoff by
    /// about 8× and sits just short of self-oscillation.
    pub fn set_resonance(&mut self, resonance: f32) {
        self.resonance = if resonance.is_finite() {
            resonance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.k = MAX_FEEDBACK * self.resonance;
    }

    pub fn resonance(&self) -> f32 {
        self.resonance
    }

    pub fn reset(&mut self) {
        self.z = [0.0; 4];
    }

    /// One sample through the four cascaded one-pole stages with resonance
    /// feedback.
    pub fn process(&mut self, x: f32) -> f32 {
        let feedback = (self.k * self.z[3]).clamp(-MAX_FEEDBACK_CURRENT, MAX_FEEDBACK_CURRENT);
        let mut v = x - feedback;
        let g = self.g;
        for state in &mut self.z {
            let y = *state + g * (v - *state);
            *state = y;
            v = y;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::rms;

    fn sine_rms(cutoff: f32, resonance: f32, hz: f32) -> f32 {
        let sample_rate = 48_000.0;
        let mut f = OtaFilter::new(sample_rate);
        f.set_cutoff_hz(cutoff);
        f.set_resonance(resonance);
        let out: Vec<f32> = (0..48_000)
            .map(|i| {
                let x = 0.5 * (core::f32::consts::TAU * hz * i as f32 / sample_rate).sin();
                f.process(x)
            })
            .collect();
        rms(&out[24_000..])
    }

    #[test]
    fn ota_passes_dc_at_low_cutoff_and_attenuates_above_it() {
        let sample_rate = 48_000.0;
        // DC at a low cutoff settles at the input value: four unity-gain
        // one-pole stages with no resonance.
        let mut f = OtaFilter::new(sample_rate);
        f.set_cutoff_hz(200.0);
        f.set_resonance(0.0);
        let mut last = 0.0;
        for _ in 0..48_000 {
            last = f.process(0.25);
        }
        assert!((last - 0.25).abs() < 0.01, "dc gain was {last}");

        // A tone below the cutoff passes; a tone four times above it is cut
        // hard by the 24 dB/oct slope.
        let through = sine_rms(1_000.0, 0.0, 250.0);
        let blocked = sine_rms(1_000.0, 0.0, 4_000.0);
        assert!(through > 0.25, "below cutoff should pass: {through}");
        assert!(
            blocked < through * 0.05,
            "above cutoff should be attenuated: {through} -> {blocked}"
        );
    }

    #[test]
    fn ota_resonance_lifts_the_cutoff_gain() {
        let flat = sine_rms(1_000.0, 0.0, 1_000.0);
        let peak = sine_rms(1_000.0, 0.9, 1_000.0);
        assert!(
            peak > flat * 2.5,
            "resonance should lift the near-cutoff gain: {flat} -> {peak}"
        );
    }

    #[test]
    fn ota_cutoff_and_resonance_clamp_and_reset_clears_the_tail() {
        let mut f = OtaFilter::new(48_000.0);
        f.set_cutoff_hz(0.0);
        assert_eq!(f.cutoff_hz(), MIN_CUTOFF_HZ);
        f.set_cutoff_hz(1_000_000.0);
        assert!((f.cutoff_hz() - 0.45 * 48_000.0).abs() < 0.01);
        f.set_resonance(9.0);
        assert_eq!(f.resonance(), 1.0);
        f.set_resonance(-1.0);
        assert_eq!(f.resonance(), 0.0);

        f.set_cutoff_hz(2_000.0);
        for _ in 0..1_000 {
            f.process(0.5);
        }
        f.reset();
        assert_eq!(f.process(0.0), 0.0);
    }

    #[test]
    fn ota_stays_finite_at_full_resonance_across_the_cutoff_range() {
        for cutoff in [20.0, 1_000.0, 10_000.0, 21_600.0] {
            let sample_rate = 48_000.0;
            let mut f = OtaFilter::new(sample_rate);
            f.set_cutoff_hz(cutoff);
            f.set_resonance(1.0);
            for i in 0..4_800 {
                let x = 0.8 * (core::f32::consts::TAU * 440.0 * i as f32 / sample_rate).sin();
                let y = f.process(x);
                assert!(y.is_finite(), "cutoff {cutoff} produced {y}");
                assert!(y.abs() < 20.0, "cutoff {cutoff} ran away to {y}");
            }
        }
    }
}
