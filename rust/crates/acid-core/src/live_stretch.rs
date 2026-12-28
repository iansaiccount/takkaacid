//! A pure-Rust per-voice live stretch engine: decouples a sample's duration (tempo) from its pitch.
//!
//! The engine sits behind the [`LiveStretch`] seam so another algorithm can drop in later. `Wsola` is
//! the granular implementation: fixed-length grains overlap-added with complementary Hann windows, a
//! WSOLA similarity search around each grain's nominal start, and per-sample pitch integration inside
//! a grain. `HiqStretch` (in `hi_q_stretch.rs`) is the spectral implementation. Every buffer is
//! allocated in [`Wsola::new`]; [`LiveStretch::reset`] and [`LiveStretch::next_sample`] allocate nothing
//! and never lock.

use crate::sampler::Region;
use crate::timing::{DEFAULT_BPM, clamp_bpm};

/// Output-time grain length in seconds.
const GRAIN_SECONDS: f32 = 0.040;
/// WSOLA similarity search radius in seconds.
const SEARCH_SECONDS: f32 = 0.012;
/// Output-time stop fade at the end of a one-shot region, in seconds.
const STOP_FADE_SECONDS: f32 = 0.010;
/// Coarse search step in source samples; refined to one-sample resolution around the best.
const SEARCH_COARSE_STEP: usize = 4;
/// Every Nth continuation sample the WSOLA similarity search compares. Striding the template cuts
/// search reads without changing the grain/hop sizes or the one-sample refinement.
const SEARCH_TEMPLATE_STRIDE: usize = 2;

/// The playback speed for a tempo: `clamp_bpm(bpm) / DEFAULT_BPM`. A higher speed shortens a
/// stretched sample's duration; invalid or non-positive tempos fall back to `1.0` (launch tempo).
pub fn tempo_speed(bpm: f32) -> f32 {
    if !bpm.is_finite() || bpm <= 0.0 {
        return 1.0;
    }
    clamp_bpm(bpm) / DEFAULT_BPM
}

/// A logical view of a sample under a [`Region`]: logical position `0` is `region.start`, the same
/// region, sustain-loop and 10 ms fade rules the tape path applies, with fractional linear
/// interpolation.
#[derive(Clone, Copy, Debug)]
pub struct SampleWindow<'a> {
    pub sample: &'a [f32],
    pub region: Region,
    /// Fade length in source samples, e.g. 10 ms at the voice's sample rate.
    pub fade: f32,
}

impl<'a> SampleWindow<'a> {
    /// `fade` is a length in source samples (10 ms at the voice rate for the tape path's fades).
    pub fn new(sample: &'a [f32], region: Region, fade: f32) -> Self {
        Self {
            sample,
            region,
            fade,
        }
    }

    /// The length of the playback region in source samples.
    pub fn span(&self) -> f64 {
        let span = self.region.end - self.region.start;
        if span.is_finite() && span > 0.0 {
            span as f64
        } else {
            0.0
        }
    }

    /// Whether the region has a usable sustain loop; malformed loops behave as one-shots.
    pub fn is_looped(&self) -> bool {
        self.region.is_looped()
    }

    /// One sample at a logical position inside the region, or `None` past a one-shot region's end
    /// (or before its start).
    ///
    /// The fade arithmetic runs in `f64` and rounds once at the end; the exact values are pinned by
    /// the fade tests in `tests/live_stretch.rs`.
    pub fn read(&self, position: f64) -> Option<f32> {
        if !position.is_finite() || position < 0.0 || self.sample.is_empty() {
            return None;
        }
        if !self.region.start.is_finite() || !self.region.end.is_finite() {
            return None;
        }
        let absolute = self.region.start as f64 + position;
        let bounds = read_bounds(self.region);
        if let ReadBounds::Malformed = bounds {
            return None;
        }
        if let ReadBounds::Loop {
            start: loop_start,
            end: loop_end,
        } = bounds
        {
            let loop_len = loop_end - loop_start;
            let pos = wrap_position(absolute, self.region, bounds)?;
            let value = read_interpolated(self.sample, pos, self.region, bounds);
            // The last 10 ms of the loop blends into the material that precedes the loop start, so a
            // wrap continues the wave wherever there is material before the loop start.
            let fade_len = (self.fade as f64)
                .min(loop_start)
                .min(loop_len / 4.0)
                .max(0.0);
            if fade_len > 0.0 && pos >= loop_end - fade_len {
                let weight = ((pos - (loop_end - fade_len)) / fade_len).clamp(0.0, 1.0);
                let behind = read_interpolated(self.sample, pos - loop_len, self.region, bounds);
                return Some(((value as f64) * (1.0 - weight) + (behind as f64) * weight) as f32);
            }
            return Some(value);
        }
        if absolute >= self.region.end as f64 {
            return None;
        }
        let value = read_interpolated(self.sample, absolute, self.region, bounds);
        let span = (self.region.end - self.region.start) as f64;
        let fade_len = (self.fade as f64).min(span).max(0.0);
        if fade_len > 0.0 && absolute >= self.region.end as f64 - fade_len {
            let weight = ((self.region.end as f64 - absolute) / fade_len).clamp(0.0, 1.0);
            return Some(((value as f64) * weight) as f32);
        }
        Some(value)
    }
}

/// How reading treats a region: a one-shot, a usable sustain loop (the one
/// [`Region::is_looped`] rule), or a malformed loop that reads nothing.
#[derive(Clone, Copy)]
enum ReadBounds {
    OneShot,
    Loop { start: f64, end: f64 },
    Malformed,
}

fn read_bounds(region: Region) -> ReadBounds {
    match region.sustain {
        None => ReadBounds::OneShot,
        Some(sustain) if region.is_looped() => ReadBounds::Loop {
            start: sustain.start as f64,
            end: sustain.end as f64,
        },
        Some(_) => ReadBounds::Malformed,
    }
}

/// Wrap an absolute position at the active loop, or return `None` when a one-shot
/// position reaches the region end. `read_bounds` is the one place that chooses
/// loop versus one-shot; this applies the chosen bounds.
fn wrap_position(position: f64, region: Region, bounds: ReadBounds) -> Option<f64> {
    match bounds {
        ReadBounds::Loop { start, end } => {
            let len = end - start;
            Some(if position >= end {
                start + (position - end).rem_euclid(len)
            } else {
                position
            })
        }
        ReadBounds::OneShot => (position < region.end as f64).then_some(position),
        ReadBounds::Malformed => None,
    }
}

/// One sample of the file at an absolute position, linearly interpolated. This mirrors the tape
/// path's reading rules so the stretch and tape paths hear the same region.
fn read_interpolated(sample: &[f32], position: f64, region: Region, bounds: ReadBounds) -> f32 {
    if position < 0.0 {
        return 0.0;
    }
    let Some(position) = wrap_position(position, region, bounds) else {
        return 0.0;
    };
    let index = position as usize;
    let fraction = (position - index as f64) as f32;
    let low = sample.get(index).copied().unwrap_or(0.0);
    let Some(next) = wrap_position(position + 1.0, region, bounds) else {
        return low;
    };
    let high = sample.get(next as usize).copied().unwrap_or(0.0);
    low + (high - low) * fraction
}

/// One output sample pulled from a [`LiveStretch`] engine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StretchSample {
    pub sample: f32,
    pub finished: bool,
}

/// A per-voice live duration/pitch engine. All state is preallocated; `reset` and `next_sample`
/// allocate nothing.
pub trait LiveStretch: Send {
    fn reset(&mut self);

    /// Pull one output sample. `tempo_speed = bpm / DEFAULT_BPM` sets duration and `pitch_ratio =
    /// hz / root_hz` sets pitch. Controls arrive per sample, so live tempo and pitch (glide, LFO,
    /// tuning) changes are continuous rather than latched at a grain boundary.
    fn next_sample(
        &mut self,
        source: &SampleWindow<'_>,
        tempo_speed: f32,
        pitch_ratio: f32,
    ) -> StretchSample;
}

#[derive(Clone, Copy, Debug, Default)]
struct GrainState {
    /// Logical source position for the next output sample.
    position: f64,
    /// Output-sample index within the grain.
    t: usize,
    active: bool,
    /// The first grain starts at full level (no fade-in, preserving the note's attack).
    first: bool,
}

/// A fixed-buffer WSOLA/granular stretch engine.
pub struct Wsola {
    grain_len: usize,
    hop: usize,
    search_radius: usize,
    stop_fade: f32,
    started: bool,
    finished: bool,
    /// Nominal source position corresponding to the current output tick, advanced by `tempo_speed`
    /// per output sample.
    macro_position: f64,
    cur: GrainState,
    prev: GrainState,
    template: Vec<f32>,
}

impl Wsola {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let mut grain_len = ((sr * GRAIN_SECONDS).round() as usize).max(8);
        if !grain_len.is_multiple_of(2) {
            grain_len += 1;
        }
        let hop = (grain_len / 2).max(1);
        let search_radius = ((sr * SEARCH_SECONDS).round() as usize).max(1);
        let template_len = ((hop / 2) / SEARCH_TEMPLATE_STRIDE).max(1);
        let stop_fade = (sr * STOP_FADE_SECONDS).max(1.0);
        Self {
            grain_len,
            hop,
            search_radius,
            stop_fade,
            started: false,
            finished: false,
            macro_position: 0.0,
            cur: GrainState::default(),
            prev: GrainState::default(),
            template: vec![0.0; template_len],
        }
    }

    fn window(t: usize, grain_len: usize, first: bool) -> f32 {
        if first && t < grain_len / 2 {
            return 1.0;
        }
        let x = t as f32 / grain_len as f32;
        0.5 - 0.5 * (2.0 * std::f32::consts::PI * x).cos()
    }

    /// Promote the finished-overlap grain and schedule the next one at the nominal macro start,
    /// aligned by WSOLA against the previous grain's continuation.
    fn schedule_boundary(&mut self, source: &SampleWindow<'_>, tempo: f64, pitch: f64) {
        self.prev = self.cur;
        let span = source.span();
        let remaining = if source.is_looped() {
            f64::INFINITY
        } else {
            (span - self.macro_position) / tempo
        };
        // The grain's middle (`hop` output samples in) must land on `macro_position + hop*tempo`;
        // with per-sample pitch advance its start is therefore `macro_position + (tempo - pitch)*hop`.
        let centered = self.macro_position + (tempo - pitch) * self.hop as f64;
        // The final grain is cut short by the one-shot end (`remaining < hop`). When tempo > pitch
        // its nominal start runs past the source end and skips the tail, so pull it back until its
        // remaining output samples end exactly on the source end, and skip the search offset so it
        // stays on the tail.
        let max_start = if !source.is_looped() && remaining < self.hop as f64 {
            (span - remaining * pitch).max(0.0)
        } else {
            f64::INFINITY
        };
        let clamped = centered > max_start;
        let nominal = centered.max(0.0).min(max_start);
        let offset = if clamped {
            0.0
        } else {
            self.search_offset(source, nominal, pitch)
        };
        let position = (nominal + offset).max(0.0);
        self.cur = GrainState {
            position,
            t: 0,
            active: true,
            first: false,
        };
    }

    /// Find the offset within the search radius whose resampled overlap best correlates with the
    /// previous grain's continuation. Low-energy material falls back to the nominal start.
    fn search_offset(&mut self, source: &SampleWindow<'_>, nominal: f64, pitch: f64) -> f64 {
        let mut template_energy = 0.0f64;
        let mut pos = self.prev.position;
        let stride = pitch * SEARCH_TEMPLATE_STRIDE as f64;
        for slot in self.template.iter_mut() {
            let value = sample_value(source, pos);
            *slot = value;
            template_energy += (value as f64) * (value as f64);
            pos += stride;
        }
        if template_energy <= 1e-9 || !template_energy.is_finite() {
            return 0.0;
        }

        // The Cauchy-Schwarz maximum for the normalised score is `sqrt(template_energy)`. When the
        // nominal start already reaches it (the tape-identical tempo == pitch case), no candidate
        // can score higher, so stop instead of scanning the whole radius.
        let maximum = template_energy.sqrt();
        let at_maximum = |score: f64| score >= maximum - 1e-9 * maximum.max(1.0);

        let radius = self.search_radius as i64;
        let mut best_offset = 0i64;
        let mut best_score = self.score(source, nominal, pitch);
        if at_maximum(best_score) {
            return 0.0;
        }
        let mut d = SEARCH_COARSE_STEP as i64;
        while d <= radius {
            for candidate in [d, -d] {
                let score = self.score(source, nominal + candidate as f64, pitch);
                if score > best_score + 1e-9 {
                    best_score = score;
                    best_offset = candidate;
                    if at_maximum(best_score) {
                        return best_offset as f64;
                    }
                }
            }
            d += SEARCH_COARSE_STEP as i64;
        }
        let coarse = best_offset;
        let refine = SEARCH_COARSE_STEP as i64 - 1;
        for delta in -refine..=refine {
            let candidate = coarse + delta;
            if candidate == coarse || candidate.abs() > radius {
                continue;
            }
            let score = self.score(source, nominal + candidate as f64, pitch);
            if score > best_score + 1e-9 {
                best_score = score;
                best_offset = candidate;
                if at_maximum(best_score) {
                    break;
                }
            }
        }
        best_offset as f64
    }

    fn score(&self, source: &SampleWindow<'_>, position: f64, pitch: f64) -> f64 {
        let mut dot = 0.0f64;
        let mut energy = 0.0f64;
        let mut pos = position;
        let stride = pitch * SEARCH_TEMPLATE_STRIDE as f64;
        for &template in &self.template {
            let value = sample_value(source, pos) as f64;
            dot += value * template as f64;
            energy += value * value;
            pos += stride;
        }
        // The template's own energy is the same for every candidate offset, so omitting it from
        // the normalised correlation leaves the choice of offset unchanged.
        if energy <= 1e-12 || !energy.is_finite() {
            f64::NEG_INFINITY
        } else {
            dot / energy.sqrt()
        }
    }
}

fn sample_value(source: &SampleWindow<'_>, position: f64) -> f32 {
    match source.read(position) {
        Some(value) if value.is_finite() => value,
        _ => 0.0,
    }
}

fn sanitize_tempo(tempo_speed: f32) -> f64 {
    if tempo_speed.is_finite() && tempo_speed > 0.0 {
        (tempo_speed as f64).min(1.0e6)
    } else {
        1.0
    }
}

fn sanitize_pitch(pitch_ratio: f32) -> f64 {
    if pitch_ratio.is_finite() && pitch_ratio > 0.0 {
        (pitch_ratio as f64).min(1.0e6)
    } else {
        1.0
    }
}

impl LiveStretch for Wsola {
    fn reset(&mut self) {
        self.started = false;
        self.finished = false;
        self.macro_position = 0.0;
        self.cur = GrainState::default();
        self.prev = GrainState::default();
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
            self.started = true;
            self.cur = GrainState {
                position: 0.0,
                t: 0,
                active: true,
                first: true,
            };
            self.prev = GrainState::default();
        } else if self.cur.t == self.hop {
            self.schedule_boundary(source, tempo, pitch);
        }

        let looped = source.is_looped();
        let span = source.span();
        let remaining = if looped {
            f64::INFINITY
        } else {
            (span - self.macro_position) / tempo
        };
        if !looped && remaining <= 0.0 {
            self.finished = true;
            return StretchSample {
                sample: 0.0,
                finished: true,
            };
        }

        let mut value = 0.0f32;
        if self.cur.active {
            let weight = Self::window(self.cur.t, self.grain_len, self.cur.first);
            value += weight * sample_value(source, self.cur.position);
        }
        if self.prev.active {
            let weight = Self::window(self.prev.t, self.grain_len, self.prev.first);
            value += weight * sample_value(source, self.prev.position);
        }
        if !looped && remaining < self.stop_fade as f64 {
            value *= (remaining / self.stop_fade as f64).clamp(0.0, 1.0) as f32;
        }
        if !value.is_finite() {
            value = 0.0;
        }

        self.macro_position += tempo;
        if self.cur.active {
            self.cur.position += pitch;
            self.cur.t += 1;
        }
        if self.prev.active {
            self.prev.position += pitch;
            self.prev.t += 1;
        }

        let finished = !looped && self.macro_position >= span;
        if finished {
            self.finished = true;
        }
        StretchSample {
            sample: value,
            finished,
        }
    }
}
