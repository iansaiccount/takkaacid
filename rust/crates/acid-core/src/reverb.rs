//! A Freeverb-shaped reverb: mono in, stereo out, and nothing allocated after `new`.
//!
//! Eight parallel feedback combs into four series allpasses, per channel, with the right channel's delay lengths offset so the
//! tail is wide rather than a single mono line doubled. That is the classic Schroeder/Freeverb arrangement, and it is chosen
//! here for what it costs: roughly thirty multiply-adds per sample per channel, a known character from a tight room to a bright
//! plate, and about 100 KB of delay memory an instance — all of it laid out once, at construction.
//!
//! Two knobs shape it, exactly as the panel's two knobs are drawn:
//!
//! - `SIZE` is the combs' feedback, mapped into `0.70..=0.98`. Low is a small room whose tail is gone in a fraction of a
//!   second; high is a plate that rings for several.
//! - `DAMP` is the one-pole coefficient in each comb's feedback path: the fraction of the last filtered sample each comb keeps.
//!   Zero is bright, and the top of the range is a tail that darkens as it decays.
//!
//! `PRE-DELAY` is one mono delay line ahead of the combs, up to 100 ms, so a voice can be placed a little further back without
//! the tail arriving at the same instant as the note. The output is **wet only** — the send amount is the mix — so a reverb
//! whose send is shut contributes nothing, and the dry path is the strip's own.
//!
//! Three promises the mixer relies on:
//!
//! - **Bypassed is exact silence**, and switching a reverb off clears its state, so switching it back on cannot dump a stale tail.
//! - **A dead tail says so**, through [`Reverb::is_silent`], so an effect that has nothing to do costs nothing to run.
//! - **Nothing allocates after `new`**; `process` writes into the caller's buffers and touches no heap.
use crate::effect::{Effect, EffectCtx, EffectParams};

/// The input gain into the comb bank. Freeverb's own: it is what makes eight combs' worth of unity gain land near unity rather
/// than twenty times over, and it is not a control because changing it would change the level of every send at once.
const INPUT_GAIN: f32 = 0.015;

/// How much of the `DAMP` knob is damping. The knob is 0…1 across the whole range a player wants to hear; the one-pole's own
/// coefficient is not, and taking all of it would spend half the travel in a range that is already nearly a low-pass.
const DAMP_SCALE: f32 = 0.4;

/// The longest `PRE-DELAY`, in seconds.
const MAX_PREDELAY: f32 = 0.100;

/// Comb delay lengths, in samples at 44.1 kHz, scaled to the running rate. Mutually prime-ish on purpose: a common factor would
/// make the combs reinforce each other into a pitch instead of a room.
const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];

/// Allpass delay lengths, in samples at 44.1 kHz. Four in series is what spreads the combs' echoes into a tail without colouring
/// the onset.
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];

/// How far the right channel's delay lengths are offset, in samples at 44.1 kHz. The one thing that decorrelates the two sides:
/// without it the output would be a mono tail written twice.
const STEREO_SPREAD: usize = 23;

/// An allpass's own feedback. Freeverb's 0.5, which is what keeps the allpasses' magnitude response flat.
const ALLPASS_FEEDBACK: f32 = 0.5;

/// How quiet is quiet: a sample below this is not worth hearing, and a run of them is a tail that has died.
pub const SILENCE: f32 = 1e-6;

/// How many consecutive near-silent samples make a dead tail. Ten milliseconds at 48 kHz: long enough that a low sine's zero
/// crossings cannot pass for silence, short enough that a reverb is skipped the block after it stops mattering.
const SILENT_RUN: usize = 512;

/// The alternating offset written into every comb, in place of the denormal flush some platforms offer and others do not.
///
/// A decaying tail crosses into denormal arithmetic and then into a per-sample trap on hardware without flush-to-zero. Adding
/// ±1e-20 — which alternates, so it has no DC and no audible level — keeps every feedback path off zero.
const DENORMAL_OFFSET: f32 = 1e-20;

/// One feedback comb: a delay line read and written every sample, with a one-pole lowpass inside the loop.
struct Comb {
    buffer: Vec<f32>,
    index: usize,
    /// The lowpass state: what the loop fed back last time, after damping.
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len.max(1)],
            index: 0,
            store: 0.0,
        }
    }

    /// One sample: the delayed output, and the input plus the damped feedback into the line.
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buffer[self.index];
        // `damp` is the fraction of the previous feedback kept, so 0 is bright and 1 is a tail that closes as it decays.
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buffer[self.index] = input + self.store * feedback;
        self.index = (self.index + 1) % self.buffer.len();
        out
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.store = 0.0;
    }
}

/// One allpass: flat magnitude, and a phase response that smears the combs' echoes into a tail.
struct Allpass {
    buffer: Vec<f32>,
    index: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; len.max(1)],
            index: 0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buffer[self.index];
        let out = buffered - input;
        self.buffer[self.index] = input + buffered * ALLPASS_FEEDBACK;
        self.index = (self.index + 1) % self.buffer.len();
        out
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
    }
}

/// A Freeverb-shaped reverb. See the module documentation for what it costs and what it promises.
pub struct Reverb {
    /// The comb bank and the allpass chain, per channel: `[0]` is left, `[1]` is right.
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
    /// The mono pre-delay line ahead of the combs.
    pre: Vec<f32>,
    pre_index: usize,
    /// The pre-delay in samples, up to [`MAX_PREDELAY`] of the rate.
    predelay: usize,
    sample_rate: f32,
    /// The combs' feedback, from `SIZE`.
    feedback: f32,
    /// The combs' lowpass coefficient, from `DAMP`.
    damp: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`].
    quiet: usize,
    /// The denormal offset, flipped every sample.
    dither: f32,
}

impl Reverb {
    /// A reverb at `sample_rate`, bypassed, with every delay line laid out once.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        let scale = rate / 44_100.0;
        let scaled = |len: usize| ((len as f32 * scale).round() as usize).max(1);
        let spread = scaled(STEREO_SPREAD);
        let bank = |offset: usize| {
            COMB_TUNING
                .iter()
                .map(|len| Comb::new(scaled(*len) + offset))
                .collect::<Vec<_>>()
        };
        let chain = |offset: usize| {
            ALLPASS_TUNING
                .iter()
                .map(|len| Allpass::new(scaled(*len) + offset))
                .collect::<Vec<_>>()
        };
        Self {
            combs: [bank(0), bank(spread)],
            allpasses: [chain(0), chain(spread)],
            pre: vec![0.0; (MAX_PREDELAY * rate) as usize + 1],
            pre_index: 0,
            predelay: 0,
            sample_rate: rate,
            feedback: 0.70,
            damp: 0.0,
            on: false,
            quiet: SILENT_RUN,
            dither: DENORMAL_OFFSET,
        }
    }

    /// Set the four controls the panel draws: `size` and `damp` are 0…1 knobs, `predelay` is a 0…1 knob mapped to 0…100 ms, and
    /// `on == false` clears the state so switching it back on cannot replay a tail from before.
    pub fn set(&mut self, on: bool, size: f32, damp: f32, predelay: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        self.feedback = 0.70 + 0.28 * size.clamp(0.0, 1.0);
        self.damp = DAMP_SCALE * damp.clamp(0.0, 1.0);
        self.predelay = (predelay.clamp(0.0, 1.0) * MAX_PREDELAY * self.sample_rate) as usize;
        self.predelay = self.predelay.min(self.pre.len() - 1);
    }

    /// Mono in, stereo out. `out_l` and `out_r` are overwritten with the wet signal, which is all this reverb produces.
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
        let feedback = self.feedback;
        let damp = self.damp;
        let predelay = self.predelay;
        let pre_len = self.pre.len();
        for i in 0..n {
            let dry = input[i];
            // The pre-delay is read *before* it is written, so a delay of zero is the input itself and a delay of one is the
            // sample before — never the sample being written.
            let delayed = if predelay == 0 {
                dry
            } else {
                self.pre[(self.pre_index + pre_len - predelay) % pre_len]
            };
            self.pre[self.pre_index] = dry;
            self.pre_index = (self.pre_index + 1) % pre_len;

            // The denormal offset, flipped each sample: no DC, no level, and nothing in the feedback paths at zero.
            self.dither = -self.dither;
            let fed = delayed * INPUT_GAIN + self.dither;

            let mut left = 0.0;
            for comb in &mut self.combs[0] {
                left += comb.process(fed, feedback, damp);
            }
            let mut right = 0.0;
            for comb in &mut self.combs[1] {
                right += comb.process(fed, feedback, damp);
            }
            for allpass in &mut self.allpasses[0] {
                left = allpass.process(left);
            }
            for allpass in &mut self.allpasses[1] {
                right = allpass.process(right);
            }
            out_l[i] = left;
            out_r[i] = right;

            // Silent means *nothing is in there*: a tail that has decayed, or nothing at all. A sample fed in this block
            // counts even though the combs have not returned it yet — the onset of a fresh send is a block away at least, and
            // a reverb holding one must not report that it can be skipped.
            if left.abs().max(right.abs()) < SILENCE && dry.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the reverb is off, or its tail has been below [`SILENCE`] for a run of
    /// samples. The mixer skips the call when this is true and nothing is being sent, which is what makes a reverb that is not
    /// doing anything cost nothing.
    pub fn is_silent(&self) -> bool {
        !self.on || self.quiet >= SILENT_RUN
    }

    /// Drop everything the reverb is holding: the delay lines, the lowpass states, the pre-delay.
    pub fn clear(&mut self) {
        for bank in &mut self.combs {
            for comb in bank.iter_mut() {
                comb.clear();
            }
        }
        for chain in &mut self.allpasses {
            for allpass in chain.iter_mut() {
                allpass.clear();
            }
        }
        self.pre.fill(0.0);
        self.pre_index = 0;
        self.quiet = SILENT_RUN;
    }
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Reverb {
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
