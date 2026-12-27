//! The single place a knob position becomes a physical unit.
//!
//! Every user-facing tuning control is a knob in `0.0..=1.0`; these functions turn that into hertz,
//! seconds or semitones. The UI never duplicates a mapping, so a change here changes the panel too.

/// TUNING: one octave either side of centre, linear.
/// TUNING: one octave either side of centre, linear.
pub fn tuning_semitones(k: f32) -> f32 {
    -12.0 + 24.0 * k.clamp(0.0, 1.0)
}

/// The pitch shift in semitones from the `TUNING` knob and a performance transpose.
pub fn pitch_semitones(tuning_knob: f32, transpose: i32) -> f32 {
    tuning_semitones(tuning_knob) + transpose as f32
}

/// The frequency multiplier the voice applies from the `TUNING` knob and a performance transpose.
pub fn pitch_ratio(tuning_knob: f32, transpose: i32) -> f32 {
    2.0f32.powf(pitch_semitones(tuning_knob, transpose) / 12.0)
}

/// CUT OFF: logarithmic, 80 Hz to 8 kHz.
pub fn cutoff_hz(k: f32) -> f32 {
    log_map(k, 80.0, 8_000.0)
}

/// DECAY: logarithmic, 30 ms to 2 s.
pub fn decay_seconds(k: f32) -> f32 {
    log_map(k, 0.03, 2.0)
}

/// Attack/release time of the amp envelope: 0 ms at the bottom, 2 s at the top, exponentially shaped so the low end
/// has room. Position zero is exactly zero rather than a near-zero minimum.
pub fn amp_env_ms(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    if k <= 0.0 {
        0.0
    } else {
        2001.0f32.powf(k) - 1.0
    }
}

/// The inverse of [`amp_env_ms`]: the knob position giving `ms`.
pub fn amp_env_position_ms(ms: f32) -> f32 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0.0;
    }
    ((ms + 1.0).ln() / 2001.0f32.ln()).clamp(0.0, 1.0)
}

/// ENV MOD: how far the filter envelope sweeps, `0.0..=1.0`.
pub fn env_mod(k: f32) -> f32 {
    k.clamp(0.0, 1.0)
}

/// RESONANCE: tapered so the first third stays tame and the last third screams.
pub fn resonance(k: f32) -> f32 {
    k.clamp(0.0, 1.0).powf(1.5)
}

/// ACCENT: how much an accented step pushes, `0.0..=1.0`.
pub fn accent_amount(k: f32) -> f32 {
    k.clamp(0.0, 1.0)
}

/// The time constant of the master VOLUME ramp, in milliseconds.
///
/// One number for both machines: the mixer's strip gain ramps with it, and so does the mute beside it, so a knob turn and a
/// mute sound the same on either face. Here rather than in the mixer and the panel, so the three cannot drift apart into a
/// click.
pub const VOLUME_MS: f32 = 10.0;

/// FREE `TIME`: a delay's repeat between 10 ms and one second, logarithmically.
///
/// The synced mode is a catalogue of divisions; this is the other half of the same knob, and the range is a dub echo's —
/// shorter is a slapback that stops being a repeat, longer than a second is a second delay's job. A time longer than the
/// line is clamped by the delay itself, which is what a free time means.
pub fn free_delay_seconds(k: f32) -> f32 {
    log_map(k, 0.010, 1.0)
}

/// VOLUME: perceptual taper, quiet half of the range.
pub fn master_volume(k: f32) -> f32 {
    k.clamp(0.0, 1.0).powf(2.0)
}

/// The ends of the two swept effects' `RATE` knob, in hertz: a slow drift at the bottom of the travel and a shimmer at the top.
///
/// One mapping for both — the chorus's LFO and the phaser's — because they are the same control on two rows of the same band, and
/// a player who has found the fast end on one should find it in the same place on the other. Neither follows the tempo: the delay
/// owns the synced clock, and two clocks in one console would be a second thing to learn.
pub const LFO_MIN_HZ: f32 = 0.05;
pub const LFO_MAX_HZ: f32 = 8.0;

/// A `RATE` position as hertz, logarithmically: even steps in octaves, which is how a sweep is heard.
pub fn lfo_rate_hz(k: f32) -> f32 {
    log_map(k, LFO_MIN_HZ, LFO_MAX_HZ)
}

/// How long a return takes to fade to silence when its effect is switched off or the device that owned it has gone, in
/// milliseconds.
///
/// One number for every effect: the mixer fades a removed device's reverb with it, and [`crate::delay::Delay`] fades its
/// own return with it when `ON` goes off, so "how long does a dying tail take" has one answer in the tree rather than two
/// constants that can drift apart into a click.
pub const DYING_MS: f32 = 50.0;

/// Logarithmic interpolation between two positive bounds.
fn log_map(k: f32, min: f32, max: f32) -> f32 {
    min * (max / min).powf(k.clamp(0.0, 1.0))
}

#[derive(Copy, Clone, Debug)]
pub struct Smooth {
    value: f32,
    coeff: f32,
}

impl Smooth {
    /// `ms` is the time constant; `sample_rate` is the engine's rate.
    pub fn new(value: f32, ms: f32, sample_rate: f32) -> Self {
        let samples = (ms * 0.001 * sample_rate).max(1.0);
        Self {
            value,
            coeff: 1.0 - (-1.0 / samples).exp(),
        }
    }

    /// Move one sample towards `target` and return the current value.
    pub fn process(&mut self, target: f32) -> f32 {
        self.value += (target - self.value) * self.coeff;
        self.value
    }

    /// Jump straight to `target` (used when a note starts from silence).
    pub fn snap(&mut self, target: f32) {
        self.value = target;
    }

    /// The current smoothed value.
    pub fn value(&self) -> f32 {
        self.value
    }
}
