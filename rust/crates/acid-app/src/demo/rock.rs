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

/// The original Rock bass line and fill: eighths on the root and fifth with a slide into the downbeat.
pub(super) fn rock_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::B, 1, ""),
            (6, Pitch::E, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::B, 1, ""),
            (12, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 2, ""),
            (6, Pitch::E, 1, ""),
            (8, Pitch::B, 1, "a"),
            (10, Pitch::E, 1, ""),
            (12, Pitch::E, 1, "s"),
            (14, Pitch::E, 2, ""),
        ],
    );
    (main, fill)
}

/// The original Rock drum groove and turnaround: a backbeat, kick on one and the "and" of two, eighth hats, and a
/// tom-and-kick turnaround.
pub(super) fn rock_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 8], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8], &[]),
            (Drum::MidTom, &[12, 13], &[]),
            (Drum::LowTom, &[14], &[]),
        ],
    );
    (groove, turnaround)
}

/// Rock's per-bar chord progression, as chord indices: 0 Em, 1 G, 2 C, 3 D, 4 Am, 5 B7.
///
/// Intro 0-7 · Verse 1 8-23 · Pre-chorus 1 24-31 · Chorus 1 32-47 · Verse 2 48-63 · Pre-chorus 2 64-71 ·
/// Chorus 2 72-87 · Guitar solo 88-103 · Bridge 104-111 · Final chorus 112-127 · Outro 128-135. The outro ends
/// on Em so the final bar resolves to the tonic.
pub(super) fn rock_progression() -> Vec<usize> {
    let mut bars = Vec::with_capacity(136);
    for section in [
        &[0, 1, 2, 3, 0, 1, 2, 3][..],
        &[0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3][..],
        &[4, 2, 3, 5, 4, 2, 3, 5][..],
        &[1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2][..],
        &[0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3][..],
        &[4, 2, 3, 5, 4, 2, 3, 5][..],
        &[1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2][..],
        &[4, 0, 2, 3, 4, 0, 2, 3, 4, 0, 2, 3, 4, 0, 2, 3][..],
        &[4, 0, 2, 3, 4, 0, 2, 3][..],
        &[1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2, 1, 3, 0, 2][..],
        &[0, 1, 2, 3, 0, 1, 2, 0][..],
    ] {
        bars.extend_from_slice(section);
    }
    bars
}

/// Rock: a six-machine, 136-bar band at 126 BPM in E minor. A conventional rock arc — Intro, Verse,
/// Pre-chorus, Chorus, Verse, Pre-chorus, Chorus, Guitar solo, Bridge, Final chorus, Outro — with the
/// rhythm guitar, organ and keys changing chords together every bar.
pub(super) fn song() -> Demo {
    const BPM: f32 = 126.0;

    // ACID — ROCK BASS: the original square root/fifth line and fill stay in A1-A8; B1-B8 are a second
    // authored bass figure and its fill, transposed and pared back by `variations`.
    let (main, fill) = rock_line();
    let alt_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (3, Pitch::E, 1, ""),
            (6, Pitch::B, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::G, 1, "s"),
            (12, Pitch::E, 1, ""),
            (14, Pitch::B, 1, ""),
        ],
    );
    let alt_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, ""),
            (5, Pitch::E, 2, ""),
            (8, Pitch::B, 1, "a"),
            (11, Pitch::E, 1, "s"),
            (13, Pitch::E, 2, ""),
            (15, Pitch::B, 1, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(alt_main, alt_fill));

    // DRUMS — ROCK DRUMS: the original backbeat grooves stay in A1-A8; B1-B8 are verse ride,
    // pre-chorus build, crash/fill, half-time bridge, tom fill, snare roll, solo drive and ending crash.
    let (groove, turnaround) = rock_drums();
    let original_drums = drum_variations(groove, turnaround);
    let verse_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0]),
        ],
    );
    let prechorus_build = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[4, 8, 12, 14], &[12, 14]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
        ],
    );
    let crash_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0, 8], &[0]),
            (Drum::OpenHat, &[14], &[]),
            (Drum::HighTom, &[13, 15], &[]),
        ],
    );
    let half_time_bridge = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 10], &[0]),
            (Drum::Snare, &[8], &[8]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[]),
            (Drum::Ride, &[0, 4], &[0]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::ClosedHat, &[0, 2, 4], &[]),
            (Drum::HighTom, &[8, 10], &[]),
            (Drum::MidTom, &[11, 13], &[]),
            (Drum::LowTom, &[14, 15], &[]),
        ],
    );
    let snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (
                Drum::Snare,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
        ],
    );
    let solo_drive = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 8, 14], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0]),
            (Drum::OpenHat, &[14], &[14]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0, 8], &[0, 8]),
            (Drum::MidTom, &[14], &[]),
            (Drum::LowTom, &[15], &[]),
        ],
    );
    let mut drum_patterns = original_drums.to_vec();
    drum_patterns.extend([
        verse_ride,
        prechorus_build,
        crash_fill,
        half_time_bridge,
        tom_fill,
        snare_roll,
        solo_drive,
        ending_crash,
    ]);
    // Voicings for the six chords, each carrying exactly the chord's pitch classes.
    let em_low: &[(Pitch, i8)] = &[(Pitch::E, 2), (Pitch::G, 2), (Pitch::B, 2), (Pitch::E, 3)];
    let em_high: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let em_open: &[(Pitch, i8)] = &[(Pitch::E, 2), (Pitch::B, 2), (Pitch::G, 3)];
    let g_low: &[(Pitch, i8)] = &[(Pitch::G, 2), (Pitch::B, 2), (Pitch::D, 3), (Pitch::G, 3)];
    let g_high: &[(Pitch, i8)] = &[(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let g_open: &[(Pitch, i8)] = &[(Pitch::G, 2), (Pitch::D, 3), (Pitch::B, 3)];
    let c_low: &[(Pitch, i8)] = &[(Pitch::C, 2), (Pitch::E, 2), (Pitch::G, 2), (Pitch::C, 3)];
    let c_high: &[(Pitch, i8)] = &[(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3)];
    let c_open: &[(Pitch, i8)] = &[(Pitch::C, 2), (Pitch::G, 2), (Pitch::E, 3)];
    let d_low: &[(Pitch, i8)] = &[
        (Pitch::D, 2),
        (Pitch::FSharp, 2),
        (Pitch::A, 2),
        (Pitch::D, 3),
    ];
    let d_high: &[(Pitch, i8)] = &[(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)];
    let d_open: &[(Pitch, i8)] = &[(Pitch::D, 2), (Pitch::A, 2), (Pitch::FSharp, 3)];
    let am_low: &[(Pitch, i8)] = &[(Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 3), (Pitch::A, 3)];
    let am_high: &[(Pitch, i8)] = &[(Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)];
    let b7_low: &[(Pitch, i8)] = &[
        (Pitch::B, 2),
        (Pitch::DSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let b7_high: &[(Pitch, i8)] = &[
        (Pitch::B, 3),
        (Pitch::DSharp, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];

    // FM — RHYTHM GUITAR: chord strums and power-chord rhythms, three slots per verse/chorus chord and two
    // each for the pre-chorus Am and B7.
    let all_steps = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15][..];
    let even_steps = &[0, 2, 4, 6, 8, 10, 12, 14][..];
    let rhythm_patterns = vec![
        broken_chord(em_low, even_steps, 2, 98),
        stab_chords(em_high, &[0, 4, 8, 12], 2, 102),
        broken_chord(em_open, all_steps, 1, 92),
        stab_chords(g_low, &[0, 3, 6, 8, 11, 14], 2, 98),
        broken_chord(g_high, even_steps, 2, 96),
        broken_chord(g_open, all_steps, 1, 94),
        stab_chords(c_low, &[0, 4, 8, 12], 2, 100),
        broken_chord(c_high, even_steps, 2, 96),
        broken_chord(c_open, all_steps, 1, 92),
        stab_chords(d_low, &[0, 3, 6, 8, 11, 14], 2, 98),
        broken_chord(d_high, even_steps, 2, 96),
        broken_chord(d_open, all_steps, 1, 94),
        stab_chords(am_low, &[0, 4, 8, 12], 2, 100),
        broken_chord(am_high, even_steps, 2, 96),
        stab_chords(b7_low, &[0, 4, 8, 12], 2, 100),
        broken_chord(b7_high, even_steps, 2, 96),
    ];

    // FM — LEAD GUITAR: eight riffs and their octave readings, A1-A8 and B1-B8, carrying the melodies and
    // the solo.
    let lead_riffs = [
        note_bar(&[
            (0, Pitch::E, 3, 2, 108, true),
            (2, Pitch::G, 3, 2, 96, false),
            (4, Pitch::A, 3, 2, 100, false),
            (6, Pitch::B, 3, 2, 102, false),
            (8, Pitch::A, 3, 2, 98, false),
            (10, Pitch::G, 3, 2, 96, false),
            (12, Pitch::E, 3, 2, 104, true),
            (14, Pitch::D, 3, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 3, 1, 110, true),
            (1, Pitch::E, 3, 1, 92, false),
            (2, Pitch::G, 3, 2, 98, false),
            (4, Pitch::A, 3, 1, 94, false),
            (6, Pitch::B, 3, 2, 104, false),
            (8, Pitch::B, 3, 1, 100, true),
            (9, Pitch::A, 3, 1, 92, false),
            (10, Pitch::G, 3, 2, 96, false),
            (12, Pitch::E, 3, 2, 102, true),
            (14, Pitch::D, 3, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 3, 3, 108, true),
            (3, Pitch::A, 3, 2, 96, false),
            (6, Pitch::G, 3, 2, 98, false),
            (8, Pitch::E, 3, 3, 104, true),
            (11, Pitch::G, 3, 2, 94, false),
            (14, Pitch::A, 3, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 3, 2, 108, true),
            (2, Pitch::E, 3, 1, 94, false),
            (3, Pitch::G, 3, 1, 92, false),
            (6, Pitch::A, 3, 2, 98, false),
            (8, Pitch::B, 3, 2, 104, true),
            (10, Pitch::B, 3, 1, 96, false),
            (11, Pitch::A, 3, 1, 92, false),
            (14, Pitch::G, 3, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 4, 106, true),
            (4, Pitch::G, 2, 4, 96, false),
            (8, Pitch::B, 2, 4, 100, false),
            (12, Pitch::E, 3, 4, 104, true),
        ]),
        note_bar(&[
            (0, Pitch::E, 3, 2, 108, true),
            (2, Pitch::G, 3, 2, 96, false),
            (4, Pitch::B, 3, 2, 104, false),
            (8, Pitch::A, 3, 2, 98, true),
            (10, Pitch::G, 3, 2, 96, false),
            (12, Pitch::E, 3, 2, 102, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 3, 1, 110, true),
            (1, Pitch::E, 3, 1, 92, false),
            (3, Pitch::G, 3, 1, 94, false),
            (4, Pitch::A, 3, 1, 96, false),
            (6, Pitch::B, 3, 1, 100, false),
            (7, Pitch::A, 3, 1, 90, false),
            (8, Pitch::G, 3, 1, 98, true),
            (10, Pitch::E, 3, 1, 94, false),
            (12, Pitch::D, 3, 1, 102, true),
            (13, Pitch::E, 3, 1, 92, false),
            (14, Pitch::G, 3, 1, 94, false),
            (15, Pitch::A, 3, 1, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 3, 4, 110, true),
            (6, Pitch::A, 3, 2, 96, false),
            (12, Pitch::E, 3, 4, 104, true),
        ]),
    ];
    let mut lead_patterns = lead_riffs.to_vec();
    for riff in lead_riffs {
        lead_patterns.push(riff.transposed(12));
    }

    // JUNIOR — ROCK ORGAN: held pads, stabs and broken chords over the same six chord voicings.
    let organ_patterns = vec![
        held_chord(em_low, 88),
        stab_chords(em_low, &[0, 4, 8, 12], 2, 94),
        broken_chord(em_open, even_steps, 1, 86),
        held_chord(g_low, 88),
        stab_chords(g_low, &[0, 6, 8, 14], 2, 94),
        broken_chord(g_open, even_steps, 1, 86),
        held_chord(c_low, 88),
        stab_chords(c_low, &[0, 4, 8, 12], 2, 94),
        broken_chord(c_open, even_steps, 1, 86),
        held_chord(d_low, 88),
        stab_chords(d_low, &[0, 3, 6, 8, 11, 14], 2, 94),
        broken_chord(d_open, even_steps, 1, 86),
        held_chord(am_low, 88),
        stab_chords(am_low, &[0, 4, 8, 12], 2, 94),
        held_chord(b7_low, 88),
        stab_chords(b7_low, &[0, 4, 8, 12], 2, 94),
    ];

    // CORGY — ROCK KEYS: arpeggios, stabs and broken chords lifting the choruses.
    let keys_patterns = vec![
        arp_bar(em_low, 92),
        stab_chords(em_low, even_steps, 1, 94),
        broken_chord(em_low, all_steps, 1, 90),
        arp_bar(g_low, 92),
        stab_chords(g_low, even_steps, 1, 94),
        broken_chord(g_low, all_steps, 1, 90),
        arp_bar(c_low, 92),
        stab_chords(c_low, even_steps, 1, 94),
        broken_chord(c_low, all_steps, 1, 90),
        arp_bar(d_low, 92),
        stab_chords(d_low, even_steps, 1, 94),
        broken_chord(d_low, all_steps, 1, 90),
        arp_bar(am_low, 92),
        broken_chord(am_low, even_steps, 1, 90),
        arp_bar(b7_low, 92),
        broken_chord(b7_low, even_steps, 1, 90),
    ];

    // The three harmonic lanes share one per-bar slot map: slots 0-2 Em, 3-5 G, 6-8 C, 9-11 D,
    // 12-13 Am, 14-15 B7.
    let chord_groups: [&[usize]; 6] = [
        &[0, 1, 2],
        &[3, 4, 5],
        &[6, 7, 8],
        &[9, 10, 11],
        &[12, 13],
        &[14, 15],
    ];
    let mut seen = [0usize; 6];
    let mut harmonic_form = Vec::with_capacity(136);
    for chord in rock_progression() {
        let group = chord_groups[chord];
        harmonic_form.push(Some(group[seen[chord] % group.len()]));
        seen[chord] += 1;
    }
    let rhythm_form = harmonic_form.clone();
    let organ_form = harmonic_form.clone();
    let keys_form = harmonic_form;

    let mut acid_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 0, 2, 2, 0, 1, 3, 4][..],
        &[0, 2, 4, 4, 0, 1, 2, 3, 8, 9, 10, 10, 8, 9, 11, 5][..],
        &[4, 4, 8, 8, 9, 9, 12, 13][..],
        &[0, 2, 4, 6, 8, 9, 10, 11, 1, 3, 5, 7, 8, 10, 12, 14][..],
        &[0, 2, 4, 4, 0, 1, 3, 5, 8, 9, 10, 10, 11, 12, 14, 15][..],
        &[4, 4, 8, 9, 9, 10, 12, 13][..],
        &[1, 3, 5, 7, 8, 9, 10, 11, 0, 2, 4, 6, 8, 10, 12, 14][..],
        &[8, 9, 10, 11, 12, 13, 14, 15, 8, 9, 10, 11, 12, 13, 15, 6][..],
        &[8, 10, 12, 13, 9, 11, 14, 15][..],
        &[0, 2, 4, 6, 8, 9, 10, 11, 1, 3, 5, 7, 8, 10, 12, 14][..],
        &[0, 2, 4, 5, 6, 7, 1, 3][..],
    ] {
        acid_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut lead_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 1, 0, 2, 0, 1, 3, 4][..],
        &[0, 2, 1, 3, 4, 0, 2, 5, 0, 2, 1, 3, 4, 5, 6, 7][..],
        &[1, 3, 5, 7, 1, 3, 5, 7][..],
        &[8, 9, 10, 8, 9, 10, 11, 12, 8, 9, 10, 11, 12, 13, 14, 15][..],
        &[0, 2, 1, 3, 4, 0, 2, 5, 0, 2, 1, 3, 4, 5, 6, 7][..],
        &[1, 3, 5, 7, 1, 3, 5, 7][..],
        &[8, 9, 10, 8, 9, 10, 11, 12, 8, 9, 10, 11, 12, 13, 14, 15][..],
        &[
            15, 13, 12, 14, 15, 13, 12, 11, 14, 15, 12, 13, 14, 15, 13, 12,
        ][..],
        &[8, 9, 10, 11, 8, 9, 10, 11][..],
        &[8, 9, 10, 8, 9, 10, 11, 12, 8, 9, 10, 11, 12, 13, 14, 15][..],
        &[0, 1, 2, 3, 4, 5, 6, 7][..],
    ] {
        lead_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut drum_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 4, 2, 0, 1, 3, 5, 10][..],
        &[8, 8, 0, 4, 8, 0, 2, 1, 8, 8, 0, 4, 8, 0, 2, 12][..],
        &[9, 9, 8, 9, 9, 9, 8, 13][..],
        &[1, 0, 8, 4, 0, 2, 0, 8, 1, 0, 8, 4, 0, 2, 8, 10][..],
        &[8, 8, 0, 5, 8, 0, 2, 1, 8, 8, 0, 6, 8, 0, 7, 12][..],
        &[9, 9, 8, 9, 9, 9, 8, 13][..],
        &[1, 0, 8, 4, 0, 2, 0, 8, 1, 0, 8, 4, 0, 2, 8, 10][..],
        &[14, 14, 8, 14, 14, 0, 14, 14, 14, 14, 8, 14, 14, 0, 14, 12][..],
        &[11, 11, 11, 11, 11, 11, 11, 13][..],
        &[1, 0, 8, 4, 0, 2, 0, 8, 1, 0, 8, 4, 0, 2, 8, 12][..],
        &[0, 5, 6, 7, 0, 2, 8, 15][..],
    ] {
        drum_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &rhythm_form);
    place_form(&mut arrangement, 3, &lead_form);
    place_form(&mut arrangement, 4, &drum_form);
    place_form(&mut arrangement, 5, &organ_form);
    place_form(&mut arrangement, 6, &keys_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in lane order. Straight sixteenths on every machine.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "ROCK BASS",
        bank_of(&acid_patterns),
        0.44,
    );
    acid_device.knobs = patches::patch([patches::SQUARE, 0.5, 0.46, 0.26, 0.42, 0.52, 0.4, 0.44]);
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
            &[(0, 0.18), (24, 0.40), (48, 0.26), (72, 0.48)],
        )],
    }];

    let mut rhythm_device = saved_device(
        2,
        DeviceKind::Fm,
        "RHYTHM GUITAR",
        bank_of(&rhythm_patterns),
        0.34,
    );
    rhythm_device.fm.patch = Some("Elec.Guit".to_string());
    rhythm_device.fm.bank = "vrc1a2".to_string();
    // Elec.Guit is ALGO 14 (stored 0-based as 13); keep its native algorithm.
    rhythm_device.fm.algo = 13;
    let mut rhythm_mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.64, 0.14],
            [false, false],
        ),
        0.30,
        [0.32, 0.22],
    );
    rhythm_mix.slots[1] = effect_slot(
        EffectKind::Chorus,
        Routing::Insert,
        [0.28, 0.38, 0.62],
        [false, false],
    );
    rhythm_mix.sends[1] = 0.28;
    rhythm_device.mix = rhythm_mix;
    rhythm_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 2,
            },
            &[(0, 0.30), (24, 0.54), (48, 0.40), (72, 0.68)],
        )],
    }];

    let mut lead_device = saved_device(
        3,
        DeviceKind::Fm,
        "LEAD GUITAR",
        bank_of(&lead_patterns),
        0.30,
    );
    lead_device.fm.patch = Some("Comp.Lead".to_string());
    lead_device.fm.bank = "vrc1a2".to_string();
    // Comp.Lead is ALGO 6 (stored 0-based as 5); keep its native algorithm.
    lead_device.fm.algo = 5;
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.32, 0.66, 0.14],
            [false, false],
        ),
        0.30,
        [0.34, 0.28],
    );
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.14), (24, 0.36), (48, 0.24), (72, 0.46)],
        )],
    }];

    let mut drum_device = saved_device(
        4,
        DeviceKind::Drums,
        "ROCK DRUMS",
        bank_of(&drum_patterns),
        0.50,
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
            AutomationTarget::Pan { device: 4 },
            &[(0, 0.46), (24, 0.53), (48, 0.47), (72, 0.52)],
        )],
    }];

    let mut organ_device = saved_device(
        5,
        DeviceKind::Junior,
        "ROCK ORGAN",
        bank_of(&organ_patterns),
        0.28,
    );
    organ_device.junior.patch = Some("WARM ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.42, 0.64],
            [false, false],
        ),
        0.45,
        [0.46, 0.18],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.30), (24, 0.54), (48, 0.42), (72, 0.64)],
        )],
    }];

    let mut keys_device = saved_device(
        6,
        DeviceKind::Corgy,
        "ROCK KEYS",
        bank_of(&keys_patterns),
        0.34,
    );
    keys_device.corgy.patch = Some("SOLO PIANO".to_string());
    keys_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.26, 0.40, 0.62],
            [false, false],
        ),
        0.44,
        [0.42, 0.30],
    );
    keys_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.32), (24, 0.56), (48, 0.44), (72, 0.66)],
        )],
    }];

    for device in [
        &mut acid_device,
        &mut rhythm_device,
        &mut lead_device,
        &mut drum_device,
        &mut organ_device,
        &mut keys_device,
    ] {
        device.swing = 0.0;
    }

    // Song automation in absolute ticks: 96 per bar, 136 bars = 13056. The arc follows the sections —
    // guitar drive and chorus lift into each chorus, lead drive/delay bloom in the solo, organ/keys
    // chorus and sends widen the final chorus — with the rack reverb/delay sweeping across it.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.79),
                (t(8), 0.795),
                (t(24), 0.80),
                (t(32), 0.805),
                (t(48), 0.795),
                (t(64), 0.80),
                (t(72), 0.81),
                (t(88), 0.795),
                (t(104), 0.80),
                (t(112), 0.81),
                (t(128), 0.805),
                (t(136), 0.79),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.52),
                (t(32), 0.58),
                (t(48), 0.46),
                (t(64), 0.54),
                (t(72), 0.62),
                (t(88), 0.68),
                (t(104), 0.74),
                (t(112), 0.64),
                (t(128), 0.58),
                (t(136), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.56),
                (t(8), 0.54),
                (t(24), 0.50),
                (t(32), 0.44),
                (t(48), 0.54),
                (t(64), 0.48),
                (t(72), 0.42),
                (t(88), 0.36),
                (t(104), 0.32),
                (t(112), 0.40),
                (t(128), 0.48),
                (t(136), 0.56),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.36),
                (t(32), 0.44),
                (t(48), 0.28),
                (t(64), 0.40),
                (t(72), 0.48),
                (t(88), 0.60),
                (t(104), 0.52),
                (t(112), 0.46),
                (t(128), 0.34),
                (t(136), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.48),
                (t(8), 0.50),
                (t(24), 0.56),
                (t(32), 0.62),
                (t(48), 0.50),
                (t(64), 0.58),
                (t(72), 0.64),
                (t(88), 0.72),
                (t(104), 0.66),
                (t(112), 0.62),
                (t(128), 0.54),
                (t(136), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.26),
                (t(8), 0.32),
                (t(24), 0.38),
                (t(32), 0.50),
                (t(48), 0.40),
                (t(64), 0.42),
                (t(72), 0.56),
                (t(88), 0.46),
                (t(104), 0.38),
                (t(112), 0.62),
                (t(128), 0.52),
                (t(136), 0.32),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.30),
                (t(24), 0.34),
                (t(32), 0.42),
                (t(48), 0.32),
                (t(64), 0.34),
                (t(72), 0.46),
                (t(88), 0.38),
                (t(104), 0.34),
                (t(112), 0.50),
                (t(128), 0.42),
                (t(136), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.40),
                (t(48), 0.28),
                (t(64), 0.32),
                (t(72), 0.44),
                (t(88), 0.36),
                (t(104), 0.32),
                (t(112), 0.48),
                (t(128), 0.38),
                (t(136), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.48),
                (t(24), 0.52),
                (t(32), 0.60),
                (t(48), 0.48),
                (t(64), 0.52),
                (t(72), 0.64),
                (t(88), 0.54),
                (t(104), 0.50),
                (t(112), 0.68),
                (t(128), 0.58),
                (t(136), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.20),
                (t(24), 0.28),
                (t(32), 0.38),
                (t(48), 0.24),
                (t(64), 0.30),
                (t(72), 0.42),
                (t(88), 0.34),
                (t(104), 0.28),
                (t(112), 0.44),
                (t(128), 0.32),
                (t(136), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.10),
                (t(24), 0.16),
                (t(32), 0.24),
                (t(48), 0.14),
                (t(64), 0.18),
                (t(72), 0.28),
                (t(88), 0.22),
                (t(104), 0.16),
                (t(112), 0.30),
                (t(128), 0.20),
                (t(136), 0.08),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.42),
                (t(48), 0.30),
                (t(64), 0.34),
                (t(72), 0.46),
                (t(88), 0.44),
                (t(104), 0.36),
                (t(112), 0.48),
                (t(128), 0.38),
                (t(136), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.50),
                (t(8), 0.52),
                (t(24), 0.56),
                (t(32), 0.64),
                (t(48), 0.54),
                (t(64), 0.58),
                (t(72), 0.68),
                (t(88), 0.64),
                (t(104), 0.58),
                (t(112), 0.72),
                (t(128), 0.60),
                (t(136), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.20),
                (t(24), 0.24),
                (t(32), 0.40),
                (t(48), 0.26),
                (t(64), 0.30),
                (t(72), 0.44),
                (t(88), 0.38),
                (t(104), 0.30),
                (t(112), 0.48),
                (t(128), 0.36),
                (t(136), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.26),
                (t(32), 0.38),
                (t(48), 0.24),
                (t(64), 0.28),
                (t(72), 0.42),
                (t(88), 0.40),
                (t(104), 0.30),
                (t(112), 0.44),
                (t(128), 0.34),
                (t(136), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.12),
                (t(24), 0.18),
                (t(32), 0.28),
                (t(48), 0.16),
                (t(64), 0.20),
                (t(72), 0.32),
                (t(88), 0.30),
                (t(104), 0.22),
                (t(112), 0.34),
                (t(128), 0.24),
                (t(136), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.38),
                (t(48), 0.28),
                (t(64), 0.32),
                (t(72), 0.42),
                (t(88), 0.56),
                (t(104), 0.40),
                (t(112), 0.46),
                (t(128), 0.36),
                (t(136), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.50),
                (t(24), 0.54),
                (t(32), 0.62),
                (t(48), 0.52),
                (t(64), 0.56),
                (t(72), 0.64),
                (t(88), 0.72),
                (t(104), 0.62),
                (t(112), 0.66),
                (t(128), 0.58),
                (t(136), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.24),
                (t(32), 0.34),
                (t(48), 0.24),
                (t(64), 0.28),
                (t(72), 0.38),
                (t(88), 0.48),
                (t(104), 0.40),
                (t(112), 0.36),
                (t(128), 0.30),
                (t(136), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.12),
                (t(8), 0.14),
                (t(24), 0.20),
                (t(32), 0.30),
                (t(48), 0.18),
                (t(64), 0.22),
                (t(72), 0.34),
                (t(88), 0.52),
                (t(104), 0.38),
                (t(112), 0.32),
                (t(128), 0.24),
                (t(136), 0.12),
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
                (t(0), 0.36),
                (t(8), 0.38),
                (t(24), 0.42),
                (t(32), 0.48),
                (t(48), 0.40),
                (t(64), 0.44),
                (t(72), 0.50),
                (t(88), 0.58),
                (t(104), 0.48),
                (t(112), 0.52),
                (t(128), 0.46),
                (t(136), 0.36),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.34),
                (t(24), 0.38),
                (t(32), 0.44),
                (t(48), 0.36),
                (t(64), 0.40),
                (t(72), 0.46),
                (t(88), 0.54),
                (t(104), 0.44),
                (t(112), 0.48),
                (t(128), 0.42),
                (t(136), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.10),
                (t(8), 0.12),
                (t(24), 0.18),
                (t(32), 0.26),
                (t(48), 0.16),
                (t(64), 0.20),
                (t(72), 0.28),
                (t(88), 0.32),
                (t(104), 0.26),
                (t(112), 0.30),
                (t(128), 0.22),
                (t(136), 0.10),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.05),
                (t(24), 0.08),
                (t(32), 0.12),
                (t(48), 0.07),
                (t(64), 0.09),
                (t(72), 0.13),
                (t(88), 0.16),
                (t(104), 0.12),
                (t(112), 0.14),
                (t(128), 0.10),
                (t(136), 0.04),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.26),
                (t(8), 0.28),
                (t(24), 0.30),
                (t(32), 0.34),
                (t(48), 0.28),
                (t(64), 0.30),
                (t(72), 0.36),
                (t(88), 0.34),
                (t(104), 0.30),
                (t(112), 0.38),
                (t(128), 0.32),
                (t(136), 0.26),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.40),
                (t(48), 0.28),
                (t(64), 0.32),
                (t(72), 0.44),
                (t(88), 0.38),
                (t(104), 0.32),
                (t(112), 0.48),
                (t(128), 0.36),
                (t(136), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.18),
                (t(8), 0.20),
                (t(24), 0.28),
                (t(32), 0.38),
                (t(48), 0.26),
                (t(64), 0.30),
                (t(72), 0.42),
                (t(88), 0.40),
                (t(104), 0.46),
                (t(112), 0.44),
                (t(128), 0.34),
                (t(136), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.40),
                (t(48), 0.28),
                (t(64), 0.32),
                (t(72), 0.44),
                (t(88), 0.36),
                (t(104), 0.32),
                (t(112), 0.48),
                (t(128), 0.38),
                (t(136), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.24),
                (t(32), 0.34),
                (t(48), 0.24),
                (t(64), 0.28),
                (t(72), 0.38),
                (t(88), 0.34),
                (t(104), 0.40),
                (t(112), 0.40),
                (t(128), 0.32),
                (t(136), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.12),
                (t(24), 0.16),
                (t(32), 0.24),
                (t(48), 0.16),
                (t(64), 0.18),
                (t(72), 0.28),
                (t(88), 0.32),
                (t(104), 0.30),
                (t(112), 0.32),
                (t(128), 0.22),
                (t(136), 0.10),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.64, 0.44, 0.18],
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
            rhythm_device,
            lead_device,
            drum_device,
            organ_device,
            keys_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Rock",
        state,
    }
}
