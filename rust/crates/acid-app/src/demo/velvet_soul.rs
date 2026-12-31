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

/// Velvet Soul: a 96-bar smooth soul song at 105 BPM (about 3:39) in the spirit of Marvin Gaye's "Let's Get It On" —
/// a laid-back live soul kit, warm melodic bass, mellow electric-piano chords, lush strings, syncopated clavinet and
/// smooth horn answers over an Eb-major cycle.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 105.0;

    // DRUMS — SOUL DRUMS: a laid-back live-feel soul kit (`Acoustic`). Slots 0-7 are the original eight: intro, main
    // groove, verse, chorus, lift, break, fill and turnaround. Slots 8-15 are the chorus ride, half-time bridge, build,
    // peak, strings-feature breakdown, outro and the closing crash.
    let soul_intro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_main = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_verse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[3, 7, 11, 15], &[11, 15]),
        ],
    );
    let soul_chorus = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 11], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let soul_lift = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
        ],
    );
    let soul_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
        ],
    );
    let soul_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[6]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[13], &[13]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let soul_turn = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 10], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4], &[4]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::LowTom, &[14], &[14]),
            (Drum::MidTom, &[15], &[15]),
        ],
    );
    let soul_ride = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let soul_half = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
            (Drum::Shaker, &[4, 12], &[]),
        ],
    );
    let soul_bridge = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[2, 10]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[7, 15], &[7, 15]),
        ],
    );
    let soul_build = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12, 14], &[0, 8]),
            (Drum::Snare, &[4, 8, 12, 13, 14, 15], &[12, 14]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6]),
            (Drum::LowTom, &[13], &[13]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let soul_peak = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 8, 11], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Crash, &[0], &[0]),
        ],
    );
    let soul_breakdown = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
            (Drum::Shaker, &[2, 6, 10, 14], &[6, 14]),
            (Drum::LowConga, &[6, 14], &[14]),
        ],
    );
    let soul_outro = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
            (Drum::Ride, &[0, 4, 8, 12], &[0, 8]),
        ],
    );
    let soul_final = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Shaker, &[1, 5, 9, 13], &[5, 13]),
        ],
    );
    let drum_patterns = vec![
        soul_intro,
        soul_main,
        soul_verse,
        soul_chorus,
        soul_lift,
        soul_break,
        soul_fill,
        soul_turn,
        soul_ride,
        soul_half,
        soul_bridge,
        soul_build,
        soul_peak,
        soul_breakdown,
        soul_outro,
        soul_final,
    ];

    // JUNIOR — SOUL BASS: warm melodic soul bass over the Eb-major cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
    // Slots 0-7 are the verse roots and walks; slots 8-14 are the syncopated chorus readings and slot 15 is the final
    // long resolve on Eb.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_patterns = vec![
        // 0 — Eb verse: warm root, third and fifth walk down to the cadence.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::G, 2, "g"),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::D, 2, ""),
            (12, Pitch::C, 2, ""),
            (13, Pitch::ASharp, 2, "g"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 1 — Ab: a rising answer to the subdominant.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::G, 2, "g"),
            (12, Pitch::F, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 2 — Eb: the settled return with a light passing step.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::G, 2, ""),
            (12, Pitch::F, 2, ""),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 3 — Bb: the dominant walk under the chorus lift.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::D, 2, ""),
            (4, Pitch::F, 2, ""),
            (6, Pitch::D, 2, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::D, 2, ""),
            (14, Pitch::F, 2, ""),
            (15, Pitch::ASharp, 2, "s"),
        ]),
        // 4 — Cm: the relative minor turn.
        bass(&[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::DSharp, 2, ""),
            (4, Pitch::G, 2, ""),
            (6, Pitch::DSharp, 2, "g"),
            (8, Pitch::C, 2, "a"),
            (10, Pitch::ASharp, 2, ""),
            (12, Pitch::G, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::C, 2, "s"),
        ]),
        // 5 — Ab: a broader subdominant phrase.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::G, 2, ""),
            (12, Pitch::F, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 6 — Bb: climbing back up to the dominant.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::F, 2, ""),
            (4, Pitch::D, 2, ""),
            (6, Pitch::F, 2, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (10, Pitch::D, 3, ""),
            (12, Pitch::F, 3, ""),
            (14, Pitch::D, 3, ""),
            (15, Pitch::ASharp, 2, "s"),
        ]),
        // 7 — Eb cadence: the turnaround that lands back on the tonic.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::D, 2, ""),
            (8, Pitch::DSharp, 2, "a"),
            (10, Pitch::C, 2, ""),
            (12, Pitch::ASharp, 2, ""),
            (14, Pitch::DSharp, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 8 — Eb chorus: syncopated push with an octave pop.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (3, Pitch::G, 2, ""),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::DSharp, 3, "g"),
            (8, Pitch::DSharp, 2, "a"),
            (9, Pitch::DSharp, 2, "g"),
            (10, Pitch::G, 2, ""),
            (11, Pitch::ASharp, 2, "s"),
            (12, Pitch::DSharp, 2, "a"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 9 — Ab chorus.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (3, Pitch::C, 3, ""),
            (4, Pitch::DSharp, 3, ""),
            (6, Pitch::C, 3, "g"),
            (8, Pitch::GSharp, 2, "a"),
            (9, Pitch::GSharp, 2, "g"),
            (10, Pitch::C, 3, ""),
            (11, Pitch::DSharp, 3, "s"),
            (12, Pitch::GSharp, 2, "a"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::GSharp, 2, "s"),
        ]),
        // 10 — Eb chorus answer.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (2, Pitch::G, 2, "g"),
            (4, Pitch::ASharp, 2, ""),
            (6, Pitch::DSharp, 3, "s"),
            (8, Pitch::DSharp, 2, "a"),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::C, 2, ""),
            (12, Pitch::ASharp, 2, ""),
            (13, Pitch::G, 2, "g"),
            (14, Pitch::D, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 11 — Bb chorus.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::D, 2, ""),
            (4, Pitch::F, 2, ""),
            (6, Pitch::ASharp, 3, "g"),
            (8, Pitch::ASharp, 2, "a"),
            (9, Pitch::ASharp, 2, "g"),
            (10, Pitch::D, 2, ""),
            (11, Pitch::F, 2, "s"),
            (12, Pitch::ASharp, 2, "a"),
            (14, Pitch::C, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 12 — Cm chorus.
        bass(&[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::DSharp, 2, "g"),
            (4, Pitch::G, 2, ""),
            (6, Pitch::C, 3, "s"),
            (8, Pitch::C, 2, "a"),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::G, 2, ""),
            (12, Pitch::C, 3, ""),
            (13, Pitch::ASharp, 2, "g"),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 13 — Ab chorus swell.
        bass(&[
            (0, Pitch::GSharp, 2, "a"),
            (2, Pitch::GSharp, 2, "g"),
            (4, Pitch::C, 3, ""),
            (6, Pitch::DSharp, 3, "s"),
            (8, Pitch::GSharp, 2, "a"),
            (10, Pitch::C, 3, "g"),
            (12, Pitch::DSharp, 3, ""),
            (13, Pitch::C, 3, "g"),
            (14, Pitch::GSharp, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
        // 14 — Bb chorus build.
        bass(&[
            (0, Pitch::ASharp, 2, "a"),
            (2, Pitch::ASharp, 2, "g"),
            (3, Pitch::F, 2, ""),
            (4, Pitch::D, 2, ""),
            (6, Pitch::F, 2, "g"),
            (8, Pitch::D, 3, "a"),
            (10, Pitch::F, 3, ""),
            (11, Pitch::D, 3, "g"),
            (12, Pitch::ASharp, 2, "a"),
            (14, Pitch::F, 2, ""),
            (15, Pitch::D, 2, "s"),
        ]),
        // 15 — the final Eb resolve: the last note lands on the tonic.
        bass(&[
            (0, Pitch::DSharp, 2, "a"),
            (4, Pitch::DSharp, 2, "g"),
            (8, Pitch::G, 2, ""),
            (10, Pitch::DSharp, 3, ""),
            (12, Pitch::ASharp, 2, ""),
            (14, Pitch::G, 2, ""),
            (15, Pitch::DSharp, 2, "s"),
        ]),
    ];

    // CORGY — SOUL KEYS: warm electric-piano chords and broken figures over Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
    // Slots 0-7 are the verse statements (held and broken); slots 8-15 are the chorus comping figures and final chord.
    let key_eb = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let key_ab = [
        (Pitch::GSharp, 2),
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::GSharp, 3),
    ];
    let key_bb = [
        (Pitch::ASharp, 2),
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::ASharp, 3),
    ];
    let key_cm = [
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::C, 4),
    ];
    let key_eb_add9 = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::F, 4),
    ];
    let key_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
    ];
    let key_patterns = vec![
        // 0 — Eb held chord.
        held_chord(&key_eb, 100),
        // 1 — Ab held chord.
        held_chord(&key_ab, 100),
        // 2 — Eb broken figure.
        broken_chord(&key_eb, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 96),
        // 3 — Bb held chord.
        held_chord(&key_bb, 100),
        // 4 — Cm held chord.
        held_chord(&key_cm, 100),
        // 5 — Ab broken answer.
        broken_chord(&key_ab, &[0, 3, 6, 10, 12, 14], 2, 96),
        // 6 — Bb comping stabs.
        stab_chords(&key_bb, &[0, 6, 12], 3, 98),
        // 7 — Eb add-nine turnaround.
        held_chord(&key_eb_add9, 100),
        // 8 — Eb chorus comping.
        stab_chords(&key_eb, &[0, 3, 6, 10, 14], 2, 104),
        // 9 — Ab chorus flowing broken chords.
        broken_chord(&key_ab, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 100),
        // 10 — Eb chorus answering stabs.
        stab_chords(&key_eb, &[0, 2, 4, 8, 10, 12], 2, 104),
        // 11 — Bb chorus broken chords.
        broken_chord(&key_bb, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 102),
        // 12 — Cm chorus stabs.
        stab_chords(&key_cm, &[0, 3, 8, 11, 14], 2, 104),
        // 13 — Ab chorus stabs.
        stab_chords(&key_ab, &[0, 2, 6, 8, 12, 14], 2, 102),
        // 14 — Bb chorus stabs.
        stab_chords(&key_bb, &[0, 4, 6, 10, 12], 2, 104),
        // 15 — the final Eb major chord held across the bar.
        held_chord(&key_eb_final, 104),
    ];

    // JUNIOR — SOUL STRINGS: lush string beds and swells. Slots 0-7 hold the verse chords; slots 8-15 are the chorus,
    // breakdown and final two-entry swells.
    let string_eb = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
    ];
    let string_ab = [
        (Pitch::GSharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
    ];
    let string_bb = [
        (Pitch::ASharp, 2),
        (Pitch::F, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let string_cm = [
        (Pitch::C, 3),
        (Pitch::G, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let string_eb_add9 = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::G, 3),
        (Pitch::F, 3),
    ];
    let string_eb_final = [
        (Pitch::DSharp, 2),
        (Pitch::ASharp, 2),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
    ];
    let string_patterns = vec![
        // 0 — Eb held swell.
        held_chord(&string_eb, 96),
        // 1 — Ab held swell.
        held_chord(&string_ab, 96),
        // 2 — Eb two-entry swell.
        stab_chords(&string_eb, &[0, 8], 8, 100),
        // 3 — Bb held swell.
        held_chord(&string_bb, 96),
        // 4 — Cm held swell.
        held_chord(&string_cm, 96),
        // 5 — Ab two-entry swell.
        stab_chords(&string_ab, &[0, 8], 8, 98),
        // 6 — Bb three-entry swell.
        stab_chords(&string_bb, &[0, 6, 12], 4, 98),
        // 7 — Eb add-nine held color.
        held_chord(&string_eb_add9, 98),
        // 8 — Eb chorus swell.
        stab_chords(&string_eb, &[0, 4, 12], 4, 102),
        // 9 — Ab chorus swell.
        stab_chords(&string_ab, &[0, 4, 8, 12], 4, 102),
        // 10 — Eb chorus answer.
        stab_chords(&string_eb, &[0, 2, 8, 10], 2, 102),
        // 11 — Bb chorus swell.
        stab_chords(&string_bb, &[0, 4, 8, 12], 4, 102),
        // 12 — Cm chorus swell.
        stab_chords(&string_cm, &[0, 8], 8, 104),
        // 13 — Ab chorus swell.
        stab_chords(&string_ab, &[0, 6, 12], 3, 102),
        // 14 — Bb chorus swell.
        stab_chords(&string_bb, &[0, 4, 8], 4, 104),
        // 15 — the final Eb major string chord held across the bar.
        held_chord(&string_eb_final, 106),
    ];

    // CEAZY — CLAVINET: syncopated clavinet comping. Slots 0-7 are the verse comping figures; slots 8-15 are the chorus
    // pushes and the final held Eb chord.
    let clav_eb = [(Pitch::DSharp, 3), (Pitch::G, 3), (Pitch::ASharp, 3)];
    let clav_ab = [(Pitch::GSharp, 2), (Pitch::C, 3), (Pitch::DSharp, 3)];
    let clav_bb = [(Pitch::ASharp, 2), (Pitch::D, 3), (Pitch::F, 3)];
    let clav_cm = [(Pitch::C, 3), (Pitch::DSharp, 3), (Pitch::G, 3)];
    let clav_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let clav_patterns = vec![
        // 0 — Eb verse comping.
        stab_chords(&clav_eb, &[0, 3, 6, 10, 13], 1, 104),
        // 1 — Ab verse comping.
        stab_chords(&clav_ab, &[0, 2, 4, 7, 8, 11, 14], 1, 102),
        // 2 — Eb verse answer.
        stab_chords(&clav_eb, &[0, 3, 6, 10, 12], 2, 104),
        // 3 — Bb verse comping.
        stab_chords(&clav_bb, &[0, 2, 6, 8, 10, 14], 1, 102),
        // 4 — Cm verse comping.
        stab_chords(&clav_cm, &[0, 3, 4, 7, 10, 12, 15], 1, 102),
        // 5 — Ab verse answer.
        stab_chords(&clav_ab, &[0, 2, 5, 8, 11, 14], 2, 100),
        // 6 — Bb verse comping.
        stab_chords(&clav_bb, &[0, 3, 6, 8, 11, 13], 1, 104),
        // 7 — Eb turnaround comping.
        stab_chords(&clav_eb, &[0, 4, 7, 10, 12, 14], 1, 102),
        // 8 — Eb chorus push.
        stab_chords(&clav_eb, &[0, 1, 3, 6, 8, 10, 13], 1, 106),
        // 9 — Ab chorus sixteenth comping.
        stab_chords(&clav_ab, &[0, 2, 4, 6, 8, 10, 12, 14], 1, 104),
        // 10 — Eb chorus answer.
        stab_chords(&clav_eb, &[0, 3, 5, 8, 11, 14], 2, 104),
        // 11 — Bb chorus comping.
        stab_chords(&clav_bb, &[0, 2, 4, 8, 10, 12, 15], 1, 104),
        // 12 — Cm chorus comping.
        stab_chords(&clav_cm, &[0, 3, 6, 9, 12, 14], 1, 104),
        // 13 — Ab chorus answer.
        stab_chords(&clav_ab, &[0, 2, 6, 8, 10, 13], 2, 102),
        // 14 — Bb chorus comping.
        stab_chords(&clav_bb, &[0, 3, 4, 8, 10, 12, 14], 1, 106),
        // 15 — the final Eb major chord held across the bar.
        held_chord(&clav_eb_final, 104),
    ];

    // TEXZY — HORNS: smooth horn stabs, swells and answers. Slots 0-7 are the verse answers; slots 8-15 are the chorus
    // answers, the build swells and the final held Eb chord.
    let horn_eb = [(Pitch::DSharp, 3), (Pitch::G, 3), (Pitch::ASharp, 3)];
    let horn_ab = [(Pitch::GSharp, 2), (Pitch::C, 3), (Pitch::DSharp, 3)];
    let horn_bb = [(Pitch::ASharp, 2), (Pitch::D, 3), (Pitch::F, 3)];
    let horn_cm = [(Pitch::C, 3), (Pitch::DSharp, 3), (Pitch::G, 3)];
    let horn_eb_final = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let horn_patterns = vec![
        // 0 — Eb verse answer.
        stab_chords(&horn_eb, &[0, 8], 2, 100),
        // 1 — Ab verse answer.
        stab_chords(&horn_ab, &[4, 12], 2, 100),
        // 2 — Eb rounded answer.
        stab_chords(&horn_eb, &[0, 6, 12], 2, 98),
        // 3 — Bb verse stab.
        stab_chords(&horn_bb, &[0, 4, 10], 1, 100),
        // 4 — Cm verse swell.
        stab_chords(&horn_cm, &[0, 8], 4, 100),
        // 5 — Ab verse answer.
        stab_chords(&horn_ab, &[2, 8, 14], 1, 98),
        // 6 — Bb verse answer.
        stab_chords(&horn_bb, &[0, 6, 12], 1, 100),
        // 7 — Eb verse swell.
        stab_chords(&horn_eb, &[0, 8], 6, 100),
        // 8 — Eb chorus answer.
        stab_chords(&horn_eb, &[0, 6, 10], 2, 106),
        // 9 — Ab chorus stabbed answer.
        stab_chords(&horn_ab, &[0, 4, 8, 12], 1, 104),
        // 10 — Eb chorus swell.
        stab_chords(&horn_eb, &[0, 4, 8, 12], 2, 104),
        // 11 — Bb chorus swell.
        stab_chords(&horn_bb, &[0, 4, 8, 12], 2, 106),
        // 12 — Cm chorus answer.
        stab_chords(&horn_cm, &[0, 6, 12], 2, 104),
        // 13 — Ab chorus answer.
        stab_chords(&horn_ab, &[2, 6, 10, 14], 1, 104),
        // 14 — Bb chorus answer.
        stab_chords(&horn_bb, &[0, 3, 6, 10], 2, 106),
        // 15 — the final Eb major horn chord held across the bar.
        held_chord(&horn_eb_final, 108),
    ];

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Chorus/Hook 24-39, Verse 2 40-55, Breakdown /
    // strings feature 56-63, Build 64-71, Final Chorus 72-87 and Outro/Ending 88-95. Every eight-bar cycle follows
    // Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb; the ending walks Eb Cm Ab Bb twice into the final Eb chord at bar 95.
    let shape_v = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_h = [8, 9, 10, 11, 12, 13, 14, 15];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 96, "Velvet Soul's form is 96 bars");
        built
    };

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(run(&[0, 0, 1, 2, 2, 5, 6, 7])); // Intro 0-7
    drum_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    drum_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    drum_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    drum_segments.extend(run(&[5, 5, 9, 9, 13, 13, 6, 7])); // Breakdown / strings feature 56-63
    drum_segments.extend(run(&[11, 11, 11, 12, 12, 6, 7, 7])); // Build 64-71
    drum_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    drum_segments.extend(run(&[14, 14, 9, 9, 14, 7, 6, 15])); // Outro / Ending 88-95
    let drum_form = build_form(&drum_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4)]); // Intro 0-3: drums, keys and strings open
    bass_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    bass_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    bass_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    bass_segments.extend(run(&[0, 1, 4, 5, 4, 5, 6, 7])); // Breakdown 56-63
    bass_segments.extend(run(&shape_h)); // Build 64-71
    bass_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    bass_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let bass_form = build_form(&bass_segments);

    let mut key_segments: Vec<(Option<usize>, usize)> = Vec::new();
    key_segments.extend(cycle(&shape_v, 1)); // Intro 0-7
    key_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    key_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    key_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    key_segments.extend([(None, 2)]); // Breakdown 56-57: strings feature
    key_segments.extend(run(&[0, 1, 4, 5, 6, 7])); // Breakdown 58-63: keys return
    key_segments.extend(run(&shape_h)); // Build 64-71
    key_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    key_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let key_form = build_form(&key_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(cycle(&shape_v, 1)); // Intro 0-7
    string_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    string_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    string_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    string_segments.extend(run(&shape_h)); // Breakdown / strings feature 56-63
    string_segments.extend(run(&shape_h)); // Build 64-71
    string_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    string_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let string_form = build_form(&string_segments);

    let mut clav_segments: Vec<(Option<usize>, usize)> = Vec::new();
    clav_segments.extend([(None, 4)]); // Intro 0-3: clavinet waits
    clav_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 1 8-23
    clav_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    clav_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    clav_segments.extend([(None, 8)]); // Breakdown 56-63: strings feature
    clav_segments.extend(run(&shape_h)); // Build 64-71
    clav_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    clav_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let clav_form = build_form(&clav_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.extend([(None, 8)]); // Intro 0-7: horns wait
    horn_segments.extend([(None, 8)]); // Verse 1 8-15: horns wait
    horn_segments.extend(run(&shape_v)); // Verse 1 16-23: first answers
    horn_segments.extend(cycle(&shape_h, 2)); // Chorus/Hook 24-39
    horn_segments.extend(cycle(&shape_v, 2)); // Verse 2 40-55
    horn_segments.extend([(None, 8)]); // Breakdown 56-63: strings feature
    horn_segments.extend(run(&shape_h)); // Build 64-71
    horn_segments.extend(cycle(&shape_h, 2)); // Final Chorus 72-87
    horn_segments.extend(run(&[7, 4, 5, 6, 4, 5, 6, 15])); // Outro / Ending 88-95
    let horn_form = build_form(&horn_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &drum_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &key_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &clav_form);
    place_form(&mut arrangement, 6, &horn_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The drums are compressed and feed a warm room; the bass is compressed, driven
    // and dry in the centre; the keys run chorus into the rack reverb and delay; the strings run chorus into both
    // rack sends; the clavinet runs a phaser into the room; the horns run chorus into both rack sends. Rack reverb
    // slot 0, a subtle eighth-note delay in slot 1 and a gentle warm EQ sit under a master below unity.
    let mut drum_device = saved_device(
        1,
        DeviceKind::Drums,
        "SOUL DRUMS",
        bank_of(&drum_patterns),
        0.72,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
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
        "SOUL BASS",
        bank_of(&bass_patterns),
        0.74,
    );
    bass_device.junior.patch = Some("FUNK BASS".to_string());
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
        [0.22, 0.68, 0.12],
        [false, false],
    );
    bass_mix.sends[1] = 0.50;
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

    let mut key_device = saved_device(
        3,
        DeviceKind::Corgy,
        "SOUL KEYS",
        bank_of(&key_patterns),
        0.58,
    );
    key_device.corgy.patch = Some("SOUL KEYS".to_string());
    key_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.46, 0.62],
            [false, false],
        ),
        0.72,
        [0.42, 0.16],
    );
    key_device.mix.pan = -0.14;
    key_device.clip_automation = vec![SavedClipEnvelopes {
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

    let mut string_device = saved_device(
        4,
        DeviceKind::Junior,
        "SOUL STRINGS",
        bank_of(&string_patterns),
        0.50,
    );
    string_device.junior.patch = Some("SILK STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.44, 0.64],
            [false, false],
        ),
        0.66,
        [0.50, 0.14],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut clav_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "CLAVINET",
        bank_of(&clav_patterns),
        0.50,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.30, 0.50, 0.25],
            [false, false],
        ),
        0.46,
        [0.34, 0.0],
    );
    clav_device.mix.pan = 0.12;
    clav_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (95, 0.56)],
        )],
    }];

    let mut horn_device =
        saved_device(6, DeviceKind::Texzy, "HORNS", bank_of(&horn_patterns), 0.48);
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.56;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.62],
            [false, false],
        ),
        0.40,
        [0.38, 0.20],
    );
    horn_device.mix.pan = -0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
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
                (t(16), 0.88),
                (t(24), 0.93),
                (t(32), 0.90),
                (t(40), 0.82),
                (t(48), 0.84),
                (t(56), 0.82),
                (t(64), 0.88),
                (t(68), 0.92),
                (t(72), 0.94),
                (t(80), 0.92),
                (t(88), 0.88),
                (t(95), 0.84),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.64),
                (t(32), 0.60),
                (t(40), 0.54),
                (t(48), 0.64),
                (t(56), 0.72),
                (t(64), 0.66),
                (t(68), 0.70),
                (t(72), 0.76),
                (t(80), 0.70),
                (t(88), 0.60),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.46),
                (t(24), 0.38),
                (t(40), 0.44),
                (t(56), 0.30),
                (t(64), 0.40),
                (t(72), 0.28),
                (t(88), 0.44),
                (t(96), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.32),
                (t(24), 0.40),
                (t(40), 0.30),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.40),
                (t(72), 0.52),
                (t(80), 0.46),
                (t(88), 0.36),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.58),
                (t(48), 0.50),
                (t(64), 0.60),
                (t(72), 0.66),
                (t(88), 0.54),
                (t(96), 0.44),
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
                (t(24), 0.58),
                (t(40), 0.50),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(88), 0.50),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.40),
                (t(16), 0.46),
                (t(24), 0.52),
                (t(40), 0.42),
                (t(56), 0.36),
                (t(64), 0.50),
                (t(72), 0.56),
                (t(88), 0.44),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.22),
                (t(32), 0.18),
                (t(40), 0.48),
                (t(48), 0.20),
                (t(56), 0.46),
                (t(64), 0.24),
                (t(72), 0.30),
                (t(80), 0.24),
                (t(88), 0.36),
                (t(95), 0.50),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(56), 0.52),
                (t(72), 0.50),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.76),
                (t(16), 0.82),
                (t(24), 0.86),
                (t(56), 0.80),
                (t(64), 0.84),
                (t(72), 0.88),
                (t(96), 0.76),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(56), 0.50),
                (t(72), 0.52),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.70),
                (t(24), 0.78),
                (t(56), 0.72),
                (t(72), 0.82),
                (t(96), 0.68),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.42),
                (t(24), 0.50),
                (t(56), 0.44),
                (t(72), 0.54),
                (t(96), 0.40),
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
                (t(24), 0.56),
                (t(40), 0.50),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(88), 0.50),
                (t(96), 0.46),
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
                (t(24), 0.54),
                (t(40), 0.46),
                (t(56), 0.38),
                (t(64), 0.52),
                (t(72), 0.58),
                (t(88), 0.46),
                (t(96), 0.38),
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
                (t(24), 0.30),
                (t(40), 0.20),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(88), 0.26),
                (t(96), 0.16),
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
                (t(24), 0.68),
                (t(40), 0.58),
                (t(48), 0.66),
                (t(64), 0.70),
                (t(72), 0.76),
                (t(88), 0.62),
                (t(96), 0.56),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.42),
                (t(24), 0.40),
                (t(56), 0.44),
                (t(72), 0.40),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.62),
                (t(16), 0.70),
                (t(24), 0.76),
                (t(40), 0.68),
                (t(56), 0.70),
                (t(64), 0.76),
                (t(72), 0.82),
                (t(88), 0.70),
                (t(96), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.44),
                (t(24), 0.50),
                (t(40), 0.36),
                (t(48), 0.44),
                (t(56), 0.54),
                (t(64), 0.50),
                (t(72), 0.58),
                (t(80), 0.52),
                (t(88), 0.42),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.16),
                (t(56), 0.28),
                (t(64), 0.22),
                (t(72), 0.30),
                (t(88), 0.18),
                (t(96), 0.10),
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
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.28),
                (t(56), 0.32),
                (t(64), 0.36),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.56),
                (t(56), 0.62),
                (t(64), 0.66),
                (t(72), 0.72),
                (t(88), 0.58),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Volume { device: 4 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.50),
                (t(40), 0.46),
                (t(56), 0.56),
                (t(64), 0.52),
                (t(72), 0.56),
                (t(88), 0.50),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.58),
                (t(24), 0.60),
                (t(56), 0.58),
                (t(72), 0.60),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.56),
                (t(16), 0.64),
                (t(24), 0.70),
                (t(40), 0.64),
                (t(56), 0.78),
                (t(64), 0.72),
                (t(72), 0.74),
                (t(88), 0.64),
                (t(96), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.44),
                (t(24), 0.48),
                (t(40), 0.40),
                (t(56), 0.62),
                (t(64), 0.54),
                (t(72), 0.58),
                (t(80), 0.50),
                (t(88), 0.42),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.06),
                (t(16), 0.14),
                (t(24), 0.20),
                (t(40), 0.14),
                (t(56), 0.30),
                (t(64), 0.22),
                (t(72), 0.26),
                (t(88), 0.16),
                (t(96), 0.06),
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
                (t(16), 0.28),
                (t(24), 0.32),
                (t(40), 0.28),
                (t(56), 0.38),
                (t(64), 0.34),
                (t(72), 0.40),
                (t(88), 0.28),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.56),
                (t(56), 0.68),
                (t(64), 0.64),
                (t(72), 0.70),
                (t(88), 0.58),
                (t(96), 0.50),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::Pan { device: 5 },
            &[
                (t(0), 0.60),
                (t(24), 0.58),
                (t(56), 0.62),
                (t(72), 0.60),
                (t(96), 0.60),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.38),
                (t(16), 0.46),
                (t(24), 0.54),
                (t(40), 0.42),
                (t(56), 0.34),
                (t(64), 0.50),
                (t(72), 0.58),
                (t(88), 0.44),
                (t(96), 0.38),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(16), 0.38),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(56), 0.44),
                (t(64), 0.38),
                (t(72), 0.48),
                (t(88), 0.34),
                (t(96), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(40), 0.28),
                (t(56), 0.32),
                (t(64), 0.38),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(24), 0.34),
                (t(40), 0.22),
                (t(56), 0.30),
                (t(64), 0.38),
                (t(72), 0.44),
                (t(88), 0.28),
                (t(96), 0.18),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(24), 0.58),
                (t(40), 0.50),
                (t(56), 0.40),
                (t(64), 0.52),
                (t(68), 0.58),
                (t(71), 0.68),
                (t(72), 0.70),
                (t(80), 0.62),
                (t(88), 0.48),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(24), 0.20),
                (t(40), 0.14),
                (t(64), 0.24),
                (t(72), 0.28),
                (t(88), 0.16),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::Volume { device: 6 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.52),
                (t(40), 0.48),
                (t(56), 0.46),
                (t(64), 0.46),
                (t(71), 0.56),
                (t(72), 0.56),
                (t(88), 0.50),
                (t(96), 0.46),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 6 },
            &[
                (t(0), 0.58),
                (t(24), 0.56),
                (t(56), 0.60),
                (t(72), 0.56),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 6, slot: 0 },
            &[
                (t(0), 0.34),
                (t(16), 0.42),
                (t(24), 0.46),
                (t(40), 0.36),
                (t(56), 0.28),
                (t(64), 0.44),
                (t(72), 0.50),
                (t(88), 0.36),
                (t(96), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(16), 0.40),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(56), 0.24),
                (t(64), 0.40),
                (t(72), 0.48),
                (t(80), 0.42),
                (t(88), 0.34),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.16),
                (t(56), 0.08),
                (t(64), 0.20),
                (t(72), 0.28),
                (t(88), 0.18),
                (t(96), 0.10),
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
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.28),
                (t(56), 0.24),
                (t(64), 0.32),
                (t(72), 0.40),
                (t(88), 0.28),
                (t(96), 0.20),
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
                (t(24), 0.62),
                (t(40), 0.56),
                (t(56), 0.50),
                (t(64), 0.60),
                (t(72), 0.70),
                (t(88), 0.58),
                (t(96), 0.48),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.78,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.70, 0.52, 0.10],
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
        eq_low: 0.55,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            drum_device,
            bass_device,
            key_device,
            string_device,
            clav_device,
            horn_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Velvet Soul",
        state,
    }
}
