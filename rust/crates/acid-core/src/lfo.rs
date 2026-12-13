//! A low-frequency oscillator: one phase, four shapes, four destinations.
//!
//! The sampler's two LFOs are this, twice. It is deliberately general — a phase accumulator writing `-1.0..=1.0` — because the
//! destination is what turns that number into semitones, octaves, gain or pan, and keeping the two apart is what makes
//! "route an LFO at the cutoff" one line on the face rather than a new oscillator per destination.
//!
//! It runs **free**: not retriggered by a note, so every voice of a chord is modulated by the same phase, the way a rack's LFO
//! is. `chorus` and `phaser` keep their own, because theirs is a sine with a fixed job and a fixed range; this one is the
//! machine's, and a player can point it anywhere.

/// The LFO's shape — the `SHAPE` key's catalogue.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Shape {
    #[default]
    Sine,
    Triangle,
    Square,
    Saw,
}

impl Shape {
    /// Every shape the key offers, in the order the control shows them; the save file stores this position.
    pub const ALL: [Shape; 4] = [Shape::Sine, Shape::Triangle, Shape::Square, Shape::Saw];

    /// Where this shape sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|shape| *shape == self)
            .expect("every shape is in ALL")
    }

    /// The shape at `index`, clamped to the catalogue: a file from a newer build names a shape this one does not have, and
    /// clipping to the last entry is kinder than refusing to load.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The face's ASCII caption for this shape.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Sine => "SINE",
            Shape::Triangle => "TRI",
            Shape::Square => "SQR",
            Shape::Saw => "SAW",
        }
    }

    /// This shape at `phase` in `0.0..1.0`, in `-1.0..=1.0`.
    ///
    /// Every shape starts from a phase of zero and rises, so switching shape mid-note never jumps the value: the sine, the
    /// triangle and the saw all leave zero upwards. The square has no zero to leave, so it starts at its top — the same
    /// convention as taking the sign of the sine.
    fn at(self, phase: f32) -> f32 {
        match self {
            Shape::Sine => (core::f32::consts::TAU * phase).sin(),
            Shape::Triangle => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
            Shape::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Shape::Saw => 2.0 * phase - 1.0,
        }
    }
}

/// What an LFO can be routed to — the `DEST` key's catalogue.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Dest {
    #[default]
    Pitch,
    Cutoff,
    Amp,
    Pan,
}

impl Dest {
    /// Every destination the key offers, in the order the control shows them.
    pub const ALL: [Dest; 4] = [Dest::Pitch, Dest::Cutoff, Dest::Amp, Dest::Pan];

    /// Where this destination sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|dest| *dest == self)
            .expect("every destination is in ALL")
    }

    /// The destination at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The face's ASCII caption for this destination.
    pub fn name(self) -> &'static str {
        match self {
            Dest::Pitch => "PITCH",
            Dest::Cutoff => "CUTOFF",
            Dest::Amp => "AMP",
            Dest::Pan => "PAN",
        }
    }

    /// How far full depth reaches, in the destination's own unit: semitones, octaves, gain, pan.
    ///
    /// The depth is a knob in `0.0..=1.0` and each destination has its own idea of "all the way", so this is the one place
    /// those four numbers live: ±12 semitones is an octave either way, ±4 octaves is the filter's whole travel, ±0.5 is a
    /// tremolo that never quite cuts, and ±1 is hard left to hard right. A knob outside its travel clamps.
    pub fn amount(self, knob: f32) -> f32 {
        let knob = knob.clamp(0.0, 1.0);
        let full = match self {
            Dest::Pitch => 12.0,
            Dest::Cutoff => 4.0,
            Dest::Amp => 0.5,
            Dest::Pan => 1.0,
        };
        full * knob
    }
}

/// One LFO's four knobs, as a machine re-states them.
///
/// A machine holds two of these and pushes them into its [`Lfo`]s; the face and the save file carry the same four numbers.
/// It is a struct rather than four arguments so a re-statement at every block cannot swap two of them.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Setting {
    /// The `RATE` knob, `0.0..=1.0`, mapped by [`crate::param::lfo_rate_hz`].
    pub rate: f32,
    pub shape: Shape,
    pub dest: Dest,
    /// The `DEPTH` knob, `0.0..=1.0`, mapped by [`Dest::amount`].
    pub depth: f32,
}

impl Default for Setting {
    /// Flat: each catalogue's **first entry** at no depth — so a machine that has never been given settings is not modulated,
    /// and the face's rule ("a cycled key is lit when it is off its first entry") paints a fresh machine's row dark. A
    /// destination anywhere else would light a key on an LFO that moves nothing.
    fn default() -> Self {
        Self {
            rate: 0.0,
            shape: Shape::ALL[0],
            dest: Dest::ALL[0],
            depth: 0.0,
        }
    }
}

impl Setting {
    /// Point an `lfo` at these settings.
    pub fn apply_to(&self, lfo: &mut Lfo) {
        lfo.set(self.rate, self.shape, self.dest, self.depth);
    }
}

pub struct Lfo {
    sample_rate: f32,
    /// `0.0..1.0`, advanced by `step` per sample. Always wrapped, so a long run cannot lose precision to a big number.
    phase: f32,
    /// Phase per sample.
    step: f32,
    shape: Shape,
    dest: Dest,
    /// The `DEPTH` knob, `0.0..=1.0`.
    depth: f32,
    /// The last value [`Lfo::advance`] wrote, so a reader between blocks has the current one.
    value: f32,
}

impl Lfo {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            step: 0.0,
            shape: Shape::ALL[0],
            dest: Dest::ALL[0],
            depth: 0.0,
            value: 0.0,
        }
    }

    /// Point the LFO: the `RATE` knob position, a shape, one destination, and the `DEPTH` knob position.
    /// Re-stating a setting does not move the phase — a dial turn is heard at once, as the drum face's filter is.
    pub fn set(&mut self, rate_knob: f32, shape: Shape, dest: Dest, depth: f32) {
        self.step = crate::param::lfo_rate_hz(rate_knob) / self.sample_rate;
        self.shape = shape;
        self.dest = dest;
        self.depth = depth.clamp(0.0, 1.0);
    }

    /// Where this LFO is routed.
    pub fn dest(&self) -> Dest {
        self.dest
    }

    /// The depth, in the destination's own unit: [`Dest::amount`] of the `DEPTH` knob. What a machine multiplies the value by.
    pub fn amount(&self) -> f32 {
        self.dest.amount(self.depth)
    }

    /// One value per sample in `-1.0..=1.0`, unscaled: the caller multiplies by [`Lfo::amount`], because pitch is applied
    /// before the filter and amp after it, and one of the four destinations is the mixer's rather than the machine's.
    pub fn advance(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            *slot = self.tick();
        }
    }

    /// One sample of the LFO: the value at the current phase, then the phase moves on. The per-sample entry a machine uses
    /// when its voices are summed sample by sample.
    pub fn tick(&mut self) -> f32 {
        let value = self.shape.at(self.phase);
        self.value = value;
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        value
    }

    /// The value at the current phase, `-1.0..=1.0`.
    pub fn value(&self) -> f32 {
        self.value
    }
}
