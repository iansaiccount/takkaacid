use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Note, Pattern};
use acid_core::pitch::Pitch;

/// Italo Rave: a full-rack, 128-bar original early-90s Italo piano house piece in the spirit of ASHA's "JJ Tribute"
/// and Jinny's "Keep Warm".
///
/// Six machines: a 909 drum kit, the self-authored CORGY `RAVE PIANO` voice, a TEXZY pick bass, a JUNIOR string pad,
/// a CEAZY rave organ and a CEAZY saw lead, all over an A-minor Am | F | C | G progression. Every pattern is written
/// here; no external audio, lyrics or MIDI was used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 130.0;

    // DRUMS — RAVE DRUMS: the factory 909 kit on a four-on-the-floor kick, clap/snare on two and four, closed and open
    // hats, ride and toms for the lifts and turnarounds. The first eight bars are the demo's drum machine side.
    let rave_four = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_snare = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_clap_snare = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
        ],
    );
    let rave_hat_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[3, 7, 11, 15],
            ),
            (Drum::OpenHat, &[2, 6, 10, 14], &[14]),
        ],
    );
    let rave_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 4, 8, 12, 14], &[0, 8, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let rave_half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Clap, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Ride, &[4], &[]),
        ],
    );
    let rave_build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6, 10]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[15], &[15]),
        ],
    );
    let rave_turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let rave_hats_only = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let rave_tom_push = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[4]),
            (Drum::Snare, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::LowTom, &[10], &[10]),
            (Drum::MidTom, &[11], &[11]),
            (Drum::HighTom, &[14], &[14]),
        ],
    );
    let rave_snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 5, 12, 13, 14, 15], &[4, 12, 14]),
            (Drum::ClosedHat, &[2, 6, 10, 11], &[2, 6, 10]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let rave_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Cowbell, &[6, 14], &[14]),
        ],
    );
    let rave_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::OpenHat, &[7, 15], &[15]),
            (Drum::Ride, &[12], &[12]),
        ],
    );
    let rave_bridge = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Snare, &[12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 6, 10, 14]),
            (
                Drum::ClosedHat,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[3, 7, 11, 15],
            ),
            (Drum::LowTom, &[14], &[14]),
        ],
    );
    let rave_ending = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::LowTom, &[13], &[13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let mut drums = vec![
        rave_four,
        rave_snare,
        rave_clap_snare,
        rave_hat_lift,
        rave_ride,
        rave_half_time,
        rave_build_roll,
        rave_turnaround,
    ];
    drums.extend([
        rave_hats_only,
        rave_crash,
        rave_tom_push,
        rave_snare_roll,
        rave_peak,
        rave_break,
        rave_bridge,
        rave_ending,
    ]);

    // The four-bar A-minor piano-house progression: Am | F | C | G.
    let chords: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
    ];
    let piano_high: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::E, 5), (Pitch::A, 5)],
        &[(Pitch::F, 4), (Pitch::C, 5), (Pitch::F, 5)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5)],
        &[(Pitch::G, 4), (Pitch::D, 5), (Pitch::G, 5)],
    ];

    // CORGY — RAVE PIANO: offbeat stabs (slots 0-3), syncopated stabs (4-7), high offbeat stabs (8-11) and the piano
    // hook (12-15), each four-bar cycle following Am | F | C | G.
    let mut piano_patterns: Vec<Pattern> = Vec::new();
    for chord in chords {
        piano_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 108));
    }
    for chord in chords {
        piano_patterns.push(stab_chords(chord, &[0, 3, 6, 8, 11, 14], 2, 104));
    }
    for chord in piano_high {
        piano_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 104));
    }
    let hook_bar = |chord: &[(Pitch, i8)], melody: &[PlayedNote]| -> Pattern {
        let mut pattern = Pattern::empty_in(Grid::Sixteenth);
        add_chord(&mut pattern, 0, 16, 84, false, chord);
        for &(start, pitch, octave, length, velocity, accent) in melody {
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    accent,
                    start as u8,
                    length,
                ))
                .expect("an Italo piano hook fits its bar");
        }
        pattern
    };
    piano_patterns.push(hook_bar(
        chords[0],
        &[
            (0, Pitch::E, 5, 2, 112, true),
            (2, Pitch::D, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::A, 4, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[1],
        &[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[2],
        &[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 2, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::E, 5, 2, 100, false),
            (8, Pitch::G, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::C, 5, 4, 104, false),
        ],
    ));
    piano_patterns.push(hook_bar(
        chords[3],
        &[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 2, 100, false),
            (4, Pitch::G, 4, 2, 106, false),
            (6, Pitch::B, 4, 2, 100, false),
            (8, Pitch::D, 5, 2, 104, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::B, 4, 4, 104, false),
        ],
    ));

    // TEXZY — ITALO BASS: offbeat roots (slots 0-3), syncopated running figures (4-7), driving eighth-note octaves
    // (8-11) and held root resolves (12-15), one shape per chord root over Am | F | C | G.
    let bass_tones: [&[(Pitch, i8); 3]; 4] = [
        &[(Pitch::A, 2), (Pitch::E, 3), (Pitch::A, 3)],
        &[(Pitch::F, 2), (Pitch::C, 3), (Pitch::F, 3)],
        &[(Pitch::C, 2), (Pitch::G, 2), (Pitch::C, 3)],
        &[(Pitch::G, 2), (Pitch::D, 3), (Pitch::G, 3)],
    ];
    let bass_bar = |tones: &[(Pitch, i8); 3], shape: &[(usize, usize, u16, u8, bool)]| -> Pattern {
        let table: Vec<PlayedNote> = shape
            .iter()
            .map(|&(start, tone, length, velocity, accent)| {
                let (pitch, octave) = tones[tone];
                (start, pitch, octave, length, velocity, accent)
            })
            .collect();
        note_bar(&table)
    };
    let bass_offbeat: &[(usize, usize, u16, u8, bool)] = &[
        (2, 0, 2, 112, true),
        (6, 0, 2, 104, false),
        (10, 0, 2, 110, true),
        (14, 1, 2, 100, false),
    ];
    let bass_syncopated: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 2, 116, true),
        (3, 0, 1, 96, false),
        (4, 2, 1, 104, false),
        (6, 0, 2, 106, false),
        (8, 0, 2, 114, true),
        (11, 0, 1, 96, false),
        (12, 1, 2, 102, false),
        (14, 0, 2, 106, false),
        (15, 2, 1, 96, false),
    ];
    let bass_driving: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 2, 116, true),
        (2, 0, 1, 100, false),
        (4, 2, 1, 104, false),
        (6, 0, 2, 104, false),
        (8, 0, 2, 114, true),
        (10, 0, 1, 100, false),
        (12, 2, 1, 106, false),
        (14, 1, 2, 102, false),
    ];
    let bass_held: &[(usize, usize, u16, u8, bool)] = &[
        (0, 0, 12, 108, true),
        (12, 0, 2, 100, false),
        (14, 0, 2, 104, false),
    ];
    let bass_shapes = [bass_offbeat, bass_syncopated, bass_driving, bass_held];
    let mut bass_patterns: Vec<Pattern> = Vec::new();
    for shape in bass_shapes {
        for tones in bass_tones {
            bass_patterns.push(bass_bar(tones, shape));
        }
    }

    // JUNIOR — ITALO STRINGS: low held triads (slots 0-3), open held voicings (4-7), two-entry swells (8-11) and
    // offbeat high string stabs (12-15) over the same progression.
    let string_low: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)],
        &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
    ];
    let string_open: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::F, 4), (Pitch::A, 4)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4), (Pitch::B, 4)],
    ];
    let string_high: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)],
        &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5)],
        &[(Pitch::C, 5), (Pitch::E, 5), (Pitch::G, 5)],
        &[(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for chord in string_low {
        string_patterns.push(held_chord(chord, 94));
    }
    for chord in string_open {
        string_patterns.push(held_chord(chord, 100));
    }
    for chord in string_low {
        string_patterns.push(stab_chords(chord, &[0, 8], 6, 98));
    }
    for chord in string_high {
        string_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 104));
    }

    // CEAZY — RAVE ORGAN: held triads (slots 0-3), syncopated stabs (4-7), bouncing one-cell stabs (8-11) and open
    // two-entry swells (12-15) over the same progression.
    let organ_low: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)],
        &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
    ];
    let organ_open: [&[(Pitch, i8)]; 4] = [
        &[(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4)],
        &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::F, 4)],
        &[(Pitch::C, 4), (Pitch::G, 4), (Pitch::C, 5)],
        &[(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
    ];
    let mut organ_patterns: Vec<Pattern> = Vec::new();
    for chord in organ_low {
        organ_patterns.push(held_chord(chord, 100));
    }
    for chord in organ_low {
        organ_patterns.push(stab_chords(chord, &[0, 6, 8, 14], 2, 104));
    }
    for chord in organ_low {
        organ_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 1, 100));
    }
    for chord in organ_open {
        organ_patterns.push(stab_chords(chord, &[0, 8], 6, 104));
    }

    // CEAZY — ITALO LEAD: the main hook (slots 0-3), syncopated answers (4-7), anthemic held notes (8-11) and the high
    // octave answer (12-15) over the same progression.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::E, 5, 2, 112, true),
            (2, Pitch::D, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::D, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::A, 4, 2, 100, false),
            (8, Pitch::C, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 100, false),
            (4, Pitch::C, 5, 2, 106, false),
            (6, Pitch::E, 5, 2, 100, false),
            (8, Pitch::G, 5, 2, 104, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::D, 5, 4, 102, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 1, 100, false),
            (4, Pitch::G, 4, 2, 106, false),
            (6, Pitch::B, 4, 2, 100, false),
            (8, Pitch::D, 5, 2, 104, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::B, 4, 4, 102, false),
        ]),
        note_bar(&[
            (2, Pitch::E, 5, 1, 108, false),
            (3, Pitch::D, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::A, 4, 1, 100, false),
            (11, Pitch::C, 5, 1, 98, false),
            (14, Pitch::E, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::F, 5, 1, 108, false),
            (3, Pitch::E, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::A, 4, 1, 100, false),
            (11, Pitch::C, 5, 1, 98, false),
            (14, Pitch::F, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::G, 5, 1, 108, false),
            (3, Pitch::E, 5, 1, 96, false),
            (6, Pitch::C, 5, 2, 106, false),
            (10, Pitch::G, 4, 1, 100, false),
            (11, Pitch::E, 5, 1, 98, false),
            (14, Pitch::G, 5, 2, 110, false),
        ]),
        note_bar(&[
            (2, Pitch::D, 5, 1, 108, false),
            (3, Pitch::B, 4, 1, 96, false),
            (6, Pitch::G, 4, 2, 106, false),
            (10, Pitch::D, 5, 1, 100, false),
            (11, Pitch::B, 4, 1, 98, false),
            (14, Pitch::D, 5, 2, 110, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 8, 110, true),
            (8, Pitch::C, 5, 4, 104, false),
            (12, Pitch::E, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 8, 110, true),
            (8, Pitch::A, 4, 4, 104, false),
            (12, Pitch::C, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 8, 110, true),
            (8, Pitch::C, 5, 4, 104, false),
            (12, Pitch::G, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 8, 110, true),
            (8, Pitch::B, 4, 4, 104, false),
            (12, Pitch::G, 5, 4, 112, true),
        ]),
        note_bar(&[
            (0, Pitch::A, 5, 2, 112, true),
            (2, Pitch::G, 5, 1, 102, false),
            (4, Pitch::E, 5, 2, 108, false),
            (8, Pitch::C, 5, 2, 106, false),
            (10, Pitch::E, 5, 2, 110, false),
            (12, Pitch::A, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 102, false),
            (4, Pitch::C, 5, 2, 108, false),
            (8, Pitch::A, 4, 2, 106, false),
            (10, Pitch::C, 5, 2, 110, false),
            (12, Pitch::F, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 112, true),
            (2, Pitch::E, 5, 1, 102, false),
            (4, Pitch::C, 5, 2, 108, false),
            (8, Pitch::E, 5, 2, 106, false),
            (10, Pitch::G, 5, 2, 110, false),
            (12, Pitch::C, 5, 4, 104, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 112, true),
            (2, Pitch::B, 4, 1, 102, false),
            (4, Pitch::G, 4, 2, 108, false),
            (8, Pitch::B, 4, 2, 106, false),
            (10, Pitch::D, 5, 2, 110, false),
            (12, Pitch::G, 5, 4, 104, false),
        ]),
    ];

    // The 128-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47, Breakdown / Piano
    // build 48-63, Build 2 64-71, Drop 2 72-87, Bridge 88-103, Final Drop 104-119 and Outro / Ending 120-127. Every lane
    // runs its full sixteen-pattern bank; the drums carry every bar and the finale resolves on A minor.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 128, "Italo Rave's form is 128 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend([(Some(8), 4), (Some(0), 4)]); // Intro
    drum_segments.extend(cycle(&[0, 1, 2, 4], 4)); // Groove 1
    drum_segments.extend([(Some(3), 2), (Some(10), 2), (Some(11), 2), (Some(6), 2)]); // Build 1
    drum_segments.extend(cycle(&[4, 3, 12, 2], 3)); // Drop 1
    drum_segments.extend([(Some(4), 1), (Some(3), 1), (Some(10), 1), (Some(11), 1)]); // Drop 1 fill ending
    drum_segments.extend([
        (Some(13), 4),
        (Some(5), 4),
        (Some(6), 2),
        (Some(11), 2),
        (Some(10), 2),
        (Some(7), 2),
    ]); // Breakdown / Piano build
    drum_segments.extend([(Some(6), 2), (Some(11), 2), (Some(10), 2), (Some(7), 2)]); // Build 2
    drum_segments.extend([
        (Some(12), 2),
        (Some(4), 2),
        (Some(9), 2),
        (Some(3), 2),
        (Some(12), 2),
        (Some(4), 2),
        (Some(2), 2),
        (Some(10), 1),
        (Some(7), 1),
    ]); // Drop 2 fill ending
    drum_segments.extend([(Some(14), 4), (Some(13), 4), (Some(5), 4), (Some(14), 4)]); // Bridge
    drum_segments.extend([
        (Some(12), 2),
        (Some(9), 2),
        (Some(4), 2),
        (Some(12), 2),
        (Some(3), 2),
        (Some(2), 2),
        (Some(4), 2),
        (Some(11), 1),
        (Some(7), 1),
    ]); // Final Drop fill ending
    drum_segments.extend([
        (Some(0), 2),
        (Some(3), 2),
        (Some(6), 2),
        (Some(7), 1),
        (Some(15), 1),
    ]); // Outro / Ending
    let drum_form = build_form(&drum_segments);

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    piano_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    piano_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    piano_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    piano_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 1
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Breakdown / Piano build
    piano_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 2
    piano_segments.extend(cycle(&[12, 13, 14, 15, 8, 9, 10, 11], 2)); // Drop 2
    piano_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Bridge
    piano_segments.extend(cycle(&[12, 13, 14, 15, 8, 9, 10, 11], 2)); // Final Drop
    piano_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(12), 1),
    ]); // Outro / Ending
    let piano_form = build_form(&piano_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro: the bass enters under the second half
    bass_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bass_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Drop 1
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Breakdown / Piano build
    bass_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 2
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Drop 2
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Bridge
    bass_segments.extend(cycle(&[8, 9, 10, 11, 4, 5, 6, 7], 2)); // Final Drop
    bass_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(12), 1),
    ]); // Outro / Ending: resolve on A
    let bass_form = build_form(&bass_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    string_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    string_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Drop 1
    string_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    string_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 2
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Drop 2
    string_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Bridge
    string_segments.extend(cycle(&[4, 5, 6, 7, 12, 13, 14, 15], 2)); // Final Drop
    string_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(0), 1),
    ]); // Outro / Ending: resolve on A minor
    let string_form = build_form(&string_segments);

    let mut organ_segments: Vec<(Option<usize>, usize)> = Vec::new();
    organ_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    organ_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    organ_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    organ_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Build 1
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 1
    organ_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    organ_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 2
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Drop 2
    organ_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Bridge
    organ_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 2)); // Final Drop
    organ_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(0), 1),
    ]); // Outro / Ending: resolve on A minor
    let organ_form = build_form(&organ_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([
        (None, 4),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Intro: the lead teases the held hook at bar 4
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
    ]); // Build 1
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Drop 1
    lead_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]); // Breakdown / Piano build
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Build 2
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Drop 2
    lead_segments.extend([
        (Some(12), 1),
        (Some(13), 1),
        (Some(14), 1),
        (Some(15), 1),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Bridge
    lead_segments.extend(cycle(&[0, 1, 2, 3, 12, 13, 14, 15], 2)); // Final Drop
    lead_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(8), 1),
    ]); // Outro / Ending: resolve on A minor
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &piano_form);
    place_form(&mut arrangement, 3, &bass_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &organ_form);
    place_form(&mut arrangement, 6, &lead_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a light room; the piano runs chorus and an
    // eighth delay into both rack sends; the bass is compressed, driven and dry in the centre; strings and organ are
    // chorused into the rack reverb; the lead runs an eighth delay with reverb and delay sends.
    let mut drum_device = saved_device(1, DeviceKind::Drums, "RAVE DRUMS", bank_of(&drums), 0.78);
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.06, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 1 },
            &[(0, 0.50), (32, 0.54), (64, 0.48), (95, 0.50)],
        )],
    }];

    let mut piano_device = saved_device(
        2,
        DeviceKind::Corgy,
        "RAVE PIANO",
        bank_of(&piano_patterns),
        0.62,
    );
    piano_device.corgy.patch = Some("RAVE PIANO".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.45, 0.68],
            [false, false],
        ),
        0.55,
        [0.42, 0.28],
    );
    piano_device.mix.slots[1] = effect_slot(
        EffectKind::Delay,
        Routing::Send,
        [eighth, 0.35, 0.52],
        [false, false],
    );
    piano_device.mix.sends[1] = 0.42;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.66), (48, 0.52), (72, 0.76), (90, 0.58)],
        )],
    }];

    let mut bass_device = saved_device(
        3,
        DeviceKind::Texzy,
        "ITALO BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("PICK BASS".to_string());
    // PICK BASS is ALGO 2 (stored index 1); keep the saved override in step with the patch.
    bass_device.texzy.algo = 1;
    bass_device.knobs.cutoff = 0.64;
    bass_device.knobs.resonance = 0.10;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.50, 0.45],
            [true, false],
        ),
        0.85,
        [0.0, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.28, 0.70, 0.12],
        [false, false],
    );
    bass_device.mix.sends[1] = 0.25;
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.50), (24, 0.52), (64, 0.48), (95, 0.50)],
        )],
    }];

    let mut string_device = saved_device(
        4,
        DeviceKind::Junior,
        "ITALO STRINGS",
        bank_of(&string_patterns),
        0.48,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.64],
            [false, false],
        ),
        0.62,
        [0.55, 0.0],
    );
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.66), (48, 0.52), (72, 0.74), (90, 0.56)],
        )],
    }];

    let mut organ_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "RAVE ORGAN",
        bank_of(&organ_patterns),
        0.50,
    );
    organ_device.ceazy.patch = Some("RAVE ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.26, 0.38, 0.68],
            [false, false],
        ),
        0.50,
        [0.38, 0.0],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (24, 0.64), (48, 0.52), (72, 0.74), (90, 0.56)],
        )],
    }];

    let mut lead_device = saved_device(
        6,
        DeviceKind::Ceazy,
        "ITALO LEAD",
        bank_of(&lead_patterns),
        0.48,
    );
    lead_device.ceazy.patch = Some("SAW LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.38, 0.56],
            [false, false],
        ),
        0.46,
        [0.36, 0.18],
    );
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 6 },
            &[(0, 0.50), (24, 0.54), (64, 0.46), (95, 0.50)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song. The
    // master stays a gentle trim inside 0.80..=0.95 while the builds still lift it and the bass cutoff; the drums
    // carry no Volume lane and instead breathe through compressor character and reverb/delay send washes, and the
    // racks, pianos, strings, organ and lead move through rack reverb/delay and their own effect knobs and sends.
    // CORGY, JUNIOR and CEAZY do not read the shared tone, so their lanes name Pan, Send, GlobalSend and EffectKnob.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(4), 0.86),
                (t(8), 0.88),
                (t(16), 0.90),
                (t(24), 0.80),
                (t(28), 0.86),
                (t(31), 0.91),
                (t(32), 0.94),
                (t(40), 0.95),
                (t(44), 0.94),
                (t(47), 0.92),
                (t(48), 0.84),
                (t(52), 0.82),
                (t(56), 0.86),
                (t(60), 0.90),
                (t(64), 0.82),
                (t(68), 0.88),
                (t(71), 0.92),
                (t(72), 0.95),
                (t(80), 0.95),
                (t(84), 0.94),
                (t(87), 0.92),
                (t(88), 0.88),
                (t(96), 0.86),
                (t(100), 0.88),
                (t(104), 0.94),
                (t(112), 0.95),
                (t(116), 0.94),
                (t(119), 0.92),
                (t(120), 0.88),
                (t(124), 0.84),
                (t(127), 0.82),
                (t(128), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.44),
                (t(4), 0.50),
                (t(8), 0.54),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(28), 0.62),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.68),
                (t(47), 0.76),
                (t(48), 0.58),
                (t(52), 0.56),
                (t(56), 0.62),
                (t(60), 0.68),
                (t(64), 0.64),
                (t(68), 0.70),
                (t(72), 0.74),
                (t(80), 0.74),
                (t(86), 0.72),
                (t(87), 0.78),
                (t(88), 0.62),
                (t(96), 0.58),
                (t(100), 0.64),
                (t(104), 0.72),
                (t(112), 0.76),
                (t(118), 0.72),
                (t(119), 0.80),
                (t(120), 0.64),
                (t(124), 0.54),
                (t(128), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.46),
                (t(32), 0.40),
                (t(47), 0.26),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.40),
                (t(72), 0.36),
                (t(87), 0.24),
                (t(88), 0.42),
                (t(96), 0.46),
                (t(104), 0.40),
                (t(119), 0.24),
                (t(120), 0.42),
                (t(124), 0.48),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.08),
                (t(16), 0.14),
                (t(32), 0.18),
                (t(48), 0.22),
                (t(64), 0.18),
                (t(72), 0.20),
                (t(88), 0.24),
                (t(104), 0.20),
                (t(119), 0.28),
                (t(120), 0.20),
                (t(128), 0.08),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.26),
                (t(8), 0.32),
                (t(16), 0.36),
                (t(24), 0.32),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.58),
                (t(48), 0.40),
                (t(56), 0.40),
                (t(60), 0.50),
                (t(64), 0.42),
                (t(68), 0.54),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.62),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.48),
                (t(104), 0.58),
                (t(112), 0.64),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(124), 0.34),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(32), 0.60),
                (t(48), 0.50),
                (t(64), 0.52),
                (t(72), 0.62),
                (t(88), 0.50),
                (t(96), 0.48),
                (t(104), 0.64),
                (t(120), 0.52),
                (t(128), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.54),
                (t(16), 0.56),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(32), 0.60),
                (t(40), 0.60),
                (t(48), 0.52),
                (t(56), 0.50),
                (t(60), 0.56),
                (t(64), 0.52),
                (t(68), 0.58),
                (t(72), 0.62),
                (t(80), 0.62),
                (t(88), 0.54),
                (t(96), 0.50),
                (t(100), 0.56),
                (t(104), 0.60),
                (t(112), 0.62),
                (t(120), 0.52),
                (t(124), 0.48),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.42),
                (t(28), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(47), 0.64),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.52),
                (t(64), 0.46),
                (t(68), 0.56),
                (t(72), 0.60),
                (t(80), 0.60),
                (t(87), 0.66),
                (t(88), 0.50),
                (t(96), 0.46),
                (t(100), 0.54),
                (t(104), 0.60),
                (t(112), 0.62),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(124), 0.44),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.46),
                (t(32), 0.50),
                (t(40), 0.52),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.40),
                (t(60), 0.46),
                (t(64), 0.40),
                (t(68), 0.50),
                (t(72), 0.54),
                (t(80), 0.54),
                (t(87), 0.60),
                (t(88), 0.44),
                (t(96), 0.40),
                (t(100), 0.48),
                (t(104), 0.54),
                (t(112), 0.56),
                (t(119), 0.62),
                (t(120), 0.44),
                (t(124), 0.38),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(4), 0.12),
                (t(8), 0.14),
                (t(16), 0.18),
                (t(24), 0.16),
                (t(28), 0.22),
                (t(31), 0.32),
                (t(32), 0.28),
                (t(40), 0.30),
                (t(44), 0.34),
                (t(46), 0.42),
                (t(47), 0.56),
                (t(48), 0.34),
                (t(52), 0.40),
                (t(56), 0.44),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.44),
                (t(68), 0.48),
                (t(71), 0.60),
                (t(72), 0.36),
                (t(80), 0.34),
                (t(84), 0.38),
                (t(86), 0.46),
                (t(87), 0.60),
                (t(88), 0.40),
                (t(96), 0.36),
                (t(100), 0.42),
                (t(104), 0.34),
                (t(112), 0.38),
                (t(116), 0.42),
                (t(118), 0.50),
                (t(119), 0.64),
                (t(120), 0.46),
                (t(124), 0.36),
                (t(126), 0.42),
                (t(127), 0.56),
                (t(128), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.08),
                (t(16), 0.12),
                (t(24), 0.10),
                (t(28), 0.18),
                (t(31), 0.26),
                (t(32), 0.20),
                (t(40), 0.22),
                (t(46), 0.34),
                (t(47), 0.46),
                (t(48), 0.22),
                (t(56), 0.28),
                (t(60), 0.34),
                (t(63), 0.40),
                (t(64), 0.28),
                (t(68), 0.34),
                (t(71), 0.42),
                (t(72), 0.26),
                (t(80), 0.24),
                (t(86), 0.36),
                (t(87), 0.48),
                (t(88), 0.26),
                (t(96), 0.22),
                (t(104), 0.26),
                (t(112), 0.30),
                (t(118), 0.40),
                (t(119), 0.50),
                (t(120), 0.30),
                (t(124), 0.22),
                (t(127), 0.42),
                (t(128), 0.16),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.26),
                (t(4), 0.36),
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.40),
                (t(28), 0.50),
                (t(32), 0.58),
                (t(40), 0.62),
                (t(47), 0.60),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(60), 0.54),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.64),
                (t(80), 0.66),
                (t(87), 0.62),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.62),
                (t(112), 0.68),
                (t(119), 0.64),
                (t(120), 0.50),
                (t(124), 0.44),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.18),
                (t(4), 0.28),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(60), 0.48),
                (t(64), 0.42),
                (t(68), 0.52),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.56),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.46),
                (t(104), 0.56),
                (t(112), 0.62),
                (t(119), 0.58),
                (t(120), 0.44),
                (t(124), 0.36),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.36),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.50),
                (t(32), 0.60),
                (t(40), 0.64),
                (t(46), 0.64),
                (t(47), 0.74),
                (t(48), 0.50),
                (t(56), 0.48),
                (t(60), 0.58),
                (t(64), 0.52),
                (t(68), 0.62),
                (t(72), 0.68),
                (t(80), 0.68),
                (t(86), 0.66),
                (t(87), 0.76),
                (t(88), 0.54),
                (t(96), 0.48),
                (t(100), 0.58),
                (t(104), 0.66),
                (t(112), 0.72),
                (t(118), 0.68),
                (t(119), 0.78),
                (t(120), 0.56),
                (t(124), 0.44),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.16),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.34),
                (t(32), 0.42),
                (t(40), 0.46),
                (t(47), 0.58),
                (t(48), 0.34),
                (t(56), 0.32),
                (t(60), 0.42),
                (t(64), 0.36),
                (t(68), 0.46),
                (t(72), 0.50),
                (t(80), 0.50),
                (t(87), 0.62),
                (t(88), 0.38),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.50),
                (t(112), 0.56),
                (t(119), 0.68),
                (t(120), 0.40),
                (t(124), 0.30),
                (t(128), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.28),
                (t(4), 0.44),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.50),
                (t(28), 0.68),
                (t(31), 0.78),
                (t(32), 0.84),
                (t(40), 0.86),
                (t(47), 0.84),
                (t(48), 0.46),
                (t(52), 0.42),
                (t(56), 0.48),
                (t(60), 0.62),
                (t(64), 0.54),
                (t(68), 0.70),
                (t(71), 0.80),
                (t(72), 0.86),
                (t(80), 0.88),
                (t(87), 0.86),
                (t(88), 0.64),
                (t(96), 0.50),
                (t(100), 0.64),
                (t(104), 0.84),
                (t(112), 0.90),
                (t(119), 0.86),
                (t(120), 0.66),
                (t(124), 0.52),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.16),
                (t(28), 0.28),
                (t(31), 0.34),
                (t(32), 0.38),
                (t(40), 0.42),
                (t(48), 0.18),
                (t(56), 0.20),
                (t(60), 0.30),
                (t(64), 0.20),
                (t(68), 0.32),
                (t(71), 0.38),
                (t(72), 0.42),
                (t(80), 0.46),
                (t(88), 0.26),
                (t(96), 0.20),
                (t(100), 0.30),
                (t(104), 0.42),
                (t(112), 0.48),
                (t(119), 0.44),
                (t(120), 0.28),
                (t(124), 0.20),
                (t(128), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.26),
                (t(16), 0.30),
                (t(24), 0.26),
                (t(28), 0.34),
                (t(32), 0.38),
                (t(40), 0.40),
                (t(47), 0.38),
                (t(48), 0.24),
                (t(56), 0.26),
                (t(60), 0.34),
                (t(64), 0.28),
                (t(68), 0.36),
                (t(72), 0.40),
                (t(80), 0.42),
                (t(87), 0.40),
                (t(88), 0.28),
                (t(96), 0.24),
                (t(100), 0.32),
                (t(104), 0.40),
                (t(112), 0.44),
                (t(119), 0.42),
                (t(120), 0.30),
                (t(124), 0.24),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.56),
                (t(28), 0.66),
                (t(32), 0.72),
                (t(40), 0.76),
                (t(47), 0.74),
                (t(48), 0.54),
                (t(56), 0.56),
                (t(60), 0.66),
                (t(64), 0.58),
                (t(68), 0.68),
                (t(72), 0.74),
                (t(80), 0.78),
                (t(87), 0.76),
                (t(88), 0.58),
                (t(96), 0.52),
                (t(100), 0.64),
                (t(104), 0.74),
                (t(112), 0.80),
                (t(119), 0.78),
                (t(120), 0.60),
                (t(124), 0.52),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(4), 0.32),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.36),
                (t(28), 0.46),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(47), 0.56),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(60), 0.54),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.62),
                (t(80), 0.64),
                (t(87), 0.60),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.62),
                (t(112), 0.66),
                (t(119), 0.62),
                (t(120), 0.50),
                (t(124), 0.42),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.26),
                (t(32), 0.34),
                (t(48), 0.28),
                (t(64), 0.30),
                (t(72), 0.38),
                (t(88), 0.30),
                (t(104), 0.40),
                (t(120), 0.32),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.26),
                (t(4), 0.32),
                (t(8), 0.40),
                (t(16), 0.44),
                (t(24), 0.38),
                (t(28), 0.52),
                (t(32), 0.60),
                (t(40), 0.64),
                (t(46), 0.64),
                (t(47), 0.74),
                (t(48), 0.50),
                (t(56), 0.50),
                (t(60), 0.58),
                (t(64), 0.54),
                (t(68), 0.62),
                (t(72), 0.68),
                (t(80), 0.68),
                (t(86), 0.66),
                (t(87), 0.76),
                (t(88), 0.56),
                (t(96), 0.50),
                (t(100), 0.58),
                (t(104), 0.66),
                (t(112), 0.72),
                (t(118), 0.68),
                (t(119), 0.78),
                (t(120), 0.58),
                (t(124), 0.46),
                (t(128), 0.28),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(4), 0.30),
                (t(8), 0.36),
                (t(16), 0.40),
                (t(24), 0.34),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.42),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.46),
                (t(68), 0.54),
                (t(72), 0.60),
                (t(80), 0.62),
                (t(87), 0.58),
                (t(88), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.60),
                (t(112), 0.64),
                (t(119), 0.60),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(8), 0.26),
                (t(24), 0.24),
                (t(32), 0.32),
                (t(48), 0.26),
                (t(64), 0.28),
                (t(72), 0.34),
                (t(88), 0.28),
                (t(104), 0.36),
                (t(120), 0.28),
                (t(128), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.22),
                (t(4), 0.28),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.32),
                (t(28), 0.46),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(46), 0.58),
                (t(47), 0.70),
                (t(48), 0.44),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.48),
                (t(68), 0.56),
                (t(72), 0.62),
                (t(80), 0.62),
                (t(86), 0.60),
                (t(87), 0.72),
                (t(88), 0.50),
                (t(96), 0.44),
                (t(100), 0.52),
                (t(104), 0.60),
                (t(112), 0.66),
                (t(118), 0.62),
                (t(119), 0.74),
                (t(120), 0.52),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.18),
                (t(4), 0.26),
                (t(8), 0.34),
                (t(16), 0.38),
                (t(24), 0.32),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.56),
                (t(47), 0.54),
                (t(48), 0.40),
                (t(56), 0.40),
                (t(60), 0.48),
                (t(64), 0.42),
                (t(68), 0.52),
                (t(72), 0.58),
                (t(80), 0.60),
                (t(87), 0.56),
                (t(88), 0.44),
                (t(96), 0.38),
                (t(100), 0.46),
                (t(104), 0.56),
                (t(112), 0.64),
                (t(119), 0.60),
                (t(120), 0.44),
                (t(124), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.18),
                (t(4), 0.24),
                (t(8), 0.30),
                (t(16), 0.36),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(46), 0.54),
                (t(47), 0.66),
                (t(48), 0.42),
                (t(56), 0.42),
                (t(60), 0.50),
                (t(64), 0.46),
                (t(68), 0.54),
                (t(72), 0.60),
                (t(80), 0.60),
                (t(86), 0.58),
                (t(87), 0.68),
                (t(88), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.58),
                (t(112), 0.64),
                (t(118), 0.60),
                (t(119), 0.72),
                (t(120), 0.50),
                (t(124), 0.38),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.18),
                (t(28), 0.26),
                (t(32), 0.34),
                (t(40), 0.38),
                (t(47), 0.48),
                (t(48), 0.28),
                (t(56), 0.28),
                (t(60), 0.36),
                (t(64), 0.32),
                (t(68), 0.40),
                (t(72), 0.44),
                (t(80), 0.46),
                (t(87), 0.54),
                (t(88), 0.34),
                (t(96), 0.28),
                (t(100), 0.36),
                (t(104), 0.44),
                (t(112), 0.50),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(124), 0.24),
                (t(128), 0.14),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.28),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(32), 0.44),
                (t(40), 0.48),
                (t(47), 0.46),
                (t(48), 0.34),
                (t(56), 0.34),
                (t(60), 0.42),
                (t(64), 0.36),
                (t(68), 0.46),
                (t(72), 0.52),
                (t(80), 0.54),
                (t(87), 0.50),
                (t(88), 0.40),
                (t(96), 0.34),
                (t(100), 0.42),
                (t(104), 0.52),
                (t(112), 0.58),
                (t(119), 0.54),
                (t(120), 0.40),
                (t(124), 0.32),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(32), 0.64),
                (t(40), 0.68),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.50),
                (t(60), 0.58),
                (t(64), 0.52),
                (t(68), 0.60),
                (t(72), 0.66),
                (t(80), 0.70),
                (t(87), 0.68),
                (t(88), 0.54),
                (t(96), 0.48),
                (t(100), 0.58),
                (t(104), 0.68),
                (t(112), 0.74),
                (t(119), 0.70),
                (t(120), 0.54),
                (t(124), 0.46),
                (t(128), 0.42),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.36, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.52,
        eq_mid: 0.50,
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            piano_device,
            bass_device,
            string_device,
            organ_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Italo Rave",
        state,
    }
}
