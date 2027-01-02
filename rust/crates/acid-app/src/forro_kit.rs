//! The `Forro` factory kit: sixteen self-authored forró percussion voices.
//!
//! Nothing here touches a recording. Every sample is synthesised deterministically from acid-core's own
//! oscillators, filters and envelopes plus a fixed-seed noise generator: two calls to [`voices`] are
//! sample-for-sample equal, and the committed WAVs in `kits/forro/` are written from this module by
//! `examples/forro_samples.rs`.

use acid_core::drums::{Drum, FilterKind};
use acid_core::envelope::Envelope;
use acid_core::filter::{LadderFilter, MultimodeFilter};
use acid_core::oscillator::{Oscillator, Waveform};

/// The rate every Forró voice is rendered and written at.
pub const RATE: f32 = 44_100.0;
/// The longest any Forró voice may be, in seconds: the drum machine's per-voice ceiling.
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
pub(crate) struct Noise(u32);

impl Noise {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    pub(crate) fn next(&mut self) -> f32 {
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

/// An exponential-decay filtered noise burst, seeded deterministically.
fn noise_burst(
    seconds: f32,
    cutoff_hz: f32,
    resonance: f32,
    kind: FilterKind,
    decay: f32,
    seed: u32,
) -> Vec<f32> {
    let mut out = vec![0.0f32; frames(seconds)];
    let mut noise = Noise::new(seed);
    let mut filter = MultimodeFilter::new(RATE);
    filter.set_kind(kind);
    filter.set_cutoff_hz(cutoff_hz);
    filter.set_resonance(resonance);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        *sample = filter.process(noise.next()) * (-t / decay).exp();
    }
    out
}

/// A pitched oscillator with an exponential pitch sweep, a ladder filter and a percussive envelope.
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

/// A zabumba mallet on an open head: a deep skin body, a low partial and a bright stick click so a
/// small speaker hears the attack above 200 Hz.
fn kick() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.52)];
    let mut body = Oscillator::new(RATE);
    body.set_waveform(Waveform::Triangle);
    let mut filter = LadderFilter::new(RATE);
    filter.set_cutoff_hz(760.0);
    filter.set_resonance(0.35);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.6);
    envelope.set_decay_seconds(0.42);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(40.0);
    envelope.gate_on();
    let mut sub = Oscillator::new(RATE);
    sub.set_waveform(Waveform::Sine);
    let mut click = Noise::new(0x0f0e_0001);
    let mut click_filter = MultimodeFilter::new(RATE);
    click_filter.set_kind(FilterKind::Band);
    click_filter.set_cutoff_hz(1_500.0);
    click_filter.set_resonance(0.45);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        body.set_frequency(58.0 + 90.0 * (-t / 0.045).exp());
        sub.set_frequency(86.0 + 70.0 * (-t / 0.060).exp());
        let tone = filter.process(body.next_sample()) * envelope.next();
        let low = sub.next_sample() * (-t / 0.30).exp() * 0.35;
        let attack = click_filter.process(click.next()) * (-t / 0.012).exp() * 0.85;
        *sample = tone + low + attack;
    }
    finish(out)
}

/// A bacalhau: two wooden sticks clapped together with a rattling buzz and a woody crack.
fn snare() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.24)];
    let mut noise = Noise::new(0x0f0e_0002);
    let mut band = MultimodeFilter::new(RATE);
    band.set_kind(FilterKind::Band);
    band.set_cutoff_hz(2_100.0);
    band.set_resonance(0.55);
    let mut wood = Oscillator::new(RATE);
    wood.set_waveform(Waveform::Triangle);
    wood.set_frequency(310.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.5);
    envelope.set_decay_seconds(0.12);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(15.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let buzz = 0.65 + 0.35 * (std::f32::consts::TAU * 68.0 * t).sin().signum();
        let stick = band.process(noise.next()) * buzz;
        let body = wood.next_sample() * 0.35 * (-t / 0.035).exp();
        let crack = noise.next() * 0.25 * (-t / 0.008).exp();
        *sample = (stick + body + crack) * envelope.next();
    }
    finish(out)
}

/// The zabumba rim/telega: a hard wooden tick from two inharmonic squares and a breath of noise.
fn rim() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.09)];
    let mut low = Oscillator::new(RATE);
    low.set_waveform(Waveform::Square);
    low.set_frequency(680.0);
    let mut high = Oscillator::new(RATE);
    high.set_waveform(Waveform::Square);
    high.set_frequency(1_740.0);
    let mut filter = MultimodeFilter::new(RATE);
    filter.set_kind(FilterKind::Band);
    filter.set_cutoff_hz(1_200.0);
    filter.set_resonance(0.4);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.3);
    envelope.set_decay_seconds(0.032);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(8.0);
    envelope.gate_on();
    let mut noise = Noise::new(0x0f0e_0003);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let tick = low.next_sample() * 0.5 + high.next_sample() * 0.5;
        let air = noise.next() * (-t / 0.003).exp() * 0.35;
        *sample = filter.process(tick) * envelope.next() + air;
    }
    finish(out)
}

/// Palmas: a group of handclaps, four band-passed bursts with the last one blooming into a tail.
fn clap() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.30)];
    let starts = [0.0f32, 0.010, 0.020, 0.032];
    let mut noise = Noise::new(0x0f0e_0004);
    let mut bands: Vec<MultimodeFilter> = (0..starts.len())
        .map(|_| {
            let mut band = MultimodeFilter::new(RATE);
            band.set_kind(FilterKind::Band);
            band.set_cutoff_hz(1_450.0);
            band.set_resonance(0.75);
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
                0.075
            } else {
                0.010
            };
            value += bands[burst].process(noise.next()) * (-local / tau).exp();
        }
        *sample = value;
    }
    finish(out)
}

/// Triangle closed: a short high metallic ring of inharmonic partials over a breath of foil.
fn closed_hat() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.12)];
    let mut noise = Noise::new(0x0f0e_0005);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(7_000.0);
    high.set_resonance(0.4);
    let mut a = Oscillator::new(RATE);
    a.set_waveform(Waveform::Square);
    a.set_frequency(4_250.0);
    let mut b = Oscillator::new(RATE);
    b.set_waveform(Waveform::Square);
    b.set_frequency(6_650.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.3);
    envelope.set_decay_seconds(0.055);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(6.0);
    envelope.gate_on();
    for sample in &mut out {
        let foil = high.process(noise.next());
        let metal = a.next_sample() * b.next_sample();
        *sample = (foil * 0.6 + metal * 0.5) * envelope.next();
    }
    finish(out)
}

/// Triangle open: the same metallic family ringing three times as long with a gentle flutter.
fn open_hat() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.48)];
    let mut noise = Noise::new(0x0f0e_0006);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(6_200.0);
    high.set_resonance(0.45);
    let mut a = Oscillator::new(RATE);
    a.set_waveform(Waveform::Square);
    a.set_frequency(3_950.0);
    let mut b = Oscillator::new(RATE);
    b.set_waveform(Waveform::Square);
    b.set_frequency(6_100.0);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.8);
    envelope.set_decay_seconds(0.38);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(30.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let flutter = 0.78 + 0.22 * (std::f32::consts::TAU * 17.0 * t).sin();
        let foil = high.process(noise.next());
        let metal = a.next_sample() * b.next_sample();
        *sample = (foil * 0.55 + metal * 0.5) * envelope.next() * flutter;
    }
    finish(out)
}

/// Closed/muted zabumba mallet: a damped low thud with a short skin attack.
fn low_tom() -> Vec<f32> {
    let mut out = swept_tone(
        0.24,
        Waveform::Triangle,
        150.0,
        92.0,
        0.030,
        520.0,
        0.35,
        0.14,
        0.5,
    );
    let tick = noise_burst(0.24, 300.0, 0.35, FilterKind::Band, 0.010, 0x0f0e_0007);
    for (sample, tick) in out.iter_mut().zip(tick) {
        *sample += tick * 0.18;
    }
    finish(out)
}

/// Medium zabumba mallet: a rounder low-mid stroke.
fn mid_tom() -> Vec<f32> {
    let mut out = swept_tone(
        0.30,
        Waveform::Triangle,
        225.0,
        135.0,
        0.032,
        700.0,
        0.35,
        0.19,
        0.6,
    );
    let tick = noise_burst(0.30, 600.0, 0.4, FilterKind::Band, 0.008, 0x0f0e_0008);
    for (sample, tick) in out.iter_mut().zip(tick) {
        *sample += tick * 0.22;
    }
    finish(out)
}

/// High stick/slap: a tight high stroke with a bright wooden slap.
fn high_tom() -> Vec<f32> {
    let mut out = swept_tone(
        0.18,
        Waveform::Triangle,
        390.0,
        240.0,
        0.018,
        1_100.0,
        0.35,
        0.10,
        0.5,
    );
    let slap = noise_burst(0.18, 2_200.0, 0.45, FilterKind::Band, 0.006, 0x0f0e_0009);
    for (sample, slap) in out.iter_mut().zip(slap) {
        *sample += slap * 0.45;
    }
    finish(out)
}

/// A long triangle bell: three inharmonic ring-mod partials, a high shimmer and a slow flutter.
fn crash() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.6)];
    let mut noise = Noise::new(0x0f0e_000a);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(4_200.0);
    high.set_resonance(0.5);
    let partials = [(3_120.0, 4_710.0), (4_280.0, 6_640.0), (5_540.0, 7_930.0)];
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
    envelope.set_attack_ms(1.5);
    envelope.set_decay_seconds(0.55);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(50.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let shimmer = high.process(noise.next());
        let mut bell = 0.0;
        for (a, b) in &mut osc {
            bell += a.next_sample() * b.next_sample();
        }
        let flutter = 0.75 + 0.25 * (std::f32::consts::TAU * 11.0 * t).sin();
        *sample = (shimmer * 0.45 + bell * 0.32 * flutter) * envelope.next();
    }
    finish(out)
}

/// Triangle open, alternate: two ring-mod partials with a shorter, softer bell tail.
fn ride() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.44)];
    let mut noise = Noise::new(0x0f0e_000b);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(5_200.0);
    high.set_resonance(0.5);
    let partials = [(3_710.0, 5_180.0), (4_660.0, 6_240.0)];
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
    envelope.set_attack_ms(1.0);
    envelope.set_decay_seconds(0.32);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(35.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let shimmer = high.process(noise.next());
        let mut bell = 0.0;
        for (a, b) in &mut osc {
            bell += a.next_sample() * b.next_sample();
        }
        let flutter = 0.8 + 0.2 * (std::f32::consts::TAU * 14.0 * t).sin();
        *sample = (shimmer * 0.35 + bell * 0.35 * flutter) * envelope.next();
    }
    finish(out)
}

/// Agogô: two ringing metal bells in a wobbling band.
fn cowbell() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.36)];
    let mut low = Oscillator::new(RATE);
    low.set_waveform(Waveform::Square);
    low.set_frequency(780.0);
    let mut high = Oscillator::new(RATE);
    high.set_waveform(Waveform::Square);
    high.set_frequency(1_240.0);
    let mut band = MultimodeFilter::new(RATE);
    band.set_kind(FilterKind::Band);
    band.set_cutoff_hz(1_800.0);
    band.set_resonance(0.6);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(0.5);
    envelope.set_decay_seconds(0.30);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(20.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let wobble = 1.0 + 0.03 * (std::f32::consts::TAU * 5.0 * t).sin();
        low.set_frequency(780.0 * wobble);
        high.set_frequency(1_240.0 * wobble);
        let ring = (low.next_sample() + high.next_sample()) * 0.5;
        *sample = band.process(ring) * envelope.next();
    }
    finish(out)
}

/// Pandeiro open: a low skin tone under a bright jingle ring.
fn low_conga() -> Vec<f32> {
    let mut out = swept_tone(
        0.38,
        Waveform::Triangle,
        230.0,
        155.0,
        0.025,
        900.0,
        0.3,
        0.22,
        0.7,
    );
    let mut noise = Noise::new(0x0f0e_000c);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(6_000.0);
    high.set_resonance(0.55);
    let mut a = Oscillator::new(RATE);
    a.set_waveform(Waveform::Square);
    a.set_frequency(5_300.0);
    let mut b = Oscillator::new(RATE);
    b.set_waveform(Waveform::Square);
    b.set_frequency(7_100.0);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let jingle = high.process(noise.next()) * 0.6 + a.next_sample() * b.next_sample() * 0.2;
        *sample += jingle * (-t / 0.18).exp();
    }
    finish(out)
}

/// Pandeiro muted: a short jingle chop with a small skin tick, the hand damping the ring.
fn high_conga() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.12)];
    let mut noise = Noise::new(0x0f0e_000d);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(7_000.0);
    high.set_resonance(0.5);
    let mut skin = Oscillator::new(RATE);
    skin.set_waveform(Waveform::Triangle);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        skin.set_frequency(240.0 + 80.0 * (-t / 0.012).exp());
        let jingle = high.process(noise.next()) * (-t / 0.040).exp() * 0.85;
        let tap = skin.next_sample() * (-t / 0.030).exp() * 0.5;
        *sample = jingle + tap;
    }
    finish(out)
}

/// A woodblock/clave: a hard wooden ping from two descending sine partials and a click.
fn clave() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.16)];
    let mut high = Oscillator::new(RATE);
    high.set_waveform(Waveform::Sine);
    let mut low = Oscillator::new(RATE);
    low.set_waveform(Waveform::Sine);
    let mut noise = Noise::new(0x0f0e_000e);
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        high.set_frequency(1_450.0 + 700.0 * (-t / 0.020).exp());
        low.set_frequency(1_050.0 + 400.0 * (-t / 0.015).exp());
        let ping = high.next_sample() * (-t / 0.045).exp();
        let knock = low.next_sample() * (-t / 0.030).exp() * 0.4;
        let click = noise.next() * (-t / 0.004).exp() * 0.35;
        *sample = ping + knock + click;
    }
    finish(out)
}

/// Ganzá: a metal shaker of high-passed noise chopped into deterministic grains with jittered levels.
fn shaker() -> Vec<f32> {
    let mut out = vec![0.0f32; frames(0.26)];
    let mut noise = Noise::new(0x0f0e_000f);
    let mut high = MultimodeFilter::new(RATE);
    high.set_kind(FilterKind::High);
    high.set_cutoff_hz(5_600.0);
    high.set_resonance(0.35);
    let mut envelope = Envelope::new(RATE);
    envelope.set_attack_ms(1.0);
    envelope.set_decay_seconds(0.24);
    envelope.set_sustain(0.0);
    envelope.set_release_ms(20.0);
    envelope.gate_on();
    for (index, sample) in out.iter_mut().enumerate() {
        let t = index as f32 / RATE;
        let position = t * 64.0;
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

    /// The share of a sample's RMS that survives a two-pole high-pass at `hz`.
    fn share_above(samples: &[f32], rate: f32, hz: f32) -> f32 {
        let rc = 1.0 / (std::f32::consts::TAU * hz);
        let a = rc / (rc + 1.0 / rate);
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
    fn voices_are_deterministic() {
        assert_eq!(voices(), voices());
    }

    #[test]
    fn sixteen_voices_are_nonempty_bounded_audible_and_finite() {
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
    fn every_voice_starts_and_ends_near_zero() {
        for (drum, voice) in Drum::ALL.iter().zip(voices().iter()) {
            let first = voice.first().copied().unwrap();
            let last = voice.last().copied().unwrap();
            assert!(
                first.abs() < 0.01,
                "{drum:?} starts at {first}, which would click"
            );
            assert!(
                last.abs() < 0.01,
                "{drum:?} ends at {last}, which would click"
            );
        }
    }

    #[test]
    fn the_kick_is_audible_above_the_sub_bass() {
        let kick = &voices()[Drum::Kick.index()];
        let share = share_above(kick, RATE, 200.0);
        assert!(
            share >= 0.10,
            "the kick keeps only {:.1}% of its level above 200 Hz, which a small speaker will not sound",
            share * 100.0
        );
    }
}
