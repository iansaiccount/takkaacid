//! MIDI effects: note-event catalogues and processors.

use crate::delay::Division;

/// Most held notes the MIDI arpeggiator tracks at once.
pub const MAX_HELD_NOTES: usize = 32;
/// Most future events (echoes, chord children, arp ticks) pending at once.
pub const MAX_PENDING_EVENTS: usize = 64;
/// Most output events a single `TrackFx::process` call can carry.
pub const MAX_EVENT_BUFFER: usize = 64;

/// The chord shapes the CHORD effect offers, in picker order.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChordType {
    Fifth,
    Major,
    Minor,
    Suspended,
    Seventh,
    MinorSeventh,
}

impl ChordType {
    /// Every chord shape, in the order the picker passes them.
    pub const ALL: [ChordType; 6] = [
        ChordType::Fifth,
        ChordType::Major,
        ChordType::Minor,
        ChordType::Suspended,
        ChordType::Seventh,
        ChordType::MinorSeventh,
    ];

    /// Where this chord shape sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|chord| *chord == self)
            .expect("every chord type is in ALL")
    }

    /// The chord at `index` in [`Self::ALL`]; an out-of-range index clamps to the last one.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption.
    pub fn label(self) -> &'static str {
        match self {
            ChordType::Fifth => "5TH",
            ChordType::Major => "MAJ",
            ChordType::Minor => "MIN",
            ChordType::Suspended => "SUS",
            ChordType::Seventh => "7TH",
            ChordType::MinorSeventh => "MIN7",
        }
    }

    /// The intervals above the root, in semitones.
    pub fn intervals(self) -> &'static [i8] {
        match self {
            ChordType::Fifth => &[0, 7],
            ChordType::Major => &[0, 4, 7],
            ChordType::Minor => &[0, 3, 7],
            ChordType::Suspended => &[0, 5, 7],
            ChordType::Seventh => &[0, 4, 7, 10],
            ChordType::MinorSeventh => &[0, 3, 7, 10],
        }
    }
}

/// How the CHORD effect spreads a chord's tones.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChordSpread {
    Close,
    Open,
    Wide,
}

impl ChordSpread {
    /// Every spread, in the order the picker passes them.
    pub const ALL: [ChordSpread; 3] = [ChordSpread::Close, ChordSpread::Open, ChordSpread::Wide];

    /// Where this spread sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|spread| *spread == self)
            .expect("every chord spread is in ALL")
    }

    /// The spread at `index` in [`Self::ALL`]; an out-of-range index clamps to the last one.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption.
    pub fn label(self) -> &'static str {
        match self {
            ChordSpread::Close => "CLOSE",
            ChordSpread::Open => "OPEN",
            ChordSpread::Wide => "WIDE",
        }
    }

    /// `chord`'s intervals after this spread is applied.
    pub fn voicing(self, chord: ChordType) -> Voicing {
        let base = chord.intervals();
        let len = base.len().min(4);
        let mut intervals = [0i8; 4];
        for (i, &interval) in base.iter().take(len).enumerate() {
            intervals[i] = match self {
                ChordSpread::Close => interval,
                ChordSpread::Open => {
                    if i + 1 == len {
                        interval + 12
                    } else {
                        interval
                    }
                }
                ChordSpread::Wide => {
                    if i == 0 {
                        interval
                    } else {
                        interval + 12
                    }
                }
            };
        }
        Voicing { intervals, len }
    }
}

/// A chord's tones in semitones above the root, at most four.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Voicing {
    intervals: [i8; 4],
    len: usize,
}

impl Voicing {
    /// The tones as a slice, root first.
    pub fn as_slice(&self) -> &[i8] {
        &self.intervals[..self.len]
    }
}

/// One MIDI effect slot's settings, already clamped.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Setting {
    MidiDelay {
        time: Division,
        feedback: f32,
        gate: f32,
    },
    Chord {
        chord: ChordType,
        spread: ChordSpread,
        strum_ms: f32,
        down: bool,
    },
    Arpeggiator {
        rate: Division,
        gate: f32,
        octaves: u8,
        down: bool,
        hold: bool,
    },
}

impl Setting {
    /// The MIDI delay with `feedback` and `gate` clamped to `0..=1`.
    pub fn midi_delay(time: Division, feedback: f32, gate: f32) -> Self {
        Setting::MidiDelay {
            time,
            feedback: feedback.clamp(0.0, 1.0),
            gate: gate.clamp(0.0, 1.0),
        }
    }

    /// The chord generator with `strum_ms` clamped to `0..=100`.
    pub fn chord(chord: ChordType, spread: ChordSpread, strum_ms: f32, down: bool) -> Self {
        Setting::Chord {
            chord,
            spread,
            strum_ms: strum_ms.clamp(0.0, 100.0),
            down,
        }
    }

    /// The arpeggiator with `gate` clamped to `0..=1` and `octaves` clamped to `1..=4`.
    pub fn arpeggiator(rate: Division, gate: f32, octaves: u8, down: bool, hold: bool) -> Self {
        Setting::Arpeggiator {
            rate,
            gate: gate.clamp(0.0, 1.0),
            octaves: octaves.clamp(1, 4),
            down,
            hold,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delay::Division;

    #[test]
    fn chord_types_pin_their_intervals() {
        assert_eq!(ChordType::Fifth.intervals(), &[0, 7][..]);
        assert_eq!(ChordType::Major.intervals(), &[0, 4, 7][..]);
        assert_eq!(ChordType::Minor.intervals(), &[0, 3, 7][..]);
        assert_eq!(ChordType::Suspended.intervals(), &[0, 5, 7][..]);
        assert_eq!(ChordType::Seventh.intervals(), &[0, 4, 7, 10][..]);
        assert_eq!(ChordType::MinorSeventh.intervals(), &[0, 3, 7, 10][..]);
    }

    #[test]
    fn chord_spread_lifts_the_expected_tones() {
        assert_eq!(
            ChordSpread::Close.voicing(ChordType::Major).as_slice(),
            &[0, 4, 7][..]
        );
        assert_eq!(
            ChordSpread::Open.voicing(ChordType::Major).as_slice(),
            &[0, 4, 19][..]
        );
        assert_eq!(
            ChordSpread::Wide.voicing(ChordType::Major).as_slice(),
            &[0, 16, 19][..]
        );
        assert_eq!(
            ChordSpread::Open.voicing(ChordType::Fifth).as_slice(),
            &[0, 19][..]
        );
        assert_eq!(
            ChordSpread::Wide.voicing(ChordType::Fifth).as_slice(),
            &[0, 19][..]
        );
    }

    #[test]
    fn settings_clamp_continuous_fields() {
        assert_eq!(
            Setting::midi_delay(Division::Eighth, 2.0, -0.5),
            Setting::MidiDelay {
                time: Division::Eighth,
                feedback: 1.0,
                gate: 0.0,
            }
        );
        assert_eq!(
            Setting::midi_delay(Division::Quarter, -1.0, 2.0),
            Setting::MidiDelay {
                time: Division::Quarter,
                feedback: 0.0,
                gate: 1.0,
            }
        );
        assert_eq!(
            Setting::chord(ChordType::Major, ChordSpread::Open, 150.0, true),
            Setting::Chord {
                chord: ChordType::Major,
                spread: ChordSpread::Open,
                strum_ms: 100.0,
                down: true,
            }
        );
        assert_eq!(
            Setting::chord(ChordType::Minor, ChordSpread::Wide, -5.0, false),
            Setting::Chord {
                chord: ChordType::Minor,
                spread: ChordSpread::Wide,
                strum_ms: 0.0,
                down: false,
            }
        );
        assert_eq!(
            Setting::arpeggiator(Division::Sixteenth, 1.5, 0, false, true),
            Setting::Arpeggiator {
                rate: Division::Sixteenth,
                gate: 1.0,
                octaves: 1,
                down: false,
                hold: true,
            }
        );
        assert_eq!(
            Setting::arpeggiator(Division::Eighth, -1.0, 9, true, false),
            Setting::Arpeggiator {
                rate: Division::Eighth,
                gate: 0.0,
                octaves: 4,
                down: true,
                hold: false,
            }
        );
    }

    #[test]
    fn catalogues_round_trip_and_are_named() {
        let mut labels: Vec<&str> = Vec::new();
        for (i, chord) in ChordType::ALL.into_iter().enumerate() {
            assert_eq!(chord.index(), i);
            assert_eq!(ChordType::from_index(i), chord);
            assert!(!chord.label().is_empty());
            assert!(chord.label().is_ascii());
            assert!(!labels.contains(&chord.label()));
            labels.push(chord.label());
        }
        assert_eq!(labels.len(), ChordType::ALL.len());

        let mut labels: Vec<&str> = Vec::new();
        for (i, spread) in ChordSpread::ALL.into_iter().enumerate() {
            assert_eq!(spread.index(), i);
            assert_eq!(ChordSpread::from_index(i), spread);
            assert!(!spread.label().is_empty());
            assert!(spread.label().is_ascii());
            assert!(!labels.contains(&spread.label()));
            labels.push(spread.label());
        }
        assert_eq!(labels.len(), ChordSpread::ALL.len());
    }
}
