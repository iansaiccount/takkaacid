//! The twelve JUNIOR dials, the `WAVE` selector and the chorus keys, as one catalogue per kind of control.
//!
//! The Junior's tone stage is not the 303's, so none of its dials can borrow `crate::knobs::Knob`: `CUT OFF`, `RES` and
//! `ENV` are the cascaded-OTA filter's, not the ladder's. Each dial drives one field of the playing `JuniorPatch` — the
//! patch is the engine's one source, so a turn clones it, edits the field and publishes a fresh `Arc`. The patch's own
//! `Wave` and `Chorus` enums are the engine's and the SysEx's, reused here so there is never a second enum over one axis.

use acid_core::junior::{Chorus, JuniorPatch, Wave};

use crate::midi::performance::{DeviceScope, PerformanceTarget};
use crate::state::SharedState;

/// One Junior dial. Drawn in [`JuniorKnob::ALL`] order: the six-cell tone row first, then `LFO`'s three and `VCF`'s three.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum JuniorKnob {
    Pwm,
    Sub,
    Noise,
    Cutoff,
    Res,
    Env,
    LfoRate,
    LfoDelay,
    ToDco,
    ToVcf,
    KeyTrack,
    Level,
}

/// Which part of the Junior face a dial belongs to: the tone row, or one of the two boxed rows beneath it.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Group {
    Tone,
    Lfo,
    Vcf,
}

impl JuniorKnob {
    /// Every Junior dial, in the order the face draws them.
    pub const ALL: [JuniorKnob; 12] = [
        JuniorKnob::Pwm,
        JuniorKnob::Sub,
        JuniorKnob::Noise,
        JuniorKnob::Cutoff,
        JuniorKnob::Res,
        JuniorKnob::Env,
        JuniorKnob::LfoRate,
        JuniorKnob::LfoDelay,
        JuniorKnob::ToDco,
        JuniorKnob::ToVcf,
        JuniorKnob::KeyTrack,
        JuniorKnob::Level,
    ];

    /// Where this dial sits in [`Self::ALL`], and in `PanelState::junior_knobs` and the dial's egui id.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|knob| *knob == self)
            .expect("every Junior dial is in ALL")
    }

    /// The dial at `index`, clamped to the catalogue: a saved mapping from a newer build cannot name a dial this one
    /// lacks.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The part of the face this dial is drawn in.
    pub fn group(self) -> Group {
        match self {
            JuniorKnob::Pwm
            | JuniorKnob::Sub
            | JuniorKnob::Noise
            | JuniorKnob::Cutoff
            | JuniorKnob::Res
            | JuniorKnob::Env => Group::Tone,
            JuniorKnob::LfoRate | JuniorKnob::LfoDelay | JuniorKnob::ToDco => Group::Lfo,
            JuniorKnob::ToVcf | JuniorKnob::KeyTrack | JuniorKnob::Level => Group::Vcf,
        }
    }

    /// The static silkscreen caption in upper case.
    pub fn caption(self) -> &'static str {
        match self {
            JuniorKnob::Pwm => "PWM",
            JuniorKnob::Sub => "SUB",
            JuniorKnob::Noise => "NOISE",
            JuniorKnob::Cutoff => "CUT OFF",
            JuniorKnob::Res => "RES",
            JuniorKnob::Env => "ENV",
            JuniorKnob::LfoRate => "RATE",
            JuniorKnob::LfoDelay => "DELAY",
            JuniorKnob::ToDco => "TO DCO",
            JuniorKnob::ToVcf => "TO VCF",
            JuniorKnob::KeyTrack => "KEY TRACK",
            JuniorKnob::Level => "LEVEL",
        }
    }

    /// The one mapping from a dial to its `JuniorPatch` field: `read` and `publish` both walk through these accessors, so
    /// a permuted arm cannot make a knob read one field and write another.
    fn field(self) -> Field {
        match self {
            JuniorKnob::Pwm => Field {
                get: |patch| patch.pwm,
                set: |patch| &mut patch.pwm,
            },
            JuniorKnob::Sub => Field {
                get: |patch| patch.sub,
                set: |patch| &mut patch.sub,
            },
            JuniorKnob::Noise => Field {
                get: |patch| patch.noise,
                set: |patch| &mut patch.noise,
            },
            JuniorKnob::Cutoff => Field {
                get: |patch| patch.vcf_freq,
                set: |patch| &mut patch.vcf_freq,
            },
            JuniorKnob::Res => Field {
                get: |patch| patch.vcf_res,
                set: |patch| &mut patch.vcf_res,
            },
            JuniorKnob::Env => Field {
                get: |patch| patch.vcf_env,
                set: |patch| &mut patch.vcf_env,
            },
            JuniorKnob::LfoRate => Field {
                get: |patch| patch.lfo_rate,
                set: |patch| &mut patch.lfo_rate,
            },
            JuniorKnob::LfoDelay => Field {
                get: |patch| patch.lfo_delay,
                set: |patch| &mut patch.lfo_delay,
            },
            JuniorKnob::ToDco => Field {
                get: |patch| patch.dco_lfo,
                set: |patch| &mut patch.dco_lfo,
            },
            JuniorKnob::ToVcf => Field {
                get: |patch| patch.vcf_lfo,
                set: |patch| &mut patch.vcf_lfo,
            },
            JuniorKnob::KeyTrack => Field {
                get: |patch| patch.vcf_key,
                set: |patch| &mut patch.vcf_key,
            },
            JuniorKnob::Level => Field {
                get: |patch| patch.level,
                set: |patch| &mut patch.level,
            },
        }
    }

    /// The performance-learn target this dial teaches on `device`.
    pub const fn learn_target(self, device: DeviceScope) -> PerformanceTarget {
        PerformanceTarget::JuniorKnob { device, knob: self }
    }

    /// The current value as a control position: the patch field's `0..=127` over 127.
    pub fn read(self, shared: &SharedState) -> f32 {
        let field = self.field();
        let value = match shared.junior_patch() {
            Some(patch) => (field.get)(&patch),
            None => (field.get)(&acid_core::junior::default_patch()),
        };
        f32::from(value) / 127.0
    }

    /// The current value as the dial's tooltip shows it.
    pub fn value_text(self, position: f32) -> String {
        format!("{:.0}%", position.clamp(0.0, 1.0) * 100.0)
    }

    /// Publish a position to this dial's patch field. A position that quantises to the value already there does nothing,
    /// so a face republishing every frame never re-seeds the engine.
    pub fn publish(self, shared: &SharedState, position: f32) {
        let field = self.field();
        let target = (position.clamp(0.0, 1.0) * 127.0).round() as u8;
        let current = match shared.junior_patch() {
            Some(patch) => (field.get)(&patch),
            None => (field.get)(&acid_core::junior::default_patch()),
        };
        if current == target {
            return;
        }
        shared.edit_junior(|patch| *(field.set)(patch) = target);
    }
}

/// One `JuniorPatch` field's getter and setter pair, returned by [`JuniorKnob::field`].
struct Field {
    get: fn(&JuniorPatch) -> u8,
    set: fn(&mut JuniorPatch) -> &mut u8,
}

/// The Junior patch's current waveform, or the init voice's while none is resolved.
pub fn wave(shared: &SharedState) -> Wave {
    shared
        .junior_patch()
        .map(|patch| patch.wave)
        .unwrap_or_else(|| acid_core::junior::default_patch().wave)
}

/// Publish a waveform to the live Junior patch, doing nothing when it is already there.
pub fn set_wave(shared: &SharedState, next: Wave) {
    if wave(shared).index() == next.index() {
        return;
    }
    shared.edit_junior(|patch| patch.wave = next);
}

/// The Junior patch's current chorus setting, or the init voice's while none is resolved.
pub fn chorus(shared: &SharedState) -> Chorus {
    shared
        .junior_patch()
        .map(|patch| patch.chorus)
        .unwrap_or_else(|| acid_core::junior::default_patch().chorus)
}

/// Publish a chorus setting to the live Junior patch, doing nothing when it is already there.
pub fn set_chorus(shared: &SharedState, next: Chorus) {
    if chorus(shared).index() == next.index() {
        return;
    }
    shared.edit_junior(|patch| patch.chorus = next);
}

/// The caption of a chorus key, or `None` for `OFF`, which has no key of its own: both keys unlit mean `OFF`.
///
/// Full `match`, so a fourth chorus state must choose whether it has a key.
pub fn chorus_key_caption(mode: Chorus) -> Option<&'static str> {
    match mode {
        Chorus::Off => None,
        Chorus::One => Some("CHORUS I"),
        Chorus::Two => Some("CHORUS II"),
    }
}

/// What clicking a chorus key sets: that mode, or `OFF` when the key was already lit.
pub fn chorus_after_click(current: Chorus, key: Chorus) -> Chorus {
    match (current, key) {
        (Chorus::Off, Chorus::Off) => Chorus::Off,
        (Chorus::Off, Chorus::One) | (Chorus::Two, Chorus::One) => Chorus::One,
        (Chorus::Off, Chorus::Two) | (Chorus::One, Chorus::Two) => Chorus::Two,
        (Chorus::One, Chorus::Off) => Chorus::One,
        (Chorus::Two, Chorus::Off) => Chorus::Two,
        (Chorus::One, Chorus::One) | (Chorus::Two, Chorus::Two) => Chorus::Off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
    use crate::ui::tips;
    use acid_core::junior::{Chorus, Wave};
    use std::sync::Arc;

    fn a_junior() -> Arc<SharedState> {
        SharedState::for_kind(DeviceKind::Junior)
    }

    #[test]
    fn every_junior_knob_is_in_all_once() {
        assert_eq!(JuniorKnob::ALL.len(), 12);
        for knob in JuniorKnob::ALL.iter() {
            assert_eq!(
                JuniorKnob::ALL
                    .iter()
                    .filter(|other| *other == knob)
                    .count(),
                1,
                "{knob:?} is listed twice"
            );
        }
        let tone = JuniorKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Tone))
            .count();
        let lfo = JuniorKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Lfo))
            .count();
        let vcf = JuniorKnob::ALL
            .iter()
            .filter(|knob| matches!(knob.group(), Group::Vcf))
            .count();
        assert_eq!((tone, lfo, vcf), (6, 3, 3));
    }

    #[test]
    fn each_junior_knob_is_named_by_its_own_caption_tip_and_learn_target() {
        assert_eq!(
            JuniorKnob::ALL.map(JuniorKnob::caption),
            [
                "PWM",
                "SUB",
                "NOISE",
                "CUT OFF",
                "RES",
                "ENV",
                "RATE",
                "DELAY",
                "TO DCO",
                "TO VCF",
                "KEY TRACK",
                "LEVEL",
            ]
        );
        for knob in JuniorKnob::ALL {
            assert!(knob.caption().is_ascii(), "{knob:?} is not ASCII");
            assert_eq!(
                format!("{:?}", tips::Control::for_junior_knob(knob)),
                format!("Junior{knob:?}"),
                "{knob:?} wears another control's tip"
            );
            assert_eq!(
                knob.learn_target(DeviceScope::Focused),
                PerformanceTarget::JuniorKnob {
                    device: DeviceScope::Focused,
                    knob
                },
                "{knob:?} teaches another control's slot"
            );
        }
    }

    #[test]
    fn publishing_a_junior_knob_moves_exactly_that_field_and_reading_it_returns_it() {
        for knob in JuniorKnob::ALL {
            let shared = a_junior();
            let before: Vec<f32> = JuniorKnob::ALL
                .iter()
                .map(|other| other.read(&shared))
                .collect();
            knob.publish(&shared, 0.75);
            assert!(
                (knob.read(&shared) - 0.75).abs() <= 1.0 / 127.0 + 1e-6,
                "{knob:?} does not read back what it published: {}",
                knob.read(&shared)
            );
            for (index, other) in JuniorKnob::ALL.iter().enumerate() {
                if *other != knob {
                    assert!(
                        (other.read(&shared) - before[index]).abs() < 1e-6,
                        "{knob:?} moved {other:?} as well"
                    );
                }
            }
        }
    }

    #[test]
    fn every_junior_knob_teaches_a_different_controller_slot() {
        let mut targets: Vec<PerformanceTarget> = JuniorKnob::ALL
            .iter()
            .map(|knob| knob.learn_target(DeviceScope::Focused))
            .collect();
        targets.push(PerformanceTarget::JuniorWave {
            device: DeviceScope::Focused,
        });
        targets.push(PerformanceTarget::JuniorChorus {
            device: DeviceScope::Focused,
        });
        let count = targets.len();
        targets.sort_by_key(|target| format!("{target:?}"));
        targets.dedup();
        assert_eq!(
            targets.len(),
            count,
            "two Junior controls teach the same target"
        );
    }

    #[test]
    fn the_wave_and_chorus_catalogues_round_trip_and_step() {
        assert_eq!(Wave::ALL.map(Wave::name), ["SAW", "PULSE"]);
        for wave in Wave::ALL {
            assert_eq!(Wave::from_index(wave.index()), wave);
            assert!(wave.name().is_ascii());
        }
        assert_eq!(Chorus::ALL.map(Chorus::name), ["OFF", "I", "II"]);
        for chorus in Chorus::ALL {
            assert_eq!(Chorus::ALL[chorus.index()], chorus);
            assert!(chorus.name().is_ascii());
            let next = (chorus.index() + 1) % Chorus::ALL.len();
            assert_eq!(chorus.next(), Chorus::ALL[next]);
        }
        assert_eq!(Chorus::Off.next(), Chorus::One);
        assert_eq!(Chorus::One.next(), Chorus::Two);
        assert_eq!(Chorus::Two.next(), Chorus::Off);
    }

    #[test]
    fn the_chorus_keys_set_their_mode_and_unlight_it_again() {
        assert_eq!(chorus_key_caption(Chorus::Off), None);
        assert_eq!(chorus_key_caption(Chorus::One), Some("CHORUS I"));
        assert_eq!(chorus_key_caption(Chorus::Two), Some("CHORUS II"));
        let mut state = Chorus::Off;
        for _ in 0..2 {
            state = chorus_after_click(state, Chorus::One);
            assert_eq!(state, Chorus::One);
            state = chorus_after_click(state, Chorus::One);
            assert_eq!(state, Chorus::Off);
            state = chorus_after_click(state, Chorus::Two);
            assert_eq!(state, Chorus::Two);
            state = chorus_after_click(state, Chorus::One);
            assert_eq!(state, Chorus::One);
            state = chorus_after_click(state, Chorus::Two);
            assert_eq!(state, Chorus::Two);
            state = chorus_after_click(state, Chorus::Two);
            assert_eq!(state, Chorus::Off);
        }
    }

    #[test]
    fn publishing_wave_and_chorus_moves_only_their_own_field() {
        let shared = a_junior();
        assert_eq!(wave(&shared), Wave::Saw);
        set_wave(&shared, Wave::Pulse);
        assert_eq!(wave(&shared), Wave::Pulse);
        assert_eq!(chorus(&shared), Chorus::Off);
        set_chorus(&shared, Chorus::Two);
        assert_eq!(chorus(&shared), Chorus::Two);
        assert_eq!(wave(&shared), Wave::Pulse, "chorus left wave alone");
        assert_eq!(shared.junior_patch().expect("patch").level, 100);
    }
}
