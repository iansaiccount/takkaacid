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
    fn feeling_love_is_a_five_machine_full_length_song() {
        let demo = &songs()[7];
        assert_eq!(demo.name, "Feeling Love");
        assert_eq!(demo.state.bpm, 126.0);
        assert_eq!(demo.state.arrangement.end_bar(), 160);
        let seconds = 160.0 * 4.0 * 60.0 / demo.state.bpm;
        assert!(
            (seconds - 304.8).abs() < 0.2,
            "160 bars at 126 BPM is about 5:05, not {seconds:.1} s"
        );
        assert_eq!(
            demo.state.arrangement.tracks.len(),
            5,
            "one lane for each of the five machines"
        );
        let expected = [
            (DeviceKind::Acid, "BASS PULSE", None),
            (DeviceKind::Drums, "DISCO DRUMS", Some("909")),
            (DeviceKind::Junior, "STRING PAD", None),
            (DeviceKind::Texzy, "GLASS ARP", None),
            (DeviceKind::Ceazy, "ORGAN STAB", None),
        ];
        assert_eq!(demo.state.devices.len(), expected.len());
        for (index, (device, (kind, name, kit))) in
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
    fn feeling_love_banks_are_sixteen_distinct_audible_patterns_each() {
        let demo = &songs()[7];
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
    fn feeling_love_arrangement_uses_linked_audible_bank_slots() {
        let demo = &songs()[7];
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
                    panic!("Feeling Love uses linked bank placements");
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
            "every bar of the 160-bar form must have a placement sounding"
        );

        // Breakdown 1 is the drums' kick-only bar: no other voice is struck on bars 64-71.
        for bar in 64..72 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the first breakdown");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| {
                    Drum::ALL
                        .iter()
                        .all(|drum| *drum == Drum::Kick || !step.is_hit(*drum))
                }),
                "bar {bar} of the first breakdown has a drum voice besides the kick"
            );
            assert!(pattern.iter().any(|step| step.is_hit(Drum::Kick)));
        }

        // Breakdown 2 drops the kick entirely, while the Chorus 2 drop has all five lanes and the full kit.
        for bar in 96..104 {
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the second breakdown sparsely");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().all(|step| !step.is_hit(Drum::Kick)),
                "bar {bar} of the second breakdown still has a kick"
            );
            assert!(
                pattern.iter().any(|step| struck(step) > 0),
                "bar {bar} of the second breakdown is silent"
            );
        }
        for bar in 80..96 {
            for device in 1..=5 {
                assert!(
                    demo.state.arrangement.placement_at(device, bar).is_some(),
                    "lane {device} drops out of bar {bar} of the drop"
                );
            }
            let (_, placement) = demo
                .state
                .arrangement
                .placement_at(2, bar)
                .expect("drums cover the drop");
            let ClipRef::Bank(id) = placement.clip else {
                panic!("linked placement");
            };
            let pattern = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
            assert!(
                pattern.iter().any(|step| {
                    Drum::ALL
                        .iter()
                        .any(|drum| *drum != Drum::Kick && step.is_hit(*drum))
                }),
                "bar {bar} of the drop has only a kick"
            );
        }

        // The final bar holds a C-minor-7 chord in the string pad and ends on the crash drum groove.
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(3, 159)
            .expect("strings hold the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let strings = *demo.state.devices[2].bank.get(PatternBank::index_of(id));
        let notes: Vec<&Note> = strings.notes().collect();
        assert!(!notes.is_empty(), "the final string chord is empty");
        assert!(
            notes
                .iter()
                .all(|note| note.start == 0 && note.length == 16),
            "the final string chord is not held across the bar"
        );
        assert!(
            notes.iter().all(|note| matches!(
                note.pitch,
                Pitch::C | Pitch::DSharp | Pitch::G | Pitch::ASharp
            )),
            "the final string chord is not C minor 7"
        );
        let (_, placement) = demo
            .state
            .arrangement
            .placement_at(2, 159)
            .expect("drums close the final bar");
        let ClipRef::Bank(id) = placement.clip else {
            panic!("linked placement");
        };
        let drums = *demo.state.devices[1].bank.get(PatternBank::index_of(id));
        assert!(
            drums.iter().any(|step| step.is_hit(Drum::Crash)),
            "the final bar has no crash"
        );
    }

    #[test]
    fn feeling_love_harmonic_lanes_agree_every_bar() {
        let demo = &songs()[7];
        let chord_set = |pitches: &[Pitch]| {
            pitches
                .iter()
                .fold(0u16, |set, pitch| set | (1u16 << (pitch.semitones() % 12)))
        };
        let cm7 = chord_set(&[Pitch::C, Pitch::DSharp, Pitch::G, Pitch::ASharp]);
        let fm7 = chord_set(&[Pitch::F, Pitch::GSharp, Pitch::C, Pitch::DSharp]);
        let bb7 = chord_set(&[Pitch::ASharp, Pitch::D, Pitch::F, Pitch::GSharp]);
        let eb = chord_set(&[Pitch::DSharp, Pitch::G, Pitch::ASharp, Pitch::D]);
        let placed = |device: usize, bar: u32| -> Option<u16> {
            let (_, placement) = demo.state.arrangement.placement_at(device, bar)?;
            let ClipRef::Bank(id) = placement.clip else {
                panic!("Feeling Love uses linked bank placements");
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
        for bar in 0..160u32 {
            let (Some(strings), Some(arp), Some(organ)) =
                (placed(3, bar), placed(4, bar), placed(5, bar))
            else {
                continue;
            };
            assert_eq!(
                strings, arp,
                "bar {bar}: strings and arp disagree on the chord"
            );
            assert_eq!(
                strings, organ,
                "bar {bar}: strings and organ disagree on the chord"
            );
            if !seen.contains(&strings) {
                seen.push(strings);
            }
        }
        seen.sort_unstable();
        let mut expected = vec![cm7, fm7, bb7, eb];
        expected.sort_unstable();
        assert_eq!(
            seen, expected,
            "the harmonic lanes must cycle through Cm7, Fm7, Bb7 and Eb"
        );
        for bar in 158..160 {
            for device in [3, 4, 5] {
                assert_eq!(
                    placed(device, bar),
                    Some(cm7),
                    "device {device} bar {bar} must resolve to Cm7"
                );
            }
        }
    }

    #[test]
    fn feeling_love_automation_and_clip_envelopes_are_valid() {
        let demo = &songs()[7];
        let end_tick = 160 * TICKS_PER_BAR;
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
            "Feeling Love's master trim moved outside 0.78..=0.96 / range <= 0.16"
        );
        for target in [
            AutomationTarget::RackEffectKnob { slot: 0, knob: 0 },
            AutomationTarget::RackEffectKnob { slot: 0, knob: 1 },
            AutomationTarget::RackEffectKnob { slot: 1, knob: 1 },
        ] {
            assert!(
                demo.state
                    .arrangement
                    .rack_automation
                    .iter()
                    .any(|lane| lane.target == target),
                "Feeling Love is missing rack lane {target:?}"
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
            AutomationTarget::EffectKnob {
                device: 2,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 2, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 3,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 3, slot: 0 },
            AutomationTarget::Send { device: 4, slot: 0 },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::EffectKnob {
                device: 4,
                slot: 0,
                knob: 2,
            },
            AutomationTarget::GlobalSend { device: 4, slot: 0 },
            AutomationTarget::GlobalSend { device: 4, slot: 1 },
            AutomationTarget::EffectKnob {
                device: 5,
                slot: 0,
                knob: 1,
            },
            AutomationTarget::GlobalSend { device: 5, slot: 0 },
        ] {
            assert!(
                targets.contains(&target),
                "Feeling Love is missing lane {target:?}"
            );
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
        assert!(envelope_count >= 5, "Feeling Love has clip envelopes");
    }

    #[test]
    fn feeling_love_effects_are_on_and_fed() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let drive = &devices[0].mix;
        assert_eq!(drive.slots[0].effect(), EffectKind::Drive);
        assert_eq!(Routing::from_index(drive.slots[0].routing), Routing::Insert);
        assert!(drive.slots[0].on && drive.sends[0] > 0.0);
        let drums = &devices[1].mix;
        assert_eq!(drums.slots[0].effect(), EffectKind::Compressor);
        assert_eq!(Routing::from_index(drums.slots[0].routing), Routing::Insert);
        assert!(drums.slots[0].on && drums.sends[0] > 0.0);
        let strings = &devices[2].mix;
        assert_eq!(strings.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(
            Routing::from_index(strings.slots[0].routing),
            Routing::Insert
        );
        assert!(strings.slots[0].on && strings.sends[0] > 0.0 && strings.global_sends[0] > 0.0);
        let arp = &devices[3].mix;
        assert_eq!(arp.slots[0].effect(), EffectKind::Delay);
        assert_eq!(Routing::from_index(arp.slots[0].routing), Routing::Send);
        assert!(arp.slots[0].on && arp.sends[0] > 0.0);
        assert!(arp.global_sends[0] > 0.0 && arp.global_sends[1] > 0.0);
        let organ = &devices[4].mix;
        assert_eq!(organ.slots[0].effect(), EffectKind::Chorus);
        assert_eq!(Routing::from_index(organ.slots[0].routing), Routing::Insert);
        assert!(organ.slots[0].on && organ.sends[0] > 0.0 && organ.global_sends[0] > 0.0);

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
    fn feeling_love_patch_names_resolve_in_the_built_in_banks() {
        let demo = &songs()[7];
        let devices = &demo.state.devices;
        let pad = devices[2].junior.patch.as_deref().expect("a Junior patch");
        assert!(crate::junior_banks::has_voice(
            &crate::junior_banks::JuniorVoice {
                bank: devices[2].junior.bank.clone(),
                name: pad.to_string(),
            },
            &[],
        ));
        let arp = devices[3].texzy.patch.as_deref().expect("a Texzy patch");
        assert!(crate::texzy_banks::has_voice(
            &crate::texzy_banks::TexzyVoice {
                bank: devices[3].texzy.bank.clone(),
                name: arp.to_string(),
            },
            &[],
        ));
        let organ = devices[4].ceazy.patch.as_deref().expect("a Ceazy patch");
        assert!(crate::ceazy_banks::has_voice(
            &crate::ceazy_banks::CeazyVoice {
                bank: devices[4].ceazy.bank.clone(),
                name: organ.to_string(),
            },
            &[],
        ));
        assert!(crate::kits::is_factory("909"));
        assert!(crate::kits::factory_kit("909", 48_000.0).is_some());
    }
}
