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
use acid_core::pattern::{Grid, Pattern};
use acid_core::pitch::Pitch;

/// The original Funk acid line and fill: a saw ghost line that plays around the beat as much as on it.
pub(super) fn funk_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 1, ""),
            (6, Pitch::G, 1, "g"),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, "g"),
            (10, Pitch::E, 1, ""),
            (12, Pitch::B, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::E, 2, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 1, "s"),
            (6, Pitch::E, 1, "g"),
            (8, Pitch::E, 2, "a"),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, ""),
            (12, Pitch::G, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 1, ""),
            (15, Pitch::B, 1, "s"),
        ],
    );
    (main, fill)
}

/// The original Funk drum groove and turnaround: a syncopated kick, offbeat hats, a clave and a closing open hat,
/// with a lighter conga turnaround.
pub(super) fn funk_drums() -> (Pattern, Pattern) {
    // The syncopation is the point: the kick around the beat rather than on it, sixteenth hats with the accents on the
    // offbeats, a clave on the last sixteenth of two, and an open hat to close the bar.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Clave, &[7], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6], &[0]),
            (Drum::Snare, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 10]),
            (Drum::LowConga, &[11], &[]),
            (Drum::HighConga, &[13], &[]),
        ],
    );
    (groove, turnaround)
}

/// Funk's per-bar chord progression, as chord indices: 0 Em9, 1 A13, 2 Dmaj9, 3 B7#9. The E Dorian/bluesy four-bar
/// cycle repeats through the 112-bar form, with the final bar resolving to Em9.
pub(super) fn funk_progression() -> Vec<usize> {
    (0..112usize)
        .map(|bar| if bar == 111 { 0 } else { bar % 4 })
        .collect()
}

/// Funk: a six-machine, 112-bar band at 104 BPM with swing on every device. An intro groove, verse, hook, percussion
/// breakdown, clav/synth solo, second verse, second hook, bridge/turnaround and final hook over the
/// Em9 | A13 | Dmaj9 | B7#9 cycle, with the clav, Rhodes and horns changing chords together every bar.
pub(super) fn song() -> Demo {
    const BPM: f32 = 104.0;

    // ACID — FUNK ACID: the original saw ghost line and fill stay in A1-A8; B1-B8 are a second authored synth-funk
    // lead/answer figure and its fill, transposed and pared back by `variations`.
    let (main, fill) = funk_line();
    let alt_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::G, 2, ""),
            (4, Pitch::E, 2, "g"),
            (6, Pitch::B, 2, ""),
            (8, Pitch::E, 2, "s"),
            (10, Pitch::E, 2, "a"),
            (12, Pitch::G, 2, ""),
            (14, Pitch::E, 1, "g"),
        ],
    );
    let alt_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (3, Pitch::G, 2, ""),
            (5, Pitch::E, 2, "s"),
            (8, Pitch::B, 2, ""),
            (10, Pitch::E, 2, "g"),
            (12, Pitch::G, 2, ""),
            (14, Pitch::E, 2, "a"),
            (15, Pitch::B, 2, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(alt_main, alt_fill));

    // CORGY — FUNK BASS: four slap/ghost/octave lines and their octave, sub and fifth transpositions.
    let bass_bases = [
        note_bar(&[
            (0, Pitch::E, 1, 1, 112, true),
            (1, Pitch::E, 1, 1, 60, false),
            (2, Pitch::E, 1, 1, 96, false),
            (3, Pitch::G, 1, 1, 78, false),
            (4, Pitch::E, 1, 1, 108, true),
            (6, Pitch::B, 1, 2, 92, false),
            (8, Pitch::E, 1, 1, 110, true),
            (9, Pitch::E, 1, 1, 60, false),
            (10, Pitch::E, 1, 1, 96, false),
            (12, Pitch::G, 1, 1, 96, false),
            (14, Pitch::E, 1, 2, 100, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 1, 1, 112, true),
            (2, Pitch::E, 2, 1, 96, false),
            (3, Pitch::E, 1, 1, 60, false),
            (4, Pitch::G, 1, 1, 100, true),
            (6, Pitch::E, 2, 1, 90, false),
            (7, Pitch::E, 1, 1, 60, false),
            (8, Pitch::B, 1, 2, 104, true),
            (10, Pitch::E, 1, 1, 60, false),
            (11, Pitch::E, 2, 1, 92, false),
            (12, Pitch::E, 1, 1, 100, false),
            (14, Pitch::G, 1, 1, 60, false),
            (15, Pitch::E, 1, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 1, 2, 110, true),
            (2, Pitch::G, 1, 1, 84, false),
            (3, Pitch::A, 1, 1, 88, false),
            (4, Pitch::B, 1, 2, 104, true),
            (6, Pitch::A, 1, 1, 84, false),
            (7, Pitch::G, 1, 1, 86, false),
            (8, Pitch::E, 1, 1, 108, true),
            (9, Pitch::E, 1, 1, 60, false),
            (10, Pitch::D, 1, 1, 86, false),
            (12, Pitch::B, 1, 2, 98, false),
            (14, Pitch::E, 1, 1, 90, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 1, 1, 112, true),
            (1, Pitch::E, 1, 1, 58, false),
            (2, Pitch::B, 1, 1, 96, false),
            (4, Pitch::G, 1, 1, 100, true),
            (5, Pitch::E, 1, 1, 58, false),
            (6, Pitch::E, 2, 1, 94, false),
            (8, Pitch::E, 1, 1, 108, true),
            (10, Pitch::D, 1, 1, 88, false),
            (11, Pitch::G, 1, 1, 84, false),
            (12, Pitch::A, 1, 1, 94, false),
            (14, Pitch::B, 1, 1, 90, false),
            (15, Pitch::E, 1, 1, 58, false),
        ]),
    ];
    let mut bass_patterns = Vec::with_capacity(16);
    for base in bass_bases {
        for semitones in [0i8, 12, -12, 7] {
            bass_patterns.push(base.transposed(semitones));
        }
    }

    // DRUMS — FUNK DRUMS: the original syncopated grooves stay in A1-A8; B1-B8 are a ghost snare groove, open hats,
    // congas, a percussion break, a tom fill, a snare/ghost fill, a conga fill and an ending crash.
    let (groove, turnaround) = funk_drums();
    let original_drums = drum_variations(groove, turnaround);
    let ghost_snare_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 3, 6, 10], &[0]),
            (Drum::Snare, &[4, 7, 12], &[4, 12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::OpenHat, &[15], &[15]),
            (Drum::Clave, &[7], &[]),
        ],
    );
    let open_hats = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::OpenHat, &[1, 5, 9, 13], &[1, 5, 9, 13]),
        ],
    );
    let congas = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 8]),
            (Drum::HighConga, &[1, 5, 9, 13], &[1, 9]),
            (Drum::LowConga, &[3, 7, 11, 15], &[3, 11]),
        ],
    );
    let percussion_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Clave, &[0, 3, 6, 10], &[0, 6]),
            (Drum::LowConga, &[2, 6, 10, 14], &[2, 10]),
            (Drum::HighConga, &[1, 5, 9, 13], &[1, 9]),
            (
                Drum::Shaker,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[0, 4, 8, 12],
            ),
            (Drum::Cowbell, &[4, 12], &[4, 12]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4], &[4]),
            (Drum::ClosedHat, &[0, 2, 4, 6], &[0, 4]),
            (Drum::HighTom, &[9, 10], &[9]),
            (Drum::MidTom, &[11, 12, 13], &[11]),
            (Drum::LowTom, &[14, 15], &[14]),
        ],
    );
    let snare_ghost_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 6, 10], &[0]),
            (Drum::Snare, &[4, 7, 8, 12, 14, 15], &[4, 12, 14, 15]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[2, 6, 10, 14],
            ),
        ],
    );
    let conga_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[4, 12]),
            (Drum::ClosedHat, &[0, 2, 4, 6], &[0, 4]),
            (Drum::LowConga, &[9, 11, 13, 15], &[9, 13]),
            (Drum::HighConga, &[8, 10, 12, 14], &[8, 12]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0, 8], &[0, 8]),
            (Drum::ClosedHat, &[0, 2, 4, 6], &[0, 4]),
            (Drum::HighTom, &[14], &[14]),
            (Drum::LowTom, &[15], &[15]),
        ],
    );
    let mut drum_patterns = original_drums.to_vec();
    drum_patterns.extend([
        ghost_snare_groove,
        open_hats,
        congas,
        percussion_break,
        tom_fill,
        snare_ghost_fill,
        conga_fill,
        ending_crash,
    ]);
    // Voicings for the four chords, each carrying exactly the chord's pitch classes. Clav sits bright and percussive,
    // Rhodes warm and low, horns mid and brassy.
    let clav_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        &[
            (Pitch::A, 2),
            (Pitch::CSharp, 3),
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::FSharp, 4),
        ],
        &[
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::E, 4),
        ],
        &[
            (Pitch::B, 2),
            (Pitch::DSharp, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
        ],
    ];
    let rhodes_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 2),
            (Pitch::G, 2),
            (Pitch::B, 2),
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
        ],
        &[
            (Pitch::A, 2),
            (Pitch::CSharp, 3),
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::FSharp, 4),
        ],
        &[
            (Pitch::D, 2),
            (Pitch::FSharp, 2),
            (Pitch::A, 2),
            (Pitch::CSharp, 3),
            (Pitch::E, 3),
        ],
        &[
            (Pitch::B, 2),
            (Pitch::DSharp, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::D, 4),
        ],
    ];
    let horns_voicings: [&[(Pitch, i8)]; 4] = [
        &[
            (Pitch::E, 3),
            (Pitch::G, 3),
            (Pitch::B, 3),
            (Pitch::D, 4),
            (Pitch::FSharp, 4),
        ],
        &[
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::E, 4),
            (Pitch::G, 4),
            (Pitch::B, 4),
            (Pitch::FSharp, 5),
        ],
        &[
            (Pitch::D, 3),
            (Pitch::FSharp, 3),
            (Pitch::A, 3),
            (Pitch::CSharp, 4),
            (Pitch::E, 4),
        ],
        &[
            (Pitch::B, 3),
            (Pitch::DSharp, 4),
            (Pitch::FSharp, 4),
            (Pitch::A, 4),
            (Pitch::D, 5),
        ],
    ];

    const ARP_FIVE: [usize; 16] = [0, 1, 2, 3, 4, 2, 1, 0, 1, 2, 3, 4, 3, 2, 1, 0];
    const ARP_SIX: [usize; 16] = [0, 1, 2, 3, 4, 5, 3, 2, 1, 0, 1, 2, 3, 4, 5, 3];
    let arp_order = |len: usize| if len == 6 { &ARP_SIX } else { &ARP_FIVE };
    let broken_starts = &[0, 2, 4, 6, 8, 10, 12, 14][..];

    // CEAZY — CLAVINET: A1-A8 percussive compings and stabs; B1-B8 solo stabs and arpeggio answers. Each chord gets
    // two comping slots (2c, 2c+1) and two solo slots (8+2c, 8+2c+1).
    let mut clav_patterns = vec![Pattern::empty(); 16];
    for (chord, &voicing) in clav_voicings.iter().enumerate() {
        let comp = chord * 2;
        let solo = 8 + chord * 2;
        clav_patterns[comp] = stab_chords(voicing, &[0, 3, 6, 10, 12], 1, 108);
        clav_patterns[comp + 1] = broken_chord(voicing, broken_starts, 2, 98);
        clav_patterns[solo] = stab_chords(voicing, &[0, 2, 5, 8, 11, 14], 1, 104);
        clav_patterns[solo + 1] = arp_bar_in_order(voicing, 100, arp_order(voicing.len()));
    }

    // CORGY — RHODES: A1-A8 warm held chords and broken chord rhythms; B1-B8 broader stabs and arpeggio readings.
    let mut rhodes_patterns = vec![Pattern::empty(); 16];
    for (chord, &voicing) in rhodes_voicings.iter().enumerate() {
        let comp = chord * 2;
        let solo = 8 + chord * 2;
        rhodes_patterns[comp] = held_chord(voicing, 90);
        rhodes_patterns[comp + 1] = broken_chord(voicing, &[0, 3, 6, 8, 10, 12, 14], 2, 92);
        rhodes_patterns[solo] = stab_chords(voicing, &[0, 4, 8, 12], 2, 96);
        rhodes_patterns[solo + 1] = arp_bar_in_order(voicing, 94, arp_order(voicing.len()));
    }

    // CORGY — HORNS: A1-A8 brassy chord stabs and syncopated answers; B1-B8 broken-chord swells and rising stabs.
    let mut horns_patterns = vec![Pattern::empty(); 16];
    for (chord, &voicing) in horns_voicings.iter().enumerate() {
        let comp = chord * 2;
        let solo = 8 + chord * 2;
        horns_patterns[comp] = stab_chords(voicing, &[0, 4, 8, 12], 2, 104);
        horns_patterns[comp + 1] = stab_chords(voicing, &[0, 2, 6, 10, 14], 1, 100);
        horns_patterns[solo] = broken_chord(voicing, broken_starts, 2, 102);
        horns_patterns[solo + 1] = stab_chords(voicing, &[0, 1, 3, 6, 8, 10, 13, 14], 1, 102);
    }

    // Harmonic lanes share one per-bar slot map: slots 0-1 / 8-9 Em9, 2-3 / 10-11 A13, 4-5 / 12-13 Dmaj9,
    // 6-7 / 14-15 B7#9. Comping slots carry the band; the solo slots open through the breakdown, solo, bridge and
    // final hook.
    let progression = funk_progression();
    let chord_slots: [[usize; 4]; 4] =
        [[0, 1, 8, 9], [2, 3, 10, 11], [4, 5, 12, 13], [6, 7, 14, 15]];
    let mut harmonic_form = Vec::with_capacity(112);
    let mut counts = [[0usize; 4]; 2];
    for (bar, &chord) in progression.iter().enumerate() {
        let solo = matches!(bar, 48..=55 | 88..=111);
        let layer = usize::from(solo);
        let seen = counts[layer][chord];
        counts[layer][chord] += 1;
        let base = if solo { 2 } else { 0 };
        harmonic_form.push(Some(chord_slots[chord][base + (seen % 2)]));
    }
    let clav_form = harmonic_form.clone();
    let rhodes_form = harmonic_form.clone();
    let horns_form = harmonic_form;

    // ACID form: intro, verse, hook, breakdown, solo, second verse, second hook, bridge and final hook.
    let mut acid_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 1, 2, 1, 0, 1, 3, 4][..],
        &[0, 2, 4, 4, 0, 1, 2, 3, 8, 9, 10, 10, 8, 9, 11, 5][..],
        &[8, 9, 12, 13, 8, 10, 14, 15, 8, 9, 12, 13, 10, 11, 14, 7][..],
        &[3, 6, 3, 7, 3, 6, 4, 5][..],
        &[8, 12, 9, 13, 10, 14, 11, 15][..],
        &[0, 2, 4, 6, 0, 1, 2, 3, 8, 9, 10, 6, 8, 9, 11, 5][..],
        &[8, 9, 12, 13, 8, 10, 14, 15, 8, 9, 12, 13, 10, 11, 14, 7][..],
        &[4, 5, 6, 7, 4, 5, 6, 7][..],
        &[8, 9, 12, 13, 8, 10, 14, 15, 8, 9, 12, 13, 10, 11, 14, 7][..],
    ] {
        acid_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    // BASS form.
    let mut bass_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 1, 2, 1, 0, 1, 2, 3][..],
        &[0, 2, 4, 4, 0, 1, 2, 3, 8, 9, 10, 10, 8, 9, 11, 5][..],
        &[4, 5, 6, 7, 4, 5, 6, 7, 12, 13, 14, 15, 12, 13, 14, 15][..],
        &[8, 9, 8, 9, 10, 11, 10, 11][..],
        &[4, 5, 6, 7, 12, 13, 14, 15][..],
        &[0, 2, 4, 6, 0, 1, 2, 3, 8, 9, 10, 6, 8, 9, 11, 5][..],
        &[4, 5, 6, 7, 4, 5, 6, 7, 12, 13, 14, 15, 12, 13, 14, 15][..],
        &[8, 9, 10, 11, 8, 9, 10, 11][..],
        &[4, 5, 6, 7, 12, 13, 14, 15, 4, 5, 6, 7, 13, 13, 14, 15][..],
    ] {
        bass_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    // DRUMS form: the percussion breakdown 40-47 uses the congas and percussion break, and each section ends on a fill.
    let mut drum_form: Vec<Option<usize>> = Vec::new();
    for section in [
        &[0, 0, 2, 0, 1, 3, 5, 12][..],
        &[8, 8, 0, 4, 8, 0, 2, 9, 8, 8, 0, 4, 8, 0, 9, 13][..],
        &[1, 7, 8, 4, 0, 2, 0, 8, 8, 7, 9, 4, 0, 2, 10, 12][..],
        &[11, 10, 11, 10, 11, 10, 11, 14][..],
        &[0, 8, 2, 4, 0, 8, 2, 12][..],
        &[8, 8, 0, 5, 8, 0, 2, 9, 8, 8, 0, 4, 8, 0, 9, 13][..],
        &[1, 7, 8, 4, 0, 2, 0, 8, 8, 7, 9, 4, 0, 2, 10, 14][..],
        &[5, 5, 6, 5, 5, 5, 6, 13][..],
        &[1, 7, 8, 4, 0, 2, 0, 8, 8, 7, 9, 4, 0, 2, 10, 15][..],
    ] {
        drum_form.extend(section.iter().map(|&slot| Some(slot)));
    }

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &bass_form);
    place_form(&mut arrangement, 3, &drum_form);
    place_form(&mut arrangement, 4, &clav_form);
    place_form(&mut arrangement, 5, &rhodes_form);
    place_form(&mut arrangement, 6, &horns_form);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in lane order, sharing the song's 0.12 swing.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "FUNK ACID",
        bank_of(&acid_patterns),
        0.44,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.42, 0.58, 0.62, 0.34, 0.56, 0.88]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.62, 0.12],
            [false, false],
        ),
        0.30,
        [0.24, 0.14],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.18), (24, 0.40), (48, 0.26), (72, 0.48)],
        )],
    }];

    let mut bass_device = saved_device(
        2,
        DeviceKind::Corgy,
        "FUNK BASS",
        bank_of(&bass_patterns),
        0.36,
    );
    bass_device.corgy.patch = Some("SLAP BASS".to_string());
    let mut bass_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.58, 0.45],
            [true, false],
        ),
        0.30,
        [0.26, 0.16],
    );
    bass_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.34, 0.60, 0.14],
        [false, false],
    );
    bass_mix.sends[1] = 0.30;
    bass_device.mix = bass_mix;
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 2,
            },
            &[(0, 0.16), (24, 0.40), (48, 0.28), (72, 0.48)],
        )],
    }];

    let mut drum_device = saved_device(
        3,
        DeviceKind::Drums,
        "FUNK DRUMS",
        bank_of(&drum_patterns),
        0.48,
    );
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.56, 0.56, 0.45],
            [true, false],
        ),
        1.0,
        [0.14, 0.06],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.46), (24, 0.53), (48, 0.47), (72, 0.52)],
        )],
    }];

    let mut clav_device = saved_device(
        4,
        DeviceKind::Ceazy,
        "CLAVINET",
        bank_of(&clav_patterns),
        0.30,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    let mut clav_mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.30, 0.50, 0.42],
            [false, false],
        ),
        0.30,
        [0.28, 0.18],
    );
    clav_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.32, 0.60, 0.14],
        [false, false],
    );
    clav_mix.sends[1] = 0.30;
    clav_device.mix = clav_mix;
    clav_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 2,
            },
            &[(0, 0.16), (24, 0.42), (48, 0.28), (72, 0.50)],
        )],
    }];

    let mut rhodes_device = saved_device(
        5,
        DeviceKind::Corgy,
        "RHODES",
        bank_of(&rhodes_patterns),
        0.32,
    );
    rhodes_device.corgy.patch = Some("RHODES EP".to_string());
    rhodes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.42, 0.62],
            [false, false],
        ),
        0.45,
        [0.44, 0.24],
    );
    rhodes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.30), (24, 0.54), (48, 0.42), (72, 0.64)],
        )],
    }];

    let mut horns_device = saved_device(
        6,
        DeviceKind::Corgy,
        "HORNS",
        bank_of(&horns_patterns),
        0.30,
    );
    horns_device.corgy.patch = Some("BRASS STAB".to_string());
    horns_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.44, 0.60],
            [false, false],
        ),
        0.45,
        [0.46, 0.26],
    );
    horns_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.28), (24, 0.52), (48, 0.40), (72, 0.62)],
        )],
    }];

    for device in [
        &mut acid_device,
        &mut bass_device,
        &mut drum_device,
        &mut clav_device,
        &mut rhodes_device,
        &mut horns_device,
    ] {
        device.swing = 0.12;
    }

    // Song automation in absolute ticks: 96 per bar, 112 bars = 10752. The performance moves with the sections —
    // clav phaser and drive, Rhodes chorus, horn sends, bass drive/compressor, acid filter/drive, drum compressor and
    // rack reverb/delay sweeps — while the Master stays a gentle full-length trim.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.80),
                (t(8), 0.805),
                (t(24), 0.81),
                (t(40), 0.80),
                (t(48), 0.81),
                (t(56), 0.80),
                (t(72), 0.81),
                (t(88), 0.80),
                (t(96), 0.81),
                (t(112), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.44),
                (t(24), 0.50),
                (t(40), 0.56),
                (t(48), 0.60),
                (t(56), 0.52),
                (t(72), 0.58),
                (t(88), 0.64),
                (t(96), 0.68),
                (t(112), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.58),
                (t(8), 0.56),
                (t(24), 0.52),
                (t(40), 0.46),
                (t(48), 0.42),
                (t(56), 0.48),
                (t(72), 0.44),
                (t(88), 0.38),
                (t(96), 0.34),
                (t(112), 0.56),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.32),
                (t(40), 0.40),
                (t(48), 0.48),
                (t(56), 0.36),
                (t(72), 0.42),
                (t(88), 0.50),
                (t(96), 0.56),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(8), 0.48),
                (t(24), 0.52),
                (t(40), 0.56),
                (t(48), 0.60),
                (t(56), 0.56),
                (t(72), 0.58),
                (t(88), 0.62),
                (t(96), 0.66),
                (t(112), 0.48),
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
                (t(0), 0.26),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(40), 0.44),
                (t(48), 0.50),
                (t(56), 0.40),
                (t(72), 0.48),
                (t(88), 0.54),
                (t(96), 0.64),
                (t(112), 0.36),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.26),
                (t(8), 0.28),
                (t(24), 0.34),
                (t(40), 0.38),
                (t(48), 0.42),
                (t(56), 0.34),
                (t(72), 0.40),
                (t(88), 0.44),
                (t(96), 0.50),
                (t(112), 0.28),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.26),
                (t(24), 0.32),
                (t(40), 0.36),
                (t(48), 0.40),
                (t(56), 0.34),
                (t(72), 0.38),
                (t(88), 0.44),
                (t(96), 0.52),
                (t(112), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(40), 0.34),
                (t(48), 0.40),
                (t(56), 0.30),
                (t(72), 0.34),
                (t(88), 0.40),
                (t(96), 0.48),
                (t(112), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.44),
                (t(8), 0.46),
                (t(24), 0.50),
                (t(40), 0.54),
                (t(48), 0.58),
                (t(56), 0.50),
                (t(72), 0.54),
                (t(88), 0.58),
                (t(96), 0.64),
                (t(112), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.24),
                (t(40), 0.30),
                (t(48), 0.36),
                (t(56), 0.26),
                (t(72), 0.30),
                (t(88), 0.36),
                (t(96), 0.44),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.10),
                (t(24), 0.16),
                (t(40), 0.20),
                (t(48), 0.26),
                (t(56), 0.16),
                (t(72), 0.20),
                (t(88), 0.26),
                (t(96), 0.32),
                (t(112), 0.12),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.28),
                (t(8), 0.30),
                (t(24), 0.34),
                (t(40), 0.38),
                (t(48), 0.42),
                (t(56), 0.34),
                (t(72), 0.38),
                (t(88), 0.42),
                (t(96), 0.48),
                (t(112), 0.32),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.20),
                (t(24), 0.26),
                (t(40), 0.32),
                (t(48), 0.38),
                (t(56), 0.28),
                (t(72), 0.32),
                (t(88), 0.38),
                (t(96), 0.46),
                (t(112), 0.24),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.14),
                (t(8), 0.16),
                (t(24), 0.22),
                (t(40), 0.28),
                (t(48), 0.34),
                (t(56), 0.24),
                (t(72), 0.28),
                (t(88), 0.34),
                (t(96), 0.42),
                (t(112), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.10),
                (t(24), 0.16),
                (t(40), 0.20),
                (t(48), 0.26),
                (t(56), 0.16),
                (t(72), 0.20),
                (t(88), 0.26),
                (t(96), 0.32),
                (t(112), 0.12),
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
                (t(8), 0.36),
                (t(24), 0.40),
                (t(40), 0.44),
                (t(48), 0.48),
                (t(56), 0.40),
                (t(72), 0.44),
                (t(88), 0.48),
                (t(96), 0.54),
                (t(112), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.30),
                (t(8), 0.32),
                (t(24), 0.36),
                (t(40), 0.40),
                (t(48), 0.44),
                (t(56), 0.36),
                (t(72), 0.40),
                (t(88), 0.44),
                (t(96), 0.50),
                (t(112), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.10),
                (t(8), 0.12),
                (t(24), 0.16),
                (t(40), 0.20),
                (t(48), 0.24),
                (t(56), 0.18),
                (t(72), 0.20),
                (t(88), 0.24),
                (t(96), 0.30),
                (t(112), 0.14),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.05),
                (t(24), 0.07),
                (t(40), 0.09),
                (t(48), 0.12),
                (t(56), 0.08),
                (t(72), 0.09),
                (t(88), 0.12),
                (t(96), 0.16),
                (t(112), 0.06),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(40), 0.36),
                (t(48), 0.42),
                (t(56), 0.32),
                (t(72), 0.36),
                (t(88), 0.42),
                (t(96), 0.50),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.26),
                (t(24), 0.32),
                (t(40), 0.38),
                (t(48), 0.44),
                (t(56), 0.34),
                (t(72), 0.38),
                (t(88), 0.44),
                (t(96), 0.52),
                (t(112), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(40), 0.34),
                (t(48), 0.42),
                (t(56), 0.30),
                (t(72), 0.34),
                (t(88), 0.42),
                (t(96), 0.50),
                (t(112), 0.24),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.20),
                (t(24), 0.26),
                (t(40), 0.32),
                (t(48), 0.38),
                (t(56), 0.28),
                (t(72), 0.32),
                (t(88), 0.38),
                (t(96), 0.46),
                (t(112), 0.24),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.14),
                (t(8), 0.16),
                (t(24), 0.22),
                (t(40), 0.28),
                (t(48), 0.34),
                (t(56), 0.24),
                (t(72), 0.28),
                (t(88), 0.34),
                (t(96), 0.42),
                (t(112), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.10),
                (t(24), 0.16),
                (t(40), 0.20),
                (t(48), 0.26),
                (t(56), 0.16),
                (t(72), 0.20),
                (t(88), 0.26),
                (t(96), 0.32),
                (t(112), 0.12),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(5).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.26),
                (t(24), 0.30),
                (t(40), 0.34),
                (t(48), 0.38),
                (t(56), 0.30),
                (t(72), 0.34),
                (t(88), 0.38),
                (t(96), 0.44),
                (t(112), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(40), 0.36),
                (t(48), 0.42),
                (t(56), 0.32),
                (t(72), 0.36),
                (t(88), 0.42),
                (t(96), 0.50),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.24),
                (t(40), 0.30),
                (t(48), 0.36),
                (t(56), 0.26),
                (t(72), 0.30),
                (t(88), 0.36),
                (t(96), 0.44),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.08),
                (t(8), 0.10),
                (t(24), 0.16),
                (t(40), 0.20),
                (t(48), 0.26),
                (t(56), 0.16),
                (t(72), 0.20),
                (t(88), 0.26),
                (t(96), 0.32),
                (t(112), 0.12),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(6).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.22),
                (t(8), 0.24),
                (t(24), 0.30),
                (t(40), 0.36),
                (t(48), 0.44),
                (t(56), 0.32),
                (t(72), 0.36),
                (t(88), 0.44),
                (t(96), 0.52),
                (t(112), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.18),
                (t(24), 0.24),
                (t(40), 0.30),
                (t(48), 0.38),
                (t(56), 0.26),
                (t(72), 0.30),
                (t(88), 0.38),
                (t(96), 0.48),
                (t(112), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 1 },
            &[
                (t(0), 0.10),
                (t(8), 0.12),
                (t(24), 0.18),
                (t(40), 0.24),
                (t(48), 0.30),
                (t(56), 0.18),
                (t(72), 0.22),
                (t(88), 0.30),
                (t(96), 0.38),
                (t(112), 0.14),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.44, 0.18],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.42, 0.54],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.48,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            bass_device,
            drum_device,
            clav_device,
            rhodes_device,
            horns_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Funk",
        state,
    }
}
