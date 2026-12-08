//! Ear check for the demo songs: renders each one to a WAV so it can be judged by ear.
//!
//! Run from `rust/`:
//!
//! ```text
//! cargo run --release -p acid-app --example earcheck-demos
//! ```
//! Writes **three takes per demo** — `<demo>-line.wav`, `<demo>-drums.wav` and `<demo>-song.wav`, 21 files, 16-bit mono PCM at
//! 48 kHz, eight bars each at the demo's own tempo — and prints each take's peak, RMS and brightness and then every pattern in
//! it. The line is the 303 alone through `Engine::render`; the drums are the drum machine alone on the demo's eight grooves and
//! the factory kit a new device opens on; the song is the two machines through the mixer, which is what the demo sounds like when
//! it is loaded.
//!
//! What you hear and what the suite asserts come from the same render path (`demo_render`), which `tests/demo_levels.rs` measures
//! too: the line's level is held to a band and flagged here when it leaves one, and every bar of every take is asserted audible.
//! The drum and song levels are printed but not pinned — no target for a demo's drum mix has been agreed. The files are
//! git-ignored: they are listening aids, not artefacts.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use acid_app::demo;
use acid_app::demo_render::{self, LEVEL_RMS, SAMPLE_RATE};

fn main() -> std::io::Result<()> {
    let out_dir = out_dir();
    fs::create_dir_all(&out_dir)?;
    println!("writing demo WAVs to {}", out_dir.display());

    for demo in demo::songs() {
        let stem = demo_render::file_name(demo.name);
        for (part, rendered) in [
            ("line", demo_render::render_line(&demo)),
            ("drums", demo_render::render_drums(&demo)),
            ("song", demo_render::render_together(&demo)),
        ] {
            let path = out_dir.join(format!("{stem}-{part}.wav"));
            write_wav(&path, &rendered.samples)?;
            println!(
                "{:<18} {:<6} {:>6.2} s  peak {:.3}  rms {:.4}  brightness {:.3}{}",
                demo.name,
                part,
                rendered.seconds(),
                acid_core::analysis::peak(&rendered.samples),
                acid_core::analysis::rms(&rendered.samples),
                acid_core::analysis::brightness(&rendered.samples),
                if part == "line" {
                    level_note(acid_core::analysis::rms(&rendered.samples))
                } else {
                    String::new()
                },
            );
            for (slot, line) in rendered.per_pattern.iter().enumerate() {
                println!(
                    "  A{}  rms {:.4}  peak {:.3}  {}",
                    slot + 1,
                    line.rms,
                    line.peak,
                    if line.rms > demo_render::AUDIBLE_RMS {
                        ""
                    } else {
                        "<- too quiet: this pattern is barely sounding"
                    }
                );
            }
        }
    }

    Ok(())
}

/// The level verdict for a line take — the one take [`LEVEL_RMS`] was measured on and `tests/demo_levels.rs` pins. The two
/// rack takes have no target: how loud a demo's drums sit under its line is the mix, not a number a test can set.
fn level_note(rms: f32) -> String {
    if demo_render::at_level(rms) {
        String::new()
    } else {
        format!(
            "  <- off level: {:+.2} dB from {LEVEL_RMS:.4}",
            demo_render::distance_db(rms)
        )
    }
}

/// Where the WAVs go: `rust/earcheck/demos`, beside the voice ear check's own folder.
fn out_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates| crates.parent())
        .map(|rust| rust.join("earcheck").join("demos"))
        .unwrap_or_else(|| PathBuf::from("earcheck/demos"))
}

/// 16-bit mono PCM at 48 kHz, the same shape the voice ear check writes.
fn write_wav(path: &std::path::Path, samples: &[f32]) -> std::io::Result<()> {
    let data_len = samples.len() * 2;
    let mut file = fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_len as u32).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE as u32).to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE as u32 * 2).to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&(data_len as u32).to_le_bytes())?;
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.write_all(&value.to_le_bytes())?;
    }
    Ok(())
}
