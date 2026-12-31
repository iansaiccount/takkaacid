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
