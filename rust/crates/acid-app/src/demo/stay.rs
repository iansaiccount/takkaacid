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
use acid_core::pattern::Grid;
use acid_core::pitch::Pitch;

/// Stay: a full-rack, 96-bar original interpretation in the spirit of Sly and the Family Stone's "If You Want Me to
/// Stay" — a laid-back B Dorian funk/soul groove at 104 BPM.
///
/// The patterns below are written here, not transcribed from the record: a syncopated clavinet and bass hook, live-feel
/// drums, warm Rhodes chords and horn answers over a Bm/E vamp. The form runs intro, verse, build, chorus, breakdown,
/// build, peak chorus, bridge and a resolving outro in about three minutes forty-two seconds.
pub(super) fn song() -> Demo {
    const BPM: f32 = 104.0;

    // JUNIOR — FUNK BASS: the syncopated bass hook, its E/F#m/A/Em answers, fills and octave-up readings.
    let bass = |hits: &[Hit]| line(Grid::Sixteenth, hits).notes_from_steps();
    let bass_lines = [
        // 0 — B Dorian hook: octave pops, accents and ghost notes around the beat.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (1, Pitch::B, 1, "g"),
            (2, Pitch::D, 1, ""),
            (3, Pitch::B, 1, "g"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::FSharp, 1, ""),
            (7, Pitch::B, 1, "s"),
            (8, Pitch::B, 1, "a"),
            (9, Pitch::B, 2, "g"),
            (10, Pitch::A, 1, ""),
            (11, Pitch::B, 1, "s"),
            (12, Pitch::D, 1, ""),
            (13, Pitch::E, 1, "g"),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::B, 1, "s"),
        ]),
        // 1 — E answer: the dominant side of the vamp.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (3, Pitch::GSharp, 1, ""),
            (4, Pitch::B, 1, ""),
            (6, Pitch::E, 1, "s"),
            (8, Pitch::E, 2, "a"),
            (9, Pitch::D, 1, "g"),
            (10, Pitch::B, 1, ""),
            (12, Pitch::GSharp, 1, ""),
            (14, Pitch::E, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 2 — sparse B reading for breakdowns.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (2, Pitch::B, 1, "g"),
            (4, Pitch::D, 1, ""),
            (8, Pitch::B, 1, "a"),
            (10, Pitch::FSharp, 1, "g"),
            (12, Pitch::E, 1, ""),
            (14, Pitch::D, 1, ""),
            (15, Pitch::B, 1, "s"),
        ]),
        // 3 — F#m chorus line.
        bass(&[
            (0, Pitch::FSharp, 1, "a"),
            (2, Pitch::FSharp, 1, "g"),
            (3, Pitch::A, 1, ""),
            (4, Pitch::CSharp, 2, ""),
            (6, Pitch::FSharp, 1, "s"),
            (8, Pitch::FSharp, 2, "a"),
            (9, Pitch::E, 1, "g"),
            (10, Pitch::CSharp, 2, ""),
            (12, Pitch::A, 1, ""),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::FSharp, 1, "s"),
        ]),
        // 4 — A chorus line.
        bass(&[
            (0, Pitch::A, 1, "a"),
            (2, Pitch::A, 1, "g"),
            (3, Pitch::CSharp, 2, ""),
            (4, Pitch::E, 2, ""),
            (6, Pitch::A, 1, "s"),
            (8, Pitch::A, 2, "a"),
            (9, Pitch::GSharp, 1, "g"),
            (10, Pitch::E, 2, ""),
            (12, Pitch::CSharp, 2, ""),
            (14, Pitch::A, 1, ""),
            (15, Pitch::A, 1, "s"),
        ]),
        // 5 — B walk-up fill.
        bass(&[
            (0, Pitch::B, 1, "a"),
            (2, Pitch::B, 1, ""),
            (3, Pitch::D, 1, "s"),
            (4, Pitch::E, 1, ""),
            (6, Pitch::FSharp, 1, "s"),
            (8, Pitch::GSharp, 1, "a"),
            (9, Pitch::A, 1, ""),
            (10, Pitch::B, 1, ""),
            (11, Pitch::B, 2, "s"),
            (12, Pitch::A, 1, "a"),
            (14, Pitch::FSharp, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 6 — Em bridge reading.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::E, 1, "g"),
            (4, Pitch::G, 1, ""),
            (6, Pitch::B, 1, ""),
            (8, Pitch::E, 1, "a"),
            (10, Pitch::D, 1, "g"),
            (12, Pitch::B, 1, ""),
            (14, Pitch::G, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
        // 7 — E cadence into the final resolution.
        bass(&[
            (0, Pitch::E, 1, "a"),
            (2, Pitch::B, 1, ""),
            (4, Pitch::E, 2, "a"),
            (6, Pitch::D, 1, ""),
            (8, Pitch::GSharp, 1, ""),
            (10, Pitch::B, 1, "s"),
            (12, Pitch::E, 1, "a"),
            (14, Pitch::D, 1, ""),
            (15, Pitch::E, 1, "s"),
        ]),
    ];
    let mut bass_patterns = bass_lines.to_vec();
    // Slots 8–14 are the octave-up readings the choruses and builds use.
    bass_patterns.extend(bass_lines[..7].iter().map(|line| line.transposed(12)));
    // Slot 15 — the final E pedal under the held Bm chord (the Bm/E resolution) so the last bar stops cleanly.
    bass_patterns.push(bass(&[
        (0, Pitch::E, 1, "a"),
        (6, Pitch::E, 1, "g"),
        (8, Pitch::E, 1, "a"),
        (12, Pitch::E, 1, ""),
        (15, Pitch::E, 1, "s"),
    ]));

    // DRUMS — FUNKY DRUMS: laid-back live-feel kit, the original first eight then lifts, half-time and ending patterns.
    let intro_drums = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::ClosedHat, &[2, 4, 6, 10, 12, 14], &[6, 14]),
        ],
    );
    let main_groove = bar(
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
        ],
    );
    let verse_groove = without(main_groove, Drum::OpenHat);
    let chorus_groove = also(main_groove, Drum::Shaker, &[1, 5, 9, 13], false);
    let peak_groove = also(
        also(chorus_groove, Drum::Crash, &[0], true),
        Drum::OpenHat,
        &[7, 15],
        true,
    );
    let thin_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6, 14]),
        ],
    );
    let build_roll = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8], &[0, 8]),
            (Drum::Snare, &[4, 12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[0, 2, 6, 10], &[2, 6]),
            (Drum::LowTom, &[14], &[]),
        ],
    );
    let turnaround = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 2, 4, 6, 8, 10], &[2, 10]),
            (Drum::LowTom, &[12, 13], &[12]),
            (Drum::MidTom, &[14], &[14]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let build_lift = also(
        main_groove,
        Drum::Shaker,
        &[1, 3, 5, 7, 9, 11, 13, 15],
        false,
    );
    let chorus_alt = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[0, 1, 3, 5, 7, 9, 11, 13, 15], &[5, 13]),
            (Drum::OpenHat, &[2, 6, 10, 14], &[6, 14]),
            (Drum::Ride, &[0, 4, 8, 12], &[]),
        ],
    );
    let ride_groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Ride, &[0, 2, 4, 6, 8, 10, 12, 14], &[0, 6, 12]),
            (Drum::Shaker, &[3, 7, 11, 15], &[]),
        ],
    );
    let half_time = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 8], &[0, 8]),
            (Drum::Snare, &[8], &[8]),
            (Drum::Rim, &[4, 12], &[]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[6]),
            (Drum::Shaker, &[4, 12], &[]),
        ],
    );
    let bridge_sparse = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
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
    let final_crash = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0], &[0]),
            (Drum::Snare, &[4, 12], &[12]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::Crash, &[0], &[0]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 10]),
            (Drum::OpenHat, &[15], &[15]),
        ],
    );
    let mut drums = vec![
        intro_drums,
        main_groove,
        verse_groove,
        chorus_groove,
        peak_groove,
        thin_break,
        build_roll,
        turnaround,
    ];
    drums.extend([
        build_lift,
        chorus_alt,
        ride_groove,
        half_time,
        bridge_sparse,
        tom_fill,
        ending_crash,
        final_crash,
    ]);

    // Shared voicings used by clavinet, Rhodes and horns, so a voicing change reaches every machine that plays it.
    let voicing_bm7 = [
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::FSharp, 4),
        (Pitch::A, 4),
    ];
    let voicing_e = [
        (Pitch::E, 3),
        (Pitch::GSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
    ];
    let voicing_em = [(Pitch::E, 3), (Pitch::G, 3), (Pitch::B, 3), (Pitch::D, 4)];
    let voicing_fsh = [
        (Pitch::FSharp, 3),
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
    ];
    let voicing_a = [(Pitch::A, 3), (Pitch::CSharp, 4), (Pitch::E, 4)];
    // CEAZY — CLAVINET: short syncopated clavinet chords over the Bm/E/F#m/A vamp and the Em bridge.
    let clav_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let clav_bm7 = voicing_bm7;
    let clav_e = voicing_e;
    let clav_em = voicing_em;
    let clav_fsh = voicing_fsh;
    let clav_a = voicing_a;
    let clav_patterns = vec![
        stab_chords(&clav_bm, &[0, 6, 10], 2, 100),
        stab_chords(&clav_e, &[2, 8, 12], 2, 100),
        stab_chords(&clav_bm, &[0, 4, 7, 12], 1, 104),
        stab_chords(&clav_e, &[0, 6, 14], 2, 100),
        stab_chords(&clav_bm7, &[2, 5, 8, 11, 14], 1, 104),
        stab_chords(&clav_e, &[0, 3, 6, 9, 12, 15], 1, 102),
        stab_chords(&clav_fsh, &[1, 4, 7, 10, 13], 1, 100),
        stab_chords(&clav_a, &[0, 3, 6, 10, 12], 1, 100),
        stab_chords(&clav_bm, &[0, 8], 4, 96),
        stab_chords(&clav_e, &[4, 12], 4, 94),
        stab_chords(&clav_em, &[0, 6], 3, 94),
        stab_chords(&clav_bm, &[2, 10], 2, 96),
        stab_chords(&clav_bm7, &[0, 4], 3, 100),
        stab_chords(&clav_e, &[0, 8, 12], 2, 98),
        stab_chords(&clav_em, &[2, 6, 10, 14], 1, 98),
        held_chord(&clav_bm7, 102),
    ];

    // CORGY — RHODES: the electric-piano chord bed.
    let rh_bm = voicing_bm7;
    let rh_e = voicing_e;
    let rh_fsh = voicing_fsh;
    let rh_a = [
        (Pitch::A, 3),
        (Pitch::CSharp, 4),
        (Pitch::E, 4),
        (Pitch::A, 4),
    ];
    let rh_bm_open = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let rh_e_open = [
        (Pitch::E, 2),
        (Pitch::B, 2),
        (Pitch::GSharp, 3),
        (Pitch::D, 4),
    ];
    let rh_fsh_open = [
        (Pitch::FSharp, 2),
        (Pitch::CSharp, 3),
        (Pitch::A, 3),
        (Pitch::E, 4),
    ];
    let rh_a_open = [
        (Pitch::A, 2),
        (Pitch::E, 3),
        (Pitch::CSharp, 4),
        (Pitch::B, 4),
    ];
    let rh_bm_hi = [
        (Pitch::B, 4),
        (Pitch::D, 5),
        (Pitch::FSharp, 5),
        (Pitch::A, 5),
    ];
    let rh_e_hi = [
        (Pitch::E, 4),
        (Pitch::GSharp, 4),
        (Pitch::B, 4),
        (Pitch::D, 5),
    ];
    let rh_em = voicing_em;
    let rh_bm_final = [
        (Pitch::B, 2),
        (Pitch::FSharp, 3),
        (Pitch::B, 3),
        (Pitch::D, 4),
        (Pitch::A, 4),
    ];
    let rhodes_patterns = vec![
        held_chord(&rh_bm, 96),
        held_chord(&rh_e, 96),
        held_chord(&rh_fsh, 96),
        held_chord(&rh_a, 96),
        held_chord(&rh_bm_open, 100),
        held_chord(&rh_e_open, 100),
        held_chord(&rh_fsh_open, 100),
        held_chord(&rh_a_open, 100),
        stab_chords(&rh_bm, &[0, 6, 12], 3, 98),
        stab_chords(&rh_e, &[2, 8, 14], 3, 98),
        stab_chords(&rh_fsh, &[0, 8], 6, 98),
        stab_chords(&rh_a, &[4, 12], 4, 98),
        held_chord(&rh_bm_hi, 104),
        held_chord(&rh_e_hi, 104),
        held_chord(&rh_em, 98),
        held_chord(&rh_bm_final, 108),
    ];

    // TEXZY — HORN SECTION: brass stabs, swells, answering hook lines and the final held resolution.
    let horn_bm = [(Pitch::B, 3), (Pitch::D, 4), (Pitch::FSharp, 4)];
    let horn_e = voicing_e;
    let horn_fsh = voicing_fsh;
    let horn_a = voicing_a;
    let horn_bm_final = voicing_bm7;
    let horn_patterns = vec![
        stab_chords(&horn_bm, &[0, 6], 2, 102),
        stab_chords(&horn_e, &[4, 12], 2, 102),
        stab_chords(&horn_bm, &[0, 3, 8, 11], 1, 104),
        stab_chords(&horn_e, &[2, 6, 10, 14], 1, 104),
        held_chord(&horn_bm, 96),
        held_chord(&horn_e, 96),
        held_chord(&horn_fsh, 96),
        held_chord(&horn_a, 96),
        note_bar(&[
            (0, Pitch::B, 4, 2, 100, true),
            (2, Pitch::D, 5, 1, 94, false),
            (4, Pitch::FSharp, 5, 2, 98, false),
            (8, Pitch::D, 5, 1, 92, false),
            (10, Pitch::B, 4, 2, 96, false),
            (12, Pitch::A, 4, 1, 92, false),
            (14, Pitch::FSharp, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 100, true),
            (2, Pitch::GSharp, 4, 2, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 2, 98, false),
            (8, Pitch::B, 4, 1, 92, false),
            (10, Pitch::GSharp, 4, 2, 94, false),
            (12, Pitch::E, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::FSharp, 4, 1, 100, true),
            (2, Pitch::A, 4, 2, 94, false),
            (4, Pitch::CSharp, 5, 1, 96, false),
            (6, Pitch::E, 5, 2, 98, false),
            (8, Pitch::CSharp, 5, 1, 92, false),
            (10, Pitch::A, 4, 2, 94, false),
            (12, Pitch::FSharp, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::A, 4, 1, 100, true),
            (2, Pitch::CSharp, 5, 2, 94, false),
            (4, Pitch::E, 5, 1, 96, false),
            (6, Pitch::A, 5, 2, 98, false),
            (8, Pitch::E, 5, 1, 92, false),
            (10, Pitch::CSharp, 5, 2, 94, false),
            (12, Pitch::A, 4, 2, 96, false),
        ]),
        note_bar(&[
            (0, Pitch::B, 4, 1, 102, true),
            (1, Pitch::D, 5, 1, 94, false),
            (3, Pitch::FSharp, 5, 1, 96, false),
            (4, Pitch::A, 5, 1, 98, false),
            (6, Pitch::FSharp, 5, 1, 94, false),
            (8, Pitch::D, 5, 2, 96, false),
            (10, Pitch::B, 4, 1, 94, false),
            (12, Pitch::A, 4, 1, 92, false),
            (13, Pitch::FSharp, 4, 1, 92, false),
            (14, Pitch::D, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 102, true),
            (2, Pitch::GSharp, 4, 1, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 1, 98, false),
            (8, Pitch::E, 5, 1, 100, true),
            (10, Pitch::D, 5, 1, 94, false),
            (12, Pitch::B, 4, 1, 92, false),
            (14, Pitch::GSharp, 4, 2, 94, false),
        ]),
        note_bar(&[
            (0, Pitch::E, 4, 1, 100, true),
            (2, Pitch::G, 4, 2, 94, false),
            (4, Pitch::B, 4, 1, 96, false),
            (6, Pitch::D, 5, 2, 98, false),
            (8, Pitch::B, 4, 1, 92, false),
            (10, Pitch::G, 4, 2, 94, false),
            (12, Pitch::E, 4, 2, 96, false),
        ]),
        held_chord(&horn_bm_final, 104),
    ];

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices in lane order. Every strip is centred; the bass gets a subtle shaper and compressor insert, the drums a
    // compressor insert, the clavinet a phaser insert and small room, the Rhodes a chorus insert and reverb, and the
    // horns a chorus insert with both rack sends.
    let mut bass_device = saved_device(
        1,
        DeviceKind::Junior,
        "FUNK BASS",
        bank_of(&bass_patterns),
        0.82,
    );
    bass_device.junior.patch = Some("FUNK BASS".to_string());
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.26, 0.74, 0.10],
            [false, false],
        ),
        0.35,
        [0.10, 0.0],
    );
    bass_device.mix.slots[1] = effect_slot(
        EffectKind::Compressor,
        Routing::Insert,
        [0.58, 0.50, 0.45],
        [true, false],
    );
    bass_device.mix.sends[1] = 0.45;

    let mut drum_device = saved_device(2, DeviceKind::Drums, "FUNKY DRUMS", bank_of(&drums), 0.80);
    drum_device.kit = Some("Acoustic".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.06, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 2,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.44), (24, 0.58), (48, 0.50), (72, 0.64), (95, 0.46)],
        )],
    }];

    let mut clav_device = saved_device(
        3,
        DeviceKind::Ceazy,
        "CLAVINET",
        bank_of(&clav_patterns),
        0.50,
    );
    clav_device.ceazy.patch = Some("CLAV KEYS".to_string());
    clav_device.mix = strip_mix(
        effect_slot(
            EffectKind::Phaser,
            Routing::Insert,
            [0.30, 0.50, 0.25],
            [false, false],
        ),
        0.45,
        [0.28, 0.0],
    );

    let mut rhodes_device = saved_device(
        4,
        DeviceKind::Corgy,
        "RHODES",
        bank_of(&rhodes_patterns),
        0.56,
    );
    rhodes_device.corgy.patch = Some("RHODES EP".to_string());
    rhodes_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.32, 0.45, 0.68],
            [false, false],
        ),
        0.35,
        [0.42, 0.0],
    );
    rhodes_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 1,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            &[(0, 0.34), (32, 0.58), (64, 0.68), (95, 0.42)],
        )],
    }];

    let mut horn_device = saved_device(
        5,
        DeviceKind::Texzy,
        "HORN SECTION",
        bank_of(&horn_patterns),
        0.46,
    );
    horn_device.texzy.patch = Some("HORN FM".to_string());
    horn_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.28, 0.50, 0.62],
            [false, false],
        ),
        0.40,
        [0.36, 0.18],
    );

    // The 96-bar form, section by section: Intro 0-7, Verse 1 8-23, Build 1 24-31, Chorus 1 32-47, Breakdown 1
    // 48-55, Build 2 56-63, Chorus 2 / Peak 64-79, Breakdown 2 / Bridge 80-87, Outro / Ending 88-95. The groove is a
    // Bm/E vamp; the builds lift through F#m and A, the bridge drops to Em, and bar 95 resolves on B.
    let bass_form = form(&[
        // Intro
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 1
        (Some(13), 2),
        (Some(9), 2),
        (Some(11), 2),
        (Some(12), 2),
        // Chorus 1
        (Some(8), 4),
        (Some(9), 4),
        (Some(3), 4),
        (Some(4), 4),
        // Breakdown 1
        (Some(2), 2),
        (Some(1), 2),
        (Some(10), 2),
        (Some(1), 2),
        // Build 2
        (Some(8), 2),
        (Some(9), 2),
        (Some(11), 2),
        (Some(12), 2),
        // Chorus 2 / Peak
        (Some(8), 4),
        (Some(9), 4),
        (Some(11), 4),
        (Some(12), 4),
        // Breakdown 2 / Bridge
        (Some(6), 2),
        (Some(14), 2),
        (Some(10), 4),
        // Outro / Ending
        (Some(0), 2),
        (Some(1), 2),
        (Some(5), 1),
        (Some(0), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]);
    let drum_form = form(&[
        // Intro
        (Some(0), 4),
        (Some(1), 4),
        // Verse 1
        (Some(2), 8),
        (Some(1), 7),
        (Some(7), 1),
        // Build 1
        (Some(6), 4),
        (Some(8), 4),
        // Chorus 1
        (Some(3), 8),
        (Some(9), 4),
        (Some(4), 3),
        (Some(7), 1),
        // Breakdown 1
        (Some(5), 8),
        // Build 2
        (Some(6), 4),
        (Some(8), 4),
        // Chorus 2 / Peak
        (Some(4), 8),
        (Some(10), 8),
        // Breakdown 2 / Bridge
        (Some(11), 4),
        (Some(12), 4),
        // Outro / Ending
        (Some(3), 2),
        (Some(9), 2),
        (Some(13), 1),
        (Some(7), 1),
        (Some(14), 1),
        (Some(15), 1),
    ]);
    let clav_form = form(&[
        // Intro: answers from bar 5
        (None, 4),
        (Some(8), 2),
        (Some(9), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(2), 2),
        (Some(3), 2),
        // Build 1
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1
        (Some(4), 4),
        (Some(5), 4),
        (Some(6), 4),
        (Some(7), 4),
        // Breakdown 1
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        // Build 2
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak
        (Some(12), 4),
        (Some(13), 4),
        (Some(6), 4),
        (Some(7), 4),
        // Breakdown 2 / Bridge
        (Some(14), 2),
        (Some(10), 2),
        (Some(11), 2),
        (Some(8), 2),
        // Outro / Ending
        (Some(12), 2),
        (Some(13), 2),
        (Some(12), 2),
        (Some(13), 1),
        (Some(15), 1),
    ]);
    let rhodes_form = form(&[
        // Intro: pad enters under the groove
        (None, 4),
        (Some(4), 2),
        (Some(5), 2),
        // Verse 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 1
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1
        (Some(8), 4),
        (Some(9), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 1
        (Some(0), 2),
        (Some(1), 2),
        (Some(0), 2),
        (Some(1), 2),
        // Build 2
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak
        (Some(12), 4),
        (Some(13), 4),
        (Some(2), 4),
        (Some(3), 4),
        // Breakdown 2 / Bridge
        (Some(14), 4),
        (Some(4), 4),
        // Outro / Ending
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 1),
        (Some(15), 1),
    ]);
    let horn_form = form(&[
        // Intro: the horns wait for the verse
        (None, 8),
        // Verse 1: answers to the vamp
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 2),
        // Build 1: swells rising through the chords
        (Some(4), 2),
        (Some(5), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 1: brass hook
        (Some(0), 4),
        (Some(1), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 1: out
        (None, 8),
        // Build 2: high swells
        (Some(12), 2),
        (Some(13), 2),
        (Some(6), 2),
        (Some(7), 2),
        // Chorus 2 / Peak: busy brass hook
        (Some(2), 4),
        (Some(3), 4),
        (Some(10), 4),
        (Some(11), 4),
        // Breakdown 2 / Bridge: Em answer then Bm pad
        (Some(14), 4),
        (Some(4), 4),
        // Outro / Ending
        (Some(8), 2),
        (Some(9), 2),
        (Some(8), 2),
        (Some(9), 1),
        (Some(15), 1),
    ]);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bass_form);
    place_form(&mut arrangement, 2, &drum_form);
    place_form(&mut arrangement, 3, &clav_form);
    place_form(&mut arrangement, 4, &rhodes_form);
    place_form(&mut arrangement, 5, &horn_form);

    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.86),
                (t(16), 0.88),
                (t(24), 0.86),
                (t(31), 0.92),
                (t(32), 0.92),
                (t(40), 0.90),
                (t(48), 0.86),
                (t(56), 0.86),
                (t(63), 0.92),
                (t(64), 0.94),
                (t(72), 0.93),
                (t(80), 0.86),
                (t(88), 0.90),
                (t(94), 0.88),
                (t(96), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.42),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(32), 0.68),
                (t(40), 0.58),
                (t(48), 0.74),
                (t(56), 0.66),
                (t(64), 0.54),
                (t(72), 0.64),
                (t(80), 0.76),
                (t(88), 0.62),
                (t(94), 0.70),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.48),
                (t(32), 0.40),
                (t(48), 0.30),
                (t(56), 0.42),
                (t(64), 0.48),
                (t(80), 0.28),
                (t(88), 0.42),
                (t(96), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.10),
                (t(16), 0.16),
                (t(32), 0.22),
                (t(48), 0.14),
                (t(64), 0.24),
                (t(80), 0.12),
                (t(96), 0.10),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.24),
                (t(16), 0.34),
                (t(32), 0.46),
                (t(48), 0.38),
                (t(56), 0.50),
                (t(64), 0.42),
                (t(72), 0.52),
                (t(80), 0.60),
                (t(88), 0.48),
                (t(96), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.60),
                (t(48), 0.50),
                (t(64), 0.44),
                (t(80), 0.68),
                (t(96), 0.46),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(1).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(16), 0.54),
                (t(24), 0.52),
                (t(31), 0.76),
                (t(32), 0.78),
                (t(40), 0.72),
                (t(48), 0.60),
                (t(56), 0.54),
                (t(63), 0.78),
                (t(64), 0.82),
                (t(72), 0.80),
                (t(80), 0.62),
                (t(88), 0.72),
                (t(94), 0.68),
                (t(96), 0.44),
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
                (t(16), 0.28),
                (t(32), 0.36),
                (t(48), 0.24),
                (t(64), 0.40),
                (t(80), 0.26),
                (t(96), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 1,
                knob: 1,
            },
            &[
                (t(0), 0.40),
                (t(16), 0.48),
                (t(32), 0.56),
                (t(48), 0.44),
                (t(64), 0.62),
                (t(80), 0.48),
                (t(96), 0.40),
            ],
        ),
        lane(
            AutomationTarget::Send { device: 1, slot: 0 },
            &[
                (t(0), 0.10),
                (t(16), 0.18),
                (t(32), 0.28),
                (t(48), 0.14),
                (t(64), 0.30),
                (t(80), 0.18),
                (t(96), 0.10),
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
                (t(0), 0.50),
                (t(16), 0.54),
                (t(32), 0.58),
                (t(48), 0.44),
                (t(56), 0.48),
                (t(64), 0.54),
                (t(72), 0.60),
                (t(80), 0.44),
                (t(88), 0.48),
                (t(96), 0.50),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.42),
                (t(16), 0.46),
                (t(32), 0.52),
                (t(48), 0.34),
                (t(64), 0.56),
                (t(80), 0.36),
                (t(96), 0.42),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(16), 0.14),
                (t(24), 0.18),
                (t(32), 0.22),
                (t(40), 0.24),
                (t(48), 0.52),
                (t(56), 0.34),
                (t(64), 0.22),
                (t(72), 0.28),
                (t(80), 0.50),
                (t(88), 0.32),
                (t(94), 0.48),
                (t(96), 0.08),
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
                (t(0), 0.30),
                (t(8), 0.40),
                (t(16), 0.48),
                (t(24), 0.44),
                (t(32), 0.62),
                (t(48), 0.40),
                (t(56), 0.50),
                (t(64), 0.74),
                (t(72), 0.72),
                (t(80), 0.44),
                (t(88), 0.60),
                (t(96), 0.32),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.28),
                (t(32), 0.38),
                (t(48), 0.22),
                (t(64), 0.42),
                (t(80), 0.24),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.28),
                (t(32), 0.42),
                (t(48), 0.22),
                (t(64), 0.48),
                (t(80), 0.26),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.20),
                (t(16), 0.28),
                (t(32), 0.40),
                (t(48), 0.26),
                (t(64), 0.46),
                (t(80), 0.28),
                (t(94), 0.40),
                (t(96), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.48),
                (t(16), 0.56),
                (t(32), 0.66),
                (t(48), 0.52),
                (t(64), 0.72),
                (t(80), 0.54),
                (t(96), 0.48),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.18),
                (t(16), 0.26),
                (t(32), 0.34),
                (t(48), 0.22),
                (t(64), 0.40),
                (t(80), 0.24),
                (t(96), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.18),
                (t(16), 0.30),
                (t(32), 0.46),
                (t(40), 0.38),
                (t(48), 0.54),
                (t(56), 0.46),
                (t(64), 0.34),
                (t(72), 0.54),
                (t(80), 0.38),
                (t(88), 0.50),
                (t(94), 0.60),
                (t(96), 0.20),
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
                (t(0), 0.24),
                (t(16), 0.38),
                (t(32), 0.54),
                (t(48), 0.34),
                (t(64), 0.62),
                (t(72), 0.58),
                (t(80), 0.40),
                (t(88), 0.52),
                (t(96), 0.26),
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
                (t(48), 0.24),
                (t(64), 0.42),
                (t(80), 0.28),
                (t(96), 0.20),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.12),
                (t(8), 0.20),
                (t(16), 0.28),
                (t(24), 0.26),
                (t(32), 0.42),
                (t(48), 0.30),
                (t(56), 0.34),
                (t(64), 0.52),
                (t(72), 0.50),
                (t(80), 0.36),
                (t(88), 0.46),
                (t(94), 0.56),
                (t(96), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
            &[
                (t(0), 0.04),
                (t(8), 0.10),
                (t(16), 0.16),
                (t(32), 0.28),
                (t(48), 0.14),
                (t(56), 0.20),
                (t(64), 0.36),
                (t(72), 0.32),
                (t(80), 0.22),
                (t(88), 0.30),
                (t(94), 0.40),
                (t(96), 0.08),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            &[
                (t(0), 0.32),
                (t(8), 0.42),
                (t(16), 0.50),
                (t(24), 0.48),
                (t(32), 0.72),
                (t(48), 0.48),
                (t(56), 0.52),
                (t(64), 0.82),
                (t(72), 0.80),
                (t(80), 0.58),
                (t(88), 0.72),
                (t(94), 0.78),
                (t(96), 0.44),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.12),
                (t(16), 0.20),
                (t(32), 0.34),
                (t(48), 0.16),
                (t(64), 0.40),
                (t(80), 0.22),
                (t(96), 0.14),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.84,
        slots: [
            effect_slot(
                EffectKind::Reverb,
                Routing::Send,
                [0.60, 0.45, 0.15],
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
        eq_low: 0.55,
        eq_mid: 0.5,
        eq_high: 0.52,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bass_device,
            drum_device,
            clav_device,
            rhodes_device,
            horn_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Stay",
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
    use acid_core::drums::Drum;
    use acid_core::pattern::{Note, Pattern};
    use acid_core::pitch::Pitch;

    #[test]
    fn stay_is_a_five_machine_full_song_at_104_bpm() {
        let demo = &songs()[8];
        assert_eq!(demo.name, "Stay");
        assert_eq!(demo.state.bpm, 104.0);
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let seconds = 96.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 221.5).abs() < 0.3,
            "96 bars at 104 BPM is about 3:42, not {seconds:.1} s"
        );
        let expected = [
            (DeviceKind::Junior, "FUNK BASS", None, Some("FUNK BASS")),
            (DeviceKind::Drums, "FUNKY DRUMS", Some("Acoustic"), None),
            (DeviceKind::Ceazy, "CLAVINET", None, Some("CLAV KEYS")),
            (DeviceKind::Corgy, "RHODES", None, Some("RHODES EP")),
            (DeviceKind::Texzy, "HORN SECTION", None, Some("HORN FM")),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit, patch))) in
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
                device.number,
                index + 1,
                "devices are numbered in lane order"
            );
            let voice = match kind {
                DeviceKind::Junior => device.junior.patch.as_deref(),
                DeviceKind::Ceazy => device.ceazy.patch.as_deref(),
                DeviceKind::Corgy => device.corgy.patch.as_deref(),
                DeviceKind::Texzy => device.texzy.patch.as_deref(),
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
    }

    #[test]
    fn stay_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[8];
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
    }

    #[test]
    fn stay_arrangement_uses_linked_audible_bank_slots_and_sections() {
        let demo = &songs()[8];
        assert_eq!(demo.state.arrangement.end_bar(), 96);
        let mut covered = [0u32; 96];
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
                assert!(placement.end_bar() <= 96);
                let ClipRef::Bank(id) = placement.clip else {
                    panic!("Stay uses linked bank placements");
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
            "every bar of Stay's 96-bar form must have a placement sounding"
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
        let drum_voices = |pattern: &Pattern| -> usize {
            Drum::ALL
                .iter()
                .filter(|drum| pattern.iter().any(|step| step.is_hit(**drum)))
                .count()
        };

        // Breakdown 1 thins the kit to kick and closed hat.
        for bar in 48..56 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| Drum::ALL.iter().all(|drum| {
                    matches!(drum, Drum::Kick | Drum::ClosedHat) || !step.is_hit(*drum)
                })),
                "bar {bar} of Breakdown 1 has a drum voice besides kick and hat"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
            assert!(drum_voices(&pattern) <= 2);
        }
        // Breakdown 2 / Bridge is half-time (kick only on 1 and 3) then a kickless sparse bar.
        for bar in 80..84 {
            let pattern = pattern_at(2, bar);
            let mut kicked = false;
            for (at, step) in pattern.steps.iter().enumerate() {
                if step.is_hit(Drum::Kick) {
                    kicked = true;
                    assert!(
                        at == 0 || at == 8,
                        "half-time kick at step {at} in bar {bar}"
                    );
                }
            }
            assert!(kicked, "bar {bar} of the bridge lost its half-time kick");
        }
        for bar in 84..88 {
            let pattern = pattern_at(2, bar);
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the sparse bridge still has a kick"
            );
            assert!(pattern.iter().any(|step| struck(step) > 0));
        }
        // The choruses are full: every lane is placed and the kit has more than the breakdown's thin pair.
        for bar in [32..48, 64..80].into_iter().flatten() {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of chorus bar {bar}"
                );
            }
            let pattern = pattern_at(2, bar);
            assert!(
                drum_voices(&pattern) >= 3,
                "chorus bar {bar} has only {} drum voices",
                drum_voices(&pattern)
            );
        }
        // Builds rise: the automation opens the master and the bass tone from the start to the end of each build.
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
        for build_start in [24, 56] {
            let start = build_start * TICKS_PER_BAR;
            let end = (build_start + 7) * TICKS_PER_BAR;
            let master = value_at(AutomationTarget::Master, start);
            let master_end = value_at(AutomationTarget::Master, end);
            assert!(
                master_end > master,
                "build at bar {build_start} does not raise the master ({master:.2} -> {master_end:.2})"
            );
            let tone_target = AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            };
            let tone = value_at(tone_target, start);
            let tone_end = value_at(tone_target, end);
            assert!(
                tone_end > tone,
                "build at bar {build_start} does not open the bass tone"
            );
        }

        // The final bar resolves on the held Bm chord over the E pedal, with the closing crash, and ends at bar 96.
        for device in 1..=5 {
            assert!(
                demo.state.arrangement.placement_at(device, 95).is_some(),
                "lane {device} misses the final bar"
            );
        }
        let rhodes = pattern_at(4, 95);
        let notes: Vec<&Note> = rhodes.notes().collect();
        assert!(!notes.is_empty(), "the final Rhodes chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final Rhodes chord is not held across the bar"
        );
        for pitch in [Pitch::B, Pitch::D, Pitch::FSharp] {
            assert!(
                notes.iter().any(|note| note.pitch == pitch),
                "the final Rhodes chord is missing {pitch:?}"
            );
        }
        let bass = pattern_at(1, 95);
        assert!(
            bass.notes().all(|note| note.pitch == Pitch::E),
            "the final bass note is not the E pedal under the Bm chord"
        );
        let drums = pattern_at(2, 95);
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn stay_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[8];
        let end_tick = 96 * TICKS_PER_BAR;
        assert_eq!(end_tick, 9216);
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
                5 => assert!(
                    track.automation.iter().any(|lane| {
                        lane.target
                            == AutomationTarget::Knob {
                                device: 5,
                                knob: Knob::Cutoff,
                            }
                    }),
                    "device 5 has no shared-tone cutoff lane"
                ),
                1..=4 => assert!(
                    track
                        .automation
                        .iter()
                        .all(|lane| !matches!(lane.target, AutomationTarget::Knob { .. })),
                    "device {} does not read the shared 303 tone",
                    track.device
                ),
                other => panic!("unexpected Stay lane {other}"),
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
            "Stay's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Stay is missing rack lane {target:?}"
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
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Cutoff,
            },
            AutomationTarget::Knob {
                device: 5,
                knob: Knob::Resonance,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 1,
                knob: 1,
            },
            AutomationTarget::Send { device: 1, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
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
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            AutomationTarget::GlobalSend { device: 5, slot: 1 },
        ] {
            assert!(targets.contains(&target), "Stay is missing lane {target:?}");
        }
        assert!(
            !targets.contains(&AutomationTarget::Volume { device: 2 }),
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
        assert!(envelope_count >= 2, "Stay has clip envelopes");
    }

    #[test]
    fn stay_effects_are_on_and_fed() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = &devices[0].mix;
        assert_eq!(bass.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(bass.slots[0].routing), Routing::Insert);
        assert!(bass.slots[0].on && bass.sends[0] > 0.0);
        assert_eq!(bass.slots[1].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(bass.slots[1].routing), Routing::Insert);
        assert!(bass.slots[1].on && bass.sends[1] > 0.0);
        assert_eq!(bass.pan, 0.0, "the bass sits dry in the centre");
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let clav = &devices[2].mix;
        assert_eq!(clav.slots[0].effect(), EffectKind::Phaser);
        assert_eq!(Routing::from_index(clav.slots[0].routing), Routing::Insert);
        assert!(clav.slots[0].on && clav.sends[0] > 0.0 && clav.global_sends[0] > 0.0);
        let rhodes = &devices[3].mix;
        assert_eq!(rhodes.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(rhodes.slots[0].routing),
            Routing::Insert
        );
        assert!(rhodes.slots[0].on && rhodes.sends[0] > 0.0 && rhodes.global_sends[0] > 0.0);
        let horns = &devices[4].mix;
        assert_eq!(horns.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(horns.slots[0].routing), Routing::Insert);
        assert!(horns.slots[0].on && horns.sends[0] > 0.0);
        assert!(horns.global_sends[0] > 0.0 && horns.global_sends[1] > 0.0);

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
    fn stay_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[8];
        let devices = &demo.state.devices;
        let bass = devices[0].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[0].junior.bank.clone(),
                name: bass.to_string(),
            },
            &[],
        ));
        let clav = devices[2].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[2].ceazy.bank.clone(),
                name: clav.to_string(),
            },
            &[],
        ));
        let rhodes = devices[3].corgy.patch.as_deref().expect("a Corgy patch");
        assert!(crate::corgy_banks::has_voice(
            &crate::corgy_banks::CorgyVoice {
                bank: devices[3].corgy.bank.clone(),
                name: rhodes.to_string(),
            },
            &[],
        ));
        let horns = devices[4].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[4].texzy.bank.clone(),
                name: horns.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("Acoustic"));
        assert!(crate::kits::factory_kit("Acoustic", 48_000.0).is_some());
    }
}
