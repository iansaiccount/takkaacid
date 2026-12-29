//! The CEAZY vibrato LFO: four wave shapes with delay, rate and depth.
//!
//! Depth is in semitones; delay is the fade-in time before vibrato reaches full
//! depth. The LFO is the patch's one vibrato-only LFO — the CZ has no other
//! modulation LFO.

use super::patch::VibratoWave;

/// The longest vibrato delay at `delay` 99, in seconds.
const MAX_DELAY_SECONDS: f32 = 2.0;
/// The highest vibrato rate at `rate` 99, in hertz.
const MAX_RATE_HZ: f32 = 12.0;
/// The smallest vibrato rate at `rate` 0, in hertz.
const MIN_RATE_HZ: f32 = 0.1;
/// The deepest vibrato at `depth` 99, in semitones either side of pitch.
const MAX_DEPTH_SEMITONES: f32 = 2.0;

/// One voice's vibrato LFO state.
#[derive(Copy, Clone)]
pub struct VibratoLfo {
    sample_rate: f32,
    wave: VibratoWave,
    delay_seconds: f32,
    rate_hz: f32,
    depth: f32,
    phase: f32,
    delay_pos: f32,
}

impl VibratoLfo {
    /// Create an idle triangle vibrato at `sample_rate`.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(1.0),
            wave: VibratoWave::Triangle,
            delay_seconds: 0.0,
            rate_hz: MIN_RATE_HZ,
            depth: 0.0,
            phase: 0.0,
            delay_pos: 0.0,
        }
    }

    /// Restart the phase and delay for a new note.
    pub fn trigger(&mut self) {
        self.phase = 0.0;
        self.delay_pos = 0.0;
    }

    /// Set the vibrato from the patch's 0..=99 controls.
    pub fn set(&mut self, wave: VibratoWave, delay: u8, rate: u8, depth: u8) {
        self.wave = wave;
        let delay = f32::from(delay.min(99)) / 99.0;
        self.delay_seconds = delay * delay * MAX_DELAY_SECONDS;
        let rate = f32::from(rate.min(99)) / 99.0;
        self.rate_hz = MIN_RATE_HZ + rate * rate * (MAX_RATE_HZ - MIN_RATE_HZ);
        self.depth = f32::from(depth.min(99)) / 99.0 * MAX_DEPTH_SEMITONES;
    }

    /// Advance one sample and return the pitch offset in semitones.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f32 {
        let delay_gain = if self.delay_seconds <= 0.0 {
            1.0
        } else {
            let gain = (self.delay_pos / self.delay_seconds).clamp(0.0, 1.0);
            self.delay_pos = (self.delay_pos + 1.0 / self.sample_rate).min(self.delay_seconds);
            gain
        };
        if self.depth <= 0.0 {
            return 0.0;
        }
        let shape = match self.wave {
            VibratoWave::Triangle => 1.0 - 4.0 * (self.phase - 0.5).abs(),
            VibratoWave::SawUp => self.phase * 2.0 - 1.0,
            VibratoWave::SawDown => 1.0 - self.phase * 2.0,
            VibratoWave::Square => {
                if self.phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        };
        self.phase += self.rate_hz / self.sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        shape * self.depth * delay_gain
    }
}
