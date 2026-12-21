//! The amp's `CAB`: a short speaker emulation — a 64-tap FIR and two biquads — mono in place, and nothing allocated after
//! `new`.
//!
//! A guitar amp ends at a speaker, not a line: the cone resonates in its box, the top rolls off hard, and a `PRESENCE` knob
//! reaches in to lift or tuck the speaker's own top. This atom is that last stage, and it is deliberately not a full
//! impulse-response convolution: a fixed windowed speaker impulse (computed once at `new`) plus two biquads — a fixed
//! lowpass for the sharp HF rolloff a 64-tap FIR cannot reach on its own, and a high shelf driven by `PRESENCE` — costs a
//! fixed handful of multiply-adds a sample, where a real cab IR at a usable length would cost a bank.
//!
//! Three promises the mixer relies on:
//!
//! - **The output is DC-blocked.** The impulse is zero-mean, so a constant input settles to zero; a bias or a DC offset in
//!   the chain never reaches the master's headroom.
//! - **Off is exact silence**, and switching it off clears the FIR history and the biquad states, so switching it back on
//!   cannot replay a shape from before.
//! - **Nothing allocates after `new`**; the impulse and the history ring are laid out once, and `process` works in the
//!   caller's buffer.

/// The number of taps in the speaker impulse. Part of the cab's contract: a fixed windowed impulse, not a full IR.
pub const FIR_LEN: usize = 64;

/// The fixed lowpass corner: the sharp top rolloff a 64-tap FIR cannot reach on its own.
const LOWPASS_HZ: f32 = 5_500.0;

/// The high shelf's corner: `PRESENCE` reaches into the speaker's own top, around the cone's breakup.
const PRESENCE_HZ: f32 = 3_000.0;

/// How far `PRESENCE` lifts or tucks the top, in dB: the centre is flat and the ends are ±6 dB.
const PRESENCE_DB: f32 = 6.0;

/// The resonance the speaker impulse rings at, in hertz — the box's own low-mid.
const RESONANCE_HZ: f32 = 400.0;

/// The decay of the speaker impulse, in 1/s: over [`FIR_LEN`] samples the ring dies to a whisper.
const DECAY: f32 = 2_000.0;

/// The frequency the impulse's passband is measured at, in hertz: a mid frequency a guitar's fundamentals and their
/// harmonics both live around, where the normalisation makes the cab pass a tone at about the level it arrived at.
const PASSBAND_HZ: f32 = 1_000.0;

/// A shelf's Q. RBJ's default slope: the corner is the half-gain point, which is what makes a shelf read as a corner.
const SHELF_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The alternating offset added to every biquad's input, in place of the flush-to-zero some platforms offer and others do
/// not: a silent input then cannot leave denormals in the filter's state. It alternates, so it has no DC and no level.
const DENORMAL_OFFSET: f32 = 1e-20;

/// How quiet is quiet: a sample below this is not worth hearing, and a run of them is a cab that has died.
const SILENCE: f32 = 1e-6;

/// How many consecutive near-silent samples make a dead cab. The shaper's and reverb's own run.
const SILENT_RUN: usize = 512;

/// A biquad's five coefficients, normalised by `a0`.
#[derive(Copy, Clone, Debug, Default)]
struct Coeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coeffs {
    /// RBJ's cookbook lowpass, at `hz` with the given Q.
    fn lowpass(hz: f32, q: f32, sample_rate: f32) -> Self {
        let w0 = std::f32::consts::TAU * hz / sample_rate;
        let (cos, sin) = (w0.cos(), w0.sin());
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 - cos) / 2.0 / a0,
            b1: (1.0 - cos) / a0,
            b2: (1.0 - cos) / 2.0 / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    /// RBJ's cookbook high shelf, at `hz` with the given Q and `db` of gain (0 dB is a wire).
    fn high_shelf(hz: f32, q: f32, db: f32, sample_rate: f32) -> Self {
        let a = 10f32.powf(db / 40.0);
        let w0 = std::f32::consts::TAU * hz / sample_rate;
        let (cos, sin) = (w0.cos(), w0.sin());
        let alpha = sin / (2.0 * q);
        let shelf = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos + shelf;
        Self {
            b0: a * ((a + 1.0) + (a - 1.0) * cos + shelf) / a0,
            b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cos) / a0,
            b2: a * ((a + 1.0) + (a - 1.0) * cos - shelf) / a0,
            a1: 2.0 * ((a - 1.0) - (a + 1.0) * cos) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos - shelf) / a0,
        }
    }
}

/// One biquad: its coefficients, the four floats of history behind them, and the denormal offset on its input.
struct Biquad {
    coeffs: Coeffs,
    /// Direct form I: the last two inputs and the last two outputs.
    x: [f32; 2],
    y: [f32; 2],
    dither: f32,
}

impl Biquad {
    fn new(coeffs: Coeffs) -> Self {
        Self {
            coeffs,
            x: [0.0; 2],
            y: [0.0; 2],
            dither: DENORMAL_OFFSET,
        }
    }

    /// One sample through the biquad, with the denormal offset on its input.
    fn process(&mut self, input: f32) -> f32 {
        self.dither = -self.dither;
        let x = input + self.dither;
        let Coeffs { b0, b1, b2, a1, a2 } = self.coeffs;
        let y = b0 * x + b1 * self.x[0] + b2 * self.x[1] - a1 * self.y[0] - a2 * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }

    fn clear(&mut self) {
        self.x = [0.0; 2];
        self.y = [0.0; 2];
        self.dither = DENORMAL_OFFSET;
    }
}

/// The fixed speaker impulse: a decaying resonance at [`RESONANCE_HZ`], faded to zero at the far end, made zero-mean, and
/// normalised so its passband gain is unity at [`PASSBAND_HZ`]. Computed once, at construction.
fn impulse(sample_rate: f32) -> [f32; FIR_LEN] {
    let rate = sample_rate.max(1.0);
    let mut imp = [0.0f32; FIR_LEN];
    for (i, h) in imp.iter_mut().enumerate() {
        let t = i as f32 / rate;
        // A raised cosine that is one at the onset and zero at the far end, so the truncated impulse does not ring at the
        // edge. The exponential decay is the cone's own.
        let fade = (std::f32::consts::FRAC_PI_2 * i as f32 / (FIR_LEN - 1) as f32).cos();
        *h = fade * (-DECAY * t).exp() * (std::f32::consts::TAU * RESONANCE_HZ * t).cos();
    }
    // Zero-mean: the impulse's DC is removed, so a constant input cannot pass. This is the cab's DC blocker.
    let mean = imp.iter().sum::<f32>() / FIR_LEN as f32;
    for h in imp.iter_mut() {
        *h -= mean;
    }
    // Normalise so the passband passes a tone at about the level it arrived at.
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, &h) in imp.iter().enumerate() {
        let phase = std::f32::consts::TAU * PASSBAND_HZ * i as f32 / rate;
        re += h * phase.cos();
        im -= h * phase.sin();
    }
    let mag = (re * re + im * im).sqrt().max(1e-9);
    for h in imp.iter_mut() {
        *h /= mag;
    }
    imp
}

/// A short speaker emulation. See the module documentation for what it promises and what it costs.
pub struct Cab {
    sample_rate: f32,
    /// The fixed speaker impulse, normalised once at construction.
    impulse: [f32; FIR_LEN],
    /// The delay-line history the FIR reads: the last [`FIR_LEN`] inputs, newest at `index`.
    history: [f32; FIR_LEN],
    index: usize,
    /// The fixed lowpass for the sharp HF rolloff, before the `PRESENCE` shelf.
    lowpass: Biquad,
    /// The high shelf `PRESENCE` drives.
    shelf: Biquad,
    /// `MASTER` as a plain output gain, 0…1.
    master: f32,
    on: bool,
    /// How many consecutive samples have been below [`SILENCE`], the input included.
    quiet: usize,
}

impl Cab {
    /// A cab at `sample_rate`, switched off, with the impulse and the history ring laid out once.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            sample_rate: rate,
            impulse: impulse(rate),
            history: [0.0; FIR_LEN],
            index: 0,
            lowpass: Biquad::new(Coeffs::lowpass(LOWPASS_HZ, SHELF_Q, rate)),
            shelf: Biquad::new(Coeffs::high_shelf(PRESENCE_HZ, SHELF_Q, 0.0, rate)),
            master: 1.0,
            on: false,
            quiet: SILENT_RUN,
        }
    }

    /// The two controls the panel draws, once a block: `presence` is a 0…1 knob where 0.5 is flat, `master` is a 0…1 output
    /// gain, and `on == false` clears what the FIR and the filters were holding so switching it back on cannot resume a
    /// shape from before.
    pub fn set(&mut self, on: bool, presence: f32, master: f32) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        let db = (presence.clamp(0.0, 1.0) - 0.5) * 2.0 * PRESENCE_DB;
        self.shelf = Biquad::new(Coeffs::high_shelf(
            PRESENCE_HZ,
            SHELF_Q,
            db,
            self.sample_rate,
        ));
        self.master = master.clamp(0.0, 1.0);
    }

    /// Filter `block` in place. Off, and a `MASTER` at zero, leave exact silence.
    pub fn process(&mut self, block: &mut [f32]) {
        if !self.on {
            block.fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let master = self.master;
        for sample in block.iter_mut() {
            let input = *sample;
            self.history[self.index] = input;
            let mut acc = 0.0;
            for (tap, &h) in self.impulse.iter().enumerate() {
                acc += self.history[(self.index + FIR_LEN - tap) % FIR_LEN] * h;
            }
            self.index = (self.index + 1) % FIR_LEN;
            let value = self.shelf.process(self.lowpass.process(acc));
            let out = value * master;
            *sample = out;
            if out.abs() < SILENCE && input.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the cab is off, or it has been below [`SILENCE`] for a run of samples.
    pub fn is_silent(&self) -> bool {
        !self.on || self.quiet >= SILENT_RUN
    }

    /// Drop everything the cab is holding: the FIR history and the two biquads' states.
    pub fn clear(&mut self) {
        self.history.fill(0.0);
        self.index = 0;
        self.lowpass.clear();
        self.shelf.clear();
        self.quiet = SILENT_RUN;
    }
}
