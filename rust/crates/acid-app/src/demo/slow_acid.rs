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
pub(super) fn slow_acid_line() -> (Pattern, Pattern) {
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
pub(super) fn slow_acid_drums() -> (Pattern, Pattern) {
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
