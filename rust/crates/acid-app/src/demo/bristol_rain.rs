use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::pattern::Pattern;
use acid_core::pitch::Pitch;

/// Bristol Rain: a 96-bar trip-hop song at 84 BPM (about 4:34) in the spirit of the Bristol sound — a dusty chopped
/// break, dark sub bass, detuned electric keys, eerie strings and a sparse haunting lead over a D-minor cycle.
///
/// Every pattern is original material written here; no recording, lyric, MIDI file or other external asset is used.
pub(super) fn song() -> Demo {
    const BPM: f32 = 84.0;

    // CHOPPER — DUSTY BREAKS: the factory `boom-bap-86` Hip-Hop break sliced by the sixteenth grid and edited by
    // slice note. Slots 0-7 are the boom-bap grooves and fills; slots 8-15 are sparse intros, breakdown drops, builds
    // and the ending. Every bar presses 0..=15 on the break's own slice table (MIDI 36..=51).
    let chopper_patterns = vec![
        // 0 — the whole break with a ghosted repeat on the second and fourth beats.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 4),
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        // 1 — half-time: kick, snare and a closing pickup only.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (14, 14)]),
        // 2 — ghost chops answering each beat.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (6, 6),
            (8, 8),
            (10, 10),
            (12, 12),
            (14, 14),
        ]),
        // 3 — a late kick and a half-time pickup.
        slice_bar(&[(0, 0), (6, 6), (8, 8), (14, 14)]),
        // 4 — chorus push: an extra offbeat chop and a closing roll.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (5, 5),
            (8, 8),
            (10, 10),
            (12, 12),
            (14, 14),
            (15, 15),
        ]),
        // 5 — a tight fill into the next phrase.
        slice_bar(&[
            (0, 0),
            (4, 4),
            (8, 8),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 6 — a roll build: the slices gather into a full-bar push.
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
        // 7 — a sparse drop.
        slice_bar(&[(0, 0), (8, 8), (10, 10), (14, 14)]),
        // 8 — intro sparse: four slices letting the room breathe.
        slice_bar(&[(0, 0), (4, 4), (6, 6), (12, 12)]),
        // 9 — verse light groove.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (10, 10), (12, 12)]),
        // 10 — filtered chops: a re-ordered half-time figure.
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10)]),
        // 11 — a buildup roll from the middle of the bar.
        slice_bar(&[
            (0, 0),
            (3, 3),
            (6, 6),
            (8, 8),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 12 — peak variation with ghosted pairs.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (3, 3),
            (4, 4),
            (6, 6),
            (8, 8),
            (9, 9),
            (11, 11),
            (12, 12),
            (14, 14),
            (15, 15),
        ]),
        // 13 — bridge half-time with a late chop.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (13, 15)]),
        // 14 — ending sparse: three slices over the bar.
        slice_bar(&[(0, 0), (6, 6), (12, 12)]),
        // 15 — the final resolve: sparse hits and a last slice.
        slice_bar(&[(0, 0), (8, 8), (12, 12), (14, 14), (15, 15)]),
    ];

    // TEXZY — DARK BASS: sub-bass lines in D minor over Dm | Bb | F | C | Dm | Gm | Am | Dm. Slots 0-7 are deep
    // roots and slow descents; slots 8-15 are syncopated, ghost-noted answers and a long closing D sub.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 1, 6, 116, true),
            (6, Pitch::D, 1, 2, 94, false),
            (8, Pitch::D, 2, 4, 104, false),
            (12, Pitch::A, 1, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 1, 8, 116, true),
            (8, Pitch::ASharp, 2, 4, 102, false),
            (12, Pitch::F, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 1, 6, 114, true),
            (6, Pitch::F, 1, 2, 94, false),
            (8, Pitch::C, 2, 4, 102, false),
            (12, Pitch::F, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 112, true),
            (8, Pitch::G, 1, 4, 102, false),
            (12, Pitch::C, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 4, 116, true),
            (4, Pitch::D, 1, 4, 98, false),
            (8, Pitch::A, 1, 4, 104, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 1, 8, 114, true),
            (8, Pitch::D, 2, 4, 102, false),
            (12, Pitch::ASharp, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 6, 114, true),
            (6, Pitch::A, 1, 2, 92, false),
            (8, Pitch::E, 2, 4, 102, false),
            (12, Pitch::A, 2, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 12, 116, true),
            (12, Pitch::F, 2, 2, 96, false),
            (14, Pitch::A, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 4, 116, true),
            (3, Pitch::D, 1, 1, 84, false),
            (4, Pitch::A, 1, 4, 100, false),
            (8, Pitch::D, 2, 4, 104, false),
            (11, Pitch::F, 2, 1, 88, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 1, 4, 116, true),
            (2, Pitch::ASharp, 1, 2, 94, false),
            (4, Pitch::F, 1, 4, 100, false),
            (8, Pitch::ASharp, 2, 4, 104, false),
            (14, Pitch::D, 2, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 1, 4, 112, true),
            (4, Pitch::C, 2, 4, 100, false),
            (6, Pitch::C, 2, 2, 90, false),
            (8, Pitch::F, 2, 4, 104, false),
            (12, Pitch::A, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 112, true),
            (4, Pitch::G, 1, 4, 98, false),
            (8, Pitch::C, 2, 4, 102, false),
            (10, Pitch::E, 2, 2, 90, false),
            (12, Pitch::G, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 1, 2, 116, true),
            (2, Pitch::D, 1, 2, 90, false),
            (4, Pitch::D, 1, 2, 96, false),
            (8, Pitch::A, 1, 2, 104, false),
            (10, Pitch::A, 1, 2, 90, false),
            (12, Pitch::D, 2, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 1, 4, 112, true),
            (4, Pitch::D, 2, 4, 98, false),
            (8, Pitch::G, 2, 4, 102, false),
            (12, Pitch::ASharp, 1, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 112, true),
            (4, Pitch::E, 2, 4, 98, false),
            (8, Pitch::A, 2, 4, 102, false),
            (12, Pitch::C, 2, 4, 96, false),
        ]),
        // 15 — the long closing D sub.
        note_bar(&[(0, Pitch::D, 1, 16, 116, true)]),
    ];

    // CORGY — TRIP KEYS: dark detuned electric keys. Slots 0-7 hold four-note D-minor voicings; slots 8-15 are
    // syncopated comping chords for the same eight-bar cycle.
    let key_voicings: [[(Pitch, i8); 4]; 8] = [
        [(Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4)],
        [
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
            (Pitch::F, 3),
            (Pitch::A, 3),
        ],
        [(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::F, 4)],
        [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::C, 4)],
        [(Pitch::D, 3), (Pitch::F, 3), (Pitch::A, 3), (Pitch::D, 4)],
        [
            (Pitch::G, 2),
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
            (Pitch::G, 3),
        ],
        [(Pitch::A, 2), (Pitch::C, 3), (Pitch::E, 3), (Pitch::A, 3)],
        [(Pitch::D, 3), (Pitch::A, 3), (Pitch::D, 4), (Pitch::F, 4)],
    ];
    let mut key_patterns: Vec<Pattern> = Vec::new();
    for voicing in key_voicings {
        key_patterns.push(held_chord(&voicing, 100));
    }
    key_patterns.push(stab_chords(&key_voicings[0], &[0, 6, 10], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[1], &[0, 4, 8, 12], 2, 102));
    key_patterns.push(stab_chords(&key_voicings[2], &[0, 3, 8, 14], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[3], &[0, 4, 6, 10, 12], 1, 104));
    key_patterns.push(stab_chords(&key_voicings[4], &[0, 5, 10], 3, 102));
    key_patterns.push(stab_chords(&key_voicings[5], &[0, 4, 9, 12], 2, 104));
    key_patterns.push(stab_chords(&key_voicings[6], &[0, 6, 8, 14], 2, 102));
    key_patterns.push(stab_chords(&key_voicings[7], &[0, 4, 8], 4, 104));

    // JUNIOR — DARK STRINGS: eerie choir beds. Slots 0-7 hold low D-minor voicings; slots 8-15 are two- and
    // four-entry swells over the same cycle.
    let string_voicings: [[(Pitch, i8); 4]; 8] = [
        [(Pitch::D, 2), (Pitch::A, 2), (Pitch::D, 3), (Pitch::F, 3)],
        [
            (Pitch::ASharp, 1),
            (Pitch::F, 2),
            (Pitch::ASharp, 2),
            (Pitch::D, 3),
        ],
        [(Pitch::F, 2), (Pitch::C, 3), (Pitch::F, 3), (Pitch::A, 3)],
        [(Pitch::C, 2), (Pitch::G, 2), (Pitch::C, 3), (Pitch::E, 3)],
        [(Pitch::D, 2), (Pitch::A, 2), (Pitch::F, 3), (Pitch::A, 3)],
        [
            (Pitch::G, 2),
            (Pitch::D, 3),
            (Pitch::G, 3),
            (Pitch::ASharp, 3),
        ],
        [(Pitch::A, 1), (Pitch::E, 2), (Pitch::A, 2), (Pitch::C, 3)],
        [(Pitch::D, 2), (Pitch::F, 3), (Pitch::A, 3), (Pitch::D, 4)],
    ];
    let mut string_patterns: Vec<Pattern> = Vec::new();
    for voicing in string_voicings {
        string_patterns.push(held_chord(&voicing, 94));
    }
    string_patterns.push(stab_chords(&string_voicings[0], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[1], &[0, 4, 8, 12], 4, 100));
    string_patterns.push(stab_chords(&string_voicings[2], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[3], &[0, 6, 10], 3, 100));
    string_patterns.push(stab_chords(&string_voicings[4], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[5], &[0, 4, 12], 4, 100));
    string_patterns.push(stab_chords(&string_voicings[6], &[0, 8], 8, 102));
    string_patterns.push(stab_chords(&string_voicings[7], &[0, 6, 12], 4, 104));

    // CEAZY — EERIE LEAD: sparse haunting flute phrases in D minor. Slots 0-7 are the verse phrases over the cycle;
    // slots 8-15 are the higher-register answers and the closing resolve on D.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::D, 4, 4, 100, true),
            (8, Pitch::A, 4, 6, 92, false),
        ]),
        note_bar(&[
            (2, Pitch::F, 4, 4, 96, false),
            (10, Pitch::D, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 4, 98, true),
            (6, Pitch::A, 4, 6, 90, false),
            (14, Pitch::F, 4, 2, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 6, 98, true),
            (8, Pitch::E, 4, 4, 90, false),
        ]),
        note_bar(&[
            (4, Pitch::D, 5, 4, 98, false),
            (10, Pitch::F, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 4, 4, 96, true),
            (6, Pitch::G, 4, 4, 88, false),
            (12, Pitch::D, 5, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 4, 96, true),
            (8, Pitch::C, 5, 6, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 4, 100, true),
            (6, Pitch::F, 5, 4, 90, false),
            (12, Pitch::D, 5, 4, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 94, true),
            (4, Pitch::C, 5, 2, 88, false),
            (8, Pitch::D, 5, 6, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::F, 4, 6, 96, true),
            (8, Pitch::D, 5, 4, 90, false),
            (14, Pitch::C, 5, 2, 86, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 5, 4, 98, true),
            (6, Pitch::G, 5, 4, 88, false),
            (12, Pitch::F, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 8, 96, true),
            (10, Pitch::C, 5, 4, 86, false),
        ]),
        note_bar(&[
            (2, Pitch::D, 5, 4, 94, false),
            (8, Pitch::F, 5, 4, 88, false),
            (12, Pitch::A, 5, 4, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 4, 94, true),
            (6, Pitch::ASharp, 4, 4, 86, false),
            (10, Pitch::D, 5, 6, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 5, 4, 94, true),
            (6, Pitch::A, 4, 4, 86, false),
            (12, Pitch::E, 5, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 12, 96, true),
            (14, Pitch::A, 4, 2, 84, false),
        ]),
    ];

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Chorus 1 24-39, Breakdown 40-47, Verse 2
    // 48-63, Bridge/Build 64-71, Chorus 2/Peak 72-87 and Outro/Ending 88-95. The bass waits four bars before
    // entering; the lead waits for bar 16 and stands out of the breakdown. Every eight-bar cycle follows
    // Dm | Bb | F | C | Dm | Gm | Am | Dm and the final bar resolves on D minor.
    let shape_a = [0, 1, 2, 3, 4, 5, 6, 7];
    let shape_b = [8, 9, 10, 11, 12, 13, 14, 15];
    let run = |slots: &[usize]| -> Vec<(Option<usize>, usize)> {
        slots.iter().map(|&slot| (Some(slot), 1)).collect()
    };
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 96, "Bristol Rain's form is 96 bars");
        built
    };

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend(run(&shape_b)); // Intro 0-7
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1 8-23
    chopper_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 1 24-39
    chopper_segments.extend(run(&shape_b)); // Breakdown 40-47
    chopper_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 2 48-63
    chopper_segments.extend(run(&[10, 11, 12, 13, 14, 15, 8, 9])); // Bridge/Build 64-71
    chopper_segments.extend(cycle(&[4, 5, 6, 7, 0, 1, 2, 3], 2)); // Chorus 2/Peak 72-87
    chopper_segments.extend(run(&[12, 13, 14, 15, 8, 9, 10, 15])); // Outro/Ending 88-95
    let chopper_form = build_form(&chopper_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([(None, 4)]); // Intro 0-3: the break and keys open alone
    bass_segments.extend(run(&[0, 1, 2, 3])); // Intro 4-7
    bass_segments.extend(cycle(&shape_a, 2)); // Verse 1 8-23
    bass_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    bass_segments.extend(run(&[15, 7, 6, 7, 14, 13, 7, 15])); // Breakdown 40-47
    bass_segments.extend(cycle(&shape_a, 2)); // Verse 2 48-63
    bass_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    bass_segments.extend(cycle(&[0, 8, 1, 9, 2, 10, 3, 11], 2)); // Chorus 2/Peak 72-87
    bass_segments.extend(run(&[15, 14, 13, 12, 11, 10, 9, 15])); // Outro/Ending 88-95
    let bass_form = build_form(&bass_segments);

    let mut key_segments: Vec<(Option<usize>, usize)> = Vec::new();
    key_segments.extend(cycle(&shape_a, 1)); // Intro 0-7
    key_segments.extend(cycle(&shape_b, 2)); // Verse 1 8-23
    key_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    key_segments.extend(cycle(&shape_a, 1)); // Breakdown 40-47
    key_segments.extend(cycle(&shape_b, 2)); // Verse 2 48-63
    key_segments.extend(cycle(&shape_a, 1)); // Bridge/Build 64-71
    key_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    key_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let key_form = build_form(&key_segments);

    let mut string_segments: Vec<(Option<usize>, usize)> = Vec::new();
    string_segments.extend(cycle(&shape_a, 1)); // Intro 0-7
    string_segments.extend(cycle(&shape_b, 2)); // Verse 1 8-23
    string_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    string_segments.extend(cycle(&shape_a, 1)); // Breakdown 40-47
    string_segments.extend(cycle(&shape_b, 2)); // Verse 2 48-63
    string_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    string_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    string_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let string_form = build_form(&string_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([(None, 8)]); // Intro 0-7: the lead waits
    lead_segments.extend([(None, 8)]); // Verse 1 8-15: the lead waits
    lead_segments.extend(run(&shape_a)); // Verse 1 16-23
    lead_segments.extend(cycle(&shape_b, 2)); // Chorus 1 24-39
    lead_segments.extend([(None, 8)]); // Breakdown 40-47: the lead stands out
    lead_segments.extend(cycle(&shape_a, 2)); // Verse 2 48-63
    lead_segments.extend(cycle(&shape_b, 1)); // Bridge/Build 64-71
    lead_segments.extend(cycle(&shape_b, 2)); // Chorus 2/Peak 72-87
    lead_segments.extend(run(&shape_a)); // Outro/Ending 88-95
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &chopper_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &key_form);
    place_form(&mut arrangement, 4, &string_form);
    place_form(&mut arrangement, 5, &lead_form);

    let eighth_dotted = position_of(Division::EighthDotted, &Division::ALL);
    let quarter_dotted = position_of(Division::QuarterDotted, &Division::ALL);

    // Devices in timeline lane order. The break is compressed and feeds a dark room; the bass is compressed, driven
    // and dry in the centre; the keys run chorus into the rack reverb; the strings run chorus into both rack sends;
    // the lead runs an eighth-dotted delay with reverb and delay sends. Rack reverb slot 0, a long dubby delay in slot
    // 1 and a gentle warm EQ sit under a master below unity.
    let mut chopper_device = saved_device(
        1,
        DeviceKind::Chopper,
        "DUSTY BREAKS",
        bank_of(&chopper_patterns),
        0.64,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("boom-bap-86")
        .expect("boom-bap-86 is a shipped Hip-Hop factory break");
    chopper_device.chopper.break_name = Some(break_meta.name.to_string());
    chopper_device.chopper.bar_start = break_meta.bar_start;
    chopper_device.chopper.bar_end = break_meta.bar_end;
    chopper_device.chopper.speed = crate::state::DEFAULT_CHOPPER_SPEED;
    chopper_device.chopper.repeat_random = false;
    chopper_device.chopper.stretch = false;
    chopper_device.knobs.cutoff = 0.50;
    chopper_device.knobs.resonance = 0.12;
    chopper_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.52, 0.46],
            [true, false],
        ),
        0.82,
        [0.26, 0.0],
    );
    chopper_device.mix.pan = -0.06;
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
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
        DeviceKind::Texzy,
        "DARK BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("LATE BASS".to_string());
    bass_device.knobs.cutoff = 0.54;
    bass_device.knobs.resonance = 0.10;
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
        "TRIP KEYS",
        bank_of(&key_patterns),
        0.54,
    );
    key_device.corgy.patch = Some("TRIP KEYS".to_string());
    key_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.46, 0.62],
            [false, false],
        ),
        0.72,
        [0.46, 0.0],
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
        "DARK STRINGS",
        bank_of(&string_patterns),
        0.48,
    );
    string_device.junior.patch = Some("DARK CHOIR".to_string());
    string_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.44, 0.64],
            [false, false],
        ),
        0.66,
        [0.50, 0.20],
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

    let mut lead_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "EERIE LEAD",
        bank_of(&lead_patterns),
        0.44,
    );
    lead_device.ceazy.patch = Some("FLUTE LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth_dotted, 0.42, 0.45],
            [false, false],
        ),
        0.30,
        [0.40, 0.30],
    );
    lead_device.mix.pan = 0.18;
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.36), (32, 0.58), (64, 0.44), (95, 0.62)],
        )],
    }];

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.86),
                (t(16), 0.89),
                (t(24), 0.94),
                (t(32), 0.92),
                (t(40), 0.84),
                (t(48), 0.88),
                (t(56), 0.86),
                (t(64), 0.88),
                (t(71), 0.94),
                (t(72), 0.95),
                (t(80), 0.94),
                (t(88), 0.90),
                (t(95), 0.86),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.48),
                (t(16), 0.56),
                (t(24), 0.62),
                (t(32), 0.58),
                (t(40), 0.72),
                (t(48), 0.60),
                (t(56), 0.54),
                (t(64), 0.62),
                (t(72), 0.70),
                (t(80), 0.64),
                (t(88), 0.56),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.46),
                (t(32), 0.42),
                (t(40), 0.28),
                (t(48), 0.40),
                (t(64), 0.38),
                (t(72), 0.32),
                (t(88), 0.46),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.32),
                (t(24), 0.38),
                (t(40), 0.48),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.40),
                (t(72), 0.54),
                (t(80), 0.48),
                (t(88), 0.36),
                (t(96), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.44),
                (t(16), 0.52),
                (t(32), 0.60),
                (t(40), 0.68),
                (t(48), 0.52),
                (t(64), 0.58),
                (t(72), 0.66),
                (t(88), 0.54),
                (t(96), 0.44),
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
                (t(0), 0.40),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.64),
                (t(40), 0.48),
                (t(48), 0.56),
                (t(56), 0.58),
                (t(64), 0.62),
                (t(71), 0.72),
                (t(72), 0.74),
                (t(80), 0.64),
                (t(88), 0.52),
                (t(96), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.26),
                (t(40), 0.14),
                (t(64), 0.30),
                (t(72), 0.32),
                (t(88), 0.18),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.30),
                (t(24), 0.44),
                (t(40), 0.32),
                (t(64), 0.50),
                (t(72), 0.54),
                (t(88), 0.36),
                (t(96), 0.30),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 1 },
            &[
                (t(0), 0.46),
                (t(24), 0.44),
                (t(40), 0.48),
                (t(64), 0.46),
                (t(72), 0.44),
                (t(96), 0.48),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.74),
                (t(16), 0.80),
                (t(24), 0.86),
                (t(40), 0.78),
                (t(48), 0.84),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(88), 0.82),
                (t(96), 0.74),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.10),
                (t(8), 0.16),
                (t(16), 0.22),
                (t(24), 0.26),
                (t(32), 0.24),
                (t(40), 0.48),
                (t(48), 0.30),
                (t(56), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(80), 0.34),
                (t(88), 0.42),
                (t(95), 0.52),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.58),
                (t(48), 0.54),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(88), 0.55),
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
                (t(0), 0.42),
                (t(16), 0.48),
                (t(32), 0.52),
                (t(40), 0.36),
                (t(48), 0.46),
                (t(64), 0.56),
                (t(72), 0.60),
                (t(88), 0.46),
                (t(96), 0.42),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.40),
                (t(8), 0.52),
                (t(16), 0.58),
                (t(24), 0.62),
                (t(40), 0.46),
                (t(48), 0.56),
                (t(56), 0.58),
                (t(64), 0.64),
                (t(71), 0.72),
                (t(72), 0.74),
                (t(80), 0.66),
                (t(88), 0.50),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.10),
                (t(24), 0.24),
                (t(40), 0.14),
                (t(64), 0.28),
                (t(72), 0.30),
                (t(88), 0.16),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::Pan { device: 2 },
            &[
                (t(0), 0.50),
                (t(24), 0.48),
                (t(48), 0.50),
                (t(72), 0.52),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 0 },
            &[
                (t(0), 0.70),
                (t(16), 0.76),
                (t(24), 0.82),
                (t(40), 0.74),
                (t(48), 0.78),
                (t(64), 0.82),
                (t(72), 0.86),
                (t(88), 0.76),
                (t(96), 0.70),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 2, slot: 1 },
            &[
                (t(0), 0.42),
                (t(16), 0.48),
                (t(24), 0.54),
                (t(40), 0.46),
                (t(48), 0.50),
                (t(64), 0.56),
                (t(72), 0.60),
                (t(88), 0.48),
                (t(96), 0.42),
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
                (t(48), 0.48),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(88), 0.52),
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
                (t(0), 0.40),
                (t(16), 0.48),
                (t(32), 0.54),
                (t(48), 0.44),
                (t(64), 0.58),
                (t(72), 0.62),
                (t(88), 0.48),
                (t(96), 0.40),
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
                (t(64), 0.36),
                (t(72), 0.40),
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
                (t(0), 0.58),
                (t(16), 0.64),
                (t(24), 0.68),
                (t(40), 0.56),
                (t(48), 0.66),
                (t(64), 0.72),
                (t(72), 0.76),
                (t(88), 0.64),
                (t(96), 0.58),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(3).automation.extend([
        lane(
            AutomationTarget::Pan { device: 3 },
            &[
                (t(0), 0.40),
                (t(8), 0.44),
                (t(24), 0.42),
                (t(40), 0.46),
                (t(48), 0.42),
                (t(64), 0.44),
                (t(72), 0.40),
                (t(88), 0.42),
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
                (t(48), 0.72),
                (t(64), 0.78),
                (t(72), 0.82),
                (t(88), 0.70),
                (t(96), 0.62),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.34),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.42),
                (t(40), 0.55),
                (t(48), 0.38),
                (t(64), 0.46),
                (t(72), 0.52),
                (t(88), 0.40),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.36),
                (t(40), 0.28),
                (t(48), 0.32),
                (t(64), 0.38),
                (t(72), 0.42),
                (t(88), 0.30),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.52),
                (t(16), 0.60),
                (t(24), 0.66),
                (t(40), 0.58),
                (t(48), 0.64),
                (t(64), 0.70),
                (t(72), 0.74),
                (t(88), 0.60),
                (t(96), 0.52),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Pan { device: 4 },
            &[
                (t(0), 0.58),
                (t(24), 0.60),
                (t(48), 0.58),
                (t(72), 0.60),
                (t(96), 0.58),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.54),
                (t(16), 0.62),
                (t(24), 0.68),
                (t(40), 0.70),
                (t(48), 0.64),
                (t(64), 0.70),
                (t(72), 0.74),
                (t(88), 0.62),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.34),
                (t(8), 0.42),
                (t(16), 0.50),
                (t(24), 0.56),
                (t(32), 0.52),
                (t(40), 0.66),
                (t(48), 0.46),
                (t(64), 0.58),
                (t(72), 0.62),
                (t(88), 0.48),
                (t(96), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(24), 0.24),
                (t(40), 0.36),
                (t(48), 0.20),
                (t(64), 0.28),
                (t(72), 0.32),
                (t(88), 0.20),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(16), 0.30),
                (t(24), 0.34),
                (t(40), 0.36),
                (t(48), 0.30),
                (t(64), 0.36),
                (t(72), 0.44),
                (t(88), 0.30),
                (t(96), 0.22),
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
                (t(40), 0.66),
                (t(48), 0.60),
                (t(64), 0.66),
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
                (t(0), 0.58),
                (t(24), 0.60),
                (t(48), 0.58),
                (t(72), 0.56),
                (t(96), 0.60),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 5, slot: 0 },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(24), 0.32),
                (t(40), 0.24),
                (t(48), 0.28),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(88), 0.26),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.28),
                (t(8), 0.34),
                (t(16), 0.42),
                (t(24), 0.48),
                (t(32), 0.42),
                (t(40), 0.52),
                (t(48), 0.38),
                (t(64), 0.44),
                (t(72), 0.54),
                (t(80), 0.46),
                (t(88), 0.40),
                (t(96), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.12),
                (t(16), 0.20),
                (t(24), 0.28),
                (t(40), 0.22),
                (t(48), 0.26),
                (t(64), 0.32),
                (t(72), 0.36),
                (t(88), 0.24),
                (t(96), 0.12),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.32),
                (t(16), 0.40),
                (t(24), 0.48),
                (t(40), 0.38),
                (t(48), 0.44),
                (t(64), 0.50),
                (t(72), 0.56),
                (t(88), 0.42),
                (t(96), 0.32),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.72, 0.52, 0.10],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [quarter_dotted, 0.55, 0.44],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.50,
        eq_high: 0.48,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            chopper_device,
            bass_device,
            key_device,
            string_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Bristol Rain",
        state,
    }
}
