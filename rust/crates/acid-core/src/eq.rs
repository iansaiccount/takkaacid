//! A three-band console EQ: a low shelf, a bell and a high shelf, and a wire when every band is at the centre.
//!
//! This is the thing every mix reaches for first, so it is deliberately not a parametric: three fixed frequencies in the
//! places a broad stroke goes, and a gain each. RBJ's cookbook coefficients, computed from a gain that moves in steps small
//! enough not to be heard, in the order low → bell → high.
//!
//! Three promises the mixer relies on:
//!
//! - **A band at 0 dB is a bypass**, sample for sample — not a very small EQ. Three centred knobs therefore cost nothing at
//!   all and write exactly what came in, which is what lets the default console be the sound phase 10 left behind.
//! - **A gain never steps the coefficients.** A hand sweeping a knob moves the band's gain by at most
//!   [`MAX_STEP_DB_PER_BLOCK`] a block, so a shelf bends rather than zippers.
//! - **Nothing allocates after `new`**; `process` works in the caller's buffer and touches no heap.

/// The corner of the low shelf. Below the bass's fundamentals' second harmonic, where a kick and a bass fight.
pub const LOW_HZ: f32 = 120.0;

/// The centre of the bell. Where a boxy small room and a nasal bass both live.
pub const MID_HZ: f32 = 1_000.0;

/// The corner of the high shelf. Above the acid line's bite, where the hats and the noise sit.
pub const HIGH_HZ: f32 = 6_000.0;

/// The bell's Q. Broad enough to be a tone control and narrow enough to lift one thing out of a mix.
pub const MID_Q: f32 = 0.9;

/// The most either end of a gain knob reaches, in dB.
pub const MAX_DB: f32 = 15.0;

/// How far a band's gain may move in one block, in dB.
///
/// This is the number that keeps a sweep from sounding like a zipper: the coefficients are rebuilt from the gain at the
/// top of every block, and a jump of fifteen of them at once is a discontinuity in the filter's own arithmetic, which is
/// audible on a shelf however fast the blocks are. At 1.5 dB a block a knob takes about a tenth of a second to reach a
/// rail, which reads as a control being turned rather than as a switch.
pub const MAX_STEP_DB_PER_BLOCK: f32 = 1.5;

/// The block the slew is quoted against, in samples: ten milliseconds at 48 kHz, which is a device buffer rather than
/// the audio crate's `MAX_BLOCK` — that is only the bound on the mixer's scratch, not what a sound card asks for.
///
/// The slew advances once per window of this many samples *however the calls are chopped*, so the same knob move takes the
/// same time at any buffer size — a rate limit measured in calls would be twice as fast at 256 samples a call.
const BLOCK_SAMPLES: usize = 512;

/// A shelf's Q. RBJ's default slope: the corner is the half-gain point, which is what makes a shelf read as a corner and
/// makes the two shelves behave alike.
const SHELF_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The alternating offset added to every engaged band's input, in place of the flush-to-zero some platforms offer and
/// others do not: a silent input then cannot leave denormals in the filter's state. See the reverb's copy for why it
/// alternates.
const DENORMAL_OFFSET: f32 = 1e-20;

/// Which of the three cookbook formulas a band is.
#[derive(Copy, Clone, Debug)]
enum Shape {
    LowShelf,
    Bell,
    HighShelf,
}

/// One band's identity: its shape, where it sits, and how wide it is.
#[derive(Copy, Clone)]
struct Spec {
    shape: Shape,
    hz: f32,
    q: f32,
}

/// The three bands, **in the order the signal passes them and the order of the knobs the panel draws and the file saves**:
/// `[0]` is `LOW`, `[1]` is `MID`, `[2]` is `HIGH`. The panel's `EqBand::ALL`, `SharedState`'s three fields and `persist::Mix`'s
/// three agree with it by name, which the design left bespoke on purpose; this table is where the order is *defined*, and
/// `each_band_moves_its_own_frequency_and_leaves_the_others` pins it by moving one knob and measuring that band's own
/// frequency.
const BANDS: [Spec; 3] = [
    Spec {
        shape: Shape::LowShelf,
        hz: LOW_HZ,
        q: SHELF_Q,
    },
    Spec {
        shape: Shape::Bell,
        hz: MID_HZ,
        q: MID_Q,
    },
    Spec {
        shape: Shape::HighShelf,
        hz: HIGH_HZ,
        q: SHELF_Q,
    },
];

/// A knob position as decibels: the centre is exactly 0 dB and the ends are ±[`MAX_DB`].
///
/// Linear in dB across the travel, because a gain knob that is logarithmic in itself would put the useful two or three dB
/// in the middle of a curve and leave the rest unusable.
pub fn gain_db(knob: f32) -> f32 {
    (knob.clamp(0.0, 1.0) - 0.5) * 2.0 * MAX_DB
}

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
    /// RBJ's cookbook, for the band `spec` at `db` of gain on a filter running at `sample_rate`.
    fn new(spec: Spec, db: f32, sample_rate: f32) -> Self {
        let a = 10f32.powf(db / 40.0);
        let w0 = std::f32::consts::TAU * spec.hz / sample_rate;
        let (cos, sin) = (w0.cos(), w0.sin());
        let alpha = sin / (2.0 * spec.q);
        // The shelf formulas share this term; the bell has no use for it.
        let shelf = 2.0 * a.sqrt() * alpha;
        let (b0, b1, b2, a0, a1, a2) = match spec.shape {
            Shape::LowShelf => (
                a * ((a + 1.0) - (a - 1.0) * cos + shelf),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - shelf),
                (a + 1.0) + (a - 1.0) * cos + shelf,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - shelf,
            ),
            Shape::Bell => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            Shape::HighShelf => (
                a * ((a + 1.0) + (a - 1.0) * cos + shelf),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - shelf),
                (a + 1.0) - (a - 1.0) * cos + shelf,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - shelf,
            ),
        };
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

/// One band: its coefficients, the six floats of history behind them, and where its gain is on the way to the knob.
struct Band {
    spec: Spec,
    coeffs: Coeffs,
    /// Direct form I: the last two inputs and the last two outputs.
    x: [f32; 2],
    y: [f32; 2],
    /// The gain the coefficients were built from, in dB — where the slew has got to, and the reason a band is bypassed
    /// only once it has *arrived* at 0 dB rather than as soon as the knob passes the centre.
    db: f32,
    /// The gain the knob is asking for, in dB.
    target: f32,
    dither: f32,
}

impl Band {
    fn new(spec: Spec, sample_rate: f32) -> Self {
        Self {
            spec,
            coeffs: Coeffs::new(spec, 0.0, sample_rate),
            x: [0.0; 2],
            y: [0.0; 2],
            db: 0.0,
            target: 0.0,
            dither: DENORMAL_OFFSET,
        }
    }

    /// Whether this band is a wire: its settled gain is **exactly** 0 dB.
    fn bypassed(&self) -> bool {
        self.db == 0.0
    }

    /// Move the gain one block towards the knob, and rebuild the coefficients only if it moved. Arriving is exact, so a
    /// band coming back to the centre lands on 0 dB rather than near it.
    fn advance(&mut self, sample_rate: f32) {
        let delta = self.target - self.db;
        if delta == 0.0 {
            return;
        }
        self.db += if delta.abs() <= MAX_STEP_DB_PER_BLOCK {
            delta
        } else {
            MAX_STEP_DB_PER_BLOCK.copysign(delta)
        };
        self.coeffs = Coeffs::new(self.spec, self.db, sample_rate);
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

    /// Zero the history and the denormal offset. The gain is left where it is: clearing the state is not the same
    /// question as where the band is going.
    fn clear(&mut self) {
        self.x = [0.0; 2];
        self.y = [0.0; 2];
        self.dither = DENORMAL_OFFSET;
    }
}

/// A three-band console EQ. See the module documentation for what it promises.
pub struct Eq {
    bands: [Band; 3],
    sample_rate: f32,
    /// Samples since the last coefficient rebuild. The slew advances at the top of every [`BLOCK_SAMPLES`] window, so it
    /// is counted across calls rather than per call.
    clock: usize,
    on: bool,
}

impl Eq {
    /// An EQ at `sample_rate`, switched off and at the centre: three bands, each a wire, and no state to speak of.
    pub fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            bands: BANDS.map(|spec| Band::new(spec, rate)),
            sample_rate: rate,
            clock: 0,
            on: false,
        }
    }

    /// The three knob positions and the `ON` key. `0.5` is 0 dB on every knob.
    ///
    /// Called once a block, so this only records what to head for: the moving happens in [`Eq::process`], at the block
    /// rate, which is what keeps a swept knob from stepping the coefficients.
    pub fn set(&mut self, on: bool, knobs: [f32; 3]) {
        if self.on && !on {
            self.clear();
        }
        self.on = on;
        for (band, knob) in self.bands.iter_mut().zip(knobs) {
            band.target = gain_db(knob);
        }
    }

    /// Filter `block` in place. A band that has settled at 0 dB, and an EQ that is off, leave the samples untouched.
    pub fn process(&mut self, block: &mut [f32]) {
        if !self.on {
            return;
        }
        let mut start = 0;
        while start < block.len() {
            if self.clock == 0 {
                for band in &mut self.bands {
                    band.advance(self.sample_rate);
                }
            }
            let take = (BLOCK_SAMPLES - self.clock).min(block.len() - start);
            let chunk = &mut block[start..start + take];
            if self.bands.iter().any(|band| !band.bypassed()) {
                for sample in chunk.iter_mut() {
                    let mut value = *sample;
                    for band in &mut self.bands {
                        if !band.bypassed() {
                            value = band.process(value);
                        }
                    }
                    *sample = value;
                }
            }
            start += take;
            self.clock = (self.clock + take) % BLOCK_SAMPLES;
        }
    }

    /// Drop every band's history, so a filter coming back does not start from a stale one.
    pub fn clear(&mut self) {
        for band in &mut self.bands {
            band.clear();
        }
        self.clock = 0;
    }
}
