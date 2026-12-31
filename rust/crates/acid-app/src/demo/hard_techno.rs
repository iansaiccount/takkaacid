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
fn hard_techno_line() -> (Pattern, Pattern) {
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
fn hard_techno_drums() -> (Pattern, Pattern) {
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
    fn hard_techno_is_a_six_machine_techno_song_at_142_bpm() {
        let demo = &songs()[1];
        assert_eq!(demo.name, "Hard Techno Acid");
        assert_eq!(demo.state.bpm, 142.0);
        assert_eq!(demo.state.arrangement.end_bar(), 128);
        let seconds = 128.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 216.3).abs() < 0.2,
            "128 bars at 142 BPM is about 3:36, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            6,
            "one lane for each of the six machines"
        );
        let expected = [
            (DeviceKind::Acid, "HARD ACID", None, None),
            (DeviceKind::Acid, "ACID SCREAM", None, None),
            (DeviceKind::Drums, "TECHNO DRUMS", Some("909"), None),
            (DeviceKind::Ceazy, "DARK ORGAN", None, Some("FULL ORGAN")),
            (DeviceKind::Junior, "DARK PAD", None, Some("DARK CHOIR")),
            (DeviceKind::Texzy, "SUB BASS", None, Some("SUB BASS")),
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
                DeviceKind::Acid | DeviceKind::Drums => {
                    assert_eq!(voice, None, "no patch voice on this kind")
                }
                DeviceKind::Junior => assert_eq!(device.junior.patch.as_deref(), voice),
                DeviceKind::Ceazy => assert_eq!(device.ceazy.patch.as_deref(), voice),
                DeviceKind::Texzy => {
                    assert_eq!(device.texzy.patch.as_deref(), voice);
                    assert_eq!(
                        device.texzy.algo, 7,
                        "SUB BASS keeps its native ALGO 8, stored 0-based as 7"
                    );
                }
                DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Corgy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => unreachable!("Hard Techno Acid's roster is fixed"),
            }
            assert_eq!(
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
        }
        assert_eq!(
            demo.state.devices[0].knobs,
            patches::patch([patches::SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]),
            "device 1 keeps the original Hard Techno Acid patch"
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
        assert_eq!(lanes, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn hard_techno_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[1];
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
        let (main, fill) = hard_techno_line();
        let acid_originals = variations(main, fill);
        for (slot, original) in acid_originals.iter().enumerate() {
            assert_eq!(
                *demo.state.devices[0].bank.get(slot),
                *original,
                "Hard Techno Acid A{} is the original line variation",
                slot + 1
            );
        }
        let (groove, turnaround) = hard_techno_drums();
        let drum_originals = drum_variations(groove, turnaround);
        let drum_device = &demo.state.devices[2];
        for (slot, original) in drum_originals.iter().enumerate() {
            assert_eq!(
                *drum_device.bank.get(slot),
                *original,
                "Hard Techno Acid drums A{} is the original groove variation",
                slot + 1
            );
        }
    }

    #[test]
    fn hard_techno_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[1];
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
                    panic!("Hard Techno Acid uses linked bank placements");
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
                panic!("Hard Techno Acid uses linked bank placements");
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

        // Section starts: the drums mark each of the eleven section starts (bar 56 is the late-breakdown change).
        for (bar, slot) in [
            (0u32, 0usize),
            (8, 0),
            (24, 8),
            (32, 1),
            (48, 2),
            (56, 14),
            (64, 1),
            (80, 0),
            (96, 8),
            (104, 1),
            (120, 0),
        ] {
            assert_eq!(
                slot_at(3, bar).0,
                slot,
                "drums bar {bar} does not start its section on slot {slot}"
            );
        }

        // The huge breakdown 48-63 strips to kick/rim and a long snare roll with no crash, no acid, and the
        // sub bass held across it.
        for bar in 48..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 2 | 14),
                "breakdown bar {bar} plays slot {slot}, not a stripped texture"
            );
            assert!(
                !pattern.iter().any(|step| step.is_hit(Drum::Crash)),
                "breakdown bar {bar} has a crash"
            );
            assert!(
                pattern
                    .iter()
                    .any(|step| step.is_hit(Drum::Kick) || step.is_hit(Drum::Rim)),
                "breakdown bar {bar} has no kick/rim texture"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "breakdown bar {bar} is silent"
            );
            assert!(
                demo.state.arrangement.placement_at(6, bar).is_some(),
                "breakdown bar {bar} has no sub bass"
            );
            assert!(
                demo.state.arrangement.placement_at(1, bar).is_none()
                    && demo.state.arrangement.placement_at(2, bar).is_none(),
                "breakdown bar {bar} still carries an acid"
            );
        }
        for bar in 56..64u32 {
            let (slot, pattern) = slot_at(3, bar);
            assert_eq!(
                slot, 14,
                "late breakdown bar {bar} plays the long breakdown snare roll"
            );
            assert!(
                pattern.iter().any(|step| step.is_hit(Drum::Snare)),
                "late breakdown bar {bar} has no snare roll"
            );
        }

        // Drop 2 (64-79) is the massive return: every one of the six machines placed, a crash at 64 and a
        // snare roll ending at 79.
        for bar in 64..80u32 {
            for device in 1..=6 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "massive return bar {bar} is missing lane {device}"
                );
            }
        }
        let (crash_slot, crash_pattern) = slot_at(3, 64);
        assert_eq!(crash_slot, 1, "the massive return opens on the crash slot");
        assert!(
            crash_pattern.iter().any(|step| step.is_hit(Drum::Crash)),
            "the massive return bar 64 has no crash"
        );

        let toms_or_snare = |pattern: &Pattern| -> bool {
            pattern.iter().any(|step| {
                [Drum::Snare, Drum::LowTom, Drum::MidTom, Drum::HighTom]
                    .iter()
                    .any(|drum| step.is_hit(*drum))
            })
        };
        for bar in [47u32, 79, 119] {
            let (slot, pattern) = slot_at(3, bar);
            assert!(
                matches!(slot, 12 | 13),
                "drop-ending bar {bar} plays slot {slot}, not a tom fill or snare roll"
            );
            assert!(
                toms_or_snare(&pattern),
                "drop-ending bar {bar} has no toms or snare"
            );
        }
        let (final_slot, final_drums) = slot_at(3, 127);
        assert_eq!(final_slot, 15, "the final bar plays the ending crash slot");
        assert!(
            final_drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn hard_techno_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[1];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let em7 = chord_set(&[Pitch::E, Pitch::G, Pitch::B, Pitch::D]);
        let fmaj7 = chord_set(&[Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let cmaj7 = chord_set(&[Pitch::C, Pitch::E, Pitch::G, Pitch::B]);
        let dm9 = chord_set(&[Pitch::D, Pitch::F, Pitch::A, Pitch::C, Pitch::E]);
        let progression = [em7, fmaj7, cmaj7, dm9];
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Hard Techno Acid uses linked bank placements");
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
                em7
            } else {
                progression[bar as usize % progression.len()]
            };
            for device in [4, 5] {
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
        let mut expected = vec![em7, fmaj7, cmaj7, dm9];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Em7, Fmaj7, Cmaj7 and Dm9"
        );
        for bar in 126..128 {
            for device in [4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(em7),
                    "device {device} bar {bar} must resolve to Em7"
                );
            }
        }
    }

    #[test]
    fn hard_techno_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[1];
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
            "Hard Techno Acid's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            let lane = demo
                .state
                .arrangement
                .rack_automation
                .iter()
                .find(|lane| lane.target == target)
                .unwrap_or_else(|| panic!("Hard Techno Acid is missing rack lane {target:?}"));
            assert!(
                range(&lane.points) >= 0.20,
                "rack lane {target:?} is too narrow for the breakdown sweeps"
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
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 3,
            },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 1,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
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
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::Knob {
                device: 6,
                knob: Knob::Cutoff,
            },
            AutomationTarget::EffectKnob {
                device: 6,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 6, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Hard Techno Acid is missing lane {target:?}"
            );
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 3 }),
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
        assert!(envelope_count >= 5, "Hard Techno Acid has clip envelopes");
    }

    #[test]
    fn hard_techno_effects_are_on_and_fed() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        for (index, name) in [(0, "HARD ACID"), (1, "ACID SCREAM")] {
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
        let drums = &devices[2].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        assert_eq!(drums.slots[1].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drums.slots[1].routing), Routing::Insert);
        assert!(drums.slots[1].on && drums.sends[1] > 0.0);
        assert!(drums.global_sends[0] > 0.0, "the drums feed the reverb");
        let organ = &devices[3].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);
        let pad = &devices[4].mix;
        assert_eq!(pad.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(pad.slots[0].routing), Routing::Insert);
        assert!(pad.slots[0].on && pad.sends[0] > 0.0 && pad.global_sends[0] > 0.0);
        let sub = &devices[5].mix;
        assert_eq!(sub.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(sub.slots[0].routing), Routing::Insert);
        assert!(sub.slots[0].on && sub.sends[0] > 0.0);
        assert_eq!(sub.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(sub.slots[1].routing), Routing::Insert);
        assert!(sub.slots[1].on && sub.sends[1] > 0.0 && sub.global_sends[0] > 0.0);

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
    fn hard_techno_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[1];
        let devices = &demo.state.devices;
        let organ = devices[3].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert_eq!(organ, "FULL ORGAN");
        assert_eq!(devices[3].ceazy.bank, "ceazy");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[3].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        let pad = devices[4].junior.patch.as_deref().expect("a Junior patch");
        assert_eq!(pad, "DARK CHOIR");
        assert_eq!(devices[4].junior.bank, "junior");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[4].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let sub = devices[5].texzy.patch.as_deref().expect("a Texzy patch");
        assert_eq!(sub, "SUB BASS");
        assert_eq!(devices[5].texzy.bank, "texzy");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[5].texzy.bank.clone(),
                name: sub.to_string(),
            },
            &[],
        ));
        let native = crate::texzy_patches::takka_voice("SUB BASS").expect("a built-in TEXZY voice");
        assert_eq!(devices[5].texzy.algo, native.algorithm);
        assert_eq!(devices[5].texzy.algo, 7);
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }
}
