use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::pattern::{Grid, Note, PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::Pitch;

/// Canon in D: a public-domain classical showcase — Johann Pachelbel's *Canon in D* (1680) as an original
/// orchestration for a CORGY piano, JUNIOR violins, CORGY strings, TEXZY horns and a SAMPLER cello.
///
/// The 64-bar form at 72 BPM (about 3:33) follows Pachelbel's eight-bar D-major progression
/// D | A | Bm | F#m | G | D | G | A over descending violin melody and counterpoint, ground bass, building layers and
/// a final authentic cadence resolving on D. Every pattern is original material written here; no recording, MIDI
/// file or other external asset is used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 72.0;

    // CORGY — SOLO PIANO: eighth-note broken-chord accompaniment (slots 0-7) and flowing sixteenth arpeggios
    // (slots 8-15), one voicing for each of the eight bars of the progression. The repeated D and G bars carry
    // different voicings so every one of the sixteen patterns is distinct.
    let piano_voicings: [[(Pitch, i8); 4]; 8] = [
        [
            (Pitch::D, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        [
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::E, 4),
            (Pitch::A, 4),
        ],
        [
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
            (Pitch::B, 4),
        ],
        [
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::FSharp, 4),
        ],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
        ],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4), (Pitch::B, 4)],
        [
            (Pitch::A, 3),
            (Pitch::E, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
        ],
    ];
    let mut piano_patterns: Vec<Pattern> = Vec::new();
    for voicing in piano_voicings {
        piano_patterns.push(broken_chord(&voicing, &[0, 2, 4, 6, 8, 10, 12, 14], 2, 104));
    }
    for voicing in piano_voicings {
        piano_patterns.push(arp_bar(&voicing, 112));
    }

    // JUNIOR — VIOLINS: the descending violin melody (slots 0-7) and its imitative counterpoint (slots 8-15), where
    // a higher third-above violin line answers a lower quarter-note countermelody. Both lines follow D | A | Bm |
    // F#m | G | D | G | A.
    let violin_melody: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::FSharp, 5, 8, 104, true),
            (8, Pitch::E, 5, 4, 92, false),
            (12, Pitch::D, 5, 4, 94, false),
        ],
        &[
            (0, Pitch::E, 5, 8, 102, true),
            (8, Pitch::D, 5, 4, 92, false),
            (12, Pitch::CSharp, 5, 4, 94, false),
        ],
        &[
            (0, Pitch::D, 5, 8, 104, true),
            (8, Pitch::CSharp, 5, 4, 92, false),
            (12, Pitch::B, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 102, true),
            (8, Pitch::B, 4, 4, 92, false),
            (12, Pitch::A, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::B, 4, 8, 102, true),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::G, 4, 4, 92, false),
        ],
        &[
            (0, Pitch::A, 4, 8, 100, true),
            (8, Pitch::G, 4, 4, 90, false),
            (12, Pitch::FSharp, 4, 4, 92, false),
        ],
        &[
            (0, Pitch::G, 4, 8, 98, true),
            (8, Pitch::A, 4, 4, 94, false),
            (12, Pitch::B, 4, 4, 98, false),
        ],
        &[
            (0, Pitch::A, 4, 8, 100, true),
            (8, Pitch::B, 4, 4, 94, false),
            (12, Pitch::CSharp, 5, 4, 102, false),
        ],
    ];
    let violin_upper: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::A, 5, 8, 104, true),
            (8, Pitch::G, 5, 4, 94, false),
            (12, Pitch::FSharp, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::G, 5, 8, 102, true),
            (8, Pitch::FSharp, 5, 4, 94, false),
            (12, Pitch::E, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::FSharp, 5, 8, 104, true),
            (8, Pitch::E, 5, 4, 94, false),
            (12, Pitch::D, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::E, 5, 8, 102, true),
            (8, Pitch::D, 5, 4, 94, false),
            (12, Pitch::CSharp, 5, 4, 96, false),
        ],
        &[
            (0, Pitch::D, 5, 8, 102, true),
            (8, Pitch::CSharp, 5, 4, 92, false),
            (12, Pitch::B, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 100, true),
            (8, Pitch::B, 4, 4, 92, false),
            (12, Pitch::A, 4, 4, 94, false),
        ],
        &[
            (0, Pitch::B, 4, 8, 98, true),
            (8, Pitch::CSharp, 5, 4, 94, false),
            (12, Pitch::D, 5, 4, 98, false),
        ],
        &[
            (0, Pitch::CSharp, 5, 8, 100, true),
            (8, Pitch::D, 5, 4, 94, false),
            (12, Pitch::E, 5, 4, 102, false),
        ],
    ];
    let violin_lower: [&[PlayedNote]; 8] = [
        &[
            (0, Pitch::D, 4, 4, 88, false),
            (4, Pitch::FSharp, 4, 4, 86, false),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::FSharp, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::E, 4, 4, 88, false),
            (4, Pitch::CSharp, 4, 4, 86, false),
            (8, Pitch::A, 3, 4, 84, false),
            (12, Pitch::CSharp, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::B, 3, 4, 88, false),
            (4, Pitch::D, 4, 4, 86, false),
            (8, Pitch::FSharp, 4, 4, 90, false),
            (12, Pitch::D, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::FSharp, 3, 4, 86, false),
            (4, Pitch::A, 3, 4, 84, false),
            (8, Pitch::CSharp, 4, 4, 88, false),
            (12, Pitch::A, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::G, 4, 4, 88, false),
            (4, Pitch::B, 3, 4, 84, false),
            (8, Pitch::D, 4, 4, 88, false),
            (12, Pitch::B, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::FSharp, 4, 4, 88, false),
            (4, Pitch::A, 4, 4, 90, false),
            (8, Pitch::D, 4, 4, 86, false),
            (12, Pitch::A, 3, 4, 84, false),
        ],
        &[
            (0, Pitch::B, 3, 4, 86, false),
            (4, Pitch::D, 4, 4, 86, false),
            (8, Pitch::G, 4, 4, 88, false),
            (12, Pitch::D, 4, 4, 86, false),
        ],
        &[
            (0, Pitch::CSharp, 4, 4, 86, false),
            (4, Pitch::E, 4, 4, 88, false),
            (8, Pitch::A, 4, 4, 90, false),
            (12, Pitch::E, 4, 4, 88, false),
        ],
    ];
    let mut violin_patterns: Vec<Pattern> = Vec::new();
    for melody in violin_melody {
        violin_patterns.push(note_bar(melody));
    }
    for (upper, lower) in violin_upper.iter().zip(violin_lower.iter()) {
        let mut pattern = note_bar(upper);
        for &(start, pitch, octave, length, velocity, accent) in *lower {
            pattern
                .add_note(Note::new(
                    pitch,
                    octave,
                    velocity,
                    accent,
                    start as u8,
                    length,
                ))
                .expect("a Canon counterpoint bar fits its notes");
        }
        violin_patterns.push(pattern);
    }

    // CORGY — STRINGS: held low triads (slots 0-7) and open high string two-entry swells (slots 8-15).
    let string_low: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)],
        [(Pitch::E, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::B, 3)],
        [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)],
    ];
    let string_high: [[(Pitch, i8); 4]; 8] = [
        [
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
            (Pitch::D, 5),
        ],
        [
            (Pitch::E, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::E, 5),
        ],
        [
            (Pitch::FSharp, 4),
            (Pitch::B, 4),
            (Pitch::D, 5),
            (Pitch::FSharp, 5),
        ],
        [
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::FSharp, 5),
        ],
        [(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [
            (Pitch::D, 4),
            (Pitch::A, 4),
            (Pitch::D, 5),
            (Pitch::FSharp, 5),
        ],
        [(Pitch::B, 3), (Pitch::G, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [
            (Pitch::A, 4),
            (Pitch::CSharp, 5),
            (Pitch::E, 5),
            (Pitch::A, 5),
        ],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for chord in string_low {
        string_patterns.push(held_chord(&chord, 108));
    }
    for chord in string_high {
        string_patterns.push(stab_chords(&chord, &[0, 8], 8, 112));
    }

    // TEXZY — HORNS: warm two-entry horn chords (slots 0-7) and quarter-note climax fanfares (slots 8-15).
    let horn_low: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 3), (Pitch::FSharp, 3), (Pitch::A, 3)],
        [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)],
        [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)],
        [(Pitch::FSharp, 3), (Pitch::A, 3), (Pitch::CSharp, 4)],
        [(Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [(Pitch::G, 3), (Pitch::D, 4), (Pitch::G, 4)],
        [(Pitch::A, 3), (Pitch::E, 4), (Pitch::A, 4)],
    ];
    let horn_high: [[(Pitch, i8); 3]; 8] = [
        [(Pitch::D, 4), (Pitch::FSharp, 4), (Pitch::A, 4)],
        [(Pitch::E, 4), (Pitch::A, 4), (Pitch::CSharp, 5)],
        [(Pitch::FSharp, 4), (Pitch::B, 4), (Pitch::D, 5)],
        [(Pitch::FSharp, 4), (Pitch::A, 4), (Pitch::CSharp, 5)],
        [(Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)],
        [(Pitch::D, 4), (Pitch::A, 4), (Pitch::D, 5)],
        [(Pitch::B, 4), (Pitch::D, 5), (Pitch::G, 5)],
        [(Pitch::A, 4), (Pitch::CSharp, 5), (Pitch::E, 5)],
    ];
    let mut horn_patterns: Vec<Pattern> = Vec::new();
    for chord in horn_low {
        horn_patterns.push(stab_chords(&chord, &[0, 8], 8, 106));
    }
    for chord in horn_high {
        horn_patterns.push(stab_chords(&chord, &[0, 4, 8, 12], 3, 116));
    }

    // SAMPLER — CELLO: the ground bass (slots 0-7: D-A-B-F#-G-D-G-A, with quarter-note variants on the repeated D
    // and G bars) and a flowing eighth-note basso continuo figure (slots 8-15). The sampler is monophonic, so each
    // bar is a step table with note lengths.
    let cello_bar = |table: &[MonoStep]| -> Pattern {
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        for &(start, pitch, octave, length, velocity, accent) in table {
            let mut step = Step::note(pitch, octave);
            step.length = length;
            step.velocity = velocity;
            step.accent = accent;
            steps[start] = step;
        }
        Pattern::from_steps_in(Grid::Sixteenth, steps)
    };
    let cello_ground: [&[MonoStep]; 8] = [
        &[
            (0, Pitch::D, 2, 8, 112, true),
            (8, Pitch::A, 2, 8, 102, false),
        ],
        &[
            (0, Pitch::A, 2, 8, 112, true),
            (8, Pitch::E, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::B, 2, 8, 112, true),
            (8, Pitch::FSharp, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::FSharp, 2, 8, 110, true),
            (8, Pitch::CSharp, 3, 8, 100, false),
        ],
        &[
            (0, Pitch::G, 2, 8, 112, true),
            (8, Pitch::D, 3, 8, 102, false),
        ],
        &[
            (0, Pitch::D, 2, 4, 110, true),
            (4, Pitch::A, 2, 4, 96, false),
            (8, Pitch::D, 3, 4, 104, false),
            (12, Pitch::A, 2, 4, 98, false),
        ],
        &[
            (0, Pitch::G, 2, 4, 110, true),
            (4, Pitch::B, 2, 4, 96, false),
            (8, Pitch::D, 3, 4, 104, false),
            (12, Pitch::B, 2, 4, 98, false),
        ],
        &[
            (0, Pitch::A, 2, 4, 110, true),
            (4, Pitch::CSharp, 3, 4, 96, false),
            (8, Pitch::E, 3, 4, 104, false),
            (12, Pitch::A, 2, 4, 98, false),
        ],
    ];
    let cello_moving: [&[MonoStep]; 8] = [
        &[
            (0, Pitch::D, 2, 2, 108, true),
            (2, Pitch::A, 2, 2, 92, false),
            (4, Pitch::D, 3, 2, 100, false),
            (6, Pitch::A, 2, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::D, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::A, 2, 2, 108, true),
            (2, Pitch::CSharp, 3, 2, 92, false),
            (4, Pitch::E, 3, 2, 100, false),
            (6, Pitch::A, 3, 2, 90, false),
            (8, Pitch::E, 3, 2, 104, false),
            (10, Pitch::CSharp, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::E, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::B, 2, 2, 108, true),
            (2, Pitch::D, 3, 2, 92, false),
            (4, Pitch::FSharp, 3, 2, 100, false),
            (6, Pitch::B, 3, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::B, 2, 2, 96, false),
            (14, Pitch::D, 3, 2, 92, false),
        ],
        &[
            (0, Pitch::FSharp, 2, 2, 108, true),
            (2, Pitch::A, 2, 2, 92, false),
            (4, Pitch::CSharp, 3, 2, 100, false),
            (6, Pitch::FSharp, 3, 2, 90, false),
            (8, Pitch::A, 3, 2, 104, false),
            (10, Pitch::FSharp, 3, 2, 94, false),
            (12, Pitch::CSharp, 3, 2, 96, false),
            (14, Pitch::A, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::G, 2, 2, 108, true),
            (2, Pitch::D, 3, 2, 92, false),
            (4, Pitch::G, 3, 2, 100, false),
            (6, Pitch::D, 3, 2, 90, false),
            (8, Pitch::B, 3, 2, 104, false),
            (10, Pitch::G, 3, 2, 94, false),
            (12, Pitch::D, 3, 2, 96, false),
            (14, Pitch::B, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::D, 2, 2, 108, true),
            (2, Pitch::FSharp, 2, 2, 92, false),
            (4, Pitch::A, 2, 2, 100, false),
            (6, Pitch::D, 3, 2, 90, false),
            (8, Pitch::FSharp, 3, 2, 104, false),
            (10, Pitch::D, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::G, 2, 2, 108, true),
            (2, Pitch::B, 2, 2, 92, false),
            (4, Pitch::D, 3, 2, 100, false),
            (6, Pitch::G, 3, 2, 90, false),
            (8, Pitch::B, 3, 2, 104, false),
            (10, Pitch::G, 3, 2, 94, false),
            (12, Pitch::D, 3, 2, 96, false),
            (14, Pitch::G, 2, 2, 92, false),
        ],
        &[
            (0, Pitch::A, 2, 2, 108, true),
            (2, Pitch::CSharp, 3, 2, 92, false),
            (4, Pitch::E, 3, 2, 100, false),
            (6, Pitch::A, 3, 2, 90, false),
            (8, Pitch::E, 3, 2, 104, false),
            (10, Pitch::CSharp, 3, 2, 94, false),
            (12, Pitch::A, 2, 2, 96, false),
            (14, Pitch::CSharp, 3, 2, 92, false),
        ],
    ];
    let mut cello_patterns: Vec<Pattern> = Vec::new();
    for table in cello_ground {
        cello_patterns.push(cello_bar(table));
    }
    for table in cello_moving {
        cello_patterns.push(cello_bar(table));
    }

    // The 64-bar form, section by section: Intro 0-7, Statement 8-23, Counterpoint 24-39, Climax 40-55 and
    // Cadence / Ending 56-63. Each eight-bar cycle is the D | A | Bm | F#m | G | D | G | A progression; the ending
    // replaces the last G with the dominant A at bar 62 and resolves on the final D chord in bar 63.
    let shape_a = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_b = [8, 9, 10, 11, 12, 13, 14, 15];
    let ending = [0, 1, 2, 3, 4, 5, 7, 0];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 64, "Canon in D's form is 64 bars");
        built
    };

    let mut piano_segments: Vec<(Option<usize>, usize)> = Vec::new();
    piano_segments.extend(run(&shape_a)); // Intro
    piano_segments.extend(run(&shape_a)); // Statement 1
    piano_segments.extend(run(&shape_b)); // Statement 2
    piano_segments.extend(run(&shape_a)); // Counterpoint 1
    piano_segments.extend(run(&shape_b)); // Counterpoint 2
    piano_segments.extend(run(&shape_b)); // Climax 1
    piano_segments.extend(run(&shape_b)); // Climax 2
    piano_segments.extend(run(&ending)); // Cadence / Ending
    let piano_form = build_form(&piano_segments);

    let mut violin_segments: Vec<(Option<usize>, usize)> = Vec::new();
    violin_segments.push((None, 8)); // Intro: the violins wait for the statement
    violin_segments.extend(run(&shape_a)); // Statement 1
    violin_segments.extend(run(&shape_a)); // Statement 2
    violin_segments.extend(run(&shape_b)); // Counterpoint 1
    violin_segments.extend(run(&shape_b)); // Counterpoint 2
    violin_segments.extend(run(&shape_b)); // Climax 1
    violin_segments.extend(run(&shape_b)); // Climax 2
    violin_segments.extend(run(&ending)); // Cadence / Ending
    let violin_form = build_form(&violin_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(run(&shape_a)); // Intro
    string_segments.extend(run(&shape_a)); // Statement 1
    string_segments.extend(run(&shape_b)); // Statement 2
    string_segments.extend(run(&shape_a)); // Counterpoint 1
    string_segments.extend(run(&shape_b)); // Counterpoint 2
    string_segments.extend(run(&shape_b)); // Climax 1
    string_segments.extend(run(&shape_b)); // Climax 2
    string_segments.extend(run(&ending)); // Cadence / Ending
    let string_form = build_form(&string_segments);

    let mut horn_segments: Vec<(Option<usize>, usize)> = Vec::new();
    horn_segments.push((None, 8)); // Intro: the horns wait for the statement
    horn_segments.extend(run(&shape_a)); // Statement 1
    horn_segments.extend(run(&shape_a)); // Statement 2
    horn_segments.extend(run(&shape_b)); // Counterpoint 1
    horn_segments.extend(run(&shape_b)); // Counterpoint 2
    horn_segments.extend(run(&shape_b)); // Climax 1
    horn_segments.extend(run(&shape_b)); // Climax 2
    horn_segments.extend(run(&ending)); // Cadence / Ending
    let horn_form = build_form(&horn_segments);

    let mut cello_segments: Vec<(Option<usize>, usize)> = Vec::new();
    cello_segments.extend(run(&shape_a)); // Intro
    cello_segments.extend(run(&shape_a)); // Statement 1
    cello_segments.extend(run(&shape_a)); // Statement 2
    cello_segments.extend(run(&shape_b)); // Counterpoint 1
    cello_segments.extend(run(&shape_b)); // Counterpoint 2
    cello_segments.extend(run(&shape_b)); // Climax 1
    cello_segments.extend(run(&shape_b)); // Climax 2
    cello_segments.extend(run(&ending)); // Cadence / Ending
    let cello_form = build_form(&cello_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &piano_form);
    place_form(&mut arrangement, 2, &violin_form);
    place_form(&mut arrangement, 3, &string_form);
    place_form(&mut arrangement, 4, &horn_form);
    place_form(&mut arrangement, 5, &cello_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The piano runs chorus and feeds the rack reverb and a touch of delay; the
    // violins and strings run chorus into the rack reverb; the horns ring through an eighth delay with reverb and delay
    // sends; the cello is compressed with a light reverb. Rack reverb, delay and a warm EQ sit under a master below unity.
    let mut piano_device = saved_device(
        1,
        DeviceKind::Corgy,
        "SOLO PIANO",
        bank_of(&piano_patterns),
        0.56,
    );
    piano_device.corgy.patch = Some("SOLO PIANO".to_string());
    piano_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.42, 0.68],
            [false, false],
        ),
        0.85,
        [0.42, 0.20],
    );
    piano_device.mix.pan = -0.08;
    piano_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (24, 0.56), (48, 0.64), (72, 0.48), (95, 0.38)],
        )],
    }];

    let mut violin_device = saved_device(
        2,
        DeviceKind::Junior,
        "VIOLINS",
        bank_of(&violin_patterns),
        0.52,
    );
    violin_device.junior.patch = Some("SILK STRINGS".to_string());
    violin_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.64],
            [false, false],
        ),
        0.72,
        [0.46, 0.0],
    );
    violin_device.mix.pan = 0.12;
    violin_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.50), (32, 0.70), (64, 0.56), (95, 0.64)],
        )],
    }];

    let mut string_device = saved_device(
        3,
        DeviceKind::Corgy,
        "STRINGS",
        bank_of(&string_patterns),
        0.42,
    );
    string_device.corgy.patch = Some("STRINGS".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.26, 0.44, 0.66],
            [false, false],
        ),
        0.65,
        [0.50, 0.0],
    );
    string_device.mix.pan = 0.16;
    string_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.56), (64, 0.42), (95, 0.60)],
        )],
    }];

    let mut horn_device =
        saved_device(4, DeviceKind::Texzy, "HORNS", bank_of(&horn_patterns), 0.46);
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.knobs.cutoff = 0.50;
    horn_device.knobs.resonance = 0.08;
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.32, 0.52],
            [false, false],
        ),
        0.28,
        [0.42, 0.28],
    );
    horn_device.mix.pan = 0.18;
    horn_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.20), (24, 0.42), (48, 0.26), (72, 0.48), (95, 0.30)],
        )],
    }];

    let mut cello_device = saved_device(
        5,
        DeviceKind::Sampler,
        "CELLO",
        bank_of(&cello_patterns),
        0.60,
    );
    cello_device.sampler.patch = Some("BASS FINGER".to_string());
    cello_device.knobs.cutoff = 0.58;
    cello_device.knobs.resonance = 0.10;
    cello_device.knobs.env_mod = 0.35;
    cello_device.knobs.decay = 0.55;
    cello_device.knobs.accent = 0.25;
    cello_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.50, 0.45],
            [true, false],
        ),
        0.85,
        [0.16, 0.0],
    );
    cello_device.mix.pan = 0.0;
    cello_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.38), (32, 0.58), (64, 0.44), (95, 0.56)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.82),
                (t(8), 0.84),
                (t(16), 0.86),
                (t(24), 0.84),
                (t(32), 0.88),
                (t(40), 0.92),
                (t(48), 0.95),
                (t(55), 0.94),
                (t(56), 0.91),
                (t(60), 0.88),
                (t(64), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.54),
                (t(32), 0.64),
                (t(40), 0.72),
                (t(48), 0.78),
                (t(56), 0.68),
                (t(60), 0.62),
                (t(64), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.50),
                (t(16), 0.44),
                (t(32), 0.38),
                (t(48), 0.28),
                (t(56), 0.40),
                (t(64), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(16), 0.36),
                (t(24), 0.34),
                (t(32), 0.42),
                (t(40), 0.52),
                (t(48), 0.58),
                (t(56), 0.46),
                (t(60), 0.40),
                (t(64), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.62),
                (t(48), 0.70),
                (t(56), 0.58),
                (t(64), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::Pan { device: 1 },
            &[(t(0), 0.46), (t(24), 0.50), (t(48), 0.46), (t(64), 0.48)],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.72),
                (t(16), 0.82),
                (t(32), 0.88),
                (t(48), 0.94),
                (t(56), 0.86),
                (t(64), 0.74),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.30),
                (t(8), 0.42),
                (t(16), 0.48),
                (t(24), 0.46),
                (t(32), 0.56),
                (t(40), 0.64),
                (t(48), 0.72),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.08),
                (t(16), 0.16),
                (t(32), 0.24),
                (t(40), 0.30),
                (t(48), 0.36),
                (t(56), 0.24),
                (t(64), 0.10),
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
                (t(16), 0.30),
                (t(32), 0.40),
                (t(48), 0.50),
                (t(56), 0.38),
                (t(64), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.52),
                (t(16), 0.60),
                (t(32), 0.68),
                (t(48), 0.76),
                (t(56), 0.64),
                (t(64), 0.54),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Pan { device: 2 },
            &[(t(0), 0.44), (t(24), 0.40), (t(48), 0.44), (t(64), 0.42)],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.56),
                (t(16), 0.68),
                (t(32), 0.74),
                (t(48), 0.82),
                (t(56), 0.68),
                (t(64), 0.58),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.40),
                (t(16), 0.48),
                (t(24), 0.48),
                (t(32), 0.58),
                (t(40), 0.66),
                (t(48), 0.74),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.46),
                (t(56), 0.32),
                (t(64), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.34),
                (t(16), 0.46),
                (t(32), 0.58),
                (t(48), 0.70),
                (t(56), 0.54),
                (t(64), 0.38),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[(t(0), 0.46), (t(24), 0.48), (t(48), 0.46), (t(64), 0.47)],
        ),
        lane(
            AutomationTarget::Send { device: 3, slot: 0 },
            &[
                (t(0), 0.54),
                (t(16), 0.64),
                (t(32), 0.70),
                (t(48), 0.78),
                (t(56), 0.64),
                (t(64), 0.56),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.32),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.50),
                (t(32), 0.60),
                (t(40), 0.68),
                (t(48), 0.76),
                (t(56), 0.60),
                (t(64), 0.36),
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
                (t(32), 0.40),
                (t(48), 0.50),
                (t(56), 0.38),
                (t(64), 0.22),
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
                (t(32), 0.66),
                (t(48), 0.74),
                (t(56), 0.62),
                (t(64), 0.52),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.30),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.52),
                (t(32), 0.58),
                (t(40), 0.66),
                (t(48), 0.72),
                (t(55), 0.70),
                (t(56), 0.52),
                (t(60), 0.46),
                (t(64), 0.36),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.20),
                (t(40), 0.32),
                (t(48), 0.36),
                (t(56), 0.20),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 4 },
            &[(t(0), 0.52), (t(24), 0.54), (t(48), 0.52), (t(64), 0.53)],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.14),
                (t(16), 0.22),
                (t(32), 0.30),
                (t(40), 0.38),
                (t(48), 0.44),
                (t(56), 0.30),
                (t(64), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.28),
                (t(16), 0.36),
                (t(24), 0.36),
                (t(32), 0.44),
                (t(40), 0.52),
                (t(48), 0.60),
                (t(56), 0.44),
                (t(64), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.08),
                (t(16), 0.16),
                (t(32), 0.26),
                (t(40), 0.34),
                (t(48), 0.42),
                (t(56), 0.28),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.56),
                (t(32), 0.64),
                (t(48), 0.72),
                (t(56), 0.58),
                (t(64), 0.48),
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
                (t(0), 0.38),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.56),
                (t(32), 0.62),
                (t(40), 0.68),
                (t(48), 0.76),
                (t(55), 0.74),
                (t(56), 0.58),
                (t(60), 0.52),
                (t(64), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.18),
                (t(40), 0.28),
                (t(48), 0.32),
                (t(56), 0.18),
                (t(64), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Decay,
            },
            &[(t(0), 0.46), (t(32), 0.56), (t(48), 0.66), (t(64), 0.48)],
        ),
        lane(
            AutomationTarget::Pan { device: 5 },
            &[(t(0), 0.48), (t(24), 0.52), (t(48), 0.48), (t(64), 0.50)],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.76),
                (t(16), 0.82),
                (t(32), 0.88),
                (t(48), 0.94),
                (t(56), 0.86),
                (t(64), 0.80),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.18),
                (t(16), 0.24),
                (t(32), 0.30),
                (t(40), 0.36),
                (t(48), 0.42),
                (t(56), 0.30),
                (t(64), 0.16),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.54),
                (t(32), 0.60),
                (t(48), 0.64),
                (t(56), 0.54),
                (t(64), 0.48),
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
                (t(16), 0.46),
                (t(32), 0.54),
                (t(48), 0.62),
                (t(56), 0.48),
                (t(64), 0.40),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.78,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.68, 0.50, 0.10],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.30, 0.50],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.56,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            piano_device,
            violin_device,
            string_device,
            horn_device,
            cello_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Canon in D",
        state,
    }
}
