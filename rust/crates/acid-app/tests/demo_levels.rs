//! The seven demos are mixed to one level, and the suite says so.
//!
//! The ear check is a listening judgement and this file is the part of it that is not: a demo that renders twice as loud as the
//! others is a mix fault, not a taste, and it is the kind of fault nobody notices by ear until they audition two demos in the
//! order that makes the quieter one sound buried. Six of the seven sat within 0.2 dB of each other while Acid Jazz sat 11.7 dB
//! above them, and nothing in the suite said a word.
//!
//! The render comes from `demo_render`, the same path `cargo run --release -p acid-app --example earcheck-demos` writes the WAVs
//! from, so these numbers are the ones a player hears.

use acid_app::demo;
use acid_app::demo_render::{self, LEVEL_RMS, LEVEL_TOLERANCE_DB};

/// How far a take is from the level the demos are mixed to, in dB. Signed, so a failure says which way it is off.
fn distance_db(rms: f32) -> f32 {
    20.0 * (rms / LEVEL_RMS).log10()
}

#[test]
fn every_demo_renders_at_the_level_the_pack_is_mixed_to() {
    let demos = demo::songs();
    assert_eq!(demos.len(), 7, "the seven demos the card lists");
    for demo in &demos {
        let rendered = demo_render::render(demo);
        let rms = acid_core::analysis::rms(&rendered.samples);
        assert!(
            demo_render::at_level(rms),
            "{} renders at {rms:.4}, {:+.2} dB from {LEVEL_RMS:.4} — the band is +-{LEVEL_TOLERANCE_DB} dB",
            demo.name,
            distance_db(rms),
        );
    }
}

#[test]
fn every_demo_renders_eight_bars_of_one_bar() {
    for demo in &demo::songs() {
        let rendered = demo_render::render(demo);
        assert_eq!(
            rendered.per_pattern.len(),
            8,
            "{} has eight patterns",
            demo.name
        );
        let bar = demo_render::bar_samples(demo.state.bpm);
        assert_eq!(
            rendered.samples.len(),
            bar * 8,
            "{} is eight bars of its own tempo",
            demo.name
        );
    }
}

#[test]
fn the_band_catches_a_take_twice_as_loud() {
    // The predicate on its own: a band that accepts everything would make the first test green and prove nothing.
    assert!(demo_render::at_level(LEVEL_RMS), "the target is in band");
    assert!(
        !demo_render::at_level(LEVEL_RMS * 2.0),
        "twice as loud is out of band (+6.02 dB)"
    );
    assert!(
        !demo_render::at_level(LEVEL_RMS / 2.0),
        "half as loud is out of band (-6.02 dB)"
    );
    assert!(!demo_render::at_level(0.0), "silence is not at level");
}
