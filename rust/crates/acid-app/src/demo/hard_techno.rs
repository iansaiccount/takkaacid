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

/// The original Hard Techno Acid line and fill: short, bright, and played as a chug with an octave jump
/// every beat.
pub(super) fn hard_techno_line() -> (Pattern, Pattern) {
    let main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 1, ""),
            (3, Pitch::E, 1, "s"),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, ""),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::G, 1, ""),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 2, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 1, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 2, "s"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::E, 1, "g"),
            (6, Pitch::E, 1, "s"),
            (7, Pitch::E, 1, ""),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 1, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    (main, fill)
}

/// The original Hard Techno Acid drum groove and turnaround: sixteenth hats under the kick, the clap on two
/// and four and a rim on the offbeats.
pub(super) fn hard_techno_drums() -> (Pattern, Pattern) {
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (
                Drum::ClosedHat,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[2, 6, 10, 14],
            ),
            (Drum::Rim, &[2, 10], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[14, 15], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10, 12], &[2, 10]),
            (Drum::LowTom, &[11], &[]),
        ],
    );
    (groove, turnaround)
}

/// Hard Techno Acid: a full-rack, 128-bar techno song at 142 BPM, built around the original chug line and
/// 909 groove over an `Em7 | Fmaj7 | Cmaj7 | Dm9` Phrygian techno cycle.
pub(super) fn song() -> Demo {
    const BPM: f32 = 142.0;

    // ACID — HARD ACID: the original chug stays in A1-A8, while B1-B8 add offbeat, rolled and octave
    // readings of the same E figure.
    let (main, fill) = hard_techno_line();
    let off_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 2, "s"),
            (2, Pitch::E, 1, ""),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::G, 1, ""),
            (10, Pitch::E, 2, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::E, 2, ""),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let off_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, "g"),
            (2, Pitch::E, 2, "s"),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::G, 1, ""),
            (6, Pitch::E, 1, ""),
            (7, Pitch::E, 2, "s"),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 2, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 1, ""),
            (14, Pitch::E, 2, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let roll_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 1, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 2, "s"),
            (3, Pitch::E, 1, ""),
            (4, Pitch::E, 2, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 1, "s"),
            (7, Pitch::E, 2, ""),
            (8, Pitch::E, 1, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 2, "s"),
            (11, Pitch::E, 1, ""),
            (12, Pitch::G, 1, "a"),
            (13, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "s"),
            (15, Pitch::E, 1, ""),
        ],
    );
    let roll_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 2, "a"),
            (1, Pitch::E, 1, ""),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::E, 2, "s"),
            (4, Pitch::E, 1, "a"),
            (5, Pitch::E, 1, ""),
            (6, Pitch::E, 2, "g"),
            (7, Pitch::E, 1, "s"),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::E, 1, ""),
            (10, Pitch::E, 1, "g"),
            (11, Pitch::E, 2, "s"),
            (12, Pitch::E, 1, "a"),
            (13, Pitch::E, 2, ""),
            (14, Pitch::E, 1, "g"),
            (15, Pitch::E, 1, "s"),
        ],
    );
    let mut acid_patterns = variations(main, fill).to_vec();
    acid_patterns.extend([
        off_main,
        off_main.transposed(12),
        off_fill,
        off_fill.transposed(-12),
        roll_main,
        roll_main.transposed(-12),
        roll_fill,
        sparser(roll_fill),
    ]);

    // ACID — ACID SCREAM: a high resonant square 303 screaming counterlines above the chug. The first pair
    // carries the main scream and its fill, the second the pickups and answers; sparse readings sit in the
    // grooves while the full lines run in builds and drops.
    let scream_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (1, Pitch::G, 3, ""),
            (2, Pitch::B, 3, "s"),
            (3, Pitch::E, 4, ""),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, ""),
            (6, Pitch::G, 3, "s"),
            (8, Pitch::E, 3, "a"),
            (9, Pitch::G, 3, "g"),
            (10, Pitch::A, 3, ""),
            (11, Pitch::B, 3, "s"),
            (12, Pitch::E, 4, "a"),
            (13, Pitch::D, 4, "g"),
            (14, Pitch::B, 3, ""),
            (15, Pitch::G, 3, "s"),
        ],
    );
    let scream_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::B, 3, "a"),
            (1, Pitch::E, 4, ""),
            (2, Pitch::D, 4, "s"),
            (3, Pitch::B, 3, ""),
            (4, Pitch::G, 3, "a"),
            (5, Pitch::A, 3, ""),
            (6, Pitch::B, 3, "s"),
            (7, Pitch::D, 4, ""),
            (8, Pitch::E, 4, "a"),
            (9, Pitch::D, 4, "g"),
            (10, Pitch::B, 3, ""),
            (11, Pitch::G, 3, "s"),
            (12, Pitch::E, 3, "a"),
            (13, Pitch::G, 3, ""),
            (14, Pitch::B, 3, "g"),
            (15, Pitch::E, 4, "s"),
        ],
    );
    let scream_pick = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::G, 3, "a"),
            (1, Pitch::B, 3, ""),
            (2, Pitch::D, 4, "s"),
            (3, Pitch::E, 4, ""),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, "g"),
            (6, Pitch::A, 3, ""),
            (7, Pitch::G, 3, "s"),
            (8, Pitch::E, 3, "a"),
            (9, Pitch::G, 3, ""),
            (10, Pitch::B, 3, "g"),
            (11, Pitch::D, 4, ""),
            (12, Pitch::E, 4, "a"),
            (13, Pitch::D, 4, "s"),
            (14, Pitch::B, 3, ""),
            (15, Pitch::G, 3, ""),
        ],
    );
    let scream_answer = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::E, 3, "a"),
            (2, Pitch::B, 3, ""),
            (3, Pitch::G, 3, "s"),
            (4, Pitch::D, 4, "a"),
            (5, Pitch::B, 3, "g"),
            (6, Pitch::A, 3, ""),
            (8, Pitch::G, 3, "a"),
            (9, Pitch::E, 3, ""),
            (10, Pitch::B, 3, "s"),
            (12, Pitch::D, 4, "a"),
            (13, Pitch::G, 3, "g"),
            (14, Pitch::E, 3, ""),
            (15, Pitch::B, 2, "s"),
        ],
    );
    let mut scream_patterns = variations(scream_main, scream_fill).to_vec();
    scream_patterns.extend(variations(scream_pick, scream_answer));

    // CEAZY — DARK ORGAN: dark chord stabs and held swells over Em7 | Fmaj7 | Cmaj7 | Dm9. Each chord group
    // owns four slots, so the four-bar cycle stays aligned bar by bar.
    let em7_low: &[(Pitch, i8)] = &[(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let em7_open: &[(Pitch, i8)] = &[(Pitch::E, 2), (Pitch::B, 2), (Pitch::D, 3), (Pitch::G, 3)];
    let em7_high: &[(Pitch, i8)] = &[(Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4), (Pitch::D, 5)];
    let fmaj7_low: &[(Pitch, i8)] = &[(Pitch::F, 3), (Pitch::A, 3), (Pitch::C, 4), (Pitch::E, 4)];
    let fmaj7_open: &[(Pitch, i8)] = &[(Pitch::F, 2), (Pitch::C, 3), (Pitch::E, 3), (Pitch::A, 3)];
    let fmaj7_high: &[(Pitch, i8)] = &[(Pitch::F, 4), (Pitch::A, 4), (Pitch::C, 5), (Pitch::E, 5)];
    let cmaj7_low: &[(Pitch, i8)] = &[(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3)];
    let cmaj7_open: &[(Pitch, i8)] = &[(Pitch::C, 2), (Pitch::G, 2), (Pitch::B, 2), (Pitch::E, 3)];
    let cmaj7_high: &[(Pitch, i8)] = &[(Pitch::C, 4), (Pitch::E, 4), (Pitch::G, 4), (Pitch::B, 4)];
    let dm9_low: &[(Pitch, i8)] = &[
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::A, 3),
        (Pitch::C, 4),
        (Pitch::E, 4),
    ];
    let dm9_open: &[(Pitch, i8)] = &[
        (Pitch::D, 2),
        (Pitch::A, 2),
        (Pitch::C, 3),
        (Pitch::E, 3),
        (Pitch::F, 3),
    ];
    let dm9_high: &[(Pitch, i8)] = &[
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::A, 4),
        (Pitch::C, 5),
        (Pitch::E, 5),
    ];
    let low_chords = [em7_low, fmaj7_low, cmaj7_low, dm9_low];
    let open_chords = [em7_open, fmaj7_open, cmaj7_open, dm9_open];
    let high_chords = [em7_high, fmaj7_high, cmaj7_high, dm9_high];
    let mut organ_patterns = Vec::new();
    for index in 0..4 {
        organ_patterns.push(stab_chords(low_chords[index], &[0, 4, 8, 12], 2, 96));
        organ_patterns.push(stab_chords(open_chords[index], &[2, 6, 10, 14], 2, 98));
        organ_patterns.push(held_chord(high_chords[index], 94));
        organ_patterns.push(stab_chords(low_chords[index], &[0, 6, 8, 14], 2, 100));
    }

    // JUNIOR — DARK PAD: long chord swells and the breakdown bed over the same cycle, four voicings per
    // chord.
    let mut pad_patterns = Vec::new();
    for index in 0..4 {
        pad_patterns.push(held_chord(low_chords[index], 96));
        pad_patterns.push(held_chord(open_chords[index], 104));
        pad_patterns.push(held_chord(high_chords[index], 108));
        pad_patterns.push(stab_chords(low_chords[index], &[0, 8], 6, 100));
    }

    // TEXZY — SUB BASS: low-end roots over E, F, C and D, four readings per root — long note, syncopated,
    // driving eighths and a held breakdown root.
    let sub_bars = |root: Pitch, root_oct: i8, fifth: Pitch, fifth_oct: i8| -> [Pattern; 4] {
        [
            note_bar(&[
                (0, root, root_oct, 8, 112, true),
                (8, root, root_oct, 4, 102, false),
                (12, fifth, fifth_oct, 2, 96, false),
                (14, root, root_oct, 2, 98, false),
            ]),
            note_bar(&[
                (0, root, root_oct, 3, 110, true),
                (3, root, root_oct, 2, 100, false),
                (6, fifth, fifth_oct, 2, 96, false),
                (8, root, root_oct, 4, 104, true),
                (12, root, root_oct, 2, 98, false),
                (14, fifth, fifth_oct, 2, 94, false),
            ]),
            note_bar(&[
                (0, root, root_oct, 2, 112, true),
                (2, root, root_oct, 1, 96, false),
                (4, root, root_oct, 2, 102, false),
                (6, fifth, fifth_oct, 1, 94, false),
                (8, root, root_oct, 2, 112, true),
                (10, root, root_oct, 1, 98, false),
                (12, root, root_oct, 2, 102, false),
                (14, fifth, fifth_oct, 1, 94, false),
            ]),
            note_bar(&[(0, root, root_oct, 16, 108, true)]),
        ]
    };
    let mut sub_patterns = Vec::new();
    sub_patterns.extend(sub_bars(Pitch::E, 2, Pitch::B, 2));
    sub_patterns.extend(sub_bars(Pitch::F, 2, Pitch::C, 3));
    sub_patterns.extend(sub_bars(Pitch::C, 2, Pitch::G, 2));
    sub_patterns.extend(sub_bars(Pitch::D, 2, Pitch::A, 2));

    // DRUMS — TECHNO DRUMS: the original 909 groove stays in A1-A8; B1-B8 add the pedal-hat groove, rolls,
    // clap/snare layers, tom fills, the long breakdown snare roll and the ending crash.
    let (groove, turnaround) = hard_techno_drums();
    let pedal_hat_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::Rim, &[2, 10], &[]),
        ],
    );
    let build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 4, 8, 12]),
            (
                Drum::ClosedHat,
                &[0, 2, 4, 6, 8, 10, 12, 14],
                &[2, 6, 10, 14],
            ),
            (Drum::Snare, &[8, 9, 10, 11, 12, 13, 14, 15], &[12, 14, 15]),
        ],
    );
    let clap_snare_layer = also(
        also(groove, Drum::Clap, &[2, 10], true),
        Drum::Snare,
        &[4, 12],
        true,
    );
    let tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 6, 10]),
            (Drum::LowTom, &[11, 12], &[12]),
            (Drum::MidTom, &[13, 14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let drop_tom_fill = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
            (Drum::Rim, &[10], &[]),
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
    let long_breakdown_snare_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Rim, &[2, 10], &[10]),
            (
                Drum::Snare,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                &[4, 8, 12, 14, 15],
            ),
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
        pedal_hat_groove,
        build_roll,
        clap_snare_layer,
        tom_fill,
        drop_tom_fill,
        snare_roll,
        long_breakdown_snare_roll,
        ending_crash,
    ]);
    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. Both 303s get Drive inserts and feed both rack sends; the drums
    // carry compressor and drive inserts, the organ and pad chorus inserts with reverb sends, and the sub
    // bass its drive/compressor pair.
    let mut acid_device = saved_device(
        1,
        DeviceKind::Acid,
        "HARD ACID",
        bank_of(&acid_patterns),
        0.74,
    );
    acid_device.knobs = patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]);
    acid_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.30, 0.68, 0.12],
            [false, false],
        ),
        0.30,
        [0.18, 0.16],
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

    let mut scream_device = saved_device(
        2,
        DeviceKind::Acid,
        "ACID SCREAM",
        bank_of(&scream_patterns),
        0.40,
    );
    scream_device.knobs =
        patches::patch([patches::SQUARE, 0.5, 0.74, 0.84, 0.86, 0.24, 0.60, 0.46]);
    scream_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.32, 0.72, 0.14],
            [false, false],
        ),
        0.28,
        [0.24, 0.28],
    );
    scream_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 2,
                knob: Knob::Accent,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.40), (72, 0.58), (92, 0.66)],
        )],
    }];

    let mut drum_device = saved_device(
        3,
        DeviceKind::Drums,
        "TECHNO DRUMS",
        bank_of(&drum_patterns),
        0.42,
    );
    drum_device.kit = Some("909".to_string());
    let mut drum_mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.58, 0.45],
            [true, false],
        ),
        1.0,
        [0.12, 0.0],
    );
    drum_mix.slots[1] = effect_slot(
        EffectKind::Drive,
        Routing::Insert,
        [0.34, 0.68, 0.14],
        [false, false],
    );
    drum_mix.sends[1] = 0.35;
    drum_device.mix = drum_mix;
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 3 },
            &[(0, 0.46), (24, 0.53), (48, 0.47), (72, 0.52), (92, 0.50)],
        )],
    }];

    let mut organ_device = saved_device(
        4,
        DeviceKind::Ceazy,
        "DARK ORGAN",
        bank_of(&organ_patterns),
        0.28,
    );
    organ_device.ceazy.patch = Some("FULL ORGAN".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.46, 0.66],
            [false, false],
        ),
        0.50,
        [0.52, 0.12],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.38), (24, 0.58), (48, 0.44), (72, 0.66), (92, 0.74)],
        )],
    }];

    let mut pad_device = saved_device(
        5,
        DeviceKind::Junior,
        "DARK PAD",
        bank_of(&pad_patterns),
        0.26,
    );
    pad_device.junior.patch = Some("DARK CHOIR".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.54, 0.64],
            [false, false],
        ),
        0.55,
        [0.60, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.40), (24, 0.60), (48, 0.46), (72, 0.72), (92, 0.78)],
        )],
    }];

    let mut sub_device = saved_device(
        6,
        DeviceKind::Texzy,
        "SUB BASS",
        bank_of(&sub_patterns),
        0.44,
    );
    sub_device.texzy.patch = Some("SUB BASS".to_string());
    // SUB BASS is ALGO 8 (`patch.algorithm == 7`); a saved `algo` of 0 is an explicit ALGO 1 override.
    sub_device.texzy.algo = 7;
    sub_device.knobs.cutoff = 0.62;
    sub_device.knobs.resonance = 0.12;
    let mut sub_mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.22, 0.72, 0.10],
            [false, false],
        ),
        0.35,
        [0.08, 0.0],
    );
    sub_mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.56, 0.52, 0.45],
        [true, false],
    );
    sub_mix.sends[1] = 0.25;
    sub_device.mix = sub_mix;
    sub_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 6 },
            &[(0, 0.50), (24, 0.54), (48, 0.47), (72, 0.53), (92, 0.50)],
        )],
    }];

    // The 128-bar form: Intro 0-7, Chug 8-23, Build 1 24-31, Drop 1 32-47, Huge Breakdown/Build 48-63,
    // Drop 2 (massive return) 64-79, Groove/Bridge 80-95, Build 3 96-103, Final Drop 104-119, Outro
    // 120-127. The acids drop out through the huge breakdown; the harmonic lanes cycle
    // Em7 | Fmaj7 | Cmaj7 | Dm9 bar by bar and resolve to Em7 on bars 126-127.
    let mut acid_segments: Vec<(Option<usize>, usize)> = Vec::new();
    acid_segments.extend(cycle(&[0, 3, 8, 3, 0, 12, 8, 11], 1)); // Intro
    acid_segments.extend(cycle(&[0, 4, 0, 2, 0, 5, 0, 7], 2)); // Chug
    acid_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 1)); // Build 1
    acid_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Drop 1
    acid_segments.extend([(None, 16)]); // Huge breakdown: no acid
    acid_segments.extend(cycle(&[8, 0, 10, 4, 12, 2, 14, 6], 2)); // Drop 2
    acid_segments.extend(cycle(&[3, 11, 7, 15, 3, 9, 7, 13], 2)); // Groove/Bridge
    acid_segments.extend(cycle(&[8, 9, 10, 11, 12, 13, 14, 15], 1)); // Build 3
    acid_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Final Drop
    acid_segments.extend(cycle(&[0, 4, 2, 6, 0, 1, 5, 7], 1)); // Outro
    let acid_form = form(&acid_segments);

    let mut scream_segments: Vec<(Option<usize>, usize)> = Vec::new();
    scream_segments.extend(cycle(&[3, 7], 4)); // Intro
    scream_segments.extend(cycle(&[3, 7, 3, 15, 3, 7, 11, 7], 2)); // Chug
    scream_segments.extend(cycle(&[0, 1, 2, 3, 8, 9, 10, 11], 1)); // Build 1
    scream_segments.extend(cycle(&[0, 8, 2, 10, 4, 12, 6, 14], 2)); // Drop 1
    scream_segments.extend([(None, 16)]); // Huge breakdown
    scream_segments.extend(cycle(&[8, 0, 10, 4, 12, 6, 14, 2], 2)); // Drop 2
    scream_segments.extend(cycle(&[3, 11, 7, 15, 3, 11, 7, 15], 2)); // Groove/Bridge
    scream_segments.extend(cycle(&[0, 1, 2, 3, 8, 9, 10, 11], 1)); // Build 3
    scream_segments.extend(cycle(
        &[0, 1, 8, 9, 2, 3, 10, 11, 4, 5, 12, 13, 6, 7, 14, 15],
        1,
    )); // Final Drop
    scream_segments.extend(cycle(&[0, 3, 8, 11, 7, 15, 3, 7], 1)); // Outro
    let scream_form = form(&scream_segments);

    let mut drum_segments: Vec<(Option<usize>, usize)> = Vec::new();
    drum_segments.extend(cycle(&[0, 4, 0, 5, 0, 4, 0, 7], 1)); // Intro
    drum_segments.extend(cycle(&[0, 0, 3, 0, 8, 2, 0, 10], 2)); // Chug
    drum_segments.extend(cycle(&[8, 9, 8, 9, 12, 13, 12, 13], 1)); // Build 1
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(5), 1),
        (Some(0), 3),
        (Some(10), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 2),
        (Some(12), 1),
    ]); // Drop 1, crash at 32 and tom fill at 47
    drum_segments.extend([(Some(2), 8), (Some(14), 8)]); // Huge breakdown: stripped then long snare roll
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 2),
        (Some(10), 1),
        (Some(0), 3),
        (Some(11), 1),
        (Some(0), 3),
        (Some(13), 1),
    ]); // Drop 2, crash at 64 and snare roll at 79
    drum_segments.extend(cycle(&[0, 5, 0, 3, 0, 6, 0, 2], 2)); // Groove/Bridge
    drum_segments.extend([
        (Some(8), 2),
        (Some(9), 2),
        (Some(12), 1),
        (Some(13), 1),
        (Some(12), 1),
        (Some(13), 1),
    ]); // Build 3
    drum_segments.extend([
        (Some(1), 1),
        (Some(0), 3),
        (Some(10), 1),
        (Some(0), 3),
        (Some(8), 1),
        (Some(0), 3),
        (Some(11), 1),
        (Some(0), 2),
        (Some(12), 1),
    ]); // Final Drop, crash at 104 and tom fill at 119
    drum_segments.extend([
        (Some(0), 2),
        (Some(7), 1),
        (Some(0), 2),
        (Some(6), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]); // Outro, ending on the crash at bar 127
    let drum_form = form(&drum_segments);

    let mut harmonic_segments: Vec<(Option<usize>, usize)> = Vec::new();
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 2)); // Intro: variant 0
    harmonic_segments.extend(cycle(&[1, 5, 9, 13], 4)); // Chug: variant 1
    harmonic_segments.extend(cycle(&[2, 6, 10, 14], 2)); // Build 1: variant 2
    harmonic_segments.extend(cycle(&[3, 7, 11, 15], 4)); // Drop 1: variant 3
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Breakdown: variant 0
    harmonic_segments.extend(cycle(&[1, 5, 9, 13], 4)); // Drop 2: variant 1
    harmonic_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Groove/Bridge: variant 2
    harmonic_segments.extend(cycle(&[3, 7, 11, 15], 2)); // Build 3: variant 3
    harmonic_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Final Drop: variant 0
    harmonic_segments.extend(cycle(&[3, 7, 11, 15, 3, 7], 1)); // Outro bars 120-125
    harmonic_segments.extend([(Some(3), 2)]); // Outro bars 126-127 resolve to Em7
    let harmonic_form = form(&harmonic_segments);
    let organ_form = harmonic_form.clone();
    let pad_form = harmonic_form;

    let mut sub_segments: Vec<(Option<usize>, usize)> = Vec::new();
    sub_segments.extend(cycle(&[0, 4, 8, 12], 2)); // Intro: long roots
    sub_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Chug: long roots
    sub_segments.extend(cycle(&[1, 5, 9, 13], 2)); // Build 1: syncopated
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Drop 1: driving eighths
    sub_segments.extend(cycle(&[3, 7, 11, 15], 4)); // Breakdown: held tension roots
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Drop 2: driving eighths
    sub_segments.extend(cycle(&[0, 4, 8, 12], 4)); // Groove/Bridge: long roots
    sub_segments.extend(cycle(&[1, 5, 9, 13], 2)); // Build 3: syncopated
    sub_segments.extend(cycle(&[2, 6, 10, 14], 4)); // Final Drop: driving eighths
    sub_segments.extend(cycle(&[0, 4, 8, 12, 0, 4], 1)); // Outro bars 120-125
    sub_segments.extend([(Some(3), 2)]); // Outro bars 126-127 hold E
    let sub_form = form(&sub_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &acid_form);
    place_form(&mut arrangement, 2, &scream_form);
    place_form(&mut arrangement, 3, &drum_form);
    place_form(&mut arrangement, 4, &organ_form);
    place_form(&mut arrangement, 5, &pad_form);
    place_form(&mut arrangement, 6, &sub_form);

    // Song automation, in absolute ticks: 96 per bar and 128 bars = 12288. Every lane spans the whole song.
    // The two 303s open slowly from dark filters through each build, the huge breakdown sweeps reverb size/damp,
    // delay feedback/tone and both chorus depths, and Master stays a gentle full-length trim.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.78),
                (t(8), 0.785),
                (t(24), 0.79),
                (t(32), 0.795),
                (t(47), 0.795),
                (t(48), 0.78),
                (t(56), 0.785),
                (t(64), 0.80),
                (t(80), 0.79),
                (t(96), 0.785),
                (t(104), 0.805),
                (t(119), 0.805),
                (t(120), 0.79),
                (t(127), 0.785),
                (t(128), 0.78),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.40),
                (t(8), 0.46),
                (t(24), 0.50),
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.42),
                (t(56), 0.68),
                (t(63), 0.94),
                (t(64), 0.86),
                (t(79), 0.78),
                (t(80), 0.60),
                (t(96), 0.52),
                (t(103), 0.76),
                (t(104), 0.86),
                (t(119), 0.88),
                (t(120), 0.62),
                (t(127), 0.54),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.54),
                (t(8), 0.50),
                (t(24), 0.46),
                (t(32), 0.40),
                (t(47), 0.34),
                (t(48), 0.56),
                (t(56), 0.40),
                (t(63), 0.24),
                (t(64), 0.30),
                (t(79), 0.36),
                (t(80), 0.46),
                (t(96), 0.52),
                (t(103), 0.34),
                (t(104), 0.28),
                (t(119), 0.26),
                (t(120), 0.42),
                (t(128), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(8), 0.28),
                (t(24), 0.34),
                (t(32), 0.46),
                (t(47), 0.54),
                (t(48), 0.34),
                (t(56), 0.58),
                (t(63), 0.86),
                (t(64), 0.72),
                (t(79), 0.64),
                (t(80), 0.44),
                (t(96), 0.40),
                (t(103), 0.62),
                (t(104), 0.74),
                (t(119), 0.80),
                (t(120), 0.48),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.48),
                (t(24), 0.54),
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.46),
                (t(56), 0.58),
                (t(63), 0.80),
                (t(64), 0.72),
                (t(80), 0.56),
                (t(96), 0.50),
                (t(103), 0.66),
                (t(104), 0.76),
                (t(119), 0.80),
                (t(128), 0.48),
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
                (t(0), 0.16),
                (t(8), 0.24),
                (t(24), 0.32),
                (t(32), 0.58),
                (t(47), 0.68),
                (t(48), 0.30),
                (t(56), 0.44),
                (t(64), 0.66),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(104), 0.82),
                (t(112), 0.94),
                (t(119), 0.94),
                (t(120), 0.56),
                (t(127), 0.40),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.26),
                (t(24), 0.34),
                (t(32), 0.50),
                (t(47), 0.58),
                (t(48), 0.30),
                (t(56), 0.42),
                (t(64), 0.56),
                (t(80), 0.46),
                (t(96), 0.38),
                (t(104), 0.62),
                (t(112), 0.72),
                (t(119), 0.72),
                (t(120), 0.46),
                (t(128), 0.24),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.36),
                (t(8), 0.42),
                (t(24), 0.50),
                (t(32), 0.66),
                (t(47), 0.74),
                (t(48), 0.44),
                (t(56), 0.56),
                (t(64), 0.68),
                (t(80), 0.54),
                (t(96), 0.46),
                (t(104), 0.78),
                (t(112), 0.86),
                (t(119), 0.86),
                (t(120), 0.58),
                (t(128), 0.38),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[
                (t(0), 0.28),
                (t(16), 0.34),
                (t(24), 0.40),
                (t(32), 0.48),
                (t(48), 0.36),
                (t(56), 0.44),
                (t(64), 0.50),
                (t(80), 0.40),
                (t(96), 0.36),
                (t(104), 0.54),
                (t(119), 0.58),
                (t(128), 0.30),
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
                (t(32), 0.42),
                (t(47), 0.48),
                (t(48), 0.28),
                (t(56), 0.36),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.30),
                (t(104), 0.54),
                (t(119), 0.60),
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
                (t(32), 0.62),
                (t(47), 0.68),
                (t(48), 0.50),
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
                (t(0), 0.40),
                (t(8), 0.44),
                (t(24), 0.48),
                (t(32), 0.54),
                (t(47), 0.60),
                (t(48), 0.42),
                (t(56), 0.50),
                (t(64), 0.58),
                (t(80), 0.50),
                (t(96), 0.46),
                (t(104), 0.62),
                (t(119), 0.68),
                (t(120), 0.50),
                (t(128), 0.40),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.38),
                (t(16), 0.42),
                (t(32), 0.50),
                (t(48), 0.32),
                (t(56), 0.40),
                (t(64), 0.52),
                (t(80), 0.44),
                (t(96), 0.42),
                (t(104), 0.56),
                (t(119), 0.60),
                (t(128), 0.36),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            &[
                (t(0), 0.30),
                (t(16), 0.34),
                (t(32), 0.40),
                (t(48), 0.30),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.34),
                (t(104), 0.50),
                (t(119), 0.54),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.36),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(56), 0.34),
                (t(64), 0.46),
                (t(80), 0.36),
                (t(96), 0.30),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.08),
                (t(8), 0.12),
                (t(24), 0.16),
                (t(32), 0.20),
                (t(47), 0.26),
                (t(48), 0.24),
                (t(56), 0.38),
                (t(63), 0.52),
                (t(64), 0.42),
                (t(79), 0.50),
                (t(80), 0.22),
                (t(96), 0.18),
                (t(104), 0.34),
                (t(119), 0.46),
                (t(120), 0.22),
                (t(128), 0.08),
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
                (t(0), 0.26),
                (t(8), 0.34),
                (t(24), 0.42),
                (t(32), 0.58),
                (t(47), 0.62),
                (t(48), 0.40),
                (t(56), 0.56),
                (t(63), 0.78),
                (t(64), 0.68),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.70),
                (t(119), 0.74),
                (t(120), 0.50),
                (t(128), 0.28),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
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
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(24), 0.38),
                (t(32), 0.52),
                (t(47), 0.62),
                (t(48), 0.34),
                (t(56), 0.56),
                (t(63), 0.80),
                (t(64), 0.66),
                (t(80), 0.48),
                (t(96), 0.42),
                (t(104), 0.66),
                (t(119), 0.74),
                (t(120), 0.46),
                (t(128), 0.22),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.14),
                (t(16), 0.22),
                (t(32), 0.32),
                (t(47), 0.44),
                (t(48), 0.26),
                (t(64), 0.38),
                (t(80), 0.30),
                (t(96), 0.26),
                (t(104), 0.46),
                (t(119), 0.54),
                (t(120), 0.28),
                (t(128), 0.14),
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
                (t(8), 0.36),
                (t(24), 0.44),
                (t(32), 0.60),
                (t(47), 0.64),
                (t(48), 0.42),
                (t(56), 0.58),
                (t(63), 0.80),
                (t(64), 0.70),
                (t(80), 0.54),
                (t(96), 0.48),
                (t(104), 0.72),
                (t(119), 0.76),
                (t(120), 0.52),
                (t(128), 0.30),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.36),
                (t(48), 0.28),
                (t(64), 0.24),
                (t(80), 0.38),
                (t(96), 0.26),
                (t(104), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.32),
                (t(24), 0.42),
                (t(32), 0.56),
                (t(47), 0.66),
                (t(48), 0.38),
                (t(56), 0.60),
                (t(63), 0.84),
                (t(64), 0.70),
                (t(80), 0.52),
                (t(96), 0.46),
                (t(104), 0.70),
                (t(119), 0.78),
                (t(120), 0.48),
                (t(128), 0.26),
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
                (t(0), 0.42),
                (t(8), 0.46),
                (t(24), 0.52),
                (t(32), 0.62),
                (t(48), 0.48),
                (t(64), 0.66),
                (t(80), 0.56),
                (t(96), 0.52),
                (t(104), 0.72),
                (t(119), 0.76),
                (t(120), 0.56),
                (t(128), 0.44),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(8), 0.22),
                (t(24), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.44),
                (t(80), 0.32),
                (t(96), 0.28),
                (t(104), 0.52),
                (t(119), 0.58),
                (t(120), 0.34),
                (t(128), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(24), 0.14),
                (t(32), 0.18),
                (t(48), 0.14),
                (t(64), 0.22),
                (t(80), 0.16),
                (t(96), 0.14),
                (t(104), 0.26),
                (t(119), 0.32),
                (t(120), 0.16),
                (t(128), 0.06),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.80,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.64, 0.44, 0.18],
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
        eq_low: 0.56,
        eq_mid: 0.48,
        eq_high: 0.50,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            acid_device,
            scream_device,
            drum_device,
            organ_device,
            pad_device,
            sub_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Hard Techno Acid",
        state,
    }
}
