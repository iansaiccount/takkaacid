//! The patches a player brought in: `<data>/patches/<NAME>/`, a document and its WAVs beside it.
//!
//! The shape is `kits`' and deliberately so — a folder per patch, a JSON document naming the files, an import that lands
//! a broken patch anyway with the problem named, and a name that is a name and never a path. A patch differs from a kit
//! in one place: its key ranges are **derived** from its roots every time it is loaded, so a hand-edited document cannot
//! leave a hole in the map, and a file that has gone leaves its range standing without moving its neighbour's.

use std::path::Path;
use std::sync::Arc;

use acid_core::pitch::midi_to_hz;
use acid_core::sampler::{Patch, Tone, Zone, lay_out};
use serde::{Deserialize, Serialize};

use crate::{decoder, persist, pitch, sampler_patches, wav};

/// The document inside a patch's folder.
const PATCH_FILE: &str = "patch.json";

/// Where a note a file could not be measured at lands: C3, the middle of a keyboard, so a kick drum is playable rather
/// than refused. The notice says which note it took.
const FALLBACK_MIDI: u8 = 48;

/// How much of a file an import keeps: long enough for a held pad, short enough that a stray field recording cannot
/// arrive as half a gigabyte of `f32` in the rack.
const MAX_SECONDS: f32 = 10.0;

/// The peak an imported file is normalised to — the pool's own number, so a player's patch sits beside the sixteen.
const PEAK: f32 = 0.89;

/// The tail fade on a one-shot, and the blend across a loop's seam. `refresh.py`'s two numbers, for its two reasons.
const FADE: f32 = 0.010;

/// Where a loop starts: past the attack, because the loop is the steady part of a note and a bow's bite is not.
const ATTACK: f32 = 0.12;

/// How far under a take's own loudest moment its room tone sits, as a share of that moment: a twentieth, or -26 dB.
///
/// A recording's hiss is not silence. The player's own choir files open with 1.5 s of room tone 29 dB under the singing,
/// which is well above the -60 dBFS a peak-relative threshold looks for, so a loop cut at a fixed offset begins inside it
/// and wraps through it once a cycle.
const ROOM: f32 = 0.05;

/// One zone of a patch's document: a file in the patch's own folder, and the note it was measured at.
///
/// There is **no key range here**. The ranges are [`lay_out`]'s, derived from these roots on load, because two facts that
/// can disagree will.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedPatchZone {
    /// A file name inside the patch's folder — never a path, by the same rule a kit's document keeps.
    pub source: String,
    /// The frequency the recording is sounding. A frequency and not a note, because a measured root is cents off equal
    /// temperament and rounding it would throw the measurement away.
    pub root_hz: f32,
    /// This zone's level in the patch, `0.0..=1.0`.
    #[serde(default = "unity")]
    pub level: f32,
    /// Whether the file was cut into a loop when it was imported.
    #[serde(default)]
    pub looped: bool,
}

fn unity() -> f32 {
    1.0
}

/// One patch, as its document holds it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedPatch {
    pub name: String,
    pub zones: Vec<SavedPatchZone>,
    /// The six tone knob positions at the moment the patch was made: a patch is a sound, not only a sample set.
    pub launch: Tone,
}

/// What a load gives back: the patch the audio thread can play, and what went wrong on the way.
#[derive(Clone, Debug)]
pub struct LoadedPatch {
    pub patch: Patch,
    pub problems: Vec<(String, ImportError)>,
}

/// What an import gives back: the patch, the note it was measured at, and what the notice has to say about it.
///
/// There is no `problems` here, unlike a load: a file that half arrives is a refused import, not a patch with a hole in it.
#[derive(Clone, Debug)]
pub struct ImportedPatch {
    pub name: String,
    pub patch: Patch,
    /// The frequency the file was measured at, or `None` when there was no honest answer and it landed at C3.
    pub root_hz: Option<f32>,
    /// Whether the file was cut into a loop.
    pub looped: bool,
}

/// The eight ways a patch's folder can be wrong — [`persist::KitError`]'s vocabulary, for the same reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Missing,
    Unreadable,
    Undecodable,
    NotAName,
    NoDocument,
    UnreadableDocument,
    BadName,
    Write(std::io::ErrorKind),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Missing => write!(f, "is missing"),
            ImportError::Unreadable => write!(f, "cannot be read"),
            // Generated from the catalogue the decoder reads, so a fourth container is one arm there and this sentence
            // follows: `check.sh` pins the words, and a test pins them here.
            ImportError::Undecodable => write!(
                f,
                "is not a {} file this build can read",
                decoder::Container::list_words()
            ),
            ImportError::NotAName => write!(f, "is not a file name"),
            ImportError::NoDocument => write!(f, "has no {PATCH_FILE}"),
            ImportError::UnreadableDocument => {
                write!(f, "has a {PATCH_FILE} this build cannot read")
            }
            ImportError::BadName => write!(f, "is not a name a patch can have"),
            ImportError::Write(kind) => write!(f, "could not be written ({kind})"),
        }
    }
}

/// The patches in `dir`, by name. A directory that does not exist yet has none — a first import makes it.
///
/// A folder is a patch when its document is in it, which is the kit browser's rule (`persist::kit_names`): an import that
/// failed half way leaves a folder, and a card row that could never play is worse than no row at all.
pub fn list_patches(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().join(PATCH_FILE).is_file())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    names
}

/// `wanted`, or the first free `wanted (2)` beside it — an import never overwrites a patch.
///
/// [`persist::free_name`] is the one rule for telling two names of a kind apart, and a patch is no exception: it is what a
/// song, a bank and a kit already go through, and a second copy of it here spelled the suffix differently (`PIANO 2` where
/// every other name is `PIANO (2)`).
pub fn free_patch_name(dir: &Path, wanted: &str) -> String {
    persist::free_name(wanted, |name| dir.join(name).exists())
}

/// The name a patch takes from the file it came from: upper-case ASCII, so it sits beside the factory sixteen in the
/// bundled font, with anything else folded to a space and the runs collapsed.
///
/// `None` when nothing printable is left — a file called `???` names no patch, and the import is refused rather than
/// landing a patch nobody can pick by name.
pub fn name_from_stem(stem: &str) -> Option<String> {
    let mut folded = String::with_capacity(stem.len());
    for character in stem.chars() {
        if character.is_ascii_alphanumeric() {
            folded.push(character.to_ascii_uppercase());
        } else {
            folded.push(' ');
        }
    }
    let collapsed = folded.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name: String = collapsed.chars().take(48).collect();
    while name.ends_with(' ') {
        name.pop();
    }
    (!name.is_empty()).then_some(name)
}

/// Start a patch from `from`, named after the file, at `dir`.
///
/// The fork a factory patch never needs: a factory patch is code, so an import always writes a patch of the player's own.
pub fn import_sample(
    from: &Path,
    dir: &Path,
    rate: f32,
    launch: Tone,
) -> Result<ImportedPatch, ImportError> {
    let stem = from
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or(ImportError::BadName)?;
    let wanted = name_from_stem(stem).ok_or(ImportError::BadName)?;
    if sampler_patches::ships(&wanted) {
        return Err(ImportError::BadName);
    }
    let name = free_patch_name(dir, &wanted);
    let folder = dir.join(&name);
    std::fs::create_dir_all(&folder).map_err(|error| ImportError::Write(error.kind()))?;

    let zone = match land_one(from, &folder, rate) {
        Ok(zone) => zone,
        Err(error) => {
            // The folder was this import's and nothing else's: a patch that half arrived is not a patch, and the next
            // import of the same name should get the name back.
            let _ = std::fs::remove_dir_all(&folder);
            return Err(error);
        }
    };

    let root_hz = Some(zone.root_hz);
    let looped = zone.looped;
    let document = SavedPatch {
        name: name.clone(),
        zones: vec![zone],
        launch,
    };
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(ImportedPatch {
        name,
        patch,
        root_hz,
        looped,
    })
}

/// Add a file to the patch `name` already in `dir`, and re-lay its map.
pub fn add_zone(
    from: &Path,
    dir: &Path,
    name: &str,
    rate: f32,
) -> Result<ImportedPatch, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    let zone = land_one(from, &folder, rate)?;
    let root_hz = Some(zone.root_hz);
    let looped = zone.looped;
    document.zones.push(zone);
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(ImportedPatch {
        name: document.name,
        patch,
        root_hz,
        looped,
    })
}

/// The patch `name` in `dir`, decoded at `rate`, with every zone whose file could not be read named.
pub fn load_patch(dir: &Path, name: &str, rate: f32) -> Result<LoadedPatch, ImportError> {
    let folder = patch_folder(dir, name)?;
    let document = read_document(&folder)?;
    let mut problems = Vec::new();
    let zones = build_zones(&document, &folder, rate, &mut problems);
    Ok(LoadedPatch {
        patch: Patch {
            name: document.name,
            zones,
            launch: document.launch,
        },
        problems,
    })
}

/// The patch `name`, whether it is one of the sixteen the binary carries or one the player brought in — **the one**
/// answer to "which patch is this name", so a card row, a document and a pick cannot mean three patches.
///
/// Code is asked first, so a folder can never stand in for a factory patch; import refuses such a name for the same
/// reason. `problems` collects what a load could not read, so a zone whose file has gone arrives silent and named rather
/// than as a refusal — the book's rule for a missing kit.
pub fn resolve(
    name: &str,
    rate: f32,
    dir: &Path,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<Patch>> {
    if let Some(patch) = sampler_patches::named(name, rate) {
        return Some(patch);
    }
    match load_patch(dir, name, rate) {
        Ok(loaded) => {
            problems.extend(loaded.problems);
            Some(Arc::new(loaded.patch))
        }
        // A name with nothing readable behind it is silence carrying the name, and *why* is the player's one clue, so it
        // leaves here with the rest of the problems rather than being dropped.
        Err(error) => {
            problems.push((name.to_string(), error));
            None
        }
    }
}

/// Remove a patch's folder.
pub fn delete_patch(dir: &Path, name: &str) -> Result<(), ImportError> {
    let folder = patch_folder(dir, name)?;
    std::fs::remove_dir_all(&folder).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => ImportError::NoDocument,
        kind => ImportError::Write(kind),
    })
}

/// The folder a patch's name points at, refused when the name is not a name.
///
/// A patch's name arrives from a document and from a card's click, and it becomes a path — so it goes through the one rule
/// every other name that becomes a path goes through (`persist::document_name`). A delete that joined a name blindly would
/// remove whatever the name pointed at: `..` is the data directory.
fn patch_folder(dir: &Path, name: &str) -> Result<std::path::PathBuf, ImportError> {
    let name = persist::document_name(name).ok_or(ImportError::BadName)?;
    Ok(dir.join(name))
}

/// Read a patch's document, or say which of the two ways it is not there.
fn read_document(folder: &Path) -> Result<SavedPatch, ImportError> {
    match std::fs::read(folder.join(PATCH_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ImportError::UnreadableDocument),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(ImportError::NoDocument),
        Err(_) => Err(ImportError::UnreadableDocument),
    }
}

fn write_document(folder: &Path, document: &SavedPatch) -> Result<(), ImportError> {
    let json = serde_json::to_vec_pretty(document)
        .map_err(|_| ImportError::Write(std::io::ErrorKind::InvalidData))?;
    std::fs::write(folder.join(PATCH_FILE), json).map_err(|error| ImportError::Write(error.kind()))
}

/// One file, copied into `folder`, measured, shaped and written — the zone that describes it.
fn land_one(from: &Path, folder: &Path, rate: f32) -> Result<SavedPatchZone, ImportError> {
    let bytes = std::fs::read(from).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => ImportError::Missing,
        _ => ImportError::Unreadable,
    })?;
    // The one entry, so a file that a player dropped into a folder by hand reads exactly as one the import wrote.
    let samples = decoder::decode_any(&bytes, rate).map_err(|_| ImportError::Undecodable)?;
    if samples.is_empty() {
        return Err(ImportError::Undecodable);
    }
    // A file with no honest fundamental lands at C3 rather than being refused: a kick drum is a thing to import.
    let measured = pitch::root_of(&samples, rate);
    let root_hz = measured.unwrap_or_else(|| midi_to_hz(f32::from(FALLBACK_MIDI)));
    // A file whose tail is still sounding is cut into a loop — unless it is too short to hold one, which is a file that
    // plays out rather than a file this build cannot read. Calling a readable file one this build cannot read is the lie to
    // avoid here.
    let (shaped, looped) = match pitch::tail_is_sounding(&samples, rate) {
        true => match shape(&samples, rate, true, root_hz) {
            Some(shaped) => (shaped, true),
            None => (
                shape(&samples, rate, false, root_hz).ok_or(ImportError::Undecodable)?,
                false,
            ),
        },
        false => (
            shape(&samples, rate, false, root_hz).ok_or(ImportError::Undecodable)?,
            false,
        ),
    };
    let source = free_file_name(from, folder)?;
    std::fs::write(folder.join(&source), wav::encode(&shaped, rate))
        .map_err(|error| ImportError::Write(error.kind()))?;
    Ok(SavedPatchZone {
        source,
        root_hz,
        level: 1.0,
        looped,
    })
}

/// A WAV name inside `folder` that is not taken: the file's own stem, folded to a plain file name.
fn free_file_name(from: &Path, folder: &Path) -> Result<String, ImportError> {
    let stem = from
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or(ImportError::NotAName)?;
    let base = persist::document_name(stem).ok_or(ImportError::NotAName)?;
    let mut candidate = format!("{base}.wav");
    let mut suffix = 2;
    while folder.join(&candidate).exists() {
        candidate = format!("{base}-{suffix}.wav");
        suffix += 1;
    }
    Ok(candidate)
}

/// The zones a document describes, decoded, with the map laid out from their roots.
fn build_zones(
    document: &SavedPatch,
    folder: &Path,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Vec<Zone> {
    let roots: Vec<f32> = document.zones.iter().map(|zone| zone.root_hz).collect();
    let ranges = lay_out(&roots);
    document
        .zones
        .iter()
        .zip(ranges)
        .map(|(zone, (key_low, key_high))| {
            let sample = match persist::document_name(&zone.source) {
                None => {
                    problems.push((zone.source.clone(), ImportError::NotAName));
                    Arc::from(Vec::new())
                }
                Some(file) => match std::fs::read(folder.join(&file)) {
                    Err(error) => {
                        let kind = match error.kind() {
                            std::io::ErrorKind::NotFound => ImportError::Missing,
                            _ => ImportError::Unreadable,
                        };
                        problems.push((zone.source.clone(), kind));
                        Arc::from(Vec::new())
                    }
                    Ok(bytes) => match decoder::decode_any(&bytes, rate) {
                        Ok(samples) => samples,
                        Err(_) => {
                            problems.push((zone.source.clone(), ImportError::Undecodable));
                            Arc::from(Vec::new())
                        }
                    },
                },
            };
            let len = sample.len() as f32;
            Zone {
                sample,
                root_hz: zone.root_hz,
                key_low,
                key_high,
                level: zone.level.clamp(0.0, 1.0),
                region: acid_core::sampler::Region {
                    start: 0.0,
                    end: len,
                    sustain: zone.looped.then_some(acid_core::sampler::Loop {
                        start: 0.0,
                        end: len,
                    }),
                },
            }
        })
        .collect()
}

/// A document compiled at `rate`: the patch an import or a pick publishes, with no file reads left to do.
fn compile(document: &SavedPatch, folder: &Path, rate: f32) -> Patch {
    let mut problems = Vec::new();
    let zones = build_zones(document, folder, rate, &mut problems);
    Patch {
        name: document.name.clone(),
        zones,
        launch: document.launch,
    }
}

/// What a file becomes on disk: mono, at the engine's rate, peak-normalised, with a loop's seam made a wave.
///
/// `refresh.py`'s `pool_shape`, ported call for call, because the pool proved it: a looped file is cut from one rising
/// zero crossing to another an integer number of its own periods later, and its last 10 ms are blended with the material
/// that *precedes* the cut — the material that leads into the first sample — so the wrap continues the wave instead of
/// stepping off it. A file that has decayed to silence by its end keeps its attack, is trimmed and fades at the tail,
/// because that fade is never heard in a loop: it is not in one.
fn shape(samples: &[f32], rate: f32, looped: bool, root_hz: f32) -> Option<Vec<f32>> {
    let cap = (MAX_SECONDS * rate) as usize;
    let mut region = if looped {
        let start = rising(
            samples,
            sound_start(samples, rate) + (ATTACK * rate) as usize,
        )?;
        let span = ((0.05 * rate) as usize).max((2.0 * rate / root_hz) as usize + 4);
        let target = (start + cap).min(trim_end(samples));
        let end = rising_before(samples, target, span)?;
        if end <= start {
            return None;
        }
        let mut region: Vec<f32> = samples[start..end].to_vec();
        let fade = ((FADE * rate) as usize).min(start).min(region.len() / 4);
        for index in 0..fade {
            let weight = (index + 1) as f32 / fade as f32;
            let tail = region.len() - fade + index;
            let before = region[tail];
            region[tail] = before * (1.0 - weight) + samples[start - fade + index] * weight;
        }
        region
    } else {
        let start = attack_end(samples, rate);
        let end = (start + cap).min(samples.len());
        if end <= start {
            return None;
        }
        let mut region: Vec<f32> = samples[start..end].to_vec();
        let fade = ((FADE * rate) as usize).min(region.len());
        let len = region.len();
        for index in 0..fade {
            region[len - 1 - index] *= index as f32 / fade as f32;
        }
        region
    };
    let peak = region
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if peak <= 0.0 {
        return None;
    }
    for value in &mut region {
        *value *= PEAK / peak;
    }
    Some(region)
}

/// The index at or after `index` where the signal crosses zero going up, or `None`.
fn rising(samples: &[f32], index: usize) -> Option<usize> {
    (index..samples.len().saturating_sub(1))
        .find(|&at| samples[at] <= 0.0 && samples[at + 1] > 0.0)
        .map(|at| at + 1)
}

/// The last rising zero crossing in `index - span ..= index`, or `None`.
fn rising_before(samples: &[f32], index: usize, span: usize) -> Option<usize> {
    let top = index.min(samples.len().saturating_sub(2));
    let bottom = index.saturating_sub(span).max(1);
    (bottom..=top)
        .rev()
        .find(|&at| samples[at - 1] <= 0.0 && samples[at] > 0.0)
}

/// Where a struck recording's attack begins, less 1 ms, so a hit lands on time.
fn attack_end(samples: &[f32], rate: f32) -> usize {
    let highest = samples
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if highest <= 0.0 {
        return 0;
    }
    let floor = highest * 10f32.powf(-60.0 / 20.0);
    let start = samples
        .iter()
        .position(|value| value.abs() >= floor)
        .unwrap_or(0);
    start.saturating_sub((0.001 * rate) as usize)
}

/// Where a recording stops being sound: its last sample above -60 dBFS.
fn trim_end(samples: &[f32]) -> usize {
    let highest = samples
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if highest <= 0.0 {
        return 0;
    }
    let floor = highest * 10f32.powf(-60.0 / 20.0);
    samples
        .iter()
        .rposition(|value| value.abs() >= floor)
        .map_or(0, |at| at + 1)
}

/// Where a recording's sound begins, past the room tone in front of it.
///
/// Measured in 10 ms blocks against the loudest one, so a single click in the room is not the take, and `ROOM` is the
/// line between the two. A take that starts at its first sample answers 0, which leaves the caller's own offset alone.
fn sound_start(samples: &[f32], rate: f32) -> usize {
    let block = ((0.010 * rate) as usize).max(1);
    let count = samples.len() / block;
    if count == 0 {
        return 0;
    }
    let level = |index: usize| -> f32 {
        let from = index * block;
        let energy: f32 = samples[from..from + block]
            .iter()
            .map(|value| value * value)
            .sum();
        (energy / block as f32).sqrt()
    };
    let loudest = (0..count).fold(0.0_f32, |worst, index| worst.max(level(index)));
    if loudest <= 0.0 {
        return 0;
    }
    (0..count)
        .find(|index| level(*index) >= ROOM * loudest)
        .map_or(0, |index| index * block)
}
