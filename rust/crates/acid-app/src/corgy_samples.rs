//! CORGY's 48-multisound sample bank.
//!
//! Provenance: every sample here is either a clearly licensed CC0 recording already shipped in the
//! repository (`kits/samples` via [`crate::sampler_patches::POOL`], and the CC0 `808` kit WAVs) or
//! self-authored procedural PCM synthesised in Rust at the engine rate. No Korg ROM samples and no
//! new downloads are used; the per-recording sources, licences and the non-affiliation disclaimer
//! are recorded in `corgy_banks/CREDITS.md`.
//!
//! Every [`Multisound`] has zones covering MIDI 0..=127, looped where the sound sustains. The whole
//! bank is cached per engine rate, like `sampler_patches` and `kits`, because decoding is UI-thread
//! work and the audio thread only reads the published `Arc<CorgyBank>`.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

use acid_core::corgy::{CorgyBank, Multisound};
use acid_core::drums::Drum;
use acid_core::sampler::{Loop, Region, Zone};

use crate::kits;
use crate::sampler_patches::POOL;
use crate::wav;

/// Middle C, the root of every self-authored procedural sample and every unpitched drum.
const ROOT_C4: f32 = 261.625_56;
/// Peak amplitude of every synthesized sample, leaving headroom under the engine's voice gain.
const PEAK: f32 = 0.8;

/// Which self-authored waveform a procedural sample is synthesised from.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
enum WaveKind {
    Piano,
    TineEPiano,
    DrawbarOrgan,
    Fretless,
    SynthBass,
    Vibes,
    Tubular,
    Voices,
    Choir,
    Brass1,
    Brass2,
    Sax,
    DwgsPiano,
    DwgsBass,
    DwgsBell,
    Square,
    Saw,
    Pulse25,
    PanFlute,
}

/// Where one zone's sample comes from, and the cache key for it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
enum SampleKey {
    Pool(&'static str),
    Kit808(usize),
    Wave(WaveKind),
}

fn kit_key(drum: Drum) -> SampleKey {
    SampleKey::Kit808(drum.index())
}

/// The decoded sample cache for one bank build.
struct Samples {
    rate: f32,
    cache: HashMap<SampleKey, Arc<[f32]>>,
}

impl Samples {
    fn new(rate: f32) -> Self {
        Self {
            rate,
            cache: HashMap::new(),
        }
    }

    fn get(&mut self, key: SampleKey) -> Arc<[f32]> {
        if let Some(sample) = self.cache.get(&key) {
            return Arc::clone(sample);
        }
        let sample = match key {
            SampleKey::Pool(name) => {
                let entry = POOL
                    .iter()
                    .find(|entry| entry.name == name)
                    .unwrap_or_else(|| panic!("no bundled recording is called {name}"));
                wav::decode(entry.bytes, self.rate).unwrap_or_else(|error| {
                    panic!("the bundled recording {name} does not decode: {error}")
                })
            }
            SampleKey::Kit808(slot) => {
                let drum = Drum::ALL[slot];
                let bytes = kits::factory_voice_bytes(kits::DEFAULT_FACTORY_KIT, drum)
                    .unwrap_or_else(|| panic!("the 808 kit has no voice in slot {slot}"));
                wav::decode(bytes, self.rate).unwrap_or_else(|error| {
                    panic!("the 808 voice in slot {slot} does not decode: {error}")
                })
            }
            SampleKey::Wave(kind) => procedural(kind, self.rate),
        };
        self.cache.insert(key, Arc::clone(&sample));
        sample
    }
}

fn zone(
    sample: Arc<[f32]>,
    root_hz: f32,
    key_low: u8,
    key_high: u8,
    loop_from: Option<f32>,
) -> Zone {
    let len = sample.len() as f32;
    let sustain = loop_from.map(|from| Loop {
        start: len * from.clamp(0.0, 0.95),
        end: len,
    });
    Zone {
        sample,
        root_hz,
        key_low,
        key_high,
        level: 1.0,
        region: Region {
            start: 0.0,
            end: len,
            sustain,
        },
    }
}

fn one_shot(
    samples: &mut Samples,
    key: SampleKey,
    root_hz: f32,
    key_low: u8,
    key_high: u8,
) -> Zone {
    let sample = samples.get(key);
    zone(sample, root_hz, key_low, key_high, None)
}

fn looped(samples: &mut Samples, key: SampleKey, root_hz: f32, key_low: u8, key_high: u8) -> Zone {
    let sample = samples.get(key);
    zone(sample, root_hz, key_low, key_high, Some(0.0))
}

fn looped_after(
    samples: &mut Samples,
    key: SampleKey,
    root_hz: f32,
    key_low: u8,
    key_high: u8,
    from: f32,
) -> Zone {
    let sample = samples.get(key);
    zone(sample, root_hz, key_low, key_high, Some(from))
}

fn procedural_key(kind: WaveKind) -> SampleKey {
    SampleKey::Wave(kind)
}

fn pool(name: &'static str) -> SampleKey {
    SampleKey::Pool(name)
}

/// The zone list for one catalogue multisound. Every variant is written out, so a new
/// [`Multisound`] fails to compile here until its sample is chosen.
fn zones_for(sound: Multisound, samples: &mut Samples) -> Vec<Zone> {
    match sound {
        Multisound::APiano => vec![one_shot(
            samples,
            procedural_key(WaveKind::Piano),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::EPiano1 => vec![
            one_shot(samples, pool("rhodes-low"), 32.23, 0, 41),
            one_shot(samples, pool("rhodes-mid"), 260.74, 42, 71),
            one_shot(samples, pool("rhodes-high"), 1045.90, 72, 127),
        ],
        Multisound::EPiano2 => vec![one_shot(
            samples,
            procedural_key(WaveKind::TineEPiano),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Organ1 => vec![
            looped(samples, pool("organ-low"), 131.84, 0, 59),
            looped(samples, pool("organ-high"), 521.48, 60, 127),
        ],
        Multisound::Organ2 => vec![
            looped_after(samples, pool("organ-stab-low"), 131.10, 0, 53, 0.35),
            looped_after(samples, pool("organ-stab-high"), 261.47, 54, 127, 0.35),
        ],
        Multisound::MagicOrgan => vec![looped(
            samples,
            procedural_key(WaveKind::DrawbarOrgan),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Guitar1 => vec![
            one_shot(samples, pool("strings-pluck-low"), 523.44, 0, 77),
            one_shot(samples, pool("strings-pluck-high"), 1045.90, 78, 127),
        ],
        Multisound::Sitar1 => vec![
            one_shot(samples, pool("koto-low"), 486.33, 0, 76),
            one_shot(samples, pool("koto-high"), 987.30, 77, 127),
        ],
        Multisound::ABass => vec![one_shot(samples, pool("bass-deep"), 64.45, 0, 127)],
        Multisound::PickBass => vec![one_shot(samples, pool("bass-round"), 64.45, 0, 127)],
        Multisound::Fretless => vec![looped(
            samples,
            procedural_key(WaveKind::Fretless),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::SynthBass1 => vec![looped(
            samples,
            procedural_key(WaveKind::SynthBass),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Vibes => vec![one_shot(
            samples,
            procedural_key(WaveKind::Vibes),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Bell => vec![
            one_shot(samples, pool("glass-bell-low"), 629.88, 0, 79),
            one_shot(samples, pool("glass-bell-high"), 1180.66, 80, 127),
        ],
        Multisound::Tubular => vec![one_shot(
            samples,
            procedural_key(WaveKind::Tubular),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Karimba => vec![
            one_shot(samples, pool("marimba-soft-low"), 87.89, 0, 55),
            one_shot(samples, pool("marimba-soft-mid"), 524.41, 56, 77),
            one_shot(samples, pool("marimba-soft-high"), 987.30, 78, 127),
        ],
        Multisound::SynMallet => vec![
            one_shot(samples, pool("marimba-hard-low"), 87.89, 0, 55),
            one_shot(samples, pool("marimba-hard-mid"), 524.41, 56, 77),
            one_shot(samples, pool("marimba-hard-high"), 2091.80, 78, 127),
        ],
        Multisound::Flute => vec![
            looped(samples, pool("flute-low"), 524.41, 0, 77),
            looped(samples, pool("flute-high"), 1045.90, 78, 127),
        ],
        Multisound::PanFlute => vec![looped(
            samples,
            procedural_key(WaveKind::PanFlute),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Voices => vec![looped(
            samples,
            procedural_key(WaveKind::Voices),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Choir => vec![looped(
            samples,
            procedural_key(WaveKind::Choir),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Strings => vec![
            looped(samples, pool("strings-low"), 524.41, 0, 77),
            looped(samples, pool("strings-high"), 1045.90, 78, 127),
        ],
        Multisound::Brass1 => vec![looped(
            samples,
            procedural_key(WaveKind::Brass1),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Brass2 => vec![looped(
            samples,
            procedural_key(WaveKind::Brass2),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::TenorSax => vec![looped(
            samples,
            procedural_key(WaveKind::Sax),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::KotoTrem => vec![
            one_shot(samples, pool("koto-trem-low"), 246.09, 0, 70),
            one_shot(samples, pool("koto-trem-high"), 984.38, 71, 127),
        ],
        Multisound::DwgsPiano => vec![looped(
            samples,
            procedural_key(WaveKind::DwgsPiano),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::DwgsBass => vec![looped(
            samples,
            procedural_key(WaveKind::DwgsBass),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::DwgsBell => vec![looped(
            samples,
            procedural_key(WaveKind::DwgsBell),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::SquareWave => vec![looped(
            samples,
            procedural_key(WaveKind::Square),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::SawWave => vec![looped(
            samples,
            procedural_key(WaveKind::Saw),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Pulse25 => vec![looped(
            samples,
            procedural_key(WaveKind::Pulse25),
            ROOT_C4,
            0,
            127,
        )],
        Multisound::Kick => vec![one_shot(samples, kit_key(Drum::Kick), ROOT_C4, 0, 127)],
        Multisound::Snare => vec![one_shot(samples, kit_key(Drum::Snare), ROOT_C4, 0, 127)],
        Multisound::Rim => vec![one_shot(samples, kit_key(Drum::Rim), ROOT_C4, 0, 127)],
        Multisound::Clap => vec![one_shot(samples, kit_key(Drum::Clap), ROOT_C4, 0, 127)],
        Multisound::ClosedHat => vec![one_shot(samples, kit_key(Drum::ClosedHat), ROOT_C4, 0, 127)],
        Multisound::OpenHat => vec![one_shot(samples, kit_key(Drum::OpenHat), ROOT_C4, 0, 127)],
        Multisound::TomLow => vec![one_shot(samples, kit_key(Drum::LowTom), ROOT_C4, 0, 127)],
        Multisound::TomMid => vec![one_shot(samples, kit_key(Drum::MidTom), ROOT_C4, 0, 127)],
        Multisound::TomHigh => vec![one_shot(samples, kit_key(Drum::HighTom), ROOT_C4, 0, 127)],
        Multisound::Crash => vec![one_shot(samples, kit_key(Drum::Crash), ROOT_C4, 0, 127)],
        Multisound::Ride => vec![one_shot(samples, kit_key(Drum::Ride), ROOT_C4, 0, 127)],
        Multisound::Cowbell => vec![one_shot(samples, kit_key(Drum::Cowbell), ROOT_C4, 0, 127)],
        Multisound::CongaLow => vec![one_shot(samples, kit_key(Drum::LowConga), ROOT_C4, 0, 127)],
        Multisound::CongaHigh => vec![one_shot(samples, kit_key(Drum::HighConga), ROOT_C4, 0, 127)],
        Multisound::Clave => vec![one_shot(samples, kit_key(Drum::Clave), ROOT_C4, 0, 127)],
        Multisound::Shaker => vec![one_shot(samples, kit_key(Drum::Shaker), ROOT_C4, 0, 127)],
    }
}

/// One partial of a looped additive waveform: a multiple of the root and its amplitude.
#[derive(Copy, Clone)]
struct LoopPartial {
    ratio: f32,
    amp: f32,
}

/// One partial of a struck additive waveform: ratio, amplitude, and exponential decay per second.
#[derive(Copy, Clone)]
struct HitPartial {
    ratio: f32,
    amp: f32,
    decay: f32,
}

/// Synthesise one self-authored procedural sample at `rate`.
fn procedural(kind: WaveKind, rate: f32) -> Arc<[f32]> {
    match kind {
        WaveKind::Piano => {
            let partials: Vec<(f32, f32, f32)> = (1..=12)
                .map(|n| {
                    let harmonic = n as f32;
                    (
                        harmonic * (1.0 + 0.0004 * harmonic * harmonic).sqrt(),
                        1.0 / harmonic.powf(1.15),
                        1.1 + 0.28 * harmonic,
                    )
                })
                .collect();
            hit(rate, 2.0, &partials)
        }
        WaveKind::TineEPiano => hit(
            rate,
            1.8,
            &[
                (1.0, 1.0, 1.4),
                (2.0, 0.25, 2.4),
                (3.0, 0.12, 3.2),
                (4.0, 0.06, 4.0),
                (7.0, 0.16, 6.5),
            ],
        ),
        WaveKind::DrawbarOrgan => looped_add(
            rate,
            32.0,
            &[
                (0.5, 0.35),
                (1.0, 0.55),
                (1.5, 0.25),
                (2.0, 0.45),
                (3.0, 0.3),
                (4.0, 0.3),
                (6.0, 0.18),
                (8.0, 0.12),
            ],
        ),
        WaveKind::Fretless => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.35),
                (3.0, 0.18),
                (4.0, 0.08),
                (5.0, 0.04),
            ],
        ),
        WaveKind::SynthBass => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.55),
                (3.0, 0.4),
                (4.0, 0.25),
                (5.0, 0.2),
                (6.0, 0.12),
                (8.0, 0.1),
                (10.0, 0.05),
            ],
        ),
        WaveKind::Vibes => hit(
            rate,
            2.0,
            &[
                (1.0, 1.0, 1.1),
                (2.76, 0.22, 2.5),
                (4.0, 0.35, 2.8),
                (7.0, 0.12, 4.0),
                (10.0, 0.08, 5.5),
            ],
        ),
        WaveKind::Tubular => hit(
            rate,
            2.5,
            &[
                (0.5, 0.5, 0.7),
                (1.0, 1.0, 0.9),
                (2.0, 0.5, 1.3),
                (2.76, 0.35, 1.8),
                (5.4, 0.18, 2.6),
            ],
        ),
        WaveKind::Voices => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.6),
                (3.0, 0.75),
                (4.0, 0.5),
                (5.0, 0.45),
                (6.0, 0.3),
                (7.0, 0.22),
                (8.0, 0.16),
                (9.0, 0.1),
            ],
        ),
        WaveKind::Choir => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.8),
                (3.0, 0.35),
                (4.0, 0.3),
                (5.0, 0.42),
                (6.0, 0.2),
                (7.0, 0.12),
                (8.0, 0.08),
            ],
        ),
        WaveKind::Brass1 => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.72),
                (3.0, 0.58),
                (4.0, 0.46),
                (5.0, 0.35),
                (6.0, 0.28),
                (7.0, 0.2),
                (8.0, 0.15),
                (9.0, 0.1),
                (10.0, 0.08),
                (12.0, 0.05),
            ],
        ),
        WaveKind::Brass2 => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.85),
                (3.0, 0.72),
                (4.0, 0.6),
                (5.0, 0.5),
                (6.0, 0.4),
                (7.0, 0.32),
                (8.0, 0.25),
                (9.0, 0.18),
                (10.0, 0.14),
                (11.0, 0.1),
                (12.0, 0.08),
            ],
        ),
        WaveKind::Sax => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.55),
                (3.0, 0.7),
                (4.0, 0.32),
                (5.0, 0.6),
                (6.0, 0.26),
                (7.0, 0.45),
                (8.0, 0.2),
                (9.0, 0.3),
                (10.0, 0.14),
                (12.0, 0.09),
            ],
        ),
        WaveKind::DwgsPiano => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.6),
                (3.0, 0.5),
                (4.0, 0.34),
                (5.0, 0.4),
                (6.0, 0.24),
                (7.0, 0.18),
                (8.0, 0.14),
            ],
        ),
        WaveKind::DwgsBass => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.42),
                (3.0, 0.26),
                (4.0, 0.15),
                (5.0, 0.09),
                (6.0, 0.05),
            ],
        ),
        WaveKind::DwgsBell => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (3.0, 0.5),
                (5.0, 0.35),
                (7.0, 0.25),
                (9.0, 0.15),
                (11.0, 0.1),
            ],
        ),
        WaveKind::Square => {
            let partials: Vec<(f32, f32)> = (1..=31)
                .map(|n| {
                    let harmonic = n as f32;
                    let amp = if n % 2 == 1 { 1.0 / harmonic } else { 0.0 };
                    (harmonic, amp)
                })
                .collect();
            looped_add(rate, 32.0, &partials)
        }
        WaveKind::Saw => {
            let partials: Vec<(f32, f32)> = (1..=32)
                .map(|n| {
                    let harmonic = n as f32;
                    (harmonic, 1.0 / harmonic)
                })
                .collect();
            looped_add(rate, 32.0, &partials)
        }
        WaveKind::Pulse25 => {
            let partials: Vec<(f32, f32)> = (1..=32)
                .map(|n| {
                    let harmonic = n as f32;
                    let amp = (2.0 / (harmonic * PI)) * (harmonic * PI * 0.25).sin();
                    (harmonic, amp)
                })
                .collect();
            looped_add(rate, 32.0, &partials)
        }
        WaveKind::PanFlute => looped_add(
            rate,
            16.0,
            &[
                (1.0, 1.0),
                (2.0, 0.22),
                (3.0, 0.12),
                (4.0, 0.06),
                (5.0, 0.03),
            ],
        ),
    }
}

fn looped_add(rate: f32, cycles: f32, partials: &[(f32, f32)]) -> Arc<[f32]> {
    let mapped: Vec<LoopPartial> = partials
        .iter()
        .map(|&(ratio, amp)| LoopPartial { ratio, amp })
        .collect();
    shape_loop(rate, cycles, &mapped)
}

fn hit(rate: f32, seconds: f32, partials: &[(f32, f32, f32)]) -> Arc<[f32]> {
    let mapped: Vec<HitPartial> = partials
        .iter()
        .map(|&(ratio, amp, decay)| HitPartial { ratio, amp, decay })
        .collect();
    shape_hit(rate, seconds, &mapped)
}

fn shape_loop(rate: f32, cycles: f32, partials: &[LoopPartial]) -> Arc<[f32]> {
    let len = ((cycles * rate / ROOT_C4).round() as usize).max(64);
    let step = cycles * TAU / len as f32;
    let mut data = vec![0.0f32; len];
    for (index, out) in data.iter_mut().enumerate() {
        let phase = index as f32 * step;
        let mut value = 0.0f32;
        for partial in partials {
            value += partial.amp * (phase * partial.ratio).sin();
        }
        *out = value;
    }
    normalise(data)
}

fn shape_hit(rate: f32, seconds: f32, partials: &[HitPartial]) -> Arc<[f32]> {
    let len = ((seconds * rate).round() as usize).max(64);
    let attack = (0.002 * rate).max(1.0);
    let mut data = vec![0.0f32; len];
    for (index, out) in data.iter_mut().enumerate() {
        let t = index as f32 / rate;
        let ramp = (index as f32 / attack).clamp(0.0, 1.0);
        let mut value = 0.0f32;
        for partial in partials {
            let angle = TAU * ROOT_C4 * partial.ratio * t;
            value += partial.amp * (-partial.decay * t).exp() * angle.sin();
        }
        *out = value * ramp;
    }
    normalise(data)
}

fn normalise(mut data: Vec<f32>) -> Arc<[f32]> {
    let peak = data
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if peak > 0.0 {
        let gain = PEAK / peak;
        for sample in &mut data {
            *sample *= gain;
        }
    }
    data.into()
}

/// Give a CORGY device its sample bank, compiled at `rate`. Answers whether it published a new bank.
///
/// A CORGY state cannot decode a WAV or synthesise PCM: the rate is only known when the stream opens, so a device added
/// from the picker arrives without a bank and `main` asks for it on the first frame, and again on a rate change. The
/// bank is cached per rate and the state holds one `Arc`, so an unchanged rate is a pointer compare and nothing else.
pub fn fill_bank(state: &crate::state::SharedState, rate: f32) -> bool {
    if !matches!(state.kind, crate::device::DeviceKind::Corgy) {
        return false;
    }
    let compiled = bank(rate);
    if state
        .corgy_bank()
        .is_some_and(|held| Arc::ptr_eq(&held, &compiled))
    {
        return false;
    }
    state.set_corgy_bank(compiled);
    true
}

/// The whole 48-multisound bank at `rate`, cached per rate.
///
/// Decoding about fifty WAVs and synthesising the procedural multisounds is UI-thread work: the audio
/// thread only reads the published `Arc<CorgyBank>`.
pub fn bank(rate: f32) -> Arc<CorgyBank> {
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut slot = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let key = rate.to_bits();
    if let Some((cached, bank)) = slot.as_ref()
        && *cached == key
    {
        return Arc::clone(bank);
    }
    let built = compile(rate);
    *slot = Some((key, Arc::clone(&built)));
    built
}

fn compile(rate: f32) -> Arc<CorgyBank> {
    let mut samples = Samples::new(rate);
    let multisounds = Multisound::ALL.map(|sound| zones_for(sound, &mut samples));
    Arc::new(CorgyBank::new(multisounds))
}

/// The bank and the rate it was compiled at.
type CachedBank = (u32, Arc<CorgyBank>);

static CACHE: OnceLock<Mutex<Option<CachedBank>>> = OnceLock::new();
