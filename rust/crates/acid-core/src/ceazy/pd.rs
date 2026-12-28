//! The CEAZY phase-distortion oscillator.
//!
//! A cosine table read through a phase-transfer function selected by waveform
//! and DCW bend, following the transfer functions and pitch-dependent DCW
//! limit of MAME's BSD-3-Clause uPD933 model (`src/devices/sound/upd933.cpp`).
//! The three resonance waveforms are the windowed synchronised-sine forms,
//! with their saw / triangle / trapezoid windows multiplying the centred sine.

use std::sync::LazyLock;

use super::patch::Waveform;

/// The uPD933 cosine table: `(1 - cos(2π i / 0x7ff)) / 2`, 0..=1.
static COSINE: LazyLock<[f32; 2048]> = LazyLock::new(|| {
    std::array::from_fn(|index| {
        let angle = std::f64::consts::TAU * index as f64 / 2047.0;
        ((1.0 - angle.cos()) * 0.5) as f32
    })
});

/// One phase-distortion oscillator: a phase counter, one or two waveforms and
/// the DCW bend amount.
pub struct PdOscillator {
    sample_rate: f32,
    frequency: f32,
    /// The 12-bit phase counter: `pos` is its low 11 bits and the top bit
    /// selects the second waveform, matching the uPD933's position register.
    phase: f32,
    first: Waveform,
    second: Option<Waveform>,
    dcw: f32,
}

impl PdOscillator {
    /// Create a silent saw oscillator at `sample_rate`.
    pub fn new(sample_rate: f32) -> Self {
        // Force the shared table's one-time initialisation here, never in render.
        let _ = &*COSINE;
        Self {
            sample_rate: sample_rate.max(1.0),
            frequency: 0.0,
            phase: 0.0,
            first: Waveform::Saw,
            second: None,
            dcw: 0.0,
        }
    }

    /// Reset the phase to the start of a cycle for a new note.
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Set the oscillator frequency in hertz.
    pub fn set_frequency(&mut self, hz: f32) {
        self.frequency = if hz.is_finite() && hz > 0.0 { hz } else { 0.0 };
    }

    /// Set the line's first waveform and optional second ("window") waveform.
    pub fn set_waveforms(&mut self, first: Waveform, second: Option<Waveform>) {
        self.first = first;
        self.second = second;
    }

    /// Set the DCW bend amount, 0.0 (pure sine) to 1.0 (full waveform).
    pub fn set_dcw(&mut self, amount: f32) {
        self.dcw = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// The pitch-dependent ceiling on the DCW bend, 0.0..=1.0.
    ///
    /// The uPD933 subtracts `step >> (PITCH_SHIFT - 2)` from the pivot's full
    /// range; in continuous terms that is `1 - min(1, frequency / 5000)`.
    pub fn dcw_limit(&self) -> f32 {
        (1.0 - self.frequency / 5_000.0).clamp(0.0, 1.0)
    }

    /// Advance one sample and return the centred waveform sample, ±0.5.
    pub fn next_sample(&mut self) -> f32 {
        let counter = self.phase;
        let pos = counter as u32 & 0x7ff;
        let wave = if self.second.is_some() && counter >= 2048.0 {
            self.second.unwrap_or(self.first)
        } else {
            self.first
        };
        let limit = self.dcw_limit();
        let dcw = (self.dcw * limit * 1024.0).round() as u16;
        let sample = evaluate(wave, pos as u16, dcw.min(1024));

        self.phase += self.frequency * 2048.0 / self.sample_rate;
        if self.phase >= 4096.0 || self.phase < 0.0 {
            self.phase = self.phase.rem_euclid(4096.0);
        }
        sample
    }
}

fn evaluate(wave: Waveform, pos: u16, dcw: u16) -> f32 {
    match wave {
        Waveform::Saw => centred(transfer(wave, pos, dcw)),
        Waveform::Square => centred(transfer(wave, pos, dcw)),
        Waveform::Pulse => centred(transfer(wave, pos, dcw)),
        Waveform::DoubleSine => centred(transfer(wave, pos, dcw)),
        Waveform::SawPulse => centred(transfer(wave, pos, dcw)),
        Waveform::Resonance1 => resonance(pos, dcw, ResonanceWindow::Saw),
        Waveform::Resonance2 => resonance(pos, dcw, ResonanceWindow::Triangle),
        Waveform::Resonance3 => resonance(pos, dcw, ResonanceWindow::Trapezoid),
    }
}

fn centred(phase: u16) -> f32 {
    COSINE[usize::from(phase.min(2047))] - 0.5
}

#[derive(Copy, Clone)]
enum ResonanceWindow {
    Saw,
    Triangle,
    Trapezoid,
}

fn resonance(pos: u16, dcw: u16, window: ResonanceWindow) -> f32 {
    let phase = (u32::from(pos) + ((u32::from(pos) * u32::from(dcw)) >> 6)) & 0x7ff;
    let p = f32::from(pos) / 2048.0;
    let window = match window {
        ResonanceWindow::Saw => 1.0 - p,
        ResonanceWindow::Triangle => {
            if p < 0.5 {
                2.0 * p
            } else {
                2.0 * (1.0 - p)
            }
        }
        ResonanceWindow::Trapezoid => {
            if p < 0.5 {
                1.0
            } else {
                2.0 * (1.0 - p)
            }
        }
    };
    centred(phase as u16) * window
}

/// The uPD933 transfer function: 11-bit position and DCW bend to a phase index.
fn transfer(wave: Waveform, pos: u16, dcw: u16) -> u16 {
    let pivot = 0x400u16.saturating_sub(dcw).max(1);
    let pos32 = u32::from(pos);
    match wave {
        Waveform::Saw => {
            if pos < pivot {
                (pos32 * 0x400 / u32::from(pivot)) as u16
            } else {
                (0x400 + (pos32 - u32::from(pivot)) * 0x400 / (0x800 - u32::from(pivot))) as u16
            }
        }
        Waveform::Square => {
            let quarter = pos & 0x3ff;
            let low = if quarter < pivot {
                (u32::from(quarter) * 0x400 / u32::from(pivot)) as u16
            } else {
                0x3ff
            };
            low | (pos & 0x400)
        }
        Waveform::Pulse => {
            let span = u32::from(pivot) * 2;
            if pos32 < span {
                (pos32 * 0x800 / span) as u16
            } else {
                0x7ff
            }
        }
        Waveform::DoubleSine => {
            if pos < pivot {
                (pos32 * 0x800 / u32::from(pivot)) as u16
            } else {
                ((pos32 - u32::from(pivot)) * 0x800 / (0x800 - u32::from(pivot))) as u16
            }
        }
        Waveform::SawPulse => {
            if pos < 0x400 {
                pos
            } else if pos < 0x400 + pivot {
                let offset = u32::from(pos & 0x3ff) * 0x400 / u32::from(pivot);
                (0x400 + offset) as u16
            } else {
                0x7ff
            }
        }
        Waveform::Resonance1 | Waveform::Resonance2 | Waveform::Resonance3 => pos,
    }
}
