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

/// The original Slow Acid line and fill: a saw, the filter open enough to hear the slides, and a slow line
/// that leans on them.
fn slow_acid_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::A, 1, ""),
            (7, Pitch::C, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::G, 1, ""),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::A, 1, ""),
            (14, Pitch::C, 2, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::C, 2, ""),
            (4, Pitch::A, 1, ""),
            (6, Pitch::E, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (9, Pitch::A, 1, "g"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::A, 1, "s"),
            (12, Pitch::G, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    (main, fill)
}

/// The original Slow Acid drum groove and turnaround: four to the floor, clap on two and four, and a closed
/// hat on the offbeats.
fn slow_acid_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[]),
            (Drum::ClosedHat, &[2, 6, 10], &[]),
            (Drum::LowTom, &[13, 14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    (groove, turnaround)
}

/// Slow Acid: a full-rack, 128-bar acid song at 118 BPM, built around the original demo's saw line and 909
/// groove over an `Am9 | Fmaj7 | Dm9 | Em7` four-bar cycle.
pub(super) fn song() -> Demo {
    const BPM: f32 = 118.0;

    // ACID — SLOW ACID: the original demo's line and fill stay in A1-A8 as the eight variations, while B1-B8
    // add octave, slide, pickup and fill readings of the same A-minor figure.
    let (main, fill) = slow_acid_line();
    let slope_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (2, Pitch::A, 1, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::E, 2, ""),
            (6, Pitch::G, 2, ""),
            (7, Pitch::E, 2, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::B, 1, "g"),
            (11, Pitch::C, 2, "s"),
            (12, Pitch::E, 2, ""),
            (13, Pitch::D, 2, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::E, 2, "s"),
        ],
    );
    let slope_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::A, 1, "g"),
            (2, Pitch::C, 2, "s"),
            (4, Pitch::E, 2, ""),
            (5, Pitch::D, 2, "g"),
            (6, Pitch::C, 2, ""),
            (7, Pitch::B, 1, "s"),
            (8, Pitch::A, 1, "a"),
            (10, Pitch::G, 1, ""),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 1, "g"),
            (13, Pitch::C, 2, ""),
            (14, Pitch::E, 2, "s"),
            (15, Pitch::A, 1, ""),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend(variations(slope_main, slope_fill));

    // ACID — ACID ECHO: a square second 303 high above the first, answering in quirky slides and roll-like
    // pickups; B1-B8 raise the counterline and decline it into short answers.
    let echo_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 2, "a"),
            (1, Pitch::E, 2, ""),
            (2, Pitch::C, 3, "s"),
            (3, Pitch::A, 2, ""),
            (4, Pitch::B, 2, "g"),
            (5, Pitch::D, 3, ""),
            (6, Pitch::E, 3, "s"),
            (7, Pitch::C, 3, ""),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::G, 2, ""),
            (10, Pitch::E, 2, "g"),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 2, "a"),
            (13, Pitch::D, 3, ""),
            (14, Pitch::C, 3, "s"),
            (15, Pitch::A, 2, ""),
        ],
    );
    let echo_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (1, Pitch::C, 3, "g"),
            (2, Pitch::A, 2, "s"),
            (3, Pitch::E, 2, ""),
            (4, Pitch::G, 2, "a"),
            (5, Pitch::B, 2, ""),
            (6, Pitch::D, 3, "s"),
            (7, Pitch::C, 3, ""),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::E, 2, "g"),
            (10, Pitch::C, 3, ""),
            (11, Pitch::A, 2, "s"),
            (12, Pitch::B, 2, ""),
            (13, Pitch::D, 3, "g"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::A, 2, "s"),
        ],
    );
    let echo_pick = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 3, "a"),
            (2, Pitch::E, 3, ""),
            (3, Pitch::A, 2, "s"),
            (4, Pitch::G, 2, "g"),
            (6, Pitch::A, 2, ""),
            (7, Pitch::C, 3, "s"),
            (8, Pitch::B, 2, "a"),
            (10, Pitch::D, 3, ""),
            (11, Pitch::E, 3, "s"),
            (12, Pitch::C, 3, ""),
            (13, Pitch::A, 2, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::A, 2, "s"),
        ],
    );
    let echo_answer = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::A, 1, "a"),
            (1, Pitch::E, 2, ""),
            (2, Pitch::A, 2, "s"),
            (4, Pitch::C, 3, "a"),
            (5, Pitch::B, 2, ""),
            (6, Pitch::A, 2, "s"),
            (8, Pitch::G, 2, "a"),
            (10, Pitch::E, 2, "g"),
            (11, Pitch::D, 2, "s"),
            (12, Pitch::C, 2, ""),
            (13, Pitch::B, 1, "g"),
            (14, Pitch::A, 1, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    let mut echo_patterns = variations(echo_main, echo_fill).to_vec();
    echo_patterns.extend(variations(echo_pick, echo_answer));

    // JUNIOR — AMBIENT PAD: held and open voicings over Am9 | Fmaj7 | Dm9 | Em7. Every voicing carries exactly
    // the chord's pitch classes; the four groups give low held, open held, high held and two-entry swells.
    let am9_low: &[(Pitch, i8)] = &[
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
        (Pitch::G, 4),
        (Pitch::B, 4),
    ];
    let fmaj7_low: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)];
    let dm9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let em7_low: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let am9_open: &[(Pitch, i8)] = &[
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::G, 3),
        (Pitch::B, 3),
        (Pitch::C, 5),
    ];
    let fmaj7_open: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::C, 4), (Pitch::E, 4), (Pitch::A, 4)];
    let dm9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
        (Pitch::F, 4),
    ];
    let em7_open: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::B, 3), (Pitch::D, 4), (Pitch::G, 4)];
    let am9_high: &[(Pitch, i8)] = &[
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
        (Pitch::G, 5),
        (Pitch::B, 5),
    ];
    let fmaj7_high: &[(Pitch, i8)] = &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)];
    let dm9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let em7_high: &[(Pitch, i8)] = &[(Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)];
    let chords = [am9_low, fmaj7_low, dm9_low, em7_low];
    let open_chords = [am9_open, fmaj7_open, dm9_open, em7_open];
    let high_chords = [am9_high, fmaj7_high, dm9_high, em7_high];
    let mut pad_patterns = Vec::new();
    for chord in chords {
        pad_patterns.push(held_chord(chord, 96));
    }
    for chord in open_chords {
        pad_patterns.push(held_chord(chord, 104));
    }
    for chord in high_chords {
        pad_patterns.push(held_chord(chord, 108));
    }
    for chord in chords {
        pad_patterns.push(stab_chords(chord, &[0, 8], 6, 100));
    }

    // CORGY — ELECTRIC KEYS: Rhodes chord stabs, syncopated stabs and two broken-chord figures over the same
    // progression. Every broken figure cycles the whole voicing so Am9 and Dm9 keep their fifth pitch class.
    let all_starts: [usize; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    let even_starts: [usize; 8] = [0, 2, 4, 6, 8, 10, 12, 14];
    let mut keys_patterns = Vec::new();
    for chord in chords {
        keys_patterns.push(stab_chords(chord, &[0, 4, 8, 12], 2, 96));
    }
    for chord in chords {
        keys_patterns.push(stab_chords(chord, &[2, 6, 10, 14], 2, 98));
    }
    for chord in chords {
        keys_patterns.push(broken_chord(chord, &all_starts, 1, 102));
    }
    for chord in chords {
        keys_patterns.push(broken_chord(chord, &even_starts, 2, 100));
    }

    // DRUMS — SLOW DRUMS: the original 909 groove stays in A1-A8; B1-B8 add build lifts and rolls, a kick-only
    // break, a half-time break, tom and snare fills, a sparse break and an ending crash.
    let (groove, turnaround) = slow_acid_drums();
    let build_lift = also(groove, Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], false);
    let build_roll = also(
        also(groove, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Snare,
        &[12, 13, 14, 15],
        false,
    );
    let kick_only = bar(Grid::Sixteenth, &[(Drum::Kick, &[0, 4, 8, 12], &[0])]);
    let half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Clap, &[12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Shaker, &[0, 4, 12], &[]),
        ],
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[8, 9, 10, 11, 12, 13, 14, 15], &[12, 14, 15]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
        ],
    );
    let sparse_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let ending_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let mut drum_patterns = drum_variations(groove, turnaround).to_vec();
    drum_patterns.extend([
        build_lift,
        build_roll,
        kick_only,
        half_time,
        tom_fill,
        snare_roll,
        sparse_break,
        ending_crash,
    ]);
    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. Both 303s get a Drive insert and feed both rack sends; the pad and keys
    // get light chorus inserts, the drums a compressor insert, and all of them feed the reverb wash.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "SLOW ACID",
        bank_of(&acid_patterns),
        0.74,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.28, 0.68, 0.12],
            [false, false],
        ),
        0.32,
        [0.20, 0.18],
    );
    acid_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.20), (24, 0.36), (48, 0.28), (72, 0.46), (92, 0.58)],
        )],
    }];

    let mut echo_device = saved_device(
        2,
        DeviceKind::Acid,
        "ACID ECHO",
        bank_of(&echo_patterns),
        0.56,
    );
    echo_device.knobs = patches::patch([patches::SQUARE, 0.5, 0.64, 0.72, 0.80, 0.34, 0.58, 0.56]);
    echo_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.72, 0.14],
            [false, false],
        ),
        0.30,
        [0.22, 0.26],
    );
    echo_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Accent,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.40), (72, 0.58), (92, 0.66)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "AMBIENT PAD",
        bank_of(&pad_patterns),
        0.32,
    );
    pad_device.junior.patch = Some("ROUND PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.55,
        [0.58, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 4,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (24, 0.60), (48, 0.46), (72, 0.72), (92, 0.78)],
        )],
    }];

    let mut keys_device = saved_device(
        4,
        DeviceKind::Corgy,
        "ELECTRIC KEYS",
        bank_of(&keys_patterns),
        0.32,
    );
    keys_device.corgy.patch = Some("RHODES EP".to_string());
    keys_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.68],
            [false, false],
        ),
        0.48,
        [0.42, 0.34],
    );
    keys_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.56), (48, 0.44), (72, 0.66), (92, 0.74)],
        )],
    }];

    let mut drum_device = saved_device(
        5,
        DeviceKind::Drums,
        "SLOW DRUMS",
        bank_of(&drum_patterns),
        0.52,
    );
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.08, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 5 },
            &[(0, 0.50), (24, 0.55), (48, 0.47), (72, 0.54), (92, 0.50)],
        )],
    }];

    // The 128-bar form: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47, Breakdown 48-55, Build 2 56-63,
    // Drop 2 64-79, Bridge 80-95, Final build 96-103, Final drop 104-119, Outro 120-127. Each lane's slots are
    // indexes into its own sixteen-pattern bank; the harmonic lanes cycle Am9 | Fmaj7 | Dm9 | Em7 bar by bar,
    // with the last two bars resolving to Am9.
    let mut acid_segments: Vec<(Option<usize>, usize)> = Vec::new();
    acid_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
    ]); // Intro
    acid_segments.extend(cycle(&[0, 0, 4, 0, 2, 4, 0, 7], 2)); // Groove 1
    acid_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    acid_segments.extend(cycle(&[8, 4, 10, 12, 2, 14, 6, 15], 2)); // Drop 1
    acid_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Breakdown
    acid_segments.extend(cycle(&[8, 9, 10, 12], 2)); // Build 2
    acid_segments.extend(cycle(&[0, 12, 2, 13, 4, 14, 6, 15], 2)); // Drop 2
    acid_segments.extend(cycle(&[0, 0, 5, 0, 2, 4, 3, 7], 2)); // Bridge
    acid_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final build
    acid_segments.extend(cycle(&[8, 12, 10, 14, 11, 13, 9, 15], 2)); // Final drop
    acid_segments.extend([(Some(0), 2), (Some(1), 2), (Some(4), 2), (Some(3), 2)]); // Outro
    let acid_form = form(&acid_segments);

    let mut echo_segments: Vec<(Option<usize>, usize)> = Vec::new();
    echo_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Intro
    echo_segments.extend(cycle(&[0, 4, 0, 7, 0, 12, 0, 15], 2)); // Groove 1
    echo_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Build 1
    echo_segments.extend(cycle(&[0, 2, 4, 6, 8, 10, 12, 14], 2)); // Drop 1
    echo_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Breakdown
    echo_segments.extend(cycle(&[8, 10, 12, 14], 2)); // Build 2
    echo_segments.extend(cycle(&[0, 12, 2, 14, 5, 8, 13, 10], 2)); // Drop 2
    echo_segments.extend(cycle(&[0, 1, 4, 7, 8, 9, 12, 15], 2)); // Bridge
    echo_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final build
    echo_segments.extend(cycle(&[0, 2, 8, 10, 4, 6, 12, 14], 2)); // Final drop
    echo_segments.extend(cycle(&[0, 3, 7, 15], 2)); // Outro
    let echo_form = form(&echo_segments);

    let mut pad_segments: Vec<(Option<usize>, usize)> = Vec::new();
    pad_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Intro
    pad_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Groove 1
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Build 1
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 1
    pad_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Breakdown
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Build 2
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 2
    pad_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Bridge
    pad_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final build
    pad_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Final drop
    pad_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 2),
    ]); // Outro, resolving to Am9 on bars 126-127
    let pad_form = form(&pad_segments);

    let mut keys_segments: Vec<(Option<usize>, usize)> = Vec::new();
    keys_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Intro
    keys_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Groove 1
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 1
    keys_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Drop 1
    keys_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Breakdown
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Build 2
    keys_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Drop 2
    keys_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Bridge
    keys_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Final build
    keys_segments.extend(cycle(&[12, 13, 14, 15], 4)); // Final drop
    keys_segments.extend([
        (Some(4), 1),
        (Some(5), 1),
        (Some(6), 1),
        (Some(7), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(4), 2),
    ]); // Outro, resolving to Am9 on bars 126-127
    let keys_form = form(&keys_segments);

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(cycle(&[0, 2, 0, 4], 2)); // Intro
    drum_segments.extend(cycle(&[0, 0, 3, 0, 5, 0, 6, 7], 2)); // Groove 1
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(8), 1),
        (Some(9), 1),
    ]); // Build 1
    drum_segments.extend([
        (Some(0), 4),
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(7), 1),
        (Some(9), 1),
        (Some(12), 1),
    ]); // Drop 1, ending on the tom fill at bar 47
    drum_segments.extend(cycle(&[11, 10, 14, 10], 2)); // Breakdown
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(13), 1),
        (Some(12), 1),
    ]); // Build 2
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(0), 2),
        (Some(7), 1),
        (Some(9), 1),
        (Some(0), 2),
        (Some(13), 1),
    ]); // Drop 2, crash at 64 and snare roll at 79
    drum_segments.extend(cycle(&[11, 0, 5, 14, 11, 0, 6, 0], 2)); // Bridge
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 1),
        (Some(9), 1),
        (Some(13), 1),
        (Some(12), 1),
    ]); // Final build
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 4),
        (Some(5), 1),
        (Some(0), 3),
        (Some(6), 1),
        (Some(0), 2),
        (Some(7), 1),
        (Some(9), 1),
        (Some(0), 1),
        (Some(12), 1),
    ]); // Final drop, crash at 104 and tom fill at 119
    drum_segments.extend([
        (Some(0), 2),
        (Some(2), 2),
        (Some(5), 1),
        (Some(0), 1),
        (Some(2), 1),
        (Some(15), 1),
    ]); // Outro, ending on the crash at bar 127
    let drum_form = form(&drum_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &echo_form);
    place_form(&mut arrangement, 3, &pad_form);
    place_form(&mut arrangement, 4, &keys_form);
    place_form(&mut arrangement, 5, &drum_form);

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song.
    // The two 303s open slowly from dark filters through each build, the rack reverb/delay sweep with the
    // sections, and the pad, keys and drums carry their motion in effects and sends rather than gain.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.78),
                (t(8), 0.785),
                (t(24), 0.79),
                (t(32), 0.805),
                (t(47), 0.805),
                (t(48), 0.78),
                (t(56), 0.785),
                (t(64), 0.805),
                (t(80), 0.80),
                (t(96), 0.79),
                (t(104), 0.82),
                (t(119), 0.82),
                (t(120), 0.80),
                (t(127), 0.79),
                (t(128), 0.78),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.38),
                (t(8), 0.46),
                (t(24), 0.52),
                (t(32), 0.68),
                (t(47), 0.74),
                (t(48), 0.56),
                (t(56), 0.62),
                (t(64), 0.72),
                (t(80), 0.64),
                (t(96), 0.58),
                (t(104), 0.76),
                (t(119), 0.80),
                (t(120), 0.62),
                (t(127), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(8), 0.48),
                (t(24), 0.44),
                (t(32), 0.38),
                (t(47), 0.30),
                (t(48), 0.46),
                (t(56), 0.42),
                (t(64), 0.34),
                (t(80), 0.40),
                (t(96), 0.42),
                (t(104), 0.32),
                (t(119), 0.28),
                (t(120), 0.42),
                (t(128), 0.52),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.28),
                (t(24), 0.34),
                (t(32), 0.48),
                (t(47), 0.56),
                (t(48), 0.38),
                (t(56), 0.42),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.40),
                (t(104), 0.58),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(24), 0.52),
                (t(32), 0.60),
                (t(47), 0.66),
                (t(48), 0.50),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.50),
                (t(104), 0.66),
                (t(119), 0.70),
                (t(128), 0.46),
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
                (t(0), 0.18),
                (t(8), 0.26),
                (t(24), 0.34),
                (t(32), 0.62),
                (t(47), 0.72),
                (t(48), 0.36),
                (t(56), 0.48),
                (t(64), 0.68),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(100), 0.58),
                (t(104), 0.82),
                (t(112), 0.95),
                (t(119), 0.95),
                (t(120), 0.56),
                (t(127), 0.40),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.30),
                (t(32), 0.46),
                (t(47), 0.54),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.50),
                (t(80), 0.40),
                (t(96), 0.32),
                (t(104), 0.58),
                (t(112), 0.66),
                (t(119), 0.66),
                (t(120), 0.42),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.34),
                (t(8), 0.40),
                (t(24), 0.48),
                (t(32), 0.64),
                (t(47), 0.70),
                (t(48), 0.46),
                (t(56), 0.56),
                (t(64), 0.66),
                (t(80), 0.52),
                (t(96), 0.44),
                (t(104), 0.74),
                (t(112), 0.80),
                (t(119), 0.80),
                (t(120), 0.56),
                (t(128), 0.36),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.32),
                (t(16), 0.38),
                (t(24), 0.44),
                (t(32), 0.52),
                (t(48), 0.40),
                (t(56), 0.48),
                (t(64), 0.54),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(104), 0.58),
                (t(119), 0.62),
                (t(128), 0.34),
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
                (t(8), 0.24),
                (t(24), 0.30),
                (t(32), 0.40),
                (t(47), 0.46),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.44),
                (t(80), 0.34),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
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
                (t(16), 0.52),
                (t(32), 0.64),
                (t(47), 0.70),
                (t(48), 0.52),
                (t(64), 0.66),
                (t(80), 0.56),
                (t(96), 0.48),
                (t(104), 0.72),
                (t(119), 0.78),
                (t(128), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            &[
                (t(0), 0.18),
                (t(8), 0.26),
                (t(24), 0.36),
                (t(32), 0.48),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.42),
                (t(64), 0.54),
                (t(80), 0.44),
                (t(96), 0.38),
                (t(104), 0.64),
                (t(119), 0.76),
                (t(120), 0.42),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            &[
                (t(0), 0.12),
                (t(16), 0.18),
                (t(32), 0.28),
                (t(47), 0.44),
                (t(48), 0.22),
                (t(64), 0.34),
                (t(80), 0.28),
                (t(96), 0.24),
                (t(104), 0.42),
                (t(119), 0.54),
                (t(120), 0.28),
                (t(128), 0.12),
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
                (t(0), 0.24),
                (t(8), 0.32),
                (t(24), 0.42),
                (t(32), 0.70),
                (t(47), 0.80),
                (t(48), 0.42),
                (t(56), 0.54),
                (t(64), 0.74),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.86),
                (t(119), 0.90),
                (t(120), 0.60),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.24),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(32), 0.56),
                (t(47), 0.64),
                (t(48), 0.34),
                (t(56), 0.44),
                (t(64), 0.58),
                (t(80), 0.46),
                (t(96), 0.40),
                (t(104), 0.66),
                (t(119), 0.74),
                (t(120), 0.46),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.44),
                (t(24), 0.52),
                (t(32), 0.68),
                (t(47), 0.76),
                (t(48), 0.48),
                (t(56), 0.60),
                (t(64), 0.70),
                (t(80), 0.56),
                (t(96), 0.46),
                (t(104), 0.78),
                (t(119), 0.84),
                (t(120), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.34),
                (t(24), 0.40),
                (t(32), 0.50),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.56),
                (t(119), 0.60),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.38),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(64), 0.42),
                (t(80), 0.34),
                (t(96), 0.28),
                (t(104), 0.50),
                (t(119), 0.56),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.54),
                (t(32), 0.66),
                (t(47), 0.72),
                (t(48), 0.54),
                (t(64), 0.68),
                (t(80), 0.58),
                (t(96), 0.50),
                (t(104), 0.74),
                (t(119), 0.80),
                (t(128), 0.48),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.20),
                (t(16), 0.30),
                (t(32), 0.46),
                (t(47), 0.62),
                (t(48), 0.34),
                (t(64), 0.52),
                (t(80), 0.42),
                (t(96), 0.36),
                (t(104), 0.64),
                (t(119), 0.74),
                (t(120), 0.40),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(47), 0.48),
                (t(48), 0.26),
                (t(64), 0.38),
                (t(80), 0.30),
                (t(96), 0.26),
                (t(104), 0.46),
                (t(119), 0.58),
                (t(120), 0.30),
                (t(128), 0.14),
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
                (t(0), 0.26),
                (t(8), 0.34),
                (t(24), 0.42),
                (t(32), 0.58),
                (t(47), 0.62),
                (t(48), 0.40),
                (t(56), 0.48),
                (t(64), 0.62),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.68),
                (t(119), 0.72),
                (t(120), 0.50),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.22),
                (t(80), 0.36),
                (t(96), 0.24),
                (t(104), 0.32),
                (t(128), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.28),
                (t(8), 0.38),
                (t(24), 0.48),
                (t(32), 0.62),
                (t(47), 0.72),
                (t(48), 0.50),
                (t(56), 0.60),
                (t(64), 0.68),
                (t(80), 0.58),
                (t(96), 0.52),
                (t(104), 0.72),
                (t(119), 0.78),
                (t(120), 0.58),
                (t(128), 0.30),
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
                (t(0), 0.24),
                (t(8), 0.30),
                (t(24), 0.38),
                (t(32), 0.52),
                (t(47), 0.56),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.56),
                (t(80), 0.48),
                (t(96), 0.40),
                (t(104), 0.62),
                (t(119), 0.66),
                (t(120), 0.44),
                (t(128), 0.26),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.38),
                (t(32), 0.50),
                (t(47), 0.60),
                (t(48), 0.38),
                (t(56), 0.46),
                (t(64), 0.56),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(104), 0.64),
                (t(119), 0.72),
                (t(120), 0.44),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.38),
                (t(47), 0.50),
                (t(48), 0.28),
                (t(64), 0.42),
                (t(80), 0.34),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.62),
                (t(120), 0.34),
                (t(128), 0.18),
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
                (t(0), 0.38),
                (t(8), 0.42),
                (t(24), 0.46),
                (t(32), 0.52),
                (t(47), 0.58),
                (t(48), 0.42),
                (t(56), 0.46),
                (t(64), 0.54),
                (t(80), 0.48),
                (t(96), 0.44),
                (t(104), 0.58),
                (t(119), 0.64),
                (t(120), 0.48),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.34),
                (t(16), 0.40),
                (t(32), 0.48),
                (t(48), 0.38),
                (t(64), 0.50),
                (t(80), 0.42),
                (t(96), 0.40),
                (t(104), 0.54),
                (t(119), 0.58),
                (t(128), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 3,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.32),
                (t(32), 0.38),
                (t(48), 0.30),
                (t(64), 0.40),
                (t(80), 0.34),
                (t(96), 0.32),
                (t(104), 0.44),
                (t(119), 0.48),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.14),
                (t(32), 0.18),
                (t(47), 0.30),
                (t(48), 0.16),
                (t(56), 0.20),
                (t(64), 0.22),
                (t(80), 0.18),
                (t(96), 0.16),
                (t(104), 0.26),
                (t(119), 0.36),
                (t(120), 0.22),
                (t(128), 0.08),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.82,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.62, 0.45, 0.16],
                [false, false],
            ),
            effect_slot(
                EffectKind::Delay,
                Routing::Send,
                [eighth, 0.38, 0.56],
                [false, false],
            ),
        ],
        eq_on: true,
        eq_low: 0.54,
        eq_mid: 0.50,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            echo_device,
            pad_device,
            keys_device,
            drum_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Slow Acid",
        state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrangement::{ClipRef, TICKS_PER_BAR};
    use crate::automation::{AutomationLane, AutomationPoint, AutomationTarget};
    use crate::demo::songs;
    use crate::demo::test_support::*;
    use crate::device::DeviceKind;
    use crate::effects::{EffectKind, Routing};
    use crate::knobs::Knob;
    use acid_core::bank::{PatternBank, TOTAL_PATTERNS};
    use acid_core::drums::Drum;
    use acid_core::pattern::{Grid, Pattern};
    use acid_core::pitch::Pitch;

    #[test]
    fn slow_acid_is_a_five_machine_acid_song_at_118_bpm() {
        let demo = &songs()[0];
        assert_eq!(demo.name, "Slow Acid");
        assert_eq!(demo.state.bpm, 118.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 260.3).abs() < 0.2,
            "128 bars at 118 BPM is about 4:20, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "SLOW ACID", None, None),
            (DeviceKind::Acid, "ACID ECHO", None, None),
            (DeviceKind::Junior, "AMBIENT PAD", None, Some("ROUND PAD")),
            (DeviceKind::Corgy, "ELECTRIC KEYS", None, Some("RHODES EP")),
            (DeviceKind::Drums, "SLOW DRUMS", Some("909"), None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, voice))) in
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
                device.swing,
                0.0,
                "device {} keeps the song's straight feel",
                index + 1
            );
            match kind {
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Corgy => assert_eq!(device.corgy.patch.as_deref(), voice),
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Slow Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]),
            "device 1 keeps the original Slow Acid patch"
        );
        assert_eq!(
            demo.state.devices[0].knobs.tuning, 0.5,
            "the original tuning is A440"
        );
        assert_eq!(demo.state.devices[1].knobs.waveform, 1);
        assert_eq!(demo.state.devices[1].knobs.tuning, 0.5);
        assert_ne!(
            demo.state.devices[0].knobs, demo.state.devices[1].knobs,
            "the second 303 has its own patch"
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
    fn slow_acid_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[0];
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
                assert_eq!(
                    pattern.grid,
                    Grid::Sixteenth,
                    "{} slot {} is off the song's grid",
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
        let (main, fill) = slow_acid_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Slow Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = slow_acid_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[4];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Slow Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn slow_acid_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[0];
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let mut covered = [0u32; 128];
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
                assert!(placement.end_bar() <= 128);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Slow Acid uses linked bank placements");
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
            "every bar of the 128-bar form must have a placement sounding"
        );

        let slot_at = |device: usize, bar: u32| -> (usize, Pattern) {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(device, bar)
                .unwrap_or_else(|| panic!("lane {device} has no placement at bar {bar}"));
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a live device");
            (slot, *device_data.bank.get(slot))
        };

        // Every bar carries every lane: no arranged bar is empty on any machine.
        for bar in 0..128u32 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} is empty at bar {bar}"
                );
            }
        }

        // Section starts: the drums mark each of the eleven sections.
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 0),
            (48, 11),
            (56, 8),
            (64, 1),
            (80, 11),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(5, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }
        // The breakdown 48-55 stays on the kick/half-time/sparse break textures, and the build 56-63 uses lifts
        // and rolls, so neither run is silent.
        for bar in 48..56u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 10 | 11 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 8 | 9 | 12 | 13),
                "build bar {bar} plays slot {slot}, not a lift or roll"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "build bar {bar} is silent"
            );
        }

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(5, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(5, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn slow_acid_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[0];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let am9 = chord_set(&[Pitch::A, Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let progression = [am9, fmaj7, dm9, em7];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Slow Acid uses linked bank placements");
            };
            let slot = PatternBank::index_of(id);
            let device_data = demo
                .state
                .devices
                .iter()
                .find(|candidate| candidate.number == device)
                .expect("a placement names a live device");
            let pattern = *device_data.bank.get(slot);
            let set = pattern.notes().fold(0u16, |set, note| {
                set | (1u16 << (note.pitch.semitones() % 12))
            });
            assert!(
                set != 0,
                "device {device} bar {bar} plays no harmonic pitch classes"
            );
            Some(set)
        };

        let mut seen = Vec::new();
        for bar in 0..128u32 {
            let expected = if bar >= 126 {
                am9
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(expected),
                    "device {device} bar {bar} does not play the bar's chord"
                );
            }
            if !seen.contains(&expected) {
                seen.push(expected);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![am9, fmaj7, dm9, em7];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Am9, Fmaj7, Dm9 and Em7"
        );
        for bar in 126..128 {
            for device in [3, 4] {
                assert_eq!(
                    placed(device, bar),
                    Some(am9),
                    "device {device} bar {bar} must resolve to Am9"
                );
            }
        }
    }

    #[test]
    fn slow_acid_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[0];
        let end_tick = 128 * TICKS_PER_BAR;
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
            "Slow Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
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
                "Slow Acid is missing rack lane {target:?}"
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
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 1, slot: 0 },
            AutomationTarget::GlobalSend { device: 1, slot: 1 },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Resonance,
            },
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::EnvMod,
            },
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
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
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
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Slow Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 5 }),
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
        assert!(envelope_count >= 5, "Slow Acid has clip envelopes");
    }

    #[test]
    fn slow_acid_effects_are_on_and_fed() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "SLOW ACID"), (1, "ACID ECHO")] {
            let strip = &devices[index].mix;
            assert_eq!(devices[index].name, name);
            assert_eq!(strip.slots[0].effect(), EffectKind::Drive);
            assert_eq!(Routing::from_index(strip.slots[0].routing), Routing::Insert);
            assert!(strip.slots[0].on && strip.sends[0] > 0.0);
            assert!(
                strip.global_sends[0] > 0.0 && strip.global_sends[1] > 0.0,
                "{name} feeds both rack sends"
            );
        }
        let pad = &devices[2].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let keys = &devices[3].mix;
        assert_eq!(keys.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(keys.slots[0].routing), Routing::Insert);
        assert!(keys.slots[0].on && keys.sends[0] > 0.0);
        assert!(keys.global_sends[0] > 0.0 && keys.global_sends[1] > 0.0);
        let drums = &devices[4].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0 && drums.global_sends[0] > 0.0);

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
    fn slow_acid_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[0];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "ROUND PAD");
        assert_eq!(devices[2].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let keys = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert_eq!(keys, "RHODES EP");
        assert_eq!(devices[3].corgy.bank, "corgy");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: keys.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }
}
