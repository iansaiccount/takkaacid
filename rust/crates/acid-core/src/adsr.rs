//! The machine-level ADSR amp envelope settings, in knob positions.
//!
//! The envelope state itself is [`crate::envelope::Envelope`]. This module owns the mapping from the four face
//! controls and the launch/migration values the sampler and FM machine share.

use crate::param;
use crate::voice::DEFAULT_DECAY_KNOB;

/// The legacy sampler envelope's fixed attack, in milliseconds.
pub const LEGACY_ATTACK_MS: f32 = 2.0;
/// The legacy sampler envelope's fixed sustain.
pub const LEGACY_SUSTAIN: f32 = 0.35;
/// The legacy sampler envelope's fixed release, in milliseconds.
pub const LEGACY_RELEASE_MS: f32 = 20.0;

/// The four amp-envelope controls, as knob positions in `0.0..=1.0`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AmpEnvSettings {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

/// The physical values the envelope runs with.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MappedAmpEnv {
    pub attack_ms: f32,
    pub decay_seconds: f32,
    pub sustain: f32,
    pub release_ms: f32,
}

impl AmpEnvSettings {
    /// The old sampler envelope: 2 ms attack, decay from the old tone `DECAY` knob position, 35% sustain, 20 ms
    /// release. A saved sampler's old sound is reproduced by seeding `decay` from its saved tone `DECAY`.
    pub fn legacy_sampler(decay_knob: f32) -> Self {
        Self {
            attack: param::amp_env_position_ms(LEGACY_ATTACK_MS),
            decay: unit(decay_knob),
            sustain: LEGACY_SUSTAIN,
            release: param::amp_env_position_ms(LEGACY_RELEASE_MS),
        }
    }

    /// What a fresh sampler/poly-sampler launches on.
    pub fn sampler_launch() -> Self {
        Self::legacy_sampler(DEFAULT_DECAY_KNOB)
    }

    /// FM's neutral launch: 0 ms attack, 100% sustain, 0 ms release. Decay is ignored while sustain is 100%, and the
    /// FM machine skips its VCA entirely while these three controls are untouched.
    pub const fn fm_launch() -> Self {
        Self {
            attack: 0.0,
            decay: DEFAULT_DECAY_KNOB,
            sustain: 1.0,
            release: 0.0,
        }
    }

    /// Clamp every position into `0.0..=1.0`, repairing non-finite values to the minimum (sustain stays 1 only when
    /// already finite at 1).
    pub fn clamped(self) -> Self {
        Self {
            attack: finite_unit(self.attack),
            decay: finite_unit(self.decay),
            sustain: finite_unit(self.sustain),
            release: finite_unit(self.release),
        }
    }

    /// Whether the FM VCA is at its neutral pass-through setting: attack and release at zero, sustain at 100%.
    /// Decay is deliberately ignored because decaying from 1 to 1 is a no-op.
    pub fn is_fm_neutral(&self) -> bool {
        self.attack <= 0.0 && self.sustain >= 1.0 && self.release <= 0.0
    }

    /// Convert the four positions to envelope times and level. Exact legacy constants are returned when the two time
    /// positions are the legacy launch positions, preserving bit-identical old sampler renders through the powf round
    /// trip.
    pub fn mapped(self) -> MappedAmpEnv {
        let attack_ms = if self.attack == param::amp_env_position_ms(LEGACY_ATTACK_MS) {
            LEGACY_ATTACK_MS
        } else {
            param::amp_env_ms(self.attack)
        };
        let release_ms = if self.release == param::amp_env_position_ms(LEGACY_RELEASE_MS) {
            LEGACY_RELEASE_MS
        } else {
            param::amp_env_ms(self.release)
        };
        MappedAmpEnv {
            attack_ms,
            decay_seconds: param::decay_seconds(self.decay),
            sustain: self.sustain.clamp(0.0, 1.0),
            release_ms,
        }
    }
}

fn finite_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn unit(value: f32) -> f32 {
    finite_unit(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_launch_maps_to_the_old_exact_envelope() {
        let mapped = AmpEnvSettings::legacy_sampler(0.6).mapped();
        assert_eq!(mapped.attack_ms, LEGACY_ATTACK_MS);
        assert_eq!(mapped.decay_seconds, param::decay_seconds(0.6));
        assert_eq!(mapped.sustain, LEGACY_SUSTAIN);
        assert_eq!(mapped.release_ms, LEGACY_RELEASE_MS);
    }

    #[test]
    fn fm_launch_is_neutral_and_effective_controls_leave_it() {
        let fm = AmpEnvSettings::fm_launch();
        assert!(fm.is_fm_neutral());
        assert!(AmpEnvSettings { decay: 1.0, ..fm }.is_fm_neutral());
        assert!(!AmpEnvSettings { attack: 0.1, ..fm }.is_fm_neutral());
        assert!(!AmpEnvSettings { sustain: 0.9, ..fm }.is_fm_neutral());
        assert!(!AmpEnvSettings { release: 0.1, ..fm }.is_fm_neutral());
    }
}
