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
fn acid_jazz_line() -> (Pattern, Pattern) {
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
fn acid_jazz_drums() -> (Pattern, Pattern) {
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
fn acid_jazz_progression() -> Vec<usize> {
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
    fn acid_jazz_is_a_six_machine_jazz_song_at_140_bpm() {
        let demo = &songs()[5];
        assert_eq!(demo.name, "Acid Jazz");
        assert_eq!(demo.state.bpm, 140.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 192.0).abs() < 0.2,
            "112 bars at 140 BPM is about 3:12, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "JAZZ ACID", None, None),
            (DeviceKind::Corgy, "JAZZ PIANO", None, Some("SOLO PIANO")),
            (DeviceKind::Corgy, "TENOR SAX", None, Some("TENOR SAX")),
            (DeviceKind::Corgy, "JAZZ BASS", None, Some("FRETLESS")),
            (DeviceKind::Drums, "JAZZ DRUMS", Some("Acoustic"), None),
            (DeviceKind::Corgy, "VIBES", None, Some("VIBES")),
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
                "device {} leaves the shuffle knob at zero: the triplets are the swing",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Acid Jazz's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.5, 0.45, 0.55, 0.7, 0.4, 0.46]),
            "device 1 keeps the original Acid Jazz patch with A440 tuning"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is normalised to A440"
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
    fn acid_jazz_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[5];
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
                    Grid::EighthTriplet,
                    "{} slot {} is off the song's triplet grid",
                    device.name,
                    slot
                );
                assert_eq!(
                    pattern.len(),
                    12,
                    "{} slot {} is not a twelve-step triplet bar",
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
        let (main, fill) = acid_jazz_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Acid Jazz A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = acid_jazz_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Acid Jazz drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn acid_jazz_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[5];
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let mut covered = [0u32; 112];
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
                assert!(placement.end_bar() <= 112);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Acid Jazz uses linked bank placements");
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
            "every bar of the 112-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Acid Jazz uses linked bank placements");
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

        for bar in 0..112u32 {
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
            (8, 8),
            (24, 8),
            (40, 9),
            (56, 8),
            (72, 11),
            (80, 8),
            (88, 8),
            (104, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 72-79 is brushes and a break.
        for bar in 72..80u32 {
            let (slot, _) = slot_at(5, bar);
            assert!(
                matches!(slot, 9 | 11 | 13),
                "breakdown bar {bar} plays slot {slot}"
            );
        }
        // Section-end bars 7/23/39/55/71/79/87/103/111 end on a fill or crash.
        for bar in [7u32, 23, 39, 55, 71, 79, 87, 103, 111] {
            let (slot, _) = slot_at(5, bar);
            assert!(
                matches!(slot, 12..=15),
                "section-end bar {bar} plays slot {slot}, not a fill"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 111);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn acid_jazz_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[5];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let am9 = chord_set(&[Pitch::A, Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let d13 = chord_set(&[
            Pitch::D,
            Pitch::FSharp,
            Pitch::A,
            Pitch::C,
            Pitch::E,
            Pitch::B,
        ]);
        let gmaj9 = chord_set(&[Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp, Pitch::A]);
        let cmaj9 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let bm7b5 = chord_set(&[Pitch::B, Pitch::D, Pitch::F, Pitch::A]);
        let e7b9 = chord_set(&[Pitch::E, Pitch::GSharp, Pitch::B, Pitch::D, Pitch::F]);
        let chord_sets = [am9, d13, gmaj9, cmaj9, fmaj7, bm7b5, e7b9, am9];
        let progression = acid_jazz_progression();
        assert_eq!(progression.len(), 112);
        assert_eq!(&progression[..8], &[0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(progression[111], 7, "the final bar resolves to Am9");
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Acid Jazz uses linked bank placements");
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
            for device in [2, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            assert_eq!(
                placed(2, bar as u32),
                placed(6, bar as u32),
                "piano and vibes disagree at bar {bar}"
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
        for device in [2, 6] {
            assert_eq!(
                placed(device, 111),
                Some(am9),
                "device {device} bar 111 must resolve to Am9"
            );
        }
    }

    #[test]
    fn acid_jazz_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[5];
        let end_tick = 112 * TICKS_PER_BAR;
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
            "Acid Jazz's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                .unwrap_or_else(|| panic!("Acid Jazz is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Acid Jazz rack lane {target:?} is too narrow for the section sweeps"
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
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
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
                knob: 2,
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
                "Acid Jazz is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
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
        assert!(envelope_count >= 5, "Acid Jazz has clip envelopes");
    }

    #[test]
    fn acid_jazz_effects_are_on_and_fed() {
        let demo = &songs()[5];
        let devices = &demo.state.devices;
        let acid = &devices[0].mix;
        assert_eq!(devices[0].name, "JAZZ ACID");
        assert_eq!(acid.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(acid.slots[0].routing), Routing::Insert);
        assert!(acid.slots[0].on && acid.sends[0] > 0.0);
        assert!(
            acid.global_sends[0] > 0.0 && acid.global_sends[1] > 0.0,
            "the acid feeds both rack sends"
        );
        let piano = &devices[1].mix;
        assert_eq!(devices[1].name, "JAZZ PIANO");
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0,
            "the piano feeds both rack sends"
        );
        let sax = &devices[2].mix;
        assert_eq!(devices[2].name, "TENOR SAX");
        assert!(
            sax.global_sends[0] > 0.0 && sax.global_sends[1] > 0.0,
            "the sax feeds the rack reverb and delay"
        );
        let bass = &devices[3].mix;
        assert_eq!(devices[3].name, "JAZZ BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert!(
            bass.global_sends[0] > 0.0 && bass.global_sends[1] > 0.0,
            "the bass feeds both rack sends"
        );
        let drums = &devices[4].mix;
        assert_eq!(devices[4].name, "JAZZ DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let vibes = &devices[5].mix;
        assert_eq!(devices[5].name, "VIBES");
        assert_eq!(vibes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(vibes.slots[0].routing), Routing::Insert);
        assert!(vibes.slots[0].on && vibes.sends[0] > 0.0);
        assert!(
            vibes.global_sends[0] > 0.0 && vibes.global_sends[1] > 0.0,
            "the vibes feed both rack sends"
        );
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
    fn acid_jazz_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[5];
        let devices = &demo.state.devices;
        for (index, name) in [
            (1usize, "SOLO PIANO"),
            (2, "TENOR SAX"),
            (3, "FRETLESS"),
            (5, "VIBES"),
        ] {
            let patch = devices[index]
                .corgy
                .patch
                .as_deref()
                .expect("a Corgy patch");
            assert_eq!(patch, name);
            assert_eq!(devices[index].corgy.bank, "corgy");
            assert!(crate::corgy_banks::has_voice(
                &crate::corgy_banks::CorgyVoice {
                    bank: devices[index].corgy.bank.clone(),
                    name: patch.to_string(),
                },
                &[],
            ));
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }
}
