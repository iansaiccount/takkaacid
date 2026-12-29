//! The CEAZY 8-step rate/level envelope runner.
//!
//! The patch owns the eight [`Step`]s and the end step; this module plays them.
//! The rate/level units and the `env_rate` shift table follow MAME's
//! BSD-3-Clause uPD933 model (`src/devices/sound/upd933.cpp`), normalised to
//! the device sample rate. Direction, sustain and end steps come from the
//! manual's envelope model: on key release the runner continues from the step
//! after the sustain point to the end step.

use super::patch::{Step, StepEnvelope};

/// The uPD933 stream rate the reference timing constants are expressed at.
const REFERENCE_RATE: f32 = 40_000.0;

/// Which of the three CZ envelope encodings a runner plays.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EnvelopeKind {
    Dca,
    Dcw,
    Dco,
}

/// The human level of a DCA step back in the 7-bit hardware level domain.
fn dca_raw_level(level: u8) -> f32 {
    if level == 0 {
        0.0
    } else {
        f32::from(level.saturating_add(28).min(127))
    }
}

/// The human level of a DCW step back in the 7-bit hardware level domain.
fn dcw_raw_level(level: u8) -> f32 {
    if level == 0 {
        0.0
    } else {
        (u32::from(level) * 127 / 99).min(127) as f32
    }
}

/// A DCO step level in semitones.
///
/// Levels at or below 63 use the 6.25-cent step unit; levels above the gap at
/// 64..=66 use the two-semitone unit, so level 66 is one octave and every six
/// levels above it adds another.
pub fn dco_semitones(level: u8) -> f32 {
    let raw = if level <= 63 {
        level
    } else {
        level.saturating_add(4).min(127)
    };
    let units = raw & 0x40 != 0;
    let magnitude = raw & 0x3f;
    if units {
        f32::from(magnitude) * 2.0
    } else {
        f32::from(magnitude) / 16.0
    }
}

fn dca_raw_rate(rate: u8) -> u8 {
    (u32::from(rate) * 119 / 99).min(127) as u8
}

fn dcw_raw_rate(rate: u8) -> u8 {
    if rate == 0 {
        8
    } else {
        (u32::from(rate) * 119 / 99 + 8).min(127) as u8
    }
}

fn dco_raw_rate(rate: u8) -> u8 {
    if rate == 0 {
        0
    } else {
        (u32::from(rate) * 127 / 99).min(127) as u8
    }
}

/// The uPD933 `env_rate` table: a 7-bit data byte becomes a per-sample step.
fn env_rate(data: u8) -> f32 {
    (((8 | (data & 7)) as u32) << (data >> 3)) as f32
}

/// How much a key's pitch speeds a DCA envelope per unit key follow (0..=9).
///
/// Higher keys shorten the envelope, approaching one octave of speed per
/// octave of pitch at full key follow.
pub fn dca_rate_scale(note: f32, key_follow: u8) -> f32 {
    let follow = f32::from(key_follow.min(9)) / 9.0;
    let octaves = (note - 60.0) / 12.0;
    2f32.powf(octaves * follow)
}

/// How much a key's pitch reduces the DCW effect per unit key follow (0..=9).
///
/// Higher keys approach a pure sine; the scale stays positive so the wave never
/// collapses completely.
pub fn dcw_effect_scale(note: f32, key_follow: u8) -> f32 {
    let follow = f32::from(key_follow.min(9)) / 9.0;
    let high = ((note - 60.0) / 48.0).clamp(0.0, 1.0);
    (1.0 - follow * high).clamp(0.25, 1.0)
}

/// One playing instance of a [`StepEnvelope`].
#[derive(Copy, Clone)]
pub struct EnvelopeRunner {
    kind: EnvelopeKind,
    sample_rate: f32,
    envelope: StepEnvelope,
    sustain_index: usize,
    end_index: usize,
    step_index: usize,
    current: f32,
    holding: bool,
    released: bool,
    finished: bool,
}

impl EnvelopeRunner {
    /// Create a runner for one envelope kind at `sample_rate`.
    pub fn new(sample_rate: f32, kind: EnvelopeKind, envelope: StepEnvelope) -> Self {
        let mut runner = Self {
            kind,
            sample_rate: sample_rate.max(1.0),
            envelope: StepEnvelope::default(),
            sustain_index: 0,
            end_index: 0,
            step_index: 0,
            current: 0.0,
            holding: false,
            released: false,
            finished: false,
        };
        runner.set_envelope(envelope);
        runner
    }

    /// Replace the envelope definition while keeping the current position.
    pub fn set_envelope(&mut self, envelope: StepEnvelope) {
        self.envelope = envelope;
        self.end_index = usize::from(self.envelope.end_step.clamp(1, 8) - 1);
        self.sustain_index =
            usize::from(self.envelope.sustain_step().clamp(1, 8) - 1).min(self.end_index);
        self.step_index = self.step_index.min(self.end_index);
    }

    /// Start (or retrigger) the envelope from zero.
    pub fn gate_on(&mut self) {
        self.step_index = 0;
        self.current = 0.0;
        self.holding = false;
        self.released = false;
        self.finished = false;
    }

    /// Release the key: leave the sustain hold and run on to the end step. At
    /// the end step itself, `tick` ramps the end level down to silence at the
    /// end step's rate, even when a patch stores a non-zero end level.
    pub fn gate_off(&mut self) {
        self.released = true;
        if self.holding {
            self.holding = false;
            if self.step_index < self.end_index {
                self.step_index += 1;
            }
        }
    }

    /// Whether the envelope has reached its end step after release.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// The current output: amplitude for DCA, bend amount for DCW, semitones
    /// for DCO.
    pub fn value(&self) -> f32 {
        match self.kind {
            EnvelopeKind::Dca => (self.current / 127.0).clamp(0.0, 1.0),
            EnvelopeKind::Dcw => (self.current / 127.0).clamp(0.0, 1.0),
            EnvelopeKind::Dco => self.current,
        }
    }

    fn target(&self, step: Step) -> f32 {
        match self.kind {
            EnvelopeKind::Dca => dca_raw_level(step.level),
            EnvelopeKind::Dcw => dcw_raw_level(step.level),
            EnvelopeKind::Dco => dco_semitones(step.level),
        }
    }

    fn delta(&self, rate: u8) -> f32 {
        let scale = REFERENCE_RATE / self.sample_rate;
        match self.kind {
            EnvelopeKind::Dca => env_rate(dca_raw_rate(rate)) / 262_144.0 * scale,
            EnvelopeKind::Dcw => env_rate(dcw_raw_rate(rate)) / 524_288.0 * scale,
            EnvelopeKind::Dco => env_rate(dco_raw_rate(rate)) / 1_048_576.0 * scale,
        }
    }

    /// Advance one sample and return the current output.
    pub fn tick(&mut self, rate_scale: f32) -> f32 {
        if !self.finished {
            let step = self.envelope.steps[self.step_index.min(7)];
            if self.released && self.step_index >= self.end_index {
                // The end step is the release section: its rate carries the
                // envelope to zero (a stored non-zero end level is released,
                // not held forever).
                let delta = self.delta(step.rate) * rate_scale.max(0.0);
                if self.current.abs() <= delta {
                    self.current = 0.0;
                    self.finished = true;
                } else if self.current > 0.0 {
                    self.current -= delta;
                } else {
                    self.current += delta;
                }
            } else {
                let target = self.target(step);
                if self.current != target {
                    let delta = self.delta(step.rate) * rate_scale.max(0.0);
                    if !step.falling {
                        if self.current > target || target - self.current <= delta {
                            self.current = target;
                        } else {
                            self.current += delta;
                        }
                    } else if self.current < target || self.current - target <= delta {
                        self.current = target;
                    } else {
                        self.current -= delta;
                    }
                }
                if self.current == target {
                    if self.step_index == self.sustain_index && !self.released {
                        self.holding = true;
                    } else if self.step_index < self.end_index {
                        self.step_index += 1;
                    } else {
                        self.finished = true;
                    }
                }
            }
        }
        self.value()
    }
}
