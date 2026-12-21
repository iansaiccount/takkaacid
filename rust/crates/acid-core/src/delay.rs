//! A dub delay: mono in, stereo out, 100 % wet, and nothing allocated after `new`.
//!
//! One delay line per side, read with linear interpolation from a length that ramps, so turning `TIME` or changing the
//! tempo *bends* the tail instead of stepping the read pointer and clicking. The loop is
//! `line ← input + filter(line) × feedback`: a one-pole low-pass that `TONE` moves between 400 Hz and 16 kHz, then a
//! fixed 120 Hz high-pass so the repeats never muddy the bass. Each pass through the loop comes back darker and thinner,
//! which is the whole character of a dub echo.
//!
//! Four promises the mixer relies on:
//!
//! - **The output is wet only** — the send amount is the mix — so the dry path belongs to the strip and a delay whose
//!   send is shut contributes nothing.
//! - **The feedback caps below unity** ([`MAX_FEEDBACK`]), so a delay always decays. A loop that can run away needs a
//!   nonlinearity and a stability story of its own; that is the wishlist's next round, not this one.
//! - **Switching it off fades the return over fifty milliseconds and then clears the line.** A repeat is a discrete
//!   event, so cutting one is the one click this effect can make, but a delay that kept ringing for ever after `OFF`
//!   would be a sound with nothing behind it. Off means silence within a blink.
//! - **Nothing allocates after `new`**; `process` writes into the caller's buffers and touches no heap.

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::param::{DYING_MS, Smooth};
use crate::reverb::SILENCE;
use crate::timing::MIN_BPM;

/// The hardest the loop may feed itself. Below unity at every frequency, so every echo decays however `FDBK` is set.
///
/// The knob reaches this and stops: a feedback above one is not a louder echo, it is a growing one, and holding it at a
/// level needs a soft-clip in the loop and a stability test rather than a number here.
pub const MAX_FEEDBACK: f32 = 0.95;

/// The dullest `TONE`, in hertz: the corner of the loop's low-pass at the bottom of the knob.
pub const DARK_HZ: f32 = 400.0;

/// The brightest `TONE`, in hertz. Above this a repeat is the input again, which is what the top of the knob is for.
pub const BRIGHT_HZ: f32 = 16_000.0;

/// The loop's fixed high-pass, in hertz. Repeats lose their bottom first, so a delay stays out of the bass's way.
pub const LOOP_HIGH_PASS_HZ: f32 = 120.0;

/// The shortest time the line can be asked for, in seconds. Below the fastest sixteenth at the highest tempo, so the
/// clamp never bites on a division a player can pick.
pub const MIN_SECONDS: f32 = 0.001;

/// How long the length takes to arrive at a new value, in milliseconds. Long enough to bend rather than step, short
/// enough that a division turn is heard as a turn.
const RAMP_MS: f32 = 50.0;

/// How many consecutive near-silent samples make a dead tail — the reverb's own run, so "is it still doing anything" is
/// asked with one number across the effects.
const SILENT_RUN: usize = 512;

/// The alternating offset added to the input, as the reverb does, so a silent line cannot leave denormals in the loop.
const DENORMAL_OFFSET: f32 = 1e-20;

/// The divisions a synced `TIME` can take, shortest first.
///
/// One list: the DSP turns a division into seconds from here, the panel's detents are read off it, and the eco switch
/// narrows it through [`affordable`] — so no second table can disagree about what `1/8T` means.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Division {
    Sixteenth,
    EighthTriplet,
    Eighth,
    EighthDotted,
    Quarter,
    QuarterDotted,
    Half,
}

impl Division {
    /// Every division, in the order the knob passes them: ascending by length, so the ones a short line cannot hold are
    /// always at the end.
    pub const ALL: [Division; 7] = [
        Division::Sixteenth,
        Division::EighthTriplet,
        Division::Eighth,
        Division::EighthDotted,
        Division::Quarter,
        Division::QuarterDotted,
        Division::Half,
    ];

    /// Where this division sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|division| *division == self)
            .expect("every division is in ALL")
    }

    /// The panel's ASCII caption, which is also the word the book uses.
    pub fn label(self) -> &'static str {
        match self {
            Division::Sixteenth => "1/16",
            Division::EighthTriplet => "1/8T",
            Division::Eighth => "1/8",
            Division::EighthDotted => "1/8.",
            Division::Quarter => "1/4",
            Division::QuarterDotted => "1/4.",
            Division::Half => "1/2",
        }
    }

    /// How many beats this division is worth.
    fn beats(self) -> f32 {
        match self {
            Division::Sixteenth => 0.25,
            Division::EighthTriplet => 1.0 / 3.0,
            Division::Eighth => 0.5,
            Division::EighthDotted => 0.75,
            Division::Quarter => 1.0,
            Division::QuarterDotted => 1.5,
            Division::Half => 2.0,
        }
    }

    /// How long one repeat takes at `bpm`, in seconds.
    pub fn seconds(self, bpm: f32) -> f32 {
        self.beats() * 60.0 / bpm.max(1.0)
    }
}

/// The divisions a line of `line_seconds` can hold at the slowest tempo the panel allows.
///
/// Shortest first, so the answer is a prefix of [`Division::ALL`] — the knob simply has fewer detents rather than
/// skipping one in the middle, and a detent never promises a time the line cannot play. A free time is clamped to the
/// line instead, because a free time is a number rather than a promise.
pub fn affordable(line_seconds: f32) -> &'static [Division] {
    let count = Division::ALL
        .iter()
        .take_while(|division| division.seconds(MIN_BPM) <= line_seconds)
        .count();
    &Division::ALL[..count]
}

/// The division nearest `position` among `catalogue`, which is [`affordable`] of the line the delay has.
///
/// Rounded, not floored, so a `TIME` knob cannot rest between two detents — and the detents are the ones the line can play,
/// so a shorter line means fewer positions rather than a stretch of travel that does nothing.
pub fn nearest(position: f32, catalogue: &[Division]) -> Division {
    let last = catalogue.len().saturating_sub(1);
    let slot = (position.clamp(0.0, 1.0) * last as f32).round() as usize;
    catalogue[slot.min(last)]
}

/// Where `division` sits on a `TIME` knob that offers `catalogue`: `0.0` is the shortest division, `1.0` the longest.
///
/// A division the catalogue does not offer is not reachable by the knob, and its place is the last detent the travel reaches
/// — the catalogue is a prefix of [`Division::ALL`] ordered by length, so `index` clipped to the end is exactly that.
pub fn position_of(division: Division, catalogue: &[Division]) -> f32 {
    let last = catalogue.len().saturating_sub(1).max(1);
    let slot = division.index().min(last);
    slot as f32 / last as f32
}

/// A dub delay. See the module documentation for what it promises.
pub struct Delay {
    sample_rate: f32,
    /// The line's length, in seconds — what [`Delay::max_seconds`] answers and what a time is clamped to.
    max_seconds: f32,
    /// The two lines, written together at `index`.
    line_l: Vec<f32>,
    line_r: Vec<f32>,
    index: usize,
    /// The length in samples, ramped so a turn bends the tail. `target` is where it is heading.
    length: Smooth,
    target: f32,
    feedback: f32,
    /// `TONE` as the loop's low-pass coefficient, and the fixed high-pass's own coefficient.
    lowpass: f32,
    highpass: f32,
    /// The loop's filter state, per side: the low-pass's last output, and the high-pass's last input and output.
    lp: [f32; 2],
    hp_in: [f32; 2],
    hp_out: [f32; 2],
    ping_pong: bool,
    on: bool,
    /// The `ON`-off fade: `1.0` while on, falling to exactly `0.0` over [`DYING_MS`] once off, at which point the line is
    /// cleared. Linear rather than a `Smooth`, because it has to *reach* zero — past the fade there is nothing.
    gain: f32,
    step: f32,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
    dither: f32,
}

impl Delay {
    /// A delay holding `max_seconds` of line at `sample_rate`, switched off, with every buffer laid out once.
    pub fn new(sample_rate: f32, max_seconds: f32) -> Self {
        let rate = sample_rate.max(1.0);
        let seconds = max_seconds.max(0.001);
        let samples = (seconds * rate) as usize + 2;
        Self {
            sample_rate: rate,
            max_seconds: seconds,
            line_l: vec![0.0; samples],
            line_r: vec![0.0; samples],
            index: 0,
            length: Smooth::new(1.0, RAMP_MS, rate),
            target: 1.0,
            feedback: 0.0,
            lowpass: 1.0,
            highpass: highpass_coefficient(LOOP_HIGH_PASS_HZ, rate),
            lp: [0.0; 2],
            hp_in: [0.0; 2],
            hp_out: [0.0; 2],
            ping_pong: false,
            on: false,
            gain: 0.0,
            step: 1.0 / (DYING_MS * 0.001 * rate).max(1.0),
            quiet: SILENT_RUN,
            dither: DENORMAL_OFFSET,
        }
    }

    /// The controls the panel draws, once a block: `seconds` is the repeat's time (a division's or a free time's, both
    /// already in seconds), `feedback` and `tone` are `0…1` knobs, and `on == false` starts the fade that ends in silence.
    ///
    /// Called every block, so the fade and the length ramp begin only on the edge: re-asserting `off` does not restart a
    /// fade, and a length only ramps while the delay is running. A delay that is off takes its new time at once, for the
    /// same reason a fader moved on a stopped machine does.
    pub fn set(&mut self, on: bool, seconds: f32, feedback: f32, tone: f32, ping_pong: bool) {
        // Neither edge touches the gain: it walks towards its target at the block rate, so a key pressed twice in quick
        // succession climbs back rather than snapping from wherever the fade had got to. See `process`.
        self.on = on;
        let highest = self.line_l.len() as f32 - 2.0;
        self.target =
            (seconds.clamp(MIN_SECONDS, self.max_seconds) * self.sample_rate).min(highest);
        if !on {
            self.length.snap(self.target);
        }
        self.feedback = feedback.clamp(0.0, MAX_FEEDBACK);
        self.lowpass = lowpass_coefficient(tone, self.sample_rate);
        self.ping_pong = ping_pong;
    }

    /// The line's length in seconds: `3.2` on a full console, `2.0` in eco. What a free time is clamped to and what the
    /// panel's detents are chosen against.
    pub fn max_seconds(&self) -> f32 {
        self.max_seconds
    }

    /// Mono in, stereo out. `out_l` and `out_r` are overwritten with the wet signal, which is all this delay produces.
    ///
    /// The three slices are read to the shortest of them, so a block never writes past a buffer.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on && self.gain <= 0.0 {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let line_len = self.line_l.len();
        let mut gain = self.gain;
        let step = self.step;
        let fade = !self.on;
        let feedback = self.feedback;
        let lowpass = self.lowpass;
        let highpass = self.highpass;
        let ping_pong = self.ping_pong;
        let feeding = self.on;
        for i in 0..n {
            // The length ramps only while the delay runs, so a time set on a stopped delay is simply its time.
            let length = if feeding {
                self.length.process(self.target)
            } else {
                self.length.value()
            };
            let length = length.clamp(1.0, line_len as f32 - 2.0);
            // Read *before* writing, so a length of one sample is the previous sample and never this one.
            let read = self.index as f32 + line_len as f32 - length;
            let base = read as usize;
            let fraction = read - base as f32;
            let (a, b) = (base % line_len, (base + 1) % line_len);
            let delayed_l = self.line_l[a] + (self.line_l[b] - self.line_l[a]) * fraction;
            let delayed_r = self.line_r[a] + (self.line_r[b] - self.line_r[a]) * fraction;

            // The loop's filter: the low-pass that `TONE` moves, then the fixed high-pass. Both are stateful and both
            // are per side, so the two sides darken together.
            self.lp[0] += lowpass * (delayed_l - self.lp[0]);
            self.lp[1] += lowpass * (delayed_r - self.lp[1]);
            let low_l = self.lp[0];
            let low_r = self.lp[1];
            let filtered_l = highpass * (self.hp_out[0] + low_l - self.hp_in[0]);
            let filtered_r = highpass * (self.hp_out[1] + low_r - self.hp_in[1]);
            self.hp_in = [low_l, low_r];
            self.hp_out = [filtered_l, filtered_r];

            // A mono send is what the strip gives this: with `PING` off both sides take it and the echo stays centred,
            // and with `PING` on it enters one side only and the loop crosses the sides over, so the repeats alternate.
            self.dither = -self.dither;
            let fed = if feeding { input[i] + self.dither } else { 0.0 };
            let (write_l, write_r) = if ping_pong {
                (fed + filtered_r * feedback, filtered_l * feedback)
            } else {
                (fed + filtered_l * feedback, fed + filtered_r * feedback)
            };
            self.line_l[self.index] = write_l;
            self.line_r[self.index] = write_r;
            self.index = (self.index + 1) % line_len;

            out_l[i] = delayed_l * gain;
            out_r[i] = delayed_r * gain;

            // Silence is *nothing in the line and nothing coming in*: a repeat is a delay away, so a delay that has just
            // been fed must not report that it can be skipped.
            if delayed_l.abs().max(delayed_r.abs()) < SILENCE && fed.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
            // The return walks towards its target — full while `ON`, zero once off — one step a sample in either direction.
            // Linear because it has to *reach* zero: past the fade there is nothing, not a very small tail. And symmetric,
            // because `ON` pressed again inside the fade has to climb rather than jump.
            gain = if fade {
                (gain - step).max(0.0)
            } else {
                (gain + step).min(1.0)
            };
        }
        self.gain = gain;
        // Past the fade there is nothing: the line is emptied, so switching the delay back on cannot replay it.
        if fade && gain <= 0.0 {
            self.clear();
        }
    }

    /// Where the return's gain is: `1.0` while the delay is on, `0.0` once an off-fade has landed, and somewhere between while
    /// the fade is moving.
    ///
    /// The fade is a cost and a click, not a sound, so nothing audible can tell a return that climbed out of an off-fade from one
    /// that snapped to full: this is how a test reads it, and nothing else does.
    pub fn return_gain(&self) -> f32 {
        self.gain
    }

    /// Whether the next block would be exact silence: the line has been below [`SILENCE`] for a run of samples, which is
    /// true of an untouched delay and of one switched off that has finished fading.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Empty both lines and the loop's filter state. The length and the controls are left alone: this is "what is in the
    /// line", not "what is the delay set to".
    pub fn clear(&mut self) {
        self.line_l.fill(0.0);
        self.line_r.fill(0.0);
        self.lp = [0.0; 2];
        self.hp_in = [0.0; 2];
        self.hp_out = [0.0; 2];
        self.quiet = SILENT_RUN;
        self.gain = 0.0;
    }
}

/// The loop's low-pass coefficient for a `TONE` knob: [`DARK_HZ`] to [`BRIGHT_HZ`], logarithmically, as a one-pole.
fn lowpass_coefficient(tone: f32, sample_rate: f32) -> f32 {
    let hz = DARK_HZ * (BRIGHT_HZ / DARK_HZ).powf(tone.clamp(0.0, 1.0));
    let coefficient = 1.0 - (-std::f32::consts::TAU * hz / sample_rate).exp();
    coefficient.clamp(0.0, 1.0)
}

/// A one-pole high-pass's coefficient: the fraction of the last output it keeps.
fn highpass_coefficient(hz: f32, sample_rate: f32) -> f32 {
    (-std::f32::consts::TAU * hz / sample_rate)
        .exp()
        .clamp(0.0, 1.0)
}

// The trait methods delegate to the inherent ones above: `self.set(..)`, `self.process(..)`
// and `self.is_silent()` resolve to the inherent methods, which win over the trait by
// precedence (the shared names differ in arg count, so the call is unambiguous) — these
// delegate, they do not recurse.
impl Effect for Delay {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2], p.switches[1]); // knobs[0] is seconds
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
