//! Write the self-authored `Forro` kit's and sampler pool's WAVs.
//!
//! Run with `cargo run -p acid-app --example forro_samples` from `rust/`. The output is deterministic: it is exactly
//! `acid_app::forro_kit::voices()` at 44.1 kHz into `kits/forro/` and `acid_app::forro_samples::pool()` at 48 kHz into
//! `kits/samples/`, and it is the only source for those files.

use std::path::PathBuf;

use acid_app::forro_kit;
use acid_app::forro_samples;
use acid_app::wav::encode;
use acid_core::analysis::rms;
use acid_core::drums::Drum;

fn main() {
    let samples_folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("kits")
        .join("samples");
    std::fs::create_dir_all(&samples_folder).expect("the samples folder is writable");

    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("kits")
        .join("forro");
    std::fs::create_dir_all(&folder).expect("the forro folder is writable");
    let rendered = forro_kit::voices();
    for drum in Drum::ALL {
        let samples = &rendered[drum.index()];
        let path = folder.join(format!("{}.wav", drum.label()));
        std::fs::write(&path, encode(samples, forro_kit::RATE))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let peak = samples
            .iter()
            .fold(0.0f32, |max, sample| max.max(sample.abs()));
        println!(
            "{:5} {:6.3}s peak {:.3} rms {:.3}",
            drum.label(),
            samples.len() as f32 / forro_kit::RATE,
            peak,
            rms(samples)
        );
    }

    for (name, samples) in forro_samples::pool() {
        let path = samples_folder.join(format!("{name}.wav"));
        std::fs::write(&path, encode(&samples, forro_samples::RATE))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let peak = samples
            .iter()
            .fold(0.0f32, |max, sample| max.max(sample.abs()));
        let steps: Vec<f32> = samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .collect();
        let step = (steps.iter().sum::<f32>() / steps.len() as f32).sqrt() * 4.0;
        println!(
            "{name:14} {:6.3}s peak {:.3} rms {:.3} head {:.3} tail {:.3} step {:.3}",
            samples.len() as f32 / forro_samples::RATE,
            peak,
            rms(&samples),
            samples[0].abs(),
            samples[samples.len() - 1].abs(),
            step
        );
    }
}
