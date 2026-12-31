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

/// Feeling Love: a full-rack, 160-bar original interpretation of "I Feel Love"'s C-minor disco pulse.
///
/// Five machines, five banks of sixteen one-bar patterns, a 160-bar linked arrangement (about five minutes at 126 BPM)
/// and song automation — an interpretation in the spirit of the record, not a transcription, and with no external asset.
pub(super) fn song() -> Demo {
    const BPM: f32 = 126.0;

    // ACID — BASS PULSE: a 16th-note C-minor pulse with octave jumps and slides. The two authored lines give the
    // bank its main groove, low/high variants, sparser breakdown readings and fills.
    let bass_main = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (1, Pitch::C, 2, ""),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::DSharp, 2, "s"),
            (4, Pitch::C, 2, "a"),
            (5, Pitch::C, 2, ""),
            (6, Pitch::G, 2, ""),
            (7, Pitch::C, 3, "s"),
            (8, Pitch::C, 2, "a"),
            (9, Pitch::C, 2, ""),
            (10, Pitch::DSharp, 2, "g"),
            (11, Pitch::C, 2, "s"),
            (12, Pitch::G, 2, "a"),
            (13, Pitch::C, 2, ""),
            (14, Pitch::ASharp, 2, ""),
            (15, Pitch::C, 3, "s"),
        ],
    );
    let bass_fill = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 3, ""),
            (3, Pitch::C, 2, "s"),
            (4, Pitch::G, 2, "a"),
            (5, Pitch::C, 2, ""),
            (7, Pitch::DSharp, 2, "s"),
            (8, Pitch::C, 3, "a"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::ASharp, 2, "s"),
            (12, Pitch::G, 2, "a"),
            (13, Pitch::DSharp, 2, ""),
            (14, Pitch::C, 2, ""),
            (15, Pitch::C, 3, "s"),
        ],
    );
    // Two more authored lines for the second set of patterns: a rolling octave figure for verses and builds, and a
    // syncopated dance figure for the drops and final chorus.
    let bass_roll = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (1, Pitch::DSharp, 2, "s"),
            (2, Pitch::C, 2, ""),
            (3, Pitch::G, 2, "s"),
            (4, Pitch::C, 2, "a"),
            (5, Pitch::C, 3, ""),
            (6, Pitch::ASharp, 2, "s"),
            (7, Pitch::G, 2, ""),
            (8, Pitch::C, 2, "a"),
            (9, Pitch::DSharp, 2, "s"),
            (10, Pitch::C, 2, ""),
            (11, Pitch::G, 2, "s"),
            (12, Pitch::C, 2, "a"),
            (13, Pitch::C, 3, ""),
            (14, Pitch::G, 2, ""),
            (15, Pitch::C, 2, "s"),
        ],
    );
    let bass_dance = line(
        Grid::Sixteenth,
        &[
            (0, Pitch::C, 2, "a"),
            (2, Pitch::C, 2, "g"),
            (3, Pitch::G, 2, "s"),
            (4, Pitch::C, 3, "a"),
            (5, Pitch::C, 2, ""),
            (6, Pitch::DSharp, 2, ""),
            (7, Pitch::C, 2, "s"),
            (8, Pitch::G, 2, "a"),
            (9, Pitch::C, 2, ""),
            (10, Pitch::C, 3, "s"),
            (11, Pitch::ASharp, 2, ""),
            (12, Pitch::C, 2, "a"),
            (13, Pitch::G, 2, "g"),
            (14, Pitch::DSharp, 2, "s"),
            (15, Pitch::C, 2, ""),
        ],
    );
    let mut bass_patterns = variations(bass_main, bass_fill).to_vec();
    bass_patterns.extend(variations(bass_roll, bass_dance));

    // DRUMS — DISCO DRUMS: four-on-the-floor kick, clap on two and four, offbeat and open hats, a kick-only break and
    // a turnaround fill. The first eight bars are the demo's drum machine side; the next eight add lifts, rolls, a
    // half-time bridge, a sparse break, a ride groove and the ending crash.
    let groove = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4, 12], &[12]),
            (Drum::ClosedHat, &[2, 6, 10, 14], &[2, 6, 10, 14]),
            (Drum::OpenHat, &[3, 7, 11, 15], &[15]),
        ],
    );
    let intro_drums = without(groove, Drum::Clap);
    let build_drums = also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false);
    let shaker_drums = also(groove, Drum::Shaker, &[1, 5, 9, 13], false);
    let peak_drums = also(
        also(groove, Drum::Shaker, &[1, 3, 5, 7, 9, 11, 13, 15], false),
        Drum::Crash,
        &[0],
        true,
    );
    let kick_only = bar(Grid::Sixteenth, &[(Drum::Kick, &[0, 4, 8, 12], &[0])]);
    let no_closed_hats = without(groove, Drum::ClosedHat);
    let turnaround_drums = bar(
        Grid::Sixteenth,
        &[
            (Drum::Kick, &[0, 4, 8, 12], &[0, 8]),
            (Drum::Clap, &[4], &[]),
            (Drum::Snare, &[12, 13, 14, 15], &[12, 14]),
            (Drum::ClosedHat, &[2, 6, 10], &[2, 6]),
            (Drum::OpenHat, &[11], &[11]),
            (Drum::LowTom, &[13], &[]),
            (Drum::MidTom, &[14], &[]),
            (Drum::HighTom, &[15], &[15]),
        ],
    );
    let build_lift = also(
        also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Shaker,
        &[1, 3, 5, 7, 9, 11, 13, 15],
        false,
    );
    let build_roll = also(
        also(intro_drums, Drum::ClosedHat, &[0, 4, 8, 12], false),
        Drum::Snare,
        &[12, 13, 14, 15],
        false,
    );
    let peak_shaker = also(
        peak_drums,
        Drum::Shaker,
        &[0, 2, 4, 6, 8, 10, 12, 14],
        false,
    );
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
    let sparse_break = bar(
        Grid::Sixteenth,
        &[
            (Drum::Shaker, &[2, 6, 10, 14], &[14]),
            (Drum::Rim, &[4, 12], &[12]),
            (Drum::ClosedHat, &[8], &[]),
        ],
    );
    let ride_groove = also(
        also(groove, Drum::Ride, &[0, 4, 8, 12], false),
        Drum::Shaker,
        &[2, 6, 10, 14],
        false,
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
    let mut drums = vec![
        intro_drums,
        build_drums,
        groove,
        shaker_drums,
        peak_drums,
        kick_only,
        no_closed_hats,
        turnaround_drums,
    ];
    drums.extend([
        build_lift,
        build_roll,
        peak_shaker,
        half_time,
        tom_fill,
        sparse_break,
        ride_groove,
        ending_crash,
    ]);

    // JUNIOR — STRING PAD: held chords over Cm7 | Fm7 | Bb7 | Eb under the 303's C–Eb–G–Bb pulse, with open
    // voicings for the peak and breakdown.
    let string_cm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
    ];
    let string_fm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let string_bb7 = [
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let string_eb = [
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let string_cm7_open = [
        (Pitch::C, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::DSharp, 5),
    ];
    let string_fm7_open = [
        (Pitch::F, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 4),
    ];
    let string_bb7_open = [
        (Pitch::ASharp, 3),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
        (Pitch::D, 5),
    ];
    let string_eb_open = [
        (Pitch::DSharp, 4),
        (Pitch::G, 5),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let string_cm7_high = [
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::G, 5),
        (Pitch::ASharp, 5),
    ];
    let string_fm7_high = [
        (Pitch::F, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
        (Pitch::GSharp, 5),
    ];
    let string_bb7_high = [
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
        (Pitch::F, 5),
        (Pitch::GSharp, 5),
    ];
    let string_eb_high = [
        (Pitch::DSharp, 5),
        (Pitch::G, 5),
        (Pitch::ASharp, 5),
        (Pitch::D, 5),
    ];
    let mut string_patterns = vec![
        held_chord(&string_cm7, 96),
        held_chord(&string_fm7, 96),
        held_chord(&string_bb7, 96),
        held_chord(&string_eb, 96),
        held_chord(&string_cm7_open, 104),
        held_chord(&string_fm7_open, 104),
        held_chord(&string_bb7_open, 104),
        held_chord(&string_eb_open, 104),
    ];
    // High shimmering voicings for the drops and bridge, and two-entry swells whose rest between entries opens the bar.
    string_patterns.extend([
        held_chord(&string_cm7_high, 108),
        held_chord(&string_fm7_high, 108),
        held_chord(&string_bb7_high, 108),
        held_chord(&string_eb_high, 108),
        stab_chords(&string_cm7, &[0, 8], 6, 100),
        stab_chords(&string_fm7, &[0, 8], 6, 100),
        stab_chords(&string_bb7, &[0, 8], 6, 100),
        stab_chords(&string_eb, &[0, 8], 6, 100),
    ]);

    // TEXZY — GLASS ARP: sparse high answering figures (slots 0-3) and full 16th-note arpeggios (slots 4-7)
    // over the same Cm7 | Fm7 | Bb7 | Eb progression.
    let arp_cm7 = [
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
    ];
    let arp_fm7 = [
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
        (Pitch::C, 5),
        (Pitch::DSharp, 5),
    ];
    let arp_bb7 = [
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
        (Pitch::F, 4),
        (Pitch::GSharp, 4),
    ];
    let arp_eb = [
        (Pitch::DSharp, 4),
        (Pitch::G, 4),
        (Pitch::ASharp, 4),
        (Pitch::D, 5),
    ];
    let mut arp_patterns = vec![
        note_bar(&[
            (2, Pitch::G, 5, 2, 92, false),
            (6, Pitch::DSharp, 5, 1, 88, false),
            (10, Pitch::C, 5, 2, 92, false),
            (14, Pitch::ASharp, 5, 1, 96, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 1, 96, true),
            (4, Pitch::C, 5, 2, 90, false),
            (8, Pitch::GSharp, 5, 1, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, false),
        ]),
        note_bar(&[
            (2, Pitch::ASharp, 4, 1, 92, false),
            (7, Pitch::F, 5, 2, 90, false),
            (11, Pitch::D, 5, 1, 90, false),
            (15, Pitch::GSharp, 5, 1, 96, true),
        ]),
        note_bar(&[
            (1, Pitch::G, 5, 2, 92, false),
            (5, Pitch::D, 5, 1, 90, false),
            (9, Pitch::ASharp, 4, 2, 90, false),
            (13, Pitch::DSharp, 5, 1, 94, false),
        ]),
        arp_bar(&arp_cm7, 102),
        arp_bar(&arp_fm7, 102),
        arp_bar(&arp_bb7, 102),
        arp_bar(&arp_eb, 102),
    ];
    // Sparse eighth-note bridge answers (slots 8-11) and full arpeggios in a second contour (slots 12-15).
    const ARP_ORDER_ALT: [usize; 16] = [0, 2, 1, 3, 0, 2, 1, 3, 2, 0, 3, 1, 2, 0, 3, 1];
    arp_patterns.extend([
        note_bar(&[
            (0, Pitch::C, 5, 2, 90, false),
            (4, Pitch::G, 5, 2, 92, false),
            (8, Pitch::DSharp, 5, 2, 88, false),
            (12, Pitch::ASharp, 4, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::F, 5, 2, 90, false),
            (4, Pitch::C, 5, 2, 92, false),
            (8, Pitch::GSharp, 5, 2, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::ASharp, 4, 2, 90, false),
            (4, Pitch::F, 5, 2, 92, false),
            (8, Pitch::D, 5, 2, 88, false),
            (12, Pitch::GSharp, 5, 2, 94, true),
        ]),
        note_bar(&[
            (0, Pitch::D, 5, 2, 90, false),
            (4, Pitch::G, 5, 2, 92, false),
            (8, Pitch::ASharp, 5, 2, 88, false),
            (12, Pitch::DSharp, 5, 2, 94, true),
        ]),
        arp_bar_in_order(&arp_cm7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_fm7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_bb7, 108, &ARP_ORDER_ALT),
        arp_bar_in_order(&arp_eb, 108, &ARP_ORDER_ALT),
    ]);

    // CEAZY — ORGAN STAB: short stabs (slots 0-3) and held pads (slots 4-7) over the same progression.
    let organ_cm7 = [
        (Pitch::C, 3),
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
    ];
    let organ_fm7 = [
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let organ_bb7 = [
        (Pitch::ASharp, 2),
        (Pitch::D, 3),
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
    ];
    let organ_eb = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let organ_cm7_held = [
        (Pitch::C, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::DSharp, 4),
    ];
    let organ_fm7_held = [
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::C, 4),
        (Pitch::DSharp, 4),
    ];
    let organ_bb7_held = [
        (Pitch::ASharp, 2),
        (Pitch::F, 3),
        (Pitch::GSharp, 3),
        (Pitch::D, 4),
    ];
    let organ_eb_held = [
        (Pitch::DSharp, 3),
        (Pitch::G, 3),
        (Pitch::ASharp, 3),
        (Pitch::D, 4),
    ];
    let mut organ_patterns = vec![
        stab_chords(&organ_cm7, &[0, 6, 12], 2, 96),
        stab_chords(&organ_fm7, &[2, 8, 14], 2, 94),
        stab_chords(&organ_bb7, &[0, 4, 10], 2, 96),
        stab_chords(&organ_eb, &[4, 8, 12], 2, 94),
        held_chord(&organ_cm7_held, 102),
        held_chord(&organ_fm7_held, 102),
        held_chord(&organ_bb7_held, 102),
        held_chord(&organ_eb_held, 102),
    ];
    // Bouncing one-cell stabs (slots 8-11) for the choruses and bridge, and two-entry held swells (slots 12-15).
    organ_patterns.extend([
        stab_chords(&organ_cm7, &[2, 6, 10, 14], 1, 98),
        stab_chords(&organ_fm7, &[1, 5, 9, 13], 1, 98),
        stab_chords(&organ_bb7, &[3, 7, 11, 15], 1, 98),
        stab_chords(&organ_eb, &[0, 4, 8, 12], 1, 98),
        stab_chords(&organ_cm7_held, &[0, 8], 6, 100),
        stab_chords(&organ_fm7_held, &[0, 8], 6, 100),
        stab_chords(&organ_bb7_held, &[0, 8], 6, 100),
        stab_chords(&organ_eb_held, &[0, 8], 6, 100),
    ]);

    let eighth = position_of(Division::Eighth, &Division::ALL);

    // Devices, in timeline lane order. The bass gets a subtle shaper, the drums a compressor insert, the strings and
    // organ light chorus inserts with reverb sends, and the arp an eighth-note delay send plus both rack sends.
    let mut bass_device = saved_device(
        1,
        DeviceKind::Acid,
        "BASS PULSE",
        bank_of(&bass_patterns),
        0.82,
    );
    bass_device.knobs = patches::patch([patches::SAW, 0.5, 0.38, 0.58, 0.66, 0.42, 0.55, 0.82]);
    bass_device.mix = strip_mix(
        effect_slot(
            EffectKind::Drive,
            Routing::Insert,
            [0.28, 0.75, 0.10],
            [false, false],
        ),
        0.30,
        [0.14, 0.0],
    );
    bass_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Decay,
            },
            &[(0, 0.34), (24, 0.50), (48, 0.66), (72, 0.44), (90, 0.38)],
        )],
    }];

    let mut drum_device = saved_device(2, DeviceKind::Drums, "DISCO DRUMS", bank_of(&drums), 0.78);
    drum_device.kit = Some("909".to_string());
    drum_device.mix = strip_mix(
        effect_slot(
            EffectKind::Compressor,
            Routing::Insert,
            [0.55, 0.55, 0.45],
            [true, false],
        ),
        1.0,
        [0.05, 0.0],
    );
    drum_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 10,
        envelopes: vec![clip_envelope(
            AutomationTarget::Pan { device: 2 },
            &[(0, 0.50), (32, 0.55), (72, 0.45), (95, 0.50)],
        )],
    }];

    let mut pad_device = saved_device(
        3,
        DeviceKind::Junior,
        "STRING PAD",
        bank_of(&string_patterns),
        0.58,
    );
    pad_device.junior.patch = Some("STRING PAD".to_string());
    pad_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.30, 0.55, 0.65],
            [false, false],
        ),
        0.65,
        [0.55, 0.0],
    );
    pad_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.44), (32, 0.72), (60, 0.52), (90, 0.78)],
        )],
    }];

    let mut arp_device = saved_device(
        4,
        DeviceKind::Texzy,
        "GLASS ARP",
        bank_of(&arp_patterns),
        0.48,
    );
    arp_device.texzy.patch = Some("GLASS BELL".to_string());
    // GLASS BELL is ALGO 6 (stored index 5); keep the saved override in step with the patch.
    arp_device.texzy.algo = 5;
    arp_device.mix = strip_mix(
        effect_slot(
            EffectKind::Delay,
            Routing::Send,
            [eighth, 0.45, 0.60],
            [false, false],
        ),
        0.35,
        [0.25, 0.20],
    );
    arp_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 0,
        envelopes: vec![clip_envelope(
            AutomationTarget::Knob {
                device: 4,
                knob: Knob::EnvMod,
            },
            &[(0, 0.30), (32, 0.52), (64, 0.38), (90, 0.66)],
        )],
    }];

    let mut organ_device = saved_device(
        5,
        DeviceKind::Ceazy,
        "ORGAN STAB",
        bank_of(&organ_patterns),
        0.52,
    );
    organ_device.ceazy.patch = Some("ORGAN CHORD".to_string());
    organ_device.mix = strip_mix(
        effect_slot(
            EffectKind::Chorus,
            Routing::Insert,
            [0.25, 0.35, 0.70],
            [false, false],
        ),
        0.45,
        [0.30, 0.0],
    );
    organ_device.clip_automation = vec![SavedClipEnvelopes {
        slot: 8,
        envelopes: vec![clip_envelope(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 2,
            },
            &[(0, 0.46), (32, 0.72), (64, 0.54), (90, 0.80)],
        )],
    }];

    // The 160-bar form, section by section. Bars are 0-based: Intro 0-7, Verse 1 8-23, Build 1 24-31, Chorus 1
    // 32-47, Verse 2 48-63, Breakdown 1 64-71 (drums kick-only), Build 2 72-79, Chorus 2 / Drop 1 80-95, Breakdown 2 /
    // Bridge 96-103, Instrumental bridge 104-119, Final build 120-135, Final chorus / Drop 2 136-151, Outro / Ending
    // 152-159. Each lane's slots are indexes into its own sixteen-pattern bank.
    let bass_form = form(&[
        // Intro
        (Some(1), 4),
        (Some(0), 4),
        // Verse 1
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        (Some(0), 3),
        (Some(4), 1),
        // Build 1
        (Some(0), 2),
        (Some(8), 2),
        (Some(10), 2),
        (Some(12), 2),
        // Chorus 1
        (Some(2), 4),
        (Some(6), 4),
        (Some(2), 4),
        (Some(6), 4),
        // Verse 2
        (Some(8), 3),
        (Some(4), 1),
        (Some(8), 3),
        (Some(6), 1),
        (Some(12), 3),
        (Some(4), 1),
        (Some(12), 3),
        (Some(6), 1),
        // Breakdown 1
        (Some(3), 8),
        // Build 2
        (Some(8), 2),
        (Some(10), 2),
        (Some(12), 2),
        (Some(14), 2),
        // Chorus 2 / Drop 1
        (Some(14), 4),
        (Some(12), 4),
        (Some(6), 4),
        (Some(14), 4),
        // Breakdown 2 / Bridge
        (Some(9), 4),
        (Some(15), 4),
        // Instrumental bridge
        (Some(11), 4),
        (Some(8), 4),
        (Some(12), 4),
        (Some(13), 4),
        // Final build
        (Some(0), 4),
        (Some(8), 4),
        (Some(12), 4),
        (Some(14), 4),
        // Final chorus / Drop 2
        (Some(14), 4),
        (Some(6), 4),
        (Some(14), 4),
        (Some(2), 4),
        // Outro / Ending
        (Some(0), 2),
        (Some(1), 2),
        (Some(5), 2),
        (Some(7), 1),
        (Some(3), 1),
    ]);
    let drum_form = form(&[
        // Intro
        (Some(0), 4),
        (Some(1), 4),
        // Verse 1
        (Some(2), 6),
        (Some(6), 2),
        (Some(3), 4),
        (Some(2), 4),
        // Build 1
        (Some(1), 2),
        (Some(8), 2),
        (Some(3), 2),
        (Some(9), 2),
        // Chorus 1
        (Some(4), 8),
        (Some(10), 4),
        (Some(4), 2),
        (Some(12), 1),
        (Some(7), 1),
        // Verse 2
        (Some(14), 4),
        (Some(12), 4),
        (Some(3), 4),
        (Some(14), 2),
        (Some(7), 2),
        // Breakdown 1
        (Some(5), 8),
        // Build 2
        (Some(1), 2),
        (Some(8), 2),
        (Some(9), 2),
        (Some(12), 2),
        // Chorus 2 / Drop 1
        (Some(10), 8),
        (Some(4), 6),
        (Some(12), 1),
        (Some(7), 1),
        // Breakdown 2 / Bridge
        (Some(13), 8),
        // Instrumental bridge
        (Some(11), 4),
        (Some(2), 4),
        (Some(12), 4),
        (Some(3), 4),
        // Final build
        (Some(1), 4),
        (Some(8), 4),
        (Some(9), 4),
        (Some(12), 4),
        // Final chorus / Drop 2
        (Some(10), 4),
        (Some(4), 4),
        (Some(10), 4),
        (Some(12), 4),
        // Outro / Ending
        (Some(2), 2),
        (Some(3), 3),
        (Some(12), 1),
        (Some(7), 1),
        (Some(15), 1),
    ]);
    let mut string_segments: Vec<(Option<usize>, usize)> = vec![(None, 8)];
    string_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    string_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 1
    string_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 2 second half
    string_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 1
    string_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Build 2
    string_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus 2
    string_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    string_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Instrumental bridge
    string_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Final build
    string_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final chorus first half
    string_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Final chorus second half
    string_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(4), 1),
        (Some(5), 1),
        (Some(0), 2),
    ]); // Outro / Ending
    let string_form = form(&string_segments);
    let mut arp_segments: Vec<(Option<usize>, usize)> = Vec::new();
    arp_segments.extend([(Some(0), 4), (Some(1), 4)]); // Intro
    arp_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 1 answers
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 1 arps
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus 1 first half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus 1 second half
    arp_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Verse 2 second half
    arp_segments.extend([(Some(0), 2), (Some(1), 2), (Some(2), 2), (Some(3), 2)]); // Breakdown 1
    arp_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Build 2
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Chorus 2 first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Chorus 2 second half
    arp_segments.extend([(Some(8), 2), (Some(9), 2), (Some(10), 2), (Some(11), 2)]); // Breakdown 2
    arp_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Bridge first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Bridge second half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final build first half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final build second half
    arp_segments.extend(cycle(&[12, 13, 14, 15], 2)); // Final chorus first half
    arp_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Final chorus second half
    arp_segments.extend([
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 1),
        (Some(3), 1),
        (Some(0), 1),
        (Some(1), 1),
        (Some(0), 2),
    ]); // Outro / Ending
    let arp_form = form(&arp_segments);
    let mut organ_segments: Vec<(Option<usize>, usize)> = vec![(None, 8)];
    organ_segments.extend(cycle(&[0, 1, 2, 3], 4)); // Verse 1
    organ_segments.extend(cycle(&[4, 5, 6, 7], 2)); // Build 1
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Chorus 1
    organ_segments.extend(cycle(&[0, 1, 2, 3], 2)); // Verse 2 first half
    organ_segments.extend(cycle(&[8, 9, 10, 11], 2)); // Verse 2 second half
    organ_segments.extend([(Some(4), 2), (Some(5), 2), (Some(6), 2), (Some(7), 2)]); // Breakdown 1
    organ_segments.extend([(Some(8), 2), (Some(9), 2), (Some(10), 2), (Some(11), 2)]); // Build 2
    organ_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Chorus 2
    organ_segments.extend([(Some(12), 2), (Some(13), 2), (Some(14), 2), (Some(15), 2)]); // Breakdown 2
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Instrumental bridge
    organ_segments.extend(cycle(&[4, 5, 6, 7], 4)); // Final build
    organ_segments.extend(cycle(&[8, 9, 10, 11], 4)); // Final chorus
    organ_segments.extend([
        (Some(8), 1),
        (Some(9), 1),
        (Some(10), 1),
        (Some(11), 1),
        (Some(12), 1),
        (Some(13), 1),
        (Some(4), 2),
    ]); // Outro / Ending
    let organ_form = form(&organ_segments);

    let mut arrangement = Arrangement::default();
    place_form(&mut arrangement, 1, &bass_form);
    place_form(&mut arrangement, 2, &drum_form);
    place_form(&mut arrangement, 3, &string_form);
    place_form(&mut arrangement, 4, &arp_form);
    place_form(&mut arrangement, 5, &organ_form);

    // Song automation, in absolute ticks: 96 per bar and 160 bars = 15360. Every lane spans the whole song. The
    // master is a gentle trim (0.80..=0.95, within 1.5 dB), the bass filter and drive carry the low-end arc, and the
    // strings, arp, organ and drums breathe through chorus depth, delay feedback, sends and the rack reverb/delay.
    let t = |bar: u32| bar * TICKS_PER_BAR;
    arrangement.rack_automation.extend([
        lane(
            AutomationTarget::Master,
            &[
                (t(0), 0.84),
                (t(8), 0.88),
                (t(16), 0.91),
                (t(24), 0.86),
                (t(28), 0.91),
                (t(32), 0.95),
                (t(40), 0.95),
                (t(48), 0.91),
                (t(56), 0.93),
                (t(60), 0.90),
                (t(64), 0.80),
                (t(68), 0.82),
                (t(72), 0.85),
                (t(76), 0.91),
                (t(80), 0.95),
                (t(88), 0.95),
                (t(92), 0.93),
                (t(96), 0.82),
                (t(104), 0.88),
                (t(112), 0.91),
                (t(120), 0.87),
                (t(128), 0.92),
                (t(132), 0.94),
                (t(136), 0.95),
                (t(144), 0.94),
                (t(148), 0.92),
                (t(152), 0.90),
                (t(156), 0.86),
                (t(160), 0.80),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            &[
                (t(0), 0.44),
                (t(8), 0.50),
                (t(16), 0.56),
                (t(24), 0.52),
                (t(28), 0.62),
                (t(32), 0.68),
                (t(40), 0.70),
                (t(46), 0.68),
                (t(47), 0.74),
                (t(48), 0.58),
                (t(56), 0.56),
                (t(60), 0.62),
                (t(64), 0.68),
                (t(72), 0.64),
                (t(76), 0.70),
                (t(80), 0.72),
                (t(88), 0.72),
                (t(94), 0.70),
                (t(95), 0.76),
                (t(96), 0.70),
                (t(104), 0.62),
                (t(112), 0.66),
                (t(120), 0.62),
                (t(128), 0.68),
                (t(136), 0.74),
                (t(144), 0.72),
                (t(150), 0.72),
                (t(151), 0.78),
                (t(152), 0.66),
                (t(156), 0.58),
                (t(160), 0.42),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            &[
                (t(0), 0.52),
                (t(16), 0.48),
                (t(32), 0.42),
                (t(47), 0.28),
                (t(48), 0.44),
                (t(64), 0.34),
                (t(72), 0.42),
                (t(80), 0.38),
                (t(95), 0.26),
                (t(96), 0.36),
                (t(112), 0.42),
                (t(120), 0.44),
                (t(136), 0.38),
                (t(151), 0.26),
                (t(152), 0.40),
                (t(156), 0.46),
                (t(160), 0.54),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 0, knob: 2 },
            &[
                (t(0), 0.10),
                (t(32), 0.14),
                (t(64), 0.22),
                (t(80), 0.16),
                (t(96), 0.26),
                (t(136), 0.18),
                (t(151), 0.28),
                (t(160), 0.10),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
            &[
                (t(0), 0.26),
                (t(8), 0.30),
                (t(16), 0.34),
                (t(24), 0.32),
                (t(28), 0.44),
                (t(32), 0.52),
                (t(40), 0.54),
                (t(46), 0.52),
                (t(47), 0.62),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(64), 0.30),
                (t(72), 0.36),
                (t(76), 0.48),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.58),
                (t(95), 0.68),
                (t(96), 0.34),
                (t(104), 0.40),
                (t(112), 0.50),
                (t(120), 0.46),
                (t(128), 0.56),
                (t(136), 0.64),
                (t(144), 0.60),
                (t(150), 0.60),
                (t(151), 0.72),
                (t(152), 0.42),
                (t(156), 0.32),
                (t(160), 0.24),
            ],
        ),
        lane(
            AutomationTarget::RackEffectKnob { slot: 1, knob: 2 },
            &[
                (t(0), 0.46),
                (t(16), 0.54),
                (t(32), 0.62),
                (t(48), 0.50),
                (t(64), 0.44),
                (t(80), 0.66),
                (t(96), 0.46),
                (t(112), 0.60),
                (t(136), 0.70),
                (t(152), 0.54),
                (t(160), 0.46),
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
                (t(4), 0.38),
                (t(8), 0.50),
                (t(16), 0.58),
                (t(24), 0.54),
                (t(28), 0.72),
                (t(32), 0.86),
                (t(40), 0.90),
                (t(44), 0.88),
                (t(46), 0.82),
                (t(48), 0.64),
                (t(56), 0.68),
                (t(64), 0.44),
                (t(72), 0.48),
                (t(76), 0.72),
                (t(80), 0.90),
                (t(88), 0.93),
                (t(94), 0.88),
                (t(96), 0.42),
                (t(104), 0.52),
                (t(112), 0.66),
                (t(120), 0.58),
                (t(128), 0.80),
                (t(132), 0.92),
                (t(136), 0.96),
                (t(144), 0.94),
                (t(152), 0.70),
                (t(156), 0.48),
                (t(160), 0.26),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::Resonance,
            },
            &[
                (t(0), 0.20),
                (t(8), 0.28),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.34),
                (t(56), 0.36),
                (t(64), 0.20),
                (t(72), 0.24),
                (t(76), 0.40),
                (t(80), 0.52),
                (t(88), 0.56),
                (t(96), 0.22),
                (t(104), 0.30),
                (t(112), 0.38),
                (t(120), 0.32),
                (t(126), 0.44),
                (t(132), 0.52),
                (t(136), 0.56),
                (t(144), 0.52),
                (t(152), 0.38),
                (t(156), 0.26),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::Knob {
                device: 1,
                knob: Knob::EnvMod,
            },
            &[
                (t(0), 0.38),
                (t(8), 0.46),
                (t(16), 0.52),
                (t(24), 0.48),
                (t(28), 0.60),
                (t(32), 0.68),
                (t(40), 0.72),
                (t(48), 0.52),
                (t(56), 0.56),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(76), 0.58),
                (t(80), 0.70),
                (t(88), 0.74),
                (t(96), 0.36),
                (t(104), 0.46),
                (t(112), 0.58),
                (t(120), 0.52),
                (t(128), 0.66),
                (t(136), 0.76),
                (t(144), 0.72),
                (t(152), 0.56),
                (t(156), 0.42),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 1,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.52),
                (t(8), 0.58),
                (t(16), 0.66),
                (t(24), 0.60),
                (t(28), 0.70),
                (t(32), 0.80),
                (t(40), 0.84),
                (t(48), 0.68),
                (t(56), 0.72),
                (t(64), 0.46),
                (t(72), 0.52),
                (t(76), 0.68),
                (t(80), 0.82),
                (t(88), 0.86),
                (t(96), 0.48),
                (t(104), 0.58),
                (t(112), 0.70),
                (t(120), 0.64),
                (t(128), 0.76),
                (t(136), 0.86),
                (t(144), 0.82),
                (t(152), 0.68),
                (t(156), 0.56),
                (t(160), 0.48),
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
                (t(64), 0.18),
                (t(80), 0.40),
                (t(96), 0.20),
                (t(112), 0.30),
                (t(136), 0.42),
                (t(152), 0.28),
                (t(160), 0.20),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(2).automation.extend([
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            &[
                (t(0), 0.42),
                (t(8), 0.48),
                (t(24), 0.44),
                (t(28), 0.52),
                (t(32), 0.56),
                (t(40), 0.58),
                (t(46), 0.64),
                (t(48), 0.52),
                (t(64), 0.38),
                (t(72), 0.44),
                (t(76), 0.54),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.66),
                (t(96), 0.40),
                (t(104), 0.48),
                (t(120), 0.46),
                (t(128), 0.54),
                (t(136), 0.60),
                (t(148), 0.64),
                (t(152), 0.54),
                (t(156), 0.40),
                (t(160), 0.38),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.36),
                (t(8), 0.42),
                (t(16), 0.46),
                (t(24), 0.42),
                (t(28), 0.50),
                (t(32), 0.54),
                (t(46), 0.60),
                (t(48), 0.48),
                (t(64), 0.32),
                (t(72), 0.40),
                (t(76), 0.50),
                (t(80), 0.56),
                (t(94), 0.62),
                (t(96), 0.34),
                (t(104), 0.44),
                (t(120), 0.42),
                (t(128), 0.52),
                (t(136), 0.58),
                (t(148), 0.62),
                (t(152), 0.50),
                (t(156), 0.38),
                (t(160), 0.34),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            &[
                (t(0), 0.06),
                (t(8), 0.10),
                (t(16), 0.14),
                (t(24), 0.12),
                (t(28), 0.20),
                (t(32), 0.24),
                (t(40), 0.26),
                (t(44), 0.30),
                (t(47), 0.52),
                (t(48), 0.24),
                (t(56), 0.22),
                (t(64), 0.50),
                (t(68), 0.46),
                (t(72), 0.28),
                (t(76), 0.34),
                (t(80), 0.28),
                (t(88), 0.32),
                (t(92), 0.34),
                (t(95), 0.55),
                (t(96), 0.55),
                (t(102), 0.44),
                (t(104), 0.28),
                (t(112), 0.30),
                (t(120), 0.26),
                (t(128), 0.36),
                (t(136), 0.32),
                (t(143), 0.38),
                (t(151), 0.62),
                (t(152), 0.44),
                (t(156), 0.32),
                (t(159), 0.50),
                (t(160), 0.30),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 2, slot: 1 },
            &[
                (t(0), 0.04),
                (t(16), 0.10),
                (t(32), 0.16),
                (t(46), 0.22),
                (t(47), 0.38),
                (t(48), 0.16),
                (t(64), 0.18),
                (t(72), 0.20),
                (t(80), 0.22),
                (t(94), 0.28),
                (t(95), 0.42),
                (t(96), 0.20),
                (t(112), 0.24),
                (t(136), 0.24),
                (t(150), 0.30),
                (t(151), 0.44),
                (t(152), 0.22),
                (t(160), 0.10),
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
                (t(0), 0.24),
                (t(8), 0.32),
                (t(16), 0.40),
                (t(24), 0.32),
                (t(28), 0.46),
                (t(32), 0.56),
                (t(40), 0.60),
                (t(48), 0.44),
                (t(56), 0.48),
                (t(64), 0.26),
                (t(72), 0.34),
                (t(76), 0.50),
                (t(80), 0.62),
                (t(88), 0.64),
                (t(96), 0.28),
                (t(104), 0.40),
                (t(112), 0.52),
                (t(120), 0.44),
                (t(128), 0.58),
                (t(136), 0.66),
                (t(144), 0.62),
                (t(152), 0.52),
                (t(156), 0.36),
                (t(160), 0.24),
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
                (t(16), 0.26),
                (t(32), 0.34),
                (t(48), 0.26),
                (t(64), 0.16),
                (t(80), 0.38),
                (t(96), 0.18),
                (t(112), 0.30),
                (t(136), 0.40),
                (t(152), 0.26),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            &[
                (t(0), 0.24),
                (t(8), 0.36),
                (t(16), 0.48),
                (t(24), 0.42),
                (t(28), 0.60),
                (t(32), 0.70),
                (t(40), 0.74),
                (t(46), 0.74),
                (t(47), 0.78),
                (t(48), 0.54),
                (t(56), 0.52),
                (t(60), 0.60),
                (t(64), 0.62),
                (t(72), 0.56),
                (t(76), 0.68),
                (t(80), 0.74),
                (t(88), 0.76),
                (t(94), 0.74),
                (t(95), 0.78),
                (t(96), 0.64),
                (t(104), 0.58),
                (t(112), 0.68),
                (t(120), 0.62),
                (t(128), 0.72),
                (t(136), 0.78),
                (t(144), 0.76),
                (t(150), 0.74),
                (t(151), 0.78),
                (t(152), 0.68),
                (t(156), 0.54),
                (t(160), 0.26),
            ],
        ),
    ]);
    arrangement.track_mut_or_insert(4).automation.extend([
        lane(
            AutomationTarget::Send { device: 4, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.48),
                (t(32), 0.58),
                (t(40), 0.62),
                (t(48), 0.38),
                (t(56), 0.42),
                (t(64), 0.34),
                (t(72), 0.38),
                (t(76), 0.56),
                (t(80), 0.68),
                (t(88), 0.70),
                (t(94), 0.66),
                (t(95), 0.74),
                (t(96), 0.46),
                (t(104), 0.42),
                (t(112), 0.56),
                (t(120), 0.50),
                (t(128), 0.64),
                (t(136), 0.72),
                (t(144), 0.68),
                (t(152), 0.50),
                (t(156), 0.34),
                (t(160), 0.18),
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
                (t(8), 0.28),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.46),
                (t(32), 0.52),
                (t(40), 0.56),
                (t(48), 0.36),
                (t(56), 0.40),
                (t(64), 0.26),
                (t(72), 0.32),
                (t(76), 0.48),
                (t(80), 0.58),
                (t(88), 0.60),
                (t(94), 0.56),
                (t(95), 0.66),
                (t(96), 0.32),
                (t(104), 0.36),
                (t(112), 0.48),
                (t(120), 0.42),
                (t(128), 0.54),
                (t(136), 0.62),
                (t(144), 0.58),
                (t(152), 0.42),
                (t(156), 0.30),
                (t(160), 0.22),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            &[
                (t(0), 0.46),
                (t(16), 0.58),
                (t(32), 0.68),
                (t(48), 0.52),
                (t(64), 0.44),
                (t(80), 0.72),
                (t(96), 0.48),
                (t(112), 0.64),
                (t(136), 0.76),
                (t(152), 0.56),
                (t(160), 0.46),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            &[
                (t(0), 0.16),
                (t(8), 0.22),
                (t(16), 0.28),
                (t(24), 0.26),
                (t(28), 0.36),
                (t(32), 0.44),
                (t(40), 0.48),
                (t(46), 0.56),
                (t(47), 0.72),
                (t(48), 0.34),
                (t(56), 0.36),
                (t(64), 0.40),
                (t(72), 0.34),
                (t(76), 0.48),
                (t(80), 0.56),
                (t(88), 0.60),
                (t(94), 0.62),
                (t(95), 0.76),
                (t(96), 0.42),
                (t(104), 0.38),
                (t(112), 0.50),
                (t(120), 0.46),
                (t(128), 0.58),
                (t(136), 0.66),
                (t(144), 0.64),
                (t(150), 0.66),
                (t(151), 0.78),
                (t(152), 0.50),
                (t(156), 0.34),
                (t(160), 0.18),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            &[
                (t(0), 0.12),
                (t(8), 0.16),
                (t(16), 0.22),
                (t(24), 0.22),
                (t(28), 0.30),
                (t(32), 0.38),
                (t(40), 0.42),
                (t(46), 0.48),
                (t(47), 0.62),
                (t(48), 0.28),
                (t(56), 0.30),
                (t(64), 0.32),
                (t(72), 0.28),
                (t(76), 0.40),
                (t(80), 0.48),
                (t(88), 0.52),
                (t(94), 0.54),
                (t(95), 0.68),
                (t(96), 0.34),
                (t(104), 0.32),
                (t(112), 0.44),
                (t(120), 0.40),
                (t(128), 0.50),
                (t(136), 0.58),
                (t(144), 0.56),
                (t(150), 0.58),
                (t(151), 0.70),
                (t(152), 0.44),
                (t(156), 0.30),
                (t(160), 0.14),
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
                (t(0), 0.20),
                (t(8), 0.26),
                (t(16), 0.34),
                (t(24), 0.30),
                (t(28), 0.42),
                (t(32), 0.50),
                (t(40), 0.54),
                (t(48), 0.38),
                (t(56), 0.40),
                (t(64), 0.22),
                (t(72), 0.28),
                (t(76), 0.44),
                (t(80), 0.52),
                (t(88), 0.56),
                (t(96), 0.24),
                (t(104), 0.36),
                (t(112), 0.48),
                (t(120), 0.42),
                (t(128), 0.54),
                (t(136), 0.60),
                (t(144), 0.58),
                (t(152), 0.46),
                (t(156), 0.32),
                (t(160), 0.20),
            ],
        ),
        lane(
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 0,
            },
            &[
                (t(0), 0.16),
                (t(16), 0.24),
                (t(32), 0.32),
                (t(48), 0.24),
                (t(64), 0.14),
                (t(80), 0.36),
                (t(96), 0.16),
                (t(112), 0.28),
                (t(136), 0.38),
                (t(152), 0.24),
                (t(160), 0.16),
            ],
        ),
        lane(
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
            &[
                (t(0), 0.22),
                (t(8), 0.30),
                (t(16), 0.38),
                (t(24), 0.34),
                (t(28), 0.48),
                (t(32), 0.56),
                (t(40), 0.60),
                (t(46), 0.62),
                (t(47), 0.74),
                (t(48), 0.42),
                (t(56), 0.44),
                (t(64), 0.48),
                (t(72), 0.46),
                (t(76), 0.58),
                (t(80), 0.64),
                (t(88), 0.68),
                (t(94), 0.66),
                (t(95), 0.76),
                (t(96), 0.50),
                (t(104), 0.44),
                (t(112), 0.58),
                (t(120), 0.52),
                (t(128), 0.64),
                (t(136), 0.72),
                (t(144), 0.70),
                (t(150), 0.70),
                (t(151), 0.78),
                (t(152), 0.58),
                (t(156), 0.42),
                (t(160), 0.22),
            ],
        ),
    ]);

    let global = GlobalMix {
        master: 0.85,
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
        eq_high: 0.54,
    };

    let mut state = SavedState {
        version: SAVE_VERSION,
        bpm: BPM,
        devices: vec![
            bass_device,
            drum_device,
            pad_device,
            arp_device,
            organ_device,
        ],
        global,
        arrangement,
        ..SavedState::default()
    };
    crate::persist::sanitize(&mut state);
    Demo {
        name: "Feeling Love",
        state,
    }
}
