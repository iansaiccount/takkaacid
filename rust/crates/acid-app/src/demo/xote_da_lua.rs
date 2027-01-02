use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::{AutomationTarget, EqBand};
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedAmpEnv, SavedClipEnvelopes, SavedState};
use acid_core::adsr::AmpEnvSettings;
use acid_core::delay::{Division, position_of};
use acid_core::drums::Drum;
use acid_core::pattern::Grid;
use acid_core::pitch::Pitch;

/// Xote da Lua: an 80-bar original acoustic forró pé-de-serra song at 92 BPM (about 3:29) with a B minor half-time
/// intro, a D major xote, an E major half-time bridge that lifts into baião, and a D major final xote resolving on D.
///
/// Seven machines: a `Forro`-kit drum machine (zabumba mallet, bacalhau, triangle, pandeiro, ganzá), acoustic bass,
/// nylon guitar, solo violin, dry-tuned sanfona, wordless choir and cavaquinho. Every pattern is original material
/// written here; no recording, lyric, MIDI file or other external asset is used.
///
/// The half-time intro and bridge are written on `Grid::Sixteenth` with strikes and notes on the even steps
/// (`0, 2, 4, 6, 8, 10, 12, 14`) and longer note lengths, so the feel halves without adding a new grid.
pub(super) fn song() -> Demo {
    const BPM: f32 = 92.0;

    // The one-80-bar harmony: Intro (B minor / D) Bm G D A x2, Xote A D Bm G A x4, Xote B D G Bm A x2,
    // Interlude D Bm G A x2, Bridge (E major) E C#m A B7 x2, Baião E C#m A B7 x6, Final D Bm G A D G A D.
    let chords: Vec<Chord> = progression();

    // DRUMS — FORRO TRIO (`Forro` kit): zabumba mallet (closed `LowTom`, open `Kick`), bacalhau `Snare`, triangle
    // `ClosedHat`/`OpenHat`/`Crash`/`Ride`, pandeiro `LowConga`/`HighConga`, ganzá `Shaker`, palmas `Clap`, agogô
    // `Cowbell`, wood `Rim`/`Clave`, mallet/stick `MidTom`/`HighTom`.
    // Slots 0-15: 0 xote groove A, 1 xote groove B, 2 xote chorus groove, 3 xote fill, 4 xote breque, 5 half-time
    // bridge groove (even steps), 6 half-time pickup (even steps), 7 baião groove A, 8 baião groove B/forró,
    // 9 baião dense, 10 baião fill, 11 baião peak, 12 baião turnaround, 13 final xote groove, 14 final xote fill,
    // 15 final ending/crash.
    let xote_groove_a = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8, 12], &[0]),
            (Drum::Kick, &[4, 6, 8, 12, 14], &[6, 14]),
            (Drum::Snare, &[2, 6, 10, 14], &[6, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::LowConga, &[3, 7, 11, 15], &[7, 15]),
        ],
    );
    let xote_groove_b = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Kick, &[6, 10, 14], &[6, 14]),
            (Drum::Snare, &[2, 6, 10, 14], &[6, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[4, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 11]),
            (Drum::LowConga, &[3, 11], &[3, 11]),
            (Drum::HighConga, &[7, 15], &[15]),
        ],
    );
    let xote_chorus_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::Kick, &[4, 6, 12, 14], &[6, 14]),
            (Drum::Snare, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Clap, &[6, 14], &[14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::HighConga, &[3, 11], &[3, 11]),
        ],
    );
    let xote_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8, 14], &[0, 14]),
            (Drum::Kick, &[4, 6, 12], &[6]),
            (Drum::Snare, &[2, 6, 10, 12, 13, 14, 15], &[6, 12, 14]),
            (Drum::OpenHat, &[0, 1, 3, 4, 5, 7, 8, 9], &[0, 4, 8]),
            (Drum::ClosedHat, &[2, 6, 10, 11], &[2, 6, 10, 11]),
            (Drum::MidTom, &[13, 14], &[13, 14]),
            (Drum::HighTom, &[15], &[15]),
            (Drum::Shaker, &[1, 3, 5, 7], &[3, 7]),
        ],
    );
    // The breque is a two-beat stop: a tight figure in the first half and nothing at all after step 7.
    let xote_breque = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 6], &[0]),
            (Drum::Kick, &[0, 4, 6], &[0, 6]),
            (Drum::Snare, &[4, 6], &[4, 6]),
            (Drum::Clap, &[4], &[4]),
            (Drum::OpenHat, &[0, 1, 2, 3, 4, 5, 6, 7], &[0, 4]),
            (Drum::ClosedHat, &[2, 6], &[2, 6]),
            (Drum::Rim, &[2, 6], &[6]),
            (Drum::Cowbell, &[3, 7], &[7]),
        ],
    );
    // Half-time bridge groove: every strike falls on an even sixteenth (0, 2, 4, 6, 8, 10, 12, 14), so the bar reads
    // as eight eighth-note pulses.
    let half_time_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0]),
            (Drum::Kick, &[6, 14], &[6, 14]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::OpenHat, &[2, 10], &[2, 10]),
            (Drum::Shaker, &[6, 14], &[14]),
            (Drum::LowConga, &[4, 12], &[12]),
        ],
    );
    let half_time_pickup = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0]),
            (Drum::Kick, &[6, 14], &[14]),
            (Drum::Snare, &[4, 8, 10, 12, 14], &[8, 12, 14]),
            (Drum::OpenHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 4, 8, 12]),
            (Drum::ClosedHat, &[6, 14], &[6, 14]),
            (Drum::Cowbell, &[10, 14], &[14]),
            (Drum::LowConga, &[6, 10, 14], &[10]),
            (Drum::HighConga, &[12], &[12]),
        ],
    );
    let baiao_groove_a = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::Kick, &[3, 11], &[3, 11]),
            (Drum::Snare, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::LowConga, &[2, 10], &[2, 10]),
        ],
    );
    let baiao_groove_b = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::Kick, &[3, 7, 11, 15], &[3, 11, 15]),
            (Drum::Snare, &[2, 6, 7, 10, 14, 15], &[2, 6, 10, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::HighConga, &[6, 14], &[6, 14]),
        ],
    );
    let baiao_dense = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Kick, &[3, 7, 11, 15], &[3, 7, 11, 15]),
            (Drum::Snare, &[1, 2, 6, 7, 10, 14, 15], &[2, 6, 10, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Ride, &[0, 8], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[3, 7, 11, 15]),
            (Drum::LowConga, &[2, 6, 10, 14], &[6, 10]),
            (Drum::HighConga, &[3, 11], &[11]),
        ],
    );
    let baiao_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8, 12], &[0, 8]),
            (Drum::Kick, &[3, 6, 11, 14], &[3, 11, 14]),
            (
                Drum::Snare,
                &[2, 6, 10, 12, 13, 14, 15],
                &[2, 6, 10, 12, 14, 15],
            ),
            (Drum::OpenHat, &[0, 1, 3, 4, 5, 7, 8, 9], &[0, 4, 8]),
            (Drum::ClosedHat, &[2, 6, 10], &[6, 10]),
            (Drum::MidTom, &[13, 14], &[13, 14]),
            (Drum::HighTom, &[15], &[15]),
            (Drum::Shaker, &[1, 3, 5, 7], &[3, 7]),
        ],
    );
    let baiao_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::Kick, &[3, 7, 11, 15], &[3, 7, 11, 15]),
            (Drum::Snare, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Crash, &[0], &[0]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::LowConga, &[2, 6, 10, 14], &[6, 14]),
            (Drum::HighConga, &[3, 7, 11, 15], &[7, 15]),
        ],
    );
    let baiao_turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12, 14], &[0, 8, 14]),
            (Drum::Kick, &[3, 6, 11, 15], &[3, 11]),
            (
                Drum::Snare,
                &[2, 6, 10, 12, 13, 14, 15],
                &[2, 6, 10, 12, 14],
            ),
            (Drum::OpenHat, &[0, 1, 3, 4, 5, 7, 8, 9, 11], &[0, 4, 8]),
            (Drum::ClosedHat, &[2, 6, 10, 12, 14], &[6, 10, 14]),
            (Drum::Cowbell, &[3, 7, 11, 15], &[3, 11]),
            (Drum::MidTom, &[14, 15], &[14, 15]),
            (Drum::Shaker, &[1, 3, 5, 7], &[3, 7]),
        ],
    );
    let final_xote_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8, 12], &[0, 8, 12]),
            (Drum::Kick, &[4, 6, 12, 14], &[6, 14]),
            (Drum::Snare, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Clap, &[6, 14], &[6, 14]),
            (
                Drum::OpenHat,
                &[0, 1, 3, 4, 5, 7, 8, 9, 11, 12, 13, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8, 12]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[1, 5, 9, 13]),
            (Drum::HighConga, &[3, 7, 11, 15], &[3, 11, 15]),
        ],
    );
    let final_xote_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 4, 8, 12, 14], &[0, 4, 8, 14]),
            (Drum::Kick, &[4, 6, 12], &[6]),
            (Drum::Snare, &[2, 6, 10, 12, 13, 14, 15], &[6, 12, 14]),
            (Drum::OpenHat, &[0, 1, 3, 4, 5, 7, 8, 9, 11], &[0, 4, 8]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::HighTom, &[13, 14], &[13, 14]),
            (Drum::MidTom, &[15], &[15]),
            (Drum::Shaker, &[1, 3, 5, 7], &[1, 5]),
        ],
    );
    let final_ending = bar(
        Grid::Sixteenth,
        &[
            (Drum::LowTom, &[0, 8], &[0, 8]),
            (Drum::Kick, &[0, 8, 14], &[0, 8, 14]),
            (Drum::Snare, &[4, 12, 14, 15], &[4, 12, 15]),
            (Drum::Clap, &[4, 12], &[4, 12]),
            (Drum::Crash, &[0, 8], &[0, 8]),
            (Drum::OpenHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::ClosedHat, &[6, 14], &[6, 14]),
            (Drum::LowConga, &[4, 12], &[4, 12]),
            (Drum::Cowbell, &[15], &[15]),
        ],
    );
    let drum_patterns = vec![
        xote_groove_a,
        xote_groove_b,
        xote_chorus_groove,
        xote_fill,
        xote_breque,
        half_time_groove,
        half_time_pickup,
        baiao_groove_a,
        baiao_groove_b,
        baiao_dense,
        baiao_fill,
        baiao_peak,
        baiao_turnaround,
        final_xote_groove,
        final_xote_fill,
        final_ending,
    ];

    // BASS — BAIXO: acoustic plucked bass, root–fifth 2-feel xote and syncopated baião. Slots 0-3 xote base D/Bm/G/A;
    // 4-7 xote chorus variation D/Bm/G/A; 8-11 baião base E/C#m/A/B7; 12-15 baião variation E/C#m/A/B7.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_patterns = vec![
        // 0 — D xote base, root–fifth two-feel.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (2, Pitch::D, 2, ""),
            (4, Pitch::A, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::D, 2, ""),
            (12, Pitch::A, 2, ""),
            (14, Pitch::D, 3, ""),
        ]),
        // 1 — Bm xote base.
        bass(&[
            (0, Pitch::B, 2, "a"),
            (2, Pitch::B, 2, ""),
            (4, Pitch::FSharp, 2, ""),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::B, 2, ""),
            (12, Pitch::FSharp, 2, ""),
            (14, Pitch::B, 3, ""),
        ]),
        // 2 — G xote base.
        bass(&[
            (0, Pitch::G, 2, "a"),
            (2, Pitch::G, 2, ""),
            (4, Pitch::D, 2, ""),
            (8, Pitch::G, 2, "a"),
            (10, Pitch::G, 2, ""),
            (12, Pitch::D, 2, ""),
            (14, Pitch::G, 3, ""),
        ]),
        // 3 — A xote base.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (4, Pitch::E, 2, ""),
            (8, Pitch::A, 2, "a"),
            (10, Pitch::A, 2, ""),
            (12, Pitch::E, 2, ""),
            (14, Pitch::A, 3, ""),
        ]),
        // 4 — D xote chorus variation with a sixteenth push into the octave.
        bass(&[
            (0, Pitch::D, 2, "a"),
            (1, Pitch::D, 2, ""),
            (2, Pitch::A, 2, ""),
            (4, Pitch::D, 3, "a"),
            (6, Pitch::A, 2, ""),
            (8, Pitch::D, 2, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::A, 2, "a"),
            (14, Pitch::D, 2, ""),
        ]),
        // 5 — Bm xote chorus variation.
        bass(&[
            (0, Pitch::B, 2, "a"),
            (1, Pitch::B, 2, ""),
            (2, Pitch::FSharp, 2, ""),
            (4, Pitch::B, 3, "a"),
            (6, Pitch::FSharp, 2, ""),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::B, 3, ""),
            (12, Pitch::FSharp, 2, "a"),
            (14, Pitch::B, 2, ""),
        ]),
        // 6 — G xote chorus variation.
        bass(&[
            (0, Pitch::G, 2, "a"),
            (1, Pitch::G, 2, ""),
            (2, Pitch::D, 2, ""),
            (4, Pitch::G, 3, "a"),
            (6, Pitch::D, 2, ""),
            (8, Pitch::G, 2, "a"),
            (10, Pitch::G, 3, ""),
            (12, Pitch::D, 2, "a"),
            (14, Pitch::G, 2, ""),
        ]),
        // 7 — A xote chorus variation.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::A, 2, ""),
            (2, Pitch::E, 2, ""),
            (4, Pitch::A, 3, "a"),
            (6, Pitch::E, 2, ""),
            (8, Pitch::A, 2, "a"),
            (10, Pitch::A, 3, ""),
            (12, Pitch::E, 2, "a"),
            (14, Pitch::A, 2, ""),
        ]),
        // 8 — E baião base, 3+3+2 root–fifth syncopation.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (3, Pitch::E, 2, ""),
            (6, Pitch::B, 2, "a"),
            (8, Pitch::E, 2, "a"),
            (11, Pitch::E, 2, ""),
            (14, Pitch::B, 2, ""),
        ]),
        // 9 — C#m baião base.
        bass(&[
            (0, Pitch::CSharp, 2, "a"),
            (3, Pitch::CSharp, 2, ""),
            (6, Pitch::GSharp, 2, "a"),
            (8, Pitch::CSharp, 2, "a"),
            (11, Pitch::CSharp, 2, ""),
            (14, Pitch::GSharp, 2, ""),
        ]),
        // 10 — A baião base.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (3, Pitch::A, 2, ""),
            (6, Pitch::E, 2, "a"),
            (8, Pitch::A, 2, "a"),
            (11, Pitch::A, 2, ""),
            (14, Pitch::E, 2, ""),
        ]),
        // 11 — B7 baião base.
        bass(&[
            (0, Pitch::B, 2, "a"),
            (3, Pitch::B, 2, ""),
            (6, Pitch::FSharp, 2, "a"),
            (8, Pitch::B, 2, "a"),
            (11, Pitch::B, 2, ""),
            (14, Pitch::FSharp, 2, ""),
        ]),
        // 12 — E baião variation with octave leaps.
        bass(&[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::E, 2, ""),
            (3, Pitch::B, 2, ""),
            (6, Pitch::E, 3, "a"),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::B, 2, ""),
            (11, Pitch::E, 2, ""),
            (14, Pitch::E, 3, ""),
        ]),
        // 13 — C#m baião variation.
        bass(&[
            (0, Pitch::CSharp, 2, "a"),
            (2, Pitch::CSharp, 2, ""),
            (3, Pitch::GSharp, 2, ""),
            (6, Pitch::CSharp, 3, "a"),
            (8, Pitch::CSharp, 2, "a"),
            (10, Pitch::GSharp, 2, ""),
            (11, Pitch::CSharp, 2, ""),
            (14, Pitch::CSharp, 3, ""),
        ]),
        // 14 — A baião variation.
        bass(&[
            (0, Pitch::A, 2, "a"),
            (2, Pitch::A, 2, ""),
            (3, Pitch::E, 2, ""),
            (6, Pitch::A, 3, "a"),
            (8, Pitch::A, 2, "a"),
            (10, Pitch::E, 2, ""),
            (11, Pitch::A, 2, ""),
            (14, Pitch::A, 3, ""),
        ]),
        // 15 — B7 baião variation.
        bass(&[
            (0, Pitch::B, 2, "a"),
            (2, Pitch::B, 2, ""),
            (3, Pitch::FSharp, 2, ""),
            (6, Pitch::B, 3, "a"),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::FSharp, 2, ""),
            (11, Pitch::B, 2, ""),
            (14, Pitch::B, 3, ""),
        ]),
    ];

    // VIOLAO — nylon guitar. Every pattern states the full chord (no passing tones).
    // Slots 0-3 intro half-time arpeggios Bm/G/D/A (even steps, length 2); 4-7 bridge half-time E/C#m/A/B7;
    // 8-11 xote comping D/Bm/G/A; 12-15 baião levada E/C#m/A/B7.
    let violao_d = [
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
    ];
    let violao_bm = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let violao_g = [(Pitch::G, 2), (Pitch::D, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let violao_a = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
    ];
    let violao_e = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
    ];
    let violao_csm = [
        (Pitch::CSharp, 3),
        (Pitch::GSharp, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let violao_b7 = [
        (Pitch::B, 2),
        (Pitch::DSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let violao_patterns = vec![
        // 0 — Bm intro half-time arpeggio.
        broken_chord(&violao_bm, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 92),
        // 1 — G intro half-time arpeggio.
        broken_chord(&violao_g, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 90),
        // 2 — D intro half-time arpeggio.
        broken_chord(&violao_d, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 92),
        // 3 — A intro half-time arpeggio.
        broken_chord(&violao_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 90),
        // 4 — E bridge half-time arpeggio.
        broken_chord(&violao_e, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 92),
        // 5 — C#m bridge half-time arpeggio.
        broken_chord(&violao_csm, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 90),
        // 6 — A bridge half-time strum.
        stab_chords(&violao_a, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 92),
        // 7 — B7 bridge half-time strum.
        stab_chords(&violao_b7, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 92),
        // 8 — D xote comping, sixteenth arpeggio.
        broken_chord(
            &violao_d,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            1,
            92,
        ),
        // 9 — Bm xote comping.
        broken_chord(&violao_bm, &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14], 1, 92),
        // 10 — G xote offbeat comping stabs.
        stab_chords(&violao_g, &[0, 2, 3, 6, 8, 10, 11, 14], 1, 94),
        // 11 — A xote comping.
        broken_chord(&violao_a, &[0, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14, 15], 1, 92),
        // 12 — E baião levada, driving sixteenth arpeggio.
        broken_chord(
            &violao_e,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            1,
            98,
        ),
        // 13 — C#m baião offbeat stabs.
        stab_chords(&violao_csm, &[0, 2, 3, 6, 8, 10, 11, 14], 1, 98),
        // 14 — A baião comping.
        broken_chord(&violao_a, &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14], 1, 98),
        // 15 — B7 baião syncopated stabs.
        stab_chords(&violao_b7, &[0, 2, 4, 6, 7, 8, 10, 12, 14, 15], 1, 100),
    ];

    // VIOLINO — SOLO VIOLIN (`Orchestral` bank): intro eight-bar half-time melody (slots 0-7, one bar each on even
    // steps with long lengths), bridge E/C#m/A/B7 melody repeated twice (slots 8-11), baião answering phrases
    // E/C#m/A/B7 (slots 12-15). Silent in the xote sections.
    let violin_intro_0 = note_bar(&[
        (0, Pitch::B, 4, 4, 100, true),
        (4, Pitch::D, 5, 2, 92, false),
        (6, Pitch::CSharp, 5, 2, 88, false),
        (8, Pitch::B, 4, 2, 94, false),
        (10, Pitch::A, 4, 2, 88, false),
        (12, Pitch::FSharp, 4, 4, 92, false),
    ]);
    let violin_intro_1 = note_bar(&[
        (0, Pitch::G, 4, 4, 96, true),
        (4, Pitch::B, 4, 2, 90, false),
        (6, Pitch::A, 4, 2, 86, false),
        (8, Pitch::G, 4, 2, 92, false),
        (10, Pitch::D, 5, 2, 90, false),
        (12, Pitch::B, 4, 4, 90, false),
    ]);
    let violin_intro_2 = note_bar(&[
        (0, Pitch::D, 5, 4, 100, true),
        (4, Pitch::A, 4, 2, 92, false),
        (6, Pitch::B, 4, 2, 88, false),
        (8, Pitch::A, 4, 2, 92, false),
        (10, Pitch::FSharp, 4, 2, 88, false),
        (12, Pitch::D, 5, 4, 94, false),
    ]);
    let violin_intro_3 = note_bar(&[
        (0, Pitch::A, 4, 4, 98, true),
        (4, Pitch::CSharp, 5, 2, 92, false),
        (6, Pitch::B, 4, 2, 88, false),
        (8, Pitch::A, 4, 2, 92, false),
        (10, Pitch::E, 4, 2, 86, false),
        (12, Pitch::CSharp, 5, 4, 92, false),
    ]);
    let violin_intro_4 = note_bar(&[
        (0, Pitch::FSharp, 5, 4, 100, true),
        (4, Pitch::E, 5, 2, 92, false),
        (6, Pitch::D, 5, 2, 88, false),
        (8, Pitch::B, 4, 2, 92, false),
        (10, Pitch::CSharp, 5, 2, 88, false),
        (12, Pitch::D, 5, 4, 92, false),
    ]);
    let violin_intro_5 = note_bar(&[
        (0, Pitch::D, 5, 4, 98, true),
        (4, Pitch::B, 4, 2, 90, false),
        (6, Pitch::A, 4, 2, 86, false),
        (8, Pitch::G, 4, 2, 90, false),
        (10, Pitch::B, 4, 2, 88, false),
        (12, Pitch::D, 5, 4, 92, false),
    ]);
    let violin_intro_6 = note_bar(&[
        (0, Pitch::FSharp, 5, 4, 100, true),
        (4, Pitch::E, 5, 2, 92, false),
        (6, Pitch::D, 5, 2, 88, false),
        (8, Pitch::A, 4, 2, 92, false),
        (10, Pitch::B, 4, 2, 88, false),
        (12, Pitch::A, 4, 4, 90, false),
    ]);
    let violin_intro_7 = note_bar(&[
        (0, Pitch::E, 5, 4, 98, true),
        (4, Pitch::CSharp, 5, 2, 90, false),
        (6, Pitch::B, 4, 2, 86, false),
        (8, Pitch::A, 4, 2, 90, false),
        (10, Pitch::FSharp, 4, 2, 86, false),
        (12, Pitch::E, 4, 4, 90, false),
    ]);
    let violin_bridge_8 = note_bar(&[
        (0, Pitch::E, 5, 4, 98, true),
        (4, Pitch::B, 4, 2, 92, false),
        (6, Pitch::CSharp, 5, 2, 88, false),
        (8, Pitch::B, 4, 2, 94, false),
        (10, Pitch::GSharp, 4, 2, 88, false),
        (12, Pitch::B, 4, 4, 92, false),
    ]);
    let violin_bridge_9 = note_bar(&[
        (0, Pitch::CSharp, 5, 4, 98, true),
        (4, Pitch::E, 5, 2, 92, false),
        (6, Pitch::FSharp, 5, 2, 90, false),
        (8, Pitch::E, 5, 2, 94, false),
        (10, Pitch::CSharp, 5, 2, 88, false),
        (12, Pitch::GSharp, 4, 4, 90, false),
    ]);
    let violin_bridge_10 = note_bar(&[
        (0, Pitch::A, 4, 4, 96, true),
        (4, Pitch::E, 5, 2, 92, false),
        (6, Pitch::CSharp, 5, 2, 88, false),
        (8, Pitch::FSharp, 4, 2, 92, false),
        (10, Pitch::A, 4, 2, 88, false),
        (12, Pitch::E, 5, 4, 94, false),
    ]);
    let violin_bridge_11 = note_bar(&[
        (0, Pitch::B, 4, 4, 98, true),
        (4, Pitch::DSharp, 5, 2, 92, false),
        (6, Pitch::FSharp, 5, 2, 90, false),
        (8, Pitch::A, 4, 2, 92, false),
        (10, Pitch::FSharp, 4, 2, 86, false),
        (12, Pitch::DSharp, 5, 4, 94, false),
    ]);
    let violin_baiao_12 = note_bar(&[
        (0, Pitch::E, 5, 2, 104, true),
        (2, Pitch::B, 4, 1, 92, false),
        (3, Pitch::GSharp, 4, 1, 88, false),
        (4, Pitch::B, 4, 2, 96, false),
        (6, Pitch::CSharp, 5, 1, 90, false),
        (7, Pitch::B, 4, 1, 88, false),
        (8, Pitch::GSharp, 4, 2, 94, false),
        (10, Pitch::E, 4, 1, 88, false),
        (11, Pitch::FSharp, 4, 1, 88, false),
        (12, Pitch::GSharp, 4, 2, 94, false),
        (14, Pitch::B, 4, 2, 96, false),
    ]);
    let violin_baiao_13 = note_bar(&[
        (0, Pitch::CSharp, 5, 2, 104, true),
        (2, Pitch::GSharp, 4, 1, 92, false),
        (3, Pitch::E, 4, 1, 88, false),
        (4, Pitch::GSharp, 4, 2, 96, false),
        (6, Pitch::B, 4, 1, 90, false),
        (7, Pitch::CSharp, 5, 1, 90, false),
        (8, Pitch::E, 5, 2, 98, false),
        (10, Pitch::CSharp, 5, 1, 92, false),
        (11, Pitch::B, 4, 1, 88, false),
        (12, Pitch::GSharp, 4, 2, 94, false),
        (14, Pitch::E, 4, 2, 92, false),
    ]);
    let violin_baiao_14 = note_bar(&[
        (0, Pitch::A, 4, 2, 102, true),
        (2, Pitch::CSharp, 5, 1, 92, false),
        (3, Pitch::E, 5, 1, 92, false),
        (4, Pitch::CSharp, 5, 2, 98, false),
        (6, Pitch::B, 4, 1, 90, false),
        (7, Pitch::A, 4, 1, 88, false),
        (8, Pitch::E, 4, 2, 94, false),
        (10, Pitch::FSharp, 4, 1, 88, false),
        (11, Pitch::GSharp, 4, 1, 90, false),
        (12, Pitch::A, 4, 2, 96, false),
        (14, Pitch::CSharp, 5, 2, 98, false),
    ]);
    let violin_baiao_15 = note_bar(&[
        (0, Pitch::B, 4, 2, 104, true),
        (2, Pitch::DSharp, 5, 1, 94, false),
        (3, Pitch::FSharp, 5, 1, 94, false),
        (4, Pitch::FSharp, 5, 2, 100, false),
        (6, Pitch::DSharp, 5, 1, 92, false),
        (7, Pitch::B, 4, 1, 88, false),
        (8, Pitch::A, 4, 2, 96, false),
        (10, Pitch::FSharp, 4, 1, 90, false),
        (11, Pitch::DSharp, 4, 1, 90, false),
        (12, Pitch::B, 4, 2, 96, false),
        (14, Pitch::FSharp, 4, 2, 94, false),
    ]);
    let violin_patterns = vec![
        violin_intro_0,
        violin_intro_1,
        violin_intro_2,
        violin_intro_3,
        violin_intro_4,
        violin_intro_5,
        violin_intro_6,
        violin_intro_7,
        violin_bridge_8,
        violin_bridge_9,
        violin_bridge_10,
        violin_bridge_11,
        violin_baiao_12,
        violin_baiao_13,
        violin_baiao_14,
        violin_baiao_15,
    ];

    // SANFONA — dry-tuned accordion: xote melody D/Bm/G/A (slots 0-3), xote comping (4-7), baião melody
    // E/C#m/A/B7 (8-11), baião comping/countermelody (12-15). Every comping pattern uses the chord tones only.
    let sanfona_d = [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)];
    let sanfona_bm = [(Pitch::B, 2), (Pitch::D, 3), (Pitch::FSharp, 3)];
    let sanfona_g = [(Pitch::G, 2), (Pitch::B, 2), (Pitch::D, 3)];
    let sanfona_a = [(Pitch::A, 2), (Pitch::CSharp, 3), (Pitch::E, 3)];
    let sanfona_e = [(Pitch::E, 3), (Pitch::GSharp, 3), (Pitch::B, 3)];
    let sanfona_csm = [(Pitch::CSharp, 3), (Pitch::E, 3), (Pitch::GSharp, 3)];
    let sanfona_b7 = [
        (Pitch::B, 2),
        (Pitch::DSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let sanfona_xote_d = note_bar(&[
        (0, Pitch::D, 4, 3, 106, true),
        (3, Pitch::FSharp, 4, 1, 94, false),
        (4, Pitch::A, 4, 3, 102, false),
        (7, Pitch::B, 4, 1, 90, false),
        (8, Pitch::A, 4, 2, 100, false),
        (10, Pitch::FSharp, 4, 2, 94, false),
        (12, Pitch::E, 4, 2, 94, false),
        (14, Pitch::D, 4, 2, 98, false),
    ]);
    let sanfona_xote_bm = note_bar(&[
        (0, Pitch::B, 3, 3, 104, true),
        (3, Pitch::D, 4, 1, 94, false),
        (4, Pitch::FSharp, 4, 3, 102, false),
        (7, Pitch::E, 4, 1, 90, false),
        (8, Pitch::D, 4, 2, 100, false),
        (10, Pitch::B, 3, 2, 94, false),
        (12, Pitch::CSharp, 4, 2, 94, false),
        (14, Pitch::D, 4, 2, 98, false),
    ]);
    let sanfona_xote_g = note_bar(&[
        (0, Pitch::G, 4, 3, 108, true),
        (3, Pitch::B, 4, 1, 96, false),
        (4, Pitch::D, 5, 3, 104, false),
        (7, Pitch::B, 4, 1, 92, false),
        (8, Pitch::A, 4, 2, 100, false),
        (10, Pitch::G, 4, 2, 94, false),
        (12, Pitch::E, 4, 2, 94, false),
        (14, Pitch::D, 4, 2, 98, false),
    ]);
    let sanfona_xote_a = note_bar(&[
        (0, Pitch::A, 4, 3, 106, true),
        (3, Pitch::CSharp, 5, 1, 96, false),
        (4, Pitch::E, 5, 3, 104, false),
        (7, Pitch::CSharp, 5, 1, 92, false),
        (8, Pitch::B, 4, 2, 100, false),
        (10, Pitch::A, 4, 2, 94, false),
        (12, Pitch::E, 4, 2, 94, false),
        (14, Pitch::CSharp, 4, 2, 98, false),
    ]);
    let sanfona_baiao_e = note_bar(&[
        (0, Pitch::E, 4, 2, 106, true),
        (2, Pitch::GSharp, 4, 1, 94, false),
        (3, Pitch::B, 4, 3, 104, false),
        (6, Pitch::GSharp, 4, 2, 96, false),
        (8, Pitch::E, 4, 2, 100, false),
        (10, Pitch::FSharp, 4, 2, 94, false),
        (12, Pitch::GSharp, 4, 2, 98, false),
        (14, Pitch::B, 4, 2, 100, false),
    ]);
    let sanfona_baiao_csm = note_bar(&[
        (0, Pitch::CSharp, 4, 2, 104, true),
        (2, Pitch::E, 4, 1, 94, false),
        (3, Pitch::GSharp, 4, 3, 102, false),
        (6, Pitch::E, 4, 2, 96, false),
        (8, Pitch::CSharp, 4, 2, 100, false),
        (10, Pitch::B, 3, 2, 92, false),
        (12, Pitch::CSharp, 4, 2, 96, false),
        (14, Pitch::E, 4, 2, 98, false),
    ]);
    let sanfona_baiao_a = note_bar(&[
        (0, Pitch::A, 3, 2, 104, true),
        (2, Pitch::CSharp, 4, 1, 94, false),
        (3, Pitch::E, 4, 3, 102, false),
        (6, Pitch::CSharp, 4, 2, 96, false),
        (8, Pitch::A, 4, 2, 102, false),
        (10, Pitch::GSharp, 4, 2, 96, false),
        (12, Pitch::A, 4, 2, 100, false),
        (14, Pitch::E, 4, 2, 98, false),
    ]);
    let sanfona_baiao_b7 = note_bar(&[
        (0, Pitch::B, 3, 2, 106, true),
        (2, Pitch::DSharp, 4, 1, 96, false),
        (3, Pitch::FSharp, 4, 3, 104, false),
        (6, Pitch::A, 4, 2, 98, false),
        (8, Pitch::FSharp, 4, 2, 100, false),
        (10, Pitch::DSharp, 4, 2, 96, false),
        (12, Pitch::B, 3, 2, 98, false),
        (14, Pitch::A, 3, 2, 94, false),
    ]);
    let sanfona_patterns = vec![
        // 0 — D xote melody.
        sanfona_xote_d,
        // 1 — Bm xote melody.
        sanfona_xote_bm,
        // 2 — G xote melody.
        sanfona_xote_g,
        // 3 — A xote melody.
        sanfona_xote_a,
        // 4 — D xote comping, offbeat chord stabs.
        stab_chords(&sanfona_d, &[0, 2, 3, 6, 8, 10, 11, 14], 1, 98),
        // 5 — Bm xote comping, flowing arpeggio.
        broken_chord(
            &sanfona_bm,
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14],
            1,
            96,
        ),
        // 6 — G xote comping, chord pulses.
        stab_chords(&sanfona_g, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 98),
        // 7 — A xote comping, broken chord.
        broken_chord(&sanfona_a, &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14], 1, 98),
        // 8 — E baião melody.
        sanfona_baiao_e,
        // 9 — C#m baião melody.
        sanfona_baiao_csm,
        // 10 — A baião melody.
        sanfona_baiao_a,
        // 11 — B7 baião melody.
        sanfona_baiao_b7,
        // 12 — E baião comping/countermelody.
        stab_chords(&sanfona_e, &[0, 1, 3, 4, 6, 8, 10, 12, 14], 1, 102),
        // 13 — C#m baião comping arpeggio.
        broken_chord(&sanfona_csm, &[0, 2, 3, 4, 6, 8, 10, 11, 12, 14], 1, 100),
        // 14 — A baião comping.
        stab_chords(&sanfona_a, &[0, 2, 3, 6, 8, 10, 11, 14], 2, 102),
        // 15 — B7 baião comping arpeggio.
        broken_chord(
            &sanfona_b7,
            &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14],
            1,
            102,
        ),
    ];

    // CORO — wordless choir: held full chords per section. Slots 0-3 intro Bm/G/D/A, 4-7 bridge E/C#m/A/B7,
    // 8-11 xote chorus D/Bm/G/A, 12-15 baião responses E/C#m/A/B7. Different voicings per section keep every
    // pattern distinct while each states exactly its chord.
    let choir_bm_intro = [
        (Pitch::B, 2),
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
    ];
    let choir_g_intro = [(Pitch::G, 2), (Pitch::B, 2), (Pitch::D, 3), (Pitch::G, 3)];
    let choir_d_intro = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let choir_a_intro = [
        (Pitch::A, 2),
        (Pitch::CSharp, 3),
        (Pitch::E, 3),
        (Pitch::A, 3),
    ];
    let choir_e_bridge = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
    ];
    let choir_csm_bridge = [
        (Pitch::CSharp, 3),
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::CSharp, 4),
    ];
    let choir_a_bridge = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
    ];
    let choir_b7_bridge = [
        (Pitch::B, 2),
        (Pitch::DSharp, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
    ];
    let choir_d_chorus = [
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
        (Pitch::D, 5),
    ];
    let choir_bm_chorus = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::B, 4),
    ];
    let choir_g_chorus = [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::G, 4)];
    let choir_a_chorus = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let choir_e_baiao = [
        (Pitch::E, 3),
        (Pitch::B, 3),
        (Pitch::E, 4),
        (Pitch::GSharp, 4),
    ];
    let choir_csm_baiao = [
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::GSharp, 4),
        (Pitch::CSharp, 5),
    ];
    let choir_a_baiao = [
        (Pitch::A, 3),
        (Pitch::E, 4),
        (Pitch::A, 4),
        (Pitch::CSharp, 5),
    ];
    let choir_b7_baiao = [
        (Pitch::B, 3),
        (Pitch::DSharp, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let choir_patterns = vec![
        held_chord(&choir_bm_intro, 82),
        held_chord(&choir_g_intro, 82),
        held_chord(&choir_d_intro, 82),
        held_chord(&choir_a_intro, 82),
        held_chord(&choir_e_bridge, 78),
        held_chord(&choir_csm_bridge, 78),
        held_chord(&choir_a_bridge, 78),
        held_chord(&choir_b7_bridge, 78),
        held_chord(&choir_d_chorus, 88),
        held_chord(&choir_bm_chorus, 88),
        held_chord(&choir_g_chorus, 88),
        held_chord(&choir_a_chorus, 88),
        held_chord(&choir_e_baiao, 86),
        held_chord(&choir_csm_baiao, 86),
        held_chord(&choir_a_baiao, 86),
        held_chord(&choir_b7_baiao, 86),
    ];

    // CAVAQUINHO — bright offbeat stabs and strums, full chord voicings in a high register.
    // Slots 0-3 xote verse stabs D/Bm/G/A; 4-7 xote chorus strums D/Bm/G/A; 8-11 baião stabs E/C#m/A/B7;
    // 12-15 baião fills E/C#m/A/B7.
    let cava_d = [
        (Pitch::D, 3),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];
    let cava_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let cava_g = [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let cava_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    let cava_e = [(Pitch::E, 3), (Pitch::GSharp, 3), (Pitch::B, 3)];
    let cava_csm = [(Pitch::CSharp, 3), (Pitch::E, 3), (Pitch::GSharp, 3)];
    let cava_b7 = [
        (Pitch::B, 3),
        (Pitch::DSharp, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let cavaquinho_patterns = vec![
        // 0 — D xote verse offbeat stabs.
        stab_chords(&cava_d, &[2, 6, 10, 14], 1, 96),
        // 1 — Bm xote verse syncopated stabs.
        stab_chords(&cava_bm, &[2, 3, 6, 10, 11, 14], 1, 96),
        // 2 — G xote verse stabs.
        stab_chords(&cava_g, &[2, 6, 8, 10, 14], 1, 94),
        // 3 — A xote verse stabs.
        stab_chords(&cava_a, &[2, 4, 6, 10, 14], 1, 96),
        // 4 — D xote chorus strums.
        stab_chords(&cava_d, &[0, 2, 3, 6, 8, 10, 11, 14], 1, 102),
        // 5 — Bm xote chorus strums.
        stab_chords(&cava_bm, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 102),
        // 6 — G xote chorus strums.
        stab_chords(&cava_g, &[0, 2, 3, 4, 6, 8, 10, 11, 14], 1, 102),
        // 7 — A xote chorus strums.
        stab_chords(&cava_a, &[0, 2, 4, 6, 7, 8, 10, 12, 14], 1, 104),
        // 8 — E baião stabs.
        stab_chords(&cava_e, &[0, 2, 3, 6, 8, 10, 11, 14], 1, 102),
        // 9 — C#m baião stabs.
        stab_chords(&cava_csm, &[2, 6, 8, 10, 14], 1, 100),
        // 10 — A baião stabs.
        stab_chords(&cava_a, &[0, 3, 4, 6, 8, 11, 12, 14], 1, 102),
        // 11 — B7 baião stabs.
        stab_chords(&cava_b7, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 12 — E baião fill.
        stab_chords(&cava_e, &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14], 1, 104),
        // 13 — C#m baião fill.
        stab_chords(
            &cava_csm,
            &[0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15],
            1,
            104,
        ),
        // 14 — A baião fill.
        stab_chords(&cava_a, &[0, 1, 2, 4, 6, 8, 10, 11, 12, 14], 1, 106),
        // 15 — B7 baião fill.
        stab_chords(&cava_b7, &[0, 1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 14], 1, 108),
    ];

    // The 80-bar form: every lane follows the one chord per bar progression, and each slot map matches its section.
    let mut arrangement = Arrangement::default();
    let form_of = |built: Vec<Vec<Option<usize>>>| -> Vec<Option<usize>> {
        built.into_iter().flatten().collect()
    };
    let slots_for = |bars: &[Chord], table: SlotTable| -> Vec<Option<usize>> {
        bars.iter()
            .map(|&chord| {
                let (_, slot) = table
                    .iter()
                    .find(|&&(mapped, _)| mapped == chord)
                    .unwrap_or_else(|| panic!("no slot for chord {}", chord.name()));
                Some(*slot)
            })
            .collect()
    };
    let lane_len = |form: &[Option<usize>], expected: usize| {
        assert_eq!(form.len(), expected, "form length");
    };

    // Drums: 8-15→0, 16-21→1, 22→3, 23-30→2, 31→3, 32-38→1, 39→4, 40-46→5, 47→6, 48-51→7, 52-55→8,
    // 56-59→9, 60-63→10, 64-67→11, 68-71→12, 72-77→13, 78→14, 79→15.
    let drum_segments: Vec<(Option<usize>, usize)> = vec![
        (None, 8),
        (Some(0), 8),
        (Some(1), 6),
        (Some(3), 1),
        (Some(2), 8),
        (Some(3), 1),
        (Some(1), 7),
        (Some(4), 1),
        (Some(5), 7),
        (Some(6), 1),
        (Some(7), 4),
        (Some(8), 4),
        (Some(9), 4),
        (Some(10), 4),
        (Some(11), 4),
        (Some(12), 4),
        (Some(13), 6),
        (Some(14), 1),
        (Some(15), 1),
    ];
    let drum_form = form(&drum_segments);
    assert_eq!(drum_form.len(), 80, "drums form");

    // Bass: silent intro/bridge and the bar-39 breque stop; xote base 8-23 and 32-38 and 72-79; chorus variation
    // 24-31; baião base 48-59; baião variation 60-71.
    let bass_form = form_of(vec![
        vec![None; 8],
        slots_for(&chords[8..24], XOTE_BASE_SLOTS),
        slots_for(&chords[24..32], XOTE_CHORUS_SLOTS),
        slots_for(&chords[32..39], XOTE_BASE_SLOTS),
        vec![None; 1],
        vec![None; 8],
        slots_for(&chords[48..60], BAIAO_BASE_SLOTS),
        slots_for(&chords[60..72], BAIAO_VARIATION_SLOTS),
        slots_for(&chords[72..80], XOTE_BASE_SLOTS),
    ]);
    lane_len(&bass_form, 80);

    // Violão: every bar by chord; intro 0-7 intro slots, bridge 40-47 bridge slots, xote 8-38 and 72-79 top slots,
    // baião 48-71 variation slots; rests on the bar-39 breque.
    let violao_form = form_of(vec![
        slots_for(&chords[0..8], INTRO_SLOTS),
        slots_for(&chords[8..24], XOTE_TOP_SLOTS),
        slots_for(&chords[24..32], XOTE_TOP_SLOTS),
        slots_for(&chords[32..39], XOTE_TOP_SLOTS),
        vec![None; 1],
        slots_for(&chords[40..48], BRIDGE_SLOTS),
        slots_for(&chords[48..72], BAIAO_VARIATION_SLOTS),
        slots_for(&chords[72..80], XOTE_TOP_SLOTS),
    ]);
    lane_len(&violao_form, 80);

    // Violin: intro 0-7 one melody bar per slot 0-7; silent 8-39; bridge 40-47 slots 8-11 by chord;
    // silent 48-63; baião answers 64-71 slots 12-15 by chord; silent 72-79.
    let mut violin_form: Vec<Option<usize>> = (0..8).map(Some).collect();
    violin_form.extend(vec![None; 32]);
    violin_form.extend(slots_for(&chords[40..48], BAIAO_BASE_SLOTS));
    violin_form.extend(vec![None; 16]);
    violin_form.extend(slots_for(&chords[64..72], BAIAO_VARIATION_SLOTS));
    violin_form.extend(vec![None; 8]);
    lane_len(&violin_form, 80);

    // Sanfona: silent intro/bridge and the bar-39 breque stop; xote melody 8-31 and 36-38 and 72-79; xote comping
    // 32-35; baião melody 48-59 and 68-71; baião comping 60-67.
    let sanfona_form = form_of(vec![
        vec![None; 8],
        slots_for(&chords[8..24], XOTE_BASE_SLOTS),
        slots_for(&chords[24..32], XOTE_BASE_SLOTS),
        slots_for(&chords[32..36], XOTE_CHORUS_SLOTS),
        slots_for(&chords[36..39], XOTE_BASE_SLOTS),
        vec![None; 1],
        vec![None; 8],
        slots_for(&chords[48..60], BAIAO_BASE_SLOTS),
        slots_for(&chords[60..68], BAIAO_VARIATION_SLOTS),
        slots_for(&chords[68..72], BAIAO_BASE_SLOTS),
        slots_for(&chords[72..80], XOTE_BASE_SLOTS),
    ]);
    lane_len(&sanfona_form, 80);

    // Choir: intro pads 0-7 (slots 0-3 Bm/G/D/A), silent 8-23, chorus pads 24-31 (8-11), silent 32-39,
    // bridge pads 40-47 (4-7 E/C#m/A/B7), silent 48-63, baião response pads 64-71 (12-15), silent 72-79.
    let choir_form = form_of(vec![
        slots_for(&chords[0..8], INTRO_SLOTS),
        vec![None; 16],
        slots_for(&chords[24..32], XOTE_TOP_SLOTS),
        vec![None; 8],
        slots_for(&chords[40..48], BRIDGE_SLOTS),
        vec![None; 16],
        slots_for(&chords[64..72], BAIAO_VARIATION_SLOTS),
        vec![None; 8],
    ]);
    lane_len(&choir_form, 80);

    // Cavaquinho: silent intro/bridge and the bar-39 breque stop; verse stabs 8-23 (0-3), chorus strums 24-38 and
    // 72-79 (4-7), baião stabs 48-63 (8-11), baião fills 64-71 (12-15).
    let cavaquinho_form = form_of(vec![
        vec![None; 8],
        slots_for(&chords[8..24], XOTE_BASE_SLOTS),
        slots_for(&chords[24..32], XOTE_CHORUS_SLOTS),
        slots_for(&chords[32..39], XOTE_CHORUS_SLOTS),
        vec![None; 1],
        vec![None; 8],
        slots_for(&chords[48..64], BAIAO_BASE_SLOTS),
        slots_for(&chords[64..72], BAIAO_VARIATION_SLOTS),
        slots_for(&chords[72..80], XOTE_CHORUS_SLOTS),
    ]);
    lane_len(&cavaquinho_form, 80);

    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &violao_form);
    place_form(&mut arrangement, 4, &violin_form);
    place_form(&mut arrangement, 5, &sanfona_form);
    place_form(&mut arrangement, 6, &choir_form);
    place_form(&mut arrangement, 7, &cavaquinho_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in lane order. Compressors sit on drums, bass, guitar, sanfona and cavaquinho; violin and choir run
    // chorus. Every strip feeds the rack's warm room and light eighth-note echo, with the acoustic stage spread
    // across the stereo field.
    let mut drum_device = saved_device(
        1,
        DeviceKind::Drums,
        "FORRO TRIO",
        bank_of(&drum_patterns),
        0.72,
    );
    drum_device.kit = Some("Forro".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.58, 0.50, 0.46],
            [true, false],
        ),
        0.82,
        [0.18, 0.0],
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
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::PolySampler,
        "BAIXO",
        bank_of(&bass_patterns),
        0.70,
    );
    bass_device.sampler.patch = Some("BAIXO".to_string());
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.50, 0.46],
            [true, false],
        ),
        0.78,
        [0.06, 0.0],
    );
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut violao_device = saved_device(
        3,
        DeviceKind::PolySampler,
        "VIOLAO",
        bank_of(&violao_patterns),
        0.58,
    );
    violao_device.sampler.patch = Some("VIOLAO".to_string());
    violao_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.54, 0.48, 0.50],
            [true, false],
        ),
        0.74,
        [0.34, 0.10],
    );
    violao_device.mix.pan = -0.12;
    violao_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut violin_device = saved_device(
        4,
        DeviceKind::PolySampler,
        "VIOLINO",
        bank_of(&violin_patterns),
        0.54,
    );
    violin_device.sampler.patch = Some("SOLO VIOLIN".to_string());
    violin_device.amp_env = Some(SavedAmpEnv::from_settings(AmpEnvSettings {
        attack: 0.08,
        decay: 0.25,
        sustain: 0.88,
        release: 0.22,
    }));
    violin_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.44, 0.64],
            [false, false],
        ),
        0.60,
        [0.42, 0.14],
    );
    violin_device.mix.pan = 0.14;
    violin_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut sanfona_device = saved_device(
        5,
        DeviceKind::PolySampler,
        "SANFONA",
        bank_of(&sanfona_patterns),
        0.52,
    );
    sanfona_device.sampler.patch = Some("SANFONA".to_string());
    sanfona_device.amp_env = Some(SavedAmpEnv::from_settings(AmpEnvSettings {
        attack: 0.06,
        decay: 0.20,
        sustain: 0.90,
        release: 0.16,
    }));
    sanfona_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.48],
            [true, false],
        ),
        0.76,
        [0.24, 0.12],
    );
    sanfona_device.mix.pan = -0.04;
    sanfona_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut choir_device = saved_device(
        6,
        DeviceKind::PolySampler,
        "CORO",
        bank_of(&choir_patterns),
        0.44,
    );
    choir_device.sampler.patch = Some("CORO".to_string());
    choir_device.amp_env = Some(SavedAmpEnv::from_settings(AmpEnvSettings {
        attack: 0.12,
        decay: 0.30,
        sustain: 0.85,
        release: 0.34,
    }));
    choir_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.40, 0.60],
            [false, false],
        ),
        0.56,
        [0.48, 0.08],
    );
    choir_device.mix.pan = 0.06;
    choir_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let mut cavaquinho_device = saved_device(
        7,
        DeviceKind::PolySampler,
        "CAVAQUINHO",
        bank_of(&cavaquinho_patterns),
        0.40,
    );
    cavaquinho_device.sampler.patch = Some("CAVAQUINHO".to_string());
    cavaquinho_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.52, 0.46, 0.44],
            [true, false],
        ),
        0.70,
        [0.22, 0.12],
    );
    cavaquinho_device.mix.pan = 0.22;
    cavaquinho_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 7,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.60), (64, 0.42), (95, 0.58)],
        )],
    }];

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.72, 0.45, 0.08],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.22, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.53,
        eq_mid: 0.50,
        eq_high: 0.46,
    };

    let t = |bar: u32| bar * TICKS_PER_BAR;
    let end = t(80);
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.80),
                (t(8), 0.84),
                (t(24), 0.86),
                (t(32), 0.88),
                (t(40), 0.82),
                (t(48), 0.88),
                (t(56), 0.90),
                (t(64), 0.92),
                (t(72), 0.86),
                (end, 0.82),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.50),
                (t(8), 0.60),
                (t(24), 0.66),
                (t(32), 0.70),
                (t(40), 0.78),
                (t(48), 0.66),
                (t(64), 0.72),
                (t(72), 0.62),
                (end, 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.44),
                (t(32), 0.40),
                (t(40), 0.34),
                (t(48), 0.46),
                (t(64), 0.40),
                (t(72), 0.44),
                (end, 0.48),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.26),
                (t(32), 0.30),
                (t(40), 0.24),
                (t(48), 0.30),
                (t(64), 0.34),
                (t(72), 0.28),
                (end, 0.20),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.50),
                (t(24), 0.58),
                (t(48), 0.54),
                (t(64), 0.62),
                (end, 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEqBand { band: EqBand::Low },
            &[
                (t(0), 0.53),
                (t(8), 0.55),
                (t(40), 0.52),
                (t(48), 0.55),
                (t(64), 0.54),
                (end, 0.53),
            ],
        ),
        lane(
            AutomationTarget::RackEqBand { band: EqBand::High },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(40), 0.42),
                (t(48), 0.48),
                (t(64), 0.47),
                (end, 0.46),
            ],
        ),
    ]);

    // The baião is straight for its whole 24 bars: hold 0.03 through bar 71, then step to the final xote's swing at
    // bar 72. The one-tick ramp from bar 71's last tick is the step; no bar in 48..=71 is part-way through it.
    let swing_points = [
        (t(0), 0.26),
        (t(8), 0.32),
        (t(24), 0.33),
        (t(32), 0.32),
        (t(40), 0.26),
        (t(48), 0.03),
        (t(72) - 1, 0.03),
        (t(72), 0.30),
        (end, 0.30),
    ];

    arrangement.track_mut_or_insert(1).automation.extend([
        lane(AutomationTarget::Swing { device: 1 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.50),
                (t(8), 0.50),
                (t(40), 0.49),
                (t(48), 0.51),
                (t(72), 0.50),
                (end, 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.72),
                (t(8), 0.80),
                (t(24), 0.82),
                (t(32), 0.80),
                (t(40), 0.70),
                (t(48), 0.84),
                (t(64), 0.86),
                (t(72), 0.80),
                (end, 0.80),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.18),
                (t(8), 0.16),
                (t(24), 0.18),
                (t(32), 0.16),
                (t(40), 0.30),
                (t(48), 0.16),
                (t(64), 0.14),
                (t(72), 0.18),
                (end, 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.56),
                (t(8), 0.58),
                (t(24), 0.60),
                (t(32), 0.58),
                (t(40), 0.52),
                (t(48), 0.60),
                (t(64), 0.62),
                (t(72), 0.58),
                (end, 0.56),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.46),
                (t(24), 0.48),
                (t(40), 0.40),
                (t(48), 0.50),
                (t(64), 0.52),
                (t(72), 0.46),
                (end, 0.44),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(2).automation.extend([
        lane(AutomationTarget::Swing { device: 2 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 2 },
            &[(t(0), 0.50), (t(48), 0.51), (end, 0.50)],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.76),
                (t(8), 0.80),
                (t(24), 0.84),
                (t(40), 0.74),
                (t(48), 0.84),
                (t(60), 0.86),
                (t(72), 0.80),
                (end, 0.78),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.05),
                (t(40), 0.04),
                (t(48), 0.06),
                (t(72), 0.05),
                (end, 0.05),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.54),
                (t(8), 0.56),
                (t(24), 0.58),
                (t(40), 0.50),
                (t(48), 0.58),
                (t(72), 0.56),
                (end, 0.54),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.46),
                (t(24), 0.50),
                (t(40), 0.42),
                (t(48), 0.50),
                (t(72), 0.46),
                (end, 0.44),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(24), 0.54),
                (t(40), 0.44),
                (t(48), 0.56),
                (t(64), 0.60),
                (t(72), 0.50),
                (end, 0.46),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(3).automation.extend([
        lane(AutomationTarget::Swing { device: 3 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.44),
                (t(8), 0.44),
                (t(24), 0.46),
                (t(32), 0.44),
                (t(40), 0.42),
                (t(48), 0.46),
                (t(72), 0.44),
                (end, 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.68),
                (t(8), 0.74),
                (t(24), 0.78),
                (t(40), 0.66),
                (t(48), 0.78),
                (t(64), 0.80),
                (t(72), 0.74),
                (end, 0.72),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.36),
                (t(8), 0.26),
                (t(24), 0.30),
                (t(32), 0.26),
                (t(40), 0.40),
                (t(48), 0.24),
                (t(64), 0.28),
                (t(72), 0.30),
                (end, 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.12),
                (t(8), 0.18),
                (t(24), 0.22),
                (t(40), 0.14),
                (t(48), 0.20),
                (t(72), 0.18),
                (end, 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.52),
                (t(8), 0.56),
                (t(24), 0.60),
                (t(40), 0.50),
                (t(48), 0.60),
                (t(72), 0.56),
                (end, 0.54),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(8), 0.50),
                (t(24), 0.54),
                (t(40), 0.44),
                (t(48), 0.54),
                (t(72), 0.50),
                (end, 0.48),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 3,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.46),
                (t(8), 0.54),
                (t(24), 0.60),
                (t(40), 0.48),
                (t(48), 0.58),
                (t(72), 0.54),
                (end, 0.48),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(4).automation.extend([
        lane(AutomationTarget::Swing { device: 4 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.57),
                (t(8), 0.56),
                (t(24), 0.56),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(48), 0.56),
                (t(64), 0.58),
                (t(72), 0.57),
                (end, 0.57),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.60),
                (t(8), 0.54),
                (t(24), 0.54),
                (t(32), 0.54),
                (t(40), 0.64),
                (t(48), 0.52),
                (t(64), 0.62),
                (t(72), 0.56),
                (end, 0.58),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.50),
                (t(8), 0.24),
                (t(24), 0.24),
                (t(32), 0.24),
                (t(40), 0.60),
                (t(48), 0.24),
                (t(64), 0.40),
                (t(72), 0.30),
                (end, 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.14),
                (t(8), 0.10),
                (t(40), 0.20),
                (t(48), 0.12),
                (t(64), 0.24),
                (t(72), 0.16),
                (end, 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.38),
                (t(24), 0.40),
                (t(40), 0.36),
                (t(48), 0.40),
                (t(64), 0.44),
                (t(72), 0.38),
                (end, 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.58),
                (t(8), 0.62),
                (t(24), 0.64),
                (t(40), 0.60),
                (t(48), 0.62),
                (t(64), 0.66),
                (t(72), 0.62),
                (end, 0.58),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.50),
                (t(8), 0.56),
                (t(24), 0.58),
                (t(40), 0.52),
                (t(48), 0.60),
                (t(64), 0.64),
                (t(72), 0.56),
                (end, 0.52),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(5).automation.extend([
        lane(AutomationTarget::Swing { device: 5 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.48),
                (t(8), 0.48),
                (t(24), 0.48),
                (t(40), 0.47),
                (t(48), 0.48),
                (t(72), 0.48),
                (end, 0.48),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.74),
                (t(8), 0.78),
                (t(24), 0.80),
                (t(40), 0.72),
                (t(48), 0.80),
                (t(60), 0.78),
                (t(68), 0.82),
                (t(72), 0.78),
                (end, 0.78),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.28),
                (t(8), 0.24),
                (t(24), 0.28),
                (t(32), 0.24),
                (t(40), 0.22),
                (t(48), 0.22),
                (t(60), 0.26),
                (t(72), 0.28),
                (end, 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.12),
                (t(8), 0.16),
                (t(24), 0.18),
                (t(40), 0.12),
                (t(48), 0.14),
                (t(60), 0.12),
                (t(72), 0.16),
                (end, 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.56),
                (t(8), 0.60),
                (t(24), 0.62),
                (t(40), 0.52),
                (t(48), 0.62),
                (t(60), 0.58),
                (t(72), 0.60),
                (end, 0.58),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(8), 0.50),
                (t(24), 0.52),
                (t(40), 0.42),
                (t(48), 0.52),
                (t(60), 0.48),
                (t(72), 0.50),
                (end, 0.48),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.56),
                (t(24), 0.60),
                (t(40), 0.50),
                (t(48), 0.58),
                (t(60), 0.54),
                (t(72), 0.56),
                (end, 0.52),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(6).automation.extend([
        lane(AutomationTarget::Swing { device: 6 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 6 },
            &[
                (t(0), 0.53),
                (t(8), 0.52),
                (t(24), 0.53),
                (t(40), 0.53),
                (t(48), 0.52),
                (t(64), 0.53),
                (t(72), 0.53),
                (end, 0.53),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.56),
                (t(8), 0.50),
                (t(24), 0.52),
                (t(40), 0.58),
                (t(48), 0.48),
                (t(64), 0.56),
                (t(72), 0.52),
                (end, 0.52),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.50),
                (t(8), 0.24),
                (t(24), 0.24),
                (t(40), 0.56),
                (t(48), 0.24),
                (t(64), 0.34),
                (t(72), 0.28),
                (end, 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.06),
                (t(24), 0.08),
                (t(40), 0.14),
                (t(48), 0.06),
                (t(64), 0.16),
                (t(72), 0.10),
                (end, 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.30),
                (t(8), 0.36),
                (t(24), 0.38),
                (t(40), 0.34),
                (t(48), 0.36),
                (t(64), 0.42),
                (t(72), 0.38),
                (end, 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.60),
                (t(8), 0.66),
                (t(24), 0.66),
                (t(40), 0.64),
                (t(48), 0.64),
                (t(64), 0.68),
                (t(72), 0.66),
                (end, 0.60),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(24), 0.54),
                (t(40), 0.44),
                (t(48), 0.52),
                (t(64), 0.58),
                (t(72), 0.52),
                (end, 0.46),
            ],
        ),
    ]);

    arrangement.track_mut_or_insert(7).automation.extend([
        lane(AutomationTarget::Swing { device: 7 }, &swing_points),
        lane(
            AutomationTarget::Pan { device: 7 },
            &[
                (t(0), 0.60),
                (t(8), 0.60),
                (t(24), 0.62),
                (t(32), 0.60),
                (t(40), 0.60),
                (t(48), 0.60),
                (t(64), 0.62),
                (t(72), 0.60),
                (end, 0.60),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 7, slot: 0 },
            &[
                (t(0), 0.66),
                (t(8), 0.72),
                (t(24), 0.76),
                (t(40), 0.64),
                (t(48), 0.74),
                (t(64), 0.78),
                (t(72), 0.72),
                (end, 0.70),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 7, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.20),
                (t(24), 0.28),
                (t(40), 0.24),
                (t(48), 0.22),
                (t(64), 0.30),
                (t(72), 0.26),
                (end, 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 7, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.14),
                (t(24), 0.18),
                (t(40), 0.08),
                (t(48), 0.12),
                (t(64), 0.20),
                (t(72), 0.12),
                (end, 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 7,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(8), 0.54),
                (t(24), 0.58),
                (t(40), 0.48),
                (t(48), 0.56),
                (t(64), 0.60),
                (t(72), 0.54),
                (end, 0.52),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 7,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.48),
                (t(24), 0.52),
                (t(40), 0.42),
                (t(48), 0.50),
                (t(64), 0.54),
                (t(72), 0.46),
                (end, 0.44),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 7,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.52),
                (t(24), 0.58),
                (t(40), 0.46),
                (t(48), 0.56),
                (t(64), 0.62),
                (t(72), 0.52),
                (end, 0.46),
            ],
        ),
    ]);

    // The face's static swing is the xote feel while stopped or loaded; the Swing automation lanes drive the
    // straight baião and the half-time bridge during playback.
    for device in [
        &mut drum_device,
        &mut bass_device,
        &mut violao_device,
        &mut violin_device,
        &mut sanfona_device,
        &mut choir_device,
        &mut cavaquinho_device,
    ] {
        device.swing = 0.30;
    }

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            bass_device,
            violao_device,
            violin_device,
            sanfona_device,
            choir_device,
            cavaquinho_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Xote da Lua",
        state,
    }
}

/// The harmony catalogue the one chord per bar progression is drawn from.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Chord {
    D,
    Bm,
    G,
    A,
    E,
    CSharpMinor,
    B7,
}

impl Chord {
    fn name(self) -> &'static str {
        match self {
            Chord::D => "D",
            Chord::Bm => "Bm",
            Chord::G => "G",
            Chord::A => "A",
            Chord::E => "E",
            Chord::CSharpMinor => "C#m",
            Chord::B7 => "B7",
        }
    }
}

/// A section's chord-to-bank-slot table: each chord names its own slot, so no array position carries meaning.
type SlotTable = &'static [(Chord, usize)];

/// Intro half-time arpeggios and pads, bars 0–7: Bm G D A on slots 0–3.
const INTRO_SLOTS: SlotTable = &[(Chord::Bm, 0), (Chord::G, 1), (Chord::D, 2), (Chord::A, 3)];
/// Xote base/melody/stabs: D Bm G A on slots 0–3.
const XOTE_BASE_SLOTS: SlotTable = &[(Chord::D, 0), (Chord::Bm, 1), (Chord::G, 2), (Chord::A, 3)];
/// Xote chorus variation, comping and strums: D Bm G A on slots 4–7.
const XOTE_CHORUS_SLOTS: SlotTable = &[(Chord::D, 4), (Chord::Bm, 5), (Chord::G, 6), (Chord::A, 7)];
/// Xote upper-register guitar and choir pads: D Bm G A on slots 8–11.
const XOTE_TOP_SLOTS: SlotTable = &[
    (Chord::D, 8),
    (Chord::Bm, 9),
    (Chord::G, 10),
    (Chord::A, 11),
];
/// Bridge half-time guitar and choir pads: E C#m A B7 on slots 4–7.
const BRIDGE_SLOTS: SlotTable = &[
    (Chord::E, 4),
    (Chord::CSharpMinor, 5),
    (Chord::A, 6),
    (Chord::B7, 7),
];
/// Baião base, stabs and bridge melody: E C#m A B7 on slots 8–11.
const BAIAO_BASE_SLOTS: SlotTable = &[
    (Chord::E, 8),
    (Chord::CSharpMinor, 9),
    (Chord::A, 10),
    (Chord::B7, 11),
];
/// Baião variation, comping and fills: E C#m A B7 on slots 12–15.
const BAIAO_VARIATION_SLOTS: SlotTable = &[
    (Chord::E, 12),
    (Chord::CSharpMinor, 13),
    (Chord::A, 14),
    (Chord::B7, 15),
];

/// The 80-bar form's one chord per bar: Intro (Bm G D A x2), Xote A (D Bm G A x4), Xote B (D G Bm A x2),
/// Interlude (D Bm G A x2), Bridge (E C#m A B7 x2), Baião (E C#m A B7 x6), Final (D Bm G A D G A D).
fn progression() -> Vec<Chord> {
    let mut chords = Vec::with_capacity(80);
    chords.extend([
        Chord::Bm,
        Chord::G,
        Chord::D,
        Chord::A,
        Chord::Bm,
        Chord::G,
        Chord::D,
        Chord::A,
    ]);
    for _ in 0..4 {
        chords.extend([Chord::D, Chord::Bm, Chord::G, Chord::A]);
    }
    chords.extend([
        Chord::D,
        Chord::G,
        Chord::Bm,
        Chord::A,
        Chord::D,
        Chord::G,
        Chord::Bm,
        Chord::A,
    ]);
    chords.extend([
        Chord::D,
        Chord::Bm,
        Chord::G,
        Chord::A,
        Chord::D,
        Chord::Bm,
        Chord::G,
        Chord::A,
    ]);
    chords.extend([
        Chord::E,
        Chord::CSharpMinor,
        Chord::A,
        Chord::B7,
        Chord::E,
        Chord::CSharpMinor,
        Chord::A,
        Chord::B7,
    ]);
    for _ in 0..6 {
        chords.extend([Chord::E, Chord::CSharpMinor, Chord::A, Chord::B7]);
    }
    chords.extend([
        Chord::D,
        Chord::Bm,
        Chord::G,
        Chord::A,
        Chord::D,
        Chord::G,
        Chord::A,
        Chord::D,
    ]);
    assert_eq!(chords.len(), 80, "Xote da Lua is 80 bars");
    chords
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::demo::songs;
    use crate::demo::test_support::*;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::pattern::Pattern;
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, step_midi};
    use std::collections::BTreeSet;

    /// The pitch classes each chord is allowed: the exact set a full-chord lane must state.
    fn chord_pcs(chord: Chord) -> BTreeSet<u8> {
        let pitches: &[Pitch] = match chord {
            Chord::D => &[Pitch::D, Pitch::FSharp, Pitch::A],
            Chord::Bm => &[Pitch::B, Pitch::D, Pitch::FSharp],
            Chord::G => &[Pitch::G, Pitch::B, Pitch::D],
            Chord::A => &[Pitch::A, Pitch::CSharp, Pitch::E],
            Chord::E => &[Pitch::E, Pitch::GSharp, Pitch::B],
            Chord::CSharpMinor => &[Pitch::CSharp, Pitch::E, Pitch::GSharp],
            Chord::B7 => &[Pitch::B, Pitch::DSharp, Pitch::FSharp, Pitch::A],
        };
        pitches.iter().map(|pitch| pitch.semitones()).collect()
    }

    /// The seven-note scale for the song's D-major and E-major sections.
    fn scale_pcs(name: &str) -> BTreeSet<u8> {
        let pitches: &[Pitch] = match name {
            "D" => &[
                Pitch::D,
                Pitch::E,
                Pitch::FSharp,
                Pitch::G,
                Pitch::A,
                Pitch::B,
                Pitch::CSharp,
            ],
            "E" => &[
                Pitch::E,
                Pitch::FSharp,
                Pitch::GSharp,
                Pitch::A,
                Pitch::B,
                Pitch::CSharp,
                Pitch::DSharp,
            ],
            other => panic!("unknown key {other}"),
        };
        pitches.iter().map(|pitch| pitch.semitones()).collect()
    }

    /// The scale of the section a bar sits in: D major outside the E-major bridge/baião (bars 40-71).
    fn section_scale(bar: usize) -> &'static str {
        if (40..72).contains(&bar) { "E" } else { "D" }
    }

    /// What one bank slot is allowed to play: a full chord's exact pitch classes, or a melodic section's scale.
    enum Allowed {
        Chord(Chord),
        Scale(&'static str),
    }

    /// The chord a slot table assigns to `slot`.
    fn chord_for_slot(table: SlotTable, slot: usize) -> Chord {
        table
            .iter()
            .find(|&&(_, mapped)| mapped == slot)
            .map(|&(chord, _)| chord)
            .unwrap_or_else(|| panic!("no chord on slot {slot}"))
    }

    fn allowed_for(device_index: usize, slot: usize) -> Option<Allowed> {
        let from_table = |table: SlotTable| Some(Allowed::Chord(chord_for_slot(table, slot)));
        match (device_index, slot) {
            (0, _) => None,
            (1, 0..=3) => from_table(XOTE_BASE_SLOTS),
            (1, 4..=7) => from_table(XOTE_CHORUS_SLOTS),
            (1, 8..=11) => from_table(BAIAO_BASE_SLOTS),
            (1, 12..=15) => from_table(BAIAO_VARIATION_SLOTS),
            (2, 0..=3) => from_table(INTRO_SLOTS),
            (2, 4..=7) => from_table(BRIDGE_SLOTS),
            (2, 8..=11) => from_table(XOTE_TOP_SLOTS),
            (2, 12..=15) => from_table(BAIAO_VARIATION_SLOTS),
            (3, 0..=7) => Some(Allowed::Scale("D")),
            (3, 8..=15) => Some(Allowed::Scale("E")),
            (4, 0..=3) => Some(Allowed::Scale("D")),
            (4, 4..=7) => from_table(XOTE_CHORUS_SLOTS),
            (4, 8..=11) => Some(Allowed::Scale("E")),
            (4, 12..=15) => from_table(BAIAO_VARIATION_SLOTS),
            (5, 0..=3) => from_table(INTRO_SLOTS),
            (5, 4..=7) => from_table(BRIDGE_SLOTS),
            (5, 8..=11) => from_table(XOTE_TOP_SLOTS),
            (5, 12..=15) => from_table(BAIAO_VARIATION_SLOTS),
            (6, 0..=3) => from_table(XOTE_BASE_SLOTS),
            (6, 4..=7) => from_table(XOTE_CHORUS_SLOTS),
            (6, 8..=11) => from_table(BAIAO_BASE_SLOTS),
            (6, 12..=15) => from_table(BAIAO_VARIATION_SLOTS),
            other => panic!("unexpected device/slot {other:?}"),
        }
    }

    fn allowed_pcs(allowed: &Allowed) -> BTreeSet<u8> {
        match allowed {
            Allowed::Chord(chord) => chord_pcs(*chord),
            Allowed::Scale(name) => scale_pcs(name),
        }
    }

    fn pattern_at(demo: &Demo, device: usize, bar: u32) -> Pattern {
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(device, bar)
            .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
        let ClipRef::Bank(id) = placement.clip else {
            panic!("Xote da Lua uses linked bank placements");
        };
        let slot = PatternBank::index_of(id);
        *demo
            .state
            .devices
            .iter()
            .find(|candidate| candidate.number == device)
            .expect("a live device")
            .bank
            .get(slot)
    }

    fn slot_at(demo: &Demo, device: usize, bar: u32) -> usize {
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(device, bar)
            .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
        let ClipRef::Bank(id) = placement.clip else {
            panic!("Xote da Lua uses linked bank placements");
        };
        PatternBank::index_of(id)
    }

    fn note_pcs(pattern: &Pattern) -> BTreeSet<u8> {
        pattern.notes().map(|note| note.pitch.semitones()).collect()
    }

    fn expected_progression() -> Vec<Chord> {
        progression()
    }

    #[test]
    fn xote_da_lua_is_a_seven_machine_forro_song_at_92_bpm() {
        let demo = &songs()[16];
        assert_eq!(demo.name, "Xote da Lua");
        assert_eq!(demo.state.bpm, 92.0);
        assert_eq!(demo.state.arrangement.end_bar(), 80);
        assert_eq!(demo.state.song, None, "the demo is built in, not a file");
        let seconds = 80.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 208.7).abs() < 0.2,
            "80 bars at 92 BPM is about 3:29, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "FORRO TRIO", Some("Forro"), None),
            (
                DeviceKind::PolySampler,
                "BAIXO",
                None,
                Some(("BAIXO", "forro")),
            ),
            (
                DeviceKind::PolySampler,
                "VIOLAO",
                None,
                Some(("VIOLAO", "forro")),
            ),
            (
                DeviceKind::PolySampler,
                "VIOLINO",
                None,
                Some(("SOLO VIOLIN", "orchestral")),
            ),
            (
                DeviceKind::PolySampler,
                "SANFONA",
                None,
                Some(("SANFONA", "forro")),
            ),
            (
                DeviceKind::PolySampler,
                "CORO",
                None,
                Some(("CORO", "forro")),
            ),
            (
                DeviceKind::PolySampler,
                "CAVAQUINHO",
                None,
                Some(("CAVAQUINHO", "forro")),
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
            assert!(
                (device.swing - 0.30).abs() < 1e-6,
                "device {} static swing is the xote feel while stopped",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            assert_eq!(device.kit.as_deref(), kit, "device {} kit", index + 1);
            match patch {
                Some((expected_patch, expected_bank)) => {
                    let patch = device
                        .sampler
                        .patch
                        .as_deref()
                        .unwrap_or_else(|| panic!("device {} names a patch", index + 1));
                    assert_eq!(patch, expected_patch, "device {} patch", index + 1);
                    assert_eq!(
                        crate::sampler_banks::bank_of(patch),
                        Some(expected_bank),
                        "device {} patch bank",
                        index + 1
                    );
                    assert!(
                        crate::sampler_patches::ships(patch),
                        "device {} patch ships",
                        index + 1
                    );
                    assert!(crate::sampler_patches::spec(patch).is_some());
                    assert!(crate::sampler_patches::zone_count(patch).is_some());
                }
                None => assert_eq!(device.sampler.patch, None),
            }
        }
        let kit = demo.state.devices[0]
            .kit
            .as_deref()
            .expect("the drum machine names a kit");
        assert_eq!(kit, "Forro");
        assert!(crate::kits::is_factory(kit));
        assert!(
            crate::kits::factory_kit(kit, 48_000.0).is_some(),
            "the Forro kit decodes"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6, 7]);
        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!((global.master - 0.80).abs() < 1e-6);
        assert_eq!(global.eq_low, 0.53);
        assert_eq!(global.eq_mid, 0.50);
        assert_eq!(global.eq_high, 0.46);
    }

    #[test]
    fn xote_da_lua_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[16];
        for (device_index, device) in demo.state.devices.iter().enumerate() {
            let kind = DeviceKind::from_name(&device.kind).expect("a known device kind");
            let patterns: Vec<Pattern> = (0..16).map(|slot| *device.bank.get(slot)).collect();
            for (slot, pattern) in patterns.iter().enumerate() {
                assert!(
                    pattern_audible(kind, pattern),
                    "{} slot {slot} is silent",
                    device.name
                );
                match kind {
                    DeviceKind::Drums => {
                        for step in &pattern.steps {
                            assert_eq!(
                                step.on,
                                struck(step) > 0,
                                "{} slot {slot} has a step whose on flag and hits disagree",
                                device.name
                            );
                        }
                    }
                    DeviceKind::PolySampler => {
                        let allowed = allowed_for(device_index, slot).unwrap_or_else(|| {
                            panic!("{} slot {slot} has no allowed set", device.name)
                        });
                        let allowed_pcs = allowed_pcs(&allowed);
                        let mut saw_note = false;
                        for note in pattern.notes() {
                            saw_note = true;
                            let midi = step_midi(note.pitch, note.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                allowed_pcs.contains(&note.pitch.semitones()),
                                "{} slot {slot} plays {:?}, outside its allowed set",
                                device.name,
                                note.pitch
                            );
                        }
                        assert!(saw_note, "{} slot {slot} has no notes", device.name);
                    }
                    DeviceKind::Acid
                    | DeviceKind::Sampler
                    | DeviceKind::Fm
                    | DeviceKind::Junior
                    | DeviceKind::Texzy
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy
                    | DeviceKind::Corgy => panic!("Xote da Lua has no {kind:?} device"),
                }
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
    fn xote_da_lua_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[16];
        assert_eq!(demo.state.arrangement.end_bar(), 80);
        let mut covered = [0u32; 80];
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
                assert!(placement.end_bar() <= 80);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Xote da Lua uses linked bank placements");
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
            "every bar of Xote da Lua's 80-bar form must have a placement sounding"
        );

        let present = |bar: u32, device: usize| -> bool {
            demo.state.arrangement.placement_at(device, bar).is_some()
        };
        // Intro 0-7: only violão, violin and choir sound.
        for bar in 0..8 {
            for device in [1, 2, 5, 7] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in intro bar {bar}"
                );
            }
            for device in [3, 4, 6] {
                assert!(present(bar, device), "lane {device} misses intro bar {bar}");
            }
        }
        // Xote A 8-23: drums, bass, violão, sanfona and cavaquinho; violin and choir rest.
        for bar in 8..24 {
            for device in [1, 2, 3, 5, 7] {
                assert!(present(bar, device), "lane {device} misses xote bar {bar}");
            }
            for device in [4, 6] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in xote A bar {bar}"
                );
            }
        }
        // Xote B 24-31: choir joins, violin rests.
        for bar in 24..32 {
            for device in [1, 2, 3, 5, 6, 7] {
                assert!(
                    present(bar, device),
                    "lane {device} misses xote B bar {bar}"
                );
            }
            assert!(!present(bar, 4), "violin should rest in xote B bar {bar}");
        }
        // Interlude 32-39: choir and violin rest; bar 39 is the two-beat breque stop, drums only.
        for bar in 32..39 {
            for device in [1, 2, 3, 5, 7] {
                assert!(
                    present(bar, device),
                    "lane {device} misses interlude bar {bar}"
                );
            }
            for device in [4, 6] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in interlude bar {bar}"
                );
            }
        }
        for device in [2, 3, 4, 5, 6, 7] {
            assert!(
                !present(39, device),
                "lane {device} must rest on the bar-39 breque stop"
            );
        }
        // Bridge 40-47: drums, violão, violin and choir; bass, sanfona and cavaquinho rest.
        for bar in 40..48 {
            for device in [1, 3, 4, 6] {
                assert!(
                    present(bar, device),
                    "lane {device} misses bridge bar {bar}"
                );
            }
            for device in [2, 5, 7] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in bridge bar {bar}"
                );
            }
        }
        // Baião 48-63: full band except violin and choir; 64-71 full band.
        for bar in 48..64 {
            for device in [1, 2, 3, 5, 7] {
                assert!(present(bar, device), "lane {device} misses baião bar {bar}");
            }
            for device in [4, 6] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in baião bar {bar}"
                );
            }
        }
        for bar in 64..72 {
            for device in 1..=7 {
                assert!(present(bar, device), "lane {device} misses baião bar {bar}");
            }
        }
        // Final xote 72-79: full band except violin and choir.
        for bar in 72..80 {
            for device in [1, 2, 3, 5, 7] {
                assert!(present(bar, device), "lane {device} misses final bar {bar}");
            }
            for device in [4, 6] {
                assert!(
                    !present(bar, device),
                    "lane {device} should rest in final bar {bar}"
                );
            }
        }
        // Drum landmarks: the interlude breque bar 39, the bridge pickup bar 47 and the final crash bar 79.
        assert_eq!(slot_at(demo, 1, 39), 4, "bar 39 is the breque");
        let breque = pattern_at(demo, 1, 39);
        assert!(
            pattern_audible(DeviceKind::Drums, &breque),
            "the bar-39 breque must sound in its first two beats"
        );
        for step in 8..16 {
            assert_eq!(
                struck(&breque.steps[step]),
                0,
                "the bar-39 breque must stop after two beats (step {step} has a hit)"
            );
        }
        assert!(
            (0..8).any(|step| struck(&breque.steps[step]) > 0),
            "the bar-39 breque is silent for the whole first two beats"
        );
        assert_eq!(slot_at(demo, 1, 47), 6, "bar 47 is the bridge pickup");
        assert_eq!(slot_at(demo, 1, 79), 15, "bar 79 is the final ending");
        let ending = pattern_at(demo, 1, 79);
        assert!(
            ending.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar strikes the crash"
        );
        // Bar 79 resolves on D: the chord lanes state D major and the bass sounds the tonic.
        let d_pcs = chord_pcs(Chord::D);
        for device in [3, 7] {
            assert_eq!(
                note_pcs(&pattern_at(demo, device, 79)),
                d_pcs,
                "device {device} resolves on D major at bar 79"
            );
        }
        let bass_final = pattern_at(demo, 2, 79);
        assert_eq!(
            bass_final.notes().next().map(|note| note.pitch),
            Some(Pitch::D),
            "the bass resolves on D at bar 79"
        );
        let sanfona_final = pattern_at(demo, 5, 79);
        assert!(
            note_pcs(&sanfona_final).is_subset(&scale_pcs("D"))
                && note_pcs(&sanfona_final).contains(&Pitch::D.semitones()),
            "the sanfona resolves in D major at bar 79"
        );

        // Master dynamic arc: the baião is louder than the intro and the final settles below the baião.
        let master_value_at = |tick: u32| -> f32 {
            let master = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == AutomationTarget::Master)
                .expect("the Master lane");
            let mut value = master.points[0].value;
            for point in &master.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        assert!(
            master_value_at(48 * TICKS_PER_BAR) > master_value_at(0),
            "the master rises from the intro into the baião"
        );
        assert!(
            master_value_at(64 * TICKS_PER_BAR) > master_value_at(72 * TICKS_PER_BAR),
            "the master settles into the final xote"
        );
    }

    #[test]
    fn xote_da_lua_swing_holds_the_baiao_straight_before_the_final_xote() {
        let demo = &songs()[16];
        for device in 1..=7usize {
            let lane = demo
                .state
                .arrangement
                .track(device)
                .unwrap_or_else(|| panic!("lane {device} exists"))
                .automation
                .iter()
                .find(|lane| lane.target == AutomationTarget::Swing { device })
                .unwrap_or_else(|| panic!("device {device} has a Swing lane"));
            let value_at = |tick: u32| {
                crate::automation::lane_value(lane, tick)
                    .unwrap_or_else(|| panic!("device {device} Swing lane evaluates"))
            };
            for bar in 48..=71u32 {
                for tick in [bar * TICKS_PER_BAR, bar * TICKS_PER_BAR + TICKS_PER_BAR / 2] {
                    let value = value_at(tick);
                    assert!(
                        (value - 0.03).abs() < 1e-4,
                        "device {device} bar {bar} swing is {value}: the baião must stay straight"
                    );
                }
            }
            for bar in 72..=79u32 {
                let value = value_at(bar * TICKS_PER_BAR);
                assert!(
                    (value - 0.30).abs() < 1e-4,
                    "device {device} bar {bar} swing is {value}, not the final xote's 0.30"
                );
            }
            let xote = value_at(8 * TICKS_PER_BAR);
            assert!(
                (xote - 0.32).abs() < 1e-4,
                "device {device} xote swing is {xote}, not 0.32"
            );
            let bridge = value_at(40 * TICKS_PER_BAR);
            assert!(
                (bridge - 0.26).abs() < 1e-4,
                "device {device} bridge swing is {bridge}, not 0.26"
            );
        }
    }

    #[test]
    fn xote_da_lua_harmony_agrees_with_the_progression_every_bar() {
        let demo = &songs()[16];
        let chords = expected_progression();
        assert_eq!(chords.len(), 80);
        for (bar, chord) in chords.iter().copied().enumerate() {
            let bar = bar as u32;
            let chord_set = chord_pcs(chord);

            // Full-chord lanes: violão every bar, cavaquinho and choir whenever they play.
            for device in [3usize, 6, 7] {
                if demo.state.arrangement.placement_at(device, bar).is_some() {
                    assert_eq!(
                        note_pcs(&pattern_at(demo, device, bar)),
                        chord_set,
                        "device {device} bar {bar} does not state {}",
                        chord.name()
                    );
                }
            }
            // Sanfona: comping bars 32-35 and 60-67 state the chord exactly; melody bars stay in the key scale.
            if demo.state.arrangement.placement_at(5, bar).is_some() {
                let pattern = pattern_at(demo, 5, bar);
                let pcs = note_pcs(&pattern);
                assert!(!pcs.is_empty(), "sanfona bar {bar} is silent");
                if (32..=35).contains(&bar) || (60..=67).contains(&bar) {
                    assert_eq!(
                        pcs,
                        chord_set,
                        "sanfona comping bar {bar} does not state {}",
                        chord.name()
                    );
                } else {
                    assert!(
                        pcs.is_subset(&scale_pcs(section_scale(bar as usize))),
                        "sanfona melody bar {bar} leaves the section scale"
                    );
                }
            }
            // Bass: whenever it plays, non-empty chord tones only.
            if demo.state.arrangement.placement_at(2, bar).is_some() {
                let pcs = note_pcs(&pattern_at(demo, 2, bar));
                assert!(!pcs.is_empty(), "bass bar {bar} is silent");
                assert!(
                    pcs.is_subset(&chord_set),
                    "bass bar {bar} plays outside {}: {pcs:?}",
                    chord.name()
                );
            }
            // Violin: whenever it plays, non-empty notes inside the section scale.
            if demo.state.arrangement.placement_at(4, bar).is_some() {
                let pcs = note_pcs(&pattern_at(demo, 4, bar));
                assert!(!pcs.is_empty(), "violin bar {bar} is silent");
                assert!(
                    pcs.is_subset(&scale_pcs(section_scale(bar as usize))),
                    "violin bar {bar} leaves the section scale: {pcs:?}"
                );
            }
            // Drums: every bar drums play is audible.
            if demo.state.arrangement.placement_at(1, bar).is_some() {
                let pattern = pattern_at(demo, 1, bar);
                assert!(
                    pattern_audible(DeviceKind::Drums, &pattern),
                    "drums bar {bar} is silent"
                );
            }
        }
    }

    #[test]
    fn xote_da_lua_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[16];
        let end_tick = 80 * TICKS_PER_BAR;
        let range = |points: &[AutomationPoint]| -> f32 {
            let min = points
                .iter()
                .map(|point| point.value)
                .fold(f32::INFINITY, f32::min);
            let max = points
                .iter()
                .map(|point| point.value)
                .fold(f32::NEG_INFINITY, f32::max);
            max - min
        };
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
        let master_lanes: Vec<&AutomationLane> = demo
            .state
            .arrangement
            .rack_automation
            .iter()
            .filter(|lane| lane.target == AutomationTarget::Master)
            .collect();
        assert_eq!(master_lanes.len(), 1, "exactly one Master lane");
        let master = master_lanes[0];
        assert!(master.enabled, "the Master lane is enabled");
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
            "Master lane leaves 0.78..=0.96 or range <= 0.16 ({master_min:.3}..{master_max:.3})"
        );
        assert_eq!(master.points[0].tick, 0);
        assert_eq!(master.points[master.points.len() - 1].tick, end_tick);

        let mut track_targets: Vec<AutomationTarget> = Vec::new();
        for track in &demo.state.arrangement.tracks {
            assert!(
                !track.automation.is_empty(),
                "lane {} has no automation",
                track.device
            );
            let device = demo
                .state
                .devices
                .iter()
                .find(|device| device.number == track.device)
                .expect("a live device");
            let kind = DeviceKind::from_name(&device.kind).expect("a known kind");
            for lane in &track.automation {
                check_lane(
                    lane,
                    Some(track.device),
                    &format!("device {} lane {:?}", track.device, lane.target),
                );
                track_targets.push(lane.target);
                if matches!(lane.target, AutomationTarget::Knob { .. }) {
                    assert_eq!(
                        kind,
                        DeviceKind::PolySampler,
                        "device {} ({kind:?}) carries a tone Knob lane it cannot read",
                        track.device
                    );
                }
                if matches!(lane.target, AutomationTarget::Volume { .. }) {
                    assert!(
                        range(&lane.points) <= 0.12,
                        "device {} Volume lane is a wide gain move (range {:.3})",
                        track.device,
                        range(&lane.points)
                    );
                    if matches!(kind, DeviceKind::Drums) {
                        assert!(
                            range(&lane.points) <= 0.05,
                            "drums Volume lane is not a light emphasis"
                        );
                    }
                }
            }
        }

        let all_lanes: Vec<&AutomationLane> = demo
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
            .collect();
        let moving = all_lanes
            .iter()
            .filter(|lane| {
                !matches!(lane.target, AutomationTarget::Volume { .. })
                    && range(&lane.points) >= 0.20
            })
            .count();
        assert!(moving >= 4, "only {moving} non-volume lanes move >= 0.20");
        let sweep = all_lanes.iter().any(|lane| {
            matches!(
                lane.target,
                AutomationTarget::GlobalSend { slot: 0, .. }
                    | AutomationTarget::RackEffectKnob { slot: 0, .. }
            ) && range(&lane.points) >= 0.25
        });
        assert!(sweep, "no reverb/global-send sweep with range >= 0.25");
        for device in [4usize, 6] {
            let send = demo
                .state
                .arrangement
                .track(device)
                .expect("the track")
                .automation
                .iter()
                .find(|lane| lane.target == AutomationTarget::GlobalSend { device, slot: 0 })
                .unwrap_or_else(|| panic!("device {device} has a GlobalSend reverb lane"));
            assert!(
                range(&send.points) >= 0.30,
                "device {device} reverb sweep is too narrow"
            );
        }

        // Clip envelopes: one per device, on a used bank slot, on a target no song lane shadows.
        let mut envelope_count = 0;
        for device in &demo.state.devices {
            assert!(
                !device.clip_automation.is_empty(),
                "{} has no clip envelope",
                device.name
            );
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
                assert!(
                    !entry.envelopes.is_empty(),
                    "{} clip envelope slot {slot} is empty",
                    device.name
                );
                for envelope in &entry.envelopes {
                    envelope_count += 1;
                    assert!(envelope.target.is_automatable());
                    assert_eq!(envelope.target.device(), Some(device.number));
                    assert!(
                        !track_targets.contains(&envelope.target)
                            && !demo
                                .state
                                .arrangement
                                .rack_automation
                                .iter()
                                .any(|lane| lane.target == envelope.target),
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
                    match envelope.target {
                        AutomationTarget::EffectKnob { slot, knob, .. } => {
                            assert!(slot < 2, "effect slot out of range");
                            let effect_kind = device.mix.slots[slot as usize].effect();
                            assert!(
                                usize::from(knob) < effect_kind.knob_count(),
                                "{} clip EffectKnob {knob} is not valid for {effect_kind:?}",
                                device.name
                            );
                            assert!(
                                span >= 0.18,
                                "{} clip EffectKnob is a narrow trim, not an audible move",
                                device.name
                            );
                        }
                        AutomationTarget::Volume { .. } => {
                            assert!(
                                span <= 0.08,
                                "{} clip Volume envelope is too wide",
                                device.name
                            );
                        }
                        AutomationTarget::Pan { .. } => {
                            assert!(
                                span <= 0.12,
                                "{} clip Pan envelope is too wide",
                                device.name
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
        assert_eq!(
            envelope_count, 7,
            "Xote da Lua has one clip envelope per machine"
        );
    }

    #[test]
    fn xote_da_lua_effects_are_on_and_fed() {
        let demo = &songs()[16];
        let devices = &demo.state.devices;
        let expected = [
            ("FORRO TRIO", EffectKind::Compressor, Routing::Insert),
            ("BAIXO", EffectKind::Compressor, Routing::Insert),
            ("VIOLAO", EffectKind::Compressor, Routing::Insert),
            ("VIOLINO", EffectKind::Chorus, Routing::Insert),
            ("SANFONA", EffectKind::Compressor, Routing::Insert),
            ("CORO", EffectKind::Chorus, Routing::Insert),
            ("CAVAQUINHO", EffectKind::Compressor, Routing::Insert),
        ];
        assert_eq!(devices.len(), expected.len());
        for (device, (name, kind, routing)) in devices.iter().zip(expected) {
            assert_eq!(device.name, name);
            let mix = &device.mix;
            assert_eq!(mix.slots[0].effect(), kind, "{name} insert kind");
            assert_eq!(
                Routing::from_index(mix.slots[0].routing),
                routing,
                "{name} routing"
            );
            assert!(mix.slots[0].on, "{name} slot 0 is on");
            assert!(
                mix.sends[0] > 0.0,
                "{name} slot 0 is on but not fed by its send"
            );
            assert!(mix.global_sends[0] > 0.0, "{name} feeds the rack reverb");
            assert!(!mix.slots[1].on, "{name} keeps slot 1 off");
            for (slot, effect) in mix.slots.iter().enumerate() {
                if effect.on {
                    assert!(
                        mix.sends[slot] > 0.0,
                        "{name} slot {slot} is on but not fed"
                    );
                }
            }
            // Every effect device plays: its bank has audible patterns and its lane has placements.
            let kind_live = DeviceKind::from_name(&device.kind).expect("a known kind");
            assert!(
                (0..16).any(|slot| pattern_audible(kind_live, device.bank.get(slot))),
                "{name} has no audible pattern"
            );
            let track = demo
                .state
                .arrangement
                .track(device.number)
                .unwrap_or_else(|| panic!("{name} has no timeline lane"));
            assert!(
                !track.placements.is_empty(),
                "{name} has an effect but never plays"
            );
        }
        for device in devices {
            match device.name.as_str() {
                "VIOLINO" | "SANFONA" | "CORO" => {
                    let env = device
                        .amp_env
                        .unwrap_or_else(|| panic!("{} carries a lush amp envelope", device.name));
                    assert!(
                        env.sustain > 0.7,
                        "{} amp envelope sustain is not lush",
                        device.name
                    );
                    assert!(
                        env.release > 0.05,
                        "{} amp envelope release is not audible",
                        device.name
                    );
                    assert!(
                        env.attack > 0.0 && env.attack < 0.2,
                        "{} amp envelope attack is gentle",
                        device.name
                    );
                }
                _ => assert!(
                    device.amp_env.is_none(),
                    "{} keeps the sampler's default pluck envelope",
                    device.name
                ),
            }
        }
        assert!(
            devices
                .iter()
                .any(|device| device.mix.global_sends[1] > 0.0),
            "a strip feeds the rack delay"
        );

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
        assert!(
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm forró balance"
        );
        assert!(global.master > 0.0 && global.master < 1.0);
    }
}
