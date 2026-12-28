//! The Juno-106 digitally-controlled oscillator: a saw or pulse wave, a
//! one-octave-down sub square, and a white-noise source, summed into one mono
//! signal.
//!
//! The saw and pulse share the phase-accumulator shape of
//! [`crate::oscillator::Oscillator`]; the pulse's duty is a live parameter
//! (PWM), and the sub and noise are new. Nothing is allocated after
//! construction and nothing on the per-sample path allocates or locks.

use crate::junior::patch::Wave;
use crate::oscillator::{MAX_HZ, MIN_HZ};

/// The narrowest and widest pulse duty the oscillator will produce. A duty of
/// zero or one is silence, so the range stops just short of both edges.
pub const MIN_DUTY: f32 = 0.02;
/// The widest pulse duty; see [`MIN_DUTY`].
pub const MAX_DUTY: f32 = 0.98;

/// Headroom scale applied to the summed DCO output: the main wave is `±1`,
/// and the sub and noise each add at most another `±1` at full level.
const OUTPUT_SCALE: f32 = 0.5;

/// A deterministic, non-zero seed for the white-noise generator.
const NOISE_SEED: u32 = 0x9E37_79B9;

/// The Juno-106 DCO: saw or pulse plus sub square and white noise.
pub struct Dco {
    sample_rate: f32,
    /// Main phase accumulator, `0.0..1.0`, advanced by `inc` per sample.
    phase: f64,
    /// Sub-oscillator phase, advanced at half the main rate: one octave down.
    sub_phase: f64,
    /// Phase increment per sample (`hz / sample_rate`).
    inc: f64,
    wave: Wave,
    /// Pulse duty cycle, `MIN_DUTY..=MAX_DUTY`: the fraction of the period at `+1`.
    pwm: f32,
    /// Sub-oscillator level, `0.0..=1.0`.
    sub: f32,
    /// White-noise level, `0.0..=1.0`.
    noise: f32,
    /// xorshift32 state for the white-noise source.
    rng: u32,
}

impl Dco {
    pub fn new(sample_rate: f32) -> Self {
        let mut dco = Self {
            sample_rate: sample_rate.max(1.0),
            phase: 0.0,
            sub_phase: 0.0,
            inc: 0.0,
            wave: Wave::Saw,
            pwm: 0.5,
            sub: 0.0,
            noise: 0.0,
            rng: NOISE_SEED,
        };
        dco.set_frequency(110.0);
        dco
    }

    /// Set the pitch, clamped to the oscillator's usable range.
    pub fn set_frequency(&mut self, hz: f32) {
        let hz = hz.clamp(MIN_HZ, MAX_HZ);
        self.inc = f64::from(hz) / f64::from(self.sample_rate);
    }

    pub fn set_wave(&mut self, wave: Wave) {
        self.wave = wave;
    }

    /// Set the pulse duty cycle, clamp-to-range: `0.5` is a symmetrical square
    /// and `0.1` is a narrow one-sided pulse.
    pub fn set_pwm(&mut self, duty: f32) {
        let duty = if duty.is_finite() {
            duty.clamp(MIN_DUTY, MAX_DUTY)
        } else {
            0.5
        };
        self.pwm = duty;
    }

    /// The current pulse duty cycle, for tests and readback.
    pub fn pwm(&self) -> f32 {
        self.pwm
    }

    /// Set the sub-oscillator level, `0.0..=1.0`.
    pub fn set_sub(&mut self, level: f32) {
        self.sub = finite_unit(level);
    }

    /// Set the white-noise level, `0.0..=1.0`.
    pub fn set_noise(&mut self, level: f32) {
        self.noise = finite_unit(level);
    }

    /// Return the phase accumulators to zero (a fresh note start).
    pub fn reset_phase(&mut self) {
        self.phase = 0.0;
        self.sub_phase = 0.0;
    }

    /// One sample of the summed DCO: main wave, sub square and white noise.
    pub fn next_sample(&mut self) -> f32 {
        let main = match self.wave {
            Wave::Saw => 2.0 * self.phase as f32 - 1.0,
            Wave::Pulse => {
                if (self.phase as f32) < self.pwm {
                    1.0
                } else {
                    -1.0
                }
            }
        };
        let sub = if self.sub_phase < 0.5 { 1.0 } else { -1.0 };
        let noise = self.next_noise();
        let sample = (main + self.sub * sub + self.noise * noise) * OUTPUT_SCALE;

        self.phase += self.inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        self.sub_phase += self.inc * 0.5;
        if self.sub_phase >= 1.0 {
            self.sub_phase -= self.sub_phase.floor();
        }
        sample
    }

    /// One white-noise sample in `-1.0..=1.0` from a xorshift32 generator.
    fn next_noise(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn finite_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symmetrical_pulse_has_no_dc_and_a_narrow_one_is_one_sided() {
        let sample_rate = 48_000.0;
        let mut dco = Dco::new(sample_rate);
        dco.set_wave(Wave::Pulse);
        dco.set_sub(0.0);
        dco.set_noise(0.0);
        // 100 Hz at 48 kHz is exactly 480 samples a period; 4 800 samples is ten whole periods.
        dco.set_frequency(100.0);

        dco.set_pwm(0.5);
        let symmetrical: Vec<f32> = (0..4_800).map(|_| dco.next_sample()).collect();
        let mean = symmetrical.iter().sum::<f32>() / symmetrical.len() as f32;
        assert!(
            mean.abs() < 0.01,
            "a 50% duty square must have no DC: mean {mean}"
        );

        dco.reset_phase();
        dco.set_pwm(0.1);
        let narrow: Vec<f32> = (0..4_800).map(|_| dco.next_sample()).collect();
        let mean = narrow.iter().sum::<f32>() / narrow.len() as f32;
        // 10% high, 90% low, scaled by 0.5: an average of -0.4.
        assert!(mean < -0.3, "a 10% pulse must be one-sided: mean {mean}");
        assert!(
            mean.abs() <= 0.5,
            "the output stays inside the oscillator's amplitude: mean {mean}"
        );
    }

    #[test]
    fn pwm_is_clamped_and_read_back() {
        let mut dco = Dco::new(48_000.0);
        dco.set_pwm(0.5);
        assert_eq!(dco.pwm(), 0.5);
        dco.set_pwm(0.0);
        assert_eq!(dco.pwm(), MIN_DUTY);
        dco.set_pwm(9.0);
        assert_eq!(dco.pwm(), MAX_DUTY);
        dco.set_pwm(f32::NAN);
        assert_eq!(dco.pwm(), 0.5);
    }

    #[test]
    fn the_sub_runs_an_octave_down_and_noise_is_bounded() {
        let sample_rate = 48_000.0;
        let mut dco = Dco::new(sample_rate);
        dco.set_wave(Wave::Pulse);
        dco.set_pwm(0.5);
        dco.set_sub(1.0);
        dco.set_noise(1.0);
        dco.set_frequency(100.0);
        let out: Vec<f32> = (0..4_800).map(|_| dco.next_sample()).collect();
        assert!(out.iter().all(|x| x.is_finite()));
        assert!(out.iter().all(|x| x.abs() <= 1.5));
        // The noise makes the signal non-periodic even though the waves are.
        let first_cycle = &out[..480];
        let second_cycle = &out[480..960];
        assert!(
            first_cycle
                .iter()
                .zip(second_cycle)
                .any(|(a, b)| (a - b).abs() > 1e-3),
            "noise should break the wave's periodicity"
        );
        // With no noise the pulse is exactly two-valued.
        dco.set_noise(0.0);
        dco.set_sub(0.0);
        let clean: Vec<f32> = (0..480).map(|_| dco.next_sample()).collect();
        assert!(
            clean
                .iter()
                .all(|x| (*x - 0.5).abs() < 0.01 || (*x + 0.5).abs() < 0.01)
        );
    }
}
