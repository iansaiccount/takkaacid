//! The `Forro` sampler pool's recordings: ten self-authored forró melodic and percussion samples.
//!
//! Nothing here touches a recording. Every sample is synthesised deterministically from harmonic spectra, acid-core's
//! own oscillators, filters and fixed-seed noise: two calls to [`pool`] are sample-for-sample equal, and the committed
//! WAVs in `kits/samples/` are written from this module by `examples/forro_samples.rs`.
//!
//! A looped sample is an exact whole number of periods of its root, so the last sample back to the first continues the
//! wave with no cut through the slope. A one-shot is normalised and faded to exact silence at both ends.

use std::f32::consts::{PI, TAU};

use acid_core::drums::FilterKind;
use acid_core::filter::MultimodeFilter;
use acid_core::oscillator::{Oscillator, Waveform};

use crate::forro_kit::Noise;

/// The rate every pool recording is rendered and written at: the sampler pool's own rate.
pub const RATE: f32 = 48_000.0;
/// The peak every finished recording is normalised to, just under full scale so encoding cannot clip.
const PEAK: f32 = 0.89;
/// Fade-in at the head of every one-shot, in seconds: a raised cosine from silence.
const FADE_IN_SECONDS: f32 = 0.001;
/// Fade-out at the tail of every one-shot, in seconds: the pool's 120 ms raised cosine.
const FADE_OUT_SECONDS: f32 = 0.120;

/// A pool recording's name and the function that renders it.
type Render = (&'static str, fn() -> Vec<f32>);

/// The one table of pool recordings: each name sits beside its render function, so the two cannot drift.
const RENDER: [Render; 10] = [
    ("sanfona-low", sanfona_low),
    ("sanfona-high", sanfona_high),
    ("rabeca-low", rabeca_low),
    ("rabeca-high", rabeca_high),
    ("cavaquinho-mid", cavaquinho_mid),
    ("baixo-pizz", baixo_pizz),
    ("triangle-open", triangle_open),
    ("zabumba-low", zabumba_low),
    ("zabumba-stick", zabumba_stick),
    ("pandeiro-open", pandeiro_open),
];

/// Ten deterministic mono f32 renders paired with their pool names, in [`RENDER`] order.
pub fn pool() -> [(&'static str, Vec<f32>); 10] {
    std::array::from_fn(|index| {
        let (name, render) = RENDER[index];
        (name, render())
    })
}

/// Peak-normalise to [`PEAK`].
fn normalise(samples: &mut [f32]) {
    let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
    if peak > 0.0 {
        let gain = PEAK / peak;
        for sample in samples {
            *sample *= gain;
        }
    }
}

/// Normalise a one-shot and fade both ends to exact silence, so the head cannot click and the tail lands on zero.
fn finish_one_shot(mut samples: Vec<f32>) -> Vec<f32> {
    normalise(&mut samples);
    let len = samples.len();
    let fade_in = ((FADE_IN_SECONDS * RATE) as usize).min(len / 2);
    for (index, sample) in samples.iter_mut().take(fade_in).enumerate() {
        let t = index as f32 / fade_in as f32;
        *sample *= 0.5 - 0.5 * (PI * t).cos();
    }
    let fade_out = ((FADE_OUT_SECONDS * RATE) as usize).min(len);
    for index in 0..fade_out {
        let t = index as f32 / fade_out as f32;
        let gain = 0.5 - 0.5 * (PI * t).cos();
        samples[len - 1 - index] *= gain;
    }
    samples[0] = 0.0;
    let last = len - 1;
    samples[last] = 0.0;
    samples
}

/// A looped harmonic tone: an exact whole number of cycles of `hz` over about `seconds`, built from `(harmonic, amplitude)`
/// pairs. Every partial starts at phase zero, so the buffer begins at a zero crossing and wraps at the same point.
fn looped_harmonics(hz: f32, seconds: f32, harmonics: &[(u32, f32)]) -> Vec<f32> {
    let cycles = (hz * seconds).round() as u32;
    let frames = (cycles as f32 * RATE / hz).round() as usize;
    let mut out = vec![0.0f32; frames];
    for (index, sample) in out.iter_mut().enumerate() {
        let theta = TAU * cycles as f32 * index as f32 / frames as f32;
        *sample = harmonics
            .iter()
            .map(|(harmonic, amplitude)| amplitude * (theta * *harmonic as f32).sin())
            .sum();
    }
    normalise(&mut out);
    out
}

/// The formant weight at `hz`: the sum of gaussian peaks `(centre_hz, bandwidth_hz, gain)` above a floor.
fn formant(hz: f32, peaks: &[(f32, f32, f32)], floor: f32) -> f32 {
    peaks.iter().fold(floor, |sum, (centre, bandwidth, gain)| {
        let d = (hz - centre) / bandwidth;
        sum + gain * (-0.5 * d * d).exp()
    })
}

/// Dry-tuned accordion reeds: a reed roll-off with the 4' octave reed reinforcing the even harmonics, shaped by the
/// instrument's formants. No second reed is detuned, so there is no tremolo: the cycle is stationary.
fn accordion_harmonics(
    root_hz: f32,
    max_harmonic: u32,
    peaks: &[(f32, f32, f32)],
) -> Vec<(u32, f32)> {
    (1..=max_harmonic)
        .map(|harmonic| {
            let frequency = root_hz * harmonic as f32;
            let reed = if harmonic % 2 == 0 { 1.15 } else { 0.75 } / (harmonic as f32).powf(1.15);
            (harmonic, reed * formant(frequency, peaks, 0.18))
        })
        .collect()
}

/// A nasal bowed folk fiddle: a rolling saw-like harmonic series under two narrow nasal formants and a bright top.
fn rabeca_harmonics(root_hz: f32, max_harmonic: u32, peaks: &[(f32, f32, f32)]) -> Vec<(u32, f32)> {
    (1..=max_harmonic)
        .map(|harmonic| {
            let frequency = root_hz * harmonic as f32;
            let bow = 1.0 / (harmonic as f32).powf(1.08);
            (harmonic, bow * formant(frequency, peaks, 0.30))
        })
        .collect()
}

/// Accordion low register: A3 (220.00 Hz), dry 8'+4' reeds.
fn sanfona_low() -> Vec<f32> {
    let harmonics = accordion_harmonics(
        220.0,
        22,
        &[
            (850.0, 420.0, 1.0),
            (1_750.0, 520.0, 0.8),
            (2_900.0, 700.0, 0.55),
        ],
    );
    looped_harmonics(220.0, 1.2, &harmonics)
}

/// Accordion high register: A5 (880.00 Hz), the same dry family with a brighter, higher formant set.
fn sanfona_high() -> Vec<f32> {
    let harmonics = accordion_harmonics(
        880.0,
        10,
        &[
            (1_150.0, 550.0, 0.9),
            (2_450.0, 650.0, 0.7),
            (3_900.0, 800.0, 0.5),
        ],
    );
    looped_harmonics(880.0, 1.2, &harmonics)
}

/// Rabeca low register: A3 (220.00 Hz), nasal bowed string.
fn rabeca_low() -> Vec<f32> {
    let harmonics = rabeca_harmonics(
        220.0,
        22,
        &[
            (1_050.0, 320.0, 1.2),
            (2_500.0, 550.0, 0.9),
            (3_400.0, 650.0, 0.5),
        ],
    );
    looped_harmonics(220.0, 1.2, &harmonics)
}

/// Rabeca high register: A5 (880.00 Hz), nasal bowed string.
fn rabeca_high() -> Vec<f32> {
    let harmonics = rabeca_harmonics(
        880.0,
        9,
        &[
            (1_200.0, 420.0, 1.1),
            (2_700.0, 650.0, 0.8),
            (3_800.0, 750.0, 0.45),
        ],
    );
    looped_harmonics(880.0, 1.2, &harmonics)
}

/// Cavaquinho: a bright steel pluck at C5 (523.25 Hz). Every partial is an exact harmonic of the root with its own
/// decay, so the note stays periodic while the highs die first, over a short steel-string attack.
fn cavaquinho_mid() -> Vec<f32> {
    let root = 523.25;
    let frames = (0.9 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let mut noise = Noise::new(0x0f0e_1001);
    let mut attack_filter = MultimodeFilter::new(RATE);
    attack_filter.set_kind(FilterKind::Band);
    attack_filter.set_cutoff_hz(3_200.0);
    attack_filter.set_resonance(0.5);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let mut value = 0.0;
        for harmonic in 1..=10u32 {
            let amplitude = if harmonic == 1 {
                1.0
            } else {
                0.55 / (harmonic as f32).powf(0.7)
            };
            let tau = 0.55 / (1.0 + 0.42 * (harmonic - 1) as f32);
            value += amplitude * (TAU * root * harmonic as f32 * t).sin() * (-t / tau).exp();
        }
        let pluck = attack_filter.process(noise.next()) * (-t / 0.006).exp() * 0.35;
        *sample = value + pluck;
    }
    finish_one_shot(out)
}

/// Plucked acoustic bass: D2 (73.42 Hz), a warm fundamental with quicker upper partials over a finger thump.
fn baixo_pizz() -> Vec<f32> {
    let root = 73.42;
    let frames = (1.3 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let mut noise = Noise::new(0x0f0e_1002);
    let mut thump = MultimodeFilter::new(RATE);
    thump.set_kind(FilterKind::Band);
    thump.set_cutoff_hz(420.0);
    thump.set_resonance(0.3);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let mut value = 0.0;
        for harmonic in 1..=8u32 {
            let amplitude = 1.0 / (harmonic as f32).powf(1.15);
            let tau = 0.72 / (1.0 + 0.35 * (harmonic - 1) as f32);
            value += amplitude * (TAU * root * harmonic as f32 * t).sin() * (-t / tau).exp();
        }
        let finger = thump.process(noise.next()) * (-t / 0.015).exp() * 0.25;
        *sample = value + finger;
    }
    finish_one_shot(out)
}

/// Triangle open: a forró metal triangle struck free, its inharmonic partials ringing with a gentle flutter.
fn triangle_open() -> Vec<f32> {
    let frames = (0.5 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let partials = [
        (1_046.5f32, 0.55f32, 0.34f32),
        (2_888.0, 0.48, 0.26),
        (5_652.0, 0.34, 0.17),
        (9_340.0, 0.22, 0.10),
        (12_600.0, 0.12, 0.07),
    ];
    let mut noise = Noise::new(0x0f0e_1003);
    let mut shimmer_filter = MultimodeFilter::new(RATE);
    shimmer_filter.set_kind(FilterKind::High);
    shimmer_filter.set_cutoff_hz(5_500.0);
    shimmer_filter.set_resonance(0.45);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let mut ring = 0.0;
        for (hz, amplitude, tau) in partials {
            ring += amplitude * (TAU * hz * t).sin() * (-t / tau).exp();
        }
        let shimmer = shimmer_filter.process(noise.next()) * (-t / 0.05).exp() * 0.35;
        let flutter = 0.85 + 0.15 * (TAU * 13.0 * t).sin();
        *sample = ring * flutter + shimmer;
    }
    finish_one_shot(out)
}

/// Open zabumba mallet: a deep skin body, a low sweep and a mallet attack that carries above 200 Hz.
fn zabumba_low() -> Vec<f32> {
    let frames = (0.45 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let mut body = Oscillator::new(RATE);
    body.set_waveform(Waveform::Triangle);
    let mut sub = Oscillator::new(RATE);
    sub.set_waveform(Waveform::Sine);
    let mut noise = Noise::new(0x0f0e_1004);
    let mut skin = MultimodeFilter::new(RATE);
    skin.set_kind(FilterKind::Band);
    skin.set_cutoff_hz(700.0);
    skin.set_resonance(0.35);
    let mut stick = MultimodeFilter::new(RATE);
    stick.set_kind(FilterKind::Band);
    stick.set_cutoff_hz(1_700.0);
    stick.set_resonance(0.5);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        body.set_frequency(54.0 + 38.0 * (-t / 0.04).exp());
        sub.set_frequency(86.0 + 55.0 * (-t / 0.06).exp());
        let tone = body.next_sample() * (-t / 0.28).exp();
        let low = sub.next_sample() * (-t / 0.22).exp() * 0.4;
        let skin_noise = skin.process(noise.next()) * (-t / 0.035).exp() * 0.5;
        let mallet = stick.process(noise.next()) * (-t / 0.012).exp() * 0.6;
        *sample = tone + low + skin_noise + mallet;
    }
    finish_one_shot(out)
}

/// Bacalhau: the forró snare's pair of wooden sticks with a rattling buzz, a woody body and a bright snap.
fn zabumba_stick() -> Vec<f32> {
    let frames = (0.22 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let mut noise = Noise::new(0x0f0e_1005);
    let mut buzz_band = MultimodeFilter::new(RATE);
    buzz_band.set_kind(FilterKind::Band);
    buzz_band.set_cutoff_hz(2_300.0);
    buzz_band.set_resonance(0.55);
    let mut wood = Oscillator::new(RATE);
    wood.set_waveform(Waveform::Triangle);
    wood.set_frequency(340.0);
    let mut snap_band = MultimodeFilter::new(RATE);
    snap_band.set_kind(FilterKind::Band);
    snap_band.set_cutoff_hz(4_200.0);
    snap_band.set_resonance(0.5);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let buzz = 0.65 + 0.35 * (TAU * 62.0 * t).sin().signum();
        let sticks = buzz_band.process(noise.next()) * buzz * (-t / 0.085).exp();
        let body = wood.next_sample() * (-t / 0.030).exp() * 0.4;
        let snap = snap_band.process(noise.next()) * (-t / 0.006).exp() * 0.7;
        *sample = sticks + body + snap;
    }
    finish_one_shot(out)
}

/// Pandeiro open: a low skin tone under a bright jingle ring and a pair of ringing platinelas.
fn pandeiro_open() -> Vec<f32> {
    let frames = (0.35 * RATE) as usize;
    let mut out = vec![0.0f32; frames];
    let mut skin = Oscillator::new(RATE);
    skin.set_waveform(Waveform::Triangle);
    let mut noise = Noise::new(0x0f0e_1006);
    let mut jingle_filter = MultimodeFilter::new(RATE);
    jingle_filter.set_kind(FilterKind::High);
    jingle_filter.set_cutoff_hz(5_800.0);
    jingle_filter.set_resonance(0.5);
    let mut jingle = Oscillator::new(RATE);
    jingle.set_waveform(Waveform::Square);
    jingle.set_frequency(5_400.0);
    let mut platinela = Oscillator::new(RATE);
    platinela.set_waveform(Waveform::Square);
    platinela.set_frequency(7_200.0);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        skin.set_frequency(185.0 + 70.0 * (-t / 0.028).exp());
        let head = skin.next_sample() * (-t / 0.11).exp() * 0.75;
        let shake = jingle_filter.process(noise.next()) * (-t / 0.16).exp() * 0.6;
        let ring = jingle.next_sample() * platinela.next_sample() * (-t / 0.13).exp() * 0.22;
        *sample = head + shake + ring;
    }
    finish_one_shot(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strongly a sample repeats at `hz`, the same measure `tests/sampler_patches.rs` uses.
    fn periodicity(samples: &[f32], rate: f32, hz: f32) -> f32 {
        let lag = (rate / hz).round() as usize;
        let window = samples.len().min((rate * 0.08) as usize).max(2 * lag);
        if samples.len() < window + lag {
            return 0.0;
        }
        let start = (samples.len() - window - lag) / 2;
        let frame = &samples[start..start + window];
        let later = &samples[start + lag..start + lag + window];
        let mut product = 0.0f64;
        let mut first = 0.0f64;
        let mut second = 0.0f64;
        for (a, b) in frame.iter().zip(later) {
            product += (*a as f64) * (*b as f64);
            first += (*a as f64) * (*a as f64);
            second += (*b as f64) * (*b as f64);
        }
        if first <= 0.0 || second <= 0.0 {
            return 0.0;
        }
        (product / (first * second).sqrt()) as f32
    }

    fn is_looped(name: &str) -> bool {
        matches!(
            name,
            "sanfona-low" | "sanfona-high" | "rabeca-low" | "rabeca-high"
        )
    }

    fn root_of(name: &str) -> Option<f32> {
        match name {
            "sanfona-low" | "rabeca-low" => Some(220.0),
            "sanfona-high" | "rabeca-high" => Some(880.0),
            "cavaquinho-mid" => Some(523.25),
            "baixo-pizz" => Some(73.42),
            _ => None,
        }
    }

    #[test]
    fn pool_is_deterministic_and_named() {
        assert_eq!(pool(), pool());
        let names: Vec<&str> = pool().iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            vec![
                "sanfona-low",
                "sanfona-high",
                "rabeca-low",
                "rabeca-high",
                "cavaquinho-mid",
                "baixo-pizz",
                "triangle-open",
                "zabumba-low",
                "zabumba-stick",
                "pandeiro-open",
            ],
            "the ten pool recordings keep their names and order"
        );
    }

    #[test]
    fn samples_are_finite_bounded_and_pitched_roots_repeat() {
        for (name, samples) in pool() {
            let seconds = samples.len() as f32 / RATE;
            assert!(
                seconds > 0.1 && seconds <= 3.0,
                "{name} is {seconds:.2} s, outside the pool's 0.1..=3.0 s budget"
            );
            assert!(
                samples.iter().all(|sample| sample.is_finite()),
                "{name} contains a non-finite sample"
            );
            let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
            assert!(peak > 0.01, "{name} peaks at only {peak}");
            if let Some(root) = root_of(name) {
                let correlation = periodicity(&samples, RATE, root);
                assert!(
                    correlation > 0.30,
                    "{name} does not repeat at its root {root} Hz ({correlation:.2})"
                );
            }
        }
    }

    #[test]
    fn looped_samples_wrap_without_a_click() {
        for (name, samples) in pool() {
            if !is_looped(name) {
                continue;
            }
            let steps: Vec<f32> = samples
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .collect();
            let step = (steps.iter().sum::<f32>() / steps.len() as f32).sqrt() * 4.0;
            let head = samples[0].abs();
            let tail = samples[samples.len() - 1].abs();
            assert!(
                head <= step.max(0.01) * 1.5 && tail <= step.max(0.01) * 1.5,
                "{name} wraps at {head:.3} and {tail:.3} of a wave that moves {step:.3} a sample"
            );
        }
    }

    #[test]
    fn one_shots_start_and_end_at_silence_with_a_fade() {
        for (name, samples) in pool() {
            if is_looped(name) {
                continue;
            }
            assert!(samples[0].abs() < 0.001, "{name} starts at {}", samples[0]);
            assert_eq!(*samples.last().unwrap(), 0.0, "{name} does not end at zero");
            let tail = (RATE * 0.005) as usize;
            let before = (RATE * 0.20) as usize;
            let tail_start = samples.len() - tail.min(samples.len() / 4);
            let before_len = before.min(tail_start);
            let before_start = tail_start - before_len;
            let rms_of = |slice: &[f32]| {
                (slice.iter().map(|x| x * x).sum::<f32>() / slice.len() as f32).sqrt()
            };
            let tail_rms = rms_of(&samples[tail_start..]);
            let before_rms = rms_of(&samples[before_start..tail_start]);
            assert!(
                tail_rms <= before_rms + 0.01,
                "{name} tail does not fade ({tail_rms:.4} vs {before_rms:.4})"
            );
        }
    }
}
