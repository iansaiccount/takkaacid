use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::pattern::{Grid, Note, Pattern};
use acid_core::pitch::Pitch;

/// Tabla Trance: a full-rack, 128-bar original Indian-fusion dance piece in the spirit of Talvin Singh's *HA!* material.
///
/// Six machines: four self-authored CORGY Indian voices (low bayan, high dayan, sitar and tanpura drone), a TEXZY sub
/// bass in D and a CHOPPER slicing the factory `indian-slope` break. All patterns are written here; no external audio,
/// lyrics or MIDI was used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 132.0;

    // CORGY — TABLA BAY: low bayan strokes in the C2/D2/E2 register, syncopated and accented, with sparse breakdown
    // and ending readings and a final D resolve.
    let bayan_patterns = vec![
        note_bar(&[
            (0, Pitch::C, 2, 1, 120, true),
            (3, Pitch::C, 2, 1, 86, false),
            (6, Pitch::D, 2, 1, 96, false),
            (8, Pitch::E, 2, 1, 118, true),
            (10, Pitch::C, 2, 1, 82, false),
            (12, Pitch::D, 2, 1, 100, false),
            (14, Pitch::E, 2, 1, 88, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 118, true),
            (2, Pitch::D, 2, 1, 84, false),
            (5, Pitch::C, 2, 1, 92, false),
            (7, Pitch::E, 2, 1, 86, false),
            (8, Pitch::D, 2, 1, 116, true),
            (10, Pitch::E, 2, 1, 82, false),
            (12, Pitch::C, 2, 2, 102, false),
            (14, Pitch::C, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 1, 120, true),
            (3, Pitch::E, 2, 1, 84, false),
            (4, Pitch::C, 2, 1, 96, false),
            (6, Pitch::D, 2, 1, 90, false),
            (8, Pitch::C, 2, 2, 114, true),
            (11, Pitch::D, 2, 1, 88, false),
            (13, Pitch::E, 2, 1, 94, false),
            (14, Pitch::C, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 118, true),
            (2, Pitch::C, 2, 1, 80, false),
            (4, Pitch::D, 2, 2, 98, false),
            (7, Pitch::C, 2, 1, 88, false),
            (8, Pitch::E, 2, 1, 116, true),
            (9, Pitch::C, 2, 1, 80, false),
            (12, Pitch::D, 2, 2, 102, false),
            (15, Pitch::E, 2, 1, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 1, 122, true),
            (3, Pitch::C, 2, 1, 88, false),
            (6, Pitch::E, 2, 1, 94, false),
            (8, Pitch::D, 2, 2, 118, true),
            (10, Pitch::C, 2, 1, 86, false),
            (11, Pitch::C, 2, 1, 82, false),
            (13, Pitch::D, 2, 1, 96, false),
            (14, Pitch::E, 2, 1, 90, false),
            (15, Pitch::E, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 116, true),
            (3, Pitch::D, 2, 1, 86, false),
            (4, Pitch::D, 2, 1, 90, false),
            (7, Pitch::C, 2, 1, 82, false),
            (8, Pitch::E, 2, 2, 114, true),
            (11, Pitch::D, 2, 1, 88, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::D, 2, 1, 84, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 1, 120, true),
            (1, Pitch::C, 2, 1, 78, false),
            (4, Pitch::D, 2, 1, 96, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::C, 2, 2, 116, true),
            (10, Pitch::D, 2, 1, 86, false),
            (11, Pitch::E, 2, 1, 82, false),
            (14, Pitch::C, 2, 1, 96, false),
            (15, Pitch::D, 2, 1, 84, false),
        ]),
        note_bar(&[
            (2, Pitch::C, 2, 1, 82, false),
            (4, Pitch::D, 2, 2, 98, false),
            (6, Pitch::E, 2, 1, 86, false),
            (8, Pitch::C, 2, 2, 120, true),
            (10, Pitch::E, 2, 1, 84, false),
            (11, Pitch::C, 2, 1, 80, false),
            (12, Pitch::D, 2, 2, 100, false),
            (14, Pitch::E, 2, 1, 88, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 118, true),
            (4, Pitch::C, 2, 1, 84, false),
            (6, Pitch::D, 2, 1, 94, false),
            (8, Pitch::E, 2, 2, 114, true),
            (12, Pitch::D, 2, 1, 98, false),
            (14, Pitch::C, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 116, true),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::C, 2, 2, 112, true),
            (10, Pitch::D, 2, 1, 86, false),
            (14, Pitch::E, 2, 1, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 120, true),
            (2, Pitch::E, 2, 1, 82, false),
            (3, Pitch::C, 2, 1, 84, false),
            (6, Pitch::D, 2, 2, 96, false),
            (8, Pitch::D, 2, 1, 116, true),
            (10, Pitch::C, 2, 1, 80, false),
            (11, Pitch::E, 2, 1, 86, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::D, 2, 1, 88, false),
            (15, Pitch::E, 2, 1, 82, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 2, 118, true),
            (3, Pitch::D, 2, 1, 84, false),
            (5, Pitch::C, 2, 1, 86, false),
            (6, Pitch::C, 2, 1, 80, false),
            (8, Pitch::C, 2, 2, 114, true),
            (10, Pitch::D, 2, 1, 88, false),
            (12, Pitch::E, 2, 1, 100, false),
            (13, Pitch::D, 2, 1, 84, false),
            (15, Pitch::C, 2, 1, 80, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 2, 116, true),
            (2, Pitch::D, 2, 1, 82, false),
            (4, Pitch::C, 2, 1, 90, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::D, 2, 2, 118, true),
            (11, Pitch::C, 2, 1, 86, false),
            (13, Pitch::E, 2, 1, 94, false),
            (14, Pitch::D, 2, 1, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 1, 120, true),
            (1, Pitch::D, 2, 1, 80, false),
            (4, Pitch::C, 2, 2, 96, false),
            (6, Pitch::E, 2, 1, 88, false),
            (8, Pitch::E, 2, 2, 114, true),
            (10, Pitch::C, 2, 1, 84, false),
            (12, Pitch::D, 2, 1, 100, false),
            (14, Pitch::E, 2, 1, 86, false),
            (15, Pitch::C, 2, 1, 78, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 1, 118, true),
            (2, Pitch::C, 2, 1, 82, false),
            (4, Pitch::D, 2, 1, 94, false),
            (5, Pitch::E, 2, 1, 86, false),
            (8, Pitch::E, 2, 2, 116, true),
            (10, Pitch::D, 2, 1, 88, false),
            (12, Pitch::C, 2, 1, 98, false),
            (14, Pitch::C, 2, 1, 84, false),
            (15, Pitch::D, 2, 1, 80, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 2, 116, true),
            (4, Pitch::C, 2, 1, 86, false),
            (8, Pitch::E, 2, 2, 114, true),
            (12, Pitch::D, 2, 1, 98, false),
        ]),
    ];

    // CORGY — TABLA DAY: fast high dayan strokes, 16th syncopations and 3+3+2 cross-rhythms, plus thirty-second rolls
    // for the builds and the bridge, then sparse breakdown and ending readings.
    let dayan_roll = {
        let mut pattern = Pattern::empty_in(Grid::ThirtySecond);
        for cell in 0..32 {
            let pitch = if cell % 2 == 0 { Pitch::D } else { Pitch::A };
            let octave = if cell % 4 == 0 { 5 } else { 4 };
            let velocity = if cell % 8 == 0 {
                112
            } else {
                84 + (cell % 4) as u8 * 4
            };
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    cell % 8 == 0,
                    cell as u8,
                    1,
                ))
                .expect("a thirty-second dayan roll fits its bar");
        }
        pattern
    };
    let dayan_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 4, 1, 120, true),
            (3, Pitch::D, 4, 1, 88, false),
            (6, Pitch::A, 4, 1, 96, false),
            (8, Pitch::D, 4, 1, 114, true),
            (11, Pitch::A, 4, 1, 88, false),
            (14, Pitch::D, 4, 1, 96, false),
        ]),
        note_bar(&[
            (1, Pitch::E, 5, 1, 84, false),
            (3, Pitch::E, 5, 1, 92, false),
            (5, Pitch::G, 4, 1, 88, false),
            (7, Pitch::G, 4, 1, 96, false),
            (9, Pitch::E, 5, 1, 84, false),
            (11, Pitch::E, 5, 1, 92, false),
            (13, Pitch::G, 4, 1, 88, false),
            (15, Pitch::G, 4, 1, 104, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 118, true),
            (2, Pitch::A, 4, 1, 88, false),
            (4, Pitch::D, 4, 1, 90, false),
            (6, Pitch::A, 4, 1, 88, false),
            (8, Pitch::D, 4, 1, 112, true),
            (10, Pitch::A, 4, 1, 88, false),
            (12, Pitch::D, 4, 1, 90, false),
            (14, Pitch::A, 4, 1, 96, true),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 116, true),
            (3, Pitch::A, 4, 1, 90, false),
            (6, Pitch::D, 5, 1, 92, false),
            (9, Pitch::D, 5, 1, 90, false),
            (12, Pitch::A, 4, 1, 100, true),
            (15, Pitch::D, 4, 1, 94, true),
        ]),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 4, 1, 116, true),
                (1, Pitch::A, 4, 1, 82, false),
                (2, Pitch::D, 4, 1, 84, false),
                (3, Pitch::A, 4, 1, 84, false),
                (4, Pitch::D, 4, 1, 100, true),
                (5, Pitch::A, 4, 1, 84, false),
                (6, Pitch::D, 4, 1, 86, false),
                (7, Pitch::A, 4, 1, 86, false),
                (8, Pitch::D, 4, 1, 108, true),
                (9, Pitch::A, 4, 1, 86, false),
                (10, Pitch::D, 4, 1, 88, false),
                (11, Pitch::A, 4, 1, 88, false),
                (12, Pitch::D, 4, 1, 104, true),
                (13, Pitch::A, 4, 1, 88, false),
                (14, Pitch::D, 4, 1, 90, false),
                (15, Pitch::A, 4, 1, 96, true),
            ],
        ),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (16, Pitch::D, 5, 1, 108, true),
                (17, Pitch::A, 4, 1, 86, false),
                (18, Pitch::D, 5, 1, 88, false),
                (19, Pitch::A, 4, 1, 88, false),
                (20, Pitch::E, 5, 1, 100, true),
                (21, Pitch::A, 4, 1, 88, false),
                (22, Pitch::D, 5, 1, 90, false),
                (23, Pitch::A, 4, 1, 90, false),
                (24, Pitch::E, 5, 1, 108, true),
                (25, Pitch::G, 4, 1, 90, false),
                (26, Pitch::E, 5, 1, 92, false),
                (27, Pitch::G, 4, 1, 92, false),
                (28, Pitch::E, 5, 1, 114, true),
                (29, Pitch::G, 4, 1, 94, false),
                (30, Pitch::E, 5, 1, 100, false),
                (31, Pitch::D, 5, 1, 110, true),
            ],
        ),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 4, 1, 116, true),
                (3, Pitch::A, 4, 1, 88, false),
                (6, Pitch::D, 4, 1, 96, false),
                (9, Pitch::E, 5, 1, 90, false),
                (12, Pitch::A, 4, 1, 108, true),
                (15, Pitch::D, 5, 1, 90, false),
                (18, Pitch::E, 5, 1, 100, false),
                (21, Pitch::D, 4, 1, 90, false),
                (24, Pitch::A, 4, 1, 110, true),
                (27, Pitch::E, 5, 1, 92, false),
                (30, Pitch::D, 5, 1, 104, true),
            ],
        ),
        dayan_roll,
        note_bar(&[
            (0, Pitch::D, 4, 1, 104, true),
            (8, Pitch::A, 4, 1, 92, false),
            (12, Pitch::D, 4, 1, 88, false),
        ]),
        note_bar(&[
            (2, Pitch::E, 5, 1, 86, false),
            (6, Pitch::G, 4, 1, 90, false),
            (10, Pitch::E, 5, 1, 86, false),
            (14, Pitch::G, 4, 1, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 110, true),
            (2, Pitch::D, 4, 1, 84, false),
            (4, Pitch::A, 4, 1, 90, false),
            (6, Pitch::D, 4, 1, 86, false),
            (8, Pitch::A, 4, 1, 104, true),
            (10, Pitch::D, 4, 1, 86, false),
            (12, Pitch::A, 4, 1, 90, false),
            (14, Pitch::D, 4, 1, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 108, true),
            (3, Pitch::D, 5, 1, 88, false),
            (6, Pitch::E, 5, 1, 90, false),
            (8, Pitch::D, 5, 1, 102, true),
            (10, Pitch::A, 4, 1, 86, false),
            (11, Pitch::E, 5, 1, 88, false),
            (13, Pitch::D, 5, 1, 94, false),
            (15, Pitch::A, 4, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 1, 120, true),
            (2, Pitch::A, 4, 1, 88, false),
            (3, Pitch::E, 5, 1, 86, false),
            (6, Pitch::D, 5, 1, 96, false),
            (8, Pitch::A, 4, 1, 114, true),
            (10, Pitch::D, 5, 1, 88, false),
            (11, Pitch::E, 5, 1, 86, false),
            (14, Pitch::A, 4, 1, 98, false),
            (15, Pitch::D, 5, 1, 92, false),
        ]),
        note_bar_on(
            Grid::ThirtySecond,
            &[
                (0, Pitch::D, 5, 1, 114, true),
                (1, Pitch::A, 4, 1, 86, false),
                (2, Pitch::D, 5, 1, 88, false),
                (4, Pitch::E, 5, 1, 96, true),
                (5, Pitch::A, 4, 1, 86, false),
                (6, Pitch::D, 5, 1, 88, false),
                (8, Pitch::A, 4, 1, 108, true),
                (9, Pitch::D, 5, 1, 86, false),
                (10, Pitch::E, 5, 1, 88, false),
                (12, Pitch::D, 5, 1, 104, true),
                (13, Pitch::G, 4, 1, 86, false),
                (14, Pitch::A, 4, 1, 88, false),
                (16, Pitch::D, 5, 1, 110, true),
                (18, Pitch::E, 5, 1, 90, false),
                (20, Pitch::A, 4, 1, 94, false),
                (22, Pitch::D, 5, 1, 96, false),
                (24, Pitch::E, 5, 1, 112, true),
                (26, Pitch::A, 4, 1, 90, false),
                (28, Pitch::D, 5, 1, 102, false),
                (30, Pitch::A, 4, 1, 98, false),
                (31, Pitch::D, 5, 1, 104, true),
            ],
        ),
        note_bar(&[
            (0, Pitch::D, 4, 1, 104, true),
            (6, Pitch::A, 4, 1, 88, false),
            (12, Pitch::D, 4, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 110, true),
            (4, Pitch::D, 5, 1, 86, false),
            (8, Pitch::D, 4, 1, 96, false),
            (12, Pitch::A, 4, 1, 88, false),
            (15, Pitch::D, 4, 1, 86, false),
        ]),
    ];

    // CORGY — SITAR: D Dorian/minor raga phrases, long held notes for the intro, breakdown and answers, and plucked
    // bends around them; slot 0 is the held D that closes the intro and the song.
    let sitar_patterns = vec![
        note_bar(&[(0, Pitch::D, 4, 16, 98, true)]),
        note_bar(&[
            (0, Pitch::D, 3, 8, 96, true),
            (8, Pitch::A, 3, 8, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 6, 102, true),
            (6, Pitch::E, 4, 1, 90, false),
            (7, Pitch::F, 4, 1, 92, false),
            (8, Pitch::G, 4, 2, 96, false),
            (10, Pitch::A, 4, 4, 100, false),
            (14, Pitch::G, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 106, true),
            (1, Pitch::E, 4, 1, 88, false),
            (2, Pitch::F, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 92, false),
            (4, Pitch::A, 4, 2, 102, true),
            (6, Pitch::G, 4, 1, 88, false),
            (7, Pitch::F, 4, 1, 88, false),
            (8, Pitch::E, 4, 1, 90, false),
            (9, Pitch::F, 4, 1, 88, false),
            (10, Pitch::D, 4, 2, 98, false),
            (12, Pitch::C, 4, 1, 86, false),
            (13, Pitch::D, 4, 3, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 2, 104, true),
            (2, Pitch::G, 4, 1, 88, false),
            (3, Pitch::A, 4, 2, 96, false),
            (5, Pitch::ASharp, 4, 1, 90, false),
            (6, Pitch::A, 4, 2, 94, false),
            (8, Pitch::G, 4, 2, 92, false),
            (10, Pitch::F, 4, 2, 90, false),
            (12, Pitch::D, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 104, true),
            (2, Pitch::C, 5, 1, 92, false),
            (3, Pitch::A, 4, 2, 94, false),
            (5, Pitch::G, 4, 1, 88, false),
            (6, Pitch::F, 4, 2, 98, false),
            (8, Pitch::E, 4, 1, 88, false),
            (9, Pitch::F, 4, 1, 90, false),
            (10, Pitch::G, 4, 2, 94, false),
            (12, Pitch::D, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 2, 106, true),
            (2, Pitch::D, 4, 1, 88, false),
            (3, Pitch::F, 4, 2, 94, false),
            (5, Pitch::A, 4, 1, 90, false),
            (6, Pitch::G, 4, 2, 96, false),
            (8, Pitch::F, 4, 1, 88, false),
            (9, Pitch::E, 4, 1, 90, false),
            (10, Pitch::F, 4, 2, 94, false),
            (12, Pitch::G, 4, 2, 96, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 2, 102, true),
            (2, Pitch::A, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 88, false),
            (4, Pitch::F, 4, 2, 94, false),
            (6, Pitch::G, 4, 1, 88, false),
            (7, Pitch::A, 4, 1, 90, false),
            (8, Pitch::F, 4, 2, 96, false),
            (10, Pitch::E, 4, 1, 88, false),
            (11, Pitch::D, 4, 1, 88, false),
            (12, Pitch::F, 4, 2, 92, false),
            (14, Pitch::D, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 12, 94, true),
            (12, Pitch::A, 4, 4, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 3, 8, 92, true),
            (8, Pitch::C, 4, 4, 86, false),
            (12, Pitch::D, 4, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 8, 92, true),
            (8, Pitch::E, 4, 2, 86, false),
            (10, Pitch::F, 4, 2, 88, false),
            (12, Pitch::D, 4, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 4, 96, true),
            (4, Pitch::A, 4, 2, 88, false),
            (6, Pitch::ASharp, 4, 2, 90, false),
            (8, Pitch::A, 4, 4, 94, false),
            (12, Pitch::G, 4, 2, 88, false),
            (14, Pitch::F, 4, 2, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 108, true),
            (2, Pitch::C, 5, 1, 92, false),
            (3, Pitch::A, 4, 1, 88, false),
            (4, Pitch::ASharp, 4, 2, 94, false),
            (6, Pitch::A, 4, 2, 96, false),
            (8, Pitch::G, 4, 1, 88, false),
            (9, Pitch::A, 4, 1, 90, false),
            (10, Pitch::F, 4, 2, 94, false),
            (12, Pitch::G, 4, 2, 96, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 1, 108, true),
            (1, Pitch::D, 4, 1, 88, false),
            (2, Pitch::F, 4, 1, 90, false),
            (3, Pitch::G, 4, 1, 90, false),
            (4, Pitch::A, 4, 1, 92, false),
            (5, Pitch::ASharp, 4, 1, 90, false),
            (6, Pitch::A, 4, 1, 92, false),
            (7, Pitch::G, 4, 1, 88, false),
            (8, Pitch::F, 4, 1, 90, false),
            (9, Pitch::G, 4, 1, 88, false),
            (10, Pitch::A, 4, 2, 96, false),
            (12, Pitch::D, 5, 2, 102, true),
            (14, Pitch::C, 5, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 104, true),
            (2, Pitch::A, 4, 1, 88, false),
            (3, Pitch::G, 4, 1, 88, false),
            (4, Pitch::F, 4, 2, 92, false),
            (6, Pitch::E, 4, 1, 86, false),
            (7, Pitch::F, 4, 1, 88, false),
            (8, Pitch::D, 4, 2, 98, false),
            (10, Pitch::D, 4, 1, 86, false),
            (11, Pitch::E, 4, 1, 88, false),
            (12, Pitch::F, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 2, 104, true),
            (4, Pitch::F, 4, 2, 94, false),
            (6, Pitch::E, 4, 2, 90, false),
            (8, Pitch::D, 4, 4, 98, true),
            (14, Pitch::D, 4, 2, 90, false),
        ]),
    ];

    // CORGY — TANPURA: D/A drone beds and open fifths, from sparse two-note beds to dense five-note fifths and high
    // pulsing readings.
    let tanpura_patterns = vec![
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3)], 88),
        held_chord(&[(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3)], 90),
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)], 88),
        held_chord(
            &[(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3), (Pitch::A, 3)],
            90,
        ),
        held_chord(
            &[(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4), (Pitch::A, 4)],
            86,
        ),
        held_chord(&[(Pitch::D, 4), (Pitch::A, 4)], 84),
        held_chord(&[(Pitch::D, 4), (Pitch::A, 4), (Pitch::D, 5)], 82),
        held_chord(&[(Pitch::D, 3), (Pitch::A, 3), (Pitch::A, 4)], 84),
        note_bar(&[
            (0, Pitch::D, 3, 8, 90, true),
            (8, Pitch::A, 3, 8, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 8, 92, true),
            (8, Pitch::D, 3, 8, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 8, 88, true),
            (8, Pitch::A, 4, 8, 84, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 4, 4, 88, true),
            (4, Pitch::A, 4, 4, 84, false),
            (8, Pitch::D, 5, 4, 80, false),
            (12, Pitch::A, 4, 4, 84, false),
        ]),
        held_chord(
            &[
                (Pitch::D, 2),
                (Pitch::A, 2),
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
            ],
            84,
        ),
        held_chord(
            &[
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
                (Pitch::A, 4),
                (Pitch::D, 5),
            ],
            86,
        ),
        held_chord(&[(Pitch::D, 2), (Pitch::A, 2)], 88),
        held_chord(
            &[
                (Pitch::D, 2),
                (Pitch::A, 2),
                (Pitch::D, 3),
                (Pitch::A, 3),
                (Pitch::D, 4),
            ],
            92,
        ),
    ];

    // TEXZY — SUB BASS: electronic sub-bass in D, with root patterns over D/F/C/A, syncopated grooves, rolling builds,
    // held breakdown roots and a final D resolve.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 2, 8, 112, true),
            (8, Pitch::D, 2, 4, 102, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::D, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 8, 110, true),
            (8, Pitch::F, 2, 4, 100, false),
            (12, Pitch::C, 2, 2, 96, false),
            (14, Pitch::F, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 108, true),
            (8, Pitch::C, 2, 4, 100, false),
            (12, Pitch::G, 1, 2, 94, false),
            (14, Pitch::C, 2, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 8, 108, true),
            (8, Pitch::A, 1, 4, 100, false),
            (12, Pitch::E, 2, 2, 94, false),
            (14, Pitch::A, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 4, 112, true),
            (4, Pitch::D, 2, 2, 102, false),
            (6, Pitch::F, 2, 2, 98, false),
            (8, Pitch::A, 1, 4, 104, false),
            (12, Pitch::D, 2, 2, 100, false),
            (14, Pitch::C, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 4, 110, true),
            (3, Pitch::F, 2, 3, 100, false),
            (6, Pitch::A, 1, 2, 96, false),
            (8, Pitch::C, 2, 4, 104, false),
            (12, Pitch::F, 2, 2, 98, false),
            (14, Pitch::E, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 108, true),
            (4, Pitch::C, 2, 2, 100, false),
            (6, Pitch::E, 2, 2, 98, false),
            (8, Pitch::G, 1, 4, 104, false),
            (12, Pitch::C, 2, 2, 98, false),
            (14, Pitch::A, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 108, true),
            (4, Pitch::A, 1, 2, 100, false),
            (6, Pitch::C, 2, 2, 96, false),
            (8, Pitch::E, 2, 4, 102, false),
            (12, Pitch::A, 1, 2, 98, false),
            (14, Pitch::G, 1, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 2, 3, 112, true),
            (3, Pitch::D, 2, 2, 100, false),
            (5, Pitch::F, 2, 1, 94, false),
            (6, Pitch::A, 1, 3, 102, false),
            (10, Pitch::D, 2, 2, 98, false),
            (12, Pitch::C, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 2, 3, 110, true),
            (3, Pitch::F, 2, 2, 100, false),
            (5, Pitch::A, 1, 1, 94, false),
            (6, Pitch::C, 2, 3, 102, false),
            (10, Pitch::F, 2, 2, 98, false),
            (12, Pitch::E, 2, 2, 96, false),
            (14, Pitch::F, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 3, 108, true),
            (3, Pitch::C, 2, 2, 100, false),
            (5, Pitch::E, 2, 1, 94, false),
            (6, Pitch::G, 1, 3, 102, false),
            (10, Pitch::C, 2, 2, 98, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::C, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 3, 108, true),
            (3, Pitch::A, 1, 2, 100, false),
            (5, Pitch::C, 2, 1, 94, false),
            (6, Pitch::E, 2, 3, 102, false),
            (10, Pitch::A, 1, 2, 98, false),
            (12, Pitch::G, 1, 2, 96, false),
            (14, Pitch::A, 1, 2, 98, false),
        ]),
        note_bar(&[(0, Pitch::D, 2, 16, 106, true)]),
        note_bar(&[(0, Pitch::F, 2, 16, 104, true)]),
        note_bar(&[(0, Pitch::A, 1, 16, 102, true)]),
        note_bar(&[
            (0, Pitch::D, 2, 8, 104, true),
            (8, Pitch::D, 2, 4, 98, false),
            (12, Pitch::D, 2, 4, 96, false),
        ]),
    ];

    // CHOPPER — INDIAN BREAKS: the factory `indian-slope` break sliced on the sixteenth grid, with rolling re-edits,
    // half-time, stutters, cross-rhythms, roll builds, sparse breakdown bars and an ending pattern.
    let chopper_patterns = vec![
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 2),
            (4, 4),
            (5, 5),
            (6, 6),
            (7, 5),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10), (14, 15)]),
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 4),
            (5, 4),
            (6, 6),
            (7, 6),
            (8, 8),
            (9, 8),
            (10, 9),
            (11, 9),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (2, 2),
            (3, 1),
            (5, 4),
            (6, 5),
            (8, 8),
            (10, 10),
            (11, 9),
            (13, 12),
            (14, 13),
            (15, 15),
        ]),
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12)]),
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10), (15, 15)]),
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (4, 2),
            (6, 3),
            (8, 4),
            (9, 5),
            (10, 6),
            (11, 7),
            (12, 8),
            (13, 9),
            (14, 10),
            (15, 11),
        ]),
        slice_bar(&[(0, 0), (6, 6), (12, 12)]),
        slice_bar(&[(0, 8), (4, 10), (8, 12), (12, 14)]),
        slice_bar(&[
            (0, 0),
            (1, 2),
            (2, 4),
            (3, 6),
            (4, 8),
            (5, 10),
            (6, 12),
            (7, 14),
            (8, 15),
            (9, 13),
            (10, 11),
            (11, 9),
            (12, 7),
            (13, 5),
            (14, 3),
            (15, 1),
        ]),
        slice_bar(&[(0, 0), (4, 4), (6, 5), (8, 8), (10, 9), (12, 12), (14, 14)]),
        slice_bar(&[
            (0, 0),
            (4, 1),
            (6, 2),
            (8, 3),
            (9, 4),
            (10, 5),
            (11, 6),
            (12, 7),
            (13, 8),
            (14, 9),
            (15, 10),
        ]),
        slice_bar(&[
            (0, 0),
            (1, 3),
            (2, 2),
            (3, 5),
            (4, 4),
            (5, 7),
            (6, 6),
            (7, 9),
            (8, 8),
            (9, 11),
            (10, 10),
            (11, 13),
            (12, 12),
            (13, 15),
            (14, 14),
            (15, 13),
        ]),
        slice_bar(&[(0, 0), (6, 8), (12, 12), (15, 15)]),
    ];

    // The 128-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Chorus/Drop 1 32-47,
    // Breakdown 1 48-55, Build 2 56-63, Chorus/Drop 2 64-79, Bridge/half-time 80-95, Build 3 96-103,
    // Final Chorus/Drop 3 104-119, Outro/Ending 120-127. Tanpura is continuous; the sitar opens the intro, the
    // chopper is absent in the intro and drops out of the first half of Breakdown 1, and every bar sounds.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 128, "Tabla Trance's form is 128 bars");
        built
    };

    let mut bayan_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bayan_segments.extend(cycle(&[8, 9], 4)); // Intro
    bayan_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Chorus/Drop 1
    bayan_segments.extend(cycle(&[8, 14, 9, 15], 2)); // Breakdown 1
    bayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Chorus/Drop 2
    bayan_segments.extend(cycle(&[1, 5, 12, 13], 4)); // Bridge/half-time
    bayan_segments.extend(cycle(&[6, 7, 10, 11], 2)); // Build 3
    bayan_segments.extend(cycle(&[0, 2, 4, 6], 4)); // Final Chorus/Drop 3
    bayan_segments.extend(cycle(&[8, 14, 9, 15], 2)); // Outro/Ending
    let bayan_form = build_form(&bayan_segments);

    let mut dayan_segments: Vec<(Option<usize>, usize)> = Vec::new();
    dayan_segments.extend([(None, 4), (Some(8), 2), (Some(9), 2)]); // Intro: dayan enters at bar 4
    dayan_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    dayan_segments.extend(cycle(&[2, 3, 4, 5], 2)); // Build 1
    dayan_segments.extend(cycle(&[0, 2, 12, 13], 3)); // Chorus/Drop 1
    dayan_segments.extend([(Some(0), 1), (Some(2), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[8, 9, 14, 15], 2)); // Breakdown 1
    dayan_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    dayan_segments.extend(cycle(&[0, 1, 12, 13], 3)); // Chorus/Drop 2
    dayan_segments.extend([(Some(0), 1), (Some(1), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[6, 7, 10, 11], 4)); // Bridge/half-time
    dayan_segments.extend(cycle(&[4, 7, 6, 13], 2)); // Build 3
    dayan_segments.extend(cycle(&[0, 2, 12, 7], 3)); // Final Chorus/Drop 3
    dayan_segments.extend([(Some(0), 1), (Some(2), 1), (Some(13), 1), (Some(7), 1)]); // drop-end thirty-second roll
    dayan_segments.extend(cycle(&[10, 14, 9, 15], 2)); // Outro/Ending
    let dayan_form = build_form(&dayan_segments);

    let mut sitar_segments: Vec<(Option<usize>, usize)> = Vec::new();
    sitar_segments.extend(cycle(&[0, 1], 4)); // Intro
    sitar_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    sitar_segments.extend(cycle(&[2, 3, 12, 13], 2)); // Build 1
    sitar_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Chorus/Drop 1
    sitar_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 1
    sitar_segments.extend(cycle(&[2, 3, 6, 7], 2)); // Build 2
    sitar_segments.extend(cycle(&[4, 5, 12, 13], 4)); // Chorus/Drop 2
    sitar_segments.extend(cycle(&[8, 10, 14, 15], 4)); // Bridge/half-time
    sitar_segments.extend(cycle(&[3, 6, 13, 12], 2)); // Build 3
    sitar_segments.extend(cycle(&[12, 14, 13, 15], 4)); // Final Chorus/Drop 3
    sitar_segments.extend([(Some(10), 2), (Some(11), 2), (Some(1), 2), (Some(0), 2)]); // Outro/Ending
    let sitar_form = build_form(&sitar_segments);

    let mut tanpura_segments: Vec<(Option<usize>, usize)> = Vec::new();
    tanpura_segments.extend(cycle(&[0, 2], 4)); // Intro
    tanpura_segments.extend(cycle(&[0, 2, 3, 1], 4)); // Groove 1
    tanpura_segments.extend(cycle(&[2, 4, 5, 6], 2)); // Build 1
    tanpura_segments.extend(cycle(&[3, 4, 12, 13], 4)); // Chorus/Drop 1
    tanpura_segments.extend(cycle(&[8, 9, 10, 14], 2)); // Breakdown 1
    tanpura_segments.extend(cycle(&[0, 2, 4, 7], 2)); // Build 2
    tanpura_segments.extend(cycle(&[4, 5, 12, 13], 4)); // Chorus/Drop 2
    tanpura_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Bridge/half-time
    tanpura_segments.extend(cycle(&[1, 3, 4, 13], 2)); // Build 3
    tanpura_segments.extend(cycle(&[3, 4, 6, 13], 4)); // Final Chorus/Drop 3
    tanpura_segments.extend([(Some(14), 2), (Some(15), 6)]); // Outro/Ending
    let tanpura_form = build_form(&tanpura_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4), (Some(12), 4)]); // Intro: bass enters under the second half
    bass_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    bass_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Chorus/Drop 1 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(12), 2)]); // Breakdown 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 2
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    bass_segments.extend([(Some(12), 4), (Some(13), 4), (Some(14), 4), (Some(12), 4)]); // Bridge/half-time
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final Chorus/Drop 3 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final Chorus/Drop 3 second half
    bass_segments.extend([(Some(12), 4), (Some(15), 4)]); // Outro/Ending: resolve on D
    let bass_form = build_form(&bass_segments);

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend([(None, 8)]); // Intro: the break waits
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    chopper_segments.extend(cycle(&[7, 8, 12, 13], 2)); // Build 1
    chopper_segments.extend(cycle(&[0, 4, 1, 3], 3)); // Chorus/Drop 1
    chopper_segments.extend([(Some(0), 1), (Some(4), 1), (Some(7), 1), (Some(12), 1)]); // drop-end roll build + fill
    chopper_segments.extend([(None, 4), (Some(9), 2), (Some(10), 2)]); // Breakdown 1: out, then thin
    chopper_segments.extend(cycle(&[6, 7, 13, 8], 2)); // Build 2
    chopper_segments.extend(cycle(&[0, 1, 4, 14], 3)); // Chorus/Drop 2
    chopper_segments.extend([(Some(0), 1), (Some(1), 1), (Some(7), 1), (Some(12), 1)]); // drop-end roll build + fill
    chopper_segments.extend(cycle(&[2, 12, 11, 5], 4)); // Bridge/half-time
    chopper_segments.extend(cycle(&[6, 13, 8, 7], 2)); // Build 3
    chopper_segments.extend(cycle(&[14, 4, 0, 1], 3)); // Final Chorus/Drop 3
    chopper_segments.extend([(Some(14), 1), (Some(4), 1), (Some(12), 1), (Some(7), 1)]); // drop-end fill + roll build
    chopper_segments.extend([(Some(15), 4), (None, 4)]); // Outro/Ending: thin out to the resolve
    let chopper_form = build_form(&chopper_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bayan_form);
    place_form(&mut arrangement, 2, &dayan_form);
    place_form(&mut arrangement, 3, &sitar_form);
    place_form(&mut arrangement, 4, &tanpura_form);
    place_form(&mut arrangement, 5, &bass_form);
    place_form(&mut arrangement, 6, &chopper_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The low bayan is compressed and dry; the high dayan sends to a small room and the
    // rack; the sitar runs through chorus and delay sends with the rack reverb; the tanpura is chorused into the rack
    // reverb; the sub bass is compressed and centred; the break is compressed with a light room send.
    let mut bayan_device = saved_device(
        1,
        DeviceKind::Corgy,
        "TABLA BAY",
        bank_of(&bayan_patterns),
        0.56,
    );
    bayan_device.corgy.patch = Some("TABLA BAY".to_string());
    bayan_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.50, 0.55, 0.45],
            [true, false],
        ),
        0.55,
        [0.0, 0.0],
    );
    bayan_device.mix.pan = -0.18;
    bayan_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.38), (32, 0.64), (64, 0.44), (95, 0.60)],
        )],
    }];

    let mut dayan_device = saved_device(
        2,
        DeviceKind::Corgy,
        "TABLA DAY",
        bank_of(&dayan_patterns),
        0.50,
    );
    dayan_device.corgy.patch = Some("TABLA DAY".to_string());
    dayan_device.mix = strip_mix(
        effect_slot(
            EffectKind::Reverb,
            Routing::Send,
            [0.32, 0.55, 0.04],
            [false, false],
        ),
        0.42,
        [0.30, 0.0],
    );
    dayan_device.mix.pan = 0.20;
    dayan_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.44), (24, 0.64), (48, 0.48), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut sitar_device = saved_device(
        3,
        DeviceKind::Corgy,
        "SITAR",
        bank_of(&sitar_patterns),
        0.50,
    );
    sitar_device.corgy.patch = Some("SITAR".to_string());
    sitar_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.46,
        [0.38, 0.16],
    );
    sitar_device.mix.slots[1] = effect_slot(
        EffectKind::Delay,
        Routing::Send,
        [eighth, 0.38, 0.55],
        [false, false],
    );
    sitar_device.mix.sends[1] = 0.44;
    sitar_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 12,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.64), (48, 0.48), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut tanpura_device = saved_device(
        4,
        DeviceKind::Corgy,
        "TANPURA",
        bank_of(&tanpura_patterns),
        0.40,
    );
    tanpura_device.corgy.patch = Some("TANPURA".to_string());
    tanpura_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.52, 0.62],
            [false, false],
        ),
        0.42,
        [0.52, 0.0],
    );
    tanpura_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.60), (48, 0.46), (72, 0.68), (95, 0.50)],
        )],
    }];

    let mut bass_device = saved_device(
        5,
        DeviceKind::Texzy,
        "SUB BASS",
        bank_of(&bass_patterns),
        0.66,
    );
    bass_device.texzy.patch = Some("SUB BASS".to_string());
    // SUB BASS is ALGO 8 (`patch.algorithm == 7`); a saved `algo` of 0 is an explicit ALGO 1 override, so keep it in step.
    bass_device.texzy.algo = 7;
    bass_device.knobs.cutoff = 0.62;
    bass_device.knobs.resonance = 0.12;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.45],
            [true, false],
        ),
        0.60,
        [0.0, 0.0],
    );
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 5 },
            &[(0, 0.50), (24, 0.54), (64, 0.46), (95, 0.50)],
        )],
    }];

    let mut chopper_device = saved_device(
        6,
        DeviceKind::Chopper,
        "INDIAN BREAKS",
        bank_of(&chopper_patterns),
        0.60,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("indian-slope")
        .expect("indian-slope is a shipped Funk factory break");
    chopper_device.chopper.break_name = Some(break_meta.name.to_string());
    chopper_device.chopper.bar_start = break_meta.bar_start;
    chopper_device.chopper.bar_end = break_meta.bar_end;
    chopper_device.chopper.speed = crate::state::DEFAULT_CHOPPER_SPEED;
    chopper_device.chopper.repeat_random = false;
    chopper_device.chopper.stretch = false;
    chopper_device.knobs.cutoff = 0.76;
    chopper_device.knobs.resonance = 0.08;
    chopper_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        0.85,
        [0.16, 0.0],
    );
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.56), (48, 0.42), (72, 0.60), (95, 0.46)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95), the tabla/percussion/break tracks carry no Volume lane (compressor,
    // tuning, sends and pan carry them), and the rack reverb/delay plus the sitar/tanpura/bass/break effects carry the
    // arcs. CORGY voices do not read the 303 tone, so their lanes name EffectKnob, GlobalSend, Send and Pan only.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(4), 0.86),
                (t(8), 0.88),
                (t(16), 0.90),
                (t(24), 0.84),
                (t(28), 0.88),
                (t(31), 0.92),
                (t(32), 0.95),
                (t(40), 0.95),
                (t(46), 0.94),
                (t(47), 0.95),
                (t(48), 0.86),
                (t(52), 0.82),
                (t(56), 0.84),
                (t(60), 0.88),
                (t(63), 0.92),
                (t(64), 0.95),
                (t(72), 0.95),
                (t(78), 0.94),
                (t(79), 0.95),
                (t(80), 0.88),
                (t(88), 0.88),
                (t(96), 0.84),
                (t(100), 0.88),
                (t(103), 0.92),
                (t(104), 0.95),
                (t(112), 0.95),
                (t(118), 0.94),
                (t(119), 0.95),
                (t(120), 0.88),
                (t(124), 0.84),
                (t(128), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(31), 0.64),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.62),
                (t(52), 0.68),
                (t(56), 0.56),
                (t(60), 0.64),
                (t(64), 0.72),
                (t(72), 0.72),
                (t(78), 0.74),
                (t(79), 0.80),
                (t(80), 0.60),
                (t(88), 0.58),
                (t(96), 0.54),
                (t(100), 0.62),
                (t(103), 0.70),
                (t(104), 0.72),
                (t(112), 0.72),
                (t(118), 0.74),
                (t(119), 0.80),
                (t(120), 0.64),
                (t(124), 0.56),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.50),
                (t(24), 0.50),
                (t(32), 0.44),
                (t(46), 0.36),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.42),
                (t(78), 0.34),
                (t(79), 0.26),
                (t(80), 0.44),
                (t(96), 0.42),
                (t(104), 0.42),
                (t(118), 0.34),
                (t(119), 0.26),
                (t(120), 0.42),
                (t(128), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.30),
                (t(8), 0.38),
                (t(16), 0.42),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(31), 0.54),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.44),
                (t(56), 0.40),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.60),
                (t(72), 0.58),
                (t(78), 0.54),
                (t(79), 0.66),
                (t(80), 0.48),
                (t(88), 0.46),
                (t(96), 0.40),
                (t(100), 0.48),
                (t(103), 0.56),
                (t(104), 0.58),
                (t(112), 0.58),
                (t(118), 0.54),
                (t(119), 0.66),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.48),
                (t(32), 0.54),
                (t(47), 0.62),
                (t(48), 0.48),
                (t(64), 0.56),
                (t(79), 0.66),
                (t(80), 0.50),
                (t(96), 0.48),
                (t(104), 0.54),
                (t(119), 0.64),
                (t(120), 0.50),
                (t(128), 0.44),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.42),
                (t(8), 0.40),
                (t(24), 0.46),
                (t(32), 0.40),
                (t(48), 0.44),
                (t(56), 0.42),
                (t(64), 0.40),
                (t(80), 0.46),
                (t(96), 0.42),
                (t(104), 0.40),
                (t(120), 0.44),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(8), 0.52),
                (t(24), 0.48),
                (t(28), 0.58),
                (t(32), 0.56),
                (t(40), 0.54),
                (t(48), 0.44),
                (t(52), 0.40),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(64), 0.56),
                (t(72), 0.54),
                (t(80), 0.48),
                (t(96), 0.46),
                (t(100), 0.54),
                (t(104), 0.56),
                (t(112), 0.54),
                (t(120), 0.48),
                (t(124), 0.44),
                (t(128), 0.46),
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
                (t(8), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(32), 0.52),
                (t(40), 0.50),
                (t(48), 0.36),
                (t(56), 0.38),
                (t(60), 0.52),
                (t(64), 0.54),
                (t(72), 0.52),
                (t(80), 0.44),
                (t(96), 0.40),
                (t(100), 0.52),
                (t(104), 0.54),
                (t(112), 0.52),
                (t(120), 0.44),
                (t(124), 0.40),
                (t(128), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.56),
                (t(8), 0.58),
                (t(24), 0.54),
                (t(32), 0.60),
                (t(48), 0.58),
                (t(56), 0.56),
                (t(64), 0.62),
                (t(80), 0.56),
                (t(96), 0.58),
                (t(104), 0.62),
                (t(120), 0.56),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.40),
                (t(40), 0.42),
                (t(48), 0.32),
                (t(56), 0.34),
                (t(60), 0.44),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(80), 0.38),
                (t(88), 0.40),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.44),
                (t(120), 0.36),
                (t(124), 0.30),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.30),
                (t(24), 0.26),
                (t(28), 0.40),
                (t(32), 0.42),
                (t(40), 0.40),
                (t(46), 0.46),
                (t(47), 0.58),
                (t(48), 0.44),
                (t(52), 0.46),
                (t(56), 0.34),
                (t(60), 0.42),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(78), 0.48),
                (t(79), 0.60),
                (t(80), 0.38),
                (t(88), 0.36),
                (t(96), 0.30),
                (t(100), 0.40),
                (t(104), 0.46),
                (t(112), 0.44),
                (t(118), 0.46),
                (t(119), 0.60),
                (t(120), 0.40),
                (t(124), 0.30),
                (t(128), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(32), 0.54),
                (t(40), 0.58),
                (t(48), 0.44),
                (t(56), 0.40),
                (t(60), 0.52),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(100), 0.50),
                (t(104), 0.54),
                (t(112), 0.60),
                (t(120), 0.46),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.44),
                (t(40), 0.46),
                (t(48), 0.36),
                (t(56), 0.32),
                (t(60), 0.44),
                (t(64), 0.48),
                (t(72), 0.50),
                (t(80), 0.38),
                (t(96), 0.32),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.52),
                (t(120), 0.38),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 1 },
            &[
                (t(0), 0.14),
                (t(8), 0.24),
                (t(24), 0.20),
                (t(28), 0.36),
                (t(32), 0.36),
                (t(40), 0.34),
                (t(48), 0.28),
                (t(56), 0.26),
                (t(60), 0.40),
                (t(64), 0.42),
                (t(72), 0.40),
                (t(80), 0.32),
                (t(96), 0.26),
                (t(100), 0.38),
                (t(104), 0.42),
                (t(112), 0.40),
                (t(120), 0.30),
                (t(128), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.42),
                (t(24), 0.38),
                (t(28), 0.54),
                (t(32), 0.52),
                (t(40), 0.50),
                (t(46), 0.54),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.44),
                (t(60), 0.56),
                (t(64), 0.58),
                (t(72), 0.56),
                (t(78), 0.58),
                (t(79), 0.70),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(100), 0.54),
                (t(104), 0.58),
                (t(112), 0.56),
                (t(118), 0.58),
                (t(119), 0.70),
                (t(120), 0.46),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.16),
                (t(24), 0.14),
                (t(28), 0.26),
                (t(32), 0.28),
                (t(40), 0.28),
                (t(47), 0.38),
                (t(48), 0.24),
                (t(56), 0.20),
                (t(60), 0.32),
                (t(64), 0.34),
                (t(72), 0.34),
                (t(79), 0.42),
                (t(80), 0.24),
                (t(96), 0.18),
                (t(100), 0.28),
                (t(104), 0.32),
                (t(112), 0.32),
                (t(119), 0.42),
                (t(120), 0.24),
                (t(128), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.38),
                (t(8), 0.42),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(32), 0.48),
                (t(40), 0.46),
                (t(46), 0.50),
                (t(47), 0.64),
                (t(48), 0.52),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(64), 0.56),
                (t(72), 0.54),
                (t(78), 0.58),
                (t(79), 0.68),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(100), 0.50),
                (t(104), 0.56),
                (t(112), 0.54),
                (t(118), 0.56),
                (t(119), 0.68),
                (t(120), 0.46),
                (t(124), 0.40),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.38),
                (t(24), 0.36),
                (t(28), 0.48),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.50),
                (t(64), 0.54),
                (t(72), 0.56),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(100), 0.48),
                (t(104), 0.52),
                (t(112), 0.58),
                (t(120), 0.44),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.46),
                (t(8), 0.47),
                (t(24), 0.46),
                (t(32), 0.52),
                (t(48), 0.48),
                (t(56), 0.47),
                (t(64), 0.48),
                (t(80), 0.46),
                (t(96), 0.44),
                (t(104), 0.45),
                (t(120), 0.47),
                (t(128), 0.46),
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
                (t(0), 0.28),
                (t(4), 0.44),
                (t(8), 0.56),
                (t(16), 0.62),
                (t(24), 0.50),
                (t(28), 0.66),
                (t(31), 0.76),
                (t(32), 0.78),
                (t(40), 0.80),
                (t(48), 0.48),
                (t(56), 0.52),
                (t(60), 0.68),
                (t(63), 0.80),
                (t(64), 0.82),
                (t(72), 0.84),
                (t(80), 0.66),
                (t(88), 0.70),
                (t(96), 0.50),
                (t(100), 0.64),
                (t(103), 0.78),
                (t(104), 0.80),
                (t(112), 0.84),
                (t(119), 0.86),
                (t(120), 0.68),
                (t(124), 0.54),
                (t(128), 0.32),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(8), 0.14),
                (t(16), 0.18),
                (t(24), 0.12),
                (t(28), 0.22),
                (t(31), 0.32),
                (t(32), 0.34),
                (t(40), 0.36),
                (t(48), 0.18),
                (t(56), 0.16),
                (t(60), 0.26),
                (t(63), 0.34),
                (t(64), 0.36),
                (t(72), 0.38),
                (t(80), 0.24),
                (t(96), 0.16),
                (t(100), 0.26),
                (t(103), 0.34),
                (t(104), 0.38),
                (t(112), 0.40),
                (t(119), 0.40),
                (t(120), 0.26),
                (t(124), 0.18),
                (t(128), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(40), 0.62),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(72), 0.64),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(100), 0.56),
                (t(103), 0.64),
                (t(104), 0.66),
                (t(112), 0.64),
                (t(119), 0.66),
                (t(120), 0.52),
                (t(124), 0.46),
                (t(128), 0.42),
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
                (t(0), 0.32),
                (t(8), 0.56),
                (t(16), 0.66),
                (t(24), 0.48),
                (t(28), 0.66),
                (t(31), 0.80),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(46), 0.88),
                (t(47), 0.92),
                (t(48), 0.56),
                (t(52), 0.44),
                (t(56), 0.52),
                (t(60), 0.70),
                (t(63), 0.84),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(78), 0.90),
                (t(79), 0.94),
                (t(80), 0.72),
                (t(88), 0.78),
                (t(96), 0.50),
                (t(100), 0.66),
                (t(103), 0.84),
                (t(104), 0.86),
                (t(112), 0.92),
                (t(118), 0.90),
                (t(119), 0.94),
                (t(120), 0.84),
                (t(124), 0.68),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.08),
                (t(28), 0.14),
                (t(31), 0.22),
                (t(32), 0.24),
                (t(40), 0.26),
                (t(48), 0.10),
                (t(56), 0.10),
                (t(60), 0.18),
                (t(63), 0.26),
                (t(64), 0.28),
                (t(72), 0.30),
                (t(80), 0.16),
                (t(96), 0.12),
                (t(100), 0.20),
                (t(103), 0.28),
                (t(104), 0.30),
                (t(112), 0.32),
                (t(119), 0.34),
                (t(120), 0.20),
                (t(124), 0.12),
                (t(128), 0.06),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.20),
                (t(28), 0.30),
                (t(31), 0.40),
                (t(32), 0.42),
                (t(40), 0.44),
                (t(48), 0.24),
                (t(56), 0.22),
                (t(60), 0.34),
                (t(63), 0.42),
                (t(64), 0.44),
                (t(72), 0.46),
                (t(80), 0.30),
                (t(96), 0.24),
                (t(100), 0.34),
                (t(103), 0.42),
                (t(104), 0.44),
                (t(112), 0.46),
                (t(119), 0.48),
                (t(120), 0.32),
                (t(124), 0.24),
                (t(128), 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.44),
                (t(28), 0.54),
                (t(31), 0.62),
                (t(32), 0.64),
                (t(40), 0.62),
                (t(46), 0.58),
                (t(47), 0.66),
                (t(48), 0.48),
                (t(56), 0.44),
                (t(60), 0.54),
                (t(63), 0.62),
                (t(64), 0.66),
                (t(72), 0.64),
                (t(78), 0.60),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(100), 0.56),
                (t(103), 0.64),
                (t(104), 0.66),
                (t(112), 0.64),
                (t(118), 0.60),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(124), 0.46),
                (t(128), 0.42),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.22),
                (t(24), 0.20),
                (t(28), 0.32),
                (t(31), 0.42),
                (t(32), 0.46),
                (t(40), 0.44),
                (t(46), 0.52),
                (t(47), 0.66),
                (t(48), 0.56),
                (t(52), 0.62),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(63), 0.60),
                (t(64), 0.58),
                (t(72), 0.52),
                (t(78), 0.56),
                (t(79), 0.70),
                (t(80), 0.46),
                (t(88), 0.44),
                (t(96), 0.54),
                (t(100), 0.62),
                (t(103), 0.58),
                (t(104), 0.56),
                (t(112), 0.52),
                (t(118), 0.56),
                (t(119), 0.70),
                (t(120), 0.48),
                (t(124), 0.40),
                (t(128), 0.24),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.48, 0.12],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.36, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.48,
        eq_mid: 0.5,
        eq_high: 0.53,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bayan_device,
            dayan_device,
            sitar_device,
            tanpura_device,
            bass_device,
            chopper_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Tabla Trance",
        state,
    }
}
