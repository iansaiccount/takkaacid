//! A demo rendered to samples: the take the ear check writes to a WAV and the level test measures.
//!
//! One render path, so what a player hears and what the suite asserts cannot drift apart. The example
//! (`examples/earcheck-demos.rs`) prints these numbers and writes the files; `tests/demo_levels.rs` asserts on them.
//!
//! The take is a demo's **acid bank only** — its eight patterns, one bar each, in order — and not the drum patterns that travel
//! with the demo in `Demo::drums`. The drums are judged in the app, where they play under the line; `EAR_TESTING.md` says so.

use std::sync::Arc;

use acid_core::analysis;
use acid_core::engine::Engine;
use acid_core::oscillator::Waveform;
use acid_core::pattern::Grid;

use crate::demo::Demo;

pub const SAMPLE_RATE: f32 = 48_000.0;
pub const BLOCK: usize = 256;

pub struct Rendered {
    pub samples: Vec<f32>,
    pub per_pattern: Vec<Bar>,
}

pub struct Bar {
    pub peak: f32,
    pub rms: f32,
}

impl Rendered {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / SAMPLE_RATE
    }
}

/// Render every pattern of a demo's bank, one bar each, into one take: the demo as the pattern knob plays it.
pub fn render(demo: &Demo) -> Rendered {
    let mut engine = engine_for(demo);
    let mut samples = Vec::new();
    let mut per_pattern = Vec::new();

    for slot in 0..8 {
        let pattern = *demo.state.bank.get(slot);
        engine.set_pattern(Arc::new(pattern));
        let bar = bar_samples(demo.state.bpm);
        let mut buffer = vec![0.0; bar];
        let mut offset = 0;
        while offset < bar {
            let take = (bar - offset).min(BLOCK);
            engine.render(&mut buffer[offset..offset + take]);
            offset += take;
        }
        per_pattern.push(Bar {
            peak: analysis::peak(&buffer),
            rms: analysis::rms(&buffer),
        });
        samples.extend_from_slice(&buffer);
    }

    Rendered {
        samples,
        per_pattern,
    }
}

/// One bar of audio at this tempo, rounded to a whole buffer so the render loop never splits a block.
pub fn bar_samples(bpm: f32) -> usize {
    let sixteenths = 60.0 / bpm / 4.0;
    let samples = (sixteenths * Grid::Sixteenth.steps_per_bar() as f32 * SAMPLE_RATE) as usize;
    samples.next_multiple_of(BLOCK)
}

pub fn engine_for(demo: &Demo) -> Engine {
    let knobs = &demo.state.knobs;
    let mut engine = Engine::new(SAMPLE_RATE);
    engine.set_waveform(match knobs.waveform {
        1 => Waveform::Square,
        2 => Waveform::Sine,
        3 => Waveform::Triangle,
        _ => Waveform::Saw,
    });
    engine.set_tuning(knobs.tuning);
    engine.set_cutoff(knobs.cutoff);
    engine.set_resonance(knobs.resonance);
    engine.set_env_mod(knobs.env_mod);
    engine.set_decay(knobs.decay);
    engine.set_accent(knobs.accent);
    engine.set_volume(knobs.volume);
    engine.set_bpm(demo.state.bpm);
    engine.set_swing(demo.state.swing);
    engine.start();
    engine
}

/// A file name that is safe on every platform, from a demo's display name.
pub fn file_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}
