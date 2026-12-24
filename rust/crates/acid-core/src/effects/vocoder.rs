//! The console's `VOCODER`: a 16-band analysis/synthesis filter bank, mono in and stereo out, nothing allocated after `new`.
//!
//! The carrier is the device the effect sits on; the modulator is chosen by [`ModSource`] from the mixer's key slice
//! (`Device`) or a looped sample (`Sample`). A `Device` key that is empty or shorter than the block falls back to the
//! carrier's own input, so `Device` with no key is self-modulation — the mixer's `SELF`. Each band's modulator energy is
//! followed by a one-pole envelope and used to weight the carrier's band-passed copy in the same band, so a held chord
//! takes on the modulator's spectral shape.
//!
//! **Level matching.** The raw sum of two band-limited signals loses power (each band-pass cuts the other side's energy),
//! which is the classic "vocoder swallowed the carrier" bug. Each band's envelope is compensated by its own filter's noise
//! bandwidth and the set is normalised so the strongest band passes at unity: a tone modulator therefore outputs the
//! carrier's band at the carrier's own level, and a broadband modulator keeps the bank's own gain. The dry half of `MIX`
//! blends the untouched carrier back in, and `MIX` at zero is the carrier through; `off` is exact silence.

use std::sync::Arc;

use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::reverb::SILENCE;

/// How many bands the bank has, fixed rather than a knob: 16 log-spaced bands resolve speech formants.
pub const BANDS: usize = 16;

/// The lowest band's centre.
pub const LO_HZ: f32 = 80.0;

/// The highest band's centre.
pub const HI_HZ: f32 = 8000.0;

/// How far `SHIFT` moves the analysis centres at either end of its travel, in octaves.
pub const MAX_SHIFT_OCTAVES: f32 = 1.0;

/// The band-pass Q at the left end of `RES`: wide skirts, so a lone note leaks through its neighbours.
pub const MIN_Q: f32 = 2.0;

/// The band-pass Q at the right end of `RES`: narrow, ringing bands that shape a lone note.
pub const MAX_Q: f32 = 12.0;

/// The band-pass Q a fresh vocoder starts with — slightly narrower than the matched `f0 / bandwidth` so adjacent bands
/// stay distinct while their skirts still overlap enough to pass a continuous spectrum.
pub const DEFAULT_Q: f32 = 4.0;

/// The shortest envelope follower attack, in milliseconds: `ATTACK` at its left end follows a step almost at once.
pub const MIN_ATTACK_MS: f32 = 5.0;

/// The longest envelope follower attack, in milliseconds: `ATTACK` at its right end lets a modulator swell in.
pub const MAX_ATTACK_MS: f32 = 200.0;

/// The attack a fresh vocoder starts with, in milliseconds: symmetric with the default release.
pub const DEFAULT_ATTACK_MS: f32 = 20.0;

/// The shortest envelope follower time constant, in milliseconds: `RELEASE` at its left end tracks the modulator
/// tightly, so a consonant articulates.
pub const MIN_ENVELOPE_MS: f32 = 5.0;

/// The longest envelope follower time constant, in milliseconds: `RELEASE` at its right end smooths the modulator into a
/// legato smear.
pub const MAX_ENVELOPE_MS: f32 = 200.0;

/// The release a fresh vocoder starts with, in milliseconds — a little over 20 ms, the sound the fixed follower had
/// before `RELEASE` existed.
pub const DEFAULT_ENVELOPE_MS: f32 = 20.0;

/// Below this compensated amplitude the modulator is treated as silent, so a floating-point quiet run does not get
/// normalised up to full level.
const ENVELOPE_FLOOR: f32 = 1e-4;

/// How many consecutive near-silent output samples make a dead return — the compressor's and reverb's run.
const SILENT_RUN: usize = 512;

/// Which slice is the vocoder's modulator.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum ModSource {
    /// The mixer's key slice — the compressor's sidechain seam. An empty or short key falls back to the carrier's own
    /// input, so `Device` with no key listens to the carrier itself.
    #[default]
    Device,
    /// The looped sample stored in the engine.
    Sample,
}

impl ModSource {
    /// Every source, in the order the `SOURCE` key passes them.
    pub const ALL: [ModSource; 2] = [ModSource::Device, ModSource::Sample];

    /// Where this source sits in [`Self::ALL`].
    pub fn index(self) -> u8 {
        Self::ALL
            .iter()
            .position(|source| *source == self)
            .expect("every source is in ALL") as u8
    }

    /// The source at `index`, clamped to the catalogue.
    pub fn from_index(index: u8) -> Self {
        Self::ALL[(index as usize).min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption for this source.
    pub fn label(self) -> &'static str {
        match self {
            ModSource::Device => "DEVICE",
            ModSource::Sample => "SAMPLE",
        }
    }

    /// The source nearest a knob position: rounded so the two detents divide the travel evenly and the knob can never
    /// rest between two sources; a position past either end clamps to that end.
    pub fn from_position(position: f32) -> Self {
        let last = (Self::ALL.len() - 1) as f32;
        Self::from_index((position.clamp(0.0, 1.0) * last).round() as u8)
    }
}

/// The 16 band centres, log-spaced from [`LO_HZ`] to [`HI_HZ`], lowest first.
pub fn band_centres() -> [f32; BANDS] {
    let mut centres = [0.0; BANDS];
    for (i, centre) in centres.iter_mut().enumerate() {
        let t = i as f32 / (BANDS - 1) as f32;
        *centre = LO_HZ * (HI_HZ / LO_HZ).powf(t);
    }
    centres
}

/// A normalised 2nd-order band-pass biquad (RBJ constant-0 dB-peak) in transposed direct form II.
#[derive(Copy, Clone, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    /// Direct-form-II-transposed state.
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// A band-pass at `hz` with quality `q`. The frequency is clamped just below Nyquist so a low sample rate never
    /// produces unstable coefficients.
    fn bandpass(hz: f32, q: f32, sample_rate: f32) -> Self {
        let hz = hz.clamp(10.0, sample_rate * 0.45);
        let w0 = std::f32::consts::TAU * hz / sample_rate;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Retune to a new band-pass, keeping the filter's history so a shift change bends rather than clicks.
    fn retune(&mut self, hz: f32, q: f32, sample_rate: f32) {
        let history = (self.z1, self.z2);
        *self = Self::bandpass(hz, q, sample_rate);
        self.z1 = history.0;
        self.z2 = history.1;
    }

    /// The band's noise bandwidth as a fraction of Nyquist: `π f0 / (Q fs)` for this constant-Q band-pass.
    fn bandwidth_fraction(hz: f32, q: f32, sample_rate: f32) -> f32 {
        let hz = hz.clamp(10.0, sample_rate * 0.45);
        (std::f32::consts::PI * hz / (q * sample_rate)).max(1e-6)
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// A one-pole coefficient for a time constant in milliseconds.
fn coefficient(ms: f32, sample_rate: f32) -> f32 {
    let samples = (ms * 0.001 * sample_rate).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(0.0, 1.0)
}

/// A 16-band vocoder: one analysis bank for the modulator, one synthesis bank for the carrier, and 16 envelope followers.
pub struct Vocoder {
    sample_rate: f32,
    on: bool,
    source: ModSource,
    mix: f32,
    /// The analysis-centre shift in octaves, `-MAX_SHIFT_OCTAVES..=MAX_SHIFT_OCTAVES`.
    shift_octaves: f32,
    /// The band-pass Q shared by every band, `MIN_Q..=MAX_Q`, log-spaced by `RES`.
    q: f32,
    /// Modulator analysis bank, centred at `band_centres()[i] * 2^shift_octaves`.
    analysis: [Biquad; BANDS],
    /// Carrier synthesis bank, fixed at `band_centres()`.
    synthesis: [Biquad; BANDS],
    /// Rectified one-pole envelope of each analysis band.
    mod_env: [f32; BANDS],
    /// Per-analysis-band `1 / sqrt(bandwidth_fraction)`, the level-matching compensation.
    analysis_norm: [f32; BANDS],
    /// The envelope follower's one-pole coefficient while the modulator rises.
    attack_coeff: f32,
    /// The envelope follower's one-pole coefficient while the modulator falls.
    release_coeff: f32,
    /// The looped modulator sample for [`ModSource::Sample`].
    sample: Option<Arc<[f32]>>,
    /// Where the looped sample is reading from.
    playhead: usize,
    /// How many consecutive samples the output has been below [`SILENCE`].
    quiet: usize,
}

impl Vocoder {
    /// A vocoder at `sample_rate`, switched off. The two filter banks, the envelope followers and the level-matching
    /// table are laid out here; `process` allocates nothing.
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sample_rate.max(1.0);
        let centres = band_centres();
        let mut synthesis = [Biquad::default(); BANDS];
        for (band, &hz) in synthesis.iter_mut().zip(centres.iter()) {
            *band = Biquad::bandpass(hz, DEFAULT_Q, sample_rate);
        }
        let mut vocoder = Self {
            sample_rate,
            on: false,
            source: ModSource::Device,
            mix: 0.0,
            shift_octaves: 0.0,
            q: DEFAULT_Q,
            analysis: [Biquad::default(); BANDS],
            synthesis,
            mod_env: [0.0; BANDS],
            analysis_norm: [0.0; BANDS],
            attack_coeff: coefficient(DEFAULT_ATTACK_MS, sample_rate),
            release_coeff: coefficient(DEFAULT_ENVELOPE_MS, sample_rate),
            sample: None,
            playhead: 0,
            quiet: SILENT_RUN,
        };
        vocoder.retune_analysis();
        vocoder
    }

    /// Set the analysis bank's centres for the current shift and Q: band `i` analyses
    /// `band_centres()[i] * 2^shift_octaves`.
    fn retune_analysis(&mut self) {
        let factor = 2f32.powf(self.shift_octaves);
        let centres = band_centres();
        for ((band, norm), &centre) in self
            .analysis
            .iter_mut()
            .zip(self.analysis_norm.iter_mut())
            .zip(centres.iter())
        {
            let hz = centre * factor;
            band.retune(hz, self.q, self.sample_rate);
            *norm = 1.0 / Biquad::bandwidth_fraction(hz, self.q, self.sample_rate).sqrt();
        }
    }

    /// Set the synthesis bank's bands to the current Q. The centres never move.
    fn retune_synthesis(&mut self) {
        let centres = band_centres();
        for (band, &centre) in self.synthesis.iter_mut().zip(centres.iter()) {
            band.retune(centre, self.q, self.sample_rate);
        }
    }

    /// The source, `MIX` (0 = dry carrier, 1 = wet vocoded), `SHIFT` (`0…1`, centred at no shift and ±1 octave at the
    /// ends), `RELEASE` (the envelope follower's fall time, log-spaced from [`MIN_ENVELOPE_MS`] to
    /// [`MAX_ENVELOPE_MS`]), `q` (the band-pass sharpness, log-spaced from [`MIN_Q`] to [`MAX_Q`]) and `attack` (the
    /// envelope follower's rise time, log-spaced from [`MIN_ATTACK_MS`] to [`MAX_ATTACK_MS`]), read once a block.
    ///
    /// Switching off forgets the filters and envelopes: a vocoder has no tail worth keeping.
    #[allow(clippy::too_many_arguments)] // one argument per face control, in the catalogue's order
    pub fn set(
        &mut self,
        on: bool,
        source: ModSource,
        mix: f32,
        shift: f32,
        release: f32,
        q: f32,
        attack: f32,
    ) {
        if !on {
            self.reset_state();
        }
        self.on = on;
        self.source = source;
        self.mix = mix.clamp(0.0, 1.0);
        let shift_octaves = (shift.clamp(0.0, 1.0) - 0.5) * 2.0 * MAX_SHIFT_OCTAVES;
        let q = MIN_Q * (MAX_Q / MIN_Q).powf(q.clamp(0.0, 1.0));
        let q_changed = q != self.q;
        let shift_changed = shift_octaves != self.shift_octaves;
        if q_changed || shift_changed {
            self.q = q;
            self.shift_octaves = shift_octaves;
            self.retune_analysis();
            if q_changed {
                self.retune_synthesis();
            }
        }
        let attack_ms =
            MIN_ATTACK_MS * (MAX_ATTACK_MS / MIN_ATTACK_MS).powf(attack.clamp(0.0, 1.0));
        self.attack_coeff = coefficient(attack_ms, self.sample_rate);
        let release_ms =
            MIN_ENVELOPE_MS * (MAX_ENVELOPE_MS / MIN_ENVELOPE_MS).powf(release.clamp(0.0, 1.0));
        self.release_coeff = coefficient(release_ms, self.sample_rate);
    }

    /// Swap the looped modulator and restart it from the top. `None` is a silent modulator.
    pub fn set_sample(&mut self, sample: Option<Arc<[f32]>>) {
        self.sample = sample;
        self.playhead = 0;
    }

    /// Mono in, stereo out. `key` is the `Device` modulator: an empty or short key falls back to the carrier's own input
    /// (self-modulation), and `Sample` ignores `key`. The input and both output slices are read to the shortest of them.
    pub fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let keyed = key.len() >= n;
        let mix = self.mix;
        let (attack_coeff, release_coeff) = (self.attack_coeff, self.release_coeff);
        let mut playhead = self.playhead;
        let mut weights = [0.0f32; BANDS];
        for i in 0..n {
            let modulator = match self.source {
                ModSource::Device => {
                    if keyed {
                        key[i]
                    } else {
                        input[i]
                    }
                }
                ModSource::Sample => match self.sample.as_deref() {
                    Some(sample) if !sample.is_empty() => {
                        let value = sample[playhead];
                        playhead += 1;
                        if playhead >= sample.len() {
                            playhead = 0;
                        }
                        value
                    }
                    Some(_) | None => 0.0,
                },
            };

            for (band, env) in self.analysis.iter_mut().zip(self.mod_env.iter_mut()) {
                let filtered = band.process(modulator);
                let detect = filtered.abs();
                let coeff = if detect > *env {
                    attack_coeff
                } else {
                    release_coeff
                };
                *env += coeff * (detect - *env);
            }

            // Bandwidth-compensated envelopes, normalised so the strongest band passes at unity: the vocoded sum holds
            // the carrier's own level instead of losing it in the band-passes.
            let mut env_max = 0.0f32;
            for ((weight, &env), &norm) in weights
                .iter_mut()
                .zip(self.mod_env.iter())
                .zip(self.analysis_norm.iter())
            {
                let compensated = env * norm;
                *weight = compensated;
                if compensated > env_max {
                    env_max = compensated;
                }
            }
            let inv = if env_max > ENVELOPE_FLOOR {
                1.0 / env_max
            } else {
                0.0
            };
            let mut wet = 0.0f32;
            for (weight, band) in weights.iter().zip(self.synthesis.iter_mut()) {
                let filtered = band.process(input[i]);
                wet += (weight * inv) * filtered;
            }

            let out = wet * mix + input[i] * (1.0 - mix);
            out_l[i] = out;
            out_r[i] = out;
            if out.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
        self.playhead = playhead;
    }

    /// Whether the next block would be exact silence: the output has been below [`SILENCE`] for a run of samples.
    pub fn is_silent(&self) -> bool {
        self.quiet >= SILENT_RUN
    }

    /// Forget the filters, envelopes and playhead. The controls and the sample are left alone.
    pub fn clear(&mut self) {
        self.reset_state();
    }

    fn reset_state(&mut self) {
        for band in self.analysis.iter_mut() {
            band.reset();
        }
        for band in self.synthesis.iter_mut() {
            band.reset();
        }
        self.mod_env = [0.0; BANDS];
        self.playhead = 0;
        self.quiet = SILENT_RUN;
    }
}

// The trait methods delegate to the inherent ones above, as the compressor's do — the inherent
// methods win by precedence, so these delegate rather than recurse.
impl Effect for Vocoder {
    fn set(&mut self, p: &EffectParams) {
        self.set(
            p.on,
            ModSource::from_position(p.knobs[0]),
            p.knobs[1],
            p.knobs[2],
            p.knobs[3],
            p.knobs[4],
            p.knobs[5],
        ); // knobs: SOURCE, MIX, SHIFT, RELEASE, RES, ATTACK
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx) {
        self.process(input, ctx.key, out_l, out_r); // ctx.key is the DEVICE modulator, or empty
    }
    fn is_silent(&self) -> bool {
        self.is_silent()
    }
    fn clear(&mut self) {
        self.clear()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(freq: f32, amplitude: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| {
                let t = i as f32 / SR;
                amplitude * (std::f32::consts::TAU * freq * t).sin()
            })
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
    }

    fn run(vocoder: &mut Vocoder, input: &[f32], key: &[f32]) -> Vec<f32> {
        let mut left = vec![0.0; input.len()];
        let mut right = vec![0.0; input.len()];
        vocoder.process(input, key, &mut left, &mut right);
        left
    }

    fn argmax_band(envs: &[f32; BANDS]) -> usize {
        let mut best = 0;
        for (i, &env) in envs.iter().enumerate() {
            if env > envs[best] {
                best = i;
            }
        }
        best
    }

    #[test]
    fn band_centres_are_log_spaced_and_cover_the_range() {
        assert_eq!(BANDS, 16);
        let centres = band_centres();
        assert!((centres[0] - LO_HZ).abs() < 1e-3);
        assert!((centres[BANDS - 1] - HI_HZ).abs() < 0.5);
        let ratio = centres[1] / centres[0];
        for (i, &hz) in centres.iter().enumerate() {
            assert!((LO_HZ..=HI_HZ).contains(&hz), "band {i} out of range: {hz}");
            if i > 0 {
                assert!(hz > centres[i - 1], "centres must increase");
                let step = hz / centres[i - 1];
                assert!(
                    (step - ratio).abs() / ratio < 1e-3,
                    "band {i} step {step} differs from {ratio}"
                );
            }
        }
    }

    #[test]
    fn a_modulator_at_one_band_lights_that_band_and_not_its_neighbours() {
        let centres = band_centres();
        let band = 8;
        let n = 4_800;
        let key = sine(centres[band], 1.0, n);
        let input = vec![0.0; n];
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        run(&mut vocoder, &input, &key);
        assert_eq!(argmax_band(&vocoder.mod_env), band);
        assert!(vocoder.mod_env[band] > 2.0 * vocoder.mod_env[band - 1]);
        assert!(vocoder.mod_env[band] > 2.0 * vocoder.mod_env[band + 1]);
    }

    #[test]
    fn a_static_modulator_renders_non_silence_at_the_carrier_level() {
        let centres = band_centres();
        let n = 9_600;
        let input = sine(centres[8], 0.5, n);
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut vocoder, &input, &[]);
        let settled = &out[n / 2..];
        assert!(!vocoder.is_silent());
        let input_rms = rms(&input[n / 2..]);
        let out_rms = rms(settled);
        assert!(out_rms > 0.0);
        assert!(
            out_rms > 0.5 * input_rms && out_rms < 1.5 * input_rms,
            "vocoded level {out_rms} should hold carrier level {input_rms}"
        );
    }

    #[test]
    fn off_renders_exact_silence() {
        let input = sine(band_centres()[4], 0.8, 1_024);
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(false, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let mut left = vec![1.0; input.len()];
        let mut right = vec![1.0; input.len()];
        vocoder.process(&input, &[], &mut left, &mut right);
        assert!(left.iter().all(|&s| s == 0.0));
        assert!(right.iter().all(|&s| s == 0.0));
        assert!(vocoder.is_silent());
    }

    #[test]
    fn sample_loops_the_whole_file() {
        let centres = band_centres();
        let loop_len = 256;
        let sample: Arc<[f32]> = Arc::from(sine(centres[4], 0.5, loop_len));
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Sample, 1.0, 0.5, 0.4, 0.4, 0.4);
        vocoder.set_sample(Some(sample));
        let n = 2_048;
        let input = sine(centres[4], 0.5, n);
        let out = run(&mut vocoder, &input, &[]);
        // The playhead wrapped around the 256-sample file a whole number of times.
        assert_eq!(vocoder.playhead, 0);
        // It is still sounding after the first pass through the file.
        assert!(rms(&out[n / 2..]) > 0.0);
        let more = sine(centres[4], 0.5, 100);
        run(&mut vocoder, &more, &[]);
        assert_eq!(vocoder.playhead, 100);

        // No sample is a silent modulator: on a clean engine, MIX=1 gives exact zero.
        let mut empty = Vocoder::new(SR);
        empty.set(true, ModSource::Sample, 1.0, 0.5, 0.4, 0.4, 0.4);
        empty.set_sample(None);
        assert_eq!(empty.playhead, 0);
        let out = run(&mut empty, &input, &[]);
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn device_follows_key_and_not_input() {
        let centres = band_centres();
        let n = 4_800;
        let input = sine(centres[4], 0.5, n);

        // Same carrier, key in the carrier's band: loud output, envelope on the carrier's band.
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut vocoder, &input, &sine(centres[4], 1.0, n));
        assert_eq!(argmax_band(&vocoder.mod_env), 4);
        let strong = rms(&out[n / 2..]);
        assert!(strong > 0.05);

        // Same carrier, key in a distant band: the envelope follows the key, not the input, and the carrier's own band
        // is barely passed.
        let mut shifted = Vocoder::new(SR);
        shifted.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let weak_out = run(&mut shifted, &input, &sine(centres[12], 1.0, n));
        assert_eq!(argmax_band(&shifted.mod_env), 12);
        let weak = rms(&weak_out[n / 2..]);
        assert!(weak < 0.25 * strong, "weak {weak} strong {strong}");

        // An empty key is not a silent modulator: the `Device` arm falls back to the carrier's own input, so the
        // envelope sits on the input's band and `MIX=1` still sounds.
        let mut unkeyed = Vocoder::new(SR);
        unkeyed.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut unkeyed, &input, &[]);
        assert_eq!(argmax_band(&unkeyed.mod_env), 4);
        assert!(
            rms(&out[n / 2..]) > 0.0,
            "an empty key falls back to self-modulation"
        );
        // A key shorter than the block is not trusted either: it falls back to the input too.
        let short_key = sine(centres[12], 1.0, 16);
        let mut short = Vocoder::new(SR);
        short.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut short, &input, &short_key);
        assert_eq!(argmax_band(&short.mod_env), 4);
        assert!(rms(&out[n / 2..]) > 0.0);
    }

    #[test]
    fn device_without_a_key_follows_input() {
        let centres = band_centres();
        let n = 4_800;
        let input = sine(centres[6], 0.5, n);

        // With no key the `Device` arm falls back to the input: the envelope sits on the input's band and the vocoded
        // output is non-silent.
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut vocoder, &input, &[]);
        assert_eq!(argmax_band(&vocoder.mod_env), 6);
        assert!(rms(&out[n / 2..]) > 0.05);

        // A silent input with no key is still silence, even when a short key is present.
        let mut silent = Vocoder::new(SR);
        silent.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let out = run(&mut silent, &vec![0.0; n], &sine(centres[6], 1.0, 16));
        assert!(out.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn shift_moves_the_modulator_from_band_n_to_n_plus_k() {
        let centres = band_centres();
        let n = 4_800;
        let key = sine(centres[8], 1.0, n);
        let silent = vec![0.0; n];
        let band_octaves = (centres[1] / centres[0]).log2();
        let shift_per_band = band_octaves / (2.0 * MAX_SHIFT_OCTAVES);

        let peak = |shift: f32| {
            let mut vocoder = Vocoder::new(SR);
            vocoder.set(true, ModSource::Device, 1.0, shift, 0.4, 0.4, 0.4);
            run(&mut vocoder, &silent, &key);
            argmax_band(&vocoder.mod_env)
        };

        assert_eq!(peak(0.5), 8);
        // Upward shift moves the analysis centres up, so the tone lands two bands lower.
        assert_eq!(peak(0.5 + 2.0 * shift_per_band), 6);
        // Downward shift moves it two bands higher.
        assert_eq!(peak(0.5 - 2.0 * shift_per_band), 10);
    }

    #[test]
    fn release_smooths_the_envelope_follower() {
        let centres = band_centres();
        let band = 8;
        // Charge the follower with a tone at the band's centre, then silence the modulator: the release should decide
        // how fast the envelope falls, the attack being the same in both runs.
        let key = sine(centres[band], 1.0, 4_800);
        let silent = vec![0.0; 4_800];
        let residual = |release: f32| {
            let mut vocoder = Vocoder::new(SR);
            vocoder.set(true, ModSource::Device, 1.0, 0.5, release, 0.4, 0.4);
            run(&mut vocoder, &silent, &key);
            let charged = vocoder.mod_env[band];
            assert!(charged > 0.3, "the tone should charge the band: {charged}");
            run(&mut vocoder, &silent[..480], &silent[..480]);
            vocoder.mod_env[band] / charged
        };
        let tight = residual(0.0);
        let slow = residual(1.0);
        assert!(tight > 0.0 && slow > 0.0);
        assert!(
            slow > 2.0 * tight,
            "release 0 should let the envelope fall faster than release 1: tight {tight} slow {slow}"
        );
        // The follower is log-spaced: the left end is `MIN_ENVELOPE_MS`, the right end `MAX_ENVELOPE_MS`.
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.0, 0.4, 0.4);
        assert!((vocoder.release_coeff - coefficient(MIN_ENVELOPE_MS, SR)).abs() < 1e-7);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 1.0, 0.4, 0.4);
        assert!((vocoder.release_coeff - coefficient(MAX_ENVELOPE_MS, SR)).abs() < 1e-7);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let mid = MIN_ENVELOPE_MS * (MAX_ENVELOPE_MS / MIN_ENVELOPE_MS).powf(0.4);
        assert!((vocoder.release_coeff - coefficient(mid, SR)).abs() < 1e-7);
    }

    #[test]
    fn sharper_q_narrows_a_single_band() {
        let centres = band_centres();
        let band = 8;
        let n = 9_600;
        let key = sine(centres[band], 1.0, n);
        let silent = vec![0.0; n];
        let bands = |q: f32| {
            let mut vocoder = Vocoder::new(SR);
            vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, q, 0.4);
            run(&mut vocoder, &silent, &key);
            (
                vocoder.mod_env[band],
                vocoder.mod_env[band - 1],
                vocoder.mod_env[band + 1],
                vocoder.q,
            )
        };
        let (broad_centre, broad_lo, broad_hi, broad_q) = bands(0.0);
        let (sharp_centre, sharp_lo, sharp_hi, sharp_q) = bands(1.0);
        assert!((broad_q - MIN_Q).abs() < 1e-4, "q 0 is MIN_Q: {broad_q}");
        assert!((sharp_q - MAX_Q).abs() < 1e-4, "q 1 is MAX_Q: {sharp_q}");
        // The centre band still passes the tone at full level while its neighbours drop away, so the sharper bank
        // isolates the band.
        assert!(sharp_centre > 0.5, "centre {sharp_centre}");
        assert!(
            sharp_lo < broad_lo && sharp_hi < broad_hi,
            "sharper Q must leak less into the neighbours: lo {sharp_lo} < {broad_lo}, hi {sharp_hi} < {broad_hi}"
        );
        assert!(
            sharp_centre / sharp_lo > 2.0 * (broad_centre / broad_lo),
            "centre/neighbour ratio should rise with Q"
        );
        assert!(
            sharp_centre / sharp_hi > 2.0 * (broad_centre / broad_hi),
            "centre/neighbour ratio should rise with Q"
        );
        // The Q is log-spaced: the ends are `MIN_Q`/`MAX_Q` and the middle follows the curve.
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        let mid = MIN_Q * (MAX_Q / MIN_Q).powf(0.4);
        assert!((vocoder.q - mid).abs() < 1e-4);
        assert!((vocoder.q - DEFAULT_Q).abs() < 0.2, "0.4 is near DEFAULT_Q");
    }

    #[test]
    fn faster_attack_rises_to_a_step_sooner() {
        let centres = band_centres();
        let band = 8;
        let n = 480;
        let key = sine(centres[band], 1.0, n);
        let silent = vec![0.0; n];
        // A step in the modulator at the band's centre: the follower should reach the step sooner the faster its attack,
        // the release being the same in both runs.
        let risen = |attack: f32| {
            let mut vocoder = Vocoder::new(SR);
            vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, attack);
            run(&mut vocoder, &silent, &key);
            vocoder.mod_env[band]
        };
        let fast = risen(0.0);
        let slow = risen(1.0);
        assert!(fast > 0.0 && slow > 0.0);
        assert!(
            fast > 2.0 * slow,
            "attack 0 should rise to the step sooner than attack 1: fast {fast} slow {slow}"
        );
        // The attack is log-spaced: the left end is `MIN_ATTACK_MS`, the right end `MAX_ATTACK_MS`.
        let mut vocoder = Vocoder::new(SR);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.0);
        assert!((vocoder.attack_coeff - coefficient(MIN_ATTACK_MS, SR)).abs() < 1e-7);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 1.0);
        assert!((vocoder.attack_coeff - coefficient(MAX_ATTACK_MS, SR)).abs() < 1e-7);
        let mid = MIN_ATTACK_MS * (MAX_ATTACK_MS / MIN_ATTACK_MS).powf(0.4);
        vocoder.set(true, ModSource::Device, 1.0, 0.5, 0.4, 0.4, 0.4);
        assert!((vocoder.attack_coeff - coefficient(mid, SR)).abs() < 1e-7);
    }

    #[test]
    fn defaults_reproduce_the_fixed_q_and_symmetric_follower() {
        let vocoder = Vocoder::new(SR);
        assert_eq!(vocoder.q, DEFAULT_Q);
        assert!((vocoder.attack_coeff - coefficient(DEFAULT_ATTACK_MS, SR)).abs() < 1e-7);
        assert!((vocoder.release_coeff - coefficient(DEFAULT_ENVELOPE_MS, SR)).abs() < 1e-7);
    }

    #[test]
    fn mod_source_detents_and_index_round_trip() {
        assert_eq!(ModSource::default(), ModSource::Device);
        assert_eq!(ModSource::ALL, [ModSource::Device, ModSource::Sample]);
        assert_eq!(
            ModSource::ALL.map(|source| source.label()),
            ["DEVICE", "SAMPLE"]
        );
        for (i, source) in ModSource::ALL.iter().enumerate() {
            assert_eq!(source.index(), i as u8);
            assert_eq!(ModSource::from_index(i as u8), *source);
        }
        assert_eq!(ModSource::from_index(9), ModSource::Sample);
        assert_eq!(ModSource::from_position(0.0), ModSource::Device);
        assert_eq!(ModSource::from_position(0.49), ModSource::Device);
        assert_eq!(ModSource::from_position(0.51), ModSource::Sample);
        assert_eq!(ModSource::from_position(1.0), ModSource::Sample);
        for (i, source) in ModSource::ALL.iter().enumerate() {
            let position = i as f32 / (ModSource::ALL.len() - 1) as f32;
            assert_eq!(ModSource::from_position(position - 0.05), *source);
            assert_eq!(ModSource::from_position(position + 0.05), *source);
        }
    }
}
