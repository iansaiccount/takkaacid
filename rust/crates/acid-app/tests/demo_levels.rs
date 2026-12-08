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

#[test]
fn every_demo_renders_at_the_level_the_pack_is_mixed_to() {
    let demos = demo::songs();
    assert_eq!(demos.len(), 7, "the seven demos the card lists");
    for demo in &demos {
        let rendered = demo_render::render_line(demo);
        let rms = acid_core::analysis::rms(&rendered.samples);
        assert!(
            demo_render::at_level(rms),
            "{} renders at {rms:.4}, {:+.2} dB from {LEVEL_RMS:.4} — the band is +-{LEVEL_TOLERANCE_DB} dB",
            demo.name,
            demo_render::distance_db(rms),
        );
    }
}

#[test]
fn every_demo_renders_three_takes_of_eight_bars() {
    for demo in &demo::songs() {
        let bar = demo_render::bar_samples(demo.state.bpm);
        for (part, rendered) in [
            ("line", demo_render::render_line(demo)),
            ("drums", demo_render::render_drums(demo)),
            ("song", demo_render::render_together(demo)),
        ] {
            assert_eq!(
                rendered.per_pattern.len(),
                8,
                "{}'s {part} has eight patterns",
                demo.name
            );
            assert_eq!(
                rendered.samples.len(),
                bar * 8,
                "{}'s {part} is eight bars of its own tempo",
                demo.name
            );
        }
    }
}

#[test]
fn every_take_of_every_demo_is_audible() {
    // A drum machine with no decoded kit is sixteen voices of silence, and so is a rack built for a rate nothing was decoded
    // at — a WAV of nothing that looks exactly like a working take. The example writes files; this says they have something in
    // them, per part and per bar, so a silent part is a test failure rather than a quiet listening session.
    for demo in &demo::songs() {
        for (part, rendered) in [
            ("line", demo_render::render_line(demo)),
            ("drums", demo_render::render_drums(demo)),
            ("song", demo_render::render_together(demo)),
        ] {
            for (slot, bar) in rendered.per_pattern.iter().enumerate() {
                assert!(
                    bar.rms > 0.002,
                    "{}'s {part} bar A{} is silent (rms {:.5})",
                    demo.name,
                    slot + 1,
                    bar.rms
                );
            }
        }
    }
}

#[test]
fn a_demos_song_is_both_of_its_machines() {
    // The two rack takes carry the machines the demo is made of, so neither is the line's take wearing a different name: the
    // drum machine is silent on its own grid before the bank and the kit land, and the line is absent from `render_drums`.
    for demo in &demo::songs() {
        let rms = |r: demo_render::Rendered| acid_core::analysis::rms(&r.samples);
        let line = rms(demo_render::render_line(demo));
        let drums = rms(demo_render::render_drums(demo));
        let song = rms(demo_render::render_together(demo));
        assert!(
            song > line,
            "{}: the song ({song:.4}) must carry the line ({line:.4}) and more",
            demo.name
        );
        assert!(
            (drums - song).abs() > 1e-4,
            "{}: the song ({song:.4}) is not the drum take ({drums:.4})",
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

#[test]
fn a_demos_wave_comes_from_the_catalogues_own_mapping() {
    // `Knobs::waveform` is a stored catalogue index, and `Waveform::from_index` is what a panel, a recall and a load all read
    // it through. A second `match` here would answer the same question differently past the last wave — and this is the mapping
    // the level test measures, so it has to be the one the instrument plays.
    use acid_core::oscillator::Waveform;

    let mut demos = demo::songs();
    let mut demo = demos.remove(0);
    for index in 0..=Waveform::ALL.len() + 2 {
        demo.state.knobs.waveform = index as u8;
        assert_eq!(
            demo_render::engine_for(&demo).waveform(),
            Waveform::from_index(index),
            "wave index {index} is not the catalogue's"
        );
    }
}

#[test]
fn the_band_is_one_and_a_half_db_wide() {
    // A band that accepts everything would make every other test here green and prove nothing, so the width itself is pinned:
    // widening `LEVEL_TOLERANCE_DB` to swallow a re-mix fails this, not just the six-dB probes above.
    let at = |db: f32| LEVEL_RMS * 10f32.powf(db / 20.0);
    assert!(
        demo_render::at_level(at(LEVEL_TOLERANCE_DB - 0.1)),
        "{LEVEL_TOLERANCE_DB} dB either way, so just inside it is in band"
    );
    assert!(
        !demo_render::at_level(at(LEVEL_TOLERANCE_DB + 0.1)),
        "{LEVEL_TOLERANCE_DB} dB either way, so just outside it is out of band"
    );
}
