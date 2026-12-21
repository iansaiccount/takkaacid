//! The console's `DRIVE`: a waveshaper fed by a send and returned wide, mono in, stereo out, 100 % wet, and nothing allocated
//! after `new`.
//!
//! **Not the 303's drive.** [`crate::drive`] is one machine's own dirt, mono, inside its voice before the limiter. This is a
//! console slot — a send and a return — and it has its own three knobs. The two share the one thing they should: [`soft_clip`],
//! because "what a soft clip is" is a single answer and a second curve beside it would be a second sound nobody asked for.
//!
//! The chain is `gain → + bias → soft clip → DC block → tone`:
//!
//! - **`DRIVE`** is gain into the clip, squared so the knob's first half is gentle and its second half bites. The clip's output
//!   is normalised by `soft_clip(gain)`, the 303's own idiom: a full-scale input stays near full scale however hard it is driven,
//!   so a send at unity returns at about the level it left at.
//! - **`BIAS`** offsets the input before the clip. A symmetric clip makes odd harmonics only; the offset makes the second and its
//!   relatives arrive, which is the difference between a grinder and a valve. The offset is a constant, so a DC blocker takes it
//!   back out after the clip — a return with a constant on it would eat the master's headroom and thump when the slot is switched.
//! - **`TONE`** is a one-pole after the clip, the only control that takes the fizz off without changing how hard it bites.
//!
//! Three promises the mixer relies on: the output is wet only (the send is the mix), off is exact silence (a shaper has nothing to
//! fade), and nothing allocates after `new`.

use crate::drive::soft_clip;
use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::reverb::SILENCE;

/// Gain at the top of `DRIVE`, before the clip. Squared over the knob, so the bottom half is a warm edge and the top a wall.
pub const MAX_GAIN: f32 = 40.0;

/// How far `BIAS` offsets the input, at the top of its travel, in the clip's own units: a full-scale signal is `1.0` before the
/// gain, so an offset of a bit over one swings the clip's centre right off the signal's.
pub const MAX_BIAS: f32 = 1.2;

/// `TONE`'s corners, in hertz.
pub const DARK_HZ: f32 = 500.0;
pub const BRIGHT_HZ: f32 = 12_000.0;

/// The DC blocker's corner, in hertz. Below the bass and above the offset it exists to remove, so a bias never leaves a constant
/// on the bus while the low end is untouched.
pub const DC_HZ: f32 = 20.0;

/// How many consecutive near-silent samples make a dead return — the reverb's and the delay's own run.
const SILENT_RUN: usize = 512;

/// A waveshaping drive. See the module documentation for what it promises.
pub struct Shaper {
    sample_rate: f32,
    /// `DRIVE` as gain into the clip, and the normalisation that keeps a full-scale input near full scale.
    gain: f32,
    normalize: f32,
    /// `BIAS` as the offset added before the clip.
    bias: f32,
    /// `TONE`'s one-pole coefficient and its state.
    tone: f32,
    lp: f32,
    /// The DC blocker: what it kept of the last input and of the last output.
    dc_r: f32,
    dc_in: f32,
    dc_out: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
}

impl Shaper {
    /// A drive at `sample_rate`, switched off, with nothing allocated: it holds no buffers at all.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            gain: 1.0,
            normalize: 1.0,
            bias: 0.0,
            tone: 1.0,
            lp: 0.0,
            dc_r: (-std::f32::consts::TAU * DC_HZ / rate)
                .exp()
                .clamp(0.0, 1.0),
            dc_in: 0.0,
            dc_out: 0.0,
            on: false,
            quiet: SILENT_RUN,
        }
    }

    /// The three controls the panel draws, once a block: `drive`, `tone` and `bias` are `0…1` knob positions, and `on == false`
    /// clears what the filters were holding so switching it back on cannot resume a shape from before.
    pub fn set(&mut self, on: bool, drive: f32, tone: f32, bias: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        let drive = drive.clamp(0.0, 1.0);
        self.gain = 1.0 + (MAX_GAIN - 1.0) * drive * drive;
        // The 303's own normalisation: a full-scale signal comes out at full scale however hot it was driven in.
        self.normalize = 1.0 / soft_clip(self.gain);
        self.bias = MAX_BIAS * bias.clamp(0.0, 1.0);
        self.tone = lowpass_coefficient(tone, self.sample_rate);
    }

    /// Mono in, stereo out. `out_l` and `out_r` are overwritten with the wet signal, which is one signal on both sides.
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
        let gain = self.gain;
        let normalize = self.normalize;
        let bias = self.bias;
        let tone = self.tone;
        for i in 0..n {
            let clipped = soft_clip(input[i] * gain + bias) * normalize;
            // `y[n] = x[n] - x[n-1] + R·y[n-1]`: the offset leaves here, and the bass does not.
            let blocked = clipped - self.dc_in + self.dc_r * self.dc_out;
            self.dc_in = clipped;
            self.dc_out = blocked;
            self.lp += tone * (blocked - self.lp);
            out_l[i] = self.lp;
            out_r[i] = self.lp;
            if self.lp.abs() < SILENCE && input[i].abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the filters have been below [`SILENCE`] for a run of samples, which is
    /// true of an untouched drive and of one switched off. The mixer skips the call when this is true and nothing is being sent.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Empty the filters. The controls are left alone: this is "what it was holding", not "what the drive is set to".
    pub fn clear(&mut self) {
        self.lp = 0.0;
        self.dc_in = 0.0;
        self.dc_out = 0.0;
        self.quiet = SILENT_RUN;
    }
}

/// `TONE`'s one-pole coefficient: [`DARK_HZ`] to [`BRIGHT_HZ`], logarithmically.
fn lowpass_coefficient(tone: f32, sample_rate: f32) -> f32 {
    let hz = DARK_HZ * (BRIGHT_HZ / DARK_HZ).powf(tone.clamp(0.0, 1.0));
    let coefficient = 1.0 - (-std::f32::consts::TAU * hz / sample_rate).exp();
    coefficient.clamp(0.0, 1.0)
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Shaper {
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
