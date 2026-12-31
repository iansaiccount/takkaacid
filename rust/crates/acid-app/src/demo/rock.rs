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
fn rock_line() -> (Pattern, Pattern) {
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
fn rock_drums() -> (Pattern, Pattern) {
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
fn rock_progression() -> Vec<usize> {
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
    fn rock_is_a_six_machine_rock_song_at_126_bpm() {
        let demo = &songs()[3];
        assert_eq!(demo.name, "Rock");
        assert_eq!(demo.state.bpm, 126.0);
        assert_eq!(demo.state.arrangement.end_bar(), 136);
        let seconds = 136.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 259.1).abs() < 0.2,
            "136 bars at 126 BPM is about 4:19, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "ROCK BASS", None, None),
            (DeviceKind::Fm, "RHYTHM GUITAR", None, Some("Elec.Guit")),
            (DeviceKind::Fm, "LEAD GUITAR", None, Some("Comp.Lead")),
            (DeviceKind::Drums, "ROCK DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "ROCK ORGAN", None, Some("WARM ORGAN")),
            (DeviceKind::Corgy, "ROCK KEYS", None, Some("SOLO PIANO")),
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
                "device {} keeps the straight rock feel",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy
                | DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Rock's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.46, 0.26, 0.42, 0.52, 0.4, 0.44]),
            "device 1 keeps the original Rock patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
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
    fn rock_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[3];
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
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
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
        let (main, fill) = rock_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Rock A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = rock_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[3];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Rock drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn rock_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[3];
        assert_eq!(demo.state.arrangement.end_bar(), 136);
        let mut covered = [0u32; 136];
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
                assert!(placement.end_bar() <= 136);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Rock uses linked bank placements");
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
            "every bar of the 136-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Rock uses linked bank placements");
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

        for bar in 0..136u32 {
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
            (24, 9),
            (32, 1),
            (48, 8),
            (64, 9),
            (72, 1),
            (88, 14),
            (104, 11),
            (112, 1),
            (128, 0),
        ] {
            assert_eq!(
                slot_at(4, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The guitar solo 88-103 plays the B1-B8 solo bank.
        for bar in 88..104u32 {
            let (slot, _) = slot_at(3, bar);
            assert!(
                slot >= 8,
                "lead guitar solo bar {bar} plays slot {slot}, not a solo slot"
            );
        }
        // The bridge 104-111 keeps the half-time drums.
        for bar in 105..111u32 {
            let (slot, _) = slot_at(4, bar);
            assert_eq!(
                slot, 11,
                "bridge bar {bar} plays slot {slot}, not the half-time bridge"
            );
        }
        // Section-end bars 7/23/31/47/63/71/87/103/111/127 end on a fill or crash slot.
        for bar in [7u32, 23, 31, 47, 63, 71, 87, 103, 111, 127] {
            let (slot, _) = slot_at(4, bar);
            assert!(
                matches!(slot, 10 | 12 | 13),
                "section-end bar {bar} plays slot {slot}, not a fill or crash"
            );
        }
        let (final_slot, final_drums) = slot_at(4, 135);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn rock_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[3];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em = chord_set(&[Pitch::E, Pitch::G, Pitch::B]);
        let g = chord_set(&[Pitch::G, Pitch::B, Pitch::D]);
        let c = chord_set(&[Pitch::C, Pitch::E, Pitch::G]);
        let d = chord_set(&[Pitch::D, Pitch::FSharp, Pitch::A]);
        let am = chord_set(&[Pitch::A, Pitch::C, Pitch::E]);
        let b7 = chord_set(&[Pitch::B, Pitch::DSharp, Pitch::FSharp, Pitch::A]);
        let chord_sets = [em, g, c, d, am, b7];
        let progression = rock_progression();
        assert_eq!(progression.len(), 136);
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Rock uses linked bank placements");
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
            for device in [2, 5, 6] {
                assert_eq!(
                    placed(device, bar as u32),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
        }
        for (start, end) in [
            (0usize, 8usize),
            (8, 24),
            (24, 32),
            (32, 48),
            (48, 64),
            (64, 72),
            (72, 88),
            (88, 104),
            (104, 112),
            (112, 128),
            (128, 136),
        ] {
            let mut seen: Vec<u16> = progression[start..end]
                .iter()
                .map(|&chord| chord_sets[chord])
                .collect();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(
                seen.len(),
                4,
                "section {start}..{end} must use all four of its chord sets"
            );
        }
        for device in [2, 5, 6] {
            assert_eq!(
                placed(device, 135),
                Some(em),
                "device {device} bar 135 must resolve to Em"
            );
        }
    }

    #[test]
    fn rock_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[3];
        let end_tick = 136 * TICKS_PER_BAR;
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
            "Rock's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                .unwrap_or_else(|| panic!("Rock is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Rock rack lane {target:?} is too narrow for the section sweeps"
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
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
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
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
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
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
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
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Rock is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 4 }),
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
        assert!(envelope_count >= 5, "Rock has clip envelopes");
    }

    #[test]
    fn rock_effects_are_on_and_fed() {
        let demo = &songs()[3];
        let devices = &demo.state.devices;
        let bass = &devices[0].mix;
        assert_eq!(devices[0].name, "ROCK BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert!(
            bass.global_sends[0] > 0.0 && bass.global_sends[1] > 0.0,
            "the bass feeds both rack sends"
        );
        let rhythm = &devices[1].mix;
        assert_eq!(devices[1].name, "RHYTHM GUITAR");
        assert_eq!(rhythm.slots[0].effect(), EffectKind::Drive);
        assert_eq!(
            Routing::from_index(rhythm.slots[0].routing),
            Routing::Insert
        );
        assert!(rhythm.slots[0].on && rhythm.sends[0] > 0.0);
        assert_eq!(rhythm.slots[1].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhythm.slots[1].routing),
            Routing::Insert
        );
        assert!(rhythm.slots[1].on && rhythm.sends[1] > 0.0);
        assert!(
            rhythm.global_sends[0] > 0.0 && rhythm.global_sends[1] > 0.0,
            "the rhythm guitar feeds both rack sends"
        );
        let lead = &devices[2].mix;
        assert_eq!(devices[2].name, "LEAD GUITAR");
        assert_eq!(lead.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(lead.slots[0].routing), Routing::Insert);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(
            lead.global_sends[0] > 0.0 && lead.global_sends[1] > 0.0,
            "the lead guitar feeds both rack sends"
        );
        let drums = &devices[3].mix;
        assert_eq!(devices[3].name, "ROCK DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let organ = &devices[4].mix;
        assert_eq!(devices[4].name, "ROCK ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        let keys = &devices[5].mix;
        assert_eq!(devices[5].name, "ROCK KEYS");
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(
            keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0,
            "the keys feed both rack sends"
        );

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
    fn rock_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[3];
        let devices = &demo.state.devices;
        let rhythm = devices[1].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(rhythm, "Elec.Guit");
        assert_eq!(devices[1].fm.bank, "vrc1a2");
        let rhythm_voice = crate::fm_banks::FmVoice {
            bank: devices[1].fm.bank.clone(),
            name: rhythm.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&rhythm_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&rhythm_voice), &[]);
        assert_eq!(identity, rhythm_voice);
        assert_eq!(devices[1].fm.algo, patch.algorithm);
        assert_eq!(devices[1].fm.algo, 13);
        let lead = devices[2].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(lead, "Comp.Lead");
        assert_eq!(devices[2].fm.bank, "vrc1a2");
        let lead_voice = crate::fm_banks::FmVoice {
            bank: devices[2].fm.bank.clone(),
            name: lead.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&lead_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&lead_voice), &[]);
        assert_eq!(identity, lead_voice);
        assert_eq!(devices[2].fm.algo, patch.algorithm);
        assert_eq!(devices[2].fm.algo, 5);
        let organ = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(organ, "WARM ORGAN");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        let keys = devices[5].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "SOLO PIANO");
        assert_eq!(devices[5].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[5].corgy.bank.clone(),
                name: keys.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }
}
