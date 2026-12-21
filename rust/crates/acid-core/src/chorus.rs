//! A chorus: a short modulated delay, mono in, stereo out, 100 % wet, and nothing allocated after `new`.
//!
//! One line, two taps. The input is mono — a strip's send — so a second line would hold the same bytes twice; the width comes
//! from the two taps instead. The right side's LFO runs a quarter cycle behind the left's, so a mono send comes back as two
//! slightly different signals, which is the whole reason to have the effect: one machine that sounds like two.
//!
//! Three promises the mixer relies on:
//!
//! - **The output is wet only** — the send amount is the mix — so the dry path belongs to the strip, and a chorus whose send is
//!   shut contributes nothing.
//! - **Off is silence at once.** A chorus has no feedback and so no tail: there is nothing to fade. Switching it off clears the
//!   line, so switching it back on cannot replay the moment before.
//! - **Nothing allocates after `new`**; `process` writes into the caller's buffers and touches no heap.
//!
//! The three knobs are `RATE` in hertz (not a division — the delay owns the synced clock), `DEPTH` for how far the tap swings,
//! and `TONE` for a one-pole in the wet path that tames the shimmer's fizz.
//!
//! It is the first of the picker's four characters — `DRIVE`, `PHASER` and `CRUSH` follow it — and the shape it sets is theirs:
//! allocated once with the engine, mono in, stereo out, and silent when it is off.

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::param::{LFO_MIN_HZ, lfo_rate_hz};
use crate::reverb::SILENCE;

/// The lag at `DEPTH` zero, in seconds: where the tap sits when nothing moves it.
///
/// This is also the tap's centre, so the swing either side of it never reaches zero — a lag of no samples is the input itself,
/// which is a comb filter rather than a chorus.
pub const BASE_SECONDS: f32 = 0.0125;

/// How far `DEPTH` swings the tap either side of [`BASE_SECONDS`], in seconds. Chosen so the widest swing keeps the tap between
/// 2.5 ms and 22.5 ms, inside the line.
pub const MAX_SWING_SECONDS: f32 = 0.010;

/// The line's length, in seconds: the longest lag the widest swing can ask for, plus a little so the read pointer never has to
/// touch the write pointer.
pub const LINE_SECONDS: f32 = 0.024;

/// `TONE`'s corners, in hertz: the dullest and the brightest the wet path can be.
pub const DARK_HZ: f32 = 800.0;
pub const BRIGHT_HZ: f32 = 16_000.0;

/// How many consecutive near-silent samples make a dead line — the reverb's and the delay's own run, so "is it still doing
/// anything" is asked with one number across the effects.
const SILENT_RUN: usize = 512;

/// The alternating offset added to the input, as the reverb and the delay do, so a silent line cannot leave denormals in the
/// filter or the tap's interpolation.
const DENORMAL_OFFSET: f32 = 1e-20;

/// A chorus. See the module documentation for what it promises.
pub struct Chorus {
    sample_rate: f32,
    /// The one line, written once a sample and read twice.
    line: Vec<f32>,
    index: usize,
    /// The LFO's phase as `0.0..1.0`, and how far it advances in one sample.
    phase: f32,
    step: f32,
    /// The tap's centre and its swing, in samples: `DEPTH` moves the swing, never the centre.
    base: f32,
    swing: f32,
    /// `TONE` as the wet path's one-pole coefficient, and that filter's state, per side.
    tone: f32,
    lp: [f32; 2],
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
    dither: f32,
}

impl Chorus {
    /// A chorus at `sample_rate`, switched off, with its line laid out once.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            line: vec![0.0; (LINE_SECONDS * rate) as usize + 2],
            index: 0,
            phase: 0.0,
            step: LFO_MIN_HZ / rate,
            base: BASE_SECONDS * rate,
            swing: 0.0,
            tone: 1.0,
            lp: [0.0; 2],
            on: false,
            quiet: SILENT_RUN,
            dither: DENORMAL_OFFSET,
        }
    }

    /// The three controls the panel draws, once a block: `rate`, `depth` and `tone` are `0…1` knob positions, and `on == false`
    /// clears the line so switching back on cannot replay it.
    pub fn set(&mut self, on: bool, rate: f32, depth: f32, tone: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        self.step = lfo_rate_hz(rate) / self.sample_rate;
        self.swing = MAX_SWING_SECONDS * depth.clamp(0.0, 1.0) * self.sample_rate;
        self.tone = lowpass_coefficient(tone, self.sample_rate);
    }

    /// Mono in, stereo out. `out_l` and `out_r` are overwritten with the wet signal, which is all this chorus produces.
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
        let line_len = self.line.len();
        let tone = self.tone;
        for i in 0..n {
            // The two taps read the same line half a cycle apart, which is what comes back wide from a mono send.
            let angle = std::f32::consts::TAU * self.phase;
            let lag_l = self.base + self.swing * angle.sin();
            let lag_r = self.base + self.swing * (angle - std::f32::consts::FRAC_PI_2).sin();
            let wet_l = self.tap(lag_l);
            let wet_r = self.tap(lag_r);

            // `TONE` is the wet path's own filter, not the line's: it shapes what comes back, so the two sides keep the width
            // the taps gave them.
            self.lp[0] += tone * (wet_l - self.lp[0]);
            self.lp[1] += tone * (wet_r - self.lp[1]);
            out_l[i] = self.lp[0];
            out_r[i] = self.lp[1];

            // Read before writing, so the shortest lag is the previous sample and never the one being written.
            self.dither = -self.dither;
            self.line[self.index] = input[i] + self.dither;
            self.index = (self.index + 1) % line_len;

            self.phase += self.step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }

            // Silent means nothing in the line and nothing coming in: a chorus holding a tone has just written it, and a block
            // of silence is the line emptying, not the effect being over.
            if out_l[i].abs().max(out_r[i].abs()) < SILENCE && input[i].abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// One tap, read at `lag` samples behind the write pointer with linear interpolation: a moving lag that stepped instead
    /// would click, and the whole effect is the lag moving.
    fn tap(&self, lag: f32) -> f32 {
        let len = self.line.len();
        let lag = lag.clamp(1.0, len as f32 - 2.0);
        let read = self.index as f32 + len as f32 - lag;
        let base = read as usize;
        let fraction = read - base as f32;
        let (a, b) = (base % len, (base + 1) % len);
        self.line[a] + (self.line[b] - self.line[a]) * fraction
    }

    /// Whether the next block would be exact silence: the line has been below [`SILENCE`] for a run of samples, which is true of
    /// an untouched chorus and of one switched off. The mixer skips the call when this is true and nothing is being sent.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Empty the line and the wet path's filter. The controls are left alone: this is "what is in the line", not "what the
    /// chorus is set to".
    pub fn clear(&mut self) {
        self.line.fill(0.0);
        self.lp = [0.0; 2];
        self.quiet = SILENT_RUN;
    }
}

/// The wet path's one-pole coefficient for a `TONE` knob: [`DARK_HZ`] to [`BRIGHT_HZ`], logarithmically.
fn lowpass_coefficient(tone: f32, sample_rate: f32) -> f32 {
    let hz = DARK_HZ * (BRIGHT_HZ / DARK_HZ).powf(tone.clamp(0.0, 1.0));
    let coefficient = 1.0 - (-std::f32::consts::TAU * hz / sample_rate).exp();
    coefficient.clamp(0.0, 1.0)
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Chorus {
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
