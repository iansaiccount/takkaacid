//! Write the self-authored `Oddity` kit's WAVs into `kits/oddity/`.
//!
//! Run with `cargo run -p acid-app --example oddity_kit` from `rust/`. The output is deterministic: it is
//! exactly `acid_app::oddity_kit::voices()`, encoded as 16-bit mono 44.1 kHz WAVs, and it is the only source
//! for those files.

use std::path::PathBuf;

use acid_app::oddity_kit::{RATE, voices};
use acid_app::wav::encode;
use acid_core::analysis::rms;
use acid_core::drums::Drum;

fn main() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("kits")
        .join("oddity");
    std::fs::create_dir_all(&folder).expect("the oddity folder is writable");
    let rendered = voices();
    for drum in Drum::ALL {
        let samples = &rendered[drum.index()];
        let path = folder.join(format!("{}.wav", drum.label()));
        std::fs::write(&path, encode(samples, RATE))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let peak = samples
            .iter()
            .fold(0.0f32, |max, sample| max.max(sample.abs()));
        println!(
            "{:5} {:6.3}s peak {:.3} rms {:.3}",
            drum.label(),
            samples.len() as f32 / RATE,
            peak,
            rms(samples)
        );
    }
}
