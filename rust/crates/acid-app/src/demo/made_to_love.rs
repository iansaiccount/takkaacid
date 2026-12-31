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
