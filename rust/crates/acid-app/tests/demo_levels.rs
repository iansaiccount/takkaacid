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

/// Run `f` for every demo in parallel, re-raising the first panic unchanged. A take is an independent
/// render, so wall time is the slowest demo rather than the sum of all seven.
fn for_each_demo(f: impl Fn(&demo::Demo) + Sync) {
    let demos = demo::songs();
    std::thread::scope(|scope| {
        let handles: Vec<_> = demos
            .iter()
            .map(|demo| {
                let f = &f;
                scope.spawn(move || f(demo))
            })
            .collect();
        let mut panic: Option<Box<dyn std::any::Any + Send>> = None;
        for handle in handles {
            if let Err(payload) = handle.join()
                && panic.is_none()
            {
                panic = Some(payload);
            }
        }
        if let Some(payload) = panic {
            std::panic::resume_unwind(payload);
        }
    });
}

#[test]
fn every_demo_renders_at_the_level_the_pack_is_mixed_to() {
    assert_eq!(demo::songs().len(), 7, "the seven demos the card lists");
    for_each_demo(|demo| {
        let rendered = demo_render::render_line(demo);
        let rms = acid_core::analysis::rms(&rendered.samples);
        assert!(
            demo_render::at_level(rms),
            "{} renders at {rms:.4}, {:+.2} dB from {LEVEL_RMS:.4} — the band is +-{LEVEL_TOLERANCE_DB} dB",
            demo.name,
            demo_render::distance_db(rms),
        );
    });
}

#[test]
fn every_demo_renders_three_audible_takes_of_eight_bars() {
    // A demo's three takes are rendered once per demo and every take assertion reads them: the
    // pattern/bar shape, the per-bar audibility (a drum machine with no decoded kit is sixteen voices
    // of silence, and so is a rack built for a rate nothing was decoded at — a WAV of nothing that looks
    // exactly like a working take), and that the song carries both of its machines rather than the line's
    // take wearing a different name.
    for_each_demo(|demo| {
        let bar = demo_render::bar_samples(demo.state.bpm);
        let line = demo_render::render_line(demo);
        let drums = demo_render::render_drums(demo);
        let song = demo_render::render_together(demo);
        let line_rms = acid_core::analysis::rms(&line.samples);
        let drum_rms = acid_core::analysis::rms(&drums.samples);
        let song_rms = acid_core::analysis::rms(&song.samples);
        assert!(
            song_rms > line_rms,
            "{}: the song ({song_rms:.4}) must carry the line ({line_rms:.4}) and more",
            demo.name
        );
        assert!(
            (drum_rms - song_rms).abs() > 1e-4,
            "{}: the song ({song_rms:.4}) is not the drum take ({drum_rms:.4})",
            demo.name
        );
        for (part, rendered) in [("line", line), ("drums", drums), ("song", song)] {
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
            for (slot, bar) in rendered.per_pattern.iter().enumerate() {
                assert!(
                    bar.rms > demo_render::AUDIBLE_RMS,
                    "{}'s {part} bar A{} is silent (rms {:.5})",
                    demo.name,
                    slot + 1,
                    bar.rms
                );
            }
        }
    });
}

#[test]
fn the_drum_take_reads_the_slot_it_plays() {
    // Repeat slot 0's groove in the last slot and the take must change. That is the one thing a slot-ignoring render cannot do:
    // if the rack played `demo.drums[0]` on every slot, both takes would be the same audio to the sample.
    //
    // Slot 0 is deliberately *not* the one that moves. An earlier version swapped slots 0 and 7, which proves nothing — a render
    // that always reads slot 0 still sees different audio after the swap. A per-bar comparison cannot make the claim either: a
    // drum voice decays across the bar line, so bar 2 carries bar 1's tail and all eight bars differ from each other even when
    // all eight play one groove. A *swap* of two grooves in the real bank is still not caught — pinning order needs golden
    // numbers, which is the second hand-kept list this repo has paid for twice.
    let mut demo = demo::songs().remove(6); // Fast Acid: one of the two shortest takes, so the second render is cheap.
    assert_ne!(
        demo.drums[0], demo.drums[7],
        "the last groove must differ from the first for this to change anything"
    );
    let straight = demo_render::render_drums(&demo);
    demo.drums[7] = demo.drums[0];
    let repeated = demo_render::render_drums(&demo);
    assert!(
        straight
            .samples
            .iter()
            .zip(&repeated.samples)
            .any(|(a, b)| (a - b).abs() > 1e-6),
        "{}'s drum take ignored which groove each slot plays",
        demo.name
    );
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
    // The two probes are **literals**, not the constant and an offset from it: `at(LEVEL_TOLERANCE_DB - 0.1)` holds for every
    // value the constant could take, so it would pin nothing. 1.4 dB must be in band and 1.6 dB out, which fails both when the
    // band is widened (5.0 would accept 1.6) and when it is narrowed (1.0 would reject 1.4).
    let at = |db: f32| LEVEL_RMS * 10f32.powf(db / 20.0);
    assert_eq!(
        LEVEL_TOLERANCE_DB, 1.5,
        "the agreed width, and the number the prose in `demo_render` argues"
    );
    assert!(demo_render::at_level(at(1.4)), "+1.4 dB is in band");
    assert!(!demo_render::at_level(at(1.6)), "+1.6 dB is out of band");
    assert!(demo_render::at_level(at(-1.4)), "-1.4 dB is in band");
    assert!(!demo_render::at_level(at(-1.6)), "-1.6 dB is out of band");
}
