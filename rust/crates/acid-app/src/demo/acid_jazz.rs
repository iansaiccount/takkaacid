use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedSlot, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Pattern};
use acid_core::pitch::Pitch;

/// The original Acid Jazz line and fill: a walking triplet square line that climbs to the second octave and a
/// sparser pickup reading.
pub(super) fn acid_jazz_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::EighthTriplet,
        &[
            (0, Pitch::A, 1, "a"),
            (1, Pitch::C, 2, ""),
            (2, Pitch::E, 2, ""),
            (3, Pitch::D, 2, "s"),
            (4, Pitch::C, 2, ""),
            (5, Pitch::A, 1, ""),
            (6, Pitch::G, 1, "a"),
            (7, Pitch::E, 1, ""),
            (8, Pitch::D, 1, ""),
            (9, Pitch::C, 1, "s"),
            (10, Pitch::A, 1, ""),
            (11, Pitch::G, 1, ""),
        ],
    );
    let fill = line(
        Grid::EighthTriplet,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::C, 2, ""),
            (3, Pitch::E, 2, "s"),
            (5, Pitch::D, 2, ""),
            (6, Pitch::C, 2, "a"),
            (8, Pitch::A, 1, ""),
            (9, Pitch::G, 1, "s"),
            (11, Pitch::E, 1, ""),
        ],
    );
    (main, fill)
}

/// The original Acid Jazz drum groove and turnaround: the ride carries the quarter — steps 0, 3, 6 and 9 — with the
/// snare comping late and the kick under the first and the turn into the second half. A hi-hat pedal on two and four,
/// the way a jazz drummer keeps time with the foot, and a brush of shaker through the triplets the line leaves.
pub(super) fn acid_jazz_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::EighthTriplet,
        &[
            (Drum::Kick, &[0, 7], &[0]),
            (Drum::Snare, &[2, 8], &[8]),
            (Drum::Ride, &[0, 3, 6, 9], &[0]),
            (Drum::ClosedHat, &[3, 9], &[]),
            (Drum::Shaker, &[1, 4, 5, 10], &[]),
        ],
    );
    let turnaround = bar(
        Grid::EighthTriplet,
        &[
            (Drum::Kick, &[0, 9], &[0]),
            (Drum::Snare, &[6, 8, 11], &[11]),
            (Drum::Ride, &[0, 3], &[]),
            (Drum::MidTom, &[10], &[]),
            (Drum::HighTom, &[11], &[]),
        ],
    );
    (groove, turnaround)
}

/// Acid Jazz's per-bar chord progression, as chord indices: 0 Am9, 1 D13, 2 Gmaj9, 3 Cmaj9, 4 Fmaj7, 5 Bm7b5,
/// 6 E7b9 and 7 Am9. The eight-bar form repeats through the 112-bar song, so the final bar resolves to Am9.
pub(super) fn acid_jazz_progression() -> Vec<usize> {
    (0..112usize).map(|bar| bar % 8).collect()
}

/// Acid Jazz: a six-machine, 112-bar jazz band at 140 BPM on the eighth-note triplet grid with the shuffle knob left
/// at zero, because the triplets are the swing. Intro, head, sax solo, piano solo, second head, breakdown, trade,
/// final head and outro over the eight-bar `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9` changes, with the
/// piano and vibes changing chords together every bar.
pub(super) fn song() -> Demo {
    const BPM: f32 = 140.0;
    const GRID: Grid = Grid::EighthTriplet;

    // ACID — JAZZ ACID: the original walking triplet line and fill stay in A1-A8; B1-B8 are a solo/comping answer pair
    // and its variations.
    let (main, fill) = acid_jazz_line();
    let answer_main = line(
        GRID,
        &[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::C, 3, ""),
            (2, Pitch::E, 3, ""),
            (4, Pitch::D, 3, "s"),
            (5, Pitch::C, 3, ""),
            (6, Pitch::A, 2, ""),
            (8, Pitch::G, 2, "a"),
            (9, Pitch::B, 2, ""),
            (10, Pitch::A, 2, "s"),
            (11, Pitch::E, 2, ""),
        ],
    );
    let answer_fill = line(
        GRID,
        &[
            (0, Pitch::E, 3, "a"),
            (2, Pitch::G, 3, ""),
            (3, Pitch::A, 3, "s"),
            (5, Pitch::C, 4, ""),
            (6, Pitch::B, 3, ""),
            (8, Pitch::A, 3, "a"),
            (9, Pitch::G, 3, ""),
            (10, Pitch::E, 3, "s"),
            (11, Pitch::D, 3, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(answer_main, answer_fill));

    // DRUMS — JAZZ DRUMS: the original ride/brush grooves stay in A1-A8; B1-B8 are a ride comping bar, a brush groove,
    // a snare comping bar, a brush break, a tom fill, a brush fill, a crash comp and the ending crash.
    let (groove, turnaround) = acid_jazz_drums();
    let original_drums = drum_variations(groove, turnaround);
    let ride_comping = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4, 10], &[10]),
            (
                Drum::Ride,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
                &[0, 3, 6, 9],
            ),
            (Drum::Shaker, &[5, 11], &[]),
        ],
    );
    let brush_groove = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[2, 5, 8, 11], &[8, 11]),
            (Drum::Ride, &[0, 3, 6, 9], &[0]),
            (Drum::Shaker, &[1, 2, 4, 5, 7, 8, 10, 11], &[4, 10]),
        ],
    );
    let snare_comping = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[1, 4, 7, 10], &[4, 10]),
            (Drum::Ride, &[0, 3, 6, 9], &[0, 6]),
            (Drum::ClosedHat, &[2, 8], &[]),
        ],
    );
    let brush_break = bar(
        GRID,
        &[
            (Drum::Snare, &[1, 4, 7, 10], &[4, 10]),
            (Drum::Ride, &[0, 3, 6, 9], &[0]),
            (Drum::Shaker, &[2, 5, 8, 11], &[2, 8]),
            (Drum::Rim, &[0, 6], &[]),
        ],
    );
    let tom_fill = bar(
        GRID,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[3], &[3]),
            (Drum::Ride, &[0], &[]),
            (Drum::HighTom, &[6, 7], &[6]),
            (Drum::MidTom, &[8, 9], &[8]),
            (Drum::LowTom, &[10, 11], &[11]),
        ],
    );
    let brush_fill = bar(
        GRID,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[2, 4, 6, 8, 10, 11], &[4, 8, 11]),
            (Drum::Shaker, &[1, 3, 5, 7, 9], &[1, 7]),
            (Drum::Ride, &[0, 6], &[]),
        ],
    );
    let crash_comp = bar(
        GRID,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[3, 9], &[3, 9]),
            (Drum::Crash, &[0, 6], &[0]),
            (Drum::Ride, &[1, 2, 4, 5, 7, 8, 10, 11], &[]),
        ],
    );
    let ending_crash = bar(
        GRID,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[3, 9], &[3, 9]),
            (Drum::Crash, &[0], &[0]),
            (Drum::Ride, &[1, 2, 4, 5, 7, 8, 10, 11], &[]),
            (Drum::LowTom, &[10], &[]),
            (Drum::MidTom, &[11], &[11]),
        ],
    );
    let mut drum_patterns = original_drums.to_vec();
    drum_patterns.extend([
        ride_comping,
        brush_groove,
        snare_comping,
        brush_break,
        tom_fill,
        brush_fill,
        crash_comp,
        ending_crash,
    ]);
    // Voicings for the eight-bar changes, each carrying exactly the bar's chord pitch classes. The piano sits around
    // middle C and the vibes an octave above; the turnaround Am9 is voiced differently from the opening Am9 so the
    // eight bank pairs are distinct.
    let piano_voicings: [&[(Pitch, i8)]; 8] = [
        &[
            (Pitch::A, 2),
            (Pitch::C, 3),
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
        ],
        &[
            (Pitch::D, 2),
            (Pitch::FSharp, 2),
            (Pitch::A, 2),
            (Pitch::C, 3),
            (Pitch::E, 3),
            (Pitch::B, 3),
        ],
        &[
            (Pitch::G, 2),
            (Pitch::B, 2),
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
        ],
        &[
            (Pitch::C, 3),
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
        ],
        &[(Pitch::F, 2), (Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 3)],
        &[(Pitch::B, 2), (Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 3)],
        &[
            (Pitch::E, 2),
            (Pitch::GSharp, 2),
            (Pitch::B, 2),
            (Pitch::D, 3),
            (Pitch::F, 3),
        ],
        &[
            (Pitch::A, 2),
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::C, 4),
        ],
    ];
    let vibes_voicings: [&[(Pitch, i8)]; 8] = [
        &[
            (Pitch::A, 3),
            (Pitch::C, 4),
            (Pitch::E, 4),
            (Pitch::G, 4),
            (Pitch::B, 4),
        ],
        &[
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::C, 4),
            (Pitch::E, 4),
            (Pitch::B, 4),
        ],
        &[
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
        ],
        &[
            (Pitch::C, 4),
            (Pitch::E, 4),
            (Pitch::G, 4),
            (Pitch::B, 4),
            (Pitch::D, 5),
        ],
        &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)],
        &[(Pitch::B, 3), (Pitch::D, 4), (Pitch::F, 4), (Pitch::A, 4)],
        &[
            (Pitch::E, 3),
            (Pitch::GSharp, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::F, 4),
        ],
        &[
            (Pitch::A, 3),
            (Pitch::E, 4),
            (Pitch::G, 4),
            (Pitch::B, 4),
            (Pitch::C, 5),
        ],
    ];

    // CORGY — JAZZ PIANO: each chord gets two slots (2c comping stabs, 2c+1 a broken-chord figure).
    let mut piano_patterns = vec![Pattern::empty_in(GRID); 16];
    for (chord, &voicing) in piano_voicings.iter().enumerate() {
        let comp = chord * 2;
        piano_patterns[comp] = chord_stabs_on(GRID, voicing, &[0, 3, 6, 9], 2, 96);
        piano_patterns[comp + 1] = broken_chord_on(
            GRID,
            voicing,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            1,
            90,
        );
    }

    // CORGY — VIBES: each chord gets two slots (2c a held colour chord, 2c+1 a broken figure).
    let mut vibes_patterns = vec![Pattern::empty_in(GRID); 16];
    for (chord, &voicing) in vibes_voicings.iter().enumerate() {
        let comp = chord * 2;
        vibes_patterns[comp] = held_chord_on(GRID, voicing, 88);
        vibes_patterns[comp + 1] = broken_chord_on(GRID, voicing, &[0, 2, 4, 6, 8, 10], 2, 94);
    }

    // CORGY — TENOR SAX: eight head figures in A1-A8 and eight solo/answer phrases in B1-B8.
    let sax_tables: [&[PlayedNote]; 16] = [
        &[
            (0, Pitch::A, 2, 2, 108, true),
            (2, Pitch::C, 3, 2, 96, false),
            (4, Pitch::E, 3, 2, 102, false),
            (6, Pitch::D, 3, 2, 98, false),
            (8, Pitch::C, 3, 2, 96, false),
            (10, Pitch::A, 2, 2, 100, false),
        ],
        &[
            (0, Pitch::E, 3, 2, 110, true),
            (2, Pitch::G, 3, 1, 92, false),
            (3, Pitch::A, 3, 2, 100, false),
            (6, Pitch::G, 3, 2, 98, false),
            (8, Pitch::E, 3, 2, 96, false),
            (10, Pitch::D, 3, 2, 94, false),
        ],
        &[
            (0, Pitch::G, 3, 1, 106, true),
            (1, Pitch::B, 3, 2, 96, false),
            (3, Pitch::A, 3, 1, 94, false),
            (4, Pitch::G, 3, 2, 100, false),
            (6, Pitch::E, 3, 2, 98, false),
            (8, Pitch::C, 3, 2, 96, false),
            (10, Pitch::A, 2, 2, 98, false),
        ],
        &[
            (0, Pitch::F, 3, 2, 104, true),
            (2, Pitch::A, 3, 2, 96, false),
            (4, Pitch::C, 4, 2, 100, false),
            (6, Pitch::A, 3, 1, 92, false),
            (7, Pitch::G, 3, 1, 90, false),
            (8, Pitch::F, 3, 2, 98, false),
            (10, Pitch::E, 3, 2, 96, false),
        ],
        &[
            (0, Pitch::B, 2, 2, 104, true),
            (2, Pitch::D, 3, 2, 96, false),
            (4, Pitch::F, 3, 2, 100, false),
            (6, Pitch::E, 3, 1, 92, false),
            (7, Pitch::D, 3, 1, 90, false),
            (8, Pitch::B, 2, 2, 98, false),
            (10, Pitch::A, 2, 2, 96, false),
        ],
        &[
            (0, Pitch::E, 3, 2, 108, true),
            (2, Pitch::D, 3, 1, 92, false),
            (3, Pitch::C, 3, 1, 90, false),
            (4, Pitch::B, 2, 2, 98, false),
            (6, Pitch::GSharp, 2, 2, 96, false),
            (8, Pitch::B, 2, 2, 100, false),
            (10, Pitch::E, 3, 2, 94, false),
        ],
        &[
            (0, Pitch::A, 2, 2, 106, true),
            (2, Pitch::B, 2, 1, 92, false),
            (3, Pitch::C, 3, 1, 94, false),
            (4, Pitch::E, 3, 2, 100, false),
            (6, Pitch::G, 3, 2, 98, false),
            (8, Pitch::E, 3, 2, 96, false),
            (10, Pitch::D, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::C, 3, 2, 102, true),
            (2, Pitch::E, 3, 2, 96, false),
            (4, Pitch::G, 3, 1, 92, false),
            (5, Pitch::E, 3, 1, 90, false),
            (6, Pitch::C, 3, 2, 98, false),
            (8, Pitch::A, 2, 2, 96, false),
            (10, Pitch::G, 2, 2, 94, false),
        ],
        &[
            (0, Pitch::A, 3, 1, 110, true),
            (1, Pitch::C, 4, 1, 96, false),
            (2, Pitch::E, 4, 2, 104, false),
            (4, Pitch::D, 4, 1, 96, false),
            (5, Pitch::C, 4, 1, 94, false),
            (6, Pitch::B, 3, 2, 98, false),
            (8, Pitch::G, 3, 1, 94, false),
            (9, Pitch::A, 3, 2, 100, false),
            (11, Pitch::E, 3, 1, 92, false),
        ],
        &[
            (0, Pitch::E, 4, 2, 108, true),
            (2, Pitch::D, 4, 1, 94, false),
            (3, Pitch::C, 4, 1, 92, false),
            (4, Pitch::B, 3, 2, 98, false),
            (6, Pitch::A, 3, 1, 94, false),
            (7, Pitch::G, 3, 1, 92, false),
            (8, Pitch::E, 3, 2, 96, false),
            (10, Pitch::D, 3, 2, 94, false),
        ],
        &[
            (0, Pitch::C, 4, 2, 106, true),
            (2, Pitch::B, 3, 1, 92, false),
            (3, Pitch::G, 3, 1, 90, false),
            (4, Pitch::E, 3, 2, 96, false),
            (6, Pitch::G, 3, 2, 98, false),
            (8, Pitch::A, 3, 1, 94, false),
            (9, Pitch::C, 4, 2, 100, false),
            (11, Pitch::A, 3, 1, 92, false),
        ],
        &[
            (0, Pitch::B, 3, 1, 106, true),
            (1, Pitch::D, 4, 2, 96, false),
            (3, Pitch::F, 4, 2, 100, false),
            (5, Pitch::E, 4, 1, 94, false),
            (6, Pitch::D, 4, 1, 92, false),
            (7, Pitch::B, 3, 1, 90, false),
            (8, Pitch::GSharp, 3, 2, 96, false),
            (10, Pitch::E, 3, 2, 94, false),
        ],
        &[
            (0, Pitch::A, 3, 2, 108, true),
            (2, Pitch::E, 4, 2, 98, false),
            (4, Pitch::C, 4, 1, 94, false),
            (5, Pitch::B, 3, 1, 92, false),
            (6, Pitch::A, 3, 2, 98, false),
            (8, Pitch::G, 3, 2, 94, false),
            (10, Pitch::E, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::G, 3, 1, 104, true),
            (1, Pitch::E, 3, 1, 92, false),
            (2, Pitch::C, 3, 2, 96, false),
            (4, Pitch::E, 3, 2, 98, false),
            (6, Pitch::G, 3, 1, 94, false),
            (7, Pitch::B, 3, 1, 92, false),
            (8, Pitch::A, 3, 2, 100, false),
            (10, Pitch::G, 3, 2, 94, false),
        ],
        &[
            (0, Pitch::D, 4, 2, 106, true),
            (2, Pitch::C, 4, 1, 94, false),
            (3, Pitch::A, 3, 1, 92, false),
            (4, Pitch::G, 3, 2, 96, false),
            (6, Pitch::E, 3, 2, 98, false),
            (8, Pitch::C, 3, 2, 94, false),
            (10, Pitch::A, 2, 2, 96, false),
        ],
        &[
            (0, Pitch::A, 3, 1, 112, true),
            (1, Pitch::G, 3, 1, 94, false),
            (2, Pitch::E, 3, 2, 100, false),
            (4, Pitch::D, 3, 1, 94, false),
            (5, Pitch::C, 3, 1, 92, false),
            (6, Pitch::B, 2, 2, 96, false),
            (8, Pitch::A, 2, 2, 98, false),
            (10, Pitch::E, 3, 2, 94, false),
        ],
    ];
    let sax_patterns: Vec<Pattern> = sax_tables
        .iter()
        .map(|table| note_bar_on(GRID, table))
        .collect();

    // CORGY — JAZZ BASS: two walking lines for each chord of the eight-bar form: root-fifth-root-third, and a
    // root-third-fifth-root-approach walk. Slots 0-7 are the first walk, slots 8-15 the second.
    let bass_chords: [[(Pitch, i8); 4]; 8] = [
        [(Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 2), (Pitch::G, 2)],
        [
            (Pitch::D, 2),
            (Pitch::FSharp, 2),
            (Pitch::A, 2),
            (Pitch::C, 3),
        ],
        [
            (Pitch::G, 2),
            (Pitch::B, 2),
            (Pitch::D, 2),
            (Pitch::FSharp, 2),
        ],
        [(Pitch::C, 2), (Pitch::E, 2), (Pitch::G, 2), (Pitch::B, 2)],
        [(Pitch::F, 2), (Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 3)],
        [(Pitch::B, 2), (Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 2)],
        [
            (Pitch::E, 2),
            (Pitch::GSharp, 2),
            (Pitch::B, 2),
            (Pitch::D, 3),
        ],
        [(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 3), (Pitch::G, 3)],
    ];
    let mut bass_patterns = vec![Pattern::empty_in(GRID); 16];
    for (
        chord,
        [
            (root_p, root_o),
            (third_p, third_o),
            (fifth_p, fifth_o),
            (approach_p, approach_o),
        ],
    ) in bass_chords.iter().enumerate()
    {
        bass_patterns[chord] = note_bar_on(
            GRID,
            &[
                (0, *root_p, *root_o, 3, 110, true),
                (3, *fifth_p, *fifth_o, 3, 94, false),
                (6, *root_p, *root_o + 1, 3, 100, false),
                (9, *third_p, *third_o, 3, 96, false),
            ],
        );
        bass_patterns[8 + chord] = note_bar_on(
            GRID,
            &[
                (0, *root_p, *root_o, 2, 108, true),
                (2, *third_p, *third_o, 2, 92, false),
                (4, *fifth_p, *fifth_o, 2, 96, false),
                (6, *root_p, *root_o + 1, 2, 100, false),
                (8, *approach_p, *approach_o, 2, 94, false),
                (10, *fifth_p, *fifth_o, 2, 92, false),
            ],
        );
    }

    // Harmonic lanes share one per-bar slot map: chord c's pair is slots 2c and 2c+1, alternating each cycle of the
    // eight-bar form. The bass shares the same chord order, slots 0-7 and 8-15 alternating.
    let progression = acid_jazz_progression();
    let mut harmonic_form = Vec::with_capacity(112);
    let mut bass_form = Vec::with_capacity(112);
    for (bar, &chord) in progression.iter().enumerate() {
        let variant = (bar / 8) % 2;
        harmonic_form.push(Some(chord * 2 + variant));
        bass_form.push(Some(if variant == 0 { chord } else { 8 + chord }));
    }
    let piano_form = harmonic_form.clone();
    let vibes_form = harmonic_form;

    // ACID form: intro, head, sax solo, piano solo, second head, breakdown, trade, final head and outro.
    let mut acid_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 0, 1, 0, 2, 0, 1, 12][..],
        &[0, 2, 4, 2, 0, 1, 4, 3, 0, 2, 4, 2, 8, 9, 10, 12][..],
        &[8, 9, 10, 8, 11, 9, 8, 10, 8, 9, 10, 8, 9, 10, 11, 14][..],
        &[0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 8, 9, 10, 15][..],
        &[0, 2, 4, 2, 0, 1, 4, 3, 8, 9, 10, 2, 0, 1, 4, 13][..],
        &[11, 0, 6, 0, 11, 7, 0, 12][..],
        &[8, 0, 9, 1, 10, 2, 11, 12][..],
        &[0, 2, 4, 2, 0, 1, 4, 3, 8, 9, 10, 8, 9, 11, 14, 15][..],
        &[0, 4, 0, 3, 1, 4, 0, 15][..],
    ] {
        acid_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    // SAX form: head figures through the heads, solo phrases through the sax solo and trade, comping answers around
    // the piano solo and breakdown.
    let mut sax_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 1, 2, 3, 0, 1, 2, 4][..],
        &[0, 2, 4, 6, 1, 3, 5, 7, 0, 2, 4, 6, 1, 3, 5, 8][..],
        &[8, 9, 10, 11, 8, 9, 10, 12, 8, 9, 11, 12, 8, 10, 12, 13][..],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 14][..],
        &[0, 2, 4, 6, 1, 3, 5, 7, 0, 2, 4, 6, 1, 3, 5, 15][..],
        &[0, 5, 1, 6, 2, 7, 0, 13][..],
        &[8, 9, 10, 11, 12, 13, 14, 15][..],
        &[0, 2, 4, 6, 1, 3, 5, 7, 0, 2, 4, 6, 1, 3, 5, 15][..],
        &[0, 1, 2, 3, 4, 5, 6, 15][..],
    ] {
        sax_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    // DRUMS form: the intro rides in, the breakdown 72-79 is brushes and a break, and every section ends on a fill or
    // crash; the final bar is the ending crash.
    let mut drum_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 4, 2, 0, 1, 5, 6, 12][..],
        &[8, 0, 2, 3, 9, 5, 2, 7, 8, 10, 2, 3, 9, 5, 10, 13][..],
        &[8, 8, 10, 8, 9, 9, 10, 9, 8, 8, 10, 8, 9, 10, 11, 12][..],
        &[9, 9, 8, 9, 10, 10, 8, 10, 9, 9, 8, 9, 10, 11, 10, 13][..],
        &[8, 4, 2, 0, 9, 5, 2, 7, 10, 10, 2, 0, 9, 5, 10, 14][..],
        &[11, 11, 9, 11, 11, 9, 11, 13][..],
        &[8, 10, 8, 10, 9, 10, 11, 12][..],
        &[8, 0, 2, 3, 9, 5, 2, 7, 8, 10, 2, 3, 9, 5, 10, 13][..],
        &[0, 5, 2, 5, 0, 6, 5, 15][..],
    ] {
        drum_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &piano_form);
    place_form(&mut arrangement, 3, &sax_form);
    place_form(&mut arrangement, 4, &bass_form);
    place_form(&mut arrangement, 5, &drum_form);
    place_form(&mut arrangement, 6, &vibes_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in lane order, on the triplet grid with the shuffle knob left at zero.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "JAZZ ACID",
        bank_of(&acid_patterns),
        0.44,
    );
    acid_device.knobs = patches::patch([patches::SQUARE, 0.5, 0.5, 0.45, 0.55, 0.7, 0.4, 0.46]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.62, 0.12],
            [false, false],
        ),
        0.30,
        [0.24, 0.14],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (24, 0.40), (48, 0.28), (72, 0.46)],
        )],
    }];

    let mut piano_device = saved_device(
        2,
        DeviceKind::Corgy,
        "JAZZ PIANO",
        bank_of(&piano_patterns),
        0.38,
    );
    piano_device.corgy.patch = Some("SOLO PIANO".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.42, 0.62],
            [false, false],
        ),
        0.45,
        [0.44, 0.24],
    );
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[(0, 0.20), (24, 0.44), (48, 0.30), (72, 0.52)],
        )],
    }];

    let mut sax_device = saved_device(
        3,
        DeviceKind::Corgy,
        "TENOR SAX",
        bank_of(&sax_patterns),
        0.34,
    );
    sax_device.corgy.patch = Some("TENOR SAX".to_string());
    sax_device.mix = strip_mix(SavedSlot::default(), 0.0, [0.42, 0.34]);
    sax_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.46), (24, 0.53), (48, 0.47), (72, 0.52)],
        )],
    }];

    let mut bass_device = saved_device(
        4,
        DeviceKind::Corgy,
        "JAZZ BASS",
        bank_of(&bass_patterns),
        0.38,
    );
    bass_device.corgy.patch = Some("FRETLESS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.58, 0.45],
            [true, false],
        ),
        0.30,
        [0.26, 0.16],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.34, 0.60, 0.14],
        [false, false],
    );
    bass_mix.sends[1] = 0.30;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 1,
            },
            &[(0, 0.18), (24, 0.42), (48, 0.28), (72, 0.50)],
        )],
    }];

    let mut drum_device = saved_device(
        5,
        DeviceKind::Drums,
        "JAZZ DRUMS",
        bank_of(&drum_patterns),
        0.46,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.56, 0.45],
            [true, false],
        ),
        1.0,
        [0.14, 0.06],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.32), (24, 0.56), (48, 0.40), (72, 0.64)],
        )],
    }];

    let mut vibes_device = saved_device(
        6,
        DeviceKind::Corgy,
        "VIBES",
        bank_of(&vibes_patterns),
        0.30,
    );
    vibes_device.corgy.patch = Some("VIBES".to_string());
    vibes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.44, 0.60],
            [false, false],
        ),
        0.45,
        [0.46, 0.26],
    );
    vibes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 6 },
            &[(0, 0.46), (24, 0.54), (48, 0.47), (72, 0.53)],
        )],
    }];

    for device in [
        &mut acid_device,
        &mut piano_device,
        &mut sax_device,
        &mut bass_device,
        &mut drum_device,
        &mut vibes_device,
    ] {
        device.swing = 0.0;
    }

    // Song automation in absolute ticks: 96 per bar, 112 bars = 10752. The arc follows the sections — comping and
    // solo effects, send swells, a gentle filter/drive opening on the acid, and rack reverb/delay sweeps — while the
    // Master carries a gentle full-length trim and the drums move through compressor and sends, never Volume.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    let arc = |values: [f32; 9]| -> Vec<(u32, f32)> {
        [0u32, 8, 24, 40, 56, 72, 88, 104, 112]
            .into_iter()
            .zip(values)
            .map(|(bar, value)| (t(bar), value))
            .collect()
    };
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &arc([0.80, 0.80, 0.81, 0.80, 0.80, 0.81, 0.80, 0.81, 0.80]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &arc([0.34, 0.38, 0.44, 0.48, 0.52, 0.58, 0.62, 0.66, 0.38]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &arc([0.58, 0.56, 0.52, 0.48, 0.44, 0.40, 0.36, 0.32, 0.56]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &arc([0.20, 0.22, 0.28, 0.34, 0.40, 0.48, 0.54, 0.58, 0.24]),
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &arc([0.44, 0.46, 0.50, 0.54, 0.58, 0.62, 0.66, 0.68, 0.48]),
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &arc([0.22, 0.26, 0.34, 0.42, 0.50, 0.44, 0.54, 0.64, 0.32]),
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &arc([0.24, 0.26, 0.30, 0.34, 0.38, 0.40, 0.44, 0.50, 0.28]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &arc([0.18, 0.20, 0.26, 0.32, 0.38, 0.34, 0.42, 0.50, 0.22]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &arc([0.14, 0.16, 0.22, 0.30, 0.36, 0.28, 0.34, 0.44, 0.18]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &arc([0.08, 0.10, 0.16, 0.22, 0.28, 0.18, 0.22, 0.32, 0.12]),
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &arc([0.28, 0.30, 0.36, 0.42, 0.46, 0.34, 0.40, 0.50, 0.28]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &arc([0.38, 0.40, 0.46, 0.50, 0.54, 0.44, 0.48, 0.60, 0.40]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &arc([0.16, 0.18, 0.24, 0.30, 0.36, 0.26, 0.30, 0.42, 0.20]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &arc([0.08, 0.10, 0.14, 0.20, 0.24, 0.14, 0.18, 0.28, 0.12]),
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &arc([0.14, 0.16, 0.24, 0.30, 0.36, 0.26, 0.32, 0.44, 0.18]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &arc([0.10, 0.12, 0.18, 0.24, 0.30, 0.20, 0.24, 0.36, 0.14]),
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &arc([0.26, 0.28, 0.34, 0.38, 0.42, 0.32, 0.36, 0.48, 0.28]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            &arc([0.16, 0.18, 0.24, 0.30, 0.36, 0.26, 0.30, 0.42, 0.20]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &arc([0.10, 0.12, 0.18, 0.24, 0.28, 0.20, 0.24, 0.34, 0.14]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &arc([0.04, 0.05, 0.08, 0.12, 0.16, 0.08, 0.10, 0.18, 0.06]),
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &arc([0.30, 0.32, 0.36, 0.40, 0.44, 0.36, 0.40, 0.52, 0.32]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &arc([0.38, 0.40, 0.44, 0.48, 0.52, 0.42, 0.46, 0.58, 0.40]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &arc([0.06, 0.08, 0.12, 0.16, 0.20, 0.14, 0.16, 0.26, 0.10]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &arc([0.02, 0.03, 0.05, 0.07, 0.09, 0.06, 0.07, 0.12, 0.04]),
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &arc([0.24, 0.26, 0.32, 0.38, 0.44, 0.34, 0.38, 0.50, 0.28]),
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &arc([0.30, 0.32, 0.38, 0.44, 0.50, 0.38, 0.42, 0.56, 0.34]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &arc([0.16, 0.18, 0.24, 0.30, 0.36, 0.26, 0.30, 0.42, 0.20]),
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &arc([0.08, 0.10, 0.16, 0.22, 0.26, 0.18, 0.20, 0.32, 0.12]),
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
            piano_device,
            sax_device,
            bass_device,
            drum_device,
            vibes_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Acid Jazz",
        state,
    }
}
