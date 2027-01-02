//! Every demo is a full-rack arranged song, rendered through the one path the ear check uses.
//!
//! The ear check is a listening judgement and this file is the part of it that is not: a demo that renders silently, clips
//! at the master ceiling or leaves a bar empty is a fault no taste can excuse. The render comes from `demo_render`, the
//! same path `cargo run --release -p acid-app --example earcheck-demos` writes the WAVs from, so these numbers are the
//! ones a player hears.

use acid_app::arrangement::{ClipRef, Placement, TICKS_PER_BAR};
use acid_app::automation::{self, AutomationLane, AutomationTarget, Curve};
use acid_app::demo;
use acid_app::demo_render;
use acid_app::device::{DeviceKind, Rack};
use acid_app::persist;
use acid_app::song::PlaybackSource;
use acid_core::bank::PatternBank;
use acid_core::drums::Drum;
use acid_core::pattern::{Grid, PATTERN_SLOTS, Pattern, Step};

/// Bars in the synthetic full-song fixture; a real demo supplies its own arrangement.
const FULL_SONG_BARS: u32 = 4;
/// The fixture's tempo, in the middle of the panel's range.
const FULL_SONG_BPM: f32 = 126.0;

/// A one-bar drum groove on the sixteenth grid, with a kick on every beat and a snare on two and four.
fn drum_bar() -> Pattern {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for at in [0, 4, 8, 12] {
        steps[at].hit(Drum::Kick, at == 0);
    }
    for at in [4, 12] {
        steps[at].hit(Drum::Snare, false);
    }
    for at in [2, 6, 10, 14] {
        steps[at].hit(Drum::ClosedHat, false);
    }
    Pattern::from_steps_in(Grid::Sixteenth, steps)
}

/// A synthetic multi-device full-song document: an acid, a drum machine naming the factory `909` kit and a Junior,
/// arranged over four bars. This exercises the full-song seam without adding Feeling Love early.
fn synthetic_full_song() -> demo::Demo {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.rename(0, "BASS");
    rack.add(DeviceKind::Drums).expect("the drum machine fits");
    rack.add(DeviceKind::Junior).expect("the Junior fits");
    rack.set_tempo_bpm(FULL_SONG_BPM);
    rack.rename(1, "DISCO DRUMS");
    rack.rename(2, "STRING PAD");

    let mut drums = PatternBank::new_empty();
    drums.replace(0, drum_bar());
    let drum_device = rack.device_mut_at(1).expect("the drum machine");
    drum_device.load_bank(drums);
    let kit = acid_app::kits::factory_kit("909", demo_render::SAMPLE_RATE)
        .expect("the factory 909 kit decodes");
    drum_device.state.adopt_kit(kit);

    let arrangement = rack.arrangement_mut();
    for device in [1, 2, 3] {
        arrangement
            .track_mut_or_insert(device)
            .placements
            .push(Placement {
                start_bar: 0,
                bars: FULL_SONG_BARS,
                clip: ClipRef::Bank(PatternBank::id_of(0)),
            });
    }
    arrangement.tidy();

    let mut state = persist::rack_to_saved(&rack);
    state.bpm = FULL_SONG_BPM;
    state.arrangement = rack.arrangement().clone();
    demo::Demo {
        name: "Synthetic full song",
        state,
    }
}

/// A synthetic full-song document with only a CHOPPER naming the factory `dnb-174` break and playing the whole
/// break in order over four bars.
fn synthetic_chopper_song() -> demo::Demo {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.add(DeviceKind::Chopper).expect("the CHOPPER fits");
    rack.remove(0).expect("the default acid leaves");
    rack.rename(0, "ATMOS BREAKS");
    rack.set_tempo_bpm(FULL_SONG_BPM);

    let mut bank = PatternBank::new_empty();
    bank.replace(0, acid_core::chopper::play_in_order(Grid::Sixteenth));
    let chopper = rack.device_mut_at(0).expect("the CHOPPER");
    chopper.load_bank(bank);
    chopper
        .state
        .set_want_chopper_break(Some("dnb-174".to_string()));

    let number = rack.devices()[0].number;
    rack.arrangement_mut()
        .track_mut_or_insert(number)
        .placements
        .push(Placement {
            start_bar: 0,
            bars: FULL_SONG_BARS,
            clip: ClipRef::Bank(PatternBank::id_of(0)),
        });
    rack.arrangement_mut().tidy();

    let mut state = persist::rack_to_saved(&rack);
    state.bpm = FULL_SONG_BPM;
    state.arrangement = rack.arrangement().clone();
    assert_eq!(
        state.devices[0].chopper.break_name.as_deref(),
        Some("dnb-174"),
        "the synthetic chopper names its factory break"
    );
    demo::Demo {
        name: "Synthetic chopper song",
        state,
    }
}

#[test]
fn a_full_song_loaded_from_its_demo_restores_devices_and_arrangement() {
    let demo = synthetic_full_song();
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "the fixture is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.replace_from_saved(&demo.state);

    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![DeviceKind::Acid, DeviceKind::Drums, DeviceKind::Junior],
        "the whole rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(names, vec!["BASS", "DISCO DRUMS", "STRING PAD"]);
    assert_eq!(rack.tempo_bpm(), FULL_SONG_BPM);
    assert_eq!(rack.selected(), 0);
    assert_eq!(rack.arrangement().end_bar(), FULL_SONG_BARS);
    assert_eq!(rack.arrangement().tracks.len(), 3);
    for device in [1, 2, 3] {
        assert_eq!(
            rack.arrangement().clip_ref_at(device, 0),
            Some(ClipRef::Bank(PatternBank::id_of(0))),
            "device {device} keeps its linked placement"
        );
    }
    assert_eq!(*rack.devices()[1].bank.get(0), drum_bar());
}

#[test]
fn slow_acid_loads_as_a_five_machine_acid_song() {
    let demo = demo::songs()
        .into_iter()
        .next()
        .expect("Slow Acid is the first demo");
    assert_eq!(demo.name, "Slow Acid");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Slow Acid is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 118.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Acid,
            DeviceKind::Junior,
            DeviceKind::Corgy,
            DeviceKind::Drums,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "SLOW ACID",
            "ACID ECHO",
            "AMBIENT PAD",
            "ELECTRIC KEYS",
            "SLOW DRUMS",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 128);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(8).is_empty(),
        "the first acid clip envelope came back"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(4).is_empty(),
        "the echo acid clip envelope came back"
    );
    assert!(
        !rack.devices()[2].clip_envelopes(4).is_empty(),
        "the pad clip envelope came back"
    );
    assert!(
        !rack.devices()[3].clip_envelopes(8).is_empty(),
        "the keys clip envelope came back"
    );
    assert!(
        !rack.devices()[4].clip_envelopes(10).is_empty(),
        "the drums clip envelope came back"
    );
}

#[test]
fn slow_acid_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Slow Acid")
        .expect("Slow Acid is the first demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Slow Acid is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 128, "Slow Acid is a 128-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 260.3).abs() < 1.0,
        "Slow Acid renders {:.1} s, not about 4:20",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 128);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 128,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Slow Acid is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 128, "Slow Acid's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn hard_techno_loads_as_a_six_machine_techno_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(1)
        .expect("Hard Techno Acid is the second demo");
    assert_eq!(demo.name, "Hard Techno Acid");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Hard Techno Acid is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 142.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Acid,
            DeviceKind::Drums,
            DeviceKind::Ceazy,
            DeviceKind::Junior,
            DeviceKind::Texzy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "HARD ACID",
            "ACID SCREAM",
            "TECHNO DRUMS",
            "DARK ORGAN",
            "DARK PAD",
            "SUB BASS",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 128);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(8).is_empty(),
        "the hard acid clip envelope came back"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(8).is_empty(),
        "the acid scream clip envelope came back"
    );
    assert!(
        !rack.devices()[2].clip_envelopes(10).is_empty(),
        "the drums clip envelope came back"
    );
    assert!(
        !rack.devices()[3].clip_envelopes(2).is_empty(),
        "the organ clip envelope came back"
    );
    assert!(
        !rack.devices()[4].clip_envelopes(2).is_empty(),
        "the pad clip envelope came back"
    );
    assert!(
        !rack.devices()[5].clip_envelopes(0).is_empty(),
        "the sub bass clip envelope came back"
    );
}

#[test]
fn hard_techno_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Hard Techno Acid")
        .expect("Hard Techno Acid is the second demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Hard Techno Acid is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 128, "Hard Techno Acid is a 128-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 216.3).abs() < 1.0,
        "Hard Techno Acid renders {:.1} s, not about 3:36",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 128);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 128,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Hard Techno Acid is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 128,
        "Hard Techno Acid's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn blues_loads_as_a_six_machine_blues_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(2)
        .expect("Blues is the third demo");
    assert_eq!(demo.name, "Blues");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Blues is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 92.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Fm,
            DeviceKind::Fm,
            DeviceKind::Corgy,
            DeviceKind::Drums,
            DeviceKind::Ceazy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "BLUES LEAD",
            "HARMONICA",
            "GUITAR",
            "UPRIGHT BASS",
            "BLUES DRUMS",
            "BLUES ORGAN",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 96);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(8).is_empty(),
        "the acid clip envelope came back"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(8).is_empty(),
        "the harmonica clip envelope came back"
    );
    assert!(
        !rack.devices()[2].clip_envelopes(8).is_empty(),
        "the guitar clip envelope came back"
    );
    assert!(
        !rack.devices()[3].clip_envelopes(0).is_empty(),
        "the bass clip envelope came back"
    );
    assert!(
        !rack.devices()[4].clip_envelopes(0).is_empty(),
        "the drums clip envelope came back"
    );
    assert!(
        !rack.devices()[5].clip_envelopes(0).is_empty(),
        "the organ clip envelope came back"
    );
}

#[test]
fn blues_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Blues")
        .expect("Blues is the third demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Blues is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 96, "Blues is a 96-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 250.4).abs() < 1.0,
        "Blues renders {:.1} s, not about 4:10",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 96);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 96,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Blues is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 96, "Blues's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn rock_loads_as_a_six_machine_rock_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(3)
        .expect("Rock is the fourth demo");
    assert_eq!(demo.name, "Rock");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Rock is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 126.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Fm,
            DeviceKind::Fm,
            DeviceKind::Drums,
            DeviceKind::Junior,
            DeviceKind::Corgy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "ROCK BASS",
            "RHYTHM GUITAR",
            "LEAD GUITAR",
            "ROCK DRUMS",
            "ROCK ORGAN",
            "ROCK KEYS",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 136);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (device, what) in [
        (0usize, "the acid clip envelope"),
        (1, "the rhythm guitar clip envelope"),
        (2, "the lead guitar clip envelope"),
        (3, "the drums clip envelope"),
        (4, "the organ clip envelope"),
        (5, "the keys clip envelope"),
    ] {
        assert!(
            !rack.devices()[device].clip_envelopes(0).is_empty(),
            "{what} came back"
        );
    }
}

#[test]
fn rock_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Rock")
        .expect("Rock is the fourth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Rock is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 136, "Rock is a 136-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 259.1).abs() < 1.0,
        "Rock renders {:.1} s, not about 4:19",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 136);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 136,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Rock is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 136, "Rock's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn funk_loads_as_a_six_machine_funk_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(4)
        .expect("Funk is the fifth demo");
    assert_eq!(demo.name, "Funk");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Funk is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 104.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Corgy,
            DeviceKind::Drums,
            DeviceKind::Ceazy,
            DeviceKind::Corgy,
            DeviceKind::Corgy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "FUNK ACID",
            "FUNK BASS",
            "FUNK DRUMS",
            "CLAVINET",
            "RHODES",
            "HORNS",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 112);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (device, what) in [
        (0usize, "the acid clip envelope"),
        (1, "the bass clip envelope"),
        (2, "the drums clip envelope"),
        (3, "the clavinet clip envelope"),
        (4, "the Rhodes clip envelope"),
        (5, "the horns clip envelope"),
    ] {
        assert!(
            !rack.devices()[device].clip_envelopes(0).is_empty(),
            "{what} came back"
        );
    }
}

#[test]
fn funk_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Funk")
        .expect("Funk is the fifth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Funk is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 112, "Funk is a 112-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 258.5).abs() < 1.0,
        "Funk renders {:.1} s, not about 4:18",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 112);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 112,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Funk is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 112, "Funk's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn acid_jazz_loads_as_a_six_machine_jazz_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(5)
        .expect("Acid Jazz is the sixth demo");
    assert_eq!(demo.name, "Acid Jazz");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Acid Jazz is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 140.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Corgy,
            DeviceKind::Corgy,
            DeviceKind::Corgy,
            DeviceKind::Drums,
            DeviceKind::Corgy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "JAZZ ACID",
            "JAZZ PIANO",
            "TENOR SAX",
            "JAZZ BASS",
            "JAZZ DRUMS",
            "VIBES",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 112);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (device, what) in [
        (0usize, "the acid clip envelope"),
        (1, "the piano clip envelope"),
        (2, "the sax clip envelope"),
        (3, "the bass clip envelope"),
        (4, "the drums clip envelope"),
        (5, "the vibes clip envelope"),
    ] {
        assert!(
            !rack.devices()[device].clip_envelopes(0).is_empty(),
            "{what} came back"
        );
    }
}

#[test]
fn acid_jazz_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Acid Jazz")
        .expect("Acid Jazz is the sixth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Acid Jazz is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 112, "Acid Jazz is a 112-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 192.0).abs() < 1.0,
        "Acid Jazz renders {:.1} s, not about 3:12",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 112);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 112,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Acid Jazz is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 112, "Acid Jazz's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn fast_acid_loads_as_a_six_machine_trance_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(6)
        .expect("Fast Acid is the seventh demo");
    assert_eq!(demo.name, "Fast Acid");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Fast Acid is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 152.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Acid,
            DeviceKind::Drums,
            DeviceKind::Texzy,
            DeviceKind::Junior,
            DeviceKind::Ceazy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "FAST ACID",
            "FAST COUNTER",
            "FAST DRUMS",
            "TRANCE STABS",
            "TRANCE PAD",
            "TRANCE ORGAN",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 160);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (device, slot, what) in [
        (0usize, 8usize, "the first acid clip envelope"),
        (1, 8, "the counter acid clip envelope"),
        (2, 0, "the drums clip envelope"),
        (3, 0, "the stabs clip envelope"),
        (4, 0, "the pad clip envelope"),
        (5, 0, "the organ clip envelope"),
    ] {
        assert!(
            !rack.devices()[device].clip_envelopes(slot).is_empty(),
            "{what} came back"
        );
    }
}

#[test]
fn fast_acid_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Fast Acid")
        .expect("Fast Acid is the seventh demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Fast Acid is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 160, "Fast Acid is a 160-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 252.6).abs() < 1.0,
        "Fast Acid renders {:.1} s, not about 4:13",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 160);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 160,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Fast Acid is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 160, "Fast Acid's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn feeling_love_loads_as_a_five_machine_full_length_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(7)
        .expect("Feeling Love is the eighth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Feeling Love is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 126.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Acid,
            DeviceKind::Drums,
            DeviceKind::Junior,
            DeviceKind::Texzy,
            DeviceKind::Ceazy,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "BASS PULSE",
            "DISCO DRUMS",
            "STRING PAD",
            "GLASS ARP",
            "ORGAN STAB",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 160);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(0).is_empty(),
        "the bass clip envelope came back"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(10).is_empty(),
        "the drum clip envelope came back"
    );
}

#[test]
fn feeling_love_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Feeling Love")
        .expect("Feeling Love is the eighth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Feeling Love is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 160, "Feeling Love is a 160-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 304.8).abs() < 1.0,
        "Feeling Love renders {:.1} s, not about 5:05",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 160);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 160,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Feeling Love is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 160,
        "Feeling Love's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn stay_loads_as_a_five_machine_funk_soul_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(8)
        .expect("Stay is the ninth demo");
    assert_eq!(demo.name, "Stay");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Stay is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 104.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Junior,
            DeviceKind::Drums,
            DeviceKind::Ceazy,
            DeviceKind::Corgy,
            DeviceKind::Texzy,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "FUNK BASS",
            "FUNKY DRUMS",
            "CLAVINET",
            "RHODES",
            "HORN SECTION",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 96);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(2).is_empty(),
        "the drum clip envelope came back"
    );
    assert!(
        !rack.devices()[3].clip_envelopes(1).is_empty(),
        "the Rhodes clip envelope came back"
    );
}

#[test]
fn stay_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Stay")
        .expect("Stay is the ninth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Stay is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 96, "Stay is a 96-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 221.5).abs() < 1.0,
        "Stay renders {:.1} s, not about 3:42",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 96);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 96,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Stay is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 96, "Stay's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn bookem_loads_as_a_five_machine_atmospheric_dnb_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(9)
        .expect("Bookem is the tenth demo");
    assert_eq!(demo.name, "Bookem");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Bookem is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 174.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Chopper,
            DeviceKind::Texzy,
            DeviceKind::Junior,
            DeviceKind::Corgy,
            DeviceKind::Ceazy,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["ATMOS BREAKS", "DEEP BASS", "ATMOS PAD", "RHODES", "LEAD"]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 160);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(0).is_empty(),
        "the chopper clip envelope came back"
    );
    assert!(
        !rack.devices()[2].clip_envelopes(0).is_empty(),
        "the pad clip envelope came back"
    );
    assert!(
        !rack.devices()[4].clip_envelopes(4).is_empty(),
        "the lead clip envelope came back"
    );
    assert_eq!(
        rack.devices()[0].state.want_chopper_break().as_deref(),
        Some("dnb-174"),
        "the chopper asks for its factory break on load"
    );
}

#[test]
fn bookem_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Bookem")
        .expect("Bookem is the tenth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Bookem is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 160, "Bookem is a 160-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 220.7).abs() < 1.0,
        "Bookem renders {:.1} s, not about 3:41",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 160);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 160,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Bookem is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 160, "Bookem's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn tabla_trance_loads_as_a_six_machine_indian_fusion_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(10)
        .expect("Tabla Trance is the eleventh demo");
    assert_eq!(demo.name, "Tabla Trance");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Tabla Trance is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 132.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Corgy,
            DeviceKind::Corgy,
            DeviceKind::Corgy,
            DeviceKind::Corgy,
            DeviceKind::Texzy,
            DeviceKind::Chopper,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "TABLA BAY",
            "TABLA DAY",
            "SITAR",
            "TANPURA",
            "SUB BASS",
            "INDIAN BREAKS",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 128);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(0).is_empty(),
        "the bayan clip envelope came back"
    );
    assert!(
        !rack.devices()[2].clip_envelopes(12).is_empty(),
        "the sitar clip envelope came back"
    );
    assert!(
        !rack.devices()[5].clip_envelopes(0).is_empty(),
        "the chopper clip envelope came back"
    );
    assert_eq!(
        rack.devices()[5].state.want_chopper_break().as_deref(),
        Some("indian-slope"),
        "the chopper asks for its factory break on load"
    );
}

#[test]
fn tabla_trance_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Tabla Trance")
        .expect("Tabla Trance is the eleventh demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Tabla Trance is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 128, "Tabla Trance is a 128-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 232.7).abs() < 1.0,
        "Tabla Trance renders {:.1} s, not about 3:53",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 128);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 128,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Tabla Trance is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 128,
        "Tabla Trance's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn italo_rave_loads_as_a_six_machine_italo_house_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(11)
        .expect("Italo Rave is the twelfth demo");
    assert_eq!(demo.name, "Italo Rave");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Italo Rave is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 130.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Drums,
            DeviceKind::Corgy,
            DeviceKind::Texzy,
            DeviceKind::Junior,
            DeviceKind::Ceazy,
            DeviceKind::Ceazy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "RAVE DRUMS",
            "RAVE PIANO",
            "ITALO BASS",
            "ITALO STRINGS",
            "RAVE ORGAN",
            "ITALO LEAD",
        ]
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 128);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    assert!(
        !rack.devices()[0].clip_envelopes(0).is_empty(),
        "the drums clip envelope came back"
    );
    assert!(
        !rack.devices()[1].clip_envelopes(0).is_empty(),
        "the piano clip envelope came back"
    );
    assert!(
        !rack.devices()[4].clip_envelopes(8).is_empty(),
        "the organ clip envelope came back"
    );
    assert!(
        !rack.devices()[5].clip_envelopes(0).is_empty(),
        "the lead clip envelope came back"
    );
}

#[test]
fn italo_rave_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Italo Rave")
        .expect("Italo Rave is the twelfth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Italo Rave is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 128, "Italo Rave is a 128-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 236.3).abs() < 1.0,
        "Italo Rave renders {:.1} s, not about 3:56",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 128);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 128,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Italo Rave is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 128,
        "Italo Rave's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn canon_in_d_loads_as_a_five_machine_classical_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(12)
        .expect("Canon in D is the thirteenth demo");
    assert_eq!(demo.name, "Canon in D");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Canon in D is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 72.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Corgy,
            DeviceKind::Junior,
            DeviceKind::Corgy,
            DeviceKind::Texzy,
            DeviceKind::Sampler,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["SOLO PIANO", "VIOLINS", "STRINGS", "HORNS", "CELLO"]
    );
    assert_eq!(
        rack.devices()[4].state.want_patch().as_deref(),
        Some("BASS FINGER"),
        "the cello's sampler patch came back"
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 64);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (index, part) in ["piano", "violins", "strings", "horns", "cello"]
        .iter()
        .enumerate()
    {
        assert!(
            !rack.devices()[index].clip_envelopes(8).is_empty(),
            "the {part} clip envelope came back"
        );
    }
}

#[test]
fn canon_in_d_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Canon in D")
        .expect("Canon in D is the thirteenth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Canon in D is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 64, "Canon in D is a 64-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 213.3).abs() < 1.0,
        "Canon in D renders {:.1} s, not about 3:33",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 64);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 64,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Canon in D is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(occupied, 64, "Canon in D's form places a clip in every bar");
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn bristol_rain_loads_as_a_five_machine_trip_hop_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(13)
        .expect("Bristol Rain is the fourteenth demo");
    assert_eq!(demo.name, "Bristol Rain");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Bristol Rain is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 84.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Chopper,
            DeviceKind::Texzy,
            DeviceKind::Corgy,
            DeviceKind::Junior,
            DeviceKind::Ceazy,
        ],
        "the whole five-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "DUSTY BREAKS",
            "DARK BASS",
            "TRIP KEYS",
            "DARK STRINGS",
            "EERIE LEAD",
        ]
    );
    assert_eq!(
        rack.devices()[0].state.want_chopper_break().as_deref(),
        Some("boom-bap-86"),
        "the CHOPPER break came back"
    );
    assert_eq!(
        rack.devices()[1]
            .state
            .want_texzy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("LATE BASS"),
        "the TEXZY patch came back"
    );
    assert_eq!(
        rack.devices()[2]
            .state
            .want_corgy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("TRIP KEYS"),
        "the CORGY patch came back"
    );
    assert_eq!(
        rack.devices()[3]
            .state
            .want_junior_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("DARK CHOIR"),
        "the JUNIOR patch came back"
    );
    assert_eq!(
        rack.devices()[4]
            .state
            .want_ceazy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("FLUTE LEAD"),
        "the CEAZY patch came back"
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        5,
        "five timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 96);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (index, part) in ["chopper", "bass", "keys", "strings", "lead"]
        .iter()
        .enumerate()
    {
        assert!(
            !rack.devices()[index].clip_envelopes(8).is_empty(),
            "the {part} clip envelope came back"
        );
    }
}

#[test]
fn bristol_rain_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Bristol Rain")
        .expect("Bristol Rain is the fourteenth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Bristol Rain is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 96, "Bristol Rain is a 96-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 274.3).abs() < 1.0,
        "Bristol Rain renders {:.1} s, not about 4:34",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 96);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 96,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Bristol Rain is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 96,
        "Bristol Rain's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn velvet_soul_loads_as_a_six_machine_smooth_soul_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(14)
        .expect("Velvet Soul is the fifteenth demo");
    assert_eq!(demo.name, "Velvet Soul");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Velvet Soul is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 105.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Drums,
            DeviceKind::Junior,
            DeviceKind::Corgy,
            DeviceKind::Junior,
            DeviceKind::Ceazy,
            DeviceKind::Texzy,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "SOUL DRUMS",
            "SOUL BASS",
            "SOUL KEYS",
            "SOUL STRINGS",
            "CLAVINET",
            "HORNS",
        ]
    );
    assert_eq!(
        persist::wanted_kits(&demo.state),
        vec![(0, "Acoustic".to_string())],
        "the Drums device asks for its Acoustic kit on load"
    );
    assert_eq!(
        rack.devices()[1]
            .state
            .want_junior_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("FUNK BASS"),
        "the bass JUNIOR patch came back"
    );
    assert_eq!(
        rack.devices()[2]
            .state
            .want_corgy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("SOUL KEYS"),
        "the CORGY patch came back"
    );
    assert_eq!(
        rack.devices()[3]
            .state
            .want_junior_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("SILK STRINGS"),
        "the strings JUNIOR patch came back"
    );
    assert_eq!(
        rack.devices()[4]
            .state
            .want_ceazy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("CLAV KEYS"),
        "the CEAZY patch came back"
    );
    assert_eq!(
        rack.devices()[5]
            .state
            .want_texzy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("HORN FM"),
        "the TEXZY patch came back"
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 96);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (index, part) in ["drums", "bass", "keys", "strings", "clavinet", "horns"]
        .iter()
        .enumerate()
    {
        assert!(
            !rack.devices()[index].clip_envelopes(8).is_empty(),
            "the {part} clip envelope came back"
        );
    }
}

#[test]
fn velvet_soul_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Velvet Soul")
        .expect("Velvet Soul is the fifteenth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Velvet Soul is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 96, "Velvet Soul is a 96-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 219.4).abs() < 1.0,
        "Velvet Soul renders {:.1} s, not about 3:39",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 96);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 96,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Velvet Soul is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 96,
        "Velvet Soul's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn made_to_love_loads_as_a_six_machine_motown_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(15)
        .expect("Made to Love is the sixteenth demo");
    assert_eq!(demo.name, "Made to Love");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Made to Love is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 124.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Drums,
            DeviceKind::Junior,
            DeviceKind::Corgy,
            DeviceKind::Ceazy,
            DeviceKind::Texzy,
            DeviceKind::Junior,
        ],
        "the whole six-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "MOTOWN DRUMS",
            "MOTOWN BASS",
            "MOTOWN",
            "MOTOWN CLAV",
            "MOTOWN HORNS",
            "MOTOWN STRINGS",
        ]
    );
    assert_eq!(
        persist::wanted_kits(&demo.state),
        vec![(0, "Acoustic".to_string())],
        "the Drums device asks for its Acoustic kit on load"
    );
    assert_eq!(
        rack.devices()[1]
            .state
            .want_junior_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("PUNCH BASS"),
        "the bass JUNIOR patch came back"
    );
    assert_eq!(
        rack.devices()[2]
            .state
            .want_corgy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("MOTOWN"),
        "the CORGY patch came back"
    );
    assert_eq!(
        rack.devices()[3]
            .state
            .want_ceazy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("CLAV KEYS"),
        "the clavinet CEAZY patch came back"
    );
    assert_eq!(
        rack.devices()[4]
            .state
            .want_texzy_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("HORN FM"),
        "the horns TEXZY patch came back"
    );
    assert_eq!(
        rack.devices()[5]
            .state
            .want_junior_patch()
            .map(|voice| voice.name)
            .as_deref(),
        Some("SILK STRINGS"),
        "the strings JUNIOR patch came back"
    );
    assert_eq!(
        rack.arrangement().tracks.len(),
        6,
        "six timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 112);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (index, part) in ["drums", "bass", "piano", "clavinet", "horns", "strings"]
        .iter()
        .enumerate()
    {
        assert!(
            !rack.devices()[index].clip_envelopes(8).is_empty(),
            "the {part} clip envelope came back"
        );
    }
}

#[test]
fn made_to_love_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .find(|demo| demo.name == "Made to Love")
        .expect("Made to Love is the sixteenth demo");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Made to Love is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 112, "Made to Love is a 112-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 216.8).abs() < 1.0,
        "Made to Love renders {:.1} s, not about 3:37",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 112);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 112,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Made to Love is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 112,
        "Made to Love's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn a_demo_with_a_tempo_lane_renders_its_curved_length() {
    let mut demo = synthetic_full_song();
    let manual_bpm = demo.state.bpm;
    let bars = demo.state.arrangement.end_bar();
    let end_tick = u64::from(bars) * u64::from(TICKS_PER_BAR);
    let mut lane = AutomationLane::new(AutomationTarget::Tempo);
    automation::set_point(
        &mut lane.points,
        0,
        automation::tempo_to_lane(120.0),
        Curve::Linear,
    );
    automation::set_point(
        &mut lane.points,
        end_tick as u32,
        automation::tempo_to_lane(240.0),
        Curve::Linear,
    );
    demo.state.arrangement.rack_automation.push(lane);
    let rendered = demo_render::render_song(&demo);

    assert_eq!(rendered.per_pattern.len(), bars as usize);
    let expected_seconds = automation::seconds_at_tick(
        end_tick,
        demo.state.arrangement.rack_automation.last(),
        manual_bpm,
    );
    let expected_samples = expected_seconds * demo_render::SAMPLE_RATE;
    let got = rendered.samples.len() as f32;
    assert!(
        (got - expected_samples).abs() <= demo_render::BLOCK as f32,
        "the curved render is {got} samples, expected {expected_samples} within a block"
    );
    let linear_samples = (demo_render::bar_samples(manual_bpm) * bars as usize) as f32;
    assert!(
        got < linear_samples,
        "the tempo lane shortens the take from the manual tempo's {linear_samples} samples"
    );
    for (bar, levels) in rendered.per_pattern.iter().enumerate() {
        assert!(
            levels.rms > demo_render::AUDIBLE_RMS,
            "bar {} of the tempo-laned take is silent (rms {:.5})",
            bar + 1,
            levels.rms
        );
    }
}

#[test]
fn a_full_song_demo_renders_every_arranged_bar_audibly() {
    let demo = synthetic_full_song();
    assert!(!demo.state.arrangement.tracks.is_empty());
    let bars = demo.state.arrangement.end_bar() as usize;
    let rendered = demo_render::render_song(&demo);

    assert_eq!(rendered.per_pattern.len(), bars);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * bars,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    for (bar, levels) in rendered.per_pattern.iter().enumerate() {
        assert!(
            levels.rms > demo_render::AUDIBLE_RMS,
            "bar {} of the arranged take is silent (rms {:.5})",
            bar,
            levels.rms
        );
    }
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}

#[test]
fn every_full_song_corgy_and_ceazy_device_seeds_the_resolved_preset_amp_env() {
    let mut corgy_checked = 0;
    let mut ceazy_checked = 0;
    for demo in demo::songs() {
        let mut rack = Rack::from_saved(&persist::SavedState::default());
        demo.load_into(&mut rack);
        for device in rack.devices() {
            match device.kind() {
                DeviceKind::Corgy => {
                    acid_app::corgy_banks::fill_if_silent_with(&device.state, &[]);
                    let patch = device.state.corgy_patch().expect("CORGY patch resolves");
                    assert_eq!(
                        device.state.amp_env(),
                        patch.amp_env().clamped(),
                        "{}'s CORGY {} did not seed the resolved preset's amp env",
                        demo.name,
                        device.name
                    );
                    corgy_checked += 1;
                }
                DeviceKind::Ceazy => {
                    acid_app::ceazy_banks::fill_if_silent_with(&device.state, &[]);
                    let patch = device.state.ceazy_patch().expect("CEAZY patch resolves");
                    assert_eq!(
                        device.state.amp_env(),
                        patch.amp_env().clamped(),
                        "{}'s CEAZY {} did not seed the resolved preset's amp env",
                        demo.name,
                        device.name
                    );
                    ceazy_checked += 1;
                }
                DeviceKind::Acid
                | DeviceKind::Drums
                | DeviceKind::Sampler
                | DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => {}
            }
        }
    }
    assert!(
        corgy_checked > 0,
        "at least one full-song CORGY was checked"
    );
    assert!(
        ceazy_checked > 0,
        "at least one full-song CEAZY was checked"
    );
}

#[test]
fn a_full_song_with_a_chopper_renders_its_factory_break_audibly() {
    let demo = synthetic_chopper_song();
    assert!(!demo.state.arrangement.tracks.is_empty());
    let rendered = demo_render::render_song(&demo);

    assert_eq!(rendered.per_pattern.len(), FULL_SONG_BARS as usize);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * FULL_SONG_BARS as usize,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    for (bar, levels) in rendered.per_pattern.iter().enumerate() {
        assert!(
            levels.rms > demo_render::AUDIBLE_RMS,
            "bar {} of the chopper take is silent (rms {:.5})",
            bar + 1,
            levels.rms
        );
    }
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "a CHOPPER song with a factory break is audible"
    );
}

#[test]
fn xote_da_lua_loads_as_a_seven_machine_forro_song() {
    let demo = demo::songs()
        .into_iter()
        .nth(16)
        .expect("Xote da Lua is the seventeenth demo");
    assert_eq!(demo.name, "Xote da Lua");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Xote da Lua is a full song"
    );

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    demo.load_into(&mut rack);

    assert_eq!(rack.tempo_bpm(), 92.0);
    assert_eq!(
        rack.song_runtime().source(),
        PlaybackSource::Song,
        "loading the full-song demo selects the timeline source"
    );
    let kinds: Vec<DeviceKind> = rack.devices().iter().map(|device| device.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            DeviceKind::Drums,
            DeviceKind::PolySampler,
            DeviceKind::PolySampler,
            DeviceKind::PolySampler,
            DeviceKind::PolySampler,
            DeviceKind::PolySampler,
            DeviceKind::PolySampler,
        ],
        "the whole seven-machine rack came back"
    );
    let names: Vec<&str> = rack
        .devices()
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "FORRO TRIO",
            "BAIXO",
            "VIOLAO",
            "VIOLINO",
            "SANFONA",
            "CORO",
            "CAVAQUINHO",
        ]
    );
    assert_eq!(
        persist::wanted_kits(&demo.state),
        vec![(0, "Forro".to_string())],
        "the Drums device asks for its Forro kit on load"
    );
    let patches = [
        (1usize, "BAIXO", "forro"),
        (2, "VIOLAO", "forro"),
        (3, "SOLO VIOLIN", "orchestral"),
        (4, "SANFONA", "forro"),
        (5, "CORO", "forro"),
        (6, "CAVAQUINHO", "forro"),
    ];
    for (device, expected, bank) in patches {
        assert_eq!(
            rack.devices()[device].state.want_patch().as_deref(),
            Some(expected),
            "device {device} sampler patch came back"
        );
        assert_eq!(
            acid_app::sampler_banks::bank_of(expected),
            Some(bank),
            "device {device} patch lives in its factory bank"
        );
    }
    assert_eq!(
        rack.arrangement().tracks.len(),
        7,
        "seven timeline lanes came back"
    );
    assert_eq!(rack.arrangement().end_bar(), 80);
    assert!(
        !rack.arrangement().rack_automation.is_empty(),
        "rack automation came back"
    );
    assert!(
        rack.arrangement()
            .tracks
            .iter()
            .all(|track| !track.automation.is_empty()),
        "every device lane keeps its automation"
    );
    for (device, what) in [
        (0usize, "the drums clip envelope"),
        (1, "the bass clip envelope"),
        (2, "the guitar clip envelope"),
        (3, "the violin clip envelope"),
        (4, "the sanfona clip envelope"),
        (5, "the choir clip envelope"),
        (6, "the cavaquinho clip envelope"),
    ] {
        assert!(
            !rack.devices()[device].clip_envelopes(8).is_empty(),
            "{what} came back"
        );
    }
}

#[test]
fn xote_da_lua_renders_full_length_audible_bars_without_clipping() {
    let demo = demo::songs()
        .into_iter()
        .nth(16)
        .expect("Xote da Lua is the seventeenth demo");
    assert_eq!(demo.name, "Xote da Lua");
    assert!(
        !demo.state.arrangement.tracks.is_empty(),
        "Xote da Lua is an arranged song"
    );
    let bars = demo.state.arrangement.end_bar() as usize;
    assert_eq!(bars, 80, "Xote da Lua is an 80-bar song");
    let rendered = demo_render::render_song(&demo);

    assert!(
        (rendered.seconds() - 208.7).abs() < 1.0,
        "Xote da Lua renders {:.1} s, not about 3:29",
        rendered.seconds()
    );
    assert_eq!(rendered.per_pattern.len(), 80);
    assert_eq!(
        rendered.samples.len(),
        demo_render::bar_samples(demo.state.bpm) * 80,
        "one whole bar per arrangement bar at the song's tempo"
    );
    assert!(
        rendered.samples.iter().all(|sample| sample.is_finite()),
        "the arranged take must not hold NaN or infinity"
    );
    let peak = acid_core::analysis::peak(&rendered.samples);
    assert!(
        peak < acid_core::limiter::CEILING,
        "the arranged take peaks at {peak:.3}, above the master limiter ceiling {:.3}",
        acid_core::limiter::CEILING
    );

    let mut occupied = 0;
    for bar in 0..bars {
        let has_placement = demo.state.arrangement.tracks.iter().any(|track| {
            track.placements.iter().any(|placement| {
                placement.start_bar as usize <= bar && bar < placement.end_bar() as usize
            })
        });
        let levels = &rendered.per_pattern[bar];
        if has_placement {
            occupied += 1;
            assert!(
                levels.rms > demo_render::AUDIBLE_RMS && levels.peak < acid_core::limiter::CEILING,
                "bar {} of Xote da Lua is silent or at the limiter ceiling (rms {:.5}, peak {:.3})",
                bar + 1,
                levels.rms,
                levels.peak
            );
        }
    }
    assert_eq!(
        occupied, 80,
        "Xote da Lua's form places a clip in every bar"
    );
    assert!(
        acid_core::analysis::rms(&rendered.samples) > demo_render::AUDIBLE_RMS,
        "the arranged take is not silent"
    );
}
