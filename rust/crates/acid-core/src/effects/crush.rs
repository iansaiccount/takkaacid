//! A crush: `BITS` quantises the sample, `RATE` holds it, `TONE` tames the mess. Mono in, stereo out, nothing allocated after
//! `new`.
//!
//! **Deliberately ugly**, and the one effect in the catalogue that is a defect by design. The chain is
//! `quantise → sample-and-hold → tone`:
//!
//! - **`BITS`** is how many bits a sample may be stored in: four at the bottom of the travel, sixteen at the top. Sixteen is the
//!   point where a console's arithmetic stops being audible, so the top of the knob is "clean" and the rest is a slide into grit.
//! - **`RATE`** holds each sample for a multiple of itself, one at the bottom and sixty-four at the top. A hold is what turns a
//!   quantiser's noise into the aliasing that a delay's feedback loves: the pitch of the sample rate coming down to meet the music.
//! - **`TONE`** is a one-pole after both, for the cases where the fizz is the point but the hiss is not.
//!
//! Three promises: the output is wet only (the send is the mix), off is exact silence, and nothing allocates after `new` — this
//! effect holds no buffers at all, only the held sample and one filter's state.

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::reverb::SILENCE;

/// Bits at the bottom of `BITS`'s travel: sixteen levels, which is a 4-bit sampler's shout.
pub const MIN_BITS: f32 = 4.0;
/// Bits at the top: sixteen, where the quantiser's steps are below what the ear can hear on a console's output.
pub const MAX_BITS: f32 = 16.0;

/// The longest hold, in samples: sixty-four, which at 48 kHz takes the sample rate down to 750 Hz — a pitch, not a rate.
pub const MAX_HOLD: usize = 64;

/// `TONE`'s corners, in hertz.
pub const DARK_HZ: f32 = 500.0;
pub const BRIGHT_HZ: f32 = 16_000.0;

/// How many consecutive near-silent samples make a dead return — the reverb's and the delay's own run.
const SILENT_RUN: usize = 512;

/// A bit-crusher. See the module documentation for what it promises.
pub struct Crush {
    sample_rate: f32,
    /// The quantiser's step: `2 / 2^bits`, so a sample lands on a level of the grid that spans `-1..=1`.
    step: f32,
    /// How long a sample is held, how many samples of that hold are left, and the sample being held.
    hold: usize,
    remaining: usize,
    held: f32,
    /// `TONE`'s one-pole coefficient and its state.
    tone: f32,
    lp: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
}

impl Crush {
    /// A crush at `sample_rate`, switched off, with no buffers: a held sample and one filter's state.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            step: 2.0 / 2.0f32.powf(MIN_BITS),
            hold: 1,
            remaining: 0,
            held: 0.0,
            tone: 1.0,
            lp: 0.0,
            on: false,
            quiet: SILENT_RUN,
        }
    }

    /// The three controls the panel draws, once a block: `bits`, `rate` and `tone` are `0…1` knob positions, and `on == false`
    /// clears the held sample so switching it back on cannot repeat the moment before.
    pub fn set(&mut self, on: bool, bits: f32, rate: f32, tone: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        let bits = MIN_BITS + (MAX_BITS - MIN_BITS) * bits.clamp(0.0, 1.0);
        self.step = 2.0 / 2.0f32.powf(bits);
        self.hold = 1 + ((MAX_HOLD - 1) as f32 * rate.clamp(0.0, 1.0)).round() as usize;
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
        let step = self.step;
        let hold = self.hold;
        let tone = self.tone;
        for i in 0..n {
            if self.remaining == 0 {
                // Quantise to the grid, clamped to full scale: a step the console cannot store is not a level, it is an overload.
                self.held = (input[i].clamp(-1.0, 1.0) / step).round() * step;
                self.remaining = hold;
            }
            self.remaining -= 1;
            self.lp += tone * (self.held - self.lp);
            out_l[i] = self.lp;
            out_r[i] = self.lp;
            if self.lp.abs() < SILENCE && input[i].abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the held sample and the filter have been below [`SILENCE`] for a run of
    /// samples, which is true of an untouched crush and of one switched off. The mixer skips the call when this is true.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Empty the hold and the filter. The controls are left alone: this is "what it was holding", not "what the crush is set
    /// to".
    pub fn clear(&mut self) {
        self.held = 0.0;
        self.remaining = 0;
        self.lp = 0.0;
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
impl Effect for Crush {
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
