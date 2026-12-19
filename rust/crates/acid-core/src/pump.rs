//! The console's `PUMP`: a beat-synced gain curve, mono in and stereo out, 100 % wet, and nothing allocated after `new`.
//!
//! Unlike the manual `COMPRESSOR`, `PUMP` has no detector and no sidechain: the mixer hands it a [`Beat`] clock and the gain
//! follows a cosine curve once per quarter-note beat. `OFFSET` is the phase of the loudest point, `INTENSITY` is the depth of
//! the trough, and `MAKEUP` is a post-pump gain from -12 dB to +12 dB.

use std::f32::consts::TAU;

use crate::reverb::SILENCE;

/// The deepest trough `INTENSITY` reaches: five percent gain, about -26 dB.
pub const MAX_DEPTH: f32 = 0.95;
/// The makeup gain at either end of `MAKEUP`, in dB: -12 dB at the left and +12 dB at the right, unity at the centre.
pub const MAKEUP_DB: f32 = 12.0;

/// How many consecutive near-silent samples make a dead return — the reverb's and the delay's.
const SILENT_RUN: usize = 512;

/// The beat clock the mixer hands every `PUMP` instance for one chunk.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Beat {
    /// Phase in `0..1`, where `0` is the downbeat.
    pub phase: f64,
    /// Phase advanced per sample while the transport plays; zero while stopped.
    pub step: f64,
}

/// A beat-synced pump.
pub struct Pump {
    on: bool,
    depth: f32,
    offset: f32,
    makeup: f32,
    quiet: usize,
}

impl Pump {
    /// A pump switched off and a wire: no tail to build, so `new` lays nothing out.
    pub fn new() -> Self {
        Self {
            on: false,
            depth: 0.0,
            offset: 0.5,
            makeup: 1.0,
            quiet: SILENT_RUN,
        }
    }

    /// The three knobs, read once a block. `intensity`, `offset` and `makeup` are `0…1` positions.
    pub fn set(&mut self, on: bool, intensity: f32, offset: f32, makeup: f32) {
        if !on {
            self.quiet = SILENT_RUN;
        }
        self.on = on;
        self.depth = intensity.clamp(0.0, 1.0) * MAX_DEPTH;
        self.offset = offset.clamp(0.0, 1.0);
        self.makeup = db_to_linear((makeup.clamp(0.0, 1.0) * 2.0 - 1.0) * MAKEUP_DB);
    }

    /// Mono in, stereo out, with the gain curve sampled at `beat.phase + i * beat.step`.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], beat: Beat) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        if !self.on {
            out_l[..n].fill(0.0);
            out_r[..n].fill(0.0);
            self.quiet = SILENT_RUN;
            return;
        }
        let depth = self.depth;
        let offset = self.offset as f64;
        let makeup = self.makeup;
        for i in 0..n {
            let phase = beat.phase + beat.step * i as f64;
            let shape = 0.5 - 0.5 * (TAU as f64 * (phase - offset)).cos();
            let gain = makeup * (1.0 - depth * shape as f32);
            let out = input[i] * gain;
            out_l[i] = out;
            out_r[i] = out;
            if input[i].abs() < SILENCE {
                self.quiet = (self.quiet + 1).min(SILENT_RUN);
            } else {
                self.quiet = 0;
            }
        }
    }

    /// Whether the next block would be exact silence: the pump is off, or its input has been below [`SILENCE`] for a run of
    /// samples.
    pub fn is_silent(&self) -> bool {
        !self.on || self.quiet >= SILENT_RUN
    }

    /// Forget the quiet run. The controls are left alone.
    pub fn clear(&mut self) {
        self.quiet = SILENT_RUN;
    }
}

impl Default for Pump {
    fn default() -> Self {
        Self::new()
    }
}

/// A level in dBFS as a linear amplitude.
fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn run(pump: &mut Pump, input: &[f32], beat: Beat) -> (Vec<f32>, Vec<f32>) {
        let mut left = vec![0.0; input.len()];
        let mut right = vec![0.0; input.len()];
        pump.process(input, &mut left, &mut right, beat);
        (left, right)
    }

    #[test]
    fn zero_intensity_is_a_wire_at_unity_makeup() {
        let mut pump = Pump::new();
        pump.set(true, 0.0, 0.5, 0.5);
        let input = vec![0.25; 64];
        let (left, right) = run(
            &mut pump,
            &input,
            Beat {
                phase: 0.25,
                step: 9.0 / RATE as f64,
            },
        );
        for i in 0..input.len() {
            assert!((left[i] - input[i]).abs() < 1e-6);
            assert!((right[i] - input[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn makeup_scales_by_the_exact_db_range() {
        let input = vec![1.0; 4];
        let beat = Beat::default();
        for (position, expected) in [
            (0.0, db_to_linear(-MAKEUP_DB)),
            (0.5, 1.0),
            (1.0, db_to_linear(MAKEUP_DB)),
        ] {
            let mut pump = Pump::new();
            pump.set(true, 0.0, 0.5, position);
            let (left, _) = run(&mut pump, &input, beat);
            assert!(
                (left[0] - expected).abs() < 1e-5,
                "{position}: {} != {expected}",
                left[0]
            );
        }
        assert!((db_to_linear(MAKEUP_DB) - 3.981_071_7).abs() < 1e-5);
    }

    #[test]
    fn default_offset_peaks_at_the_half_beat_and_troughs_on_the_downbeat() {
        let mut pump = Pump::new();
        pump.set(true, 1.0, 0.5, 0.5);
        let input = [1.0];
        let downbeat = run(
            &mut pump,
            &input,
            Beat {
                phase: 0.0,
                step: 0.0,
            },
        )
        .0;
        let half = run(
            &mut pump,
            &input,
            Beat {
                phase: 0.5,
                step: 0.0,
            },
        )
        .0;
        let quarter = run(
            &mut pump,
            &input,
            Beat {
                phase: 0.25,
                step: 0.0,
            },
        )
        .0;
        assert!((downbeat[0] - (1.0 - MAX_DEPTH)).abs() < 1e-5);
        assert!((half[0] - 1.0).abs() < 1e-5);
        assert!((quarter[0] - (1.0 - MAX_DEPTH * 0.5)).abs() < 1e-5);
        assert!(downbeat[0] < quarter[0]);
        assert!(quarter[0] < half[0]);
    }

    #[test]
    fn offset_moves_the_peak() {
        let input = [1.0];
        let mut at_zero = Pump::new();
        at_zero.set(true, 1.0, 0.0, 0.5);
        let downbeat = run(
            &mut at_zero,
            &input,
            Beat {
                phase: 0.0,
                step: 0.0,
            },
        )
        .0;
        let half = run(
            &mut at_zero,
            &input,
            Beat {
                phase: 0.5,
                step: 0.0,
            },
        )
        .0;
        assert!((downbeat[0] - 1.0).abs() < 1e-5);
        assert!((half[0] - (1.0 - MAX_DEPTH)).abs() < 1e-5);

        let mut at_one = Pump::new();
        at_one.set(true, 1.0, 1.0, 0.5);
        let beat_end = run(
            &mut at_one,
            &input,
            Beat {
                phase: 1.0,
                step: 0.0,
            },
        )
        .0;
        let half = run(
            &mut at_one,
            &input,
            Beat {
                phase: 0.5,
                step: 0.0,
            },
        )
        .0;
        assert!((beat_end[0] - 1.0).abs() < 1e-5);
        assert!((half[0] - (1.0 - MAX_DEPTH)).abs() < 1e-5);
    }

    #[test]
    fn a_block_advances_phase_per_sample() {
        let mut pump = Pump::new();
        pump.set(true, 1.0, 0.5, 0.5);
        let input = vec![1.0; 16];
        let beat = Beat {
            phase: 0.4,
            step: 0.05,
        };
        let (left, right) = run(&mut pump, &input, beat);
        for i in 0..input.len() {
            let phase = beat.phase + beat.step * i as f64;
            let shape = 0.5 - 0.5 * (TAU as f64 * (phase - 0.5)).cos();
            let expected = 1.0 - MAX_DEPTH * shape as f32;
            assert!((left[i] - expected).abs() < 1e-5, "sample {i}");
            assert!((right[i] - expected).abs() < 1e-5, "sample {i}");
        }
        // The peak lands on the sample whose phase is the half-beat.
        let peak = left
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(index, _)| index)
            .unwrap();
        assert_eq!(peak, 2, "phase 0.5 is sample 2");
    }

    #[test]
    fn off_is_silent_and_clear_resets_quiet() {
        let mut pump = Pump::new();
        assert!(pump.is_silent());
        pump.set(false, 1.0, 0.5, 0.5);
        let (left, right) = run(
            &mut pump,
            &[0.5; 8],
            Beat {
                phase: 0.0,
                step: 9.0 / RATE as f64,
            },
        );
        assert!(left.iter().all(|sample| *sample == 0.0));
        assert!(right.iter().all(|sample| *sample == 0.0));
        assert!(pump.is_silent());

        pump.set(true, 1.0, 0.5, 0.5);
        let _ = run(
            &mut pump,
            &[0.5; 8],
            Beat {
                phase: 0.0,
                step: 9.0 / RATE as f64,
            },
        );
        assert!(!pump.is_silent());
        pump.clear();
        assert!(pump.is_silent());
    }
}
