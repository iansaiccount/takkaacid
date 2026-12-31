//! The console's `MUTATOR`: a stereo pair of 24 dB/oct resonant low-pass filters with an envelope follower, a
//! 4-waveform LFO and a VCA, mono in and stereo out, nothing allocated after `new`.
//!
//! Both channels run the same [`LadderFilter`] over the same input. Each channel's cutoff is the base cutoff swept
//! by the envelope follower (the bipolar `ENV SWP` amount, in octaves) and, when the destination includes the
//! filter, by the LFO (`±` [`MAX_LFO_OCTAVES`] at full depth). The right channel runs the LFO inverted, so a mono
//! send comes back with opposite sweeps or an auto-pan. The VCA is always in: each channel's gain is the follower
//! level, multiplied by the unipolar LFO depth when the destination includes the VCA. The follower reads only this
//! effect's own input; there is no external sidechain.
//!
//! The LFO is free-running from phase 0 and its four waves read `-1..=1`: [`Waveform::Triangle`] starts at 0 and
//! rises, [`Waveform::Square`] is `+1` for the first half and `-1` for the second, [`Waveform::RampUp`] is
//! `2 * phase - 1` and [`Waveform::RampDown`] is `1 - 2 * phase`. Switching off clears both filters and the
//! follower and writes exact silence.

use crate::effect::{Effect, EffectCtx, EffectParams, MAX_KNOBS};
use crate::filter::LadderFilter;
use crate::reverb::SILENCE;

/// Lowest cutoff the `CUTOFF` knob reaches.
pub const MIN_CUTOFF_HZ: f32 = 30.0;

/// Highest cutoff the `CUTOFF` knob reaches.
pub const MAX_CUTOFF_HZ: f32 = 12_000.0;

/// Either end of the bipolar envelope sweep, in octaves.
pub const MAX_ENV_SWEEP_OCTAVES: f32 = 4.0;

/// The farthest the LFO moves the cutoff at full depth, in octaves.
pub const MAX_LFO_OCTAVES: f32 = 4.0;

/// Lowest LFO rate the `RATE` knob reaches.
pub const MIN_LFO_HZ: f32 = 0.1;

/// Highest LFO rate the `RATE` knob reaches.
pub const MAX_LFO_HZ: f32 = 100.0;

/// Shortest follower attack, in milliseconds.
pub const MIN_ATTACK_MS: f32 = 1.0;

/// Longest follower attack, in milliseconds.
pub const MAX_ATTACK_MS: f32 = 2_000.0;

/// Shortest follower release, in milliseconds.
pub const MIN_RELEASE_MS: f32 = 10.0;

/// Longest follower release, in milliseconds.
pub const MAX_RELEASE_MS: f32 = 5_000.0;

/// Quietest input gain the `SENS` knob reaches.
pub const MIN_SENS_GAIN: f32 = 0.5;

/// Loudest input gain the `SENS` knob reaches; the gate threshold is a drive of 1, so this gain sets how quiet an
/// input opens the gate.
pub const MAX_SENS_GAIN: f32 = 64.0;

/// How many consecutive near-silent samples make a dead return: the reverb's and the vocoder's run.
const SILENT_RUN: usize = 512;

/// A logarithmic knob mapping: `0.0` is `min`, `1.0` is `max`, out-of-range positions clamp to an end.
fn log_map(knob: f32, min: f32, max: f32) -> f32 {
    let knob = knob.clamp(0.0, 1.0);
    if knob == 0.0 {
        return min;
    }
    if knob == 1.0 {
        return max;
    }
    min * (max / min).powf(knob)
}

/// The base cutoff in hertz for a `CUTOFF` knob position, log-spaced [`MIN_CUTOFF_HZ`]..[`MAX_CUTOFF_HZ`].
pub fn cutoff_hz(knob: f32) -> f32 {
    log_map(knob, MIN_CUTOFF_HZ, MAX_CUTOFF_HZ)
}

/// The envelope sweep in octaves for an `ENV SWP` knob position: bipolar, `-4` at `0.0`, `0` at `0.5`, `+4` at `1.0`.
pub fn env_sweep_octaves(knob: f32) -> f32 {
    (knob.clamp(0.0, 1.0) * 2.0 - 1.0) * MAX_ENV_SWEEP_OCTAVES
}

/// The LFO rate in hertz for a `RATE` knob position, log-spaced [`MIN_LFO_HZ`]..[`MAX_LFO_HZ`].
pub fn lfo_rate_hz(knob: f32) -> f32 {
    log_map(knob, MIN_LFO_HZ, MAX_LFO_HZ)
}

/// The follower attack in milliseconds for an `ATTACK` knob position, log-spaced [`MIN_ATTACK_MS`]..[`MAX_ATTACK_MS`].
pub fn attack_ms(knob: f32) -> f32 {
    log_map(knob, MIN_ATTACK_MS, MAX_ATTACK_MS)
}

/// The follower release in milliseconds for a `RELEASE` knob position, log-spaced
/// [`MIN_RELEASE_MS`]..[`MAX_RELEASE_MS`].
pub fn release_ms(knob: f32) -> f32 {
    log_map(knob, MIN_RELEASE_MS, MAX_RELEASE_MS)
}

/// The follower input gain for a `SENS` knob position, log-spaced [`MIN_SENS_GAIN`]..[`MAX_SENS_GAIN`].
pub fn sensitivity_gain(knob: f32) -> f32 {
    log_map(knob, MIN_SENS_GAIN, MAX_SENS_GAIN)
}

/// The `WAVE` key's catalogue: four LFO waveforms.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Waveform {
    #[default]
    Triangle,
    Square,
    RampUp,
    RampDown,
}

impl Waveform {
    /// Every waveform the key offers, in the order the control passes them.
    pub const ALL: [Waveform; 4] = [
        Waveform::Triangle,
        Waveform::Square,
        Waveform::RampUp,
        Waveform::RampDown,
    ];

    /// Where this waveform sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|wave| *wave == self)
            .expect("every waveform is in ALL")
    }

    /// The waveform at `index`, clamped to the catalogue: a value from a newer build clips to the last entry.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The waveform nearest a knob position, rounded so the four detents divide the travel evenly.
    pub fn from_position(position: f32) -> Self {
        let last = (Self::ALL.len() - 1) as f32;
        Self::from_index((position.clamp(0.0, 1.0) * last).round() as usize)
    }

    /// This waveform's position on the knob: `0.0` is the first entry of the catalogue, `1.0` the last.
    pub fn position(self) -> f32 {
        self.index() as f32 / (Self::ALL.len() - 1) as f32
    }

    /// The face's ASCII caption for this waveform.
    pub fn label(self) -> &'static str {
        match self {
            Waveform::Triangle => "TRI",
            Waveform::Square => "SQR",
            Waveform::RampUp => "RAMP+",
            Waveform::RampDown => "RAMP-",
        }
    }

    /// This waveform at `phase` in `0.0..1.0`, in `-1.0..=1.0`.
    pub fn at(self, phase: f32) -> f32 {
        match self {
            Waveform::Triangle => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
            Waveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Waveform::RampUp => 2.0 * phase - 1.0,
            Waveform::RampDown => 1.0 - 2.0 * phase,
        }
    }
}

/// The destination key's catalogue: where the LFO goes, in the order the key passes them and the slot's mode byte
/// stores them.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Destination {
    #[default]
    Vcf,
    Both,
    Vca,
}

impl Destination {
    /// Every destination the key offers, in the order the control passes them.
    pub const ALL: [Destination; 3] = [Destination::Vcf, Destination::Both, Destination::Vca];

    /// Where this destination sits in [`Self::ALL`]; the slot's mode byte stores this number.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|destination| *destination == self)
            .expect("every destination is in ALL")
    }

    /// The destination at `index`, clamped to the catalogue.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The face's ASCII caption for this destination.
    pub fn label(self) -> &'static str {
        match self {
            Destination::Vcf => "VCF",
            Destination::Both => "BOTH",
            Destination::Vca => "VCA",
        }
    }

    /// Whether the LFO moves the filter cutoff.
    fn drives_vcf(self) -> bool {
        match self {
            Destination::Vcf => true,
            Destination::Both => true,
            Destination::Vca => false,
        }
    }

    /// Whether the LFO moves the VCA gain.
    fn drives_vca(self) -> bool {
        match self {
            Destination::Vcf => false,
            Destination::Both => true,
            Destination::Vca => true,
        }
    }
}

/// The stereo dual low-pass pair, follower, LFO and VCA. See the module documentation for the signal path.
pub struct Mutator {
    sample_rate: f32,
    filters: [LadderFilter; 2],
    on: bool,
    gate: bool,
    destination: Destination,
    wave: Waveform,
    base_cutoff: f32,
    env_sweep_octaves: f32,
    sensitivity_gain: f32,
    attack_coeff: f32,
    release_coeff: f32,
    lfo_rate_hz: f32,
    lfo_depth: f32,
    env: f32,
    phase: f32,
    quiet: usize,
}

impl Mutator {
    /// A mutator switched off at `sample_rate`, with both filters laid out once.
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sample_rate.max(1.0);
        Self {
            sample_rate,
            filters: [
                LadderFilter::new(sample_rate),
                LadderFilter::new(sample_rate),
            ],
            on: false,
            gate: false,
            destination: Destination::Vcf,
            wave: Waveform::Triangle,
            base_cutoff: 1_000.0,
            env_sweep_octaves: 0.0,
            sensitivity_gain: 1.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            lfo_rate_hz: 1.0,
            lfo_depth: 0.0,
            env: 0.0,
            phase: 0.0,
            quiet: SILENT_RUN,
        }
    }

    /// Read the slot's controls once a block: `knobs[0..9]` are the nine dials, `switches[0]` is `GATE` when true
    /// and `ENV` when false, and `destination` is where the LFO goes. Switching off clears both filters and the
    /// follower, so switching back on starts clean.
    pub fn set(
        &mut self,
        on: bool,
        knobs: [f32; MAX_KNOBS],
        switches: [bool; 2],
        destination: Destination,
    ) {
        if self.on && !on {
            self.filters[0].reset();
            self.filters[1].reset();
            self.env = 0.0;
            self.quiet = SILENT_RUN;
        }
        self.on = on;
        self.gate = switches[0];
        self.destination = destination;
        self.base_cutoff = cutoff_hz(knobs[0]);
        let resonance = knobs[1].clamp(0.0, 1.0);
        self.filters[0].set_resonance(resonance);
        self.filters[1].set_resonance(resonance);
        self.env_sweep_octaves = env_sweep_octaves(knobs[2]);
        self.sensitivity_gain = sensitivity_gain(knobs[3]);
        let attack_samples = attack_ms(knobs[4]) * 0.001 * self.sample_rate;
        self.attack_coeff = 1.0 - (-1.0 / attack_samples).exp();
        let release_samples = release_ms(knobs[5]) * 0.001 * self.sample_rate;
        self.release_coeff = 1.0 - (-1.0 / release_samples).exp();
        self.lfo_rate_hz = lfo_rate_hz(knobs[6]);
        self.lfo_depth = knobs[7].clamp(0.0, 1.0);
        self.wave = Waveform::from_position(knobs[8]);
    }

    /// Mono in, stereo out. The right channel runs the LFO inverted; both channels' VCAs carry the follower level.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let max_cutoff = (0.45 * self.sample_rate).max(MIN_CUTOFF_HZ);
        let phase_inc = self.lfo_rate_hz / self.sample_rate;
        let drives_vcf = self.destination.drives_vcf();
        let drives_vca = self.destination.drives_vca();
        let lfo_octaves = if drives_vcf {
            self.lfo_depth * MAX_LFO_OCTAVES
        } else {
            0.0
        };
        for i in 0..n {
            let x = input[i];
            let drive = (x.abs() * self.sensitivity_gain).min(1.0);
            let target = if self.gate {
                if drive >= 1.0 { 1.0 } else { 0.0 }
            } else {
                drive
            };
            let coeff = if target > self.env {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.env += (target - self.env) * coeff;

            let lfo = self.wave.at(self.phase);
            let lfo_right = -lfo;
            let env_octaves = self.env * self.env_sweep_octaves;
            let left_cutoff = (self.base_cutoff * 2.0f32.powf(env_octaves + lfo_octaves * lfo))
                .clamp(MIN_CUTOFF_HZ, max_cutoff);
            let right_cutoff = (self.base_cutoff
                * 2.0f32.powf(env_octaves + lfo_octaves * lfo_right))
            .clamp(MIN_CUTOFF_HZ, max_cutoff);
            self.filters[0].set_cutoff_hz(left_cutoff);
            self.filters[1].set_cutoff_hz(right_cutoff);
            let filtered_left = self.filters[0].process(x);
            let filtered_right = self.filters[1].process(x);

            let left_vca = if drives_vca {
                let unipolar = 0.5 * (lfo + 1.0);
                self.env * (1.0 - self.lfo_depth * (1.0 - unipolar))
            } else {
                self.env
            };
            let right_vca = if drives_vca {
                let unipolar = 0.5 * (lfo_right + 1.0);
                self.env * (1.0 - self.lfo_depth * (1.0 - unipolar))
            } else {
                self.env
            };
            let left = filtered_left * left_vca;
            let right = filtered_right * right_vca;
            out_l[i] = left;
            out_r[i] = right;

            self.phase += phase_inc;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
            }
            if left.abs().max(right.abs()) < SILENCE && x.abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the mutator is off, or its input and output have both been
    /// below [`SILENCE`] for a run of samples.
    pub fn is_silent(&self) -> bool {
        !self.on || self.quiet >= SILENT_RUN
    }

    /// Forget both filters and the follower. The controls and the LFO phase are left alone.
    pub fn clear(&mut self) {
        self.filters[0].reset();
        self.filters[1].reset();
        self.env = 0.0;
        self.quiet = SILENT_RUN;
    }
}

// The trait methods delegate to the inherent ones above by full path, so they cannot resolve back to themselves.
impl Effect for Mutator {
    fn set(&mut self, p: &EffectParams) {
        Mutator::set(
            self,
            p.on,
            p.knobs,
            p.switches,
            Destination::from_index(usize::from(p.mode)),
        );
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], _ctx: &EffectCtx) {
        Mutator::process(self, input, out_l, out_r); // the follower reads only its own input
    }
    fn is_silent(&self) -> bool {
        Mutator::is_silent(self)
    }
    fn clear(&mut self) {
        Mutator::clear(self)
    }
}
