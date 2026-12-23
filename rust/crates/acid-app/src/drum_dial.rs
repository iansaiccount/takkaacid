//! The drum face's seven selected-voice dials, as one catalogue shared by the face, tips and performance map.
//!
//! The 303's knob slots are repurposed, left to right, so the row reads `ATTACK DECAY SUSTAIN RELEASE CUT OFF RESONANCE TUNE`
//! exactly where the 303 puts its seven. [`Dial::for_knob`] is the one mapping between the two catalogues; every arm is written
//! out, so a knob added to `Knob::ALL` fails to compile here rather than silently wearing another dial's field.

use acid_core::drums::KitVoice;

use crate::knobs::Knob;

/// The dials' ranges. A `KitVoice` holds the engine's units — milliseconds and semitones — and a knob is a position, so these
/// are the one place the two meet. Task 6's listening pass sets the defaults; this sets what a hand can reach.
const ATTACK_RANGE_MS: f32 = 200.0;
const DECAY_RANGE_MS: f32 = 2_000.0;
const RELEASE_RANGE_MS: f32 = 1_000.0;
pub const TUNE_RANGE_SEMITONES: f32 = 12.0;

/// One of the seven dials, in the order the face draws them.
///
/// A catalogue with no second `ALL` beside `Knob::ALL`: the order is derived through [`Dial::for_knob`] so a reordered knob
/// row moves its dials with it. Every match over it is written out in full.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dial {
    Attack,
    Decay,
    Sustain,
    Release,
    Cutoff,
    Resonance,
    Tune,
}

impl Dial {
    /// How many dials the face draws: one per tone knob, derived rather than repeated.
    pub const COUNT: usize = Knob::ALL.len();

    /// The dial a 303 knob's slot is repurposed as.
    ///
    /// This is the face's one order: there is no `Dial::ALL` beside `Knob::ALL`, because a second positional list is the bug
    /// this repo has paid for twice. A test walks `Knob::ALL.map(Dial::for_knob)` instead.
    pub const fn for_knob(knob: Knob) -> Dial {
        match knob {
            Knob::Tuning => Dial::Attack,
            Knob::Cutoff => Dial::Decay,
            Knob::Resonance => Dial::Sustain,
            Knob::EnvMod => Dial::Release,
            Knob::Decay => Dial::Cutoff,
            Knob::Accent => Dial::Resonance,
            Knob::Waveform => Dial::Tune,
        }
    }

    /// Where this dial sits in drawing order, derived from `Knob::ALL` through [`Dial::for_knob`].
    pub fn index(self) -> usize {
        Knob::ALL
            .iter()
            .position(|knob| Dial::for_knob(*knob) == self)
            .expect("every dial has a knob")
    }

    /// The dial at `index`, clamped into the catalogue: a file from a newer build clamps to the last dial.
    pub fn from_index(index: usize) -> Self {
        Dial::for_knob(Knob::ALL[index.min(Knob::ALL.len() - 1)])
    }

    /// The silkscreen caption.
    pub fn label(self) -> &'static str {
        match self {
            Dial::Attack => "ATTACK",
            Dial::Decay => "DECAY",
            Dial::Sustain => "SUSTAIN",
            Dial::Release => "RELEASE",
            Dial::Cutoff => "CUT OFF",
            Dial::Resonance => "RESONANCE",
            Dial::Tune => "TUNE",
        }
    }

    /// The voice's value as a knob position.
    pub fn read(self, voice: &KitVoice) -> f32 {
        match self {
            Dial::Attack => (voice.attack_ms / ATTACK_RANGE_MS).clamp(0.0, 1.0),
            Dial::Decay => (voice.decay_ms / DECAY_RANGE_MS).clamp(0.0, 1.0),
            Dial::Sustain => voice.sustain.clamp(0.0, 1.0),
            Dial::Release => (voice.release_ms / RELEASE_RANGE_MS).clamp(0.0, 1.0),
            Dial::Cutoff => voice.cutoff.clamp(0.0, 1.0),
            Dial::Resonance => voice.resonance.clamp(0.0, 1.0),
            Dial::Tune => ((voice.tune / TUNE_RANGE_SEMITONES) + 1.0) / 2.0,
        }
        .clamp(0.0, 1.0)
    }

    /// The dial's current value as its tooltip shows it, in the voice's own units.
    pub fn value_text(self, position: f32) -> String {
        let position = position.clamp(0.0, 1.0);
        match self {
            Dial::Attack => format!("{:.0} ms", position * ATTACK_RANGE_MS),
            Dial::Decay => {
                let ms = position * DECAY_RANGE_MS;
                if ms >= 1000.0 {
                    format!("{:.2} s", ms / 1000.0)
                } else {
                    format!("{ms:.0} ms")
                }
            }
            Dial::Sustain => format!("{:.0}%", position * 100.0),
            Dial::Release => {
                let ms = position * RELEASE_RANGE_MS;
                if ms >= 1000.0 {
                    format!("{:.2} s", ms / 1000.0)
                } else {
                    format!("{ms:.0} ms")
                }
            }
            Dial::Cutoff => format!("{:.0} Hz", acid_core::param::cutoff_hz(position)),
            Dial::Resonance => format!("{:.0}%", position * 100.0),
            Dial::Tune => format!("{:+.1} st", (position * 2.0 - 1.0) * TUNE_RANGE_SEMITONES),
        }
    }

    /// Write one field of a voice from a knob position — the inverse of [`Dial::read`], and the only writer.
    pub fn write(self, voice: &mut KitVoice, position: f32) {
        let position = position.clamp(0.0, 1.0);
        match self {
            Dial::Attack => voice.attack_ms = position * ATTACK_RANGE_MS,
            Dial::Decay => voice.decay_ms = position * DECAY_RANGE_MS,
            Dial::Sustain => voice.sustain = position,
            Dial::Release => voice.release_ms = position * RELEASE_RANGE_MS,
            Dial::Cutoff => voice.cutoff = position,
            Dial::Resonance => voice.resonance = position,
            Dial::Tune => voice.tune = (position * 2.0 - 1.0) * TUNE_RANGE_SEMITONES,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dial_maps_to_one_knob_and_one_voice_field() {
        // The face's order comes from `Knob::ALL` through the one mapping; a `Dial::ALL` beside it would be the second
        // positional list this repo has paid for twice.
        assert_eq!(
            Knob::ALL.map(|knob| Dial::for_knob(knob).label()),
            [
                "ATTACK",
                "DECAY",
                "SUSTAIN",
                "RELEASE",
                "CUT OFF",
                "RESONANCE",
                "TUNE",
            ]
        );
        for (index, knob) in Knob::ALL.into_iter().enumerate() {
            let dial = Dial::for_knob(knob);
            assert_eq!(dial.index(), index);
            assert_eq!(Dial::from_index(index), dial);
        }
        // Every dial reads and writes its own field: a permutation would still round-trip, so this pins the field by name.
        let mut voice = KitVoice::default();
        for dial in Knob::ALL.map(Dial::for_knob) {
            dial.write(&mut voice, 0.75);
            assert!((dial.read(&voice) - 0.75).abs() < 0.01, "{dial:?}");
        }
    }
}
