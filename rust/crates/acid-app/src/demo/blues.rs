use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, Mix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, Pattern};
use acid_core::pitch::Pitch;

/// The original Blues line and fill: a square-walking A blues figure and its pickup reading. A shuffle comes from the
/// clock, not the notes: the walk is on the eighths and SWING does the rest.
fn blues_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (4, Pitch::C, 2, ""),
            (6, Pitch::CSharp, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::DSharp, 2, ""),
            (12, Pitch::E, 2, ""),
            (14, Pitch::D, 2, ""),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::A, 1, "g"),
            (4, Pitch::C, 2, ""),
            (6, Pitch::CSharp, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::DSharp, 2, ""),
            (12, Pitch::E, 2, ""),
            (13, Pitch::E, 2, "g"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::D, 2, "s"),
        ],
    );
    (main, fill)
}

/// The original Blues drum groove and turnaround: a ride shuffle, kick on one and three, snare on two and four, and a
/// closed hat on the last sixteenth of each beat.
fn blues_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::ClosedHat, &[3, 7, 11, 15], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6], &[0]),
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::LowTom, &[13], &[]),
            (Drum::MidTom, &[14], &[]),
            (Drum::Crash, &[15], &[15]),
        ],
    );
    (groove, turnaround)
}

/// Blues: a six-machine, 96-bar blues band at 92 BPM with swing on every device, playing the 12-bar
/// `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7` changes eight times.
pub(super) fn song() -> Demo {
    const BPM: f32 = 92.0;
    const SWING: f32 = 0.35;

    // ACID — BLUES LEAD: the original square line and fill stay in A1-A8; B1-B8 are answers and solo slides.
    let (main, fill) = blues_line();
    let answer_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::E, 2, ""),
            (3, Pitch::G, 2, "s"),
            (4, Pitch::A, 2, ""),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::D, 3, ""),
            (11, Pitch::CSharp, 3, "s"),
            (12, Pitch::A, 2, ""),
            (14, Pitch::G, 2, ""),
            (15, Pitch::E, 2, "s"),
        ],
    );
    let answer_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::C, 3, ""),
            (4, Pitch::A, 2, ""),
            (6, Pitch::G, 2, "s"),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::G, 2, "g"),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::CSharp, 3, ""),
            (13, Pitch::D, 3, "g"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::A, 2, "s"),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(answer_main, answer_fill));

    // FM — HARMONICA: draw and comp licks in A1-A8; the full solo pair and trade answers in B1-B8.
    let draw_main = note_bar(&[
        (0, Pitch::A, 2, 2, 110, true),
        (2, Pitch::CSharp, 3, 1, 96, false),
        (3, Pitch::E, 3, 2, 100, false),
        (6, Pitch::G, 2, 2, 98, false),
        (8, Pitch::A, 2, 2, 110, true),
        (10, Pitch::G, 2, 1, 92, false),
        (11, Pitch::E, 2, 2, 96, false),
        (14, Pitch::CSharp, 3, 2, 98, false),
    ]);
    let draw_fill = note_bar(&[
        (0, Pitch::A, 2, 1, 112, true),
        (1, Pitch::C, 3, 1, 90, false),
        (2, Pitch::CSharp, 3, 2, 102, false),
        (4, Pitch::D, 3, 1, 94, false),
        (5, Pitch::DSharp, 3, 1, 92, false),
        (6, Pitch::E, 3, 2, 104, false),
        (8, Pitch::G, 3, 2, 100, true),
        (10, Pitch::E, 3, 1, 94, false),
        (11, Pitch::CSharp, 3, 2, 98, false),
        (13, Pitch::A, 2, 1, 90, false),
        (14, Pitch::G, 2, 2, 96, false),
    ]);
    let solo_main = note_bar(&[
        (0, Pitch::A, 2, 1, 114, true),
        (1, Pitch::C, 3, 1, 94, false),
        (2, Pitch::CSharp, 3, 2, 104, false),
        (4, Pitch::E, 3, 2, 108, false),
        (6, Pitch::G, 3, 1, 96, false),
        (7, Pitch::E, 3, 1, 92, false),
        (8, Pitch::A, 3, 2, 112, true),
        (10, Pitch::G, 3, 2, 100, false),
        (12, Pitch::E, 3, 1, 98, false),
        (13, Pitch::D, 3, 1, 94, false),
        (14, Pitch::CSharp, 3, 2, 102, false),
    ]);
    let solo_fill = note_bar(&[
        (0, Pitch::A, 3, 2, 112, true),
        (2, Pitch::G, 3, 1, 96, false),
        (3, Pitch::E, 3, 1, 94, false),
        (4, Pitch::CSharp, 3, 2, 102, false),
        (6, Pitch::D, 3, 1, 98, false),
        (7, Pitch::DSharp, 3, 1, 94, false),
        (8, Pitch::E, 3, 2, 110, true),
        (10, Pitch::G, 3, 2, 100, false),
        (12, Pitch::E, 3, 1, 96, false),
        (13, Pitch::CSharp, 3, 1, 94, false),
        (14, Pitch::A, 2, 2, 104, false),
    ]);
    let comp_main = note_bar(&[
        (0, Pitch::A, 2, 2, 100, true),
        (4, Pitch::E, 2, 2, 94, false),
        (8, Pitch::G, 2, 2, 96, false),
        (12, Pitch::CSharp, 3, 2, 98, false),
    ]);
    let comp_fill = note_bar(&[
        (0, Pitch::A, 2, 1, 102, true),
        (2, Pitch::G, 2, 1, 90, false),
        (4, Pitch::E, 2, 2, 94, false),
        (8, Pitch::CSharp, 3, 2, 96, false),
        (10, Pitch::A, 2, 1, 90, false),
        (12, Pitch::E, 2, 3, 92, false),
    ]);
    let trade_main = note_bar(&[
        (0, Pitch::E, 3, 2, 108, true),
        (3, Pitch::G, 3, 1, 94, false),
        (4, Pitch::A, 3, 2, 104, false),
        (8, Pitch::G, 3, 1, 96, false),
        (9, Pitch::E, 3, 1, 92, false),
        (10, Pitch::D, 3, 2, 98, false),
        (14, Pitch::CSharp, 3, 2, 96, false),
    ]);
    let trade_fill = note_bar(&[
        (0, Pitch::A, 3, 2, 110, true),
        (2, Pitch::CSharp, 4, 1, 94, false),
        (3, Pitch::E, 4, 2, 98, false),
        (6, Pitch::CSharp, 4, 1, 92, false),
        (7, Pitch::A, 3, 1, 90, false),
        (8, Pitch::G, 3, 2, 98, false),
        (12, Pitch::E, 3, 2, 96, false),
        (14, Pitch::D, 3, 2, 94, false),
    ]);
    let harmonica_patterns = vec![
        draw_main,
        draw_main.transposed(-12),
        draw_main.transposed(12),
        draw_fill,
        draw_fill.transposed(-12),
        draw_fill.transposed(12),
        comp_main,
        comp_fill,
        solo_main,
        solo_main.transposed(-12),
        solo_main.transposed(12),
        solo_fill,
        solo_fill.transposed(-12),
        solo_fill.transposed(12),
        trade_main,
        trade_fill,
    ];

    // FM — GUITAR: rhythm comping and strums in A1-A8, fills and lead/turnaround figures in B1-B8. Every slot
    // carries its chord's full pitch-class set, so the guitar follows the 12-bar changes with the organ.
    let a7_low: &[(Pitch, i8)] = &[
        (Pitch::A, 2),
        (Pitch::CSharp, 3),
        (Pitch::E, 3),
        (Pitch::G, 3),
    ];
    let a7_high: &[(Pitch, i8)] = &[
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::G, 4),
    ];
    let a7_open: &[(Pitch, i8)] = &[
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::CSharp, 4),
    ];
    let d9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let d9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::C, 3),
        (Pitch::E, 3),
        (Pitch::FSharp, 3),
    ];
    let d9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let e7_low: &[(Pitch, i8)] = &[
        (Pitch::E, 2),
        (Pitch::GSharp, 2),
        (Pitch::B, 2),
        (Pitch::D, 3),
    ];
    let e7_mid: &[(Pitch, i8)] = &[
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let e7_open: &[(Pitch, i8)] = &[
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::D, 3),
        (Pitch::GSharp, 3),
    ];
    let guitar_patterns = vec![
        held_chord(a7_low, 92),
        stab_chords(a7_low, &[0, 4, 8, 12], 2, 96),
        stab_chords(a7_high, &[0, 3, 6, 8, 10, 12, 14], 2, 98),
        broken_chord(a7_low, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 88),
        stab_chords(a7_open, &[0, 6, 8, 14], 2, 94),
        stab_chords(a7_low, &[0, 2, 4, 8, 10, 12], 1, 90),
        held_chord(d9_low, 94),
        stab_chords(d9_low, &[0, 4, 8, 12], 2, 96),
        stab_chords(d9_high, &[0, 6, 8, 14], 2, 98),
        broken_chord(d9_low, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 88),
        stab_chords(d9_open, &[0, 3, 6, 10, 12], 2, 94),
        stab_chords(d9_low, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 90),
        held_chord(e7_low, 94),
        stab_chords(e7_mid, &[0, 4, 8, 12], 2, 96),
        stab_chords(e7_open, &[0, 6, 8, 14], 2, 98),
        broken_chord(e7_mid, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 88),
    ];

    // CORGY — UPRIGHT BASS: walking lines, six readings each on the A7 and D9 roots and four on E7, so the
    // bass follows the changes with the guitar and organ.
    let a7_walks = [
        note_bar(&[
            (0, Pitch::A, 1, 4, 112, true),
            (4, Pitch::CSharp, 2, 4, 100, false),
            (8, Pitch::E, 2, 4, 104, false),
            (12, Pitch::G, 1, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 2, 114, true),
            (2, Pitch::A, 1, 2, 96, false),
            (4, Pitch::CSharp, 2, 2, 100, false),
            (6, Pitch::E, 2, 2, 102, false),
            (8, Pitch::A, 1, 2, 110, true),
            (10, Pitch::G, 1, 2, 96, false),
            (12, Pitch::E, 2, 2, 100, false),
            (14, Pitch::CSharp, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 1, 112, true),
            (2, Pitch::A, 1, 1, 92, false),
            (4, Pitch::CSharp, 2, 1, 98, false),
            (6, Pitch::E, 2, 1, 100, false),
            (8, Pitch::A, 1, 1, 110, true),
            (10, Pitch::G, 1, 1, 94, false),
            (12, Pitch::E, 2, 1, 98, false),
            (14, Pitch::CSharp, 2, 1, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 3, 112, true),
            (3, Pitch::CSharp, 2, 1, 96, false),
            (4, Pitch::E, 2, 2, 100, false),
            (6, Pitch::G, 2, 2, 98, false),
            (8, Pitch::A, 1, 4, 108, true),
            (12, Pitch::E, 2, 2, 98, false),
            (14, Pitch::G, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 2, 112, true),
            (2, Pitch::CSharp, 2, 2, 96, false),
            (4, Pitch::E, 2, 2, 100, false),
            (6, Pitch::G, 2, 2, 96, false),
            (8, Pitch::A, 1, 2, 110, true),
            (10, Pitch::E, 2, 2, 98, false),
            (12, Pitch::CSharp, 2, 2, 96, false),
            (14, Pitch::A, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 112, true),
            (4, Pitch::E, 2, 2, 100, false),
            (6, Pitch::G, 2, 2, 96, false),
            (8, Pitch::A, 1, 2, 108, true),
            (10, Pitch::CSharp, 2, 2, 98, false),
            (12, Pitch::E, 2, 4, 96, false),
        ]),
    ];
    let d9_walks = [
        note_bar(&[
            (0, Pitch::D, 2, 4, 112, true),
            (4, Pitch::FSharp, 2, 4, 100, false),
            (8, Pitch::A, 2, 4, 104, false),
            (12, Pitch::C, 3, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 114, true),
            (2, Pitch::D, 2, 2, 96, false),
            (4, Pitch::FSharp, 2, 2, 100, false),
            (6, Pitch::A, 2, 2, 102, false),
            (8, Pitch::D, 2, 2, 110, true),
            (10, Pitch::C, 3, 2, 96, false),
            (12, Pitch::A, 2, 2, 100, false),
            (14, Pitch::FSharp, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 1, 112, true),
            (2, Pitch::D, 2, 1, 92, false),
            (4, Pitch::FSharp, 2, 1, 98, false),
            (6, Pitch::A, 2, 1, 100, false),
            (8, Pitch::D, 2, 1, 110, true),
            (10, Pitch::C, 3, 1, 94, false),
            (12, Pitch::A, 2, 1, 98, false),
            (14, Pitch::FSharp, 2, 1, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 3, 112, true),
            (3, Pitch::FSharp, 2, 1, 96, false),
            (4, Pitch::A, 2, 2, 100, false),
            (6, Pitch::C, 3, 2, 98, false),
            (8, Pitch::D, 2, 4, 108, true),
            (12, Pitch::A, 2, 2, 98, false),
            (14, Pitch::C, 3, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 112, true),
            (2, Pitch::FSharp, 2, 2, 96, false),
            (4, Pitch::A, 2, 2, 100, false),
            (6, Pitch::C, 3, 2, 96, false),
            (8, Pitch::D, 2, 2, 110, true),
            (10, Pitch::A, 2, 2, 98, false),
            (12, Pitch::FSharp, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 4, 112, true),
            (4, Pitch::A, 2, 2, 100, false),
            (6, Pitch::C, 3, 2, 96, false),
            (8, Pitch::D, 2, 2, 108, true),
            (10, Pitch::FSharp, 2, 2, 98, false),
            (12, Pitch::E, 2, 4, 96, false),
        ]),
    ];
    let e7_walks = [
        note_bar(&[
            (0, Pitch::E, 2, 4, 112, true),
            (4, Pitch::GSharp, 2, 4, 100, false),
            (8, Pitch::B, 2, 4, 104, false),
            (12, Pitch::D, 3, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 2, 114, true),
            (2, Pitch::E, 2, 2, 96, false),
            (4, Pitch::GSharp, 2, 2, 100, false),
            (6, Pitch::B, 2, 2, 102, false),
            (8, Pitch::E, 2, 2, 110, true),
            (10, Pitch::D, 3, 2, 96, false),
            (12, Pitch::B, 2, 2, 100, false),
            (14, Pitch::GSharp, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 3, 112, true),
            (3, Pitch::GSharp, 2, 1, 96, false),
            (4, Pitch::B, 2, 2, 100, false),
            (6, Pitch::D, 3, 2, 98, false),
            (8, Pitch::E, 2, 4, 108, true),
            (12, Pitch::B, 2, 2, 98, false),
            (14, Pitch::D, 3, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 2, 112, true),
            (2, Pitch::GSharp, 2, 2, 96, false),
            (4, Pitch::B, 2, 2, 100, false),
            (6, Pitch::D, 3, 2, 96, false),
            (8, Pitch::E, 2, 2, 110, true),
            (10, Pitch::B, 2, 2, 98, false),
            (12, Pitch::GSharp, 2, 2, 96, false),
            (14, Pitch::E, 2, 2, 96, false),
        ]),
    ];
    let mut bass_patterns = Vec::new();
    bass_patterns.extend(a7_walks);
    bass_patterns.extend(d9_walks);
    bass_patterns.extend(e7_walks);

    // CEAZY — BLUES ORGAN: comping stabs and held pads over the same 12-bar changes, each slot carrying its
    // chord's full pitch-class set.
    let org_a7_low: &[(Pitch, i8)] = &[
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::G, 4),
    ];
    let org_a7_open: &[(Pitch, i8)] = &[
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::CSharp, 4),
    ];
    let org_a7_high: &[(Pitch, i8)] = &[
        (Pitch::A, 4),
        (Pitch::CSharp, 5),
        (Pitch::E, 5),
        (Pitch::G, 5),
    ];
    let org_d9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let org_d9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
        (Pitch::FSharp, 4),
    ];
    let org_d9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 5),
        (Pitch::FSharp, 5),
        (Pitch::A, 5),
        (Pitch::C, 6),
        (Pitch::E, 6),
    ];
    let org_e7_low: &[(Pitch, i8)] = &[
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let org_e7_mid: &[(Pitch, i8)] = &[
        (Pitch::E, 4),
        (Pitch::GSharp, 4),
        (Pitch::B, 4),
        (Pitch::D, 5),
    ];
    let org_e7_open: &[(Pitch, i8)] = &[
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::D, 3),
        (Pitch::GSharp, 3),
    ];
    let organ_patterns = vec![
        held_chord(org_a7_low, 92),
        stab_chords(org_a7_low, &[0, 4, 8, 12], 3, 94),
        stab_chords(org_a7_open, &[0, 6, 10, 14], 2, 98),
        held_chord(org_a7_high, 88),
        broken_chord(org_a7_low, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 86),
        stab_chords(org_a7_open, &[0, 2, 8, 10, 14], 2, 92),
        held_chord(org_d9_low, 92),
        stab_chords(org_d9_low, &[0, 4, 8, 12], 3, 94),
        stab_chords(org_d9_open, &[0, 6, 10, 14], 2, 96),
        held_chord(org_d9_high, 88),
        broken_chord(org_d9_low, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 86),
        stab_chords(org_d9_open, &[0, 2, 8, 10, 14], 2, 92),
        held_chord(org_e7_low, 92),
        stab_chords(org_e7_mid, &[0, 4, 8, 12], 3, 94),
        held_chord(org_e7_mid, 88),
        broken_chord(org_e7_open, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 86),
    ];

    // DRUMS — BLUES DRUMS: the original shuffle groove and turnaround in A1-A8; B1-B8 are the ride and brush
    // colours, shuffle, break, tom and crash fills, organ-break brush and the ending crash.
    let (groove, turnaround) = blues_drums();
    let ride_variation = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Kick, &[0, 4, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[15], &[]),
        ],
    );
    let brush_variation = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Shaker, &[2, 3, 6, 7, 10, 11, 14, 15], &[]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::Rim, &[10], &[]),
        ],
    );
    let shuffle = bar(
        Grid::Sixteenth,
        &[
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Kick, &[0, 6, 8, 14], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[3, 7, 11, 15], &[7, 15]),
        ],
    );
    let break_bar = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Rim, &[4, 12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0]),
            (Drum::Snare, &[4], &[]),
            (Drum::LowTom, &[10, 11], &[]),
            (Drum::MidTom, &[12, 13], &[12]),
            (Drum::HighTom, &[14, 15], &[15]),
        ],
    );
    let crash_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::LowTom, &[13], &[]),
            (Drum::MidTom, &[14], &[]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let organ_break_brush = bar(
        Grid::Sixteenth,
        &[
            (
                Drum::Shaker,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::Ride, &[0, 4, 8, 12], &[0]),
            (Drum::Rim, &[4, 12], &[]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Crash, &[0], &[0]),
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Ride, &[2, 6, 10, 14], &[2, 10]),
        ],
    );
    let mut drum_patterns = drum_variations(groove, turnaround).to_vec();
    drum_patterns.extend([
        ride_variation,
        brush_variation,
        shuffle,
        break_bar,
        tom_fill,
        crash_fill,
        organ_break_brush,
        ending_crash,
    ]);
    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in lane order. Every device swings 0.35 so the whole band shares the shuffle.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "BLUES LEAD",
        bank_of(&acid_patterns),
        0.47,
    );
    acid_device.knobs = patches::patch([patches::SQUARE, 0.5, 0.3, 0.34, 0.36, 0.6, 0.3, 0.47]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.28, 0.64, 0.12],
            [false, false],
        ),
        0.30,
        [0.22, 0.16],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.16), (4, 0.30), (8, 0.22), (12, 0.38)],
        )],
    }];

    let mut harmonica_device = saved_device(
        2,
        DeviceKind::Fm,
        "HARMONICA",
        bank_of(&harmonica_patterns),
        0.46,
    );
    harmonica_device.fm.patch = Some("Harmonica".to_string());
    harmonica_device.fm.bank = "vrc2b".to_string();
    // Harmonica is ALGO 3 (stored 0-based as 2); keep its native algorithm.
    harmonica_device.fm.algo = 2;
    harmonica_device.mix = Mix {
        global_sends: [0.42, 0.34],
        ..Mix::default()
    };
    harmonica_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 2 },
            &[(0, 0.46), (4, 0.52), (8, 0.47), (12, 0.53)],
        )],
    }];

    let mut guitar_device =
        saved_device(3, DeviceKind::Fm, "GUITAR", bank_of(&guitar_patterns), 0.40);
    guitar_device.fm.patch = Some("Elec.Guit".to_string());
    guitar_device.fm.bank = "vrc1a2".to_string();
    // Elec.Guit is ALGO 14 (stored 0-based as 13); keep its native algorithm.
    guitar_device.fm.algo = 13;
    guitar_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.32, 0.66, 0.14],
            [false, false],
        ),
        0.30,
        [0.30, 0.22],
    );
    guitar_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.16), (4, 0.38), (8, 0.24), (12, 0.40)],
        )],
    }];

    let mut bass_device = saved_device(
        4,
        DeviceKind::Corgy,
        "UPRIGHT BASS",
        bank_of(&bass_patterns),
        0.48,
    );
    bass_device.corgy.patch = Some("FRETLESS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.54, 0.56, 0.46],
            [true, false],
        ),
        0.55,
        [0.12, 0.06],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.24, 0.70, 0.12],
        [false, false],
    );
    bass_mix.sends[1] = 0.35;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 1,
            },
            &[(0, 0.20), (4, 0.36), (8, 0.28), (12, 0.40)],
        )],
    }];

    let mut drum_device = saved_device(
        5,
        DeviceKind::Drums,
        "BLUES DRUMS",
        bank_of(&drum_patterns),
        0.55,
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
            AutomationTarget::Pan { device: 5 },
            &[(0, 0.46), (4, 0.53), (8, 0.47), (12, 0.52)],
        )],
    }];

    let mut organ_device = saved_device(
        6,
        DeviceKind::Ceazy,
        "BLUES ORGAN",
        bank_of(&organ_patterns),
        0.34,
    );
    organ_device.ceazy.patch = Some("SOFT ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.46, 0.66],
            [false, false],
        ),
        0.45,
        [0.50, 0.0],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.34), (4, 0.56), (8, 0.44), (12, 0.62)],
        )],
    }];

    for device in [
        &mut acid_device,
        &mut harmonica_device,
        &mut guitar_device,
        &mut bass_device,
        &mut drum_device,
        &mut organ_device,
    ] {
        device.swing = SWING;
    }

    // The 96-bar form: eight 12-bar blues choruses. Intro 0-11, Head/Verse 12-23, Harmonica solo 24-35,
    // Guitar solo 36-47, Breakdown/organ feature 48-59, Harp-guitar trade 60-71, Final head 72-83,
    // Outro/turnaround 84-95. The guitar and organ follow A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 |
    // D9 | A7 | E7 every section, with the bass walking the same changes and bar 95 resolving on E7.
    let mut acid_form: Vec<Option<usize>> = Vec::new();
    for section in [
        [0, 0, 3, 3, 0, 4, 0, 0, 3, 3, 4, 7],
        [0, 4, 2, 6, 1, 5, 3, 7, 8, 12, 10, 14],
        [3, 7, 3, 7, 8, 12, 3, 7, 9, 13, 3, 11],
        [0, 4, 2, 6, 8, 12, 9, 13, 10, 14, 11, 15],
        [3, 3, 7, 7, 3, 3, 11, 11, 15, 15, 7, 7],
        [8, 12, 9, 13, 10, 14, 11, 15, 8, 12, 9, 13],
        [0, 4, 2, 6, 1, 5, 3, 7, 8, 12, 10, 14],
        [0, 4, 0, 4, 3, 7, 3, 7, 4, 5, 6, 7],
    ] {
        acid_form.extend(section.into_iter().map(Some));
    }

    let mut harmonica_form: Vec<Option<usize>> = Vec::new();
    for section in [
        [3, 7, 3, 7, 0, 4, 3, 7, 0, 4, 3, 7],
        [0, 4, 1, 5, 0, 4, 2, 6, 0, 4, 3, 7],
        [8, 9, 10, 11, 8, 9, 10, 11, 12, 13, 14, 15],
        [3, 7, 3, 7, 0, 4, 3, 7, 1, 5, 3, 7],
        [3, 7, 3, 7, 3, 7, 3, 7, 0, 4, 3, 7],
        [8, 0, 9, 1, 10, 2, 11, 3, 12, 4, 13, 5],
        [0, 4, 1, 5, 0, 4, 2, 6, 0, 4, 3, 7],
        [0, 4, 0, 4, 3, 7, 0, 4, 3, 7, 4, 7],
    ] {
        harmonica_form.extend(section.into_iter().map(Some));
    }

    // The 12-bar chord cycle: 0 = A7, 1 = D9, 2 = E7. Each section assigns its slots from the three chord
    // groups (0-5 A7, 6-11 D9, 12-15 E7) with a per-section rotation, so every slot is used and every bar's
    // pattern carries exactly that bar's chord pitch classes.
    let mut harmonic_form: Vec<Option<usize>> = Vec::new();
    for section in 0..8usize {
        let mut a7_seen = 0usize;
        let mut d9_seen = 0usize;
        let mut e7_seen = 0usize;
        for chord in [0, 1, 0, 0, 1, 1, 0, 0, 2, 1, 0, 2] {
            let slot = match chord {
                0 => {
                    let slot = (a7_seen + section) % 6;
                    a7_seen += 1;
                    slot
                }
                1 => {
                    let slot = 6 + (d9_seen + section) % 6;
                    d9_seen += 1;
                    slot
                }
                2 => {
                    let slot = 12 + (e7_seen + section) % 4;
                    e7_seen += 1;
                    slot
                }
                _ => unreachable!("the 12-bar blues has three chord degrees"),
            };
            harmonic_form.push(Some(slot));
        }
    }
    let guitar_form = harmonic_form.clone();
    let bass_form = harmonic_form.clone();
    let organ_form = harmonic_form;

    let mut drum_form: Vec<Option<usize>> = Vec::new();
    for section in [
        [0, 9, 0, 2, 10, 0, 9, 0, 0, 11, 5, 7],
        [1, 4, 0, 3, 8, 0, 10, 0, 1, 4, 8, 5],
        [0, 8, 0, 10, 9, 0, 8, 4, 0, 10, 8, 12],
        [1, 0, 8, 0, 10, 4, 0, 8, 9, 0, 10, 13],
        [14, 14, 9, 14, 14, 14, 9, 14, 14, 14, 9, 14],
        [1, 8, 0, 10, 4, 0, 8, 0, 10, 4, 0, 12],
        [0, 4, 1, 3, 8, 0, 10, 0, 4, 8, 0, 13],
        [0, 5, 6, 7, 0, 4, 0, 5, 6, 0, 7, 15],
    ] {
        drum_form.extend(section.into_iter().map(Some));
    }

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &harmonica_form);
    place_form(&mut arrangement, 3, &guitar_form);
    place_form(&mut arrangement, 4, &bass_form);
    place_form(&mut arrangement, 5, &drum_form);
    place_form(&mut arrangement, 6, &organ_form);

    // Song automation, in absolute ticks: 96 per bar and 96 bars = 9216. Every lane spans the whole song.
    // The band's arc is carried by effects — sends, guitar drive/tone, organ rotary, acid filter/drive, bass
    // compression and the rack reverb/delay sweeps across the solos and the breakdown — with a gentle Master trim.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.78),
                (t(12), 0.785),
                (t(24), 0.79),
                (t(36), 0.795),
                (t(48), 0.78),
                (t(60), 0.788),
                (t(72), 0.795),
                (t(84), 0.79),
                (t(96), 0.782),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.38),
                (t(12), 0.44),
                (t(24), 0.52),
                (t(36), 0.58),
                (t(48), 0.44),
                (t(60), 0.66),
                (t(72), 0.74),
                (t(84), 0.60),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.56),
                (t(12), 0.52),
                (t(24), 0.46),
                (t(36), 0.40),
                (t(48), 0.58),
                (t(60), 0.34),
                (t(72), 0.28),
                (t(84), 0.40),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.22),
                (t(12), 0.28),
                (t(24), 0.40),
                (t(36), 0.54),
                (t(48), 0.36),
                (t(60), 0.62),
                (t(72), 0.70),
                (t(84), 0.48),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.48),
                (t(12), 0.54),
                (t(24), 0.46),
                (t(36), 0.62),
                (t(48), 0.42),
                (t(60), 0.68),
                (t(72), 0.76),
                (t(84), 0.58),
                (t(96), 0.46),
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
                (t(0), 0.22),
                (t(12), 0.28),
                (t(24), 0.36),
                (t(36), 0.48),
                (t(48), 0.34),
                (t(60), 0.52),
                (t(72), 0.64),
                (t(84), 0.50),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.28),
                (t(12), 0.34),
                (t(24), 0.28),
                (t(36), 0.44),
                (t(48), 0.30),
                (t(60), 0.46),
                (t(72), 0.56),
                (t(84), 0.42),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(12), 0.24),
                (t(24), 0.30),
                (t(36), 0.44),
                (t(48), 0.26),
                (t(60), 0.46),
                (t(72), 0.56),
                (t(84), 0.38),
                (t(96), 0.22),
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
                (t(12), 0.50),
                (t(24), 0.46),
                (t(36), 0.60),
                (t(48), 0.42),
                (t(60), 0.62),
                (t(72), 0.68),
                (t(84), 0.54),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.16),
                (t(12), 0.22),
                (t(24), 0.30),
                (t(36), 0.42),
                (t(48), 0.26),
                (t(60), 0.48),
                (t(72), 0.58),
                (t(84), 0.40),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.12),
                (t(12), 0.18),
                (t(24), 0.24),
                (t(36), 0.36),
                (t(48), 0.20),
                (t(60), 0.40),
                (t(72), 0.50),
                (t(84), 0.32),
                (t(96), 0.14),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(12), 0.28),
                (t(24), 0.36),
                (t(36), 0.30),
                (t(48), 0.46),
                (t(60), 0.50),
                (t(72), 0.54),
                (t(84), 0.42),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.14),
                (t(12), 0.22),
                (t(24), 0.30),
                (t(36), 0.24),
                (t(48), 0.38),
                (t(60), 0.46),
                (t(72), 0.52),
                (t(84), 0.36),
                (t(96), 0.20),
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
                (t(0), 0.22),
                (t(12), 0.26),
                (t(24), 0.30),
                (t(36), 0.50),
                (t(48), 0.34),
                (t(60), 0.52),
                (t(72), 0.58),
                (t(84), 0.42),
                (t(96), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.44),
                (t(12), 0.48),
                (t(24), 0.50),
                (t(36), 0.64),
                (t(48), 0.46),
                (t(60), 0.66),
                (t(72), 0.70),
                (t(84), 0.56),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.18),
                (t(12), 0.24),
                (t(24), 0.30),
                (t(36), 0.44),
                (t(48), 0.28),
                (t(60), 0.50),
                (t(72), 0.56),
                (t(84), 0.38),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.12),
                (t(12), 0.18),
                (t(24), 0.24),
                (t(36), 0.38),
                (t(48), 0.20),
                (t(60), 0.42),
                (t(72), 0.48),
                (t(84), 0.30),
                (t(96), 0.14),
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
                (t(0), 0.34),
                (t(12), 0.38),
                (t(24), 0.42),
                (t(36), 0.48),
                (t(48), 0.40),
                (t(60), 0.52),
                (t(72), 0.58),
                (t(84), 0.46),
                (t(96), 0.36),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(12), 0.20),
                (t(24), 0.24),
                (t(36), 0.34),
                (t(48), 0.22),
                (t(60), 0.38),
                (t(72), 0.44),
                (t(84), 0.30),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.08),
                (t(12), 0.12),
                (t(24), 0.16),
                (t(36), 0.22),
                (t(48), 0.14),
                (t(60), 0.26),
                (t(72), 0.30),
                (t(84), 0.20),
                (t(96), 0.10),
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
                (t(0), 0.42),
                (t(12), 0.46),
                (t(24), 0.50),
                (t(36), 0.58),
                (t(48), 0.44),
                (t(60), 0.62),
                (t(72), 0.66),
                (t(84), 0.52),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(12), 0.42),
                (t(24), 0.46),
                (t(36), 0.54),
                (t(48), 0.36),
                (t(60), 0.56),
                (t(72), 0.60),
                (t(84), 0.48),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.10),
                (t(12), 0.14),
                (t(24), 0.18),
                (t(36), 0.26),
                (t(48), 0.20),
                (t(60), 0.32),
                (t(72), 0.38),
                (t(84), 0.26),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.06),
                (t(12), 0.08),
                (t(24), 0.10),
                (t(36), 0.14),
                (t(48), 0.10),
                (t(60), 0.16),
                (t(72), 0.18),
                (t(84), 0.12),
                (t(96), 0.06),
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
                (t(0), 0.24),
                (t(12), 0.32),
                (t(24), 0.40),
                (t(36), 0.34),
                (t(48), 0.56),
                (t(60), 0.48),
                (t(72), 0.60),
                (t(84), 0.42),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.20),
                (t(12), 0.26),
                (t(24), 0.34),
                (t(36), 0.30),
                (t(48), 0.52),
                (t(60), 0.46),
                (t(72), 0.56),
                (t(84), 0.38),
                (t(96), 0.24),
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
        eq_low: 0.56,
        eq_mid: 0.48,
        eq_high: 0.50,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            harmonica_device,
            guitar_device,
            bass_device,
            drum_device,
            organ_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Blues",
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
    fn blues_is_a_six_machine_blues_song_at_92_bpm() {
        let demo = &songs()[2];
        assert_eq!(demo.name, "Blues");
        assert_eq!(demo.state.bpm, 92.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 250.4).abs() < 0.2,
            "96 bars at 92 BPM is about 4:10, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "BLUES LEAD", None, None),
            (DeviceKind::Fm, "HARMONICA", None, Some("Harmonica")),
            (DeviceKind::Fm, "GUITAR", None, Some("Elec.Guit")),
            (DeviceKind::Corgy, "UPRIGHT BASS", None, Some("FRETLESS")),
            (DeviceKind::Drums, "BLUES DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "BLUES ORGAN", None, Some("SOFT ORGAN")),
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
                0.35,
                "device {} shares the band's 0.35 swing",
                index + 1
            );
            match kind {
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Fm => assert_eq!(device.fm.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Blues's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SQUARE, 0.5, 0.3, 0.34, 0.36, 0.6, 0.3, 0.47]),
            "device 1 keeps the original Blues patch"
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
    fn blues_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[2];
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
        let (main, fill) = blues_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Blues A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = blues_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Blues drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn blues_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[2];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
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
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Blues uses linked bank placements");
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
            "every bar of the 96-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Blues uses linked bank placements");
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

        for bar in 0..96u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each of the eight 12-bar choruses.
        for (bar, slot) in [
            (0u32, 0usize),
            (12, 1),
            (24, 0),
            (36, 1),
            (48, 14),
            (60, 1),
            (72, 0),
            (84, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 48-59 keeps the organ-break brush and brush colours.
        for bar in 48..60u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 9 | 14),
                "breakdown bar {bar} plays slot {slot}, not the organ-break brush"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
        }
        // The harmonica solo 24-35 plays the B1-B8 solo bank.
        for bar in 24..36u32 {
            let (slot, _) = slot_at(2, bar);
            assert!(
                slot >= 8,
                "harmonica solo bar {bar} plays slot {slot}, not a solo slot"
            );
        }
        // Section-end bars 35/47/59/71/83/95 end on a fill or crash slot 12-15.
        for bar in [35u32, 47, 59, 71, 83, 95] {
            let (slot, _) = slot_at(5, bar);
            assert!(
                (12..=15).contains(&slot),
                "section-end bar {bar} plays slot {slot}, not a fill or crash"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 95);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn blues_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[2];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let a7 = chord_set(&[Pitch::A, Pitch::CSharp, Pitch::E, Pitch::G]);
        let d9 = chord_set(&[Pitch::D, Pitch::FSharp, Pitch::A, Pitch::C, Pitch::E]);
        let e7 = chord_set(&[Pitch::E, Pitch::GSharp, Pitch::B, Pitch::D]);
        let progression = [a7, d9, a7, a7, d9, d9, a7, a7, e7, d9, a7, e7];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Blues uses linked bank placements");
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

        let mut seen = Vec::new();
        for bar in 0..96u32 {
            let expected = progression[bar as usize % progression.len()];
            for device in [3, 6] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![a7, d9, e7];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through A7, D9 and E7"
        );
        for device in [3, 6] {
            assert_eq!(
                placed(device, 95),
                Some(e7),
                "device {device} bar 95 must resolve to E7"
            );
        }
    }

    #[test]
    fn blues_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[2];
        let end_tick = 96 * TICKS_PER_BAR;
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
            "Blues's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                .unwrap_or_else(|| panic!("Blues is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "Blues rack lane {target:?} is too narrow for the solo and breakdown sweeps"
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
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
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
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Blues is missing lane {target:?}"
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
        assert!(envelope_count >= 5, "Blues has clip envelopes");
    }

    #[test]
    fn blues_effects_are_on_and_fed() {
        let demo = &songs()[2];
        let devices = &demo.state.devices;
        let acid = &devices[0].mix;
        assert_eq!(devices[0].name, "BLUES LEAD");
        assert_eq!(acid.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(acid.slots[0].routing), Routing::Insert);
        assert!(acid.slots[0].on && acid.sends[0] > 0.0);
        assert!(
            acid.global_sends[0] > 0.0 && acid.global_sends[1] > 0.0,
            "the acid feeds both rack sends"
        );
        let harmonica = &devices[1].mix;
        assert_eq!(devices[1].name, "HARMONICA");
        assert!(
            harmonica.global_sends[0] > 0.0 && harmonica.global_sends[1] > 0.0,
            "the harmonica feeds the reverb and delay sends"
        );
        let guitar = &devices[2].mix;
        assert_eq!(devices[2].name, "GUITAR");
        assert_eq!(guitar.slots[0].effect(), EffectKind::Drive);
        assert_eq!(
            Routing::from_index(guitar.slots[0].routing),
            Routing::Insert
        );
        assert!(guitar.slots[0].on && guitar.sends[0] > 0.0);
        assert!(
            guitar.global_sends[0] > 0.0 && guitar.global_sends[1] > 0.0,
            "the guitar feeds both rack sends"
        );
        let bass = &devices[3].mix;
        assert_eq!(devices[3].name, "UPRIGHT BASS");
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0 && bass.global_sends[0] > 0.0);
        let drums = &devices[4].mix;
        assert_eq!(devices[4].name, "BLUES DRUMS");
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);
        let organ = &devices[5].mix;
        assert_eq!(devices[5].name, "BLUES ORGAN");
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);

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
    fn blues_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[2];
        let devices = &demo.state.devices;
        let harmonica = devices[1].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(harmonica, "Harmonica");
        assert_eq!(devices[1].fm.bank, "vrc2b");
        let harmonica_voice = crate::fm_banks::FmVoice {
            bank: devices[1].fm.bank.clone(),
            name: harmonica.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&harmonica_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&harmonica_voice), &[]);
        assert_eq!(identity, harmonica_voice);
        assert_eq!(devices[1].fm.algo, patch.algorithm);
        assert_eq!(devices[1].fm.algo, 2);
        let guitar = devices[2].fm.patch.as_deref().expect("an FM patch");
        assert_eq!(guitar, "Elec.Guit");
        assert_eq!(devices[2].fm.bank, "vrc1a2");
        let guitar_voice = crate::fm_banks::FmVoice {
            bank: devices[2].fm.bank.clone(),
            name: guitar.to_string(),
        };
        assert!(crate::fm_banks::has_voice(&guitar_voice, &[]));
        let (identity, patch) = crate::fm_banks::resolve(Some(&guitar_voice), &[]);
        assert_eq!(identity, guitar_voice);
        assert_eq!(devices[2].fm.algo, patch.algorithm);
        assert_eq!(devices[2].fm.algo, 13);
        let bass = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(bass, "FRETLESS");
        assert_eq!(devices[3].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: bass.to_string(),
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
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }
}
