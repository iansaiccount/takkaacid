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
use acid_core::pattern::Grid;
use acid_core::pitch::Pitch;

/// Made to Love: a 112-bar upbeat Motown song at 124 BPM (about 3:37) in the spirit of Stevie Wonder's "I Was Made to
/// Love Her" — a bright, driving A-major arrangement with an energetic acoustic kit and tambourine/shaker, a four-to-the-
/// bar root–fifth–octave boogie bass on `PUNCH BASS`, bright piano comping and hook, syncopated clavinet, horn stabs and
/// string swells.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 124.0;

    // DRUMS — MOTOWN DRUMS: a bright, driving acoustic kit (`Acoustic`). Slots 0-7 are the original eight: intro, main
    // groove, verse, chorus, pre-chorus lift, break, fill and turnaround. Slots 8-15 are the chorus ride, driving build,
    // peak chorus, horn-break groove, build roll, peak fill, outro and the closing crash.
    let motown_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_main = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::OpenHat, &[6, 14], &[6, 14]),
        ],
    );
    let motown_verse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::OpenHat, &[7, 15], &[7, 15]),
        ],
    );
    let motown_chorus = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 7, 8, 12, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 11]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 8, 14], &[0, 8]),
            (Drum::Snare, &[12], &[12]),
            (Drum::Rim, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::LowConga, &[3, 11], &[3, 11]),
            (Drum::Clave, &[5, 13], &[13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[4, 12, 14]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6]),
            (Drum::Shaker, &[1, 3, 5, 7], &[3, 7]),
            (Drum::HighTom, &[12, 13], &[12, 13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::LowTom, &[15], &[15]),
        ],
    );
    let motown_turn = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 10, 12], &[0, 8, 12]),
            (Drum::Snare, &[4, 12, 14], &[4, 12, 14]),
            (Drum::Clap, &[4], &[4]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::HighTom, &[13], &[13]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::LowTom, &[15], &[15]),
            (Drum::OpenHat, &[7], &[7]),
        ],
    );
    let motown_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 11, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_push = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[0, 4, 8, 12],
            ),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 11, 15]),
            (Drum::OpenHat, &[6, 14], &[6, 14]),
        ],
    );
    let motown_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 7, 8, 11, 12, 14, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (
                Drum::Shaker,
                &[1, 3, 5, 7, 9, 11, 13, 15],
                &[1, 5, 9, 13, 15],
            ),
            (Drum::OpenHat, &[14], &[14]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_feature = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 15], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Rim, &[2, 6, 10, 14], &[6, 14]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::Clave, &[3, 7, 11, 15], &[7, 15]),
            (Drum::LowConga, &[10, 14], &[10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 14, 15], &[4, 12, 15]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 3, 5, 7]),
            (Drum::HighTom, &[13, 14, 15], &[13, 14, 15]),
            (Drum::MidTom, &[12], &[12]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_peak_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[4, 12, 13, 15]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::HighTom, &[13, 14], &[13, 14]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::LowTom, &[12], &[12]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let motown_outro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 4, 8, 10, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let motown_final = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Crash, &[0], &[0]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[14, 15], &[14, 15]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 4, 8, 12]),
        ],
    );
    let drum_patterns = vec![
        motown_intro,
        motown_main,
        motown_verse,
        motown_chorus,
        motown_lift,
        motown_break,
        motown_fill,
        motown_turn,
        motown_ride,
        motown_push,
        motown_peak,
        motown_feature,
        motown_build_roll,
        motown_peak_fill,
        motown_outro,
        motown_final,
    ];

    // JUNIOR — MOTOWN BASS: a driving four-to-the-bar Motown boogie in A major over the verse cycle
    // A | D | A | E | F#m | D | E | A and the brighter chorus cycle A | D | E | A | F#m | D | E | A. Every pattern
    // walks eighths with on-beat root–fifth–octave accents and a chromatic or scale passing pickup into the next bar.
    // Slots 0-7 are the verse readings, slots 8-15 the chorus readings and the final A resolve on slot 15.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_patterns = vec![
        // 0 — A verse boogie with a chromatic G pickup under the root.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::E, 2, ""),
            (12, Pitch::A, 2, "a"),
            (13, Pitch::G, 2, ""),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 1 — D verse boogie with an E passing pickup.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 2, ""),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::D, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 2 — A verse answer climbing to the third.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::B, 2, ""),
            (15, Pitch::CSharp, 3, "s"),
        ]),
        // 3 — E verse boogie with a chromatic D# pickup into E.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 2, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::B, 2, ""),
            (12, Pitch::E, 2, "a"),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::E, 2, "s"),
        ]),
        // 4 — F#m verse boogie with an E pickup.
        bass(&[
            (0, Pitch::FSharp, 2, "a"),
            (2, Pitch::FSharp, 2, ""),
            (4, Pitch::CSharp, 3, "a"),
            (6, Pitch::FSharp, 2, ""),
            (8, Pitch::FSharp, 3, "a"),
            (10, Pitch::CSharp, 3, ""),
            (12, Pitch::FSharp, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::FSharp, 2, "s"),
        ]),
        // 5 — D verse boogie climbing to A and a chromatic G pickup.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 3, ""),
            (8, Pitch::A, 3, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 6 — E verse boogie climbing to the octave.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 3, ""),
            (8, Pitch::B, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 2, "a"),
            (14, Pitch::FSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 7 — A verse turnaround with a chromatic G pickup.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::A, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 8 — A chorus push with a sixteenth pickup.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::A, 2, ""),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 3, "a"),
            (6, Pitch::E, 2, ""),
            (8, Pitch::A, 2, "a"),
            (10, Pitch::CSharp, 3, ""),
            (12, Pitch::A, 3, "a"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 9 — D chorus boogie.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::D, 3, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::CSharp, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 10 — E chorus boogie with a chromatic D# pickup.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::B, 2, ""),
            (4, Pitch::E, 3, "a"),
            (6, Pitch::B, 2, ""),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 2, "a"),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::E, 2, "s"),
        ]),
        // 11 — A chorus walking boogie.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::B, 2, ""),
            (4, Pitch::CSharp, 3, "a"),
            (6, Pitch::D, 3, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 12 — F#m chorus boogie.
        bass(&[
            (0, Pitch::FSharp, 2, "a"),
            (2, Pitch::CSharp, 3, ""),
            (4, Pitch::FSharp, 3, "a"),
            (6, Pitch::CSharp, 3, ""),
            (8, Pitch::FSharp, 2, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::CSharp, 3, "a"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::FSharp, 2, "s"),
        ]),
        // 13 — D chorus swell with a chromatic G pickup to A.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 3, ""),
            (4, Pitch::A, 2, "a"),
            (6, Pitch::D, 2, ""),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::D, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
        // 14 — E build boogie climbing into the final chorus.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (4, Pitch::B, 2, "a"),
            (6, Pitch::E, 3, ""),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::E, 3, ""),
            (12, Pitch::B, 3, "a"),
            (14, Pitch::DSharp, 3, ""),
            (15, Pitch::E, 3, "s"),
        ]),
        // 15 — the final A resolve: the last note lands on the tonic.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::E, 3, "a"),
            (10, Pitch::A, 3, ""),
            (12, Pitch::E, 2, "a"),
            (14, Pitch::GSharp, 2, ""),
            (15, Pitch::A, 2, "s"),
        ]),
    ];

    // CORGY — MOTOWN: bright piano comping, stabs and hook over A | D | A | E | F#m | D | E | A (verse) and
    // A | D | E | A | F#m | D | E | A (chorus). Slots 0-7 are the verse figures; slots 8-15 the chorus figures and the
    // final held A major chord.
    let piano_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let piano_d = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let piano_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::E, 4),
    ];
    let piano_fsm = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::FSharp, 4),
    ];
    let piano_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
        (Pitch::E, 5),
    ];
    let piano_hook_a = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 4, "a"),
            (2, Pitch::CSharp, 4, ""),
            (4, Pitch::E, 4, "a"),
            (6, Pitch::CSharp, 4, ""),
            (8, Pitch::A, 4, "a"),
            (10, Pitch::B, 4, ""),
            (12, Pitch::CSharp, 5, "a"),
            (14, Pitch::A, 4, ""),
        ],
    )
    .notes_from_steps();
    let piano_chorus_hook = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 4, "a"),
            (1, Pitch::E, 4, ""),
            (2, Pitch::CSharp, 4, ""),
            (4, Pitch::A, 4, "a"),
            (6, Pitch::E, 4, ""),
            (8, Pitch::A, 5, "a"),
            (10, Pitch::GSharp, 4, ""),
            (12, Pitch::E, 4, "a"),
            (14, Pitch::CSharp, 5, ""),
        ],
    )
    .notes_from_steps();
    let piano_e_hook = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 4, "a"),
            (2, Pitch::GSharp, 4, ""),
            (4, Pitch::B, 4, "a"),
            (6, Pitch::GSharp, 4, ""),
            (8, Pitch::E, 5, "a"),
            (10, Pitch::B, 4, ""),
            (12, Pitch::GSharp, 4, "a"),
            (14, Pitch::E, 4, ""),
        ],
    )
    .notes_from_steps();
    let piano_patterns = vec![
        // 0 — A verse broken chord.
        broken_chord(&piano_a, &[0, 1, 2, 3, 4, 6, 8, 10, 12, 14], 1, 104),
        // 1 — D verse comping stabs.
        stab_chords(&piano_d, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 2 — A verse syncopated comping.
        stab_chords(&piano_a, &[0, 3, 4, 6, 8, 10, 11, 14], 2, 104),
        // 3 — E verse broken chord.
        broken_chord(&piano_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 4 — F#m verse stabs.
        stab_chords(&piano_fsm, &[0, 1, 4, 6, 8, 10, 12, 14], 1, 102),
        // 5 — D verse flowing broken chord.
        broken_chord(&piano_d, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14], 1, 104),
        // 6 — E verse stabs.
        stab_chords(&piano_e, &[0, 2, 3, 6, 8, 10, 12, 14], 2, 104),
        // 7 — A verse hook.
        piano_hook_a,
        // 8 — A chorus hook.
        piano_chorus_hook,
        // 9 — D chorus flowing broken chord.
        broken_chord(&piano_d, &[0, 1, 2, 3, 6, 8, 10, 12, 14], 1, 106),
        // 10 — E chorus stabs.
        stab_chords(&piano_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 106),
        // 11 — A chorus comping.
        stab_chords(&piano_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 12 — F#m chorus broken chord.
        broken_chord(&piano_fsm, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 13 — D chorus stabs.
        stab_chords(&piano_d, &[0, 1, 4, 6, 8, 11, 12, 14], 2, 106),
        // 14 — E chorus hook.
        piano_e_hook,
        // 15 — the final A major chord held across the bar.
        held_chord(&piano_a_final, 108),
    ];

    // CEAZY — MOTOWN CLAV: bright syncopated clavinet comping over the same A-major cycles. Slots 0-7 are the verse
    // figures; slots 8-15 the chorus pushes and the final held A chord.
    let clav_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    let clav_d = [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)];
    let clav_e = [(Pitch::E, 3), (Pitch::GSharp, 3), (Pitch::B, 3)];
    let clav_fsm = [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)];
    let clav_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let clav_patterns = vec![
        // 0 — A verse comping.
        stab_chords(&clav_a, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 1 — D verse syncopated comping.
        stab_chords(&clav_d, &[0, 1, 3, 4, 7, 8, 10, 12, 14, 15], 1, 104),
        // 2 — A verse answer.
        stab_chords(&clav_a, &[0, 3, 6, 8, 10, 11, 14], 1, 102),
        // 3 — E verse comping.
        stab_chords(&clav_e, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 4 — F#m verse comping.
        stab_chords(&clav_fsm, &[0, 2, 3, 6, 8, 10, 12, 14], 1, 104),
        // 5 — D verse comping.
        stab_chords(&clav_d, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 6 — E verse answer.
        stab_chords(&clav_e, &[0, 1, 4, 6, 8, 10, 12, 15], 1, 104),
        // 7 — A verse turnaround.
        stab_chords(&clav_a, &[0, 3, 4, 7, 8, 10, 12, 14, 15], 1, 106),
        // 8 — A chorus push.
        stab_chords(&clav_a, &[0, 1, 2, 4, 6, 8, 10, 12, 14, 15], 1, 106),
        // 9 — D chorus sixteenth comping.
        stab_chords(&clav_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 10 — E chorus comping.
        stab_chords(&clav_e, &[0, 1, 3, 4, 6, 8, 10, 12, 14], 1, 106),
        // 11 — A chorus comping.
        stab_chords(&clav_a, &[0, 3, 6, 8, 10, 12, 14], 2, 106),
        // 12 — F#m chorus comping.
        stab_chords(&clav_fsm, &[0, 2, 4, 6, 8, 9, 12, 14], 1, 106),
        // 13 — D chorus answer.
        stab_chords(&clav_d, &[0, 3, 4, 6, 8, 10, 12, 14], 1, 106),
        // 14 — E build.
        stab_chords(&clav_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14, 15], 1, 108),
        // 15 — the final A major chord held across the bar.
        held_chord(&clav_a_final, 106),
    ];

    // TEXZY — MOTOWN HORNS: bright horn stabs and answers. Slots 0-7 are the verse answers; slots 8-15 the chorus
    // answers, the horn-break feature and the final held A chord.
    let horn_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let horn_d = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let horn_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::E, 4),
    ];
    let horn_fsm = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::FSharp, 4),
    ];
    let horn_a_final = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
        (Pitch::CSharp, 5),
    ];
    let horn_patterns = vec![
        // 0 — A verse answer.
        stab_chords(&horn_a, &[0, 4, 8, 12], 2, 102),
        // 1 — D verse answer.
        stab_chords(&horn_d, &[2, 6, 10, 14], 2, 102),
        // 2 — A short answers.
        stab_chords(&horn_a, &[0, 6, 8, 14], 2, 102),
        // 3 — E bright stabs.
        stab_chords(&horn_e, &[0, 2, 4, 8, 10, 12], 1, 104),
        // 4 — F#m verse swells.
        stab_chords(&horn_fsm, &[0, 4, 8, 12], 2, 102),
        // 5 — D verse answers.
        stab_chords(&horn_d, &[0, 3, 8, 11, 14], 1, 102),
        // 6 — E verse answers.
        stab_chords(&horn_e, &[0, 4, 6, 8, 12, 14], 2, 104),
        // 7 — A verse turnaround.
        stab_chords(&horn_a, &[0, 2, 4, 8, 10, 12, 14], 1, 104),
        // 8 — A chorus stabs.
        stab_chords(&horn_a, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 108),
        // 9 — D chorus answers.
        stab_chords(&horn_d, &[0, 2, 4, 8, 10, 12], 2, 108),
        // 10 — E chorus answers.
        stab_chords(&horn_e, &[0, 4, 6, 8, 10, 12, 14], 1, 108),
        // 11 — A chorus answer.
        stab_chords(&horn_a, &[0, 4, 6, 8, 10, 12], 2, 108),
        // 12 — F#m chorus answer.
        stab_chords(&horn_fsm, &[0, 3, 6, 8, 10, 12, 14], 1, 108),
        // 13 — D chorus answer.
        stab_chords(&horn_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 106),
        // 14 — E build swells.
        stab_chords(&horn_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14], 2, 108),
        // 15 — the final A major horn chord held across the bar.
        held_chord(&horn_a_final, 110),
    ];

    // JUNIOR — MOTOWN STRINGS: brighter string beds, swells and answers. Slots 0-7 hold the verse figures; slots 8-15
    // are the chorus, horn-break feature and the final held A chord.
    let string_a = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
    ];
    let string_d = [
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
    ];
    let string_e = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
    ];
    let string_fsm = [
        (Pitch::FSharp, 2),
        (Pitch::CSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let string_a_final = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let string_patterns = vec![
        // 0 — A verse swell.
        stab_chords(&string_a, &[0, 4, 8, 12], 4, 100),
        // 1 — D verse swell.
        stab_chords(&string_d, &[0, 4, 8, 12], 4, 100),
        // 2 — A verse two-entry swell.
        stab_chords(&string_a, &[0, 2, 4, 8, 10, 12], 2, 100),
        // 3 — E verse swell.
        stab_chords(&string_e, &[0, 4, 8, 12], 4, 100),
        // 4 — F#m verse swell.
        stab_chords(&string_fsm, &[0, 2, 4, 8, 10, 12], 2, 100),
        // 5 — D verse color.
        stab_chords(&string_d, &[0, 2, 6, 8, 10, 14], 2, 100),
        // 6 — E verse color.
        stab_chords(&string_e, &[0, 3, 6, 8, 11, 14], 2, 100),
        // 7 — A verse swell.
        stab_chords(&string_a, &[0, 4, 6, 8, 12, 14], 2, 102),
        // 8 — A chorus swell.
        stab_chords(&string_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 9 — D chorus swell.
        stab_chords(&string_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 10 — E chorus swell.
        stab_chords(&string_e, &[0, 2, 4, 8, 10, 12], 2, 104),
        // 11 — A chorus swell.
        stab_chords(&string_a, &[0, 3, 4, 6, 8, 10, 12, 14], 2, 104),
        // 12 — F#m chorus swell.
        stab_chords(&string_fsm, &[0, 3, 6, 8, 10, 12, 14], 2, 104),
        // 13 — D chorus answer.
        stab_chords(&string_d, &[0, 1, 4, 6, 8, 10, 12, 14], 2, 104),
        // 14 — E build swell.
        stab_chords(&string_e, &[0, 2, 4, 6, 8, 10, 11, 12, 14], 2, 106),
        // 15 — the final A major string chord held across the bar.
        held_chord(&string_a_final, 108),
    ];

    // The 112-bar form, section by section: Intro 0-7, Verse 1 8-23, Pre-chorus 24-31, Chorus 1 32-47, Verse 2 48-63,
    // Chorus 2 64-79, Instrumental/Horn Break 80-87 (8), Build 88-95 (8) and Final Chorus 96-111 (16, resolving on
    // A in bar 111). Every eight-bar cycle follows A | D | A | E | F#m | D | E | A in the verse and
    // A | D | E | A | F#m | D | E | A in the chorus.
    let shape_v = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_h = [8, 9, 10, 11, 12, 13, 14, 11];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 112, "Made to Love's form is 112 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(run(&[0, 0, 1, 1, 2, 2, 6, 7])); // Intro 0-7
    drum_segments.extend(cycle(&[2, 2, 3, 3, 4, 4, 2, 6], 2)); // Verse 1 8-23
    drum_segments.extend(run(&[8, 8, 9, 9, 12, 12, 6, 7])); // Pre-chorus 24-31
    drum_segments.extend(cycle(&[3, 10, 11, 12, 3, 10, 11, 7], 2)); // Chorus 1 32-47
    drum_segments.extend(cycle(&[2, 2, 4, 4, 3, 3, 2, 6], 2)); // Verse 2 48-63
    drum_segments.extend(cycle(&[3, 10, 11, 12, 3, 10, 11, 7], 2)); // Chorus 2 64-79
    drum_segments.extend(run(&[5, 5, 11, 11, 9, 9, 6, 13])); // Horn Break 80-87
    drum_segments.extend(run(&[9, 9, 9, 12, 12, 13, 6, 7])); // Build 88-95
    drum_segments.extend(run(&[
        3, 10, 11, 12, 3, 10, 11, 7, 10, 10, 11, 11, 10, 13, 14, 15,
    ])); // Final Chorus 96-111
    let drum_form = build_form(&drum_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend(run(&[0, 1, 2, 3, 0, 1, 2, 7])); // Intro 0-7
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    bass_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    bass_segments.extend(run(&[8, 9, 12, 13, 14, 14, 7, 7])); // Horn Break 80-87
    bass_segments.extend(run(&shape_h)); // Build 88-95
    bass_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let bass_form = build_form(&bass_segments);

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend(run(&shape_v)); // Intro 0-7
    piano_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    piano_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    piano_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    piano_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    piano_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    piano_segments.extend([(None, 2)]); // Horn Break 80-81: feature opens
    piano_segments.extend(run(&[0, 1, 4, 5, 6, 7])); // Horn Break 82-87: piano returns
    piano_segments.extend(run(&shape_h)); // Build 88-95
    piano_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let piano_form = build_form(&piano_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(run(&shape_v)); // Intro 0-7
    string_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    string_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    string_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    string_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    string_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    string_segments.extend(run(&shape_h)); // Horn Break 80-87
    string_segments.extend(run(&shape_h)); // Build 88-95
    string_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let string_form = build_form(&string_segments);

    let mut clav_segments: Vec<(Option<usize>, usize)> = Vec::new();
    clav_segments.extend([(None, 4)]); // Intro 0-3: clavinet waits
    clav_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    clav_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 2 48-63
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    clav_segments.extend([(None, 8)]); // Horn Break 80-87: clavinet steps out
    clav_segments.extend(run(&shape_h)); // Build 88-95
    clav_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let clav_form = build_form(&clav_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.extend([(None, 8)]); // Intro 0-7: horns wait
    horn_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    horn_segments.extend(run(&shape_h)); // Pre-chorus 24-31
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus 1 32-47
    horn_segments.extend([(None, 8)]); // Verse 2 48-55: horns wait
    horn_segments.extend(run(&shape_v)); // Verse 2 56-63: answers return
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus 2 64-79
    horn_segments.extend(run(&shape_h)); // Horn Break 80-87
    horn_segments.extend(run(&shape_h)); // Build 88-95
    horn_segments.extend(run(&[
        8, 9, 10, 11, 12, 13, 14, 11, 8, 9, 10, 11, 12, 13, 14, 15,
    ])); // Final Chorus 96-111
    let horn_form = build_form(&horn_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &piano_form);
    place_form(&mut arrangement, 4, &clav_form);
    place_form(&mut arrangement, 5, &horn_form);
    place_form(&mut arrangement, 6, &string_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a warm room; the bass is compressed, driven
    // and dry in the centre; the piano runs chorus into the rack reverb; the clavinet runs a phaser into the room; the
    // horns run chorus into reverb and delay; the strings run chorus into the reverb. Rack reverb slot 0, a subtle
    // eighth-note delay in slot 1 and a bright Motown EQ sit under a master below unity.
    let mut drum_device = saved_device(
        1,
        DeviceKind::Drums,
        "MOTOWN DRUMS",
        bank_of(&drum_patterns),
        0.74,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.58, 0.52, 0.44],
            [true, false],
        ),
        0.82,
        [0.24, 0.0],
    );
    drum_device.mix.pan = 0.0;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (24, 0.62), (48, 0.44), (72, 0.66), (95, 0.48)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Junior,
        "MOTOWN BASS",
        bank_of(&bass_patterns),
        0.76,
    );
    bass_device.junior.patch = Some("PUNCH BASS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.76,
        [0.0, 0.0],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.26, 0.72, 0.14],
        [false, false],
    );
    bass_mix.sends[1] = 0.52;
    bass_mix.pan = 0.0;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.44), (95, 0.58)],
        )],
    }];

    let mut piano_device = saved_device(
        3,
        DeviceKind::Corgy,
        "MOTOWN",
        bank_of(&piano_patterns),
        0.60,
    );
    piano_device.corgy.patch = Some("MOTOWN".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.46, 0.64],
            [false, false],
        ),
        0.72,
        [0.42, 0.0],
    );
    piano_device.mix.pan = -0.14;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.32), (32, 0.54), (64, 0.40), (95, 0.58)],
        )],
    }];

    let mut clav_device = saved_device(
        4,
        DeviceKind::Ceazy,
        "MOTOWN CLAV",
        bank_of(&clav_patterns),
        0.52,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.32, 0.50, 0.25],
            [false, false],
        ),
        0.48,
        [0.34, 0.0],
    );
    clav_device.mix.pan = 0.12;
    clav_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (95, 0.56)],
        )],
    }];

    let mut horn_device = saved_device(
        5,
        DeviceKind::Texzy,
        "MOTOWN HORNS",
        bank_of(&horn_patterns),
        0.50,
    );
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.58;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.50, 0.64],
            [false, false],
        ),
        0.42,
        [0.38, 0.20],
    );
    horn_device.mix.pan = -0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut string_device = saved_device(
        6,
        DeviceKind::Junior,
        "MOTOWN STRINGS",
        bank_of(&string_patterns),
        0.52,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.44, 0.66],
            [false, false],
        ),
        0.66,
        [0.50, 0.0],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(8), 0.84),
                (t(24), 0.86),
                (t(32), 0.93),
                (t(40), 0.90),
                (t(48), 0.84),
                (t(56), 0.86),
                (t(64), 0.90),
                (t(80), 0.86),
                (t(88), 0.90),
                (t(96), 0.95),
                (t(104), 0.92),
                (t(112), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.60),
                (t(32), 0.66),
                (t(40), 0.60),
                (t(48), 0.54),
                (t(56), 0.60),
                (t(64), 0.66),
                (t(72), 0.62),
                (t(80), 0.70),
                (t(88), 0.66),
                (t(96), 0.76),
                (t(104), 0.66),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.46),
                (t(24), 0.42),
                (t(32), 0.36),
                (t(48), 0.46),
                (t(64), 0.38),
                (t(80), 0.32),
                (t(96), 0.28),
                (t(104), 0.42),
                (t(112), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(32), 0.44),
                (t(48), 0.36),
                (t(64), 0.42),
                (t(72), 0.48),
                (t(80), 0.40),
                (t(88), 0.48),
                (t(96), 0.58),
                (t(104), 0.46),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.60),
                (t(48), 0.52),
                (t(64), 0.58),
                (t(80), 0.50),
                (t(88), 0.58),
                (t(96), 0.68),
                (t(112), 0.46),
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
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.56),
                (t(48), 0.52),
                (t(64), 0.56),
                (t(80), 0.50),
                (t(96), 0.58),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(24), 0.50),
                (t(32), 0.56),
                (t(48), 0.42),
                (t(64), 0.52),
                (t(80), 0.40),
                (t(96), 0.58),
                (t(104), 0.50),
                (t(112), 0.38),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.20),
                (t(32), 0.24),
                (t(48), 0.46),
                (t(64), 0.22),
                (t(80), 0.48),
                (t(88), 0.30),
                (t(96), 0.34),
                (t(104), 0.44),
                (t(112), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.50),
                (t(32), 0.48),
                (t(64), 0.52),
                (t(96), 0.50),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.78),
                (t(24), 0.84),
                (t(32), 0.88),
                (t(48), 0.82),
                (t(64), 0.88),
                (t(80), 0.78),
                (t(88), 0.84),
                (t(96), 0.90),
                (t(112), 0.78),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.48),
                (t(32), 0.50),
                (t(64), 0.50),
                (t(96), 0.52),
                (t(112), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.72),
                (t(32), 0.78),
                (t(48), 0.74),
                (t(64), 0.80),
                (t(96), 0.84),
                (t(112), 0.72),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.44),
                (t(32), 0.50),
                (t(48), 0.46),
                (t(64), 0.52),
                (t(96), 0.56),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.52),
                (t(32), 0.56),
                (t(48), 0.50),
                (t(64), 0.56),
                (t(80), 0.50),
                (t(96), 0.58),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(32), 0.52),
                (t(48), 0.42),
                (t(64), 0.54),
                (t(80), 0.40),
                (t(96), 0.58),
                (t(112), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.30),
                (t(48), 0.20),
                (t(64), 0.30),
                (t(80), 0.22),
                (t(96), 0.36),
                (t(104), 0.28),
                (t(112), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.56),
                (t(16), 0.64),
                (t(32), 0.68),
                (t(48), 0.58),
                (t(64), 0.66),
                (t(80), 0.58),
                (t(96), 0.76),
                (t(104), 0.66),
                (t(112), 0.56),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.42),
                (t(32), 0.40),
                (t(64), 0.40),
                (t(96), 0.40),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.64),
                (t(24), 0.72),
                (t(32), 0.76),
                (t(48), 0.68),
                (t(64), 0.76),
                (t(80), 0.66),
                (t(88), 0.72),
                (t(96), 0.82),
                (t(112), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.54),
                (t(48), 0.38),
                (t(64), 0.52),
                (t(80), 0.36),
                (t(88), 0.44),
                (t(96), 0.56),
                (t(104), 0.46),
                (t(112), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.26),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.64),
                (t(48), 0.54),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.62),
                (t(32), 0.60),
                (t(64), 0.60),
                (t(96), 0.60),
                (t(112), 0.62),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.42),
                (t(32), 0.50),
                (t(48), 0.46),
                (t(64), 0.50),
                (t(80), 0.46),
                (t(96), 0.60),
                (t(112), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.26),
                (t(16), 0.32),
                (t(32), 0.38),
                (t(48), 0.28),
                (t(64), 0.38),
                (t(80), 0.26),
                (t(96), 0.44),
                (t(112), 0.24),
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
                (t(16), 0.30),
                (t(32), 0.36),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.24),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.34),
                (t(80), 0.22),
                (t(96), 0.42),
                (t(112), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.46),
                (t(8), 0.52),
                (t(24), 0.58),
                (t(32), 0.64),
                (t(48), 0.54),
                (t(64), 0.60),
                (t(80), 0.62),
                (t(88), 0.60),
                (t(95), 0.72),
                (t(96), 0.68),
                (t(112), 0.42),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(24), 0.20),
                (t(48), 0.14),
                (t(64), 0.24),
                (t(80), 0.28),
                (t(96), 0.26),
                (t(112), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Volume { device: 5 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(64), 0.46),
                (t(80), 0.52),
                (t(88), 0.46),
                (t(95), 0.56),
                (t(96), 0.48),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.58),
                (t(32), 0.56),
                (t(64), 0.56),
                (t(96), 0.56),
                (t(112), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.34),
                (t(32), 0.42),
                (t(48), 0.38),
                (t(64), 0.42),
                (t(80), 0.38),
                (t(96), 0.50),
                (t(112), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.26),
                (t(16), 0.34),
                (t(32), 0.40),
                (t(48), 0.32),
                (t(64), 0.40),
                (t(80), 0.32),
                (t(96), 0.46),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.08),
                (t(32), 0.18),
                (t(48), 0.14),
                (t(64), 0.18),
                (t(80), 0.12),
                (t(96), 0.26),
                (t(112), 0.08),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.36),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(80), 0.26),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.62),
                (t(48), 0.52),
                (t(64), 0.60),
                (t(80), 0.50),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Volume { device: 6 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(64), 0.46),
                (t(80), 0.54),
                (t(88), 0.48),
                (t(96), 0.50),
                (t(112), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 6 },
            &[
                (t(0), 0.58),
                (t(32), 0.60),
                (t(64), 0.60),
                (t(96), 0.60),
                (t(112), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.58),
                (t(24), 0.66),
                (t(32), 0.72),
                (t(48), 0.62),
                (t(64), 0.70),
                (t(80), 0.68),
                (t(88), 0.72),
                (t(96), 0.78),
                (t(112), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.30),
                (t(16), 0.38),
                (t(24), 0.42),
                (t(32), 0.46),
                (t(48), 0.36),
                (t(64), 0.44),
                (t(80), 0.40),
                (t(96), 0.52),
                (t(104), 0.44),
                (t(112), 0.32),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.34),
                (t(80), 0.28),
                (t(96), 0.40),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.62),
                (t(48), 0.52),
                (t(64), 0.60),
                (t(80), 0.54),
                (t(96), 0.68),
                (t(112), 0.48),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.76,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.68, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.34, 0.30],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.48,
        eq_mid: 0.50,
        eq_high: 0.60,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            bass_device,
            piano_device,
            clav_device,
            horn_device,
            string_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Made to Love",
        state,
    }
}

#[cfg(test)]
mod tests {
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::demo::songs;
    use crate::demo::test_support::*;
    use crate::device::DeviceKind;
    use crate::effects::{EffectKind, Routing};
    use crate::knobs::Knob;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::drums::Drum;
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, Pitch, step_midi};

    #[test]
    fn made_to_love_is_a_six_machine_motown_song_at_124_bpm() {
        let demo = &songs()[15];
        assert_eq!(demo.name, "Made to Love");
        assert_eq!(demo.state.bpm, 124.0);
        assert_eq!(demo.state.arrangement.end_bar(), 112);
        let seconds = 112.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.8).abs() < 0.5,
            "112 bars at 124 BPM is about 3:37, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "MOTOWN DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "MOTOWN BASS", None, Some("PUNCH BASS")),
            (DeviceKind::Corgy, "MOTOWN", None, Some("MOTOWN")),
            (DeviceKind::Ceazy, "MOTOWN CLAV", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "MOTOWN HORNS", None, Some("HORN FM")),
            (
                DeviceKind::Junior,
                "MOTOWN STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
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
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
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
    fn made_to_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[15];
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let chromatic_passing = [Pitch::G, Pitch::DSharp];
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
                } else {
                    for note in pattern.notes() {
                        let midi = step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                            "{} slot {slot} plays MIDI {midi}, outside the instrument",
                            device.name
                        );
                        let allowed = a_major.contains(&note.pitch)
                            || (device.number == 2 && chromatic_passing.contains(&note.pitch));
                        assert!(
                            allowed,
                            "{} slot {slot} plays {:?}, outside A major",
                            device.name, note.pitch
                        );
                    }
                }
            }
            if device.number == 2 {
                for (slot, pattern) in patterns.iter().enumerate() {
                    for beat in [0usize, 4, 8, 12] {
                        let step = pattern.steps[beat];
                        assert!(
                            step.on && step.accent,
                            "bass slot {slot} misses its accented beat at step {beat}"
                        );
                    }
                }
                let passing = patterns
                    .iter()
                    .flat_map(Pattern::notes)
                    .any(|note| chromatic_passing.contains(&note.pitch));
                assert!(passing, "the bass boogie has no chromatic passing pickup");
            }
            for (a, first) in patterns.iter().enumerate() {
                for second in patterns.iter().skip(a + 1) {
                    assert_ne!(
                        first, second,
                        "{} repeats a pattern in its bank",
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
    }

    #[test]
    fn made_to_love_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[15];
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
                    panic!("Made to Love uses linked bank placements");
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
            "every bar of Made to Love's 112-bar form must have a placement sounding"
        );

        let pattern_at = |device: usize, bar: u32| -> Pattern {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            *demo
                .state
                .devices
                .iter()
                .find(|d| d.number == device)
                .expect("a live device")
                .bank
                .get(PatternBank::index_of(id))
        };

        // Intro 0-7: drums, bass, piano and strings open the song; clavinet enters at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 2, 3, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            if bar < 4 {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_none(),
                    "the clavinet enters before bar 4 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(4, bar).is_some(),
                    "the clavinet misses intro bar {bar}"
                );
            }
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1 8-23 and the Pre-chorus 24-31 are full six-lane passages.
        for bar in [8..24, 24..32].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse bar {bar}"
                );
            }
        }
        // Chorus 1 32-47 is a full six-lane passage.
        for bar in 32..48 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Verse 2 48-63: the horns wait through bars 48-55, then enter at bar 56; the rest carry the verse.
        for bar in 48..64 {
            for device in [1, 2, 3, 4, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of verse 2 bar {bar}"
                );
            }
            if bar < 56 {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_none(),
                    "the horns enter verse 2 before bar 56 at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(5, bar).is_some(),
                    "the horns miss verse 2 bar {bar}"
                );
            }
        }
        // Chorus 2 64-79 is a full six-lane passage.
        for bar in 64..80 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus 2 bar {bar}"
                );
            }
        }
        // Horn Break 80-87: the clavinet steps out and the piano rests bars 80-81 then returns; the rest feature.
        for bar in 80..88 {
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_none(),
                "the clavinet enters the horn break at bar {bar}"
            );
            for device in [1, 2, 5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of horn break bar {bar}"
                );
            }
            if bar < 82 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the piano returns too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the piano misses horn break bar {bar}"
                );
            }
        }
        // Build 88-95 and the Final Chorus 96-111 are full six-lane passages.
        for bar in [88..96, 96..112].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of the run into the final chorus at bar {bar}"
                );
            }
        }

        // The bass verse follows the A-major root cycle A | D | A | E | F#m | D | E | A.
        let roots = [
            Pitch::A,
            Pitch::D,
            Pitch::A,
            Pitch::E,
            Pitch::FSharp,
            Pitch::D,
            Pitch::E,
            Pitch::A,
        ];
        for pass in 0..2 {
            for (offset, root) in roots.iter().enumerate() {
                let bar = 8 + pass * 8 + offset as u32;
                let pattern = pattern_at(2, bar);
                let first = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .unwrap_or_else(|| panic!("bass verse bar {bar} is silent"));
                assert_eq!(
                    first.pitch, *root,
                    "bass verse bar {bar} does not sound the cycle root"
                );
            }
        }

        // Master arc and build: the chorus lifts out of the intro, verse 2 settles, the horn break drops, the build
        // rises into the final chorus and the ending falls away.
        let value_at = |target: AutomationTarget, tick: u32| -> f32 {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .chain(
                    demo.state
                        .arrangement
                        .tracks
                        .iter()
                        .flat_map(|track| track.automation.iter()),
                )
                .find(|lane| lane.target == target)
                .expect("the automation lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        let master_at = |bar: u32| value_at(AutomationTarget::Master, bar * TICKS_PER_BAR);
        assert!(
            master_at(32) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(48) < master_at(32),
            "the master settles into verse 2"
        );
        assert!(
            master_at(96) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(96) > master_at(80),
            "the final chorus rises out of the horn break"
        );
        assert!(master_at(96) > master_at(88), "the build lifts the master");
        assert!(
            master_at(112) < master_at(96),
            "the master settles at the ending"
        );
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Volume { device: 6 },
        ] {
            assert!(
                value_at(target, 80 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the horn break does not lift {target:?}"
            );
        }
        for target in [
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 95 * TICKS_PER_BAR) > value_at(target, 88 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 111: all six lanes placed and resolve on an A-major chord.
        let final_bar = 111;
        for device in 1..=6 {
            assert!(
                demo.state
                    .arrangement
                    .placement_at(device, final_bar)
                    .is_some(),
                "lane {device} misses the final bar"
            );
        }
        let a_major = [
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::GSharp,
        ];
        let a_triad = [Pitch::A, Pitch::CSharp, Pitch::E];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, final_bar);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| a_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an A-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::A),
                "lane {device}'s final chord has no tonic A"
            );
        }
        let bass = pattern_at(2, final_bar);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| a_major.contains(&note.pitch)),
            "the final bass line leaves A major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::A,
            "the final bass note does not resolve on A"
        );
        let drums = pattern_at(1, final_bar);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn made_to_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[15];
        let end_tick = 112 * TICKS_PER_BAR;
        assert_eq!(end_tick, 10752);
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
            match track.device {
                5 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1 | 2 | 3 | 4 | 6 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Made to Love lane {other}"),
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
            "Made To Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Made To Love is missing rack lane {target:?}"
            );
        }
        let rack_sweep = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .find(|lane| lane.target == AutomationTarget::RackEffectKnob { slot: 0, knob: 0 })
            .expect("the rack reverb size lane");
        assert!(
            range(&rack_sweep.points) >= 0.25,
            "the rack reverb sweep is too narrow to hear"
        );
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::Send { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Pan { device: 3 },
            AutomationTarget::Send { device: 3, slot: 0 },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 5 },
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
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
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
        ] {
            assert!(
                targets.contains(&target),
                "Made To Love is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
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
        assert_eq!(
            envelope_count, 6,
            "Made To Love has one clip envelope per machine"
        );
    }

    #[test]
    fn made_to_love_effects_are_on_and_fed() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;

        let drums = &devices[0].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert!(
            drums.global_sends[0] > 0.0,
            "the drums feed the rack room reverb"
        );

        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.global_sends, [0.0, 0.0], "the bass is dry");
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");

        let piano = &devices[2].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0,
            "the piano feeds the rack reverb"
        );

        let clavinet = &devices[3].mix;
        assert_eq!(clavinet.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(
            Routing::from_index(clavinet.slots[0].routing),
            Routing::Insert
        );
        assert!(clavinet.slots[0].on && clavinet.sends[0] > 0.0);
        assert!(
            clavinet.global_sends[0] > 0.0,
            "the clavinet feeds the rack reverb"
        );

        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );

        let strings = &devices[5].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0,
            "the strings feed the rack reverb"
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
        assert!(
            global.slots[1].knobs[2] < 0.4,
            "the rack delay is subtle, not a lead effect"
        );
        assert!(global.eq_on);
        assert!(
            global.eq_high > global.eq_low,
            "the rack EQ carries a bright Motown balance"
        );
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
    fn made_to_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[15];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "PUNCH BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "MOTOWN");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let clav = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));

        let strings = devices[5].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[5].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));
    }
}
