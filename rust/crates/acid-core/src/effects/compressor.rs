//! The console's `COMPRESSOR`: a peak detector, a hard-knee curve, mono in and stereo out, 100 % wet, and nothing allocated after
//! `new` — a send's knob is its mix, as every kind's is.
//!
//! **Why it is here and not in [`crate::drive`].** A drive shapes one sample; a compressor remembers. Its detector is a peak follower
//! with an attack and a release, and its gain is the static curve's answer to where that follower stands — which is why the three knobs
//! are a threshold, a ratio and a time, and why the same code can sit in a channel or beside one.
//!
//! **The key.** `process` takes a second slice: a compressor whose key is not empty measures *that* instead of its own input, so one
//! strip can duck another. An empty key is the ordinary compressor — its own signal is the detector's. The key is read, never written,
//! and it is read, never written. The three buffers — input, left and right — are read to the shortest of them, as every engine here
//! does; a key shorter than that block is not trusted at all and the detector falls back to the input rather than reading past it.
//!
//! **Makeup gain.** A compressor only ever turns things down, so the fourth knob (`MAKEUP`, on the face's second page) is a linear
//! gain after the curve: `0` is unity, the right of its travel is +24 dB. It is a constant multiply on the output, and `gain()` still
//! returns the compression gain alone.

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::reverb::SILENCE;

/// The threshold the left of `THRESH` means: 0 dBFS, which nothing reaches. The right is [`FLOOR_DB`].
pub const CEILING_DB: f32 = 0.0;
/// How far down `THRESH` goes at the right of its travel. Deeper than any single track's peak, so the knob's whole travel is useful.
pub const FLOOR_DB: f32 = 48.0;

/// The ratio at the left (`1:1`, no compression) and at the right.
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 20.0;

/// The release at the left and at the right of `RELEASE`, in milliseconds.
pub const SHORT_RELEASE_MS: f32 = 30.0;
pub const LONG_RELEASE_MS: f32 = 1_000.0;

/// The attack, in milliseconds: `FAST` is a drum's, `SLOW` a bass line's.
pub const FAST_ATTACK_MS: f32 = 5.0;
pub const SLOW_ATTACK_MS: f32 = 35.0;

/// The makeup gain at the left (`0`, unity) and at the right (`+24 dB`) of `MAKEUP`, in dB.
pub const MIN_MAKEUP_DB: f32 = 0.0;
pub const MAX_MAKEUP_DB: f32 = 24.0;

/// How many consecutive near-silent samples make a dead return — the reverb's run, and the delay's.
const SILENT_RUN: usize = 512;

/// A feed-forward peak compressor with an optional key input.
pub struct Compressor {
    sample_rate: f32,
    /// `THRESH` as a linear level: the envelope above this is compressed, below it passes.
    threshold: f32,
    /// `RATIO` as `n`:1, `1.0` and up.
    ratio: f32,
    /// The detector's one-pole coefficients, per sample.
    attack: f32,
    release: f32,
    /// The peak follower's level, linear.
    envelope: f32,
    /// The gain the last sample was multiplied by.
    gain: f32,
    /// The linear `MAKEUP` gain after the curve: `1.0` at the left, `10^(24/20)` at the right.
    makeup_gain: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`].
    quiet: usize,
}

impl Compressor {
    /// A compressor at `sample_rate`, switched off and a wire: no tail to build, so `new` lays nothing out.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            threshold: db_to_linear(CEILING_DB),
            ratio: MIN_RATIO,
            attack: coefficient(FAST_ATTACK_MS, sample_rate),
            release: coefficient(SHORT_RELEASE_MS, sample_rate),
            envelope: 0.0,
            gain: 1.0,
            makeup_gain: 1.0,
            on: false,
            quiet: SILENT_RUN,
        }
    }

    /// The four knobs and the attack switch, read once a block. `thresh`, `ratio`, `release` and `makeup` are `0…1` positions; `fast`
    /// is the `FAST`/`SLOW` key.
    ///
    /// Switching off forgets the detector: a compressor has no tail, so what it was holding is not worth keeping.
    pub fn set(
        &mut self,
        on: bool,
        thresh: f32,
        ratio: f32,
        release: f32,
        fast: bool,
        makeup: f32,
    ) {
        if !on {
            self.envelope = 0.0;
            self.gain = 1.0;
        }
        self.on = on;
        // Right compresses more, as `DRIVE` turns right for more dirt: the left is 0 dBFS (nothing reaches it), the right is −48 dB.
        let db = CEILING_DB - FLOOR_DB * thresh.clamp(0.0, 1.0);
        self.threshold = db_to_linear(db);
        self.ratio = MIN_RATIO * (MAX_RATIO / MIN_RATIO).powf(ratio.clamp(0.0, 1.0));
        self.release = coefficient(
            SHORT_RELEASE_MS * (LONG_RELEASE_MS / SHORT_RELEASE_MS).powf(release.clamp(0.0, 1.0)),
            self.sample_rate,
        );
        self.attack = coefficient(
            if fast { FAST_ATTACK_MS } else { SLOW_ATTACK_MS },
            self.sample_rate,
        );
        let makeup_db = MIN_MAKEUP_DB + (MAX_MAKEUP_DB - MIN_MAKEUP_DB) * makeup.clamp(0.0, 1.0);
        self.makeup_gain = db_to_linear(makeup_db);
    }

    /// Mono in, stereo out. When `key` is not empty the detector follows it instead of `input` — the sidechain — and the output is
    /// still the input times the gain the key asks for.
    ///
    /// The three slices are read to the shortest of them, so a block never writes past a buffer.
    pub fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        // `gain = (env / threshold)^(-slope)` is the same curve as the dB form, with one `powf` and no logarithm per sample: the
        // slope of the line is `1 - 1/ratio`, and below the threshold it is 1.
        let slope = 1.0 - 1.0 / self.ratio;
        let threshold = self.threshold;
        let keyed = key.len() >= n;
        let (attack, release, makeup) = (self.attack, self.release, self.makeup_gain);
        let mut envelope = self.envelope;
        let mut gain = self.gain;
        for i in 0..n {
            let detect = if keyed { key[i].abs() } else { input[i].abs() };
            let coefficient = if detect > envelope { attack } else { release };
            envelope += coefficient * (detect - envelope);
            gain = if slope > 0.0 && envelope > threshold {
                (envelope / threshold).powf(-slope)
            } else {
                1.0
            };
            let out = input[i] * gain * makeup;
            out_l[i] = out;
            out_r[i] = out;
            if input[i].abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
        self.envelope = envelope;
        self.gain = gain;
    }

    /// Whether the next block would be exact silence: the input has been below [`SILENCE`] for a run of samples, which is true of an
    /// untouched compressor and of one whose input has stopped. The mixer skips the call when this is true and nothing is being sent.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// The gain the last sample was multiplied by: `1.0` untouched, less while it compresses. For tests and a future gain-reduction
    /// meter; the mixer never reads it.
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Forget the detector. The controls are left alone: this is "what it was holding", not "what the compressor is set to".
    pub fn clear(&mut self) {
        self.envelope = 0.0;
        self.gain = 1.0;
        self.quiet = SILENT_RUN;
    }
}

/// A one-pole coefficient for a time constant in milliseconds.
fn coefficient(ms: f32, sample_rate: f32) -> f32 {
    let samples = (ms * 0.001 * sample_rate).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(0.0, 1.0)
}

/// A level in dBFS as a linear amplitude.
fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Compressor {
    fn set(&mut self, p: &EffectParams) {
        // knobs: THRESH, RATIO, RELEASE, MAKEUP; switches[0] is FAST.
        self.set(
            p.on,
            p.knobs[0],
            p.knobs[1],
            p.knobs[2],
            p.switches[0],
            p.knobs[3],
        );
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx) {
        self.process(input, ctx.key, out_l, out_r); // ctx.key is the sidechain, or empty for SELF
    }
    fn is_silent(&self) -> bool {
        self.is_silent()
    }
    fn clear(&mut self) {
        self.clear()
    }
}
