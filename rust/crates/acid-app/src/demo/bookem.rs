use super::Demo;
use super::authoring::*;
use crate::arrangement::{Arrangement, TICKS_PER_BAR};
use crate::automation::AutomationTarget;
use crate::device::DeviceKind;
use crate::effects::{EffectKind, Routing};
use crate::knobs::Knob;
use crate::persist::{GlobalMix, SAVE_VERSION, SavedClipEnvelopes, SavedState};
use acid_core::delay::{Division, position_of};
use acid_core::pitch::Pitch;

/// Bookem: a full-rack, 160-bar original interpretation in the spirit of LTJ Bukem's lush, rolling atmospheric drum and
/// bass — a 174 BPM E-minor journey built on a chopped break, deep sub bass, an ambient pad, Rhodes chords and a lead.
///
/// The patterns below are written here, not transcribed from any record: sixteen CHOPPER slice bars, sixteen sub-bass
/// lines, pad voicings over Em9 | Cmaj7 | Am9 | Bm7, broken Rhodes figures and answering lead phrases. The form runs an
/// intro, two grooves, three builds and drops, two breakdowns, a bridge and an outro that resolves on Em and stops
/// cleanly at bar 160, in about three minutes forty-one seconds.
pub(super) fn song() -> Demo {
    const BPM: f32 = 174.0;

    // CHOPPER — ATMOS BREAKS: the `dnb-174` factory break, sliced by the sixteenth grid and edited by slice note.
    let chopper_patterns = vec![
        // 0 — the whole break in order.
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
        // 1 — rolling re-edit with the second slice answering its own beat.
        slice_bar(&[
            (0, 0),
            (1, 1),
            (2, 2),
            (3, 1),
            (4, 4),
            (5, 5),
            (6, 2),
            (7, 3),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 9),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 2 — a second rolling re-edit: swapped pairs through the bar.
        slice_bar(&[
            (0, 0),
            (1, 2),
            (2, 1),
            (3, 3),
            (4, 4),
            (5, 6),
            (6, 5),
            (7, 7),
            (8, 8),
            (9, 10),
            (10, 9),
            (11, 11),
            (12, 12),
            (13, 14),
            (14, 13),
            (15, 15),
        ]),
        // 3 — half-time: the kick, snare and a closing pickup only.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (12, 12), (14, 15)]),
        // 4 — paired slice-repeat stutter.
        slice_bar(&[
            (0, 0),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 4),
            (5, 4),
            (6, 5),
            (7, 5),
            (8, 8),
            (9, 8),
            (10, 9),
            (11, 9),
            (12, 12),
            (13, 12),
            (14, 14),
            (15, 15),
        ]),
        // 5 — a rolling repeat figure on the offbeat slices.
        slice_bar(&[
            (0, 2),
            (1, 2),
            (2, 6),
            (3, 6),
            (4, 2),
            (5, 2),
            (6, 6),
            (7, 6),
            (8, 10),
            (9, 10),
            (10, 14),
            (11, 14),
            (12, 2),
            (13, 2),
            (14, 6),
            (15, 6),
        ]),
        // 6 — roll build: slices gather from the first half into a full-bar push.
        slice_bar(&[
            (0, 0),
            (2, 2),
            (4, 4),
            (5, 5),
            (8, 8),
            (9, 9),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 7 — a tight fill into the next phrase.
        slice_bar(&[
            (0, 0),
            (4, 4),
            (8, 8),
            (10, 10),
            (12, 12),
            (13, 13),
            (14, 14),
            (15, 15),
        ]),
        // 8 — sparse breakdown: four slices over the bar.
        slice_bar(&[(0, 0), (8, 8), (10, 10), (14, 14)]),
        // 9 — sparse filtered second breakdown with a late pickup.
        slice_bar(&[(0, 0), (4, 2), (8, 8), (12, 10)]),
        // 10 — rolling junglist re-edit with syncopated doubles.
        slice_bar(&[
            (0, 0),
            (2, 1),
            (4, 4),
            (6, 5),
            (8, 8),
            (10, 9),
            (12, 12),
            (14, 13),
            (15, 15),
        ]),
        // 11 — half-time variation with the kick echoed late.
        slice_bar(&[(0, 0), (6, 4), (8, 8), (14, 12)]),
        // 12 — a longer roll build, every slice from 8 onward.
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
        // 13 — sparse intro: a handful of slices letting the room breathe.
        slice_bar(&[(0, 0), (4, 4), (6, 6), (8, 8), (12, 12), (14, 14)]),
        // 14 — a second fill with the roll climbing into the bar line.
        slice_bar(&[(0, 0), (4, 4), (8, 8), (9, 9), (12, 12), (14, 14), (15, 15)]),
        // 15 — the ending: four sparse hits and a last slice.
        slice_bar(&[(0, 0), (6, 6), (12, 12), (15, 15)]),
    ];

    // TEXZY — DEEP BASS: sub-bass lines in E minor over Em | C | Am | Bm. Slots 0-3 hold long roots, 4-7 groove, 8-11
    // push syncopated answers, 12-15 are sparse breakdown and ending readings.
    let bass_patterns = vec![
        note_bar(&[
            (0, Pitch::E, 2, 8, 112, true),
            (8, Pitch::E, 1, 4, 104, false),
            (12, Pitch::B, 1, 2, 96, false),
            (14, Pitch::D, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 8, 110, true),
            (8, Pitch::C, 2, 4, 102, false),
            (12, Pitch::G, 2, 2, 96, false),
            (14, Pitch::E, 2, 2, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 8, 108, true),
            (8, Pitch::A, 2, 4, 102, false),
            (12, Pitch::E, 2, 2, 96, false),
            (14, Pitch::G, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 1, 8, 108, true),
            (8, Pitch::B, 2, 4, 102, false),
            (12, Pitch::FSharp, 2, 2, 96, false),
            (14, Pitch::D, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 4, 112, true),
            (4, Pitch::E, 2, 2, 100, false),
            (6, Pitch::G, 2, 2, 98, false),
            (8, Pitch::B, 2, 4, 104, false),
            (12, Pitch::E, 2, 2, 100, false),
            (14, Pitch::D, 2, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 4, 110, true),
            (3, Pitch::C, 2, 3, 100, false),
            (6, Pitch::E, 2, 2, 96, false),
            (8, Pitch::G, 2, 4, 104, false),
            (12, Pitch::C, 2, 2, 98, false),
            (14, Pitch::B, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 1, 4, 108, true),
            (4, Pitch::A, 1, 2, 100, false),
            (6, Pitch::C, 2, 2, 98, false),
            (8, Pitch::E, 2, 4, 104, false),
            (12, Pitch::A, 1, 2, 98, false),
            (14, Pitch::G, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 1, 4, 108, true),
            (4, Pitch::B, 1, 2, 100, false),
            (6, Pitch::D, 2, 2, 98, false),
            (8, Pitch::FSharp, 2, 4, 104, false),
            (12, Pitch::B, 1, 2, 98, false),
            (14, Pitch::A, 1, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 2, 3, 112, true),
            (3, Pitch::E, 2, 2, 100, false),
            (5, Pitch::G, 2, 1, 94, false),
            (6, Pitch::B, 2, 3, 102, false),
            (10, Pitch::E, 2, 2, 98, false),
            (12, Pitch::D, 2, 2, 96, false),
            (14, Pitch::E, 2, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::C, 2, 3, 110, true),
            (3, Pitch::C, 2, 2, 100, false),
            (5, Pitch::E, 2, 1, 94, false),
            (6, Pitch::G, 2, 3, 102, false),
            (10, Pitch::C, 2, 2, 98, false),
            (12, Pitch::B, 1, 2, 96, false),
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
        note_bar(&[
            (0, Pitch::B, 1, 3, 108, true),
            (3, Pitch::B, 1, 2, 100, false),
            (5, Pitch::D, 2, 1, 94, false),
            (6, Pitch::FSharp, 2, 3, 102, false),
            (10, Pitch::B, 1, 2, 98, false),
            (12, Pitch::A, 1, 2, 96, false),
            (14, Pitch::B, 1, 2, 98, false),
        ]),
        // 12 — held E for the breakdowns and the final resolve.
        note_bar(&[(0, Pitch::E, 2, 16, 106, true)]),
        note_bar(&[(0, Pitch::C, 2, 16, 104, true)]),
        note_bar(&[(0, Pitch::A, 1, 16, 102, true)]),
        note_bar(&[
            (0, Pitch::B, 1, 8, 102, true),
            (8, Pitch::FSharp, 2, 2, 94, false),
            (10, Pitch::B, 1, 4, 98, false),
            (14, Pitch::D, 2, 2, 94, false),
        ]),
    ];

    // Shared chord voicings over Em9 | Cmaj7 | Am9 | Bm7, so the pad and Rhodes layers read one harmonic map.
    let em9 = [
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
    ];
    let cmaj7 = [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let am9 = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::C, 4),
    ];
    let bm7 = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::D, 4),
    ];

    // JUNIOR — ATMOS PAD: lush held voicings, open swells, high shimmering drops and sparse breakdown voicings.
    let em9_open = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::G, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
    ];
    let cmaj7_open = [(Pitch::C, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::E, 4)];
    let am9_open = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::B, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let bm7_open = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let em9_hi = [
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
        (Pitch::D, 5),
        (Pitch::FSharp, 5),
    ];
    let cmaj7_hi = [(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)];
    let am9_hi = [
        (Pitch::A, 3),
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
        (Pitch::C, 5),
    ];
    let bm7_hi = [
        (Pitch::B, 3),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
        (Pitch::D, 5),
    ];
    let em9_sparse = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::D, 4),
    ];
    let cmaj7_sparse = [(Pitch::C, 3), (Pitch::G, 3), (Pitch::E, 4)];
    let am9_sparse = [(Pitch::A, 2), (Pitch::E, 3), (Pitch::G, 3), (Pitch::C, 4)];
    let bm7_sparse = [(Pitch::B, 2), (Pitch::FSharp, 3), (Pitch::D, 4)];
    let pad_patterns = vec![
        held_chord(&em9, 94),
        held_chord(&cmaj7, 94),
        held_chord(&am9, 94),
        held_chord(&bm7, 94),
        held_chord(&em9_open, 98),
        held_chord(&cmaj7_open, 98),
        held_chord(&am9_open, 98),
        held_chord(&bm7_open, 98),
        held_chord(&em9_hi, 102),
        held_chord(&cmaj7_hi, 102),
        held_chord(&am9_hi, 102),
        held_chord(&bm7_hi, 102),
        held_chord(&em9_sparse, 92),
        held_chord(&cmaj7_sparse, 92),
        held_chord(&am9_sparse, 92),
        held_chord(&bm7_sparse, 92),
    ];

    // CORGY — RHODES: held electric-piano chords, eighth-note broken figures, offbeat chord stabs and a high final
    // voicing over the same four-chord progression.
    let ripples = [0usize, 2, 4, 6, 8, 10, 12, 14];
    let chords = [&em9[..], &cmaj7[..], &am9[..], &bm7[..]];
    let mut rhodes_patterns = Vec::with_capacity(16);
    for chord in chords {
        rhodes_patterns.push(held_chord(chord, 96));
    }
    for chord in chords {
        rhodes_patterns.push(broken_chord(chord, &ripples, 2, 98));
    }
    for chord in chords {
        rhodes_patterns.push(stab_chords(chord, &[0, 6, 12], 2, 100));
    }
    for chord in chords {
        rhodes_patterns.push(held_chord(chord, 104).transposed(12));
    }

    // CEAZY — LEAD: answering calls (0-3), full phrases (4-7), sustained breakdown readings (8-11) and busy peak
    // motifs (12-15), all in E minor; slot 8 is a held E for the final resolve.
    let lead_patterns = vec![
        note_bar(&[
            (0, Pitch::B, 4, 2, 98, true),
            (4, Pitch::D, 5, 2, 92, false),
            (8, Pitch::E, 5, 4, 98, false),
            (12, Pitch::D, 5, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 4, 2, 96, true),
            (2, Pitch::E, 5, 2, 92, false),
            (6, Pitch::D, 5, 2, 92, false),
            (8, Pitch::C, 5, 4, 96, false),
            (12, Pitch::G, 4, 2, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 96, true),
            (4, Pitch::C, 5, 2, 92, false),
            (8, Pitch::B, 4, 4, 96, false),
            (12, Pitch::A, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 98, true),
            (2, Pitch::FSharp, 5, 2, 92, false),
            (6, Pitch::D, 5, 2, 90, false),
            (8, Pitch::B, 4, 4, 96, false),
            (12, Pitch::A, 4, 2, 92, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 102, true),
            (2, Pitch::D, 5, 1, 94, false),
            (3, Pitch::B, 4, 1, 94, false),
            (4, Pitch::G, 4, 2, 96, false),
            (8, Pitch::B, 4, 2, 98, false),
            (10, Pitch::D, 5, 2, 96, false),
            (12, Pitch::E, 5, 4, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 102, true),
            (2, Pitch::G, 5, 2, 94, false),
            (4, Pitch::E, 5, 2, 96, false),
            (6, Pitch::D, 5, 2, 94, false),
            (8, Pitch::C, 5, 2, 98, false),
            (10, Pitch::B, 4, 2, 94, false),
            (12, Pitch::G, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 100, true),
            (2, Pitch::C, 5, 2, 94, false),
            (4, Pitch::E, 5, 2, 98, false),
            (6, Pitch::D, 5, 2, 94, false),
            (8, Pitch::C, 5, 2, 96, false),
            (10, Pitch::B, 4, 2, 94, false),
            (12, Pitch::A, 4, 4, 98, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 2, 100, true),
            (2, Pitch::D, 5, 2, 94, false),
            (4, Pitch::FSharp, 5, 2, 98, false),
            (6, Pitch::E, 5, 2, 94, false),
            (8, Pitch::D, 5, 2, 96, false),
            (10, Pitch::A, 4, 2, 94, false),
            (12, Pitch::B, 4, 4, 98, false),
        ]),
        // 8 — held E for the final resolve and the quietest breakdown calls.
        note_bar(&[(0, Pitch::E, 4, 16, 94, true)]),
        note_bar(&[
            (0, Pitch::E, 4, 8, 94, true),
            (8, Pitch::G, 4, 8, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 12, 92, true),
            (12, Pitch::A, 4, 4, 88, false),
        ]),
        note_bar(&[
            (0, Pitch::FSharp, 4, 12, 92, true),
            (12, Pitch::B, 4, 4, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 5, 2, 104, true),
            (2, Pitch::B, 4, 1, 94, false),
            (3, Pitch::D, 5, 1, 94, false),
            (4, Pitch::E, 5, 2, 98, false),
            (6, Pitch::G, 5, 2, 94, false),
            (8, Pitch::FSharp, 5, 2, 98, false),
            (10, Pitch::E, 5, 2, 96, false),
            (12, Pitch::D, 5, 2, 94, false),
            (14, Pitch::B, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::G, 5, 2, 102, true),
            (2, Pitch::E, 5, 1, 94, false),
            (3, Pitch::D, 5, 1, 94, false),
            (4, Pitch::C, 5, 2, 98, false),
            (6, Pitch::E, 5, 2, 94, false),
            (8, Pitch::G, 5, 2, 98, false),
            (10, Pitch::E, 5, 2, 94, false),
            (12, Pitch::D, 5, 2, 92, false),
            (14, Pitch::C, 5, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 2, 102, true),
            (2, Pitch::C, 5, 1, 94, false),
            (3, Pitch::E, 5, 1, 94, false),
            (4, Pitch::A, 5, 2, 98, false),
            (6, Pitch::G, 5, 2, 94, false),
            (8, Pitch::E, 5, 2, 98, false),
            (10, Pitch::C, 5, 2, 94, false),
            (12, Pitch::B, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 2, 102, true),
            (2, Pitch::D, 5, 1, 94, false),
            (3, Pitch::FSharp, 5, 1, 94, false),
            (4, Pitch::B, 5, 2, 98, false),
            (6, Pitch::A, 5, 2, 94, false),
            (8, Pitch::FSharp, 5, 2, 98, false),
            (10, Pitch::D, 5, 2, 94, false),
            (12, Pitch::B, 4, 2, 92, false),
            (14, Pitch::A, 4, 2, 96, false),
        ]),
    ];

    // The 160-bar form, section by section: Intro 0-7, Groove 1 8-23, Build 1 24-31, Chorus/Drop 1 32-47,
    // Breakdown 1 48-55, Build 2 56-63, Chorus/Drop 2 64-79, Groove 2 80-95, Breakdown 2 96-103, Build 3 104-119,
    // Chorus/Drop 3 120-135, Bridge/outro groove 136-143, Outro/Ending 144-159. The pad is continuous through every
    // section; the builds open into the drops and the lead enters with Build 1. Every bar carries a linked bank clip.
    let build_form = |segments: &[(Option<usize>, usize)]| {
        let built = form(segments);
        assert_eq!(built.len(), 160, "Bookem's form is 160 bars");
        built
    };

    let mut chopper_segments: Vec<(Option<usize>, usize)> = Vec::new();
    chopper_segments.extend([(Some(13), 4), (Some(0), 4)]); // Intro
    chopper_segments.extend(cycle(&[0, 1, 10, 2], 4)); // Groove 1
    chopper_segments.extend([(Some(6), 2), (Some(4), 2), (Some(12), 2), (Some(7), 2)]); // Build 1
    chopper_segments.extend(cycle(&[0, 2, 4, 10], 3)); // Chorus/Drop 1
    chopper_segments.extend([(Some(0), 1), (Some(2), 1), (Some(12), 1), (Some(7), 1)]); // drop-end roll build + tight fill
    chopper_segments.extend([(Some(3), 4), (Some(8), 4)]); // Breakdown 1
    chopper_segments.extend([(Some(6), 2), (Some(5), 2), (Some(12), 2), (Some(14), 2)]); // Build 2
    chopper_segments.extend(cycle(&[1, 4, 10, 2], 3)); // Chorus/Drop 2
    chopper_segments.extend([(Some(1), 1), (Some(4), 1), (Some(14), 1), (Some(7), 1)]); // drop-end fill + tight fill
    chopper_segments.extend(cycle(&[0, 1, 11, 10], 4)); // Groove 2
    chopper_segments.extend([(Some(9), 4), (Some(8), 4)]); // Breakdown 2
    chopper_segments.extend([
        (Some(6), 2),
        (Some(5), 2),
        (Some(4), 2),
        (Some(12), 2),
        (Some(14), 2),
        (Some(7), 2),
        (Some(12), 2),
        (Some(7), 2),
    ]); // Build 3
    chopper_segments.extend(cycle(&[10, 2, 1, 4], 3)); // Chorus/Drop 3
    chopper_segments.extend([(Some(10), 1), (Some(2), 1), (Some(12), 1), (Some(7), 1)]); // drop-end roll build + tight fill
    chopper_segments.extend([(Some(11), 4), (Some(5), 2), (Some(14), 2)]); // Bridge/outro groove
    chopper_segments.extend([
        (Some(13), 4),
        (Some(3), 4),
        (Some(8), 2),
        (Some(14), 2),
        (Some(15), 4),
    ]); // Outro/Ending
    let chopper_form = build_form(&chopper_segments);

    let mut bass_segments: Vec<(Option<usize>, usize)> = Vec::new();
    bass_segments.extend([
        (None, 4),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro: bass enters under the second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 1 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 1
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 2
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Groove 2 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 2 second half
    bass_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 first half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 3 first half
    bass_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 3 second half
    bass_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    bass_segments.extend([
        (Some(12), 4),
        (Some(13), 2),
        (Some(14), 2),
        (Some(15), 2),
        (Some(0), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let bass_form = build_form(&bass_segments);

    let mut pad_segments: Vec<(Option<usize>, usize)> = Vec::new();
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Intro: open swells
    pad_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 1
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 1
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Breakdown 1
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 2
    pad_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Groove 2
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Breakdown 2
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 first half
    pad_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 second half
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus/Drop 3
    pad_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    pad_segments.extend([
        (Some(0), 4),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let pad_form = build_form(&pad_segments);

    let mut rhodes_segments: Vec<(Option<usize>, usize)> = Vec::new();
    rhodes_segments.extend([
        (None, 4),
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
    ]); // Intro: sparse stabs from bar 4
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 1 first half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 1 second half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 1 first half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Chorus/Drop 1 second half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown 1
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    rhodes_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 2 first half
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Chorus/Drop 2 second half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Groove 2 first half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 2 second half
    rhodes_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown 2
    rhodes_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 3 first half
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    rhodes_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Chorus/Drop 3
    rhodes_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge/outro groove
    rhodes_segments.extend([
        (Some(0), 4),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(12), 4),
    ]); // Outro/Ending
    let rhodes_form = build_form(&rhodes_segments);

    let mut lead_segments: Vec<(Option<usize>, usize)> = Vec::new();
    lead_segments.extend([(None, 8)]); // Intro
    lead_segments.extend([(None, 16)]); // Groove 1: the lead waits for Build 1
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 1
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 1 first half
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 1 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 1
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 2
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 2 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 2 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Groove 2 first half
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Groove 2 second half
    lead_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Breakdown 2
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 3 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 3 second half
    lead_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus/Drop 3 first half
    lead_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus/Drop 3 second half
    lead_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Bridge/outro groove
    lead_segments.extend([
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 2),
        (Some(8), 2),
        (Some(8), 4),
    ]); // Outro/Ending
    let lead_form = build_form(&lead_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &chopper_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &pad_form);
    place_form(&mut arrangement, 4, &rhodes_form);
    place_form(&mut arrangement, 5, &lead_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in timeline lane order. The break gets a compressor insert and a light room; the bass is dry in the
    // centre with a subtle shaper and compressor; the pad has a chorus insert and a large reverb send; the Rhodes has
    // a chorus insert with both rack sends; the lead has its own delay and both rack sends.
    let mut chopper_device = saved_device(
        1,
        DeviceKind::Chopper,
        "ATMOS BREAKS",
        bank_of(&chopper_patterns),
        0.62,
    );
    let (break_meta, _) = crate::break_banks::find_factory_break("dnb-174")
        .expect("dnb-174 is a shipped Jungle/DnB factory break");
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
        [0.18, 0.0],
    );
    chopper_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.34), (32, 0.52), (64, 0.38), (95, 0.58)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Texzy,
        "DEEP BASS",
        bank_of(&bass_patterns),
        0.68,
    );
    bass_device.texzy.patch = Some("SUB BASS".to_string());
    // ALGO 8: the selector stores its eight algorithms 0-based, so 7 is painted as `08` and matches SUB BASS's
    // `patch.algorithm == 7`; leaving the saved default 0 would override the preset with ALGO 1.
    bass_device.texzy.algo = 7; // ALGO 8 (painted 08)
    bass_device.knobs.cutoff = 0.62;
    bass_device.knobs.resonance = 0.12;
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.20, 0.74, 0.10],
            [false, false],
        ),
        0.26,
        [0.0, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.56, 0.50, 0.45],
        [true, false],
    );
    bass_device.mix.sends[1] = 0.50;
    bass_device.mix.pan = 0.0;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 2 },
            &[(0, 0.50), (24, 0.55), (64, 0.45), (95, 0.50)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "ATMOS PAD",
        bank_of(&pad_patterns),
        0.48,
    );
    pad_device.junior.patch = Some("ROUND PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.62,
        [0.60, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (32, 0.60), (64, 0.46), (95, 0.70)],
        )],
    }];

    let mut rhodes_device = saved_device(
        4,
        DeviceKind::Corgy,
        "RHODES",
        bank_of(&rhodes_patterns),
        0.50,
    );
    rhodes_device.corgy.patch = Some("RHODES EP".to_string());
    rhodes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.46,
        [0.42, 0.16],
    );
    rhodes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.42), (24, 0.58), (64, 0.48), (95, 0.72)],
        )],
    }];

    let mut lead_device = saved_device(5, DeviceKind::Ceazy, "LEAD", bank_of(&lead_patterns), 0.42);
    lead_device.ceazy.patch = Some("VIBE LEAD".to_string());
    lead_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.40, 0.55],
            [false, false],
        ),
        0.40,
        [0.42, 0.18],
    );
    lead_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (32, 0.56), (64, 0.44), (95, 0.68)],
        )],
    }];

    // Song automation, in absolute ticks: 96 per bar and 160 bars = 15360. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95), the break's filter and compressor carry its motion, the bass filter and
    // drive carry the low end, and the pad, Rhodes and lead breathe through chorus depth, delay feedback, sends and
    // the rack reverb/delay.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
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
                (t(48), 0.88),
                (t(52), 0.82),
                (t(56), 0.84),
                (t(60), 0.88),
                (t(63), 0.92),
                (t(64), 0.95),
                (t(72), 0.95),
                (t(78), 0.94),
                (t(79), 0.95),
                (t(80), 0.90),
                (t(88), 0.90),
                (t(96), 0.80),
                (t(100), 0.80),
                (t(104), 0.84),
                (t(112), 0.88),
                (t(119), 0.92),
                (t(120), 0.95),
                (t(128), 0.95),
                (t(134), 0.94),
                (t(135), 0.95),
                (t(136), 0.88),
                (t(144), 0.86),
                (t(152), 0.84),
                (t(156), 0.82),
                (t(160), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(4), 0.46),
                (t(8), 0.50),
                (t(16), 0.54),
                (t(24), 0.50),
                (t(28), 0.58),
                (t(31), 0.64),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.60),
                (t(52), 0.54),
                (t(56), 0.60),
                (t(60), 0.68),
                (t(63), 0.72),
                (t(64), 0.74),
                (t(72), 0.72),
                (t(78), 0.74),
                (t(79), 0.80),
                (t(80), 0.64),
                (t(88), 0.62),
                (t(96), 0.66),
                (t(100), 0.60),
                (t(104), 0.64),
                (t(112), 0.70),
                (t(119), 0.76),
                (t(120), 0.72),
                (t(128), 0.70),
                (t(134), 0.72),
                (t(135), 0.79),
                (t(136), 0.64),
                (t(144), 0.60),
                (t(152), 0.56),
                (t(156), 0.50),
                (t(160), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.50),
                (t(24), 0.48),
                (t(32), 0.44),
                (t(46), 0.36),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(56), 0.46),
                (t(64), 0.42),
                (t(78), 0.34),
                (t(79), 0.26),
                (t(80), 0.42),
                (t(96), 0.38),
                (t(104), 0.44),
                (t(112), 0.40),
                (t(118), 0.34),
                (t(119), 0.26),
                (t(120), 0.40),
                (t(128), 0.44),
                (t(136), 0.46),
                (t(152), 0.50),
                (t(160), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.32),
                (t(8), 0.36),
                (t(16), 0.38),
                (t(24), 0.34),
                (t(28), 0.46),
                (t(31), 0.54),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.50),
                (t(63), 0.58),
                (t(64), 0.60),
                (t(72), 0.58),
                (t(78), 0.54),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(104), 0.42),
                (t(112), 0.56),
                (t(119), 0.64),
                (t(120), 0.60),
                (t(128), 0.56),
                (t(134), 0.52),
                (t(135), 0.66),
                (t(136), 0.46),
                (t(144), 0.42),
                (t(152), 0.38),
                (t(156), 0.34),
                (t(160), 0.30),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.50),
                (t(32), 0.56),
                (t(47), 0.64),
                (t(48), 0.48),
                (t(64), 0.58),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(104), 0.50),
                (t(119), 0.66),
                (t(120), 0.58),
                (t(136), 0.50),
                (t(160), 0.44),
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
                (t(0), 0.38),
                (t(4), 0.56),
                (t(8), 0.66),
                (t(16), 0.74),
                (t(24), 0.48),
                (t(28), 0.68),
                (t(31), 0.82),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(46), 0.88),
                (t(47), 0.92),
                (t(48), 0.62),
                (t(52), 0.48),
                (t(56), 0.54),
                (t(60), 0.74),
                (t(63), 0.86),
                (t(64), 0.88),
                (t(72), 0.92),
                (t(78), 0.90),
                (t(79), 0.94),
                (t(80), 0.78),
                (t(88), 0.82),
                (t(96), 0.60),
                (t(100), 0.46),
                (t(104), 0.50),
                (t(112), 0.72),
                (t(119), 0.90),
                (t(120), 0.92),
                (t(128), 0.94),
                (t(134), 0.92),
                (t(135), 0.94),
                (t(136), 0.82),
                (t(144), 0.72),
                (t(152), 0.56),
                (t(156), 0.44),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(16), 0.16),
                (t(24), 0.10),
                (t(28), 0.18),
                (t(31), 0.28),
                (t(32), 0.30),
                (t(40), 0.32),
                (t(47), 0.36),
                (t(48), 0.18),
                (t(52), 0.12),
                (t(56), 0.14),
                (t(60), 0.22),
                (t(63), 0.30),
                (t(64), 0.32),
                (t(72), 0.34),
                (t(79), 0.38),
                (t(80), 0.22),
                (t(96), 0.14),
                (t(104), 0.16),
                (t(112), 0.24),
                (t(119), 0.34),
                (t(120), 0.36),
                (t(128), 0.38),
                (t(135), 0.40),
                (t(136), 0.24),
                (t(144), 0.18),
                (t(152), 0.12),
                (t(160), 0.08),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.22),
                (t(28), 0.36),
                (t(31), 0.48),
                (t(32), 0.52),
                (t(40), 0.54),
                (t(47), 0.58),
                (t(48), 0.30),
                (t(52), 0.22),
                (t(56), 0.26),
                (t(60), 0.40),
                (t(63), 0.50),
                (t(64), 0.54),
                (t(72), 0.56),
                (t(79), 0.60),
                (t(80), 0.36),
                (t(96), 0.26),
                (t(104), 0.28),
                (t(112), 0.44),
                (t(119), 0.54),
                (t(120), 0.58),
                (t(128), 0.56),
                (t(135), 0.60),
                (t(136), 0.40),
                (t(144), 0.32),
                (t(152), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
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
                (t(46), 0.58),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.68),
                (t(72), 0.64),
                (t(78), 0.58),
                (t(79), 0.68),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.48),
                (t(112), 0.58),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(128), 0.64),
                (t(134), 0.58),
                (t(135), 0.68),
                (t(136), 0.52),
                (t(144), 0.48),
                (t(152), 0.44),
                (t(160), 0.40),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.14),
                (t(4), 0.18),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.34),
                (t(31), 0.42),
                (t(32), 0.46),
                (t(40), 0.42),
                (t(46), 0.52),
                (t(47), 0.66),
                (t(48), 0.58),
                (t(52), 0.64),
                (t(55), 0.60),
                (t(56), 0.44),
                (t(60), 0.52),
                (t(63), 0.62),
                (t(64), 0.56),
                (t(72), 0.50),
                (t(78), 0.54),
                (t(79), 0.70),
                (t(80), 0.44),
                (t(88), 0.40),
                (t(96), 0.58),
                (t(100), 0.66),
                (t(104), 0.50),
                (t(112), 0.48),
                (t(119), 0.62),
                (t(120), 0.54),
                (t(128), 0.48),
                (t(134), 0.54),
                (t(135), 0.72),
                (t(136), 0.46),
                (t(144), 0.50),
                (t(152), 0.58),
                (t(156), 0.62),
                (t(160), 0.50),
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
                (t(0), 0.30),
                (t(4), 0.46),
                (t(8), 0.58),
                (t(16), 0.64),
                (t(24), 0.52),
                (t(28), 0.68),
                (t(31), 0.78),
                (t(32), 0.80),
                (t(40), 0.82),
                (t(47), 0.86),
                (t(48), 0.54),
                (t(52), 0.44),
                (t(56), 0.50),
                (t(60), 0.66),
                (t(63), 0.78),
                (t(64), 0.82),
                (t(72), 0.84),
                (t(79), 0.88),
                (t(80), 0.70),
                (t(88), 0.72),
                (t(96), 0.48),
                (t(100), 0.42),
                (t(104), 0.46),
                (t(112), 0.64),
                (t(119), 0.82),
                (t(120), 0.84),
                (t(128), 0.86),
                (t(135), 0.88),
                (t(136), 0.70),
                (t(144), 0.60),
                (t(152), 0.46),
                (t(156), 0.38),
                (t(160), 0.28),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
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
                (t(47), 0.40),
                (t(48), 0.18),
                (t(56), 0.14),
                (t(60), 0.24),
                (t(63), 0.32),
                (t(64), 0.36),
                (t(72), 0.38),
                (t(79), 0.42),
                (t(80), 0.24),
                (t(96), 0.14),
                (t(104), 0.16),
                (t(112), 0.26),
                (t(119), 0.36),
                (t(120), 0.38),
                (t(128), 0.40),
                (t(135), 0.42),
                (t(136), 0.24),
                (t(144), 0.18),
                (t(152), 0.14),
                (t(160), 0.10),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.24),
                (t(16), 0.28),
                (t(24), 0.24),
                (t(28), 0.36),
                (t(31), 0.46),
                (t(32), 0.50),
                (t(40), 0.52),
                (t(47), 0.56),
                (t(48), 0.30),
                (t(56), 0.28),
                (t(60), 0.40),
                (t(63), 0.48),
                (t(64), 0.52),
                (t(72), 0.54),
                (t(79), 0.58),
                (t(80), 0.36),
                (t(96), 0.26),
                (t(104), 0.28),
                (t(112), 0.42),
                (t(119), 0.52),
                (t(120), 0.54),
                (t(128), 0.56),
                (t(135), 0.58),
                (t(136), 0.38),
                (t(144), 0.32),
                (t(152), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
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
                (t(47), 0.66),
                (t(48), 0.48),
                (t(56), 0.46),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(79), 0.68),
                (t(80), 0.50),
                (t(96), 0.44),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(135), 0.68),
                (t(136), 0.50),
                (t(144), 0.46),
                (t(152), 0.42),
                (t(160), 0.40),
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
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.40),
                (t(28), 0.52),
                (t(31), 0.60),
                (t(32), 0.64),
                (t(40), 0.66),
                (t(47), 0.70),
                (t(48), 0.52),
                (t(56), 0.46),
                (t(60), 0.58),
                (t(63), 0.66),
                (t(64), 0.68),
                (t(72), 0.70),
                (t(79), 0.74),
                (t(80), 0.54),
                (t(96), 0.48),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(119), 0.68),
                (t(120), 0.70),
                (t(128), 0.72),
                (t(135), 0.76),
                (t(136), 0.56),
                (t(144), 0.50),
                (t(152), 0.42),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.26),
                (t(8), 0.44),
                (t(16), 0.50),
                (t(24), 0.44),
                (t(28), 0.56),
                (t(31), 0.66),
                (t(32), 0.70),
                (t(40), 0.70),
                (t(46), 0.72),
                (t(47), 0.78),
                (t(48), 0.62),
                (t(52), 0.68),
                (t(56), 0.56),
                (t(60), 0.64),
                (t(63), 0.72),
                (t(64), 0.74),
                (t(72), 0.74),
                (t(78), 0.72),
                (t(79), 0.80),
                (t(80), 0.62),
                (t(88), 0.60),
                (t(96), 0.64),
                (t(100), 0.70),
                (t(104), 0.58),
                (t(112), 0.66),
                (t(119), 0.74),
                (t(120), 0.74),
                (t(128), 0.76),
                (t(134), 0.72),
                (t(135), 0.80),
                (t(136), 0.62),
                (t(144), 0.56),
                (t(152), 0.48),
                (t(156), 0.42),
                (t(160), 0.28),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.40),
                (t(16), 0.44),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(31), 0.58),
                (t(32), 0.62),
                (t(40), 0.64),
                (t(47), 0.68),
                (t(48), 0.50),
                (t(56), 0.44),
                (t(60), 0.56),
                (t(63), 0.64),
                (t(64), 0.66),
                (t(72), 0.68),
                (t(79), 0.72),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.44),
                (t(112), 0.56),
                (t(119), 0.66),
                (t(120), 0.68),
                (t(128), 0.70),
                (t(135), 0.74),
                (t(136), 0.54),
                (t(144), 0.48),
                (t(152), 0.40),
                (t(160), 0.32),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.36),
                (t(16), 0.42),
                (t(24), 0.38),
                (t(28), 0.50),
                (t(31), 0.58),
                (t(32), 0.62),
                (t(40), 0.62),
                (t(47), 0.70),
                (t(48), 0.54),
                (t(56), 0.48),
                (t(60), 0.58),
                (t(63), 0.66),
                (t(64), 0.68),
                (t(79), 0.74),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.44),
                (t(112), 0.58),
                (t(119), 0.68),
                (t(120), 0.68),
                (t(128), 0.70),
                (t(135), 0.76),
                (t(136), 0.54),
                (t(144), 0.48),
                (t(152), 0.40),
                (t(160), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.16),
                (t(16), 0.20),
                (t(24), 0.16),
                (t(28), 0.26),
                (t(31), 0.34),
                (t(32), 0.38),
                (t(40), 0.40),
                (t(47), 0.46),
                (t(48), 0.28),
                (t(56), 0.24),
                (t(60), 0.34),
                (t(63), 0.42),
                (t(64), 0.44),
                (t(79), 0.50),
                (t(80), 0.30),
                (t(96), 0.22),
                (t(104), 0.22),
                (t(112), 0.34),
                (t(119), 0.44),
                (t(120), 0.44),
                (t(128), 0.46),
                (t(135), 0.52),
                (t(136), 0.32),
                (t(144), 0.26),
                (t(152), 0.20),
                (t(160), 0.10),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.28),
                (t(24), 0.34),
                (t(28), 0.44),
                (t(31), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(47), 0.64),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.48),
                (t(63), 0.56),
                (t(64), 0.58),
                (t(72), 0.60),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.38),
                (t(104), 0.40),
                (t(112), 0.52),
                (t(119), 0.62),
                (t(120), 0.62),
                (t(128), 0.64),
                (t(135), 0.70),
                (t(136), 0.48),
                (t(144), 0.42),
                (t(152), 0.36),
                (t(160), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.10),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(31), 0.46),
                (t(32), 0.50),
                (t(40), 0.50),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.38),
                (t(60), 0.48),
                (t(63), 0.56),
                (t(64), 0.58),
                (t(79), 0.66),
                (t(80), 0.46),
                (t(96), 0.36),
                (t(104), 0.34),
                (t(112), 0.48),
                (t(119), 0.58),
                (t(120), 0.60),
                (t(128), 0.62),
                (t(135), 0.68),
                (t(136), 0.48),
                (t(144), 0.40),
                (t(152), 0.32),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.06),
                (t(24), 0.18),
                (t(28), 0.28),
                (t(31), 0.36),
                (t(32), 0.40),
                (t(40), 0.42),
                (t(47), 0.48),
                (t(48), 0.32),
                (t(56), 0.28),
                (t(60), 0.38),
                (t(63), 0.46),
                (t(64), 0.48),
                (t(79), 0.54),
                (t(80), 0.34),
                (t(96), 0.26),
                (t(104), 0.24),
                (t(112), 0.36),
                (t(119), 0.46),
                (t(120), 0.48),
                (t(128), 0.50),
                (t(135), 0.56),
                (t(136), 0.36),
                (t(144), 0.28),
                (t(152), 0.22),
                (t(160), 0.10),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.82,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.70, 0.45, 0.15],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.35, 0.55],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.53,
        eq_mid: 0.5,
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            chopper_device,
            bass_device,
            pad_device,
            rhodes_device,
            lead_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Bookem",
        state,
    }
}

#[cfg(test)]
mod tests {
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::demo::songs;
    use crate::demo::test_support::*;
    use crate::device::{DeviceKind, Rack};
    use crate::effects::{EffectKind, Routing};
    use crate::knobs::Knob;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::Pitch;

    #[test]
    fn bookem_is_a_five_machine_atmospheric_dnb_song_at_174_bpm() {
        let demo = &songs()[9];
        assert_eq!(demo.name, "Bookem");
        assert_eq!(demo.state.bpm, 174.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 220.7).abs() < 0.5,
            "160 bars at 174 BPM is about 3:41, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Chopper, "ATMOS BREAKS", None),
            (DeviceKind::Texzy, "DEEP BASS", Some("SUB BASS")),
            (DeviceKind::Junior, "ATMOS PAD", Some("ROUND PAD")),
            (DeviceKind::Corgy, "RHODES", Some("RHODES EP")),
            (DeviceKind::Ceazy, "LEAD", Some("VIBE LEAD")),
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
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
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
        let lanes: Vec<usize> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .map(|track| track.device)
            .collect();
        assert_eq!(lanes, vec![1, 2, 3, 4, 5]);

        let chopper = &demo.state.devices[0].chopper;
        assert_eq!(chopper.break_name.as_deref(), Some("dnb-174"));
        assert_eq!(chopper.speed, 1, "CHOPPER speeds at NORM");
        assert!(!chopper.repeat_random);
        assert!(!chopper.stretch);
        let (meta, _) = crate::break_banks::find_factory_break("dnb-174")
            .expect("dnb-174 is a shipped Jungle/DnB factory break");
        assert_eq!(chopper.bar_start, meta.bar_start);
        assert_eq!(chopper.bar_end, meta.bar_end);
        assert!((chopper.bar_end - 2.617).abs() < 1e-3);
        assert_eq!(crate::break_banks::bank_of("dnb-174"), Some("Jungle/DnB"));
    }

    #[test]
    fn bookem_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[9];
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
                if matches!(kind, DeviceKind::Chopper) {
                    let notes: Vec<&Note> = pattern.notes().collect();
                    assert!(
                        !notes.is_empty(),
                        "{} slot {} has no slice",
                        device.name,
                        slot
                    );
                    for note in notes {
                        let midi = acid_core::pitch::step_midi(note.pitch, note.octave_offset);
                        assert!(
                            (36..=51).contains(&midi),
                            "{} slot {} triggers MIDI {midi}, outside the 16 break slices",
                            device.name,
                            slot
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
    fn bookem_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[9];
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let mut covered = [0u32; 160];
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
                assert!(placement.end_bar() <= 160);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Bookem uses linked bank placements");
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
            "every bar of Bookem's 160-bar form must have a placement sounding"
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

        // Intro: the filtered break and pad carry the opening, with sparse Rhodes from bar 4 and no lead yet.
        for bar in 0..8 {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of intro bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(3, bar).is_some(),
                "pad drops out of intro bar {bar}"
            );
        }
        for bar in 0..24 {
            assert!(
                demo.state.arrangement.placement_at(5, bar).is_none(),
                "lead enters before Build 1 at bar {bar}"
            );
            assert!(
                demo.state.arrangement.placement_at(4, bar).is_some() || bar < 4,
                "Rhodes enters after the first four intro bars at bar {bar}"
            );
        }

        // Breakdowns thin the break to sparse slice patterns while the other voices carry.
        for bar in (48..56).chain(96..104) {
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_some(),
                "break drops out of breakdown bar {bar}"
            );
            let break_pattern = pattern_at(1, bar);
            assert!(
                break_pattern.note_count() <= 8,
                "breakdown bar {bar} has {} slice hits, not a thin break",
                break_pattern.note_count()
            );
        }

        // Choruses and drops are full: all five lanes placed.
        for bar in [32..48, 64..80, 120..136].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
        }

        // Builds rise: master and the break's cutoff both open from the first bar of each build to its last.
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
                .expect("the build lane");
            let mut value = lane.points[0].value;
            for point in &lane.points {
                if point.tick <= tick {
                    value = point.value;
                }
            }
            value
        };
        for (build_start, build_len) in [(24u32, 8u32), (56, 8), (104, 16)] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + build_len - 1) * TICKS_PER_BAR;
            for target in [
                AutomationTarget::Master,
                AutomationTarget::Knob {
                    device: 1,
                    knob: Knob::Cutoff,
                },
            ] {
                assert!(
                    value_at(target, end) > value_at(target, start),
                    "build at bar {build_start} does not raise {target:?}"
                );
            }
        }

        // Final bar: all five lanes sound and resolve on Em.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 159).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let em_pitches = [Pitch::E, Pitch::G, Pitch::B, Pitch::D, Pitch::FSharp];
        for device in [3, 4] {
            let chord = pattern_at(device, 159);
            let notes: Vec<&Note> = chord.notes().collect();
            assert!(!notes.is_empty(), "lane {device}'s final chord is empty");
            assert!(
                notes
                    .iter()
                    .all(|note| note.start == 0 && note.length == 16),
                "lane {device}'s final chord is not held across the bar"
            );
            assert!(
                notes.iter().all(|note| em_pitches.contains(&note.pitch)),
                "lane {device}'s final chord is outside E minor"
            );
            assert!(
                notes.iter().any(|note| note.pitch == Pitch::E),
                "lane {device}'s final chord has no E"
            );
        }
        let bass = pattern_at(2, 159);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E resolve"
        );
        let lead = pattern_at(5, 159);
        assert!(
            lead.notes().all(|note| note.pitch == Pitch::E),
            "the final lead phrase does not resolve on E"
        );
        assert!(
            pattern_at(1, 159).notes().next().is_some(),
            "the final break bar is empty"
        );
    }

    #[test]
    fn bookem_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[9];
        let end_tick = 160 * TICKS_PER_BAR;
        assert_eq!(end_tick, 15360);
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
            if track.device >= 3 {
                assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared tone",
                    track.device
                );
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
            "Bookem's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                "Bookem is missing rack lane {target:?}"
            );
        }
        let targets: Vec<AutomationTarget> = demo
            .state
            .arrangement
            .tracks
            .iter()
            .flat_map(|track| track.automation.iter().map(|lane| lane.target))
            .collect();
        for target in [
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(
                targets.contains(&target),
                "Bookem is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 1 }),
            "the break track carries no Volume lane"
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
        assert!(envelope_count >= 5, "Bookem has clip envelopes");
    }

    #[test]
    fn bookem_effects_are_on_and_fed() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let chopper = &devices[0].mix;
        assert_eq!(chopper.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(
            Routing::from_index(chopper.slots[0].routing),
            Routing::Insert
        );
        assert!(chopper.slots[0].on && chopper.sends[0] > 0.0);
        assert!(
            chopper.global_sends[0] > 0.0,
            "the break has a light room send"
        );
        let bass = &devices[1].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0);
        assert!(pad.global_sends[0] >= 0.5, "the pad sends a large reverb");
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0);
        assert!(rhodes.global_sends[0] > 0.0 && rhodes.global_sends[1] > 0.0);
        let lead = &devices[4].mix;
        assert_eq!(lead.slots[0].effect(), EffectKind::Delay);
        assert!(lead.slots[0].on && lead.sends[0] > 0.0);
        assert!(lead.global_sends[0] > 0.0);

        let global = &demo.state.global;
        assert_eq!(global.slots[0].effect(), EffectKind::Reverb);
        assert_eq!(Routing::from_index(global.slots[0].routing), Routing::Send);
        assert!(global.slots[0].on);
        assert_eq!(global.slots[1].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(global.slots[1].routing), Routing::Send);
        assert!(global.slots[1].on);
        assert!(global.eq_on);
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
    fn bookem_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[9];
        let devices = &demo.state.devices;
        let bass = devices[1].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(bass, "SUB BASS");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[1].texzy.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(rhodes, "RHODES EP");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let lead = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(lead, "VIBE LEAD");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: lead.to_string(),
            },
            &[],
        ));
        assert!(crate::break_banks::is_factory_break_name("dnb-174"));
        assert!(crate::break_banks::find_factory_break("dnb-174").is_some());
        assert_eq!(devices[0].chopper.break_name.as_deref(), Some("dnb-174"));
    }

    #[test]
    fn bookem_deep_bass_keeps_sub_bass_algo_eight_after_load() {
        let demo = &songs()[9];
        assert_eq!(
            demo.state.devices[1].texzy.patch.as_deref(),
            Some("SUB BASS")
        );
        assert_eq!(
            demo.state.devices[1].texzy.algo, 7,
            "SUB BASS is ALGO 8, stored 0-based as 7"
        );
        let mut rack = Rack::from_saved(&crate::persist::SavedState::default());
        demo.load_into(&mut rack);
        let state = &rack.devices()[1].state;
        assert!(crate::texzy_banks::fill_if_silent_with(state, &[]));
        assert_eq!(
            state.texzy_algo(),
            7,
            "the saved ALGO 8 selector (index 7, painted 08) overrides the SUB BASS patch"
        );
        assert_eq!(
            crate::ui::stepper::number_text(usize::from(state.texzy_algo())),
            "08",
            "Bookem's bass paints ALGO 08"
        );
        assert_eq!(state.texzy_patch().expect("SUB BASS resolves").algorithm, 7);
    }
}
