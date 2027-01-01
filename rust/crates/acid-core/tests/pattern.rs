use acid_core::pattern::{
    DEFAULT_STEP_LENGTH, DEFAULT_VELOCITY, Grid, MAX_NOTES, Note, PATTERN_SLOTS, Pattern,
    PatternId, Step,
};
use acid_core::pitch::Pitch;

#[test]
fn a_new_pattern_is_sixteen_rests() {
    let p = Pattern::empty();
    assert_eq!(
        p.len(),
        Grid::Sixteenth.steps_per_bar(),
        "a fresh pattern is one sixteenth bar"
    );
    // Every slot, the ones above the bar included: the invariant is that they are rests.
    assert!(
        p.steps.iter().all(|s| !s.on && !s.accent && !s.slide),
        "a fresh pattern is all rests, played or not"
    );
}

#[test]
fn a_note_step_reports_its_frequency() {
    let s = Step::note(Pitch::CHigh, 0);
    assert!(s.on);
    assert!((s.hz() - 32.7).abs() < 0.05, "C0 is 32.7 Hz");
    let up = Step::note(Pitch::CHigh, 1);
    assert!((up.hz() - 65.41).abs() < 0.1, "C1 is 65.4 Hz");
}

#[test]
fn patterns_round_trip_through_json() {
    let mut p = Pattern::empty();
    p.steps[0] = Step {
        accent: true,
        ..Step::note(Pitch::E, 0)
    };
    p.steps[3] = Step {
        slide: true,
        ..Step::note(Pitch::DSharp, 0)
    };
    let json = serde_json::to_string(&p).unwrap();
    let back: Pattern = serde_json::from_str(&json).unwrap();
    assert_eq!(p, back);
}

#[test]
fn pattern_ids_read_like_the_hardware() {
    assert_eq!(PatternId { bank: 0, number: 0 }.to_string(), "A1");
    assert_eq!(PatternId { bank: 2, number: 4 }.to_string(), "C5");
    assert_eq!(PatternId { bank: 7, number: 7 }.to_string(), "H8");
}

#[test]
fn the_grid_catalogue_names_one_bar_each() {
    assert_eq!(
        Grid::ALL,
        [Grid::Sixteenth, Grid::ThirtySecond, Grid::EighthTriplet]
    );
    for grid in Grid::ALL {
        assert_eq!(
            Grid::from_name(grid.name()),
            Some(grid),
            "a caption round-trips"
        );
    }
    assert_eq!(Grid::Sixteenth.name(), "1/16");
    assert_eq!(Grid::ThirtySecond.name(), "1/32");
    assert_eq!(Grid::EighthTriplet.name(), "1/8T");
    assert_eq!(
        Grid::from_name("1/64"),
        None,
        "a caption this build has never had"
    );
    assert_eq!(Grid::Sixteenth.steps_per_bar(), 16);
    assert_eq!(Grid::ThirtySecond.steps_per_bar(), 32);
    assert_eq!(Grid::EighthTriplet.steps_per_bar(), 12);
}

#[test]
fn a_beat_is_every_fourth_eighth_or_third_step() {
    for (grid, beats) in [
        (Grid::Sixteenth, [0, 4, 8, 12]),
        (Grid::ThirtySecond, [0, 8, 16, 24]),
        (Grid::EighthTriplet, [0, 3, 6, 9]),
    ] {
        let found: Vec<usize> = (0..grid.steps_per_bar())
            .filter(|i| grid.is_beat(*i))
            .collect();
        assert_eq!(found, beats, "{} frames its beats", grid.name());
    }
}

#[test]
fn an_unknown_grid_caption_reads_as_sixteenths() {
    assert_eq!(
        serde_json::from_str::<Grid>("\"1/32\"").unwrap(),
        Grid::ThirtySecond
    );
    // A word this build does not know must not cost the player their song: it reads as the grid every version-12
    // file is on.
    assert_eq!(
        serde_json::from_str::<Grid>("\"1/64\"").unwrap(),
        Grid::Sixteenth
    );
    assert_eq!(
        serde_json::to_string(&Grid::EighthTriplet).unwrap(),
        "\"1/8T\""
    );
}

#[test]
fn a_pattern_is_as_long_as_its_grid() {
    assert_eq!(Pattern::empty().len(), 16, "a fresh pattern is sixteenths");
    assert_eq!(Pattern::empty_in(Grid::EighthTriplet).len(), 12);
    assert_eq!(Pattern::empty_in(Grid::ThirtySecond).len(), 32);
    assert_eq!(Pattern::empty().iter().count(), 16);
}

#[test]
fn a_narrower_grid_holds_the_steps_it_stops_playing() {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[0] = Step::note(Pitch::A, 1);
    steps[20] = Step::note(Pitch::C, 2); // beyond a 12-step bar
    let wide = Pattern::from_steps_in(Grid::ThirtySecond, steps);
    assert_eq!(wide.len(), 32);
    assert!(wide.steps[20].on, "the long bar holds it");

    let narrow = wide.with_grid(Grid::EighthTriplet);
    assert_eq!(narrow.len(), 12);
    assert!(narrow.steps[0].on, "the steps inside the bar are untouched");
    assert!(
        narrow.steps[20].on,
        "the step outside the bar is held, not destroyed"
    );

    // Back again: the held note plays, unchanged. This is the whole point of the round.
    let back = narrow.with_grid(Grid::ThirtySecond);
    assert_eq!(back.len(), 32);
    assert!(back.steps[20].on, "the note came back");
    assert_eq!(back.steps[20].pitch, Pitch::C);
    assert_eq!(back, wide, "narrowing and widening is the identity");
}

#[test]
fn every_slot_above_len_is_not_played() {
    let steps = [Step::note(Pitch::G, 0); PATTERN_SLOTS];
    for grid in Grid::ALL {
        for pattern in [Pattern::empty_in(grid), Pattern::from_steps_in(grid, steps)] {
            for (index, step) in pattern.steps.iter().enumerate().skip(pattern.len()) {
                assert_eq!(
                    *step,
                    Step::rest(),
                    "{} slot {index} holds sound from a constructor",
                    grid.name()
                );
            }
        }
        // A grid *change* is the one path that may hold a note above the bar, and it must not play it.
        let held = Pattern::from_steps_in(Grid::ThirtySecond, steps).with_grid(grid);
        assert!(
            held.iter().all(|step| step.on),
            "{} plays only its own bar",
            grid.name()
        );
        assert_eq!(held.iter().count(), held.len());
    }
}

#[test]
fn the_file_writes_the_steps_that_play() {
    let sixteenth = Pattern::from_steps([Step::note(Pitch::A, 1); 16]);
    let json: serde_json::Value = serde_json::to_value(sixteenth).unwrap();
    assert_eq!(json["grid"], "1/16");
    assert_eq!(json["steps"].as_array().unwrap().len(), 16);

    let wide = Pattern::empty_in(Grid::ThirtySecond);
    let json: serde_json::Value = serde_json::to_value(wide).unwrap();
    assert_eq!(json["grid"], "1/32");
    assert_eq!(json["steps"].as_array().unwrap().len(), 32);
}

#[test]
fn a_version_twelve_pattern_reads_as_sixteenths() {
    // What a version-12 build wrote: sixteen steps and no grid at all.
    let mut steps = vec![
        serde_json::json!({"on": false, "pitch": "C", "octave_offset": 0,
        "accent": false, "slide": false, "velocity": 127, "hits": 0, "accents": 0});
        16
    ];
    steps[0] = serde_json::json!({"on": true, "pitch": "A", "octave_offset": 1,
        "accent": false, "slide": false, "velocity": 127, "hits": 0, "accents": 0});
    let text = serde_json::json!({ "steps": steps }).to_string();
    let pattern: Pattern = serde_json::from_str(&text).unwrap();
    assert_eq!(pattern.grid, Grid::Sixteenth);
    assert_eq!(pattern.len(), 16);
    assert!(pattern.steps[0].on, "the sixteen steps came through");
}

#[test]
fn a_short_list_pads_and_a_long_one_truncates() {
    let short = serde_json::json!({ "grid": "1/32", "steps": [] }).to_string();
    let pattern: Pattern = serde_json::from_str(&short).unwrap();
    assert_eq!(pattern.len(), 32);
    assert!(
        pattern.steps.iter().all(|step| *step == Step::rest()),
        "padded with rests"
    );

    let steps = vec![
        serde_json::json!({"on": true, "pitch": "A", "octave_offset": 1,
        "accent": false, "slide": false, "velocity": 127, "hits": 0, "accents": 0});
        64
    ];
    let long = serde_json::json!({ "grid": "1/16", "steps": steps }).to_string();
    let pattern: Pattern = serde_json::from_str(&long).unwrap();
    assert_eq!(pattern.len(), 16, "a 1/16 bar reads sixteen of them");
    for (index, step) in pattern.steps.iter().enumerate() {
        assert_eq!(step.on, index < 16, "the rest are rested, not played");
    }
}

/// The `GRID` key cycles the catalogue in `ALL`'s order and wraps: sixteenths, thirty-seconds, eighth-note triplets, and
/// round again. A full `match`, so a fourth grid added to the catalogue fails to compile here until it is placed.
#[test]
fn the_grid_key_cycles_the_catalogue() {
    assert_eq!(Grid::Sixteenth.next(), Grid::ThirtySecond);
    assert_eq!(Grid::ThirtySecond.next(), Grid::EighthTriplet);
    assert_eq!(Grid::EighthTriplet.next(), Grid::Sixteenth);
}

/// The selector's down arrow walks the same catalogue backwards and wraps opposite the key's cycle, so a step back
/// undoes a step forward from every grid.
#[test]
fn the_grid_arrow_steps_the_catalogue_backwards() {
    assert_eq!(Grid::Sixteenth.previous(), Grid::EighthTriplet);
    assert_eq!(Grid::ThirtySecond.previous(), Grid::Sixteenth);
    assert_eq!(Grid::EighthTriplet.previous(), Grid::ThirtySecond);
    for grid in Grid::ALL {
        assert_eq!(grid.next().previous(), grid);
        assert_eq!(grid.previous().next(), grid);
    }
}

/// A press to a narrower grid rests whatever falls outside the new bar, and the status line counts what that cost in
/// steps that *sounded*, not slots that stopped being drawn — a rest that falls outside has cost the player nothing.
#[test]
fn a_press_counts_the_sound_it_would_drop() {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[0] = Step::note(Pitch::A, 1);
    steps[20] = Step::note(Pitch::C, 2);
    steps[21] = Step::note(Pitch::D, 2);
    steps[22] = Step::rest(); // a rest is not sound, however far outside the bar it sits
    let wide = Pattern::from_steps_in(Grid::ThirtySecond, steps);

    assert_eq!(wide.held_steps_beyond(Grid::EighthTriplet), 2);
    assert_eq!(
        wide.held_steps_beyond(Grid::ThirtySecond),
        0,
        "nothing sounds past a bar that holds it all"
    );
    assert_eq!(
        wide.with_grid(Grid::Sixteenth)
            .held_steps_beyond(Grid::Sixteenth),
        2,
        "narrowed to sixteenths the two notes are held, and counted as what stops playing"
    );
}

/// A note a grid change stopped playing travels through the file and plays again when a wider grid arrives; a pattern
/// with nothing held writes **no `held` key**, so its bytes are what they were before the field existed.
#[test]
fn a_held_note_travels_through_the_file_and_plays_again() {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[20] = Step::note(Pitch::C, 2);
    let wide = Pattern::from_steps_in(Grid::ThirtySecond, steps);
    let narrow = wide.with_grid(Grid::EighthTriplet);

    let json = serde_json::to_string(&narrow).unwrap();
    assert!(
        json.contains("\"held\""),
        "the held note is written: {json}"
    );
    let back: Pattern = serde_json::from_str(&json).unwrap();
    assert_eq!(back.len(), 12);
    assert!(back.steps[20].on, "the held note is restored above the bar");
    assert_eq!(
        back.with_grid(Grid::ThirtySecond),
        wide,
        "and widening plays it again"
    );

    let plain = serde_json::to_string(&Pattern::empty()).unwrap();
    assert!(
        !plain.contains("held"),
        "an untouched pattern keeps its bytes: {plain}"
    );
}

/// A canonical rest above the bar is silence, not a held note: mapping pitches must leave it canonical so a silent
/// pattern never grows a spurious `held` array. An in-bar rest still maps, and a non-canonical held slot above the bar
/// still maps and stays held.
#[test]
fn mapped_pitches_leaves_canonical_trailing_rests_alone_and_maps_a_held_step() {
    let empty = Pattern::empty_in(Grid::Sixteenth);
    let mapped = empty.mapped_pitches(|midi| midi + 1);
    assert_eq!(
        mapped.steps[0].midi(),
        empty.steps[0].midi() + 1,
        "an in-bar rest's stored pitch still maps"
    );
    assert!(
        mapped.steps[empty.len()..]
            .iter()
            .all(|step| *step == Step::rest()),
        "every slot above the bar stays a canonical rest"
    );
    let json = serde_json::to_string(&mapped).unwrap();
    assert!(
        !json.contains("\"held\""),
        "a mapped silent pattern writes no held array: {json}"
    );

    let held_step = Step::note(Pitch::C, 3);
    let mut held = Pattern::empty_in(Grid::Sixteenth);
    held.steps[20] = held_step;
    let mapped_held = held.mapped_pitches(|midi| midi + 1);
    assert_eq!(
        mapped_held.steps[20].midi(),
        held_step.midi() + 1,
        "a held step above the bar still maps"
    );
    let json = serde_json::to_string(&mapped_held).unwrap();
    assert!(
        json.contains("\"held\""),
        "the held step still writes its held array: {json}"
    );
}

#[test]
fn a_step_length_round_trips_and_defaults_to_one() {
    let mut p = Pattern::empty();
    p.steps[0] = Step {
        length: 2,
        ..Step::note(Pitch::C, 3)
    };
    let json = serde_json::to_value(p).unwrap();
    assert_eq!(json["steps"][0]["length"], 2, "a length is written");
    let back: Pattern = serde_json::from_value(json).unwrap();
    assert_eq!(back.steps[0].length, 2, "and reads back");

    let one = Pattern::from_steps([Step::note(Pitch::A, 1)]);
    let value = serde_json::to_value(one).unwrap();
    assert!(
        value["steps"][0].get("length").is_none(),
        "a length of one is the default and is not written"
    );

    let raw = serde_json::json!({
        "grid": "1/16",
        "steps": [{"on": true, "pitch": "A", "octave_offset": 1, "accent": false,
                   "slide": false, "velocity": 127, "hits": 0, "accents": 0}]
    });
    let p: Pattern = serde_json::from_value(raw).unwrap();
    assert_eq!(p.steps[0].length, 1, "a missing length is one");
    assert_eq!(p.steps[0].length, DEFAULT_STEP_LENGTH);
}

#[test]
fn a_pre_24_pattern_reads_without_notes_or_length() {
    let step = r#"{"on":false,"pitch":"C","octave_offset":0,"accent":false,"slide":false,"velocity":127,"hits":0,"accents":0}"#;
    let steps = vec![step; 16].join(",");
    let raw = format!(r#"{{"grid":"1/16","steps":[{steps}]}}"#);
    let p: Pattern = serde_json::from_str(&raw).unwrap();
    assert!(p.notes.iter().all(Option::is_none), "no notes in the file");
    assert!(
        p.steps.iter().all(|s| s.length == 1),
        "every length defaults to one"
    );
    let again = serde_json::to_string(&p).unwrap();
    assert_eq!(again, raw, "the old bytes come back unchanged");
}

#[test]
fn a_note_table_round_trips_and_skips_when_empty() {
    let mut p = Pattern::empty();
    let a = Note::new(Pitch::C, 3, 100, true, 2, 3);
    let b = Note::new(Pitch::G, 4, 80, false, 5, 1);
    assert_eq!(p.add_note(a), Some(0));
    assert_eq!(p.add_note(b), Some(1));

    let json = serde_json::to_value(p).unwrap();
    assert_eq!(json["notes"].as_array().unwrap().len(), 2);
    let back: Pattern = serde_json::from_value(json).unwrap();
    assert_eq!(back, p);
    assert_eq!(back.notes().count(), 2);

    let empty = serde_json::to_value(Pattern::empty()).unwrap();
    assert!(
        empty.get("notes").is_none(),
        "an empty note table writes no notes key"
    );
}

#[test]
fn malformed_notes_are_normalised_to_the_table() {
    let mut notes = vec![
        serde_json::json!({"start": 40, "length": 1, "pitch": "C", "octave_offset": 3,
                           "velocity": 127, "accent": false}),
        serde_json::json!({"start": 0, "length": 0, "pitch": "C", "octave_offset": 3,
                           "velocity": 127, "accent": false}),
        serde_json::json!({"start": 30, "length": 8, "pitch": "C", "octave_offset": 3,
                           "velocity": 127, "accent": false}),
        serde_json::json!({"start": 1, "length": 1, "pitch": "C", "octave_offset": 3,
                           "velocity": 200, "accent": false}),
        serde_json::json!({"start": 2, "length": 1, "pitch": "CHigh", "octave_offset": 0,
                           "velocity": 127, "accent": false}),
    ];
    for _ in 0..129 {
        notes.push(serde_json::json!({"start": 3, "length": 1, "pitch": "C",
            "octave_offset": 3, "velocity": 127, "accent": false}));
    }
    let raw = serde_json::json!({"grid": "1/16", "steps": [], "notes": notes});
    let p: Pattern = serde_json::from_value(raw).unwrap();

    assert_eq!(p.note_count(), MAX_NOTES, "excess notes truncate");
    let live: Vec<Note> = p.notes().copied().collect();
    assert!(
        live.iter()
            .all(|n| { (n.start as usize) < PATTERN_SLOTS && n.length >= 1 && n.velocity <= 127 }),
        "every stored note is inside the table invariant"
    );
    assert_eq!(
        (live[0].start, live[0].length),
        (30, 8),
        "a long note keeps its length past the bar"
    );
    assert_eq!(live[1].velocity, 127, "velocity clamps to MIDI full scale");
    assert_eq!(
        (live[2].pitch, live[2].octave_offset),
        (Pitch::C, 1),
        "CHigh folds into C an octave up"
    );
    assert!(
        live.iter().all(|n| n.pitch != Pitch::CHigh),
        "no note keeps the uncanonical spelling"
    );
    assert!(
        live.iter().all(|n| n.start != 40),
        "a note starting outside the bar is dropped"
    );
}

/// A whole-cell note may run past the bar: its length is `u16` cells and the file keeps it whole, while a note
/// outside the start table or with no length at all is still dropped.
#[test]
fn a_note_length_beyond_the_bar_survives_serde_and_normalisation() {
    let mut p = Pattern::empty();
    assert_eq!(
        p.add_note(Note::new(Pitch::C, 3, 127, false, 2, 40)),
        Some(0)
    );
    let json = serde_json::to_value(p).unwrap();
    let back: Pattern = serde_json::from_value(json).unwrap();
    let note = *back.notes().next().unwrap();
    assert_eq!(
        note.length, 40,
        "a note longer than the bar keeps its length"
    );
    assert_eq!(note.end(), 42, "and ends where its cells say");

    // The old 8-bit, bar-bounded clamp is gone: a hand-edited 300-cell note is kept whole.
    let raw = serde_json::json!({"grid": "1/16", "steps": [], "notes": [
        {"start": 0, "length": 300, "pitch": "C", "octave_offset": 3,
         "velocity": 127, "accent": false},
        {"start": 1, "length": 0, "pitch": "C", "octave_offset": 3,
         "velocity": 127, "accent": false},
        {"start": 32, "length": 1, "pitch": "C", "octave_offset": 3,
         "velocity": 127, "accent": false}
    ]});
    let p: Pattern = serde_json::from_value(raw).unwrap();
    let live: Vec<Note> = p.notes().copied().collect();
    assert_eq!(
        live.len(),
        1,
        "a zero length or a start outside the table drops"
    );
    assert_eq!(live[0].length, 300, "a 300-cell note reads back unchanged");
    assert_eq!(live[0].end(), 300);
}

/// The step path is unchanged: a step is still bar-bounded, so converting steps to notes clips its length to the
/// cells left in the bar.
#[test]
fn notes_from_steps_still_clip_a_step_length_to_the_bar() {
    let mut p = Pattern::empty();
    p.steps[14] = Step {
        length: 4,
        ..Step::note(Pitch::C, 3)
    };
    let converted = p.notes_from_steps();
    let note = *converted.notes().next().unwrap();
    assert_eq!(
        (note.start, note.length),
        (14, 2),
        "a step at 14 with length 4 becomes a two-cell note"
    );
    assert_eq!(note.end(), 16);
}

#[test]
fn a_removed_slot_does_not_change_the_saved_or_compared_pattern() {
    let mut p = Pattern::empty();
    p.add_note(Note::new(Pitch::C, 3, 100, false, 1, 2));
    p.add_note(Note::new(Pitch::E, 3, 110, true, 4, 1));
    p.remove_note(0);
    let json = serde_json::to_string(&p).unwrap();
    let back: Pattern = serde_json::from_str(&json).unwrap();
    assert_eq!(p, back, "the gap is not part of what the pattern is");
    assert_eq!(back.note_count(), 1);
}

#[test]
fn an_out_of_range_note_round_trips_through_json() {
    let mut p = Pattern::empty();
    p.add_note(Note::new(Pitch::B, 5, DEFAULT_VELOCITY, false, 0, 1));
    assert!(p.notes().next().unwrap().audible());

    let up = p.transposed(1);
    assert!(!up.notes().next().unwrap().audible());
    let json = serde_json::to_string(&up).unwrap();
    let back: Pattern = serde_json::from_str(&json).unwrap();
    assert_eq!(back, up, "the out-of-range note survives the file");
    assert!(!back.notes().next().unwrap().audible());
    assert_eq!(back.transposed(-1), p, "and transposes back audible");
}

#[test]
fn notes_are_held_by_a_narrower_grid_and_return_when_widened() {
    let mut wide = Pattern::empty_in(Grid::ThirtySecond);
    wide.add_note(Note::new(Pitch::C, 3, DEFAULT_VELOCITY, false, 20, 1));
    let narrow = wide.with_grid(Grid::Sixteenth);

    assert_eq!(narrow.notes().count(), 1, "the note survives narrowing");
    assert_eq!(
        narrow.held_notes_beyond(Grid::Sixteenth),
        1,
        "one note is past the shorter bar"
    );
    assert_eq!(
        narrow.held_notes_beyond(Grid::ThirtySecond),
        0,
        "nothing is held by the bar it fits in"
    );
    assert_eq!(narrow.with_grid(Grid::ThirtySecond), wide);
}

#[test]
fn transposing_a_pattern_moves_its_notes() {
    let mut p = Pattern::empty();
    p.add_note(Note::new(Pitch::C, 2, 100, true, 4, 3));
    let moved = p.transposed(1);
    let note = *moved.notes().next().unwrap();
    assert_eq!(note.pitch, Pitch::CSharp);
    assert_eq!(note.octave_offset, 2);
    assert_eq!(
        (note.start, note.length, note.velocity, note.accent),
        (4, 3, 100, true),
        "everything but the pitch stays put"
    );
}

#[test]
fn an_out_of_range_note_is_kept_silent_and_transposes_back() {
    let mut p = Pattern::empty();
    p.add_note(Note::new(Pitch::B, 5, DEFAULT_VELOCITY, false, 0, 1));
    assert!(p.notes().next().unwrap().audible());

    let up = p.transposed(1);
    assert_eq!(up.note_count(), 1, "an out-of-range note is kept");
    let note = *up.notes().next().unwrap();
    assert!(!note.audible(), "and answers silent");
    assert!(
        up.notes().all(|n| !n.audible()),
        "playback's audible filter skips it"
    );

    let back = up.transposed(-1);
    assert!(back.notes().next().unwrap().audible());
    assert_eq!(back, p, "transposing out and back is the identity");
}

#[test]
fn notes_from_steps_keeps_pitch_velocity_accent_and_length() {
    let mut p = Pattern::empty();
    p.steps[0] = Step {
        velocity: 90,
        accent: true,
        length: 3,
        slide: true,
        ..Step::note(Pitch::A, 1)
    };
    p.steps[2] = Step {
        length: 20,
        ..Step::note(Pitch::C, 3)
    };
    p.steps[4] = Step::rest();
    p.steps[5] = Step::note(Pitch::B, 6); // outside the playable range
    p.steps[15] = Step {
        length: 4,
        ..Step::note(Pitch::E, 2)
    };
    p.steps[20] = Step::note(Pitch::G, 2); // outside this bar

    let converted = p.notes_from_steps();
    let notes: Vec<Note> = converted.notes().copied().collect();
    assert_eq!(notes.len(), 3, "only sounding audible in-bar steps");
    assert_eq!(
        (
            notes[0].start,
            notes[0].length,
            notes[0].pitch,
            notes[0].octave_offset,
            notes[0].velocity,
            notes[0].accent
        ),
        (0, 3, Pitch::A, 1, 90, true),
        "pitch, octave, velocity, accent and length come through"
    );
    assert_eq!(
        (notes[1].start, notes[1].length),
        (2, 14),
        "clipped to the bar"
    );
    assert_eq!(
        (notes[2].start, notes[2].length),
        (15, 1),
        "clipped at the end"
    );
    assert_eq!(converted.steps, p.steps, "the steps are left alone");
}
