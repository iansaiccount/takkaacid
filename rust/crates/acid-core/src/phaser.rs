//! A phaser: four first-order allpasses swept by an LFO, summed with the input, mono in, stereo out, and nothing allocated after
//! `new`.
//!
//! **The sum is the effect.** An allpass passes every frequency at unity and moves only its phase, so mixing the chain with the
//! input cancels wherever the chain's phase turns 180° — four notches, swept together as the chain's corner moves. That mix is
//! the wet signal: the send knob is what puts it against the dry, exactly as it does for the room and the echo.
//!
//! - **`RATE`** is the sweep's speed in hertz — [`crate::param::lfo_rate_hz`], the same knob the chorus's LFO has, because they
//!   are the same control on two rows.
//! - **`DEPTH`** is how far the corner travels either side of its centre, in octaves: zero is a stationary comb, which is a
//!   fixed filter rather than a phaser.
//! - **`FDBK`** feeds the chain's output back into its input. It sharpens the notches — the whistle instead of the swoosh — and it
//!   is capped below unity, so the loop cannot run away however the three knobs are set.
//!
//! The right side's sweep runs a quarter cycle behind the left's, so a mono send comes back as two different sweeps. That is the
//! same trick the chorus's two taps use, and the reason both are worth having in one console.
//!
//! Three promises the mixer relies on: the output is wet only, off is exact silence (the chain holds no tail), and nothing
//! allocates after `new`.

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::param::lfo_rate_hz;
use crate::reverb::SILENCE;

/// The corner the sweep turns around, in hertz.
pub const CENTRE_HZ: f32 = 600.0;

/// How far `DEPTH` moves the corner either side of [`CENTRE_HZ`], in octaves. Three is a sweep from the low mids to the top of a
/// voice's presence band — audible as movement on a bass without turning into a wah.
pub const MAX_SWEEP_OCTAVES: f32 = 3.0;

/// The most the chain may feed itself. Below unity, so a loop of allpasses — which each pass at unity — always decays.
pub const MAX_FEEDBACK: f32 = 0.9;

/// The stages in the chain. Four notches is the classic; two is a wobble and eight is a synthesiser's.
pub const STAGES: usize = 4;

/// How many consecutive near-silent samples make a dead return — the reverb's and the delay's own run.
const SILENT_RUN: usize = 512;

/// A phaser. See the module documentation for what it promises.
pub struct Phaser {
    sample_rate: f32,
    /// Each side's chain: the last input and the last output of every stage.
    input_state: [[f32; STAGES]; 2],
    output_state: [[f32; STAGES]; 2],
    /// Each side's last chain output, which is what the feedback path returns.
    feedback_state: [f32; 2],
    /// The LFO's phase as `0.0..1.0`, and how far it advances in one sample.
    phase: f32,
    step: f32,
    /// `DEPTH` in octaves and `FDBK` as a loop gain, both read once a block.
    sweep: f32,
    feedback: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
}

impl Phaser {
    /// A phaser at `sample_rate`, switched off, with no buffers: the chain is eight `f32`s and some arithmetic.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            input_state: [[0.0; STAGES]; 2],
            output_state: [[0.0; STAGES]; 2],
            feedback_state: [0.0; 2],
            phase: 0.0,
            step: crate::param::LFO_MIN_HZ / rate,
            sweep: 0.0,
            feedback: 0.0,
            on: false,
            quiet: SILENT_RUN,
        }
    }

    /// The three controls the panel draws, once a block: `rate`, `depth` and `feedback` are `0…1` knob positions, and
    /// `on == false` clears the chain so switching it back on cannot replay the sweep it was holding.
    pub fn set(&mut self, on: bool, rate: f32, depth: f32, feedback: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        self.step = lfo_rate_hz(rate) / self.sample_rate;
        self.sweep = MAX_SWEEP_OCTAVES * depth.clamp(0.0, 1.0);
        self.feedback = MAX_FEEDBACK * feedback.clamp(0.0, 1.0);
    }

    /// Mono in, stereo out. `out_l` and `out_r` are overwritten with the wet signal: the chain summed with the input.
    ///
    /// The three slices are read to the shortest of them, so a block never writes past a buffer.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let sweep = self.sweep;
        let feedback = self.feedback;
        let rate = self.sample_rate;
        for i in 0..n {
            let angle = std::f32::consts::TAU * self.phase;
            // The two sweeps are a quarter cycle apart, which is what comes back wide from a mono send.
            let corners = [
                CENTRE_HZ * 2.0f32.powf(sweep * angle.sin()),
                CENTRE_HZ * 2.0f32.powf(sweep * (angle - std::f32::consts::FRAC_PI_2).sin()),
            ];
            let dry = input[i];
            let mut wet = [0.0f32; 2];
            for side in 0..2 {
                let a = allpass_coefficient(corners[side], rate);
                let mut x = dry + self.feedback_state[side] * feedback;
                for stage in 0..STAGES {
                    // `y[n] = a·x[n] + x[n-1] − a·y[n-1]`: unity at every frequency, phase moved.
                    let y =
                        a * x + self.input_state[side][stage] - a * self.output_state[side][stage];
                    self.input_state[side][stage] = x;
                    self.output_state[side][stage] = y;
                    x = y;
                }
                self.feedback_state[side] = x;
                wet[side] = 0.5 * (dry + x);
            }
            out_l[i] = wet[0];
            out_r[i] = wet[1];
            self.phase += self.step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            if wet[0].abs().max(wet[1].abs()) < SILENCE && dry.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the chain has been below [`SILENCE`] for a run of samples, which is true of
    /// an untouched phaser and of one switched off. The mixer skips the call when this is true and nothing is being sent.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Empty the chain and the feedback path. The controls are left alone: this is "what it was holding", not "where the sweep
    /// is".
    pub fn clear(&mut self) {
        self.input_state = [[0.0; STAGES]; 2];
        self.output_state = [[0.0; STAGES]; 2];
        self.feedback_state = [0.0; 2];
        self.quiet = SILENT_RUN;
    }
}

/// A first-order allpass's coefficient for a corner at `hz`, by the bilinear transform's tangent pre-warp.
fn allpass_coefficient(hz: f32, sample_rate: f32) -> f32 {
    let k = (std::f32::consts::PI * hz.clamp(20.0, sample_rate * 0.45) / sample_rate).tan();
    ((k - 1.0) / (k + 1.0)).clamp(-1.0, 0.0)
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Phaser {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2]);
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], _ctx: &EffectCtx) {
        self.process(input, out_l, out_r);
    }
    fn is_silent(&self) -> bool {
        self.is_silent()
    }
    fn clear(&mut self) {
        self.clear()
    }
}
