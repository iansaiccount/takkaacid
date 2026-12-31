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
use acid_core::pattern::{Grid, Pattern};
use acid_core::pitch::Pitch;

/// The original Fast Acid line and fill: sixteenth slides broken by thirty-second rolls at 152, where the bar is
/// twice as long as it looks.
fn fast_acid_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::ThirtySecond,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::G, 1, "s"),
            (6, Pitch::E, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::E, 2, "s"),
            (14, Pitch::D, 2, ""),
            (16, Pitch::E, 1, "a"),
            (18, Pitch::E, 1, "g"),
            (20, Pitch::G, 1, "s"),
            (22, Pitch::A, 1, ""),
            (24, Pitch::E, 1, "a"),
            (26, Pitch::C, 2, "s"),
            (28, Pitch::B, 1, ""),
            (30, Pitch::E, 1, "s"),
        ],
    );
    // The roll: every thirty-second for the last quarter of the bar, so the fill is the grid showing off.
    let fill = line(
        Grid::ThirtySecond,
        &[
            (0, Pitch::E, 1, "a"),
            (4, Pitch::E, 1, ""),
            (8, Pitch::E, 2, "a"),
            (12, Pitch::G, 1, ""),
            (16, Pitch::E, 1, "s"),
            (20, Pitch::C, 2, ""),
            (24, Pitch::E, 1, "a"),
            (25, Pitch::E, 1, ""),
            (26, Pitch::E, 1, ""),
            (27, Pitch::E, 1, ""),
            (28, Pitch::E, 2, "s"),
            (29, Pitch::E, 2, ""),
            (30, Pitch::E, 2, "s"),
            (31, Pitch::E, 2, ""),
        ],
    );
    (main, fill)
}

/// The original Fast Acid drum groove and turnaround: kick on every eighth, closed hats on the odd thirty-seconds and
/// snare on the second and fourth beats, with a thirty-second pickup on the turnaround.
fn fast_acid_drums() -> (Pattern, Pattern) {
    let odd: &[usize] = &[1, 3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 31];
    let groove = bar(
        Grid::ThirtySecond,
        &[
            (Drum::Kick, &[0, 8, 16, 24], &[0, 16]),
            (Drum::Snare, &[8, 24], &[24]),
            (Drum::ClosedHat, odd, &[5, 13, 21, 29]),
        ],
    );
    let turnaround = bar(
        Grid::ThirtySecond,
        &[
            (Drum::Kick, &[0, 16], &[0]),
            (Drum::Snare, &[24, 28, 30], &[30]),
            (Drum::ClosedHat, &[8, 12, 20], &[]),
            (Drum::OpenHat, &[31], &[31]),
        ],
    );
    (groove, turnaround)
}

/// Fast Acid's per-bar chord progression, as chord indices: 0 Em9, 1 Cmaj7, 2 G6 and 3 Dsus4. The cycle repeats through
/// the 160-bar song, then bars 158 and 159 resolve to Em9.
fn fast_acid_progression() -> Vec<usize> {
    (0..160usize)
        .map(|bar| if bar >= 158 { 0 } else { bar % 4 })
        .collect()
}

/// Fast Acid: a six-machine, 160-bar uplifting trance song at 152 BPM where every device and every pattern is on the
/// thirty-second grid, with the shuffle knob left at zero because the grid is the roll. Intro, groove, build, drop,
/// breakdown, build, drop, groove, bridge, build, a 32-bar layered final drop and an outro over the `Em9 | Cmaj7 | G6 |
/// Dsus4` cycle, with the stabs, pad and organ changing chords together every bar and bars 158-159 resolving to Em9.
pub(super) fn song() -> Demo {
    const BPM: f32 = 152.0;
    const GRID: Grid = Grid::ThirtySecond;

    // ACID — FAST ACID: the original saw line and fill stay in A1-A8; B1-B8 are rolls, octave lines, stabs and a
    // sparse breakdown pair.
    let (main, fill) = fast_acid_line();
    let roll_main = line(
        GRID,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 1, ""),
            (6, Pitch::E, 1, ""),
            (8, Pitch::G, 1, "a"),
            (10, Pitch::G, 1, ""),
            (12, Pitch::E, 1, ""),
            (14, Pitch::E, 1, ""),
            (16, Pitch::E, 1, "a"),
            (18, Pitch::C, 2, ""),
            (20, Pitch::C, 2, ""),
            (22, Pitch::C, 2, ""),
            (24, Pitch::E, 2, "a"),
            (26, Pitch::D, 2, ""),
            (28, Pitch::D, 2, ""),
            (30, Pitch::E, 1, "s"),
        ],
    );
    let roll_fill = line(
        GRID,
        &[
            (0, Pitch::E, 1, "a"),
            (4, Pitch::G, 1, ""),
            (8, Pitch::E, 1, ""),
            (12, Pitch::C, 2, ""),
            (16, Pitch::E, 1, "a"),
            (18, Pitch::E, 1, ""),
            (20, Pitch::E, 1, ""),
            (22, Pitch::E, 1, ""),
            (24, Pitch::E, 1, "a"),
            (25, Pitch::E, 1, ""),
            (26, Pitch::E, 1, ""),
            (27, Pitch::E, 1, ""),
            (28, Pitch::E, 2, "s"),
            (29, Pitch::E, 2, ""),
            (30, Pitch::E, 2, "s"),
            (31, Pitch::E, 2, ""),
        ],
    );
    let octave_main = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::G, 2, ""),
            (6, Pitch::G, 1, "s"),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::C, 3, ""),
            (12, Pitch::C, 2, "s"),
            (14, Pitch::E, 1, ""),
            (16, Pitch::E, 2, "a"),
            (18, Pitch::E, 1, "g"),
            (20, Pitch::G, 2, ""),
            (22, Pitch::A, 2, "s"),
            (24, Pitch::E, 2, "a"),
            (26, Pitch::C, 3, "s"),
            (28, Pitch::B, 2, ""),
            (30, Pitch::E, 1, "s"),
        ],
    );
    let octave_fill = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (4, Pitch::E, 1, ""),
            (8, Pitch::E, 2, ""),
            (12, Pitch::G, 1, "s"),
            (16, Pitch::E, 2, "a"),
            (20, Pitch::C, 2, ""),
            (24, Pitch::E, 2, "a"),
            (26, Pitch::D, 3, ""),
            (28, Pitch::C, 3, "s"),
            (30, Pitch::B, 2, ""),
            (31, Pitch::E, 1, ""),
        ],
    );
    let stab_main = line(
        GRID,
        &[
            (0, Pitch::E, 1, "a"),
            (4, Pitch::E, 1, ""),
            (8, Pitch::G, 1, "a"),
            (12, Pitch::G, 1, ""),
            (16, Pitch::E, 1, "a"),
            (20, Pitch::C, 2, ""),
            (24, Pitch::A, 1, "a"),
            (28, Pitch::B, 1, "s"),
        ],
    );
    let stab_fill = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (4, Pitch::E, 2, ""),
            (8, Pitch::G, 2, ""),
            (12, Pitch::A, 2, ""),
            (16, Pitch::E, 2, "a"),
            (20, Pitch::C, 3, ""),
            (24, Pitch::D, 3, ""),
            (28, Pitch::E, 2, "s"),
        ],
    );
    let sparse_main = line(
        GRID,
        &[
            (0, Pitch::E, 1, "a"),
            (8, Pitch::G, 1, ""),
            (16, Pitch::C, 2, "a"),
            (24, Pitch::B, 1, "s"),
        ],
    );
    let sparse_fill = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (12, Pitch::D, 2, "s"),
            (24, Pitch::E, 1, "a"),
            (28, Pitch::B, 1, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend([
        roll_main,
        roll_fill,
        octave_main,
        octave_fill,
        stab_main,
        stab_fill,
        sparse_main,
        sparse_fill,
    ]);

    // ACID — FAST COUNTER: a high square counterline with offbeat answers and 32nd rolls, sparse in the grooves and
    // active in the builds and drops.
    let counter_main = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (3, Pitch::E, 2, "g"),
            (6, Pitch::G, 2, ""),
            (8, Pitch::B, 2, "a"),
            (11, Pitch::E, 2, ""),
            (14, Pitch::D, 2, "s"),
            (16, Pitch::E, 2, "a"),
            (19, Pitch::G, 2, "g"),
            (22, Pitch::A, 2, ""),
            (24, Pitch::C, 3, "a"),
            (27, Pitch::B, 2, "s"),
            (30, Pitch::E, 2, ""),
        ],
    );
    let counter_fill = line(
        GRID,
        &[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::G, 2, ""),
            (4, Pitch::B, 2, ""),
            (6, Pitch::E, 2, ""),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::E, 2, ""),
            (12, Pitch::G, 2, "s"),
            (16, Pitch::E, 2, "a"),
            (18, Pitch::D, 2, ""),
            (20, Pitch::B, 1, ""),
            (22, Pitch::E, 2, ""),
            (24, Pitch::E, 2, "a"),
            (25, Pitch::E, 2, ""),
            (26, Pitch::E, 2, ""),
            (27, Pitch::E, 2, ""),
            (28, Pitch::E, 2, "s"),
            (29, Pitch::E, 2, ""),
            (30, Pitch::E, 2, "s"),
            (31, Pitch::E, 2, ""),
        ],
    );
    let answer_main = line(
        GRID,
        &[
            (2, Pitch::E, 2, "a"),
            (5, Pitch::G, 2, ""),
            (10, Pitch::B, 2, ""),
            (13, Pitch::E, 3, "s"),
            (18, Pitch::E, 2, "a"),
            (21, Pitch::C, 3, ""),
            (26, Pitch::D, 2, ""),
            (29, Pitch::B, 2, "s"),
        ],
    );
    let answer_fill = line(
        GRID,
        &[
            (0, Pitch::A, 2, "a"),
            (4, Pitch::E, 2, ""),
            (8, Pitch::G, 2, ""),
            (12, Pitch::B, 2, "s"),
            (16, Pitch::C, 3, "a"),
            (20, Pitch::B, 2, ""),
            (24, Pitch::E, 3, ""),
            (28, Pitch::E, 2, "s"),
        ],
    );
    let mut counter_patterns = variations(counter_main, counter_fill).to_vec();
    counter_patterns.extend(variations(answer_main, answer_fill));

    // DRUMS — FAST DRUMS: the original 32nd groove stays in A1-A8; B1-B8 are the 32nd hat roll, clap layer, kick
    // roll, half-time break, tom fill, snare roll, breakdown roll and the ending crash.
    const HATS_32: &[usize] = &[
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    ];
    const ODD_16: &[usize] = &[2, 6, 10, 14, 18, 22, 26, 30];
    let (groove, turnaround) = fast_acid_drums();
    let original_drums = drum_variations(groove, turnaround);
    let hat_roll = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 8, 16, 24], &[0, 16]),
            (Drum::Snare, &[8, 24], &[24]),
            (Drum::ClosedHat, HATS_32, &[0, 8, 16, 24]),
        ],
    );
    let clap_layer = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 8, 16, 24], &[0, 16]),
            (Drum::Snare, &[8, 24], &[24]),
            (Drum::Clap, &[8, 24], &[24]),
            (Drum::ClosedHat, ODD_16, &[6, 14, 22, 30]),
        ],
    );
    let kick_roll = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 16, 20, 24, 28], &[0, 8, 16, 24]),
            (Drum::ClosedHat, ODD_16, &[]),
        ],
    );
    let half_time_break = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 16], &[0]),
            (Drum::Snare, &[16], &[16]),
            (Drum::ClosedHat, &[4, 12, 20, 28], &[]),
        ],
    );
    let tom_fill = bar(
        GRID,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[8], &[8]),
            (Drum::LowTom, &[16, 18, 20, 22], &[16]),
            (Drum::MidTom, &[24, 26, 28], &[24]),
            (Drum::HighTom, &[30, 31], &[31]),
        ],
    );
    let snare_roll = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 16], &[0]),
            (
                Drum::Snare,
                &[0, 4, 8, 12, 16, 18, 20, 22, 24, 25, 26, 27, 28, 29, 30, 31],
                &[0, 8, 16, 24, 31],
            ),
        ],
    );
    let breakdown_roll = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 16], &[0]),
            (Drum::Rim, &[8, 24], &[8, 24]),
            (Drum::ClosedHat, HATS_32, &[0, 8, 16, 24]),
        ],
    );
    let ending_crash = bar(
        GRID,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 8, 16, 24], &[0, 16]),
            (Drum::Snare, &[8, 24], &[24]),
            (Drum::ClosedHat, ODD_16, &[6, 14, 22, 30]),
        ],
    );
    let mut drum_patterns = original_drums.to_vec();
    drum_patterns.extend([
        hat_roll,
        clap_layer,
        kick_roll,
        half_time_break,
        tom_fill,
        snare_roll,
        breakdown_roll,
        ending_crash,
    ]);
    // Voicings for the four-bar cycle, each carrying exactly the bar's chord pitch classes. The stabs sit high, the pad
    // an octave lower and the organ between them.
    let texzy_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::E, 4)],
        &[(Pitch::D, 4), (Pitch::G, 4), (Pitch::A, 4)],
    ];
    let pad_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 2),
            (Pitch::G, 2),
            (Pitch::B, 2),
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
        ],
        &[(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)],
        &[(Pitch::G, 2), (Pitch::B, 2), (Pitch::D, 3), (Pitch::E, 3)],
        &[(Pitch::D, 3), (Pitch::G, 3), (Pitch::A, 3)],
    ];
    let organ_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        &[(Pitch::C, 3), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)],
        &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::E, 4)],
        &[(Pitch::D, 3), (Pitch::G, 3), (Pitch::A, 3)],
    ];

    // TEXZY — TRANCE STABS: each chord gets four slots (4c...): beat stabs, offbeat stabs, a 32nd arpeggio and a
    // syncopated broken figure.
    let all_steps: Vec<usize> = (0..32).collect();
    let even_steps: Vec<usize> = (0..32).step_by(2).collect();
    let syncopated_starts = [0, 2, 4, 8, 10, 12, 16, 18, 20, 24, 26, 28];
    let mut texzy_patterns = vec![Pattern::empty_in(GRID); 16];
    for (chord, &voicing) in texzy_voicings.iter().enumerate() {
        let base = chord * 4;
        texzy_patterns[base] = chord_stabs_on(GRID, voicing, &[0, 8, 16, 24], 6, 100);
        texzy_patterns[base + 1] =
            chord_stabs_on(GRID, voicing, &[2, 6, 10, 14, 18, 22, 26, 30], 2, 94);
        texzy_patterns[base + 2] = broken_chord_on(GRID, voicing, &all_steps, 1, 92);
        texzy_patterns[base + 3] = broken_chord_on(GRID, voicing, &syncopated_starts, 2, 96);
    }

    // JUNIOR — TRANCE PAD: each chord gets four slots: a held swell, two half-bar holds, quarter stabs and a slow
    // broken figure.
    let mut pad_patterns = vec![Pattern::empty_in(GRID); 16];
    for (chord, &voicing) in pad_voicings.iter().enumerate() {
        let base = chord * 4;
        pad_patterns[base] = held_chord_on(GRID, voicing, 88);
        pad_patterns[base + 1] = chord_stabs_on(GRID, voicing, &[0, 16], 12, 90);
        pad_patterns[base + 2] = chord_stabs_on(GRID, voicing, &[0, 8, 16, 24], 6, 92);
        pad_patterns[base + 3] =
            broken_chord_on(GRID, voicing, &[0, 4, 8, 12, 16, 20, 24, 28], 4, 86);
    }

    // CEAZY — TRANCE ORGAN: each chord gets four slots: a held pad, beat stabs, eighth stabs and a 16th broken figure.
    let mut organ_patterns = vec![Pattern::empty_in(GRID); 16];
    for (chord, &voicing) in organ_voicings.iter().enumerate() {
        let base = chord * 4;
        organ_patterns[base] = held_chord_on(GRID, voicing, 94);
        organ_patterns[base + 1] = chord_stabs_on(GRID, voicing, &[0, 8, 16, 24], 4, 96);
        organ_patterns[base + 2] =
            chord_stabs_on(GRID, voicing, &[0, 4, 8, 12, 16, 20, 24, 28], 2, 100);
        organ_patterns[base + 3] = broken_chord_on(GRID, voicing, &even_steps, 2, 92);
    }

    // The 160-bar form, section by section. Bars are 0-based: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47,
    // Breakdown 1 48-55, Build 2 56-63, Drop 2 64-79, Groove 2 80-95, Breakdown 2/Bridge 96-111, Build 3 112-119,
    // Final Drop 120-151 and Outro 152-159.
    let mut acid_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[3, 0, 3, 0, 1, 0, 8, 12][..],
        &[0, 1, 0, 2, 0, 3, 5, 1, 0, 1, 0, 2, 6, 3, 8, 13][..],
        &[8, 9, 8, 10, 9, 10, 8, 12][..],
        &[0, 2, 0, 9, 0, 2, 0, 10, 0, 2, 0, 9, 0, 1, 11, 12][..],
        &[11, 11, 14, 11, 11, 7, 14, 13][..],
        &[8, 9, 10, 8, 9, 10, 8, 12][..],
        &[0, 9, 0, 10, 0, 2, 0, 9, 0, 10, 0, 2, 8, 9, 13, 12][..],
        &[0, 2, 0, 5, 0, 3, 5, 1, 0, 1, 0, 2, 6, 3, 9, 13][..],
        &[11, 14, 11, 14, 11, 7, 11, 14, 15, 7, 15, 11, 11, 14, 13, 12][..],
        &[8, 9, 10, 8, 9, 10, 13, 12][..],
        &[
            0, 0, 9, 4, 0, 0, 10, 4, 0, 0, 9, 4, 0, 0, 10, 12, 0, 0, 9, 4, 0, 0, 10, 4, 0, 0, 9, 4,
            0, 13, 8, 12,
        ][..],
        &[11, 11, 15, 7, 3, 0, 4, 15][..],
    ] {
        acid_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut counter_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[3, 0, 3, 0, 1, 0, 3, 12][..],
        &[3, 0, 3, 0, 1, 0, 3, 0, 3, 0, 3, 0, 1, 0, 8, 13][..],
        &[8, 9, 10, 8, 9, 10, 14, 13][..],
        &[0, 2, 0, 9, 0, 2, 0, 10, 0, 2, 0, 9, 5, 6, 11, 12][..],
        &[15, 11, 15, 11, 7, 15, 11, 13][..],
        &[8, 9, 10, 8, 9, 10, 14, 12][..],
        &[0, 9, 0, 10, 0, 2, 0, 9, 0, 10, 0, 2, 5, 6, 13, 12][..],
        &[3, 0, 3, 0, 1, 0, 3, 0, 3, 0, 3, 0, 1, 0, 9, 13][..],
        &[15, 11, 15, 14, 11, 7, 15, 11, 15, 14, 11, 15, 7, 14, 13, 12][..],
        &[8, 9, 10, 8, 9, 10, 14, 12][..],
        &[
            0, 2, 9, 4, 0, 2, 10, 4, 0, 2, 9, 4, 0, 2, 10, 12, 0, 2, 9, 4, 0, 10, 2, 4, 0, 2, 9, 8,
            13, 14, 12, 8,
        ][..],
        &[3, 15, 7, 3, 11, 15, 7, 15][..],
    ] {
        counter_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut drum_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 4, 0, 4, 2, 4, 8, 12][..],
        &[0, 4, 2, 0, 1, 4, 2, 3, 0, 4, 2, 0, 8, 2, 14, 13][..],
        &[8, 10, 8, 10, 9, 10, 12, 13][..],
        &[1, 0, 9, 4, 1, 0, 9, 4, 1, 0, 9, 4, 1, 0, 13, 12][..],
        &[11, 14, 11, 14, 11, 11, 14, 13][..],
        &[8, 10, 8, 10, 8, 10, 12, 13][..],
        &[1, 0, 9, 4, 1, 0, 9, 4, 1, 0, 9, 4, 1, 0, 10, 13][..],
        &[0, 4, 2, 0, 1, 4, 2, 0, 0, 4, 2, 0, 8, 4, 2, 12][..],
        &[11, 14, 11, 14, 11, 9, 14, 11, 11, 14, 11, 14, 11, 9, 12, 13][..],
        &[8, 10, 8, 10, 9, 10, 12, 13][..],
        &[
            1, 0, 9, 8, 1, 0, 9, 4, 1, 0, 9, 8, 1, 0, 10, 12, 1, 0, 9, 8, 1, 0, 9, 4, 1, 0, 9, 8,
            1, 13, 10, 12,
        ][..],
        &[0, 4, 2, 0, 5, 6, 7, 15][..],
    ] {
        drum_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    // The three harmonic lanes share the chord cycle, with a different variant rotation so each lane's sixteen-pattern
    // bank is used across the song while the three change chord together every bar.
    let progression = fast_acid_progression();
    let mut texzy_form = Vec::with_capacity(160);
    let mut pad_form = Vec::with_capacity(160);
    let mut organ_form = Vec::with_capacity(160);
    for (bar, &chord) in progression.iter().enumerate() {
        let tag = bar / 4;
        texzy_form.push(Some(chord * 4 + tag % 4));
        pad_form.push(Some(chord * 4 + (tag + 1) % 4));
        organ_form.push(Some(chord * 4 + (tag + 2) % 4));
    }

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &counter_form);
    place_form(&mut arrangement, 3, &drum_form);
    place_form(&mut arrangement, 4, &texzy_form);
    place_form(&mut arrangement, 5, &pad_form);
    place_form(&mut arrangement, 6, &organ_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "FAST ACID",
        bank_of(&acid_patterns),
        0.36,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.28, 0.82, 0.8, 0.6, 0.58, 0.86]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.66, 0.12],
            [false, false],
        ),
        0.30,
        [0.22, 0.14],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.16), (8, 0.36), (16, 0.24), (24, 0.40)],
        )],
    }];

    let mut counter_device = saved_device(
        2,
        DeviceKind::Acid,
        "FAST COUNTER",
        bank_of(&counter_patterns),
        0.30,
    );
    counter_device.knobs =
        patches::patch([patches::SQUARE, 0.5, 0.62, 0.70, 0.72, 0.32, 0.68, 0.62]);
    counter_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.26, 0.62, 0.14],
            [false, false],
        ),
        0.28,
        [0.20, 0.18],
    );
    counter_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (8, 0.40), (16, 0.26), (24, 0.44)],
        )],
    }];

    let mut drum_device = saved_device(
        3,
        DeviceKind::Drums,
        "FAST DRUMS",
        bank_of(&drum_patterns),
        0.44,
    );
    drum_device.kit = Some("909".to_string());
    let mut drum_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.54, 0.56, 0.45],
            [true, false],
        ),
        1.0,
        [0.12, 0.04],
    );
    drum_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.22, 0.68, 0.12],
        [false, false],
    );
    drum_mix.sends[1] = 0.30;
    drum_device.mix = drum_mix;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 2,
            },
            &[(0, 0.20), (8, 0.44), (16, 0.30), (24, 0.46)],
        )],
    }];

    let mut texzy_device = saved_device(
        4,
        DeviceKind::Texzy,
        "TRANCE STABS",
        bank_of(&texzy_patterns),
        0.30,
    );
    texzy_device.texzy.patch = Some("DIGI PLUCK".to_string());
    // DIGI PLUCK is ALGO 1 (stored 0-based as 0); keep its native algorithm.
    texzy_device.texzy.algo = 0;
    let mut texzy_mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.46, 0.62],
            [false, false],
        ),
        0.30,
        [0.36, 0.28],
    );
    texzy_mix.slots[1] = effect_slot(
        EffectKind::Delay,
        Routing::Insert,
        [eighth, 0.34, 0.58],
        [false, false],
    );
    texzy_mix.sends[1] = 0.34;
    texzy_device.mix = texzy_mix;
    texzy_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (8, 0.40), (16, 0.26), (24, 0.44)],
        )],
    }];

    let mut pad_device = saved_device(
        5,
        DeviceKind::Junior,
        "TRANCE PAD",
        bank_of(&pad_patterns),
        0.28,
    );
    pad_device.junior.patch = Some("PULSE PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.64],
            [false, false],
        ),
        0.45,
        [0.52, 0.18],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (8, 0.42), (16, 0.28), (24, 0.46)],
        )],
    }];

    let mut organ_device = saved_device(
        6,
        DeviceKind::Ceazy,
        "TRANCE ORGAN",
        bank_of(&organ_patterns),
        0.28,
    );
    organ_device.ceazy.patch = Some("SOFT ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.42, 0.60],
            [false, false],
        ),
        0.40,
        [0.44, 0.22],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (8, 0.36), (16, 0.24), (24, 0.42)],
        )],
    }];

    for device in [
        &mut acid_device,
        &mut counter_device,
        &mut drum_device,
        &mut texzy_device,
        &mut pad_device,
        &mut organ_device,
    ] {
        device.swing = 0.0;
    }

    // Song automation in absolute ticks: 96 per bar, 160 bars = 15360. The arc follows the sections: slow dual-303
    // filter and drive openings, send and rack reverb/delay sweeps through the breakdowns and into the final drop, and
    // a gentle full-length Master trim. The drums move through compressor, drive and sends, never Volume.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    let bars = [0u32, 8, 24, 32, 48, 64, 80, 96, 112, 120, 152, 160];
    let arc = |values: [f32; 12]| -> Vec<(u32, f32)> {
        bars.into_iter()
            .zip(values)
            .map(|(bar, value)| (t(bar), value))
            .collect()
    };
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &arc([
                0.80, 0.80, 0.80, 0.81, 0.79, 0.81, 0.80, 0.79, 0.81, 0.82, 0.81, 0.80,
            ]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &arc([
                0.30, 0.30, 0.36, 0.44, 0.38, 0.50, 0.52, 0.58, 0.60, 0.64, 0.46, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &arc([
                0.62, 0.62, 0.56, 0.48, 0.54, 0.42, 0.40, 0.36, 0.34, 0.30, 0.48, 0.56,
            ]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &arc([
                0.18, 0.18, 0.24, 0.32, 0.22, 0.40, 0.42, 0.48, 0.50, 0.58, 0.32, 0.22,
            ]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &arc([
                0.40, 0.40, 0.46, 0.52, 0.44, 0.56, 0.58, 0.62, 0.64, 0.70, 0.52, 0.46,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &arc([
                0.18, 0.22, 0.34, 0.44, 0.34, 0.54, 0.56, 0.60, 0.62, 0.80, 0.60, 0.38,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &arc([
                0.30, 0.32, 0.38, 0.44, 0.38, 0.50, 0.52, 0.54, 0.56, 0.70, 0.50, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &arc([
                0.20, 0.22, 0.32, 0.40, 0.32, 0.50, 0.52, 0.56, 0.58, 0.72, 0.54, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &arc([
                0.30, 0.32, 0.40, 0.46, 0.40, 0.52, 0.54, 0.58, 0.60, 0.68, 0.54, 0.38,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.18, 0.20, 0.28, 0.36, 0.28, 0.44, 0.46, 0.50, 0.52, 0.64, 0.46, 0.28,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.24, 0.26, 0.34, 0.40, 0.34, 0.48, 0.50, 0.54, 0.56, 0.62, 0.46, 0.32,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &arc([
                0.10, 0.12, 0.20, 0.28, 0.22, 0.36, 0.38, 0.42, 0.44, 0.50, 0.34, 0.18,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &arc([
                0.06, 0.08, 0.14, 0.20, 0.14, 0.26, 0.28, 0.30, 0.32, 0.38, 0.24, 0.12,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &arc([
                0.20, 0.24, 0.36, 0.46, 0.36, 0.56, 0.58, 0.62, 0.64, 0.82, 0.62, 0.40,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &arc([
                0.28, 0.30, 0.36, 0.42, 0.36, 0.48, 0.50, 0.52, 0.54, 0.68, 0.48, 0.32,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            &arc([
                0.22, 0.24, 0.34, 0.42, 0.34, 0.52, 0.54, 0.58, 0.60, 0.74, 0.56, 0.36,
            ]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            &arc([
                0.28, 0.30, 0.38, 0.44, 0.38, 0.50, 0.52, 0.56, 0.58, 0.66, 0.52, 0.36,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.16, 0.18, 0.26, 0.34, 0.26, 0.42, 0.44, 0.48, 0.50, 0.62, 0.44, 0.26,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.26, 0.28, 0.36, 0.42, 0.36, 0.50, 0.52, 0.56, 0.58, 0.64, 0.48, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &arc([
                0.12, 0.14, 0.22, 0.30, 0.24, 0.38, 0.40, 0.44, 0.46, 0.52, 0.36, 0.20,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &arc([
                0.08, 0.10, 0.16, 0.22, 0.16, 0.28, 0.30, 0.32, 0.34, 0.40, 0.26, 0.14,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.50, 0.50, 0.54, 0.58, 0.54, 0.60, 0.60, 0.62, 0.62, 0.66, 0.58, 0.52,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.40, 0.42, 0.48, 0.54, 0.48, 0.58, 0.58, 0.60, 0.60, 0.64, 0.54, 0.44,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &arc([
                0.36, 0.38, 0.44, 0.48, 0.44, 0.52, 0.52, 0.54, 0.54, 0.58, 0.48, 0.40,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            &arc([
                0.30, 0.32, 0.38, 0.44, 0.38, 0.48, 0.48, 0.50, 0.50, 0.56, 0.44, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            &arc([
                0.20, 0.20, 0.28, 0.36, 0.28, 0.44, 0.46, 0.50, 0.52, 0.66, 0.46, 0.26,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            &arc([
                0.28, 0.28, 0.34, 0.40, 0.34, 0.46, 0.48, 0.50, 0.52, 0.60, 0.46, 0.32,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &arc([
                0.06, 0.06, 0.10, 0.14, 0.10, 0.18, 0.18, 0.20, 0.22, 0.26, 0.16, 0.10,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &arc([
                0.02, 0.02, 0.04, 0.06, 0.04, 0.08, 0.08, 0.10, 0.10, 0.12, 0.06, 0.04,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.24, 0.24, 0.30, 0.36, 0.30, 0.42, 0.44, 0.48, 0.50, 0.56, 0.42, 0.30,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.28, 0.28, 0.36, 0.44, 0.36, 0.50, 0.52, 0.56, 0.58, 0.66, 0.48, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 1,
            },
            &arc([
                0.20, 0.20, 0.28, 0.36, 0.26, 0.44, 0.46, 0.50, 0.52, 0.60, 0.40, 0.26,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 2,
            },
            &arc([
                0.34, 0.34, 0.40, 0.46, 0.40, 0.52, 0.54, 0.56, 0.58, 0.64, 0.46, 0.38,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &arc([
                0.14, 0.14, 0.22, 0.30, 0.24, 0.38, 0.40, 0.44, 0.46, 0.52, 0.36, 0.18,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &arc([
                0.10, 0.10, 0.18, 0.26, 0.20, 0.34, 0.36, 0.40, 0.42, 0.48, 0.32, 0.16,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.22, 0.22, 0.28, 0.34, 0.30, 0.40, 0.42, 0.46, 0.48, 0.54, 0.40, 0.28,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.30, 0.30, 0.38, 0.46, 0.40, 0.54, 0.56, 0.60, 0.62, 0.70, 0.50, 0.36,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &arc([
                0.18, 0.18, 0.28, 0.38, 0.32, 0.46, 0.48, 0.52, 0.54, 0.60, 0.44, 0.24,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &arc([
                0.06, 0.06, 0.10, 0.14, 0.10, 0.18, 0.18, 0.20, 0.22, 0.26, 0.16, 0.10,
            ]),
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &arc([
                0.20, 0.20, 0.26, 0.32, 0.28, 0.38, 0.40, 0.44, 0.46, 0.52, 0.38, 0.26,
            ]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &arc([
                0.28, 0.28, 0.36, 0.44, 0.38, 0.52, 0.54, 0.58, 0.60, 0.68, 0.48, 0.34,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &arc([
                0.14, 0.14, 0.22, 0.30, 0.24, 0.38, 0.40, 0.44, 0.46, 0.52, 0.36, 0.18,
            ]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &arc([
                0.06, 0.06, 0.10, 0.14, 0.10, 0.18, 0.18, 0.20, 0.22, 0.26, 0.16, 0.10,
            ]),
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.44, 0.18],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.42, 0.54],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.48,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            counter_device,
            drum_device,
            texzy_device,
            pad_device,
            organ_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Fast Acid",
        state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::demo::songs;
    use crate::demo::test_support::*;
    use crate::device::DeviceKind;
    use crate::effects::{EffectKind, Routing};
    use crate::knobs::Knob;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::drums::Drum;
    use acid_core::pattern::{Grid, Pattern};
    use acid_core::pitch::Pitch;

    #[test]
    fn fast_acid_is_a_six_machine_trance_song_at_152_bpm() {
        let demo = &songs()[6];
        assert_eq!(demo.name, "Fast Acid");
        assert_eq!(demo.state.bpm, 152.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 252.6).abs() < 0.2,
            "160 bars at 152 BPM is about 4:13, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "FAST ACID", None, None),
            (DeviceKind::Acid, "FAST COUNTER", None, None),
            (DeviceKind::Drums, "FAST DRUMS", Some("909"), None),
            (DeviceKind::Texzy, "TRANCE STABS", None, Some("DIGI PLUCK")),
            (DeviceKind::Junior, "TRANCE PAD", None, Some("PULSE PAD")),
            (DeviceKind::Ceazy, "TRANCE ORGAN", None, Some("SOFT ORGAN")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(device.kit.as_deref(), kit);
            assert_eq!(
                device.swing,
                0.0,
                "device {} leaves the shuffle knob at zero: the 32nd grid is the roll",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Texzy => assert_eq!(device.texzy.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Fm
                | DeviceKind::Corgy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Fast Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.28, 0.82, 0.8, 0.6, 0.58, 0.86]),
            "device 1 keeps the original Fast Acid patch with A440 tuning"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original 0.35 tuning is normalised to A440"
        );
        assert_eq!(
            demo.state.devices[1].knobs.tuning, 0.5,
            "the second 303 is tuned to A440 too"
        );
        assert_eq!(
            demo.state.devices[0].bank.get(0).grid,
            Grid::ThirtySecond,
            "the song runs on the 32nd grid"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn fast_acid_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[6];
        for device in &demo.state.devices {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {} is silent",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.grid,
                    Grid::ThirtySecond,
                    "{} slot {} is off the song's 32nd grid",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.len(),
                    32,
                    "{} slot {} is not a thirty-two-step bar",
                    device.name,
                    slot
                );
                if matches!(kind, DeviceKind::Drums) {
                    for (at, step) in pattern.steps.iter().enumerate() {
                        assert_eq!(
                            step.on,
                            struck(step) > 0,
                            "{} slot {} step {} sounds nothing",
                            device.name,
                            slot,
                            at + 1
                        );
                    }
                }
            }
            for (a, first) in patterns.iter().enumerate() {
                for (b, second) in patterns.iter().enumerate().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank at slots {a} and {b}",
                        device.name
                    );
                }
            }
            for slot in 16..TOTAL_PATTERNS {
                assert_eq!(
                    *device.bank.get(slot),
                    Pattern::empty(),
                    "{} has something beyond its sixteen-pattern bank",
                    device.name
                );
            }
        }
        let (main, fill) = fast_acid_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Fast Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = fast_acid_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Fast Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn fast_acid_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[6];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.placements.is_empty(),
                "lane {} is empty",
                track.device
            );
            assert!(
                track
                    .placements
                    .windows(2)
                    .all(|pair| pair[0].end_bar() <= pair[1].start_bar),
                "lane {} has overlapping or unsorted placements",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a placement names a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            let mut lane_used = [false; 16];
            for placement in &track.placements {
                assert!(placement.bars > 0);
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Fast Acid uses linked bank placements");
                };
                let slot = PatternBank::index_of(id);
                assert!(slot < 16, "slot {slot} is outside the sixteen-pattern bank");
                lane_used[slot] = true;
                let pattern = *device.bank.get(slot);
                assert!(
                    pattern_audible(kind, &pattern),
                    "lane {} bar {} plays a silent bank slot {}",
                    track.device,
                    placement.start_bar,
                    slot
                );
                for bar in placement.start_bar..placement.end_bar() {
                    covered[bar as usize] += 1;
                }
            }
            assert!(
                lane_used.iter().all(|used| *used),
                "lane {} leaves one of its sixteen bank slots unused",
                track.device
            );
        }
        assert!(
            covered.iter().all(|count| *count > 0),
            "every bar of the 160-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Fast Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        for bar in 0..160u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each section change.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 1),
            (48, 11),
            (56, 8),
            (64, 1),
            (80, 0),
            (96, 11),
            (112, 8),
            (120, 1),
            (152, 0),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }

        // Breakdowns 48-55 and 96-111 stay off the crash.
        for bar in 48..56u32 {
            let (_, pattern) = slot_at(3, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Crash)),
                "breakdown bar {bar} has a crash"
            );
        }
        for bar in 96..112u32 {
            let (_, pattern) = slot_at(3, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Crash)),
                "bridge bar {bar} has a crash"
            );
        }

        // Drop endings: bars 47, 79 and 151 play a tom or snare fill.
        let tom_or_snare = [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom];
        for bar in [47u32, 79, 151] {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom or snare fill"
            );
            assert!(
                pattern
                    .iter()
                    .any(|step| { tom_or_snare.iter().any(|drum| step.is_hit(*drum)) }),
                "drop-ending bar {bar} has no tom or snare"
            );
        }

        // The final drop 120-151 layers all six lanes.
        for bar in 120..152u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "final drop bar {bar} leaves lane {device} silent"
                );
            }
        }
        let (final_slot, final_drums) = slot_at(3, 159);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn fast_acid_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[6];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em9 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp]);
        let cmaj7 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let g6 = chord_set(&[Pitch::G, Pitch::B, Pitch::D, Pitch::E]);
        let dsus4 = chord_set(&[Pitch::D, Pitch::G, Pitch::A]);
        let chord_sets = [em9, cmaj7, g6, dsus4];
        let progression = fast_acid_progression();
        assert_eq!(progression.len(), 160);
        assert_eq!(&progression[..4], &[0, 1, 2, 3]);
        for (bar, &chord) in progression.iter().enumerate().take(158) {
            assert_eq!(chord, bar % 4, "bar {bar} leaves the cycle");
        }
        assert_eq!(progression[158], 0, "bar 158 resolves to Em9");
        assert_eq!(progression[159], 0, "the final bar resolves to Em9");
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Fast Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        for (bar, &chord) in progression.iter().enumerate() {
            let expected = chord_sets[chord];
            for device in [4, 5, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            assert_eq!(
                placed(4, bar as u32),
                placed(5, bar as u32),
                "stabs and pad disagree at bar {bar}"
            );
            assert_eq!(
                placed(5, bar as u32),
                placed(6, bar as u32),
                "pad and organ disagree at bar {bar}"
            );
        }
        for (chord, set) in chord_sets.iter().enumerate() {
            assert!(
                progression
                    .iter()
                    .any(|&bar_chord| chord_sets[bar_chord] == *set),
                "chord {chord} is missing from the progression"
            );
        }
        for bar in 158..160u32 {
            for device in [4, 5, 6] {
                assert_eq!(
                    placed(device, bar),
                    Some(em9),
                    "device {device} bar {bar} must resolve to Em9"
                );
            }
        }
    }

    #[test]
    fn fast_acid_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[6];
        let end_tick = 160 * TICKS_PER_BAR;
        let check_points = |points: &[AutomationPoint], wrap: Option<u32>, what: &str| {
            assert!(!points.is_empty(), "{what} has no points");
            for point in points {
                assert!(point.value.is_finite(), "{what} has a non-finite value");
                assert!((0.0..=1.0).contains(&point.value), "{what} leaves 0..=1");
                match wrap {
                    Some(limit) => assert!(point.tick < limit, "{what} tick is past the bar"),
                    None => assert!(point.tick <= end_tick, "{what} tick is past the song"),
                }
            }
            assert!(
                points.windows(2).all(|pair| pair[0].tick <= pair[1].tick),
                "{what} points are not sorted"
            );
            if wrap.is_none() {
                assert_eq!(points[0].tick, 0, "{what} starts after the song opens");
                assert_eq!(
                    points[points.len() - 1].tick,
                    end_tick,
                    "{what} stops before the song ends"
                );
            }
        };
        let check_lane = |lane: &AutomationLane, owner: Option<usize>, what: &str| {
            assert!(lane.enabled, "{what} is disabled");
            assert!(lane.target.is_automatable(), "{what} is not automatable");
            assert_eq!(lane.target.device(), owner, "{what} has the wrong owner");
            check_points(&lane.points, None, what);
        };

        for lane in &demo.state.arrangement.rack_automation {
            check_lane(lane, None, &format!("rack lane {:?}", lane.target));
        }
        assert!(
            demo.state
                .arrangement
                .rack_automation
                .iter()
                .any(|lane| lane.target == AutomationTarget::Master),
            "the rack has a Master lane"
        );
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
            }
        }
        let range = |points: &[AutomationPoint]| {
            points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max)
                - points
                    .iter()
                    .map(|point| point.value)
                    .fold(f32::INFINITY, f32::min)
        };
        let master = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::Master)
            .expect("the rack has a Master lane");
        let master_min = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::INFINITY, f32::min);
        let master_max = master
            .points
            .iter()
            .map(|point| point.value)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            master_min >= 0.78 && master_max <= 0.96 && master_max - master_min <= 0.16,
            "Fast Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Fast Acid is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Fast Acid rack lane {target:?} is too narrow for the section sweeps"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Fast Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
            "the drum track carries no Volume lane"
        );
        for track in &demo.state.arrangement.tracks {
            for lane in &track.automation {
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move, not a gentle trim",
                        track.device
                    );
                }
            }
        }

        let mut envelope_count = 0;
        for device in &demo.state.devices {
            for entry in &device.clip_automation {
                let slot = usize::from(entry.slot);
                assert!(slot < TOTAL_PATTERNS, "clip envelope slot is out of range");
                assert!(
                    demo.state
                        .arrangement
                        .track(device.number)
                        .is_some_and(|track| track.placements.iter().any(|placement| {
                            placement.clip == ClipRef::Bank(PatternBank::id_of(slot))
                        })),
                    "{} clip envelope sits on an unused bank slot {slot}",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !targets.contains(&envelope.target),
                        "{} clip envelope target {:?} is shadowed by a song lane",
                        device.name,
                        envelope.target
                    );
                    check_points(
                        &envelope.points,
                        Some(TICKS_PER_BAR),
                        &format!("{} clip {:?}", device.name, envelope.target),
                    );
                    let span = range(&envelope.points);
                    if matches!(envelope.target, AutomationTarget::EffectKnob { .. }) {
                        assert!(
                            span >= 0.18,
                            "{} clip {:?} is a narrow trim, not an audible move",
                            device.name,
                            envelope.target
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Volume { .. }) {
                        assert!(
                            span <= 0.08,
                            "{} clip Volume envelope is too wide",
                            device.name
                        );
                    }
                    if matches!(envelope.target, AutomationTarget::Pan { .. }) {
                        assert!(
                            span <= 0.12,
                            "{} clip Pan envelope is too wide",
                            device.name
                        );
                    }
                }
            }
        }
        assert!(envelope_count >= 5, "Fast Acid has clip envelopes");
    }

    #[test]
    fn fast_acid_effects_are_on_and_fed() {
        let demo = &songs()[6];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "FAST ACID"), (1, "FAST COUNTER")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let drums = &devices[2].mix;
        assert_eq!(devices[2].name, "FAST DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert_eq!(drums.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drums.slots[1].routing), Routing::Insert);
        assert!(drums.slots[1].on && drums.sends[1] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the reverb");
        let stabs = &devices[3].mix;
        assert_eq!(devices[3].name, "TRANCE STABS");
        assert_eq!(stabs.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(stabs.slots[0].routing), Routing::Insert);
        assert!(stabs.slots[0].on && stabs.sends[0] > 0.0);
        assert_eq!(stabs.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(stabs.slots[1].routing), Routing::Insert);
        assert!(stabs.slots[1].on && stabs.sends[1] > 0.0);
        assert!(
            stabs.global_sends[0] > 0.0 && stabs.global_sends[1] > 0.0,
            "the stabs feed both rack sends"
        );
        let pad = &devices[4].mix;
        assert_eq!(devices[4].name, "TRANCE PAD");
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let organ = &devices[5].mix;
        assert_eq!(devices[5].name, "TRANCE ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        for device in devices {
            for (slot, effect) in device.mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        device.mix.sends[slot] > 0.0,
                        "{} slot {slot} is on but not fed",
                        device.name
                    );
                }
            }
        }

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(global.master > 0.0 && global.master < 1.0);
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[0] > 0.0),
            "a strip feeds the rack reverb"
        );
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );
    }

    #[test]
    fn fast_acid_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[6];
        let devices = &demo.state.devices;
        let stabs = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(stabs, "DIGI PLUCK");
        assert_eq!(devices[3].texzy.bank, "texzy");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: stabs.to_string(),
            },
            &[],
        ));
        let native =
            crate::texzy_patches::takka_voice("DIGI PLUCK").expect("a built-in TEXZY voice");
        assert_eq!(devices[3].texzy.algo, native.algorithm);
        let pad = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "PULSE PAD");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let organ = devices[5].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "SOFT ORGAN");
        assert_eq!(devices[5].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[5].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }
}
