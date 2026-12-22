//! The Juno-106's in-voice two-mode chorus: a short modulated delay, mono in,
//! stereo out.
//!
//! Both modes read one delay line at two taps a quarter cycle apart, so a
//! mono note comes back wide. Mode I is the slow, shallow shimmer; mode II
//! runs faster and deeper. This is not [`crate::effects::chorus::Chorus`], the
//! mixer's send effect: this one is controlled by the patch's `CHORUS` switch
//! and belongs to the voice, so it has no knobs and no send.
//!
//! Off is silence at once (the wet path is bypassed by the machine). On is dry
//! plus half the modulated tap per side. Nothing allocates after `new`.

use crate::juno::patch::Chorus;

/// The Juno's chorus mode: the same `OFF`/`I`/`II` catalogue the patch's
/// chorus switch stores, re-exported under the engine's name.
pub type ChorusMode = Chorus;

/// Mode I: the slow, shallow chorus.
const MODE1_RATE_HZ: f32 = 0.513;
const MODE1_BASE_MS: f32 = 5.0;
const MODE1_SWING_MS: f32 = 1.2;
/// Mode II: faster and deeper than mode I, so the two settings are audibly
/// different rather than two names for one sound.
const MODE2_RATE_HZ: f32 = 0.863;
const MODE2_BASE_MS: f32 = 7.0;
const MODE2_SWING_MS: f32 = 2.6;

/// The delay line's length in seconds: the longest lag any mode asks for,
/// plus room so the read pointer never touches the write pointer.
const LINE_SECONDS: f32 = 0.020;

/// Scale of the modulated tap mixed over the dry signal.
const WET_GAIN: f32 = 0.5;

/// The Juno-106 in-voice two-mode chorus.
pub struct JunoChorus {
    sample_rate: f32,
    /// The one line, written once per sample and read twice.
    line: Vec<f32>,
    index: usize,
    /// LFO phase `0.0..1.0` and its per-sample increment.
    phase: f32,
    step: f32,
    /// Tap centre and swing, in samples, set by the active mode.
    base: f32,
    swing: f32,
    mode: ChorusMode,
}

impl JunoChorus {
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        let mut chorus = Self {
            sample_rate: rate,
            line: vec![0.0; (LINE_SECONDS * rate) as usize + 2],
            index: 0,
            phase: 0.0,
            step: MODE1_RATE_HZ / rate,
            base: MODE1_BASE_MS * 0.001 * rate,
            swing: MODE1_SWING_MS * 0.001 * rate,
            mode: ChorusMode::Off,
        };
        chorus.set_mode(ChorusMode::Off);
        chorus
    }

    /// Select the chorus mode. Leaving the chorus on for a mode or switching
    /// it off empties the line so a later switch-on cannot replay the past.
    pub fn set_mode(&mut self, mode: ChorusMode) {
        if let ChorusMode::Off = mode {
            self.clear();
        }
        self.mode = mode;
        let (rate_hz, base_ms, swing_ms) = match mode {
            ChorusMode::Off => (MODE1_RATE_HZ, MODE1_BASE_MS, MODE1_SWING_MS),
            ChorusMode::One => (MODE1_RATE_HZ, MODE1_BASE_MS, MODE1_SWING_MS),
            ChorusMode::Two => (MODE2_RATE_HZ, MODE2_BASE_MS, MODE2_SWING_MS),
        };
        self.step = rate_hz / self.sample_rate;
        self.base = base_ms * 0.001 * self.sample_rate;
        self.swing = swing_ms * 0.001 * self.sample_rate;
    }

    pub fn mode(&self) -> ChorusMode {
        self.mode
    }

    /// Mono in, stereo out. `Off` writes silence to both outputs; `One` and
    /// `Two` write dry plus half the modulated tap, with the right tap a
    /// quarter cycle behind the left.
    ///
    /// The three slices are read to the shortest of them, so a block never
    /// writes past a buffer.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        match self.mode {
            ChorusMode::Off => {
                out_l[..n].fill(0.0);
                out_r[..n].fill(0.0);
            }
            ChorusMode::One | ChorusMode::Two => {
                for i in 0..n {
                    let angle = core::f32::consts::TAU * self.phase;
                    let lag_l = self.base + self.swing * angle.sin();
                    let lag_r =
                        self.base + self.swing * (angle - core::f32::consts::FRAC_PI_2).sin();
                    let wet_l = self.tap(lag_l);
                    let wet_r = self.tap(lag_r);
                    out_l[i] = input[i] + WET_GAIN * wet_l;
                    out_r[i] = input[i] + WET_GAIN * wet_r;
                    // Read before writing, so the shortest lag is the previous
                    // sample and never the one being written.
                    self.line[self.index] = input[i];
                    self.index = (self.index + 1) % self.line.len();
                    self.phase += self.step;
                    if self.phase >= 1.0 {
                        self.phase -= 1.0;
                    }
                }
            }
        }
    }

    /// One tap, `lag` samples behind the write pointer, with linear
    /// interpolation: a moving lag that stepped would click.
    fn tap(&self, lag: f32) -> f32 {
        let len = self.line.len();
        let lag = lag.clamp(1.0, len as f32 - 2.0);
        let read = self.index as f32 + len as f32 - lag;
        let base = read as usize;
        let fraction = read - base as f32;
        let (a, b) = (base % len, (base + 1) % len);
        self.line[a] + (self.line[b] - self.line[a]) * fraction
    }

    /// Empty the delay line and return the LFO to phase zero. The mode is
    /// left alone: this is "what is in the line", not "what the chorus is
    /// set to".
    pub fn clear(&mut self) {
        self.line.fill(0.0);
        self.index = 0;
        self.phase = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::rms;

    fn run(mode: ChorusMode) -> (Vec<f32>, Vec<f32>) {
        let sample_rate = 48_000.0;
        let mut chorus = JunoChorus::new(sample_rate);
        chorus.set_mode(mode);
        let input: Vec<f32> = (0..4_800)
            .map(|i| (core::f32::consts::TAU * 440.0 * i as f32 / sample_rate).sin())
            .collect();
        let mut l = vec![0.0; input.len()];
        let mut r = vec![0.0; input.len()];
        chorus.process(&input, &mut l, &mut r);
        (l, r)
    }

    #[test]
    fn off_is_silence_on_both_sides() {
        let (l, r) = run(ChorusMode::Off);
        assert!(l.iter().all(|x| *x == 0.0));
        assert!(r.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn modes_one_and_two_are_stereo_and_distinct() {
        let (l1, r1) = run(ChorusMode::One);
        let (l2, r2) = run(ChorusMode::Two);

        let width = |l: &[f32], r: &[f32]| -> f32 {
            let diff: Vec<f32> = l.iter().zip(r).map(|(a, b)| a - b).collect();
            rms(&diff[2_400..])
        };
        assert!(width(&l1, &r1) > 0.05, "mode I should widen the mono input");
        assert!(
            width(&l2, &r2) > 0.05,
            "mode II should widen the mono input"
        );

        let mode_diff: Vec<f32> = l1.iter().zip(&l2).map(|(a, b)| a - b).collect();
        assert!(
            rms(&mode_diff[2_400..]) > 0.05,
            "mode I and mode II must sound different"
        );
    }

    #[test]
    fn clear_empties_the_line_and_off_stays_silent() {
        let sample_rate = 48_000.0;
        let mut chorus = JunoChorus::new(sample_rate);
        chorus.set_mode(ChorusMode::Two);
        let input = vec![0.5f32; 1_000];
        let mut l = vec![0.0; input.len()];
        let mut r = vec![0.0; input.len()];
        chorus.process(&input, &mut l, &mut r);
        assert!(rms(&l) > 0.1);
        chorus.clear();
        chorus.set_mode(ChorusMode::Off);
        chorus.process(&input, &mut l, &mut r);
        assert!(l.iter().all(|x| *x == 0.0));
        assert!(r.iter().all(|x| *x == 0.0));
    }
}
