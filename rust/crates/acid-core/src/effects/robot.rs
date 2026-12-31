//! The console's `ROBOT`: a fixed 1970s robot-voice vocoder, mono in and stereo out, nothing allocated after `new`.
//!
//! `ROBOT` is the [`Vocoder`] with its tuning nailed down: the same 16-band analysis/synthesis bank at a sharper band Q
//! ([`ROBOT_Q`]), a fast envelope attack ([`ROBOT_ATTACK_MS`]) and a crisp release ([`ROBOT_RELEASE_MS`]). Only
//! `SOURCE`, `MIX` and `SHIFT` are exposed; the three tuning knobs behind them are fixed here, so the wrapper reads
//! `knobs[0..3]` and ignores the rest of the slot's nine.

use std::sync::Arc;

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::vocoder::{
    MAX_ATTACK_MS, MAX_ENVELOPE_MS, MAX_Q, MIN_ATTACK_MS, MIN_ENVELOPE_MS, MIN_Q, ModSource,
    Vocoder,
};

/// The fixed envelope follower attack, in milliseconds: fast enough to articulate consonants.
pub const ROBOT_ATTACK_MS: f32 = 8.0;

/// The fixed envelope follower release, in milliseconds: short enough to gate between syllables.
pub const ROBOT_RELEASE_MS: f32 = 25.0;

/// The fixed band-pass Q: narrower than the vocoder's default, for a nasal, mechanical bite.
pub const ROBOT_Q: f32 = 6.0;

/// The log-spaced position of `value` between `min` and `max`, clamped to `0..=1`. The vocoder maps a position back
/// with `min * (max / min).powf(position)`, so this is its inverse and unnormalised: the value need not lie in the
/// range.
fn log_position(value: f32, min: f32, max: f32) -> f32 {
    ((value / min).ln() / (max / min).ln()).clamp(0.0, 1.0)
}

/// A robot voice: the vocoder with its attack, release and Q fixed, reading only the `SOURCE`, `MIX` and `SHIFT`
/// knobs.
pub struct Robot {
    vocoder: Vocoder,
}

impl Robot {
    /// A robot switched off at `sample_rate`. The vocoder's two filter banks are laid out here; `process` allocates
    /// nothing.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            vocoder: Vocoder::new(sample_rate),
        }
    }

    /// Read the slot's controls once a block: `SOURCE` (`knobs[0]`), `MIX` (`knobs[1]`) and `SHIFT` (`knobs[2]`).
    /// Knobs 3..8 are ignored: the robot's attack, release and Q are fixed here.
    pub fn set(&mut self, p: &EffectParams) {
        self.vocoder.set(
            p.on,
            ModSource::from_position(p.knobs[0]),
            p.knobs[1],
            p.knobs[2],
            log_position(ROBOT_RELEASE_MS, MIN_ENVELOPE_MS, MAX_ENVELOPE_MS),
            log_position(ROBOT_Q, MIN_Q, MAX_Q),
            log_position(ROBOT_ATTACK_MS, MIN_ATTACK_MS, MAX_ATTACK_MS),
        );
    }

    /// Swap the looped `SAMPLE` modulator and restart it from the top. `None` is a silent modulator.
    pub fn set_sample(&mut self, sample: Option<Arc<[f32]>>) {
        self.vocoder.set_sample(sample);
    }

    /// Mono in, stereo out. `key` is the `DEVICE` modulator, passed through to the vocoder: an empty or short key
    /// falls back to the carrier's own input, so `DEVICE` with no key is self-vocoding.
    pub fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        self.vocoder.process(input, key, out_l, out_r);
    }

    /// Whether the next block would be exact silence.
    pub fn is_silent(&self) -> bool {
        self.vocoder.is_silent()
    }

    /// Forget the filters, envelopes and playhead. The controls and the sample are left alone.
    pub fn clear(&mut self) {
        self.vocoder.clear();
    }
}

// The trait methods delegate to the inherent ones above by full path, so they cannot resolve back to themselves.
impl Effect for Robot {
    fn set(&mut self, p: &EffectParams) {
        Robot::set(self, p);
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx) {
        Robot::process(self, input, ctx.key, out_l, out_r); // ctx.key is the DEVICE modulator, or empty
    }
    fn is_silent(&self) -> bool {
        Robot::is_silent(self)
    }
    fn clear(&mut self) {
        Robot::clear(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::MAX_KNOBS;
    use crate::pump::Beat;
    use crate::vocoder::band_centres;

    const SR: f32 = 48_000.0;

    fn sine(freq: f32, amplitude: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| {
                let t = i as f32 / SR;
                amplitude * (std::f32::consts::TAU * freq * t).sin()
            })
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
    }

    fn params(on: bool, knobs: [f32; MAX_KNOBS]) -> EffectParams {
        EffectParams {
            on,
            knobs,
            switches: [false; 2],
            mode: 0,
        }
    }

    fn run(robot: &mut Robot, input: &[f32], key: &[f32]) -> Vec<f32> {
        let mut left = vec![0.0; input.len()];
        let mut right = vec![0.0; input.len()];
        robot.process(input, key, &mut left, &mut right);
        left
    }

    #[test]
    fn robot_off_is_exact_silence() {
        let input = sine(band_centres()[4], 0.8, 1_024);
        let mut robot = Robot::new(SR);
        robot.set(&params(
            false,
            [0.0, 0.9, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ));
        let mut left = vec![1.0; input.len()];
        let mut right = vec![1.0; input.len()];
        robot.process(&input, &[], &mut left, &mut right);
        assert!(left.iter().all(|&s| s == 0.0));
        assert!(right.iter().all(|&s| s == 0.0));
        assert!(robot.is_silent());
    }

    #[test]
    fn robot_holds_the_carrier_level() {
        let n = 9_600;
        let input = sine(band_centres()[8], 0.5, n);
        let mut robot = Robot::new(SR);
        robot.set(&params(true, [0.0, 1.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        let out = run(&mut robot, &input, &[]);
        let input_rms = rms(&input[n / 2..]);
        let out_rms = rms(&out[n / 2..]);
        assert!(!robot.is_silent());
        assert!(out_rms > 0.0);
        assert!(
            out_rms > 0.5 * input_rms && out_rms < 1.5 * input_rms,
            "vocoded level {out_rms} should hold carrier level {input_rms}"
        );

        // The robot tuning is fixed: the three unused vocoder knobs change nothing.
        let mut other = Robot::new(SR);
        other.set(&params(true, [0.0, 1.0, 0.5, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0]));
        let other_out = run(&mut other, &input, &[]);
        assert_eq!(out, other_out);
    }

    #[test]
    fn robot_matches_the_vocoder_at_its_fixed_robot_setting() {
        let n = 4_800;
        let input = sine(band_centres()[8], 0.5, n);
        let key = sine(band_centres()[4], 0.8, n);

        let mut robot = Robot::new(SR);
        robot.set(&params(true, [0.0, 0.9, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        let robot_out = run(&mut robot, &input, &key);

        let mut vocoder = Vocoder::new(SR);
        vocoder.set(
            true,
            ModSource::from_position(0.0),
            0.9,
            0.5,
            log_position(ROBOT_RELEASE_MS, MIN_ENVELOPE_MS, MAX_ENVELOPE_MS),
            log_position(ROBOT_Q, MIN_Q, MAX_Q),
            log_position(ROBOT_ATTACK_MS, MIN_ATTACK_MS, MAX_ATTACK_MS),
        );
        let mut left = vec![0.0; n];
        let mut right = vec![0.0; n];
        vocoder.process(&input, &key, &mut left, &mut right);

        assert_eq!(robot_out.len(), left.len());
        for (i, (a, b)) in robot_out.iter().zip(left.iter()).enumerate() {
            assert!((a - b).abs() < 1e-6, "sample {i}: robot {a}, vocoder {b}");
        }
    }

    #[test]
    fn log_position_maps_the_fixed_robot_constants() {
        assert!(log_position(MIN_Q, MIN_Q, MAX_Q).abs() < 1e-7);
        assert!((log_position(MAX_Q, MIN_Q, MAX_Q) - 1.0).abs() < 1e-7);
        assert!(log_position(MIN_Q * 0.5, MIN_Q, MAX_Q).abs() < 1e-7);
        assert!((log_position(MAX_Q * 2.0, MIN_Q, MAX_Q) - 1.0).abs() < 1e-7);

        let q = MIN_Q * (MAX_Q / MIN_Q).powf(log_position(ROBOT_Q, MIN_Q, MAX_Q));
        assert!((q - ROBOT_Q).abs() < 1e-4, "q {q}");
        let attack = MIN_ATTACK_MS
            * (MAX_ATTACK_MS / MIN_ATTACK_MS).powf(log_position(
                ROBOT_ATTACK_MS,
                MIN_ATTACK_MS,
                MAX_ATTACK_MS,
            ));
        assert!((attack - ROBOT_ATTACK_MS).abs() < 1e-4, "attack {attack}");
        let release = MIN_ENVELOPE_MS
            * (MAX_ENVELOPE_MS / MIN_ENVELOPE_MS).powf(log_position(
                ROBOT_RELEASE_MS,
                MIN_ENVELOPE_MS,
                MAX_ENVELOPE_MS,
            ));
        assert!(
            (release - ROBOT_RELEASE_MS).abs() < 1e-4,
            "release {release}"
        );
    }

    #[test]
    fn robot_sample_source_loops_and_plays() {
        let centres = band_centres();
        let sample: Arc<[f32]> = Arc::from(sine(centres[4], 0.5, 256));
        let n = 2_048;
        let input = sine(centres[4], 0.5, n);
        let mut robot = Robot::new(SR);
        robot.set(&params(true, [1.0, 1.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        robot.set_sample(Some(sample));
        let out = run(&mut robot, &input, &[]);
        assert!(!robot.is_silent());
        assert!(
            rms(&out[n / 2..]) > 0.0,
            "the looped sample keeps modulating after it wraps"
        );
    }

    #[test]
    fn effect_trait_delegates_to_the_vocoder() {
        let n = 1_024;
        let input = sine(band_centres()[8], 0.5, n);
        let key = sine(band_centres()[4], 0.8, n);
        let p = params(true, [0.0, 0.9, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

        let mut robot = Robot::new(SR);
        robot.set(&p);
        let mut expected_l = vec![0.0; n];
        let mut expected_r = vec![0.0; n];
        robot.process(&input, &key, &mut expected_l, &mut expected_r);

        let mut trait_robot = Robot::new(SR);
        Effect::set(&mut trait_robot, &p);
        let mut left = vec![0.0; n];
        let mut right = vec![0.0; n];
        Effect::process(
            &mut trait_robot,
            &input,
            &mut left,
            &mut right,
            &EffectCtx {
                key: &key,
                beat: Beat::default(),
            },
        );
        assert_eq!(expected_l, left);
        assert_eq!(expected_r, right);
        assert_eq!(Effect::is_silent(&trait_robot), robot.is_silent());
        Effect::clear(&mut trait_robot);
        assert!(Effect::is_silent(&trait_robot));
    }
}
