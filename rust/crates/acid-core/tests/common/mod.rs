//! Shared test helpers for the sample-player engine tests: the 48 kHz rate, the synthetic
//! files, the open tone and the audio measurements those tests all spell the same way.
//!
//! `allow(dead_code)` because each test crate compiles its own copy of this module and uses the
//! part it needs.

#![allow(dead_code)]

use std::sync::Arc;

use acid_core::adsr::AmpEnvSettings;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::pattern::{Note, Pattern, Step};
use acid_core::sampler::Tone;
use acid_core::voice::Voice;

/// The sample rate the core audio tests render at.
pub const SR: f32 = 48_000.0;

/// A sine at `hz`, `seconds` long, at [`SR`], scaled to `amplitude`.
pub fn sine_amp(hz: f32, seconds: f32, amplitude: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| (core::f32::consts::TAU * hz * i as f32 / SR).sin() * amplitude)
        .collect::<Vec<_>>()
        .into()
}

/// A sine at `hz`, `seconds` long, at [`SR`].
pub fn sine(hz: f32, seconds: f32) -> Arc<[f32]> {
    sine_amp(hz, seconds, 1.0)
}

/// A bright file: one ramp per cycle, so an LFO on the cutoff has high-frequency energy to swing.
pub fn saw(hz: f32, seconds: f32) -> Arc<[f32]> {
    let n = (SR * seconds) as usize;
    (0..n)
        .map(|i| 2.0 * (hz * i as f32 / SR).fract() - 1.0)
        .collect::<Vec<_>>()
        .into()
}

/// The tone a test wants: the filter wide open and still, the note long. Nothing here is about the
/// tone section — the pitch, the zones, the pool and the LFOs are.
pub fn open_tone() -> Tone {
    Tone {
        tuning: 0.5,
        cutoff: 1.0,
        resonance: 0.0,
        env_mod: 0.0,
        decay: 1.0,
        accent: 0.0,
    }
}

/// Park the tone stage wide open and still, so what comes out is the source, not the tone.
pub fn open_the_filter(voice: &mut Voice) {
    voice.set_cutoff_knob(1.0);
    voice.set_env_mod_knob(0.0);
}

/// A decaying amp envelope with an immediate release, so a fresh strike shows up as an attack and a
/// released note leaves the voice pool at once.
pub fn decaying_env() -> AmpEnvSettings {
    AmpEnvSettings {
        attack: 0.0,
        decay: 0.2,
        sustain: 0.2,
        release: 0.0,
    }
}

/// A pattern holding `notes`, added in order.
pub fn pattern_with_notes(notes: &[Note]) -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    for note in notes {
        pattern.add_note(*note).expect("room in the note table");
    }
    Arc::new(pattern)
}

/// A pattern with the given `(index, step)` entries written into an otherwise empty pattern.
pub fn pattern_with_steps(steps: &[(usize, Step)]) -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    for (index, step) in steps {
        pattern.steps[*index] = *step;
    }
    Arc::new(pattern)
}

/// An LFO that does nothing, for tests that are not about modulation.
pub fn flat() -> Setting {
    Setting {
        rate: 0.0,
        shape: Shape::Sine,
        dest: Dest::Amp,
        depth: 0.0,
        retrigger: 0,
        on: true,
    }
}

/// The peak-to-peak ratio of a measurement taken in windows across `buf` — how much something swung.
pub fn swing(buf: &[f32], window: usize, measure: impl Fn(&[f32]) -> f32) -> f32 {
    let values: Vec<f32> = buf.chunks(window).map(&measure).collect();
    let high = values.iter().fold(0.0f32, |m, v| m.max(*v));
    let low = values.iter().fold(f32::INFINITY, |m, v| m.min(*v));
    high / low.max(1e-9)
}

/// How much louder a step's first 10 ms are than its last 10 ms: a fresh strike attacks from zero
/// and decays towards the sustain, so the ratio is well above one, while a held note stays at its
/// sustain and reads near one.
pub fn attack_ratio(step: &[f32]) -> f32 {
    let peak = |slice: &[f32]| slice.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let early = peak(&step[..480]);
    let late = peak(&step[step.len() - 480..]);
    if late <= 1e-6 {
        return f32::INFINITY;
    }
    early / late
}

/// The index just past the last sample whose magnitude exceeds `threshold`.
pub fn last_audible(buf: &[f32], threshold: f32) -> usize {
    buf.iter()
        .rposition(|sample| sample.abs() > threshold)
        .map_or(0, |index| index + 1)
}

/// The amplitude of a tone at `hz` in `buf`, by direct projection.
pub fn amplitude_at(buf: &[f32], hz: f32) -> f32 {
    let mut re = 0.0f64;
    let mut im = 0.0f64;
    for (index, &sample) in buf.iter().enumerate() {
        let phase = std::f64::consts::TAU * f64::from(hz) * index as f64 / f64::from(SR);
        re += f64::from(sample) * phase.cos();
        im += f64::from(sample) * phase.sin();
    }
    (2.0 * (re * re + im * im).sqrt() / buf.len() as f64) as f32
}

/// Last 10 ms block whose projection onto `hz` exceeds the threshold. Ten milliseconds is a whole
/// number of cycles at 300, 600 and 1200 Hz.
pub fn last_audible_at(samples: &[f32], hz: f32) -> usize {
    const BLOCK: usize = 480;
    let mut last = 0;
    for (index, block) in samples.as_chunks::<BLOCK>().0.iter().enumerate() {
        if amplitude_at(block, hz) > 0.02 {
            last = (index + 1) * BLOCK;
        }
    }
    last
}
