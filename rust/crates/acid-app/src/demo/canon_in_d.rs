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
    use acid_core::pattern::Pattern;
    use acid_core::pitch::{NOTE_HIGH, NOTE_LOW, Pitch, step_midi};

    #[test]
    fn canon_in_d_is_a_five_machine_classical_song_at_72_bpm() {
        let demo = &songs()[12];
        assert_eq!(demo.name, "Canon in D");
        assert_eq!(demo.state.bpm, 72.0);
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let seconds = 64.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 213.3).abs() < 0.2,
            "64 bars at 72 BPM is about 3:33, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Corgy, "SOLO PIANO", Some("SOLO PIANO")),
            (DeviceKind::Junior, "VIOLINS", Some("SILK STRINGS")),
            (DeviceKind::Corgy, "STRINGS", Some("STRINGS")),
            (DeviceKind::Texzy, "HORNS", Some("HORN FM")),
            (DeviceKind::Sampler, "CELLO", Some("BASS FINGER")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, patch))) in
            demo.state.devices.iter().zip(expected).enumerate()
        {
            assert_eq!(
                DeviceKind::from_name(&device.kind),
                Some(kind),
                "device {} kind",
                index + 1
            );
            assert_eq!(device.name, name);
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Sampler => device.sampler.patch.as_deref(),
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => None,
            };
            assert_eq!(voice, patch, "device {} patch", index + 1);
        }
        assert!(
            demo.state.devices.iter().all(|device| !matches!(
                DeviceKind::from_name(&device.kind),
                Some(DeviceKind::Drums)
            )),
            "the classical showcase has no drum machine"
        );
        assert!(
            demo.state.devices.iter().all(|device| device.kit.is_none()),
            "no machine in the classical showcase names a drum kit"
        );
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn canon_in_d_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[12];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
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
                match kind {
                    DeviceKind::Sampler => {
                        for step in pattern.iter().filter(|step| step.on && step.audible()) {
                            let midi = step_midi(step.pitch, step.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&step.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                step.pitch
                            );
                        }
                    }
                    DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                        for note in pattern.notes() {
                            let midi = step_midi(note.pitch, note.octave_offset);
                            assert!(
                                (NOTE_LOW..=NOTE_HIGH).contains(&midi),
                                "{} slot {slot} plays MIDI {midi}, outside the instrument",
                                device.name
                            );
                            assert!(
                                d_major.contains(&note.pitch),
                                "{} slot {slot} plays {:?}, outside D major",
                                device.name,
                                note.pitch
                            );
                        }
                    }
                    DeviceKind::Acid
                    | DeviceKind::Drums
                    | DeviceKind::PolySampler
                    | DeviceKind::Fm
                    | DeviceKind::RePlayer
                    | DeviceKind::Chopper
                    | DeviceKind::Ceazy => {
                        panic!("Canon in D has no {kind:?} device")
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
    fn canon_in_d_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[12];
        assert_eq!(demo.state.arrangement.end_bar(), 64);
        let mut covered = [0u32; 64];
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
                assert!(placement.end_bar() <= 64);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Canon in D uses linked bank placements");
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
            "every bar of Canon in D's 64-bar form must have a placement sounding"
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

        // Intro 0-7: strings, piano and cello establish the progression; the violins and horns wait for bar 8.
        for bar in 0..8 {
            for device in [1, 3, 5] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of intro bar {bar}"
                );
            }
            for device in [2, 4] {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_none(),
                    "lane {device} enters before the statement at bar {bar}"
                );
            }
        }
        // Statement 8-23, Counterpoint 24-39, Climax 40-55 and Cadence / Ending 56-63: all five lanes placed.
        for bar in 8..64 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} misses bar {bar}"
                );
            }
        }

        // Master dynamic arc: the climax is louder than the intro and the cadence settles below it.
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
            master_at(48) > master_at(0),
            "the master rises from the intro to the climax"
        );
        assert!(
            master_at(48) > master_at(64),
            "the master settles at the cadence"
        );
        assert!(
            master_at(40) > master_at(24),
            "the climax builds out of the counterpoint"
        );

        // The cello's ground bass follows Pachelbel's D-A-B-F#-G-D-G-A, with the final cadence A -> D.
        let cycle_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::G,
            Pitch::A,
        ];
        let ending_roots = [
            Pitch::D,
            Pitch::A,
            Pitch::B,
            Pitch::FSharp,
            Pitch::G,
            Pitch::D,
            Pitch::A,
            Pitch::D,
        ];
        for bar in 0..64usize {
            let expected = if bar < 56 {
                cycle_roots[bar % 8]
            } else {
                ending_roots[bar - 56]
            };
            let pattern = pattern_at(5, bar as u32);
            let first = pattern
                .iter()
                .find(|step| step.on && step.audible())
                .unwrap_or_else(|| panic!("cello bar {bar} is silent"));
            assert_eq!(
                first.pitch, expected,
                "cello bar {bar} does not sound the progression root"
            );
        }

        // Violin statement: the descending melody of the first cycle (bars 8-15) in D major.
        let melody_midi: Vec<i32> = (8..16)
            .map(|bar| {
                let pattern = pattern_at(2, bar);
                let note = pattern
                    .notes()
                    .min_by_key(|note| note.start)
                    .expect("the violin melody has a note");
                step_midi(note.pitch, note.octave_offset)
            })
            .collect();
        assert_eq!(
            melody_midi,
            vec![78, 76, 74, 73, 71, 69, 67, 69],
            "the violin statement is not the descending F#-E-D-C#-B-A-G then A line"
        );

        // Final bar 63 resolves on D major: every lane sounds D-major material and the tonic D is present.
        let d_triad = [Pitch::D, Pitch::FSharp, Pitch::A];
        let d_major = [
            Pitch::D,
            Pitch::E,
            Pitch::FSharp,
            Pitch::G,
            Pitch::A,
            Pitch::B,
            Pitch::CSharp,
        ];
        let pitches_of = |kind: DeviceKind, pattern: &Pattern| -> Vec<Pitch> {
            match kind {
                DeviceKind::Sampler => pattern
                    .iter()
                    .filter(|step| step.on && step.audible())
                    .map(|step| step.pitch)
                    .collect(),
                DeviceKind::Corgy | DeviceKind::Junior | DeviceKind::Texzy => {
                    pattern.notes().map(|note| note.pitch).collect()
                }
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::RePlayer
                | DeviceKind::Chopper
                | DeviceKind::Ceazy => panic!("Canon in D has no {kind:?} device"),
            }
        };
        for device in 1..=5usize {
            let kind = DeviceKind::from_name(&demo.state.devices[device - 1].kind)
                .expect("a known device kind");
            let pattern = pattern_at(device, 63);
            let pitches = pitches_of(kind, &pattern);
            assert!(
                !pitches.is_empty(),
                "device {device} is silent in the final bar"
            );
            assert!(
                pitches.iter().all(|pitch| d_major.contains(pitch)),
                "device {device}'s final bar leaves D major"
            );
            assert!(
                pitches.contains(&Pitch::D),
                "device {device}'s final bar has no tonic D"
            );
            if device != 2 {
                assert!(
                    pitches.iter().all(|pitch| d_triad.contains(pitch)),
                    "device {device}'s final bar is not a D-major chord"
                );
            }
        }
        let cello_final = pattern_at(5, 63);
        assert!(
            cello_final
                .iter()
                .find(|step| step.on && step.audible())
                .is_some_and(|step| step.pitch == Pitch::D),
            "the final cello bar does not resolve on D"
        );
    }

    #[test]
    fn canon_in_d_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[12];
        let end_tick = 64 * TICKS_PER_BAR;
        assert_eq!(end_tick, 6144);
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
                1..=3 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                4 | 5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: track.device,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device {} has no shared-tone cutoff lane",
                    track.device
                ),
                other => panic!("unexpected Canon in D lane {other}"),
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
            "Canon In D's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                "Canon In D is missing rack lane {target:?}"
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
            AutomationTarget::Pan { device: 1 },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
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
            AutomationTarget::Pan { device: 2 },
            AutomationTarget::Send { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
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
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::Resonance,
            },
            AutomationTarget::Pan { device: 4 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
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
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Decay,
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
        ] {
            assert!(
                targets.contains(&target),
                "Canon In D is missing lane {target:?}"
            );
        }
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
            envelope_count, 5,
            "Canon In D has one clip envelope per machine"
        );
    }

    #[test]
    fn canon_in_d_effects_are_on_and_fed() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = &devices[0].mix;
        assert_eq!(piano.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(piano.slots[0].routing), Routing::Insert);
        assert!(piano.slots[0].on && piano.sends[0] > 0.0);
        assert!(
            piano.global_sends[0] > 0.0 && piano.global_sends[1] > 0.0,
            "the piano feeds the rack reverb and delay"
        );
        let violins = &devices[1].mix;
        assert_eq!(violins.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(violins.slots[0].routing),
            Routing::Insert
        );
        assert!(violins.slots[0].on && violins.sends[0] > 0.0);
        assert!(
            violins.global_sends[0] > 0.0,
            "the violins feed the rack reverb"
        );
        let strings = &devices[2].mix;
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
        let horns = &devices[3].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Send);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(
            horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0,
            "the horns feed the rack reverb and delay"
        );
        let cello = &devices[4].mix;
        assert_eq!(cello.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(cello.slots[0].routing), Routing::Insert);
        assert!(cello.slots[0].on && cello.sends[0] > 0.0);
        assert!(
            cello.global_sends[0] > 0.0,
            "the cello feeds a light rack reverb"
        );
        assert_eq!(cello.pan, 0.0, "the cello sits in the centre");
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
    fn canon_in_d_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[12];
        let devices = &demo.state.devices;
        let piano = devices[0].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(piano, "SOLO PIANO");
        assert_eq!(devices[0].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: piano.to_string(),
            },
            &[],
        ));
        let violins = devices[1].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(violins, "SILK STRINGS");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[1].junior.bank.clone(),
                name: violins.to_string(),
            },
            &[],
        ));
        let strings = devices[2].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(strings, "STRINGS");
        assert_eq!(devices[2].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: "corgy".to_string(),
                name: strings.to_string(),
            },
            &[],
        ));
        let horns = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(horns, "HORN FM");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        let cello = devices[4]
            .sampler
            .patch
            .as_deref()
            .expect("a sampler patch");
        assert_eq!(cello, "BASS FINGER");
        assert!(
            crate::sampler_patches::ships(cello),
            "{cello} is a shipped sampler patch"
        );
        assert_eq!(
            crate::sampler_patches::zone_count(cello),
            Some(1),
            "the cello patch has one zone"
        );
    }
}
