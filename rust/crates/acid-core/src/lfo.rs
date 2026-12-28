//! A low-frequency oscillator: one phase, four shapes, eight destinations.
//!
//! The sampler's two LFOs are this, twice. It is deliberately general — a phase accumulator writing `-1.0..=1.0` — because the
//! destination is what turns that number into semitones, octaves, gain, pan, a knob-travel offset for resonance, env-mod
//! or decay, or a rate offset for the other LFO; keeping the two apart is what makes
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
    /// The filter's resonance knob travel, `0.0..=1.0`.
    Resonance,
    /// The filter envelope's amount knob travel, `0.0..=1.0`.
    EnvMod,
    /// The decay knob travel, in its logarithmic `0.0..=1.0` position.
    Decay,
    /// LFO 2's rate knob travel, `0.0..=1.0`. Offered on LFO 1 only.
    Lfo2Rate,
}

impl Dest {
    /// Every destination the key offers, in the order the control shows them.
    pub const ALL: [Dest; 8] = [
        Dest::Pitch,
        Dest::Cutoff,
        Dest::Amp,
        Dest::Pan,
        Dest::Resonance,
        Dest::EnvMod,
        Dest::Decay,
        Dest::Lfo2Rate,
    ];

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
            Dest::Resonance => "RESO",
            Dest::EnvMod => "ENV MOD",
            Dest::Decay => "DECAY",
            Dest::Lfo2Rate => "LFO 2",
        }
    }

    /// Whether this LFO index (`0` for LFO 1, `1` for LFO 2) can choose this destination.
    ///
    /// Everything is offered on both LFOs except `Lfo2Rate`, which is LFO 1's route into LFO 2's rate; letting LFO 2 pick it
    /// would be a self-modulation loop with no meaning.
    pub fn allowed_on(self, lfo_index: usize) -> bool {
        match self {
            Dest::Pitch | Dest::Cutoff | Dest::Amp | Dest::Pan => true,
            Dest::Resonance | Dest::EnvMod | Dest::Decay => true,
            Dest::Lfo2Rate => lfo_index == 0,
        }
    }

    /// The next destination in [`Self::ALL`] order that the LFO at `lfo_index` is allowed to choose, wrapping.
    pub fn next_on(lfo_index: usize, current: Dest) -> Dest {
        let start = current.index();
        for step in 1..=Self::ALL.len() {
            let candidate = Self::ALL[(start + step) % Self::ALL.len()];
            if candidate.allowed_on(lfo_index) {
                return candidate;
            }
        }
        current
    }

    /// How far full depth reaches, in the destination's own unit.
    ///
    /// The depth is a knob in `0.0..=1.0` and each destination has its own idea of "all the way", so this is the one place
    /// those numbers live: ±12 semitones is an octave either way, ±4 octaves is the filter's whole travel, ±0.5 is a
    /// tremolo that never quite cuts, ±1 is hard left to hard right, and each of the four added destinations moves ±0.5 of
    /// its knob's travel. A knob outside its travel clamps.
    pub fn amount(self, knob: f32) -> f32 {
        let knob = knob.clamp(0.0, 1.0);
        let full = match self {
            Dest::Pitch => 12.0,
            Dest::Cutoff => 4.0,
            Dest::Amp => 0.5,
            Dest::Pan => 1.0,
            Dest::Resonance => 0.5,
            Dest::EnvMod => 0.5,
            Dest::Decay => 0.5,
            Dest::Lfo2Rate => 0.5,
        };
        full * knob
    }
}

/// The step count that switches an LFO's step retrigger off.
pub const RETRIGGER_OFF: u8 = 0;
/// The largest retrigger interval, in clock steps: twice the longest 1/32 bar, or four 1/16 bars.
pub const RETRIGGER_MAX: u8 = 64;

/// Keep a retrigger step count inside the catalogue.
pub fn clamp_retrigger(steps: u8) -> u8 {
    steps.min(RETRIGGER_MAX)
}

/// The dial position of a retrigger step count: `OFF` at 0.0, [`RETRIGGER_MAX`] at 1.0.
pub fn retrigger_position(steps: u8) -> f32 {
    f32::from(clamp_retrigger(steps)) / f32::from(RETRIGGER_MAX)
}

/// The whole-step detent nearest a dial position, clamped to `OFF..=RETRIGGER_MAX`.
pub fn retrigger_from_position(position: f32) -> u8 {
    (position.clamp(0.0, 1.0) * f32::from(RETRIGGER_MAX)).round() as u8
}

/// One LFO's settings, as a machine re-states them.
///
/// A machine holds two of these and pushes them into its [`Lfo`]s; the face and the save file carry the same six numbers.
/// It is a struct rather than five arguments so a re-statement at every block cannot swap two of them.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Setting {
    /// The `RATE` knob, `0.0..=1.0`, mapped by [`crate::param::lfo_rate_hz`].
    pub rate: f32,
    pub shape: Shape,
    pub dest: Dest,
    /// The `DEPTH` knob, `0.0..=1.0`, mapped by [`Dest::amount`].
    pub depth: f32,
    /// Restart this LFO every this many clock steps; [`RETRIGGER_OFF`] keeps it free-running.
    pub retrigger: u8,
    /// Whether this LFO modulates anything. Off zeroes its output while its phase keeps running, so turning it
    /// back on resumes at the current phase.
    pub on: bool,
}

impl Default for Setting {
    /// Flat: each catalogue's **first entry** at no depth and no retrigger — so a machine that has never been given
    /// settings is not modulated, and the face's rule ("a cycled key is lit when it is off its first entry") paints a
    /// fresh machine's row dark. A destination anywhere else would light a key on an LFO that moves nothing.
    fn default() -> Self {
        Self {
            rate: 0.0,
            shape: Shape::ALL[0],
            dest: Dest::ALL[0],
            depth: 0.0,
            retrigger: RETRIGGER_OFF,
            on: true,
        }
    }
}

impl Setting {
    /// Point an `lfo` at these settings.
    pub fn apply_to(&self, lfo: &mut Lfo) {
        lfo.set(self.rate, self.shape, self.dest, self.depth, self.on);
    }
}

pub struct Lfo {
    sample_rate: f32,
    /// `0.0..1.0`, advanced by `step` per sample. Always wrapped, so a long run cannot lose precision to a big number.
    phase: f32,
    /// Phase per sample, the ordinary no-modulation step.
    step: f32,
    /// The clamped `RATE` knob position, kept so a rate offset can map it without re-stating the setting.
    rate_knob: f32,
    shape: Shape,
    dest: Dest,
    /// The `DEPTH` knob, `0.0..=1.0`.
    depth: f32,
    /// The last value [`Lfo::advance`] wrote, so a reader between blocks has the current one.
    value: f32,
    /// Whether this LFO outputs its value; off leaves the phase free-running at zero output.
    on: bool,
}

impl Lfo {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            step: 0.0,
            rate_knob: 0.0,
            shape: Shape::ALL[0],
            dest: Dest::ALL[0],
            depth: 0.0,
            value: 0.0,
            on: true,
        }
    }

    /// Point the LFO: the `RATE` knob position, a shape, one destination, the `DEPTH` knob position and whether it is
    /// on. Re-stating a setting does not move the phase — a dial turn is heard at once, as the drum face's filter is.
    pub fn set(&mut self, rate_knob: f32, shape: Shape, dest: Dest, depth: f32, on: bool) {
        self.rate_knob = rate_knob.clamp(0.0, 1.0);
        self.step = crate::param::lfo_rate_hz(self.rate_knob) / self.sample_rate;
        self.shape = shape;
        self.dest = dest;
        self.depth = depth.clamp(0.0, 1.0);
        self.on = on;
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
    /// before the filter and amp after it, and the mixer's pan is not the machine's.
    pub fn advance(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            *slot = self.tick();
        }
    }

    /// One sample of the LFO: the value at the current phase, then the phase moves on. The per-sample entry a machine uses
    /// when its voices are summed sample by sample.
    pub fn tick(&mut self) -> f32 {
        self.tick_with_rate_offset(0.0)
    }

    /// One sample of the LFO with a knob-travel offset on its `RATE` knob: a zero offset is [`Lfo::tick`] exactly, and a
    /// non-zero offset maps `lfo_rate_hz((rate_knob + offset).clamp(0.0, 1.0))` for this sample's phase step without
    /// moving or resetting the accumulated phase.
    pub fn tick_with_rate_offset(&mut self, offset: f32) -> f32 {
        let value = self.shape.at(self.phase);
        self.value = value;
        let step = if offset == 0.0 {
            self.step
        } else {
            let knob = (self.rate_knob + offset).clamp(0.0, 1.0);
            crate::param::lfo_rate_hz(knob) / self.sample_rate
        };
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if self.on { value } else { 0.0 }
    }

    /// Restart at phase zero: the shape's own phase-0 value is shown until the next tick (or zero while off). Rate,
    /// shape, destination, depth and the on switch are unchanged.
    pub fn retrigger(&mut self) {
        self.phase = 0.0;
        self.value = if self.on { self.shape.at(0.0) } else { 0.0 };
    }

    /// The value at the current phase, `-1.0..=1.0`, or zero while the LFO is off.
    pub fn value(&self) -> f32 {
        if self.on { self.value } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrigger_resets_phase_and_value() {
        let mut lfo = Lfo::new(48_000.0);
        lfo.set(0.5, Shape::Saw, Dest::Pan, 1.0, true);
        lfo.advance(&mut vec![0.0f32; 1_000]);
        assert!(lfo.phase > 0.0, "phase moved before the reset");
        assert!(
            (lfo.value() - Shape::Saw.at(0.0)).abs() > 0.01,
            "the saw moved before the reset"
        );
        lfo.retrigger();
        assert_eq!(lfo.phase, 0.0);
        assert!((lfo.value() - Shape::Saw.at(0.0)).abs() < 1e-6);
        assert!((lfo.tick() - Shape::Saw.at(0.0)).abs() < 1e-6);
    }

    #[test]
    fn retrigger_position_maps_off_and_whole_steps() {
        assert_eq!(retrigger_position(RETRIGGER_OFF), 0.0);
        assert_eq!(retrigger_position(RETRIGGER_MAX), 1.0);
        assert_eq!(retrigger_from_position(0.0), RETRIGGER_OFF);
        assert_eq!(retrigger_from_position(1.0), RETRIGGER_MAX);
        for steps in RETRIGGER_OFF..=RETRIGGER_MAX {
            assert_eq!(
                retrigger_from_position(retrigger_position(steps)),
                steps,
                "every whole step has a round-trip detent"
            );
        }
        assert_eq!(retrigger_from_position(0.5), 32);
        assert_eq!(retrigger_from_position(-1.0), RETRIGGER_OFF);
        assert_eq!(retrigger_from_position(2.0), RETRIGGER_MAX);
    }

    #[test]
    fn retrigger_values_clamp_to_the_catalogue() {
        assert_eq!(clamp_retrigger(0), RETRIGGER_OFF);
        assert_eq!(clamp_retrigger(RETRIGGER_MAX), RETRIGGER_MAX);
        assert_eq!(clamp_retrigger(200), RETRIGGER_MAX);
        assert_eq!(retrigger_position(200), 1.0);
    }

    #[test]
    fn a_rate_offset_moves_the_phase_without_resetting_it() {
        let sr = 48_000.0;
        // A zero offset is the ordinary tick, sample for sample.
        let mut plain = Lfo::new(sr);
        let mut zero = Lfo::new(sr);
        plain.set(0.5, Shape::Sine, Dest::Amp, 1.0, true);
        zero.set(0.5, Shape::Sine, Dest::Amp, 1.0, true);
        for _ in 0..1_000 {
            assert_eq!(
                plain.tick().to_bits(),
                zero.tick_with_rate_offset(0.0).to_bits()
            );
        }

        // Positive and negative offsets change the phase speed by the mapped rate, without wrapping or resetting.
        let advance = |offset: f32| {
            let mut lfo = Lfo::new(sr);
            lfo.set(0.5, Shape::Sine, Dest::Amp, 1.0, true);
            for _ in 0..200 {
                lfo.tick();
            }
            let before = lfo.phase;
            let value = lfo.tick_with_rate_offset(offset);
            assert_eq!(value, Shape::Sine.at(before));
            (lfo.phase - before).rem_euclid(1.0)
        };
        let up = advance(0.5);
        let still = advance(0.0);
        let down = advance(-0.5);
        assert!(
            up > still && still > down,
            "up {up}, still {still}, down {down}"
        );
        assert!((up - crate::param::lfo_rate_hz(1.0) / sr).abs() < 1e-6);
        assert!((down - crate::param::lfo_rate_hz(0.0) / sr).abs() < 1e-6);

        // A long-running LFO keeps its accumulated phase through a non-zero offset.
        let mut lfo = Lfo::new(sr);
        lfo.set(0.5, Shape::Sine, Dest::Amp, 1.0, true);
        for _ in 0..1_000 {
            lfo.tick();
        }
        let before = lfo.phase;
        assert!(before > 0.01, "the phase accumulated {before}");
        lfo.tick_with_rate_offset(0.5);
        assert!(
            lfo.phase > before,
            "a rate change must not reset the phase: {before} -> {}",
            lfo.phase
        );
    }

    #[test]
    fn setting_default_is_on() {
        assert!(Setting::default().on, "a fresh LFO moderates");
    }

    #[test]
    fn an_off_lfo_outputs_zero_while_its_phase_advances() {
        let sr = 48_000.0;
        let mut lfo = Lfo::new(sr);
        lfo.set(1.0, Shape::Sine, Dest::Amp, 1.0, false);
        for _ in 0..1_000 {
            assert_eq!(lfo.tick(), 0.0, "an off LFO outputs zero");
        }
        assert!(lfo.phase > 0.0, "the phase still advances while off");
        assert_eq!(lfo.value(), 0.0, "an off LFO reports zero");
        let before = lfo.phase;
        assert_eq!(
            lfo.tick_with_rate_offset(0.25),
            0.0,
            "an off LFO outputs zero with a rate offset too"
        );
        assert!(
            lfo.phase > before,
            "the phase still advances with an offset"
        );
        lfo.retrigger();
        assert_eq!(lfo.phase, 0.0, "retrigger restarts the phase");
        assert_eq!(lfo.value(), 0.0, "an off retrigger reports zero");

        for _ in 0..1_000 {
            lfo.tick();
        }
        let phase_off = lfo.phase;
        lfo.set(1.0, Shape::Sine, Dest::Amp, 1.0, true);
        assert_eq!(lfo.phase, phase_off, "turning on does not reset the phase");
        let resumed = lfo.tick();
        assert_eq!(resumed, Shape::Sine.at(phase_off));
        assert_ne!(resumed, 0.0, "it resumes at the current, non-zero phase");
        let mut saw_positive = resumed > 0.0;
        let mut saw_negative = resumed < 0.0;
        // A full cycle at 8 Hz and 48 kHz is 6000 samples; tick well past that so both signs appear.
        for _ in 0..12_000 {
            let value = lfo.tick();
            saw_positive |= value > 0.0;
            saw_negative |= value < 0.0;
        }
        assert!(
            saw_positive && saw_negative,
            "the resumed LFO oscillates: positive {saw_positive}, negative {saw_negative}"
        );
    }

    #[test]
    fn apply_to_carries_on() {
        let mut lfo = Lfo::new(48_000.0);
        let off = Setting {
            rate: 0.5,
            shape: Shape::Saw,
            dest: Dest::Amp,
            depth: 1.0,
            retrigger: 0,
            on: false,
        };
        off.apply_to(&mut lfo);
        assert!(!lfo.on, "apply_to carries the off switch");
        assert_eq!(lfo.tick(), 0.0, "the applied off setting outputs zero");

        let on = Setting { on: true, ..off };
        on.apply_to(&mut lfo);
        assert!(lfo.on, "apply_to carries the on switch");
        assert_ne!(
            lfo.tick(),
            0.0,
            "the applied on setting modulates at the current phase"
        );
    }
}
