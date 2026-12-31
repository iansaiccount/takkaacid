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
    fn velvet_soul_is_a_six_machine_smooth_soul_song_at_105_bpm() {
        let demo = &songs()[14];
        assert_eq!(demo.name, "Velvet Soul");
        assert_eq!(demo.state.bpm, 105.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 219.4).abs() < 0.5,
            "96 bars at 105 BPM is about 3:39, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Drums, "SOUL DRUMS", Some("Acoustic"), None),
            (DeviceKind::Junior, "SOUL BASS", None, Some("FUNK BASS")),
            (DeviceKind::Corgy, "SOUL KEYS", None, Some("SOUL KEYS")),
            (
                DeviceKind::Junior,
                "SOUL STRINGS",
                None,
                Some("SILK STRINGS"),
            ),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Texzy, "HORNS", None, Some("HORN FM")),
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
    fn velvet_soul_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[14];
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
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
                        assert!(
                            eb_major.contains(&note.pitch),
                            "{} slot {slot} plays {:?}, outside Eb major",
                            device.name,
                            note.pitch
                        );
                    }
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
    fn velvet_soul_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[14];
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
                    panic!("Velvet Soul uses linked bank placements");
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
            "every bar of Velvet Soul's 96-bar form must have a placement sounding"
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

        // Intro 0-7: drums, keys and strings open; bass and clavinet enter at bar 4 and the horns wait.
        for bar in 0..8 {
            for device in [1, 3, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 5] {
                if bar < 4 {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_none(),
                        "lane {device} enters before bar 4 at bar {bar}"
                    );
                } else {
                    assert!(
                        demo.state.arrangement.placement_at(device, bar).is_some(),
                        "lane {device} misses intro bar {bar}"
                    );
                }
            }
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter the intro at bar {bar}"
            );
        }
        // Verse 1: the horns wait through bars 8-15, then enter at bar 16.
        for bar in 8..16 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_none(),
                "the horns enter before bar 16 at bar {bar}"
            );
        }
        for bar in 16..24 {
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "the horns miss verse bar {bar}"
            );
        }
        // Chorus/Hook and Final Chorus are full six-lane passages.
        for bar in [24..40, 72..88].into_iter().flatten() {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }
        // Breakdown 56-63: the strings feature; clavinet and horns step out, keys rest bars 56-57 then return.
        for bar in 56..64 {
            for device in [5, 6] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters the breakdown at bar {bar}"
                );
            }
            for device in [1, 2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of breakdown bar {bar}"
                );
            }
            if bar < 58 {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_none(),
                    "the keys return too early at bar {bar}"
                );
            } else {
                assert!(
                    demo.state.arrangement.placement_at(3, bar).is_some(),
                    "the keys miss breakdown bar {bar}"
                );
            }
        }
        // Build 64-71: all six lanes rise into the final chorus.
        for bar in 64..72 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of build bar {bar}"
                );
            }
        }

        // The bass verse follows the Eb-major root cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb.
        let roots = [
            Pitch::DSharp,
            Pitch::GSharp,
            Pitch::DSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::DSharp,
        ];
        for (offset, root) in roots.iter().enumerate() {
            let pattern = pattern_at(2, 8 + offset as u32);
            let first = pattern
                .notes()
                .min_by_key(|note| note.start)
                .unwrap_or_else(|| panic!("bass verse bar {} is silent", 8 + offset));
            assert_eq!(
                first.pitch,
                *root,
                "bass verse bar {} does not sound the cycle root",
                8 + offset
            );
        }

        // Master arc and build: the chorus lifts out of the intro, the breakdown settles and the ending falls away.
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
            master_at(24) > master_at(0),
            "the master rises from the intro to the first chorus"
        );
        assert!(
            master_at(24) > master_at(40),
            "the master settles into verse 2"
        );
        assert!(
            master_at(72) > master_at(0),
            "the final chorus is louder than the intro"
        );
        assert!(
            master_at(72) > master_at(56),
            "the final chorus rises out of the breakdown"
        );
        assert!(master_at(68) > master_at(64), "the build lifts the master");
        assert!(
            master_at(96) < master_at(72),
            "the master settles at the ending"
        );
        assert!(
            value_at(AutomationTarget::Volume { device: 4 }, 56 * TICKS_PER_BAR)
                > value_at(AutomationTarget::Volume { device: 4 }, 40 * TICKS_PER_BAR),
            "the breakdown is the strings feature"
        );
        for target in [
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
        ] {
            assert!(
                value_at(target, 71 * TICKS_PER_BAR) > value_at(target, 64 * TICKS_PER_BAR),
                "the build does not raise {target:?}"
            );
        }

        // Final bar 95: all six lanes placed and resolve on an Eb-major chord.
        for device in 1..=6 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let eb_major = [
            Pitch::DSharp,
            Pitch::F,
            Pitch::G,
            Pitch::GSharp,
            Pitch::ASharp,
            Pitch::C,
            Pitch::D,
        ];
        let eb_triad = [Pitch::DSharp, Pitch::G, Pitch::ASharp];
        for device in [3, 4, 5, 6] {
            let chord = pattern_at(device, 95);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| eb_triad.contains(&note.pitch)),
                "lane {device}'s final chord is not an Eb-major triad"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::DSharp),
                "lane {device}'s final chord has no tonic Eb"
            );
        }
        let bass = pattern_at(2, 95);
        let bass_notes: Vec<&Note> = bass.notes().collect();
        assert!(!bass_notes.is_empty(), "the final bass bar is empty");
        assert!(
            bass_notes.iter().all(|note| eb_major.contains(&note.pitch)),
            "the final bass line leaves Eb major"
        );
        assert_eq!(
            bass_notes
                .iter()
                .max_by_key(|note| note.start)
                .expect("a bass note")
                .pitch,
            Pitch::DSharp,
            "the final bass note does not resolve on Eb"
        );
        let drums = pattern_at(1, 95);
        assert!(
            drums.steps.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar does not close with a crash"
        );
    }

    #[test]
    fn velvet_soul_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[14];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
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
                6 => assert!(
                    track.automation.iter().any(|lane| matches!(
                        lane.target,
                        AutomationTarget::Knob {
                            device,
                            knob: Knob::Cutoff,
                        } if device == track.device
                    )),
                    "device 6 has no shared-tone cutoff lane"
                ),
                1..=5 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Velvet Soul lane {other}"),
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
            "Velvet Soul's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                "Velvet Soul is missing rack lane {target:?}"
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
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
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
            AutomationTarget::Volume { device: 4 },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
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
            AutomationTarget::Pan { device: 5 },
            AutomationTarget::Send { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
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
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            AutomationTarget::Volume { device: 6 },
            AutomationTarget::Pan { device: 6 },
            AutomationTarget::Send { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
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
                "Velvet Soul is missing lane {target:?}"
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
            "Velvet Soul has one clip envelope per machine"
        );
    }

    #[test]
    fn velvet_soul_effects_are_on_and_fed() {
        let demo = &songs()[14];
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

        let keys = &devices[2].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(
            keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0,
            "the keys feed the rack reverb and delay"
        );

        let strings = &devices[3].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0);
        assert!(
            strings.global_sends[0] > 0.0 && strings.global_sends[1] > 0.0,
            "the strings feed the rack reverb and delay"
        );

        let clavinet = &devices[4].mix;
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

        let horns = &devices[5].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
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
            global.eq_low > global.eq_high,
            "the rack EQ carries a warm balance"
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
    fn velvet_soul_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[14];
        let devices = &demo.state.devices;
        assert_eq!(devices[0].kit.as_deref(), Some("Acoustic"));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());

        let bass = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(bass, "FUNK BASS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));

        let keys = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "SOUL KEYS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: keys.to_string(),
            },
            &[],
        ));

        let strings = devices[3].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(strings, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[3].junior.bank.clone(),
                name: strings.to_string(),
            },
            &[],
        ));

        let clav = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(clav, "CLAV KEYS");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));

        let horns = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
    }
}
