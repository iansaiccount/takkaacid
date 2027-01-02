//! The factory pool and the sixteen patches over it: what ships in the binary, and what a player reaches on the first launch.
//!
//! These are facts about *data* — key maps, roots, byte counts — rather than about the face, so they are here and not in
//! `sampler_live.rs`. The pitch test is the one worth reading: a zone's root must be the recording's own fundamental, or every
//! key the zone answers is out of tune, and no panel test would ever see it.

use std::collections::BTreeSet;

use acid_app::sampler_banks::all_patches;
use acid_app::sampler_patches::{POOL, SampleSource, TAKKA_PATCHES, first_name};

/// A pool entry's samples at the engine's rate.
fn decode(name: &str) -> Vec<f32> {
    let entry = POOL
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("no pool entry is called {name}"));
    acid_app::wav::decode(entry.bytes, 48_000.0)
        .unwrap_or_else(|error| panic!("{name} does not decode: {error}"))
        .to_vec()
}

/// Mean level of the window a zone is played from: a recording whose first ten milliseconds are silence would make every note
/// it answers late.
fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0f32, |high, value| high.max(value.abs()))
}

/// How strongly the recording repeats at `hz`, `0.0..=1.0`: the normalised autocorrelation at its own period.
///
/// The property the machine depends on. A root a fifth away from the recording's fundamental correlates at roughly zero, and a
/// note at that root then plays the file at the wrong speed — the machine out of tune across the keyboard, with every other test
/// green. Cheap on purpose: one lag, one window, so this can run over the whole pool in a debug build.
fn periodicity(samples: &[f32], rate: f32, hz: f32) -> f32 {
    let lag = (rate / hz).round() as usize;
    let window = samples.len().min((rate * 0.08) as usize).max(2 * lag);
    if samples.len() < window + lag {
        return 0.0;
    }
    // A window inside the note: the attack and the release are not what a held note sounds like.
    let start = (samples.len() - window - lag) / 2;
    let frame = &samples[start..start + window];
    let later = &samples[start + lag..start + lag + window];
    let mut product = 0.0f64;
    let mut first = 0.0f64;
    let mut second = 0.0f64;
    for (a, b) in frame.iter().zip(later) {
        product += (*a as f64) * (*b as f64);
        first += (*a as f64) * (*a as f64);
        second += (*b as f64) * (*b as f64);
    }
    if first <= 0.0 || second <= 0.0 {
        return 0.0;
    }
    (product / (first * second).sqrt()) as f32
}

/// The MIDI note nearest a frequency, so a root can be asked whether it falls inside its own zone's range.
fn midi_of(hz: f32) -> i32 {
    (69.0 + 12.0 * (hz / 440.0).log2()).round() as i32
}

#[test]
fn the_factory_patches_are_named_and_distinct() {
    assert_eq!(
        TAKKA_PATCHES.len(),
        16,
        "TakkaSampler keeps the sixteen patches"
    );
    let mut seen = BTreeSet::new();
    for patch in all_patches() {
        assert!(
            !patch.name.is_empty(),
            "a patch with no name cannot be picked"
        );
        assert!(
            patch.name.is_ascii()
                && patch
                    .name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == ' '),
            "a patch name is uppercased ASCII the face can spell: {:?}",
            patch.name
        );
        assert!(
            seen.insert(patch.name),
            "two patches are called {:?}",
            patch.name
        );
    }
    assert_eq!(
        first_name(),
        "SAMPLER INIT",
        "a fresh device opens on the first patch"
    );
    assert_eq!(TAKKA_PATCHES[0].name, "SAMPLER INIT");
}

#[test]
fn every_patch_covers_the_keyboard_without_a_gap() {
    for patch in all_patches() {
        assert!(!patch.zones.is_empty(), "{} maps no key at all", patch.name);
        let mut zones = patch.zones.to_vec();
        zones.sort_by_key(|zone| zone.key_low);
        assert_eq!(
            zones[0].key_low, 0,
            "{} leaves the bottom of the keyboard silent",
            patch.name
        );
        assert_eq!(
            zones[zones.len() - 1].key_high,
            127,
            "{} leaves the top of the keyboard silent",
            patch.name
        );
        for pair in zones.windows(2) {
            assert_eq!(
                pair[0].key_high + 1,
                pair[1].key_low,
                "{} has a gap or an overlap between {} and {}",
                patch.name,
                pair[0].key_high,
                pair[1].key_low
            );
        }
        for zone in &zones {
            assert!(
                zone.key_low <= zone.key_high,
                "{} has an inside-out zone",
                patch.name
            );
            assert!(
                zone.level > 0.0 && zone.level <= 1.0,
                "{} has a zone at level {}",
                patch.name,
                zone.level
            );
            let root = midi_of(zone.root_hz);
            assert!(
                root >= zone.key_low as i32 && root <= zone.key_high as i32,
                "{}'s zone {}..={} is rooted at {} Hz (midi {root}), outside itself",
                patch.name,
                zone.key_low,
                zone.key_high,
                zone.root_hz
            );
        }
    }
}

#[test]
fn every_bundled_sample_decodes() {
    let mut names = BTreeSet::new();
    for entry in &POOL {
        // A duplicated name would serve one recording to two zones and nothing else would notice: `decoded` caches by name.
        assert!(
            names.insert(entry.name),
            "two pool entries are called {:?}",
            entry.name
        );
        let samples = decode(entry.name);
        assert!(!samples.is_empty(), "{} decodes to nothing", entry.name);
        let highest = peak(&samples);
        assert!(
            highest > 0.01,
            "{} peaks at {:.1} dBFS: a sample nobody can hear",
            entry.name,
            20.0 * highest.log10()
        );
    }
}

#[test]
fn one_shot_pool_files_start_and_end_at_silence_with_a_fade() {
    for patch in all_patches() {
        for zone in patch.zones {
            if zone.looped {
                continue;
            }
            let SampleSource::Bundled(name) = zone.sample;
            let samples = decode(name);
            assert!(
                samples[0].abs() < 0.001,
                "{name}: starts at {} instead of silence",
                samples[0]
            );
            assert_eq!(
                *samples.last().unwrap(),
                0.0,
                "{name}: does not end at zero"
            );
            let tail = (48_000.0 * 0.005) as usize;
            let before = (48_000.0 * 0.20) as usize;
            let tail_start = samples.len() - tail.min(samples.len() / 4);
            let before_len = before.min(tail_start);
            let before_start = tail_start - before_len;
            let rms_of = |slice: &[f32]| {
                (slice.iter().map(|x| x * x).sum::<f32>() / slice.len() as f32).sqrt()
            };
            let tail_rms = rms_of(&samples[tail_start..]);
            let before_rms = rms_of(&samples[before_start..tail_start]);
            assert!(
                tail_rms <= before_rms + 0.01,
                "{name}: tail does not fade ({tail_rms:.4} vs {before_rms:.4})"
            );
        }
    }
}

#[test]
fn the_forro_pool_wavs_match_the_generator() {
    // The ten forró pool recordings are self-authored synthesis written by `examples/forro_samples.rs` rather than
    // fetched: the committed files must be what `forro_samples::pool()` renders at its own 48 kHz rate, within 2 LSB
    // (`2.0 / 32768.0`) for the 16-bit encode/decode rounding.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("kits")
        .join("samples");
    let tolerance = 2.0 / 32768.0;
    for (name, generated) in acid_app::forro_samples::pool() {
        assert!(
            POOL.iter().any(|entry| entry.name == name),
            "{name} is rendered by the generator but missing from the bundled pool"
        );
        let path = folder.join(format!("{name}.wav"));
        let bytes =
            std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let decoded = acid_app::wav::decode(&bytes, acid_app::forro_samples::RATE)
            .unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        assert_eq!(
            decoded.len(),
            generated.len(),
            "{name}: the committed WAV is {} samples and the generator renders {}",
            decoded.len(),
            generated.len()
        );
        let worst = decoded
            .iter()
            .zip(generated.iter())
            .map(|(committed, rendered)| (committed - rendered).abs())
            .fold(0.0f32, f32::max);
        assert!(
            worst <= tolerance,
            "{name}: committed WAV and generator differ by {worst}, over the {tolerance} tolerance"
        );
    }
}

#[test]
fn the_pool_fits_its_budget() {
    let bytes: usize = POOL.iter().map(|entry| entry.bytes.len()).sum();
    assert!(
        bytes < 32 * 1024 * 1024,
        "the pool is {:.2} MiB of the binary's thirty-two",
        bytes as f32 / 1024.0 / 1024.0
    );
    for entry in &POOL {
        let seconds = decode(entry.name).len() as f32 / 48_000.0;
        assert!(
            seconds <= 3.0,
            "{} is {seconds:.2}s: three seconds is the budget, and a loop that needs longer is a shorter loop",
            entry.name
        );
        assert!(
            seconds > 0.1,
            "{} is {seconds:.3}s: too short to be an instrument",
            entry.name
        );
    }
}

#[test]
fn every_zone_root_is_the_recordings_own_pitch() {
    // One measurement per pool entry, not per zone: a patch's zones share recordings, and a decode is a second of audio.
    let mut measured: Vec<(&str, Vec<f32>)> = Vec::new();
    for entry in &POOL {
        measured.push((entry.name, decode(entry.name)));
    }
    for patch in all_patches() {
        for zone in patch.zones {
            let acid_app::sampler_patches::SampleSource::Bundled(name) = zone.sample;
            let entry = POOL
                .iter()
                .find(|entry| entry.name == name)
                .unwrap_or_else(|| {
                    panic!(
                        "{} names a recording {name} the pool does not carry",
                        patch.name
                    )
                });
            if !entry.pitched {
                continue;
            }
            let samples = &measured
                .iter()
                .find(|(entry, _)| *entry == name)
                .expect("the pool entry was measured above")
                .1;
            let correlation = periodicity(samples, 48_000.0, zone.root_hz);
            assert!(
                correlation > 0.30,
                "{} roots {name} at {} Hz, and the recording does not repeat there ({correlation:.2}): \
                 every key this zone answers would be out of tune",
                patch.name,
                zone.root_hz
            );
        }
    }
}

#[test]
fn a_looped_recording_can_wrap_without_a_click() {
    // A factory zone's sustain loop covers the whole file, so the seam is the last sample back to the first. "Both ends
    // near zero" is too strict to be the test — at a kilohertz a wave moves a tenth of its own peak from one sample to
    // the next — so the measure is the wave's own: each end must sit within one sample of where the other one leads, or
    // every wrap of a held pad is a click.
    for patch in all_patches() {
        let compiled = acid_app::sampler_patches::compile(patch, 48_000.0);
        for (zone, compiled_zone) in patch.zones.iter().zip(&compiled.zones) {
            if compiled_zone.region.sustain.is_none() {
                continue;
            }
            let acid_app::sampler_patches::SampleSource::Bundled(name) = zone.sample;
            let samples = decode(name);
            let steps: Vec<f32> = samples
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .collect();
            let step = (steps.iter().sum::<f32>() / steps.len() as f32).sqrt() * 4.0;
            let head = samples[0].abs();
            let tail = samples[samples.len() - 1].abs();
            assert!(
                head <= step.max(0.01) * 1.5 && tail <= step.max(0.01) * 1.5,
                "{} loops {name}, whose ends sit at {head:.3} and {tail:.3} of a wave that moves {step:.3} a sample: \
                 that is a cut through the slope, not at a crossing",
                patch.name
            );
        }
    }
}
