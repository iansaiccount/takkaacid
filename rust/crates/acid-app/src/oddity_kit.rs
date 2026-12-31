//! The `Oddity` factory kit: sixteen self-authored voices rendered from acid-core's own instruments.
//!
//! Nothing here touches a recording. Every sample is synthesised deterministically from acid-core's 303
//! [`Engine`], [`Oscillator`], [`LadderFilter`] / [`MultimodeFilter`] and [`Envelope`], plus a fixed-seed
//! noise generator and ring modulation for the eccentric hits. There is no `rand`, no clock and no
//! environment input: two calls to [`voices`] are sample-for-sample equal, and the committed WAVs in
//! `kits/oddity/` are written from this module by `examples/oddity_kit.rs`.

use acid_core::drums::{Drum, FilterKind};
use acid_core::engine::Engine;
use acid_core::envelope::Envelope;
use acid_core::filter::{LadderFilter, MultimodeFilter};
use acid_core::oscillator::{Oscillator, Waveform};

/// The rate every Oddity voice is rendered and written at.
pub const RATE: f32 = 44_100.0;
/// The longest any Oddity voice may be, in seconds: the drum machine's per-voice ceiling.
pub const MAX_SECONDS: f32 = 0.6;
/// The peak every finished voice is normalised to, just under full scale so encoding cannot clip.
const PEAK: f32 = 0.89;
/// Fade-in at the head of every voice, in seconds, so a non-zero first sample cannot click.
const FADE_IN_SECONDS: f32 = 0.002;
/// Fade-out at the tail of every voice, in seconds.
const FADE_OUT_SECONDS: f32 = 0.010;

/// Sixteen deterministic mono f32 renders, in `Drum::ALL` order, each peak-normalised with a short fade.
pub fn voices() -> [Vec<f32>; Drum::ALL.len()] {
    std::array::from_fn(|index| match Drum::ALL[index] {
        Drum::Kick => kick(),
        Drum::Snare => snare(),
        Drum::Rim => rim(),
        Drum::Clap => clap(),
        Drum::ClosedHat => closed_hat(),
        Drum::OpenHat => open_hat(),
        Drum::LowTom => low_tom(),
        Drum::MidTom => mid_tom(),
        Drum::HighTom => high_tom(),
        Drum::Crash => crash(),
        Drum::Ride => ride(),
        Drum::Cowbell => cowbell(),
        Drum::LowConga => low_conga(),
        Drum::HighConga => high_conga(),
        Drum::Clave => clave(),
        Drum::Shaker => shaker(),
    })
}

/// A small xorshift32: deterministic noise with no dependency on `rand` or any clock.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Sample count for a duration, capped at [`MAX_SECONDS`].
fn frames(seconds: f32) -> usize {
    let cap = (MAX_SECONDS * RATE) as usize;
    ((seconds * RATE) as usize).clamp(1, cap)
}

/// Normalise to [`PEAK`] and fade both ends, so every voice is loud, click-free and bounded.
fn finish(mut samples: Vec<f32>) -> Vec<f32> {
    samples.truncate((MAX_SECONDS * RATE) as usize);
    let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
    if peak > 0.0 {
        let gain = PEAK / peak;
        for sample in &mut samples {
            *sample *= gain;
        }
    }
    let len = samples.len();
    let fade_in = ((FADE_IN_SECONDS * RATE) as usize).min(len / 2);
    for (index, sample) in samples.iter_mut().take(fade_in).enumerate() {
        let t = index as f32 / fade_in as f32;
        *sample *= 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
    }
    let fade_out = ((FADE_OUT_SECONDS * RATE) as usize).min(len);
    for index in 0..fade_out {
        let t = index as f32 / fade_out as f32;
        let gain = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
        samples[len - 1 - index] *= gain;
    }
    samples
}

/// A pitched oscillator with an exponential pitch sweep, a 303 ladder filter and a percussive envelope.
#[allow(clippy::too_many_arguments)]
fn swept_tone(
    seconds: f32,
    waveform: Waveform,
    hz_high: f32,
    hz_low: f32,
    pitch_tau: f32,
    cutoff_hz: f32,
    resonance: f32,
    decay_seconds: f32,
    attack_ms: f32,
) -> Vec<f32> {
    let mut out = vec![0.0f32; frames(seconds)];
    let mut oscillator = Oscillator::new(RATE);
    oscillator.set_waveform(waveform);
    let mut filter = LadderFilter::new(RATE);
    filter.set_cutoff_hz(cutoff_hz);
    filter.set_resonance(resonance);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(attack_ms);
    envelope.set_decay_seconds(decay_seconds);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(20.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        oscillator.set_frequency(hz_low + (hz_high - hz_low) * (-t / pitch_tau).exp());
        *sample = filter.process(oscillator.next_sample()) * envelope.next();
    }
    out
}

/// A 303 kick: the Engine's saw through its own filter envelope and drive, with a short high-passed noise
/// click so the attack keeps its level above 200 Hz on a small speaker.
fn kick() -> Vec<f32> {
    let mut engine = Engine::new(RATE);
    engine.set_waveform(Waveform::Saw);
    engine.set_cutoff(0.26);
    engine.set_resonance(0.35);
    engine.set_env_mod(0.85);
    engine.set_decay(0.44);
    engine.set_accent(1.0);
    engine.set_drive(0.45);
    engine.note_on(50.0, true);
    let mut out = vec![0.0f32; frames(0.42)];
    engine.render(&mut out);

    let mut noise = Noise::new(0x0dd1_7a11);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(1_400.0);
    high.set_resonance(0.25);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let click = high.process(noise.next()) * (-t / 0.006).exp();
        *sample += click * 0.55;
    }
    finish(out)
}

/// A resonant 303 snare: square body with a screaming filter, ring-modulated noise band and a sizzling tail.
fn snare() -> Vec<f32> {
    let mut engine = Engine::new(RATE);
    engine.set_waveform(Waveform::Square);
    engine.set_cutoff(0.48);
    engine.set_resonance(0.88);
    engine.set_env_mod(0.45);
    engine.set_decay(0.42);
    engine.set_accent(0.8);
    engine.set_drive(0.3);
    engine.note_on(185.0, false);
    let mut body = vec![0.0f32; frames(0.32)];
    engine.render(&mut body);

    let mut noise = Noise::new(0x51a4_e00d);
    let mut band = MultimodeFilter::new(RATE);
    band.set_kind(FilterKind::Band);
    band.set_cutoff_hz(1_900.0);
    band.set_resonance(0.7);
    let mut ring = Oscillator::new(RATE);
    ring.set_waveform(Waveform::Square);
    ring.set_frequency(236.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.6);
    envelope.set_decay_seconds(0.18);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(15.0);
    envelope.gate_on();
    for (index, sample) in body.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let rattle = band.process(noise.next()) * ring.next_sample();
        let hiss = noise.next() * (-t / 0.05).exp();
        *sample += (rattle * 0.9 + hiss * 0.25) * envelope.next();
    }
    finish(body)
}

/// A clicky rim: two inharmonic ring-modulated squares and a tick of top noise, gone in a moment.
fn rim() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.085)];
    let mut low = Oscillator::new(RATE);
    low.set_waveform(Waveform::Square);
    low.set_frequency(790.0);
    let mut high = Oscillator::new(RATE);
    high.set_waveform(Waveform::Square);
    high.set_frequency(1_970.0);
    let mut filter = MultimodeFilter::new(RATE);
    filter.set_kind(FilterKind::High);
    filter.set_cutoff_hz(900.0);
    filter.set_resonance(0.35);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.3);
    envelope.set_decay_seconds(0.032);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(8.0);
    envelope.gate_on();
    let mut noise = Noise::new(0x21a0_c116);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let ring = low.next_sample() * high.next_sample();
        let tick = noise.next() * (-t / 0.003).exp();
        *sample = filter.process(ring) * envelope.next() + tick * 0.35;
    }
    finish(out)
}

/// A multi-burst clap: four band-passed noise bursts, the last one blooming into a short tail.
fn clap() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.32)];
    let starts = [0.0f32, 0.011, 0.022, 0.034];
    let mut noise = Noise::new(0xc1a9_0001);
    let mut bands: Vec<MultimodeFilter> = (0..starts.len())
        .map(|_| {
            let mut band = MultimodeFilter::new(RATE);
            band.set_kind(FilterKind::Band);
            band.set_cutoff_hz(1_150.0);
            band.set_resonance(0.8);
            band
        })
        .collect();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let mut value = 0.0;
        for (burst, start) in starts.iter().enumerate() {
            if t < *start {
                continue;
            }
            let local = t - start;
            let tau = if burst == starts.len() - 1 {
                0.085
            } else {
                0.012
            };
            let amp = (-local / tau).exp();
            value += bands[burst].process(noise.next()) * amp;
        }
        *sample = value;
    }
    finish(out)
}

/// A tinfoil closed hat: high-passed noise over an inharmonic ring-mod square, very short.
fn closed_hat() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.09)];
    let mut noise = Noise::new(0x0770_f011);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(6_500.0);
    high.set_resonance(0.45);
    let mut a = Oscillator::new(RATE);
    a.set_waveform(Waveform::Square);
    a.set_frequency(5_200.0);
    let mut b = Oscillator::new(RATE);
    b.set_waveform(Waveform::Square);
    b.set_frequency(7_300.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.3);
    envelope.set_decay_seconds(0.042);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(6.0);
    envelope.gate_on();
    for sample in &mut out {
        let metal = a.next_sample() * b.next_sample();
        let foil = high.process(noise.next());
        *sample = (foil * 0.85 + metal * 0.25) * envelope.next();
    }
    finish(out)
}

/// A tinfoil open hat: the same foil and metal, with a fluttering tail three times as long.
fn open_hat() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.42)];
    let mut noise = Noise::new(0x0770_f012);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(5_800.0);
    high.set_resonance(0.5);
    let mut a = Oscillator::new(RATE);
    a.set_waveform(Waveform::Square);
    a.set_frequency(4_850.0);
    let mut b = Oscillator::new(RATE);
    b.set_waveform(Waveform::Square);
    b.set_frequency(6_910.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.8);
    envelope.set_decay_seconds(0.36);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(30.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let flutter = 0.75 + 0.25 * (std::f32::consts::TAU * 21.0 * t).sin();
        let metal = a.next_sample() * b.next_sample();
        let foil = high.process(noise.next());
        *sample = (foil * 0.9 + metal * 0.22) * envelope.next() * flutter;
    }
    finish(out)
}

/// A pitched tom: sine-triangle body swept down to its resting pitch with a ladder filter and a stick tick.
fn tom(seconds: f32, hz_high: f32, hz_low: f32, cutoff_hz: f32, decay: f32, seed: u32) -> Vec<f32> {
    let mut out = swept_tone(
        seconds,
        Waveform::Triangle,
        hz_high,
        hz_low,
        0.045,
        cutoff_hz,
        0.35,
        decay,
        0.7,
    );
    let mut noise = Noise::new(seed);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::Band);
    high.set_cutoff_hz(1_600.0);
    high.set_resonance(0.4);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        *sample += high.process(noise.next()) * (-t / 0.004).exp() * 0.3;
    }
    out
}

fn low_tom() -> Vec<f32> {
    finish(tom(0.38, 230.0, 128.0, 1_600.0, 0.34, 0x70a1_0001))
}

fn mid_tom() -> Vec<f32> {
    finish(tom(0.33, 320.0, 178.0, 2_200.0, 0.29, 0x70a1_0002))
}

fn high_tom() -> Vec<f32> {
    finish(tom(0.28, 430.0, 240.0, 2_900.0, 0.24, 0x70a1_0003))
}

/// A glass crash: high-passed shimmer plus three inharmonic ring-mod partials, with a slow bloom.
fn crash() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.58)];
    let mut noise = Noise::new(0xc4a5_0001);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(3_800.0);
    high.set_resonance(0.55);
    let partials = [(2_730.0, 4_110.0), (3_610.0, 5_330.0), (4_490.0, 6_190.0)];
    let mut osc: Vec<(Oscillator, Oscillator)> = partials
        .iter()
        .map(|(low, high)| {
            let mut a = Oscillator::new(RATE);
            a.set_waveform(Waveform::Square);
            a.set_frequency(*low);
            let mut b = Oscillator::new(RATE);
            b.set_waveform(Waveform::Square);
            b.set_frequency(*high);
            (a, b)
        })
        .collect();
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(6.0);
    envelope.set_decay_seconds(0.52);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(40.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let shimmer = high.process(noise.next());
        let mut glass = 0.0;
        for (a, b) in &mut osc {
            glass += a.next_sample() * b.next_sample();
        }
        let tinkle = 0.7 + 0.3 * (std::f32::consts::TAU * 13.0 * t).sin();
        *sample = (shimmer * 0.9 + glass * 0.18 * tinkle) * envelope.next();
    }
    finish(out)
}

/// A zippy ride: three metallic pings with falling pitch over a high noise bed.
fn ride() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.55)];
    let mut noise = Noise::new(0x21de_0001);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(5_200.0);
    high.set_resonance(0.5);
    let starts = [0.0f32, 0.13, 0.26];
    let mut banks: Vec<(Oscillator, Oscillator, Envelope)> = starts
        .iter()
        .map(|_| {
            let mut a = Oscillator::new(RATE);
            a.set_waveform(Waveform::Saw);
            let mut b = Oscillator::new(RATE);
            b.set_waveform(Waveform::Square);
            let mut envelope = Envelope::new(RATE);
            envelope.set_attack_ms(0.4);
            envelope.set_decay_seconds(0.11);
            envelope.set_sustain(0.0);
            envelope.set_release_ms(10.0);
            envelope.gate_on();
            (a, b, envelope)
        })
        .collect();
    let mut bed = Envelope::new(RATE);
    bed.set_attack_ms(1.0);
    bed.set_decay_seconds(0.5);
    bed.set_sustain(0.0);
    bed.set_release_ms(30.0);
    bed.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let hiss = high.process(noise.next()) * bed.next() * 0.35;
        let mut value = hiss;
        for (ping, start) in starts.iter().enumerate() {
            if t < *start {
                continue;
            }
            let local = t - start;
            let (a, b, envelope) = &mut banks[ping];
            let hz = 3_400.0 + 2_400.0 * (-local / 0.05).exp();
            a.set_frequency(hz);
            b.set_frequency(hz * 1.47);
            value += a.next_sample() * b.next_sample() * envelope.next() * 0.7;
        }
        *sample = value;
    }
    finish(out)
}

/// An alarm cowbell: the classic square pair, pitch and amplitude wobbling like a klaxon.
fn cowbell() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.42)];
    let mut low = Oscillator::new(RATE);
    low.set_waveform(Waveform::Square);
    let mut high = Oscillator::new(RATE);
    high.set_waveform(Waveform::Square);
    let mut band = MultimodeFilter::new(RATE);
    band.set_kind(FilterKind::Band);
    band.set_cutoff_hz(920.0);
    band.set_resonance(0.6);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.6);
    envelope.set_decay_seconds(0.4);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(25.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let wobble = 1.0 + 0.06 * (std::f32::consts::TAU * 9.0 * t).sin();
        low.set_frequency(540.0 * wobble);
        high.set_frequency(800.0 * wobble);
        let pulse = 0.65 + 0.35 * (std::f32::consts::TAU * 14.0 * t).sin();
        let ring = low.next_sample() * 0.5 + high.next_sample() * 0.5;
        *sample = band.process(ring) * envelope.next() * pulse;
    }
    finish(out)
}

/// A frog-chirp conga: a rising-and-falling pulse of triangle through a ladder filter, in three ribbits.
fn frog_chirp(seconds: f32, base_hz: f32, chirps: usize, seed: u32) -> Vec<f32> {
    let mut out = vec![0.0f32; frames(seconds)];
    let mut oscillator = Oscillator::new(RATE);
    oscillator.set_waveform(Waveform::Triangle);
    let mut filter = LadderFilter::new(RATE);
    filter.set_resonance(0.55);
    let mut noise = Noise::new(seed);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(1.0);
    envelope.set_decay_seconds(seconds);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(20.0);
    envelope.gate_on();
    let chirp_len = seconds / chirps as f32;
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let local = (t % chirp_len) / chirp_len;
        let hump = (local * std::f32::consts::PI).sin().max(0.0);
        let hz = base_hz * (1.0 + 0.55 * hump);
        oscillator.set_frequency(hz);
        filter.set_cutoff_hz(base_hz * 4.0 + 1_400.0 * local);
        let tone = filter.process(oscillator.next_sample() + noise.next() * 0.06);
        *sample = tone * envelope.next() * hump.sqrt();
    }
    finish(out)
}

fn low_conga() -> Vec<f32> {
    frog_chirp(0.36, 168.0, 3, 0xf406_0001)
}

fn high_conga() -> Vec<f32> {
    frog_chirp(0.30, 286.0, 3, 0xf406_0002)
}

/// A drip clave: two descending sine pings, the second shorter and lower, like water off a roof.
fn clave() -> Vec<f32> {
    let total = frames(0.18);
    let mut out = vec![0.0f32; total];
    let pings = [
        (0usize, 2_450.0f32, 1_740.0f32, 0.055f32),
        (frames(0.062), 1_900.0, 1_280.0, 0.065),
    ];
    for (start, hz_high, hz_low, decay) in pings {
        let mut oscillator = Oscillator::new(RATE);
        oscillator.set_waveform(Waveform::Sine);
        let mut envelope = Envelope::new(RATE);
        envelope.set_attack_ms(0.4);
        envelope.set_decay_seconds(decay);
        envelope.set_sustain(0.0);
        envelope.set_release_ms(8.0);
        envelope.gate_on();
        for (offset, sample) in out[start..].iter_mut().enumerate() {
            let local = offset as f32 / RATE;
            let hz = hz_low + (hz_high - hz_low) * (-local / 0.022).exp();
            oscillator.set_frequency(hz);
            *sample += oscillator.next_sample() * envelope.next();
        }
    }
    finish(out)
}

/// A rattling shaker: high-passed noise chopped into deterministic grains with jittered levels.
fn shaker() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.28)];
    let mut noise = Noise::new(0x5aa4_0001);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(4_600.0);
    high.set_resonance(0.35);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(1.0);
    envelope.set_decay_seconds(0.26);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(20.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let position = t * 38.0;
        let grain = position.floor() as u32;
        let local = position.fract();
        let jitter = ((grain.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0) * 0.6 + 0.4;
        let chop = if local < 0.45 {
            (1.0 - local / 0.45).powi(2)
        } else {
            0.0
        };
        *sample = high.process(noise.next()) * chop * jitter * envelope.next();
    }
    finish(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use acid_core::analysis::rms;

    /// The share of a voice's RMS above `hz`, using the same gentle two-pole high-pass the kit tests use.
    fn share_above(samples: &[f32], hz: f32) -> f32 {
        let rc = 1.0 / (std::f32::consts::TAU * hz);
        let a = rc / (rc + 1.0 / RATE);
        let mut filtered = samples.to_vec();
        for _ in 0..2 {
            let (mut previous_in, mut previous_out) = (0.0, 0.0);
            for value in &mut filtered {
                let input = *value;
                previous_out = a * (previous_out + input - previous_in);
                previous_in = input;
                *value = previous_out;
            }
        }
        rms(&filtered) / rms(samples)
    }

    #[test]
    fn sixteen_voices_are_nonempty_bounded_and_audible() {
        let rendered = voices();
        assert_eq!(rendered.len(), Drum::ALL.len());
        let ceiling = (MAX_SECONDS * RATE) as usize;
        for (drum, voice) in Drum::ALL.iter().zip(rendered.iter()) {
            assert!(!voice.is_empty(), "{drum:?} is empty");
            assert!(
                voice.len() <= ceiling,
                "{drum:?} is {} samples, over the {ceiling}-sample ceiling",
                voice.len()
            );
            assert!(
                voice.iter().all(|sample| sample.is_finite()),
                "{drum:?} contains a non-finite sample"
            );
            let peak = voice.iter().fold(0.0f32, |max, s| max.max(s.abs()));
            assert!(peak > 0.05, "{drum:?} peaks at only {peak}");
        }
    }

    #[test]
    fn voices_are_pairwise_distinct() {
        let rendered = voices();
        for (i, a) in rendered.iter().enumerate() {
            for (j, b) in rendered.iter().enumerate().skip(i + 1) {
                assert_ne!(
                    a,
                    b,
                    "{} and {} rendered the same voice",
                    Drum::ALL[i].label(),
                    Drum::ALL[j].label()
                );
            }
        }
    }

    #[test]
    fn voices_are_deterministic() {
        assert_eq!(voices(), voices());
    }

    #[test]
    fn every_voice_starts_and_ends_near_zero() {
        for (drum, voice) in Drum::ALL.iter().zip(voices().iter()) {
            let first = voice.first().copied().unwrap();
            let last = voice.last().copied().unwrap();
            assert!(
                first.abs() < 0.01,
                "{drum:?} starts at {first}, which would click",
            );
            assert!(
                last.abs() < 0.01,
                "{drum:?} ends at {last}, which would click",
            );
        }
    }

    #[test]
    fn the_oddity_kick_is_audible_above_the_sub_bass() {
        let rendered = voices();
        let kick = &rendered[Drum::Kick.index()];
        let share = share_above(kick, 200.0);
        assert!(
            share >= 0.10,
            "the kick keeps only {:.1}% of its level above 200 Hz",
            share * 100.0
        );
    }
}
