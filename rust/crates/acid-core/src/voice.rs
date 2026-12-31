//! One mono synth voice, with one of two sources: the 303's oscillator, or a sample reader.
//!
//! Signal order: glide → source → (filter, Phase 04 Task 17) → VCA. The VCA envelope is the amp
//! envelope; accent multiplies its output. The tone stage is the same whichever source is plugged in —
//! that is the whole reason the sampler sounds like a 303 — and a sample is pitched by the note against
//! its file's root, so `SLIDE` is a slide on the tape as much as on the oscillator.

use crate::adsr::{AmpEnvSettings, LEGACY_ATTACK_MS, LEGACY_RELEASE_MS, LEGACY_SUSTAIN};
use std::sync::Arc;

use crate::envelope::Envelope;
use crate::filter::LadderFilter;
use crate::hi_q_stretch::HiqStretch;
use crate::live_stretch::{LiveStretch, SampleWindow, Wsola};
use crate::oscillator::{Oscillator, Waveform};
use crate::param;
use crate::pattern::Pattern;
use crate::sampler::Region;
use crate::sequencer::Performer;

/// The 10 ms fade shared by a loop's wrap crossfade and a one-shot region's end.
const FADE_SECONDS: f32 = 0.010;
/// Minimum amp-envelope attack and release for a sample voice, so a zero-time control still ramps
/// rather than stepping a non-zero sample head or a cut tail into a click.
pub const DECLICK_MS: f32 = 2.0;

/// Gate and accent as plain floats, so the sequencer and the UI can carry them without enums.
#[derive(Copy, Clone, Debug, Default)]
#[allow(dead_code)] // fields are read once the sequencer drives the voice in Phase 05
pub struct VoiceParams {
    pub gate: f32,
    pub accent: f32,
}

/// How much louder an accented step is, at a fully clockwise ACCENT knob: 1.6x, a little over +4 dB, which is the lift
/// a 303's accent gives. The knob scales it, so at zero an accent is neither louder nor brighter.
pub const ACCENT_GAIN: f32 = 1.6;
/// How far an accent's filter kick opens the cut-off, in octaves, at a fully clockwise ACCENT knob.
pub const ACCENT_SWEEP_OCTAVES: f32 = 3.0;
/// The accent kick's time constant. Short enough to be a "wow" at the attack rather than a brighter note: on a 303 the
/// accent pulse charges a capacitor into the cut-off and falls away in tens of milliseconds.
pub const ACCENT_DECAY_MS: f32 = 70.0;
/// MIDI velocity to output gain: linear over the full scale, `0.0..=1.0`, with `127` at unity.
pub fn velocity_to_gain(velocity: u8) -> f32 {
    f32::from(velocity.min(127)) / 127.0
}
/// SLIDE time constant: a step glides into the next note over roughly this long.
pub const GLIDE_TC_MS: f32 = 60.0;
/// DECAY knob position at launch.
pub const DEFAULT_DECAY_KNOB: f32 = 0.35;
/// ACCENT knob position at launch.
pub const DEFAULT_ACCENT_KNOB: f32 = 0.8;

/// Output staged so the factory pattern measures about -17 dBFS RMS at `volume = 1.0, drive = 0.0`, with peaks near
/// 0.85. -14 dBFS was the target, but this patch's crest factor is 5.8x, which would put peaks over 1.0 and make the
/// limiter do the level control — `tests/gain_staging.rs` requires peaks under 0.9. The figure came down from 0.92 when
/// the accent gained its +4 dB lift: the staging has to fit the loudest step, not the average one.
const AMPLITUDE: f32 = 0.88;
/// How far the filter envelope sweeps at `env_mod = 1.0`, in octaves.
pub const ENV_MOD_OCTAVES: f32 = 4.0;
/// Filter envelope attack — snappier than the VCA's.
pub(crate) const FILTER_ATTACK_MS: f32 = 1.0;
/// The filter envelope decays faster than the VCA: the classic "bwaap" is the filter closing first.
pub(crate) const FILTER_DECAY_RATIO: f32 = 0.6;
/// CUT OFF knob position at launch.
pub const DEFAULT_CUTOFF_KNOB: f32 = 0.35;
/// RESONANCE knob position at launch.
pub const DEFAULT_RESONANCE_KNOB: f32 = 0.55;
/// ENV MOD knob position at launch.
pub const DEFAULT_ENV_MOD_KNOB: f32 = 0.5;

/// What a voice reads: the 303's oscillator, or a sample and the ratio the note gives it.
///
/// Private on purpose. A [`Voice`] is built by [`Voice::oscillator`], [`Voice::sample`] or [`Voice::sample_with_hi_q`], so nothing outside this file
/// needs to know which one it holds — everything else about the voice, from the glide to the filter to the accent pulse, is
/// the same either way.
enum Source {
    Oscillator(Oscillator),
    Sample {
        /// The file, mono, at the engine's rate. `Arc` so a patch's samples are shared, never copied, and reading one is
        /// a pointer chase rather than an allocation.
        sample: Arc<[f32]>,
        /// Read position in the file, in samples. Fractional: the ratio is rarely a whole number.
        position: f32,
        /// How far `position` moves per output sample — the note's frequency over the file's root. Recomputed from the
        /// glide's `current_hz` every sample, which is what makes `SLIDE` bend the tape instead of the oscillator.
        ratio: f32,
        /// The frequency the file was recorded at, so a note at the root plays it at its own speed.
        root_hz: f32,
        /// The part of the file this voice plays, and the sustain loop it wraps inside.
        region: Region,
        /// The crossfade and end-fade length, in samples: 10 ms at this voice's rate.
        fade: f32,
    },
}

impl Source {
    /// One sample of the source, moved to `hz` — the frequency the glide has reached for this very sample.
    fn next(&mut self, hz: f32, stretch: &mut Option<StretchState>) -> f32 {
        match self {
            Source::Oscillator(oscillator) => {
                oscillator.set_frequency(hz);
                oscillator.next_sample()
            }
            Source::Sample {
                sample,
                position,
                ratio,
                root_hz,
                region,
                fade,
            } => {
                *ratio = hz / *root_hz;
                // The stretch branch runs first so an empty sample reaches the engine and marks a zero-span
                // one-shot finished instead of returning silence forever.
                if let Some(stretch) = stretch.as_mut()
                    && stretch.active
                {
                    let tempo_speed = stretch.tempo_speed;
                    let window = SampleWindow::new(sample, *region, *fade);
                    // `active_live` was sampled at note-on; a voice with no spectral engine (CHOPPER,
                    // `Voice::sample`) always falls back to WSOLA.
                    let out = if stretch.active_live {
                        stretch.engine.next_sample(&window, tempo_speed, *ratio)
                    } else if let Some(hi_q) = stretch.hi_q_engine.as_mut() {
                        hi_q.next_sample(&window, tempo_speed, *ratio)
                    } else {
                        stretch.engine.next_sample(&window, tempo_speed, *ratio)
                    };
                    stretch.finished = out.finished;
                    return out.sample;
                }
                if sample.is_empty() {
                    return 0.0;
                }
                let region = *region;
                if let Some(sustain) = region.sustain {
                    let loop_len = sustain.end - sustain.start;
                    if loop_len <= 0.0 {
                        return 0.0;
                    }
                    // Wrap before reading, so a run of any length — and any ratio — stays inside the loop.
                    if *position >= sustain.end {
                        *position = sustain.start + (*position - sustain.end).rem_euclid(loop_len);
                    }
                }
                // The region, sustain-loop and fade rules live in `SampleWindow`; the tape path reads through it.
                let window = SampleWindow::new(sample, region, *fade);
                let logical = f64::from(*position) - f64::from(region.start);
                let value = match window.read(logical) {
                    Some(value) => value,
                    None => return 0.0,
                };
                *position += *ratio;
                value
            }
        }
    }

    /// A struck note reads its file from the top. The oscillator has no position to restart, so its arm is empty.
    fn retrigger(&mut self) {
        match self {
            Source::Oscillator(_) => {}
            Source::Sample {
                position, region, ..
            } => *position = region.start,
        }
    }
}

/// The live-stretch state a sample voice owns: its WSOLA workspace (and optional spectral workspace),
/// the player's requests, the mode and quality the sounding note was struck with, live tempo speed,
/// and whether a stretched one-shot has ended.
struct StretchState {
    /// The preallocated WSOLA engine behind the `LiveStretch` seam.
    engine: Box<dyn LiveStretch>,
    /// The preallocated spectral `HI-Q` engine; absent on a WSOLA-only voice (CHOPPER and `Voice::sample`).
    hi_q_engine: Option<Box<dyn LiveStretch>>,
    requested: bool,
    active: bool,
    /// Live quality request: `true` = `LIVE` (WSOLA), the launch default; `false` = `HI-Q`.
    requested_live: bool,
    /// Quality the sounding note was struck with; sampled at note-on alongside `active`.
    active_live: bool,
    tempo_speed: f32,
    finished: bool,
}

impl StretchState {
    /// Reset the engine the current note selected, so the next note in either quality starts clean.
    fn reset_selected(&mut self) {
        if !self.active_live
            && let Some(hi_q) = self.hi_q_engine.as_mut()
        {
            hi_q.reset();
        } else {
            self.engine.reset();
        }
    }
}

/// The one factory point that picks the WSOLA engine a sample voice is built with.
fn stretch_engine(sample_rate: f32) -> Box<dyn LiveStretch> {
    Box::new(Wsola::new(sample_rate))
}

/// The spectral engine a sample voice is built with when it may play `HI-Q`.
fn hi_q_stretch_engine(sample_rate: f32) -> Box<dyn LiveStretch> {
    Box::new(HiqStretch::new(sample_rate))
}

pub struct Voice {
    source: Source,
    /// Live stretch state; only a sample voice has one.
    stretch: Option<StretchState>,
    sample_rate: f32,
    amp_env: Envelope,
    /// Current oscillator frequency in hertz; the glide moves this toward `glide_target_hz`.
    current_hz: f32,
    glide_target_hz: f32,
    glide_coeff: f32,
    /// The note's frequency before TUNING, in hertz.
    base_hz: f32,
    /// TUNING in semitones, `-12.0..=12.0`.
    tuning_semitones: f32,
    accent: bool,
    /// The level this note was struck at, `0.0..=1.0`: MIDI velocity, full scale for a step nothing struck.
    velocity_gain: f32,
    accent_amount: f32,
    /// The accent's filter kick, `1.0` at the attack and decaying each sample: the 303's accent pulse into the cut-off.
    accent_pulse: f32,
    accent_pulse_coeff: f32,
    filter: LadderFilter,
    filter_env: Envelope,
    cutoff_knob: f32,
    resonance_knob: f32,
    env_mod_knob: f32,
    /// Whether the step that was just played carried a slide, so the next note glides into place. This is the 303's half of
    /// what a start clears ([`Performer::arm`]), and it moved here from the sequencer when the clock stopped knowing what
    /// a slide was: a drum machine's step has no slide to remember.
    prev_slide: bool,
    /// A multiplier on the frequency the glide has reached: the LFO's `PITCH` destination, set per sample. `1.0` — the
    /// launch value, and the only value the 303 ever sees — is a bit-exact no-op.
    pitch_mod: f32,
    /// Octaves added to the cutoff after the knob and the filter envelope: the LFO's `CUTOFF` destination. `0.0` at rest.
    cutoff_mod_octaves: f32,
    /// The base `DECAY` knob position, kept so a per-sample offset can be taken off and put back.
    decay_knob: f32,
    /// The base amp-envelope `DECAY` position, kept separately from the tone `DECAY` for the decoupled sampler path.
    amp_decay_knob: f32,
    /// The LFO's `RESO` destination: a knob-travel offset added to the resonance knob, `0.0` for none.
    resonance_mod: f32,
    /// Whether the last sample had a non-zero resonance offset applied, so returning to zero restores the base.
    resonance_mod_active: bool,
    /// The LFO's `ENV MOD` destination: a knob-travel offset added to the envelope-amount knob, `0.0` for none.
    env_mod_mod: f32,
    /// The LFO's `DECAY` destination: a knob-travel offset added to the decay knob, `0.0` for none.
    decay_mod: f32,
    /// Whether the last sample had a non-zero decay offset applied, so returning to zero restores the base.
    decay_mod_active: bool,
}

impl Voice {
    /// The 303's voice: an oscillator through the tone stage.
    pub fn oscillator(sample_rate: f32) -> Self {
        Self::launch(
            sample_rate,
            Source::Oscillator(Oscillator::new(sample_rate)),
        )
    }

    /// A sample voice: the same tone stage, reading `sample` instead of an oscillator.
    ///
    /// `root_hz` is the frequency the file was recorded at. A note at the root reads it at its own speed, an octave up
    /// reads it twice as fast, and `SLIDE` between two notes bends the tape between their ratios — so a sampler's slide is
    /// the 303's slide, heard on a recording.
    pub fn sample(sample_rate: f32, sample: Arc<[f32]>, root_hz: f32, region: Region) -> Self {
        let region = region.clamped(sample.len());
        Self::launch_with_hi_q(
            sample_rate,
            Source::Sample {
                sample,
                position: region.start,
                ratio: 1.0,
                root_hz: root_hz.max(1.0),
                region,
                fade: FADE_SECONDS * sample_rate,
            },
            false,
        )
    }

    /// A sample voice that can play either stretch quality: the WSOLA engine plus the preallocated
    /// spectral `HI-Q` engine. The pitched sample players build their voices this way; CHOPPER's
    /// offline `HI-Q` needs no spectral workspace, so its pool and plain [`Voice::sample`] stay
    /// WSOLA-only.
    pub fn sample_with_hi_q(
        sample_rate: f32,
        sample: Arc<[f32]>,
        root_hz: f32,
        region: Region,
    ) -> Self {
        let region = region.clamped(sample.len());
        Self::launch_with_hi_q(
            sample_rate,
            Source::Sample {
                sample,
                position: region.start,
                ratio: 1.0,
                root_hz: root_hz.max(1.0),
                region,
                fade: FADE_SECONDS * sample_rate,
            },
            true,
        )
    }

    /// Point the voice at another file — a zone's sample, the note it was recorded at, and the region it plays —
    /// without a new voice, so a pool reuses its ten and a stolen voice keeps its filter state rather than being rebuilt
    /// under the finger.
    pub fn set_sample(&mut self, sample: Arc<[f32]>, root_hz: f32, region: Region) {
        let region = region.clamped(sample.len());
        self.source = Source::Sample {
            sample,
            position: region.start,
            ratio: 1.0,
            root_hz: root_hz.max(1.0),
            region,
            fade: FADE_SECONDS * self.sample_rate,
        };
        self.apply_pitch();
    }

    /// Live `STRETCH` request. A note samples it at note-on; a sounding note keeps its mode.
    pub fn set_stretch(&mut self, on: bool) {
        if let Some(stretch) = &mut self.stretch {
            stretch.requested = on;
        }
    }

    /// Live stretch quality request (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral). A note
    /// samples it at note-on; a sounding note keeps the quality it was struck with. A WSOLA-only
    /// voice has no spectral engine and always plays `LIVE`.
    pub fn set_live(&mut self, live: bool) {
        if let Some(stretch) = &mut self.stretch {
            stretch.requested_live = live;
        }
    }

    /// Session tempo speed for live stretch (`bpm / DEFAULT_BPM`), applied to sounding and future notes.
    pub fn set_tempo_speed(&mut self, tempo_speed: f32) {
        if let Some(stretch) = &mut self.stretch {
            stretch.tempo_speed = tempo_speed;
        }
    }

    /// The LFO's `PITCH` destination: a multiplier on the glide's frequency, `1.0` for none.
    ///
    /// A ratio rather than semitones because a machine with a pitch LFO computes it once per sample for all its voices, and
    /// `2^(semitones/12)` per voice per sample is the expensive half of that.
    pub fn set_pitch_mod(&mut self, ratio: f32) {
        self.pitch_mod = ratio;
    }

    /// The LFO's `CUTOFF` destination: octaves on top of the knob and the filter envelope, `0.0` for none.
    pub fn set_cutoff_mod_octaves(&mut self, octaves: f32) {
        self.cutoff_mod_octaves = octaves;
    }
    /// The LFO's `RESO` destination: knob travel added to the resonance knob, `0.0` for none.
    pub fn set_resonance_mod(&mut self, offset: f32) {
        self.resonance_mod = offset;
    }

    /// The LFO's `ENV MOD` destination: knob travel added to the envelope-amount knob, `0.0` for none.
    pub fn set_env_mod_mod(&mut self, offset: f32) {
        self.env_mod_mod = offset;
    }

    /// The LFO's `DECAY` destination: knob travel added to the decay knob, `0.0` for none.
    pub fn set_decay_mod(&mut self, offset: f32) {
        self.decay_mod = offset;
    }
    /// The oscillator voice under the name every caller had before a voice could read a sample. Kept because
    /// `tests/voice_*.rs` are separate crates and must not move.
    pub fn new(sample_rate: f32) -> Self {
        Self::oscillator(sample_rate)
    }

    fn launch(sample_rate: f32, source: Source) -> Self {
        Self::launch_with_hi_q(sample_rate, source, false)
    }

    fn launch_with_hi_q(sample_rate: f32, source: Source, with_hi_q: bool) -> Self {
        let is_sample = matches!(&source, Source::Sample { .. });
        let mut amp_env = Envelope::new(sample_rate);
        if is_sample {
            amp_env.set_declick_ms(DECLICK_MS);
        }
        amp_env.set_attack_ms(LEGACY_ATTACK_MS);
        amp_env.set_sustain(LEGACY_SUSTAIN);
        amp_env.set_release_ms(LEGACY_RELEASE_MS);
        amp_env.set_decay_seconds(param::decay_seconds(DEFAULT_DECAY_KNOB));

        let stretch = is_sample.then(|| StretchState {
            engine: stretch_engine(sample_rate),
            hi_q_engine: with_hi_q.then(|| hi_q_stretch_engine(sample_rate)),
            requested: false,
            active: false,
            requested_live: true,
            active_live: true,
            tempo_speed: 1.0,
            finished: false,
        });

        let mut voice = Self {
            source,
            stretch,
            sample_rate,
            amp_env,
            current_hz: 55.0,
            glide_target_hz: 55.0,
            glide_coeff: 1.0 - (-1.0 / (GLIDE_TC_MS * 0.001 * sample_rate)).exp(),
            base_hz: 55.0,
            tuning_semitones: 0.0,
            accent: false,
            velocity_gain: 1.0,
            accent_amount: DEFAULT_ACCENT_KNOB,
            accent_pulse: 0.0,
            accent_pulse_coeff: (-1.0 / (ACCENT_DECAY_MS * 0.001 * sample_rate)).exp(),
            filter: {
                let mut filter = LadderFilter::new(sample_rate);
                filter.set_cutoff_hz(param::cutoff_hz(DEFAULT_CUTOFF_KNOB));
                filter.set_resonance(param::resonance(DEFAULT_RESONANCE_KNOB));
                filter
            },
            filter_env: {
                let mut env = Envelope::new(sample_rate);
                env.set_attack_ms(FILTER_ATTACK_MS);
                env.set_sustain(0.0);
                env.set_release_ms(LEGACY_RELEASE_MS);
                env.set_decay_seconds(
                    FILTER_DECAY_RATIO * param::decay_seconds(DEFAULT_DECAY_KNOB),
                );
                env
            },
            cutoff_knob: DEFAULT_CUTOFF_KNOB,
            resonance_knob: DEFAULT_RESONANCE_KNOB,
            env_mod_knob: DEFAULT_ENV_MOD_KNOB,
            prev_slide: false,
            pitch_mod: 1.0,
            cutoff_mod_octaves: 0.0,
            decay_knob: DEFAULT_DECAY_KNOB,
            amp_decay_knob: DEFAULT_DECAY_KNOB,
            resonance_mod: 0.0,
            resonance_mod_active: false,
            env_mod_mod: 0.0,
            decay_mod: 0.0,
            decay_mod_active: false,
        };
        voice.apply_pitch();
        voice
    }

    /// Start a note at full velocity — auditioning, and the keyboard, have no velocity to offer.
    pub fn note_on(&mut self, hz: f32, accent: bool) {
        self.note_at(hz, accent, crate::pattern::DEFAULT_VELOCITY);
    }

    /// Start a note at a MIDI velocity, `0..=127`. Full scale is unity, so a step nobody struck sounds exactly as loud
    /// as it did before velocity existed; ACCENT stays a separate boost on top.
    pub fn note_at(&mut self, hz: f32, accent: bool, velocity: u8) {
        self.apply_note(hz, accent, velocity);
        // The sounding note samples the stretch and quality requests here; later toggles do not
        // change it. Only the selected engine is reset.
        if let Some(stretch) = &mut self.stretch {
            stretch.active = stretch.requested;
            stretch.active_live = stretch.requested_live;
            stretch.finished = false;
            stretch.reset_selected();
        }
        // A struck note starts its file from the top; on the oscillator this is nothing to do.
        self.source.retrigger();
        self.amp_env.gate_on();
        self.filter_env.gate_on();
    }

    /// Start a note's envelope and pitch while leaving a sample's read position where it is — the RE-PLAYER's carry-on
    /// note (`RESTART` off while a held sample is still advancing).
    pub fn note_continue(&mut self, hz: f32, accent: bool, velocity: u8) {
        self.apply_note(hz, accent, velocity);
        self.amp_env.gate_on();
        self.filter_env.gate_on();
    }

    fn apply_note(&mut self, hz: f32, accent: bool, velocity: u8) {
        self.velocity_gain = velocity_to_gain(velocity);
        self.base_hz = hz;
        self.accent = accent;
        // A note either carries the accent pulse or it does not — the 303 retriggers the accent with the note.
        self.accent_pulse = if accent { 1.0 } else { 0.0 };
        self.apply_pitch();
    }

    pub fn set_pitch(&mut self, hz: f32) {
        self.base_hz = hz;
        self.apply_pitch();
    }

    /// SLIDE: move to `hz` without retriggering the envelope. Exponential, `GLIDE_TC_MS` time constant.
    pub fn glide_to(&mut self, hz: f32) {
        self.base_hz = hz;
        self.glide_target_hz = hz * 2f32.powf(self.tuning_semitones / 12.0);
    }

    /// Where the glide is heading, in hertz (for tests and UI readback).
    pub fn glide_target_hz(&self) -> f32 {
        self.glide_target_hz
    }

    /// TUNING in semitones, `-12.0..=12.0`.
    ///
    /// A value that has not changed is not reapplied, under the same rule as the envelope's setters and for a sharper
    /// reason: re-stating the tuning restarts the glide from wherever it had got to, so a machine that pushes its knobs at
    /// every block — the sampler does — would retune a note mid-slide into its destination.
    pub fn set_tuning_semitones(&mut self, semitones: f32) {
        if semitones == self.tuning_semitones {
            return;
        }
        self.tuning_semitones = semitones;
        self.apply_pitch();
    }

    /// WAVEFORM: the oscillator's, and the oscillator's only. A sample voice has no waveform to set, which is why the
    /// getter reports `None` rather than naming a shape it is not making.
    pub fn set_waveform(&mut self, waveform: Waveform) {
        match &mut self.source {
            Source::Oscillator(oscillator) => oscillator.set_waveform(waveform),
            Source::Sample { .. } => {}
        }
    }

    pub fn waveform(&self) -> Option<Waveform> {
        match &self.source {
            Source::Oscillator(oscillator) => Some(oscillator.waveform()),
            Source::Sample { .. } => None,
        }
    }

    /// DECAY knob in `0.0..=1.0`, mapped by [`param::decay_seconds`].
    pub fn set_decay_knob(&mut self, knob: f32) {
        self.decay_knob = knob.clamp(0.0, 1.0);
        self.amp_decay_knob = self.decay_knob;
        let seconds = param::decay_seconds(self.decay_knob);
        self.amp_env.set_decay_seconds(seconds);
        self.filter_env
            .set_decay_seconds(FILTER_DECAY_RATIO * seconds);
    }

    /// The tone `DECAY` knob for a machine whose amp decay has its own control: it moves only the filter envelope.
    pub fn set_filter_decay_knob(&mut self, knob: f32) {
        self.decay_knob = knob.clamp(0.0, 1.0);
        self.filter_env
            .set_decay_seconds(FILTER_DECAY_RATIO * param::decay_seconds(self.decay_knob));
    }

    /// The four amp-envelope controls for the sampler/poly-sampler path. The setters guard unchanged values, so
    /// re-stating the same settings every block does not restart a ramp.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        let mapped = settings.mapped();
        self.amp_decay_knob = settings.decay;
        self.amp_env.set_attack_ms(mapped.attack_ms);
        self.amp_env.set_decay_seconds(mapped.decay_seconds);
        self.amp_env.set_sustain(mapped.sustain);
        self.amp_env.set_release_ms(mapped.release_ms);
    }

    /// CUT OFF knob in `0.0..=1.0`.
    pub fn set_cutoff_knob(&mut self, knob: f32) {
        self.cutoff_knob = knob.clamp(0.0, 1.0);
    }

    /// RESONANCE knob in `0.0..=1.0`.
    pub fn set_resonance_knob(&mut self, knob: f32) {
        self.resonance_knob = knob.clamp(0.0, 1.0);
        self.filter
            .set_resonance(param::resonance(self.resonance_knob));
    }

    /// ENV MOD knob in `0.0..=1.0`: how far the envelope sweeps the cutoff.
    pub fn set_env_mod_knob(&mut self, knob: f32) {
        self.env_mod_knob = param::env_mod(knob);
    }

    /// ACCENT knob in `0.0..=1.0`: how much an accented note pushes.
    pub fn set_accent_knob(&mut self, knob: f32) {
        self.accent_amount = param::accent_amount(knob);
    }

    pub fn note_off(&mut self) {
        self.amp_env.gate_off();
    }

    /// Cut this voice to silence immediately, without the release ramp, for panic.
    pub fn panic(&mut self) {
        self.amp_env.silence_now();
        self.filter_env.silence_now();
        self.filter.reset();
        self.accent_pulse = 0.0;
        if let Source::Sample {
            position, region, ..
        } = &mut self.source
        {
            *position = region.start;
        }
        if let Some(stretch) = &mut self.stretch {
            stretch.engine.reset();
            if let Some(hi_q) = stretch.hi_q_engine.as_mut() {
                hi_q.reset();
            }
            stretch.finished = false;
        }
    }

    pub fn is_active(&self) -> bool {
        !self.amp_env.is_idle()
    }

    /// Whether a sample source has read past its region's end (or to it). The oscillator has no end, so it is never
    /// finished.
    pub fn sample_finished(&self) -> bool {
        match &self.source {
            Source::Sample {
                position, region, ..
            } => {
                if let Some(stretch) = &self.stretch
                    && stretch.active
                {
                    // A sustain loop never finishes; a stretched one-shot ends when its engine says so.
                    return stretch.finished && !region.is_looped();
                }
                *position >= region.end
            }
            Source::Oscillator(_) => false,
        }
    }

    /// Whether this voice preallocated the spectral `HI-Q` engine (tests only).
    #[cfg(test)]
    pub(crate) fn has_hi_q_engine(&self) -> bool {
        self.stretch
            .as_ref()
            .is_some_and(|stretch| stretch.hi_q_engine.is_some())
    }

    /// The amp envelope's level right now, `0.0..=1.0` — what this voice is doing, for a pool choosing which one to steal.
    pub fn level(&self) -> f32 {
        self.amp_env.level()
    }

    fn apply_pitch(&mut self) {
        let hz = self.base_hz * 2f32.powf(self.tuning_semitones / 12.0);
        self.current_hz = hz;
        self.glide_target_hz = hz;
        // The oscillator takes its frequency now; a sample recomputes its ratio per sample from `current_hz`, because the
        // glide moves one sample at a time and the tape has to follow it.
        match &mut self.source {
            Source::Oscillator(oscillator) => oscillator.set_frequency(hz),
            Source::Sample { root_hz, ratio, .. } => *ratio = hz / *root_hz,
        }
    }

    fn accent_gain(&self) -> f32 {
        if self.accent {
            1.0 + self.accent_amount * (ACCENT_GAIN - 1.0)
        } else {
            1.0
        }
    }

    /// Kept for symmetry with the filter/VCA stages that follow; the rate never changes after
    /// construction.
    #[allow(dead_code)]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// One sample of the voice: glide, source, filter, VCA, accent.
    ///
    /// The block form is [`Performer::render`]; a polyphonic machine sums its voices sample by sample instead of into ten
    /// scratch buffers, so it asks for one sample at a time and this is the same arithmetic either way.
    pub fn tick(&mut self) -> f32 {
        let amp = AMPLITUDE * self.accent_gain() * self.velocity_gain;

        // Glide first: the oscillator must be at the right frequency for this very sample.
        if (self.glide_target_hz - self.current_hz).abs() < 0.01 {
            self.current_hz = self.glide_target_hz;
        } else {
            self.current_hz += (self.glide_target_hz - self.current_hz) * self.glide_coeff;
        }

        // The decay offset is applied before the envelopes advance this sample: only the modulated path pays for the
        // logarithm, and returning to zero restores the base knob's seconds once.
        if self.decay_mod != 0.0 {
            let tone_seconds =
                param::decay_seconds((self.decay_knob + self.decay_mod).clamp(0.0, 1.0));
            let amp_seconds =
                param::decay_seconds((self.amp_decay_knob + self.decay_mod).clamp(0.0, 1.0));
            self.amp_env.set_decay_seconds(amp_seconds);
            self.filter_env
                .set_decay_seconds(FILTER_DECAY_RATIO * tone_seconds);
            self.decay_mod_active = true;
        } else if self.decay_mod_active {
            self.amp_env
                .set_decay_seconds(param::decay_seconds(self.amp_decay_knob));
            self.filter_env
                .set_decay_seconds(FILTER_DECAY_RATIO * param::decay_seconds(self.decay_knob));
            self.decay_mod_active = false;
        }

        let amp_level = self.amp_env.next();
        let filter_level = self.filter_env.next();
        // The accent kick: the pulse opens the cut-off and falls away in tens of milliseconds, so an accented note
        // is a "wow" at the attack rather than a uniformly brighter note. The ACCENT knob scales it, and at zero it
        // is nothing.
        let kick = ACCENT_SWEEP_OCTAVES * self.accent_amount * self.accent_pulse;
        self.accent_pulse *= self.accent_pulse_coeff;
        let env_mod = (self.env_mod_knob + self.env_mod_mod).clamp(0.0, 1.0);
        let octaves = ENV_MOD_OCTAVES * env_mod * filter_level + kick + self.cutoff_mod_octaves;
        let cutoff = param::cutoff_hz(self.cutoff_knob) * 2f32.powf(octaves);
        self.filter.set_cutoff_hz(cutoff);

        // Resonance modulation is likewise lazy on the flat path: zero offset leaves what `set_resonance_knob` set.
        if self.resonance_mod != 0.0 || self.resonance_mod_active {
            let resonance =
                param::resonance((self.resonance_knob + self.resonance_mod).clamp(0.0, 1.0));
            self.filter.set_resonance(resonance);
            self.resonance_mod_active = self.resonance_mod != 0.0;
        }

        let hz = self.current_hz * self.pitch_mod;
        let filtered = self.filter.process(self.source.next(hz, &mut self.stretch));
        let sample = (filtered * amp_level * amp).clamp(-0.999, 0.999);
        // Flush denormals: a released note leaves the filter ringing at 1e-30 magnitudes, which
        // costs CPU on every later sample for no audible signal.
        if sample.abs() < 1e-20 { 0.0 } else { sample }
    }
}

impl Performer for Voice {
    /// The 303's reading of a step: a rest closes the gate, a slide glides into the next note without retriggering the
    /// envelopes, and anything else is struck at its own velocity and accent.
    fn step(&mut self, at: usize, pattern: &Pattern) {
        let step = &pattern.steps[at];
        // A rest, and a note transposed outside the instrument's range, are the same thing to the voice: silence. The
        // step keeps its flags and its note, so transposing back brings it in again.
        if !step.on || !step.audible() {
            self.note_off();
            // A rest cannot glide out of anything. A rest keeps its flags, so it may carry `slide`; letting that through
            // would retune the next note with the gate still shut and it would never sound.
            self.prev_slide = false;
            return;
        }
        if self.prev_slide {
            // The previous step asked to slide into this one: retune without retriggering the envelopes.
            self.glide_to(step.hz());
        } else {
            // A step carries its own velocity; `note_on` would play it at full scale.
            self.note_at(step.hz(), step.accent, step.velocity);
        }
        self.prev_slide = step.slide;
    }

    /// The gate closes; the release tail fades rather than being cut.
    fn release(&mut self) {
        self.note_off();
    }

    fn render(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            *slot = self.tick();
        }
    }

    /// A start strikes its first note: the slide history belongs to the run, so the last step of the run before cannot
    /// retune it with the gate still shut.
    fn arm(&mut self) {
        self.prev_slide = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::Loop;

    fn ramp(len: usize) -> Arc<[f32]> {
        (0..len)
            .map(|i| i as f32 / len as f32)
            .collect::<Vec<_>>()
            .into()
    }

    #[test]
    fn an_empty_stretched_sample_finishes_instead_of_pinning_a_voice() {
        let mut voice = Voice::sample(
            48_000.0,
            Arc::from(Vec::<f32>::new()),
            440.0,
            Region::whole(0),
        );
        voice.set_stretch(true);
        voice.note_on(440.0, false);
        for _ in 0..4 {
            assert_eq!(voice.tick(), 0.0);
        }
        assert!(
            voice.sample_finished(),
            "an empty stretched one-shot is finished, not silently endless"
        );
    }

    #[test]
    fn a_stretched_one_shot_finishes_while_a_sustain_loop_never_does() {
        let mut one_shot = Voice::sample(48_000.0, ramp(4_800), 440.0, Region::whole(4_800));
        one_shot.set_stretch(true);
        one_shot.note_on(440.0, false);
        assert!(!one_shot.sample_finished());
        for _ in 0..12_000 {
            one_shot.tick();
        }
        assert!(one_shot.sample_finished(), "the stretched one-shot ends");

        let looped = Region {
            start: 0.0,
            end: 4_800.0,
            sustain: Some(Loop {
                start: 1_000.0,
                end: 3_000.0,
            }),
        };
        let mut loop_voice = Voice::sample(48_000.0, ramp(4_800), 440.0, looped);
        loop_voice.set_stretch(true);
        loop_voice.note_on(440.0, false);
        for _ in 0..48_000 {
            loop_voice.tick();
        }
        assert!(
            !loop_voice.sample_finished(),
            "a stretched sustain loop never finishes"
        );
    }

    #[test]
    fn panic_resets_a_finished_stretched_engine() {
        let mut voice = Voice::sample(48_000.0, ramp(4_800), 440.0, Region::whole(4_800));
        voice.set_stretch(true);
        voice.note_on(440.0, false);
        for _ in 0..12_000 {
            voice.tick();
        }
        assert!(voice.sample_finished(), "the stretched one-shot ended");

        voice.panic();
        assert!(!voice.sample_finished(), "panic clears the finished state");
        // A reset engine starts its one-shot again; an unreset one would report finished on the very next pull.
        for _ in 0..4 {
            voice.tick();
        }
        assert!(
            !voice.sample_finished(),
            "panic rewound the stretch engine instead of leaving it finished"
        );
    }

    #[test]
    fn note_continue_keeps_the_sample_position_and_reopens_both_gates() {
        let sample: Arc<[f32]> = (0..480)
            .map(|i| i as f32 / 480.0)
            .collect::<Vec<_>>()
            .into();
        let mut voice = Voice::sample(48_000.0, sample, 440.0, Region::whole(480));
        voice.note_on(440.0, false);
        for _ in 0..100 {
            voice.tick();
        }
        voice.note_off();
        for _ in 0..2_000 {
            voice.tick();
        }
        assert!(!voice.is_active(), "the release ran out");
        let before = match &voice.source {
            Source::Sample { position, .. } => *position,
            Source::Oscillator(_) => unreachable!(),
        };
        voice.note_continue(880.0, true, 127);
        let after = match &voice.source {
            Source::Sample { position, .. } => *position,
            Source::Oscillator(_) => unreachable!(),
        };
        assert_eq!(
            after, before,
            "note_continue must not rewind the read position"
        );
        assert!(voice.is_active(), "note_continue reopens the amp gate");
        assert!(voice.accent, "note_continue takes the new accent");
        assert!(
            (voice.glide_target_hz() - 880.0).abs() < 1e-3,
            "note_continue takes the new pitch"
        );
    }

    #[test]
    fn sample_finished_is_true_at_or_past_the_region_end_and_false_for_an_oscillator() {
        let sample: Arc<[f32]> = vec![0.0; 480].into();
        let mut voice = Voice::sample(48_000.0, sample.clone(), 440.0, Region::whole(480));
        assert!(!voice.sample_finished());
        voice.note_at(440.0, false, 127);
        for _ in 0..1_000 {
            voice.tick();
        }
        assert!(
            voice.sample_finished(),
            "the one-shot region has been read to its end"
        );
        let oscillator = Voice::new(48_000.0);
        assert!(!oscillator.sample_finished());
    }

    #[test]
    fn sample_voice_hi_q_engine_follows_the_constructor() {
        let source = ramp(480);
        let wsola_only = Voice::sample(48_000.0, Arc::clone(&source), 440.0, Region::whole(480));
        assert!(!wsola_only.has_hi_q_engine());
        let both = Voice::sample_with_hi_q(48_000.0, source, 440.0, Region::whole(480));
        assert!(both.has_hi_q_engine());
    }

    #[test]
    fn a_resonance_offset_returning_to_zero_restores_the_base_resonance() {
        let mut voice = Voice::new(48_000.0);
        voice.set_resonance_knob(0.4);
        voice.note_on(55.0, false);
        voice.set_resonance_mod(0.3);
        voice.tick();
        assert!(voice.resonance_mod_active);
        assert!(
            (voice.filter.resonance() - param::resonance(0.7)).abs() < 1e-6,
            "the offset moved the filter resonance"
        );
        voice.set_resonance_mod(0.0);
        voice.tick();
        assert!(!voice.resonance_mod_active);
        assert_eq!(
            voice.filter.resonance(),
            param::resonance(0.4),
            "returning the offset to zero restores the base resonance"
        );
    }
}
