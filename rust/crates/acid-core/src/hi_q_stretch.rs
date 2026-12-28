//! A pure-Rust spectral live-stretch engine behind [`LiveStretch`]: the `HI-Q` voice engine.
//!
//! It wraps `audio-stretch 0.1.0` (a port of Signalsmith Stretch 1.3.2) configured with the
//! default preset, mono, at the voice sample rate. The wrapper owns the streaming loop: a
//! one-time pre-roll with [`AudioStretch::output_seek`] aligns the note's attack to logical
//! position zero, then blocks feed source at one `tempo_speed` sample per output sample while
//! `pitch_ratio` updates the transpose factor at a fixed block boundary. One-shots drain the
//! analysis tail, apply a short stop fade and finish on the stretched span; sustain loops wrap
//! through [`SampleWindow`] and never finish.
//!
//! Every buffer is allocated in [`HiqStretch::new`]; [`LiveStretch::reset`] and
//! [`LiveStretch::next_sample`] allocate nothing and never lock.

use audio_stretch::AudioStretch;

use crate::live_stretch::{LiveStretch, SampleWindow, StretchSample};

/// Output samples produced per `process` call; also the block boundary where tempo and pitch
/// are sampled, so live glide/LFO/tuning changes apply within a couple of milliseconds.
const OUTPUT_BLOCK: usize = 64;
/// The tempo range this engine accepts. It is wider than the panel's reachable `tempo_speed`
/// (`MIN_BPM..MAX_BPM` over `DEFAULT_BPM`, about 0.31..2.31) and bounds the pre-roll and flush
/// buffers allocated in [`HiqStretch::new`].
const MIN_TEMPO: f64 = 0.25;
const MAX_TEMPO: f64 = 4.0;
/// Output-time stop fade at the end of a one-shot region, in seconds.
const STOP_FADE_SECONDS: f32 = 0.010;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Feed source samples through `AudioStretch::process`.
    Process,
    /// Feed zeros through `process` to drain the analysis pipeline before the final flush.
    Drain,
    /// Serve the final `flush_with_rate` samples.
    Flush,
}

/// The spectral stretch engine behind [`LiveStretch`].
///
/// `AudioStretch<f32>` is `!Send` only because it stores an optional custom frequency map
/// closure (`Option<Box<dyn Fn(f32) -> f32>>`), set solely by `set_freq_map`. This wrapper keeps
/// the `AudioStretch` private and only ever calls `set_transpose_factor` (which clears the map),
/// so that closure is always `None` and the wrapper is safe to move across threads.
pub struct HiqStretch {
    stretch: AudioStretch<f32>,
    output_latency: usize,
    /// Length of the one-shot output stop fade, in output samples.
    stop_fade: f64,
    /// Reused for the initial pre-roll input and the final `flush_with_rate` output.
    scratch: Vec<f32>,
    /// One block of source samples fed to `process`.
    input: Vec<f32>,
    /// One block of output samples produced by `process` or served from `scratch`.
    output: Vec<f32>,
    started: bool,
    finished: bool,
    stage: Stage,
    /// Logical source position of the next output sample the caller receives.
    output_pos: f64,
    /// Pre-roll length chosen at the start of the note.
    seek_len: usize,
    /// Integer source samples fed through `process` beyond `seek_len`.
    fed: i64,
    /// Integer zero samples fed through `process` during [`Stage::Drain`].
    drain_fed: i64,
    drain_ideal: f64,
    drain_left: usize,
    flush_len: usize,
    flush_index: usize,
    tail_tempo: f64,
    tail_pitch: f32,
    last_pitch: f32,
    out_index: usize,
    out_len: usize,
    block_tempo: f64,
}

// SAFETY: `AudioStretch<f32>` is `!Send` only because of its private
// `Option<Box<dyn Fn(f32) -> f32>>` custom frequency map. `HiqStretch` keeps the
// `AudioStretch` private, never exposes it and never calls `set_freq_map`; it only calls
// `set_transpose_factor`, which leaves the map `None`. Every other field is plain data
// (`Vec<f32>`, integers and floats), so moving the wrapper to another thread is sound.
unsafe impl Send for HiqStretch {}

impl HiqStretch {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let mut stretch = AudioStretch::<f32>::with_seed(1);
        stretch.preset_default(1, sr, false);
        let input_latency = stretch.input_latency();
        let output_latency = stretch.output_latency();
        let max_seek = input_latency + (MAX_TEMPO * output_latency as f64).ceil() as usize;
        let scratch_len = max_seek.max(output_latency) + OUTPUT_BLOCK;
        let input_len = (MAX_TEMPO * OUTPUT_BLOCK as f64).ceil() as usize + 4;
        Self {
            stretch,
            output_latency,
            stop_fade: (f64::from(sr) * f64::from(STOP_FADE_SECONDS)).max(1.0),
            scratch: vec![0.0; scratch_len],
            input: vec![0.0; input_len],
            output: vec![0.0; OUTPUT_BLOCK],
            started: false,
            finished: false,
            stage: Stage::Process,
            output_pos: 0.0,
            seek_len: 0,
            fed: 0,
            drain_fed: 0,
            drain_ideal: 0.0,
            drain_left: 0,
            flush_len: 0,
            flush_index: 0,
            tail_tempo: 1.0,
            tail_pitch: 1.0,
            last_pitch: f32::NAN,
            out_index: 0,
            out_len: 0,
            block_tempo: 1.0,
        }
    }

    fn set_pitch(&mut self, pitch: f32) {
        if pitch != self.last_pitch {
            self.stretch.set_transpose_factor(pitch, 0.0);
            self.last_pitch = pitch;
        }
    }

    /// Prime the analysis state with the first `seek_len` source samples so output sample zero
    /// is the start of the region and the STFT latency is not heard as a note delay.
    fn start(&mut self, source: &SampleWindow<'_>, tempo: f64, pitch: f32) {
        let span = source.span();
        if !source.is_looped() && span <= 0.0 {
            self.started = true;
            self.finished = true;
            return;
        }
        let seek_len = self
            .stretch
            .output_seek_length(tempo as f32)
            .min(self.scratch.len());
        for (index, slot) in self.scratch[..seek_len].iter_mut().enumerate() {
            *slot = read_value(source, index as f64);
        }
        self.set_pitch(pitch);
        let pre_roll = [&self.scratch[..seek_len]];
        self.stretch.output_seek(&pre_roll[..], seek_len);
        self.seek_len = seek_len;
        self.output_pos = 0.0;
        self.fed = 0;
        self.stage = Stage::Process;
        self.out_index = 0;
        self.out_len = 0;
        self.started = true;
        self.finished = false;
        self.drain_fed = 0;
        self.drain_ideal = 0.0;
        self.drain_left = 0;
        self.flush_len = 0;
        self.flush_index = 0;
    }

    fn fill_input(&mut self, source: &SampleWindow<'_>, len: usize) {
        let base = self.seek_len as i64 + self.fed;
        for (index, slot) in self.input[..len].iter_mut().enumerate() {
            *slot = read_value(source, (base + index as i64) as f64);
        }
    }

    /// Produce the next block of output samples, advancing `stage` across the source end and
    /// the flush. Returns `false` when no more samples remain.
    fn refill(
        &mut self,
        source: &SampleWindow<'_>,
        tempo: f64,
        pitch: f32,
        looped: bool,
        span: f64,
    ) -> bool {
        loop {
            match self.stage {
                Stage::Flush => {
                    if self.flush_index >= self.flush_len {
                        return false;
                    }
                    let n = (self.flush_len - self.flush_index).min(OUTPUT_BLOCK);
                    self.output[..n]
                        .copy_from_slice(&self.scratch[self.flush_index..self.flush_index + n]);
                    self.flush_index += n;
                    self.out_index = 0;
                    self.out_len = n;
                    self.block_tempo = self.tail_tempo;
                    return true;
                }
                Stage::Drain => {
                    if self.drain_left == 0 {
                        let len = self.flush_len;
                        self.set_pitch(self.tail_pitch);
                        let mut outputs = [&mut self.scratch[..len]];
                        self.stretch
                            .flush_with_rate(&mut outputs[..], len, self.tail_tempo as f32);
                        self.stage = Stage::Flush;
                        self.flush_index = 0;
                        continue;
                    }
                    let block_out = self.drain_left.min(OUTPUT_BLOCK);
                    self.drain_ideal += self.tail_tempo * block_out as f64;
                    let target = self.drain_ideal.floor() as i64;
                    let input_len =
                        ((target - self.drain_fed).max(0) as usize).min(self.input.len());
                    self.drain_fed = target;
                    for slot in &mut self.input[..input_len] {
                        *slot = 0.0;
                    }
                    self.set_pitch(self.tail_pitch);
                    let inputs = [&self.input[..input_len]];
                    let mut outputs = [&mut self.output[..block_out]];
                    self.stretch
                        .process(&inputs[..], input_len, &mut outputs[..], block_out);
                    self.out_index = 0;
                    self.out_len = block_out;
                    self.block_tempo = self.tail_tempo;
                    self.drain_left -= block_out;
                    return true;
                }
                Stage::Process => {
                    if looped {
                        let block_out = OUTPUT_BLOCK;
                        let target = (self.output_pos + tempo * block_out as f64).floor() as i64;
                        let input_len = ((target - self.fed).max(0) as usize).min(self.input.len());
                        self.fill_input(source, input_len);
                        self.fed = target;
                        self.set_pitch(pitch);
                        let inputs = [&self.input[..input_len]];
                        let mut outputs = [&mut self.output[..block_out]];
                        self.stretch
                            .process(&inputs[..], input_len, &mut outputs[..], block_out);
                        self.out_index = 0;
                        self.out_len = block_out;
                        self.block_tempo = tempo;
                        return true;
                    }

                    let available = span - self.seek_len as f64 - self.output_pos;
                    let process_remaining = available / tempo;
                    if process_remaining < 1.0 {
                        let remaining_total =
                            ((span - self.output_pos) / tempo).ceil().max(0.0) as usize;
                        self.tail_tempo = tempo;
                        self.tail_pitch = pitch;
                        self.set_pitch(pitch);
                        if remaining_total > self.output_latency {
                            self.drain_left = remaining_total - self.output_latency;
                            self.flush_len = self.output_latency;
                        } else {
                            self.drain_left = 0;
                            self.flush_len = remaining_total;
                        }
                        self.drain_fed = 0;
                        self.drain_ideal = 0.0;
                        self.stage = Stage::Drain;
                        continue;
                    }

                    let block_out = (process_remaining.floor() as usize).min(OUTPUT_BLOCK);
                    let max_fed = (span - self.seek_len as f64).floor() as i64;
                    let target = ((self.output_pos + tempo * block_out as f64).floor() as i64)
                        .min(max_fed)
                        .max(self.fed);
                    let input_len = ((target - self.fed).max(0) as usize).min(self.input.len());
                    self.fill_input(source, input_len);
                    self.fed = target;
                    self.set_pitch(pitch);
                    let inputs = [&self.input[..input_len]];
                    let mut outputs = [&mut self.output[..block_out]];
                    self.stretch
                        .process(&inputs[..], input_len, &mut outputs[..], block_out);
                    self.out_index = 0;
                    self.out_len = block_out;
                    self.block_tempo = tempo;
                    return true;
                }
            }
        }
    }
}

fn read_value(source: &SampleWindow<'_>, position: f64) -> f32 {
    match source.read(position) {
        Some(value) if value.is_finite() => value,
        _ => 0.0,
    }
}

fn sanitize_tempo(tempo_speed: f32) -> f64 {
    if tempo_speed.is_finite() && tempo_speed > 0.0 {
        (tempo_speed as f64).clamp(MIN_TEMPO, MAX_TEMPO)
    } else {
        1.0
    }
}

fn sanitize_pitch(pitch_ratio: f32) -> f32 {
    if pitch_ratio.is_finite() && pitch_ratio > 0.0 {
        (pitch_ratio as f64).min(1.0e6) as f32
    } else {
        1.0
    }
}

impl LiveStretch for HiqStretch {
    fn reset(&mut self) {
        self.stretch.reset();
        self.started = false;
        self.finished = false;
        self.stage = Stage::Process;
        self.output_pos = 0.0;
        self.seek_len = 0;
        self.fed = 0;
        self.drain_fed = 0;
        self.drain_ideal = 0.0;
        self.drain_left = 0;
        self.flush_len = 0;
        self.flush_index = 0;
        self.out_index = 0;
        self.out_len = 0;
        self.block_tempo = 1.0;
        self.last_pitch = f32::NAN;
    }

    fn next_sample(
        &mut self,
        source: &SampleWindow<'_>,
        tempo_speed: f32,
        pitch_ratio: f32,
    ) -> StretchSample {
        let tempo = sanitize_tempo(tempo_speed);
        let pitch = sanitize_pitch(pitch_ratio);

        if self.finished {
            return StretchSample {
                sample: 0.0,
                finished: true,
            };
        }
        if !self.started {
            self.start(source, tempo, pitch);
            if self.finished {
                return StretchSample {
                    sample: 0.0,
                    finished: true,
                };
            }
        }

        let looped = source.is_looped();
        let span = source.span();
        if !looped && self.output_pos >= span {
            self.finished = true;
            return StretchSample {
                sample: 0.0,
                finished: true,
            };
        }

        while self.out_index >= self.out_len {
            if !self.refill(source, tempo, pitch, looped, span) {
                self.finished = true;
                return StretchSample {
                    sample: 0.0,
                    finished: true,
                };
            }
        }

        let raw = self.output[self.out_index];
        self.out_index += 1;
        let mut value = if raw.is_finite() { raw } else { 0.0 };
        if !looped {
            // A short stop fade to silence at the one-shot's end so the cut does not click.
            let remaining = (span - self.output_pos) / self.block_tempo;
            if remaining < self.stop_fade {
                value *= (remaining / self.stop_fade).clamp(0.0, 1.0) as f32;
            }
        }
        self.output_pos += self.block_tempo;
        let done = !looped && self.output_pos >= span;
        if done {
            self.finished = true;
        }
        StretchSample {
            sample: value,
            finished: done,
        }
    }
}
