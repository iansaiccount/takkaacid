//! Ear check for the demo songs: renders each one to a WAV so it can be judged by ear.
//!
//! Run from `rust/`:
//!
//! ```text
//! cargo run --release -p acid-app --example earcheck-demos
//! ```
//! All sixteen demos are full-rack arranged songs, so each writes its whole arrangement as `<demo>-song.wav`, 16-bit mono
//! PCM at 48 kHz, one bar per timeline bar at the demo's own tempo, and prints each bar's RMS and peak.
//!
//! What you hear and what the suite asserts come from the same render path (`demo_render`), which `tests/demo_levels.rs`
//! measures too: every bar of every song is asserted audible and below the limiter ceiling. The files are git-ignored:
//! they are listening aids, not artefacts.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use acid_app::demo;
use acid_app::demo_render::{self, Rendered, SAMPLE_RATE};

fn main() -> std::io::Result<()> {
    let out_dir = out_dir();
    fs::create_dir_all(&out_dir)?;
    println!("writing demo WAVs to {}", out_dir.display());

    for demo in demo::songs() {
        let stem = demo_render::file_name(demo.name);
        let rendered = demo_render::render_song(&demo);
        let path = out_dir.join(format!("{stem}-song.wav"));
        write_wav(&path, &rendered.samples)?;
        print_take(demo.name, &rendered);
        let warning = take_warning(&rendered);
        if !warning.is_empty() {
            println!("  {warning}");
        }
        for (bar, levels) in rendered.per_pattern.iter().enumerate() {
            println!(
                "  bar {:>2}  rms {:.4}  peak {:.3}{}",
                bar + 1,
                levels.rms,
                levels.peak,
                bar_warning(levels, true),
            );
        }
    }

    Ok(())
}

/// One take's header line: duration, peak, RMS and brightness.
fn print_take(name: &str, rendered: &Rendered) {
    println!(
        "{:<18} {:>6.2} s  peak {:.3}  rms {:.4}  brightness {:.3}",
        name,
        rendered.seconds(),
        acid_core::analysis::peak(&rendered.samples),
        acid_core::analysis::rms(&rendered.samples),
        acid_core::analysis::brightness(&rendered.samples),
    );
}

/// A bar that is under [`demo_render::AUDIBLE_RMS`]; a full-song bar pressing the master limiter's ceiling also warns.
fn bar_warning(bar: &demo_render::Bar, check_ceiling: bool) -> String {
    let mut notes = Vec::new();
    if bar.rms <= demo_render::AUDIBLE_RMS {
        notes.push("<- too quiet: this bar is barely sounding".to_string());
    }
    if check_ceiling && bar.peak >= acid_core::limiter::CEILING {
        notes.push(format!(
            "<- at the master ceiling ({:.3}): clipping",
            acid_core::limiter::CEILING
        ));
    }
    if notes.is_empty() {
        String::new()
    } else {
        format!("  {}", notes.join("; "))
    }
}

/// A full-song take's warning naming bars that fail the audible or clipping check.
fn take_warning(rendered: &Rendered) -> String {
    let quiet = rendered
        .per_pattern
        .iter()
        .filter(|bar| bar.rms <= demo_render::AUDIBLE_RMS)
        .count();
    let hot = rendered
        .per_pattern
        .iter()
        .filter(|bar| bar.peak >= acid_core::limiter::CEILING)
        .count();
    match (quiet, hot) {
        (0, 0) => String::new(),
        (q, 0) => format!("<- {q} quiet bar(s)"),
        (0, h) => format!("<- {h} bar(s) at the master ceiling"),
        (q, h) => format!("<- {q} quiet bar(s), {h} bar(s) at the master ceiling"),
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
