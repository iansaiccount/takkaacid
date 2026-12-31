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
