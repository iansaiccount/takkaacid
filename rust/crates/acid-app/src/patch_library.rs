//! The patches a player brought in: `<data>/patches/<KIND>/<NAME>/`, a document and its WAVs beside it, under the
//! folder of the device kind that owns the patch.
//!
//! The shape is `kits`' and deliberately so — a folder per patch, a JSON document naming the files, an import that lands
//! a broken patch anyway with the problem named, and a name that is a name and never a path. A patch differs from a kit
//! in one place: its key ranges are **derived** from its roots every time it is loaded, so a hand-edited document cannot
//! leave a hole in the map, and a file that has gone leaves its range standing without moving its neighbour's.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use acid_core::pitch::midi_to_hz;
use acid_core::sampler::{
    Loop, Patch, Region, RootKeyWarning, Tone, Zone, lay_out_with_overrides, pitch_slots,
};
use serde::{Deserialize, Serialize};

use crate::device::DeviceKind;
use crate::normalise::Normalise;
use crate::{decoder, persist, pitch, sampler_patches, wav};

/// The document inside a patch's folder.
const PATCH_FILE: &str = "patch.json";

/// Where a note a file could not be measured at lands: C3, the middle of a keyboard, so a kick drum is playable rather
/// than refused. The notice says which note it took.
const FALLBACK_MIDI: u8 = 48;

/// How much of a file an import keeps: long enough for a held pad, short enough that a stray field recording cannot
/// arrive as half a gigabyte of `f32` in the rack.
const MAX_SECONDS: f32 = 10.0;

/// Where a loop starts: past the attack, because the loop is the steady part of a note and a bow's bite is not.
const ATTACK: f32 = 0.12;

/// How far under a take's own loudest moment its room tone sits, as a share of that moment: a twentieth, or -26 dB.
///
/// A recording's hiss is not silence. The player's own choir files open with 1.5 s of room tone 29 dB under the singing,
/// which is well above the -60 dBFS a peak-relative threshold looks for, so a loop cut at a fixed offset begins inside it
/// and wraps through it once a cycle.
const ROOM: f32 = 0.05;

/// One zone of a patch's document: a file in the patch's own folder, the note it was measured at, and an optional split
/// override.
///
/// There is **no free key range here**. The ranges are [`lay_out_with_overrides`]'s, derived from these roots on load,
/// because two facts that can disagree will; `key_high` is the one optional override on the boundary above the zone's
/// pitch slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// The part of the file this zone plays, in seconds; absent means the whole file, which is what a v16 document says.
    #[serde(default)]
    pub region: Option<SavedRegion>,
    /// The last key of the zone's pitch slot, or absent for the geometric split. Stored on the slot's first zone in
    /// document order; an override on the highest slot is ignored at compile because the top always ends at 127.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_high: Option<u8>,
}

/// A sustain loop in the document, in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedLoop {
    pub start: f32,
    pub end: f32,
}

/// A zone's region in the document, in seconds. The document holds seconds because a file's duration does not change
/// when the engine's rate does; [`SavedRegion::to_region`] converts at the current rate and clamps in one place.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedRegion {
    pub start: f32,
    pub end: f32,
    #[serde(default)]
    pub sustain: Option<SavedLoop>,
}

impl SavedRegion {
    /// The region in samples at `rate`, clamped to the file's `len` samples.
    pub fn to_region(&self, rate: f32, len: usize) -> Region {
        let rate = rate.max(1.0);
        Region {
            start: self.start * rate,
            end: self.end * rate,
            sustain: self.sustain.map(|sustain| Loop {
                start: sustain.start * rate,
                end: sustain.end * rate,
            }),
        }
        .clamped(len)
    }
}

/// The other half of the region's seconds/samples conversion: a sample-indexed [`Region`] into the document's seconds.
///
/// A trait rather than an inherent method on `Region`, because `Region` lives in `acid-core` and this type is the
/// document's. The call spelling stays `region.to_saved(rate)`.
pub trait ToSavedRegion {
    fn to_saved(&self, rate: f32) -> SavedRegion;
}

impl ToSavedRegion for Region {
    fn to_saved(&self, rate: f32) -> SavedRegion {
        let rate = rate.max(1.0);
        SavedRegion {
            start: self.start / rate,
            end: self.end / rate,
            sustain: self.sustain.map(|sustain| SavedLoop {
                start: sustain.start / rate,
                end: sustain.end / rate,
            }),
        }
    }
}

fn unity() -> f32 {
    1.0
}

/// One patch, as its document holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
}

/// What a draft zone's root detection gives back: the measured frequency (or `None` when the region has no pitch) and
/// the compiled draft patch for that result, with the re-laid key ranges on a hit.
#[derive(Clone, Debug)]
pub struct DetectedRoot {
    pub root_hz: Option<f32>,
    pub patch: Arc<Patch>,
}

/// What a rename gives back: the name that actually landed (which may carry `(2)` on a collision) and the compiled patch
/// under the moved folder.
#[derive(Clone, Debug)]
pub struct RenamedPatch {
    pub name: String,
    pub patch: Arc<Patch>,
}

/// A patch edit held in memory: the document as opened, the working copy, the folder it will write to, and the WAVs
/// `ADD A ZONE` staged there. Nothing here touches disk until [`save_draft`], except [`draft_normalise_zone`], which
/// rewrites the selected zone's WAV in place immediately; [`draft_discard`] removes staged files.
#[derive(Clone, Debug)]
pub struct PatchDraft {
    /// The folder's name on disk when the draft opened — the identity the card was opened for.
    pub name: String,
    pub folder: PathBuf,
    /// The document as it was when the draft opened, and the working copy.
    pub saved: SavedPatch,
    pub document: SavedPatch,
    /// WAV names written into `folder` by `draft_stage_zone`; removed on discard, kept on save.
    pub staged: Vec<String>,
    pub dirty: bool,
    /// A factory copy staged under `.drafts`: discarding removes its whole folder and saving lands it in the bank.
    pub pending: bool,
}

/// What a save lands: the name the draft opened with, the name that actually landed, and the compiled patch written.
#[derive(Clone, Debug)]
pub struct SavedDraft {
    pub old: String,
    pub name: String,
    pub patch: Arc<Patch>,
}

/// The words an import's notice carries: `IMPORTED`/`ADDED TO`, the zone count, the measured note, and `LOOPED`/`ONE SHOT`
/// read from the last zone's region.
pub fn import_notice(imported: &ImportedPatch, into: bool) -> String {
    let zones = imported.patch.zones.len();
    let root = imported
        .root_hz
        .map(pitch::note_name)
        .unwrap_or_else(|| "C3".to_string());
    let tail = if imported
        .patch
        .zones
        .last()
        .is_some_and(|zone| zone.looped())
    {
        "LOOPED"
    } else {
        "ONE SHOT"
    };
    let words = format!(
        "{} {} - {zones} ZONES, ROOTED {root}, {tail}",
        if into { "ADDED TO" } else { "IMPORTED" },
        imported.name
    );
    match root_warning_notice(&imported.patch) {
        Some(warning) => format!("{words}; {warning}"),
        None => words,
    }
}

/// The words for one zone's root-key problem, in the card's uppercase: one-based zone numbers and the note name from
/// `pitch::note_name`.
pub fn root_warning_text(zone: usize, warning: &RootKeyWarning) -> String {
    let number = zone + 1;
    match warning {
        RootKeyWarning::Shared { key, first_zone } => format!(
            "ZONE {number} ROOT {} SHARED WITH ZONE {}",
            pitch::note_name(midi_to_hz(f32::from(*key))),
            first_zone + 1
        ),
        RootKeyWarning::NotInRange { key } => format!(
            "ZONE {number} ROOT {} OUTSIDE ITS RANGE",
            pitch::note_name(midi_to_hz(f32::from(*key)))
        ),
        RootKeyWarning::OutsideKeyboard { .. } => format!("ZONE {number} ROOT OUTSIDE KEYBOARD"),
    }
}

/// The warning notice for a compiled patch: `None` when every zone's root key plays it, otherwise
/// `Some("warning: <texts joined by \"; \">")`.
pub fn root_warning_notice(patch: &Patch) -> Option<String> {
    let warnings = patch.root_key_warnings();
    if warnings.is_empty() {
        return None;
    }
    let texts: Vec<String> = warnings
        .iter()
        .map(|entry| root_warning_text(entry.zone, &entry.warning))
        .collect();
    Some(format!("warning: {}", texts.join("; ")))
}

/// The words a root detection's notice carries: the measured note and frequency on a hit, or the promise that the root
/// stayed where it was when the region had no pitch. Zone indices are one-based on the face.
pub fn detect_notice(zone: usize, root_hz: Option<f32>) -> String {
    let number = zone + 1;
    match root_hz {
        Some(hz) => format!(
            "detected ZONE {number} root {} {hz:.0} Hz",
            pitch::note_name(hz)
        ),
        None => format!("no pitch found in ZONE {number}; root unchanged"),
    }
}

/// The nine ways a patch's folder can be wrong — [`persist::KitError`]'s vocabulary, for the same reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Missing,
    Unreadable,
    Undecodable,
    NotAName,
    NoDocument,
    UnreadableDocument,
    BadName,
    Silent,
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
            ImportError::Silent => f.write_str("holds no sound to normalise"),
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

/// The directory under `root` where `kind`'s custom patches live, or `None` for a kind with no patches.
pub fn kind_dir(root: &Path, kind: DeviceKind) -> Option<PathBuf> {
    kind.patch_folder().map(|folder| root.join(folder))
}

/// Every custom patch name under `root`: the legacy flat folder plus each device-kind folder, de-duplicated and sorted.
///
/// A kind folder holds patch folders, never a `patch.json` of its own, so [`list_patches`] on the root sees only legacy
/// flat patches still waiting to be migrated.
pub fn list_all_patches(root: &Path) -> Vec<String> {
    let mut names: std::collections::BTreeSet<String> = list_patches(root).into_iter().collect();
    for kind in DeviceKind::ALL {
        if let Some(dir) = kind_dir(root, kind) {
            names.extend(list_patches(&dir));
        }
    }
    names.into_iter().collect()
}

/// Copy a patch named `name` that exists in another kind folder (or the legacy flat root) into `dest_dir` when that
/// folder does not already hold it.
///
/// The destination is never overwritten: a patch of the same name already there belongs to that kind and is kept. A
/// missing source is not an error — resolution reports the missing patch on its own. Read-only when nothing is copied.
pub fn ensure_patch(root: &Path, dest_dir: &Path, name: &str) -> Result<(), ImportError> {
    let leaf = persist::document_name(name).ok_or(ImportError::BadName)?;
    let destination = dest_dir.join(&leaf);
    if destination.join(PATCH_FILE).is_file() {
        return Ok(());
    }
    let mut sources: Vec<PathBuf> = Vec::new();
    for kind in DeviceKind::ALL {
        if let Some(folder) = kind.patch_folder() {
            let dir = root.join(folder);
            if dir != dest_dir {
                sources.push(dir);
            }
        }
    }
    sources.push(root.to_path_buf());
    let source = sources
        .into_iter()
        .map(|dir| dir.join(&leaf))
        .find(|folder| folder.join(PATCH_FILE).is_file());
    match source {
        Some(folder) => copy_folder(&folder, &destination),
        None => Ok(()),
    }
}

/// Copy `from`'s folder tree into `to`. On any failure the partial destination is removed and the error is a write
/// error, so a half-copied patch never looks like a patch.
fn copy_folder(from: &Path, to: &Path) -> Result<(), ImportError> {
    fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let source = entry.path();
            let target = to.join(entry.file_name());
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                copy_tree(&source, &target)?;
            } else if file_type.is_file() {
                std::fs::copy(&source, &target)?;
            }
        }
        Ok(())
    }
    if let Err(error) = copy_tree(from, to) {
        let _ = std::fs::remove_dir_all(to);
        return Err(ImportError::Write(error.kind()));
    }
    Ok(())
}

/// Copy only a legacy patch's direct files (document and WAVs) into `to`. Used when the legacy folder is also a kind
/// root, where copying subdirectories would copy the destination into itself.
fn copy_patch_files(from: &Path, to: &Path) -> Result<(), ImportError> {
    let copy = || -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::copy(entry.path(), to.join(entry.file_name()))?;
            }
        }
        Ok(())
    };
    if let Err(error) = copy() {
        let _ = std::fs::remove_dir_all(to);
        return Err(ImportError::Write(error.kind()));
    }
    Ok(())
}

/// Remove a legacy patch's direct files from a folder that is also a kind root, leaving any kind patch folders alone.
fn remove_patch_files(dir: &Path) -> Result<(), ImportError> {
    for entry in std::fs::read_dir(dir).map_err(|error| ImportError::Write(error.kind()))? {
        let entry = entry.map_err(|error| ImportError::Write(error.kind()))?;
        if entry
            .file_type()
            .map_err(|error| ImportError::Write(error.kind()))?
            .is_file()
        {
            std::fs::remove_file(entry.path()).map_err(|error| ImportError::Write(error.kind()))?;
        }
    }
    Ok(())
}
/// The directories a patch of `kind` may live in, in precedence order: its own kind folder, every other patch-kind
/// folder, then the legacy flat root.
fn patch_dirs(root: &Path, kind: DeviceKind) -> Vec<PathBuf> {
    let own = kind.patch_folder();
    let mut dirs = Vec::new();
    if let Some(folder) = own {
        dirs.push(root.join(folder));
    }
    for other in DeviceKind::ALL {
        let folder = other.patch_folder();
        if folder == own {
            continue;
        }
        if let Some(folder) = folder {
            dirs.push(root.join(folder));
        }
    }
    dirs.push(root.to_path_buf());
    dirs
}

/// `wanted`, or the first free `wanted (2)` beside it — an import never overwrites a patch.
///
/// [`persist::free_name`] is the one rule for telling two names of a kind apart, and a patch is no exception: it is what a
/// song, a bank and a kit already go through, and a second copy of it here spelled the suffix differently (`PIANO 2` where
/// every other name is `PIANO (2)`).
pub fn free_patch_name(dir: &Path, wanted: &str) -> String {
    persist::free_name(wanted, |name| dir.join(name).exists())
}

/// The first free `factory (n)` copy name, starting at `(2)`: skips every factory name and every existing folder in
/// `dir`, so a copy can never be shadowed by code or overwrite the player's patch.
pub fn free_copy_name(dir: &Path, factory: &str) -> String {
    persist::free_name(factory, |name| {
        sampler_patches::ships(name) || dir.join(name).exists()
    })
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
/// The samples land raw: normalisation is an explicit editor action.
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
        Ok((zone, _)) => zone,
        Err(error) => {
            // The folder was this import's and nothing else's: a patch that half arrived is not a patch, and the next
            // import of the same name should get the name back.
            let _ = std::fs::remove_dir_all(&folder);
            return Err(error);
        }
    };

    let root_hz = Some(zone.root_hz);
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
    })
}

/// Add a file to the patch `name` already in `dir`, and re-lay its map. The import path the tests use to build a
/// multi-zone patch; the face's `ADD A ZONE` stages through a draft instead ([`draft_stage_zone`]).
pub fn add_zone(
    from: &Path,
    dir: &Path,
    name: &str,
    rate: f32,
) -> Result<ImportedPatch, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    let (zone, _) = land_into(&mut document, &folder, from, rate)?;
    let root_hz = Some(zone.root_hz);
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(ImportedPatch {
        name: document.name,
        patch,
        root_hz,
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

/// Write a zone's region into the patch `name`'s document and answer the patch the engine should play.
///
/// The document is compiled once and the region is clamped against that compiled file's length; the same compiled patch
/// gets the new region swapped in, so the WAV is decoded once, not twice.
pub fn set_region(
    dir: &Path,
    name: &str,
    zone: usize,
    region: Region,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    if zone >= document.zones.len() {
        return Err(ImportError::Missing);
    }
    let mut patch = compile(&document, &folder, rate);
    let Some(compiled_zone) = patch.zones.get_mut(zone) else {
        return Err(ImportError::Missing);
    };
    let len = compiled_zone.sample.len();
    let clamped = apply_zone_region(&mut document, zone, region, len, rate)?;
    compiled_zone.region = clamped;
    write_document(&folder, &document)?;
    Ok(Arc::new(patch))
}

/// One edge of a zone's key range: the low split shared with the previous pitch slot, or the high split shared with the
/// next one. A catalogue, so a third edge fails to compile where the decision is owed.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RangeEdge {
    Low,
    High,
}

impl RangeEdge {
    /// Every edge, in the order the editor draws them.
    pub const ALL: [RangeEdge; 2] = [RangeEdge::Low, RangeEdge::High];

    /// Where this edge sits in `ALL`, derived so a new variant cannot leave a gap.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|edge| *edge == self)
            .expect("every edge is in ALL")
    }
}

/// Set, move or clear one edge of `zone`'s key range in the patch `name`'s document and answer the compiled patch.
///
/// `key` is the new edge for `Low`/`High`, or `None` for `AUTO`. The override belongs to the pitch slot, so a range edit
/// writes the slot's first zone in document order and clears any other member of that slot. `Low` edits the previous
/// pitch slot's upper boundary (`key - 1`); the fixed ends — the first slot's low and the last slot's high — do nothing.
pub fn set_zone_range(
    dir: &Path,
    name: &str,
    zone: usize,
    edge: RangeEdge,
    key: Option<u8>,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    if apply_zone_range(&mut document, zone, edge, key)? {
        write_document(&folder, &document)?;
    }
    let patch = compile(&document, &folder, rate);
    Ok(Arc::new(patch))
}

/// Set one zone's root in the patch `name`'s document and answer the compiled patch.
///
/// The root is a frequency and must be finite and positive; the map re-lays from the new roots, keeping any slot
/// overrides that are still valid.
pub fn set_zone_root(
    dir: &Path,
    name: &str,
    zone: usize,
    root_hz: f32,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    apply_zone_root(&mut document, zone, root_hz)?;
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(Arc::new(patch))
}

/// Set one zone's level in the patch `name`'s document, clamped to `0.0..=1.0`, and answer the compiled patch.
pub fn set_zone_level(
    dir: &Path,
    name: &str,
    zone: usize,
    level: f32,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    apply_zone_level(&mut document, zone, level)?;
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(Arc::new(patch))
}

/// Remove one zone's entry from the patch `name`'s document and answer the compiled patch.
///
/// Only the document entry goes: the WAV stays in the folder because another zone may share it, and `DELETE PATCH` is
/// the door that removes a whole folder. Removing the last zone leaves a silent patch the add door can still fill.
pub fn remove_zone(
    dir: &Path,
    name: &str,
    zone: usize,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    let folder = patch_folder(dir, name)?;
    let mut document = read_document(&folder)?;
    apply_remove_zone(&mut document, zone)?;
    let patch = compile(&document, &folder, rate);
    write_document(&folder, &document)?;
    Ok(Arc::new(patch))
}

/// Rename the patch `old` in `dir` to what `typed` folds to, moving its folder and rewriting its document together.
///
/// The typed text goes through [`name_from_stem`]; blank, non-printable and factory names are refused, a fold equal to
/// `old` is a no-op (never a suffixed second folder), and a different taken name lands beside with `free_patch_name`'s
/// `(2)` suffix. The folder moves first and is restored if writing the document fails, so the two never disagree.
pub fn rename_patch(
    dir: &Path,
    old: &str,
    typed: &str,
    rate: f32,
) -> Result<RenamedPatch, ImportError> {
    let folded = fold_rename(old, typed)?;
    let folder = patch_folder(dir, old)?;
    let mut document = read_document(&folder)?;
    if folded == old {
        if document.name != old {
            document.name = old.to_string();
            write_document(&folder, &document)?;
        }
        let patch = compile(&document, &folder, rate);
        return Ok(RenamedPatch {
            name: old.to_string(),
            patch: Arc::new(patch),
        });
    }
    let name = free_patch_name(dir, &folded);
    let new_folder = land_document(dir, &folder, &mut document, &name)?;
    let patch = compile(&document, &new_folder, rate);
    Ok(RenamedPatch {
        name,
        patch: Arc::new(patch),
    })
}

/// Open a draft on the patch `name` in `dir`: read its document, compile the saved patch once, and return both the draft
/// and the compiled original so cancelling can restore it.
pub fn open_draft(
    dir: &Path,
    name: &str,
    rate: f32,
) -> Result<(PatchDraft, Arc<Patch>), ImportError> {
    let folder = patch_folder(dir, name)?;
    let document = read_document(&folder)?;
    let original = Arc::new(compile(&document, &folder, rate));
    Ok((
        PatchDraft {
            name: name.to_string(),
            folder,
            saved: document.clone(),
            document,
            staged: Vec::new(),
            dirty: false,
            pending: false,
        },
        original,
    ))
}

/// Export a factory patch into a pending copy staged under `dir/.drafts/<factory>/`.
///
/// Stages each unique pool recording as `<pool-name>.wav`, copies the factory zones' roots, levels, loop flags and
/// exact key ranges (through `key_high` overrides on every non-top pitch slot), and keeps the launch tone. The copy is
/// hidden from [`list_patches`] until [`save_draft`] lands it in the bank; [`draft_discard`] removes the whole staging
/// folder.
pub fn open_factory_draft(
    dir: &Path,
    factory: &str,
    _rate: f32,
) -> Result<PatchDraft, ImportError> {
    let spec = sampler_patches::spec(factory).ok_or(ImportError::BadName)?;
    let draft_root = dir.join(".drafts");
    let folder = patch_folder(&draft_root, factory)?;
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(ImportError::Write(error.kind())),
    }
    std::fs::create_dir_all(&folder).map_err(|error| ImportError::Write(error.kind()))?;

    let build = || -> Result<SavedPatch, ImportError> {
        let mut written: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut sources = Vec::with_capacity(spec.zones.len());
        for zone in spec.zones {
            let sampler_patches::SampleSource::Bundled(pool) = zone.sample;
            let entry = sampler_patches::pool_entry(pool).ok_or(ImportError::Missing)?;
            let file = format!("{pool}.wav");
            if written.insert(file.clone()) {
                std::fs::write(folder.join(&file), entry.bytes)
                    .map_err(|error| ImportError::Write(error.kind()))?;
            }
            sources.push(file);
        }

        let roots: Vec<f32> = spec.zones.iter().map(|zone| zone.root_hz).collect();
        let slots = pitch_slots(&roots);
        let slot_count = slots.iter().copied().max().map_or(0, |slot| slot + 1);
        let mut representative = vec![usize::MAX; slot_count];
        for (index, slot) in slots.iter().enumerate() {
            if representative[*slot] == usize::MAX {
                representative[*slot] = index;
            }
        }
        let zones = spec
            .zones
            .iter()
            .enumerate()
            .map(|(index, zone)| {
                let slot = slots[index];
                let key_high = (index == representative[slot] && slot + 1 < slot_count)
                    .then_some(zone.key_high);
                SavedPatchZone {
                    source: sources[index].clone(),
                    root_hz: zone.root_hz,
                    level: zone.level,
                    looped: zone.looped,
                    region: None,
                    key_high,
                }
            })
            .collect();
        let document = SavedPatch {
            name: free_copy_name(dir, factory),
            zones,
            launch: spec.launch,
        };
        write_document(&folder, &document)?;
        Ok(document)
    };

    let document = match build() {
        Ok(document) => document,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&folder);
            return Err(error);
        }
    };
    Ok(PatchDraft {
        name: document.name.clone(),
        folder,
        saved: document.clone(),
        document,
        staged: Vec::new(),
        dirty: true,
        pending: true,
    })
}

/// Compile the draft's working document with the folder's WAVs, reading no document and writing nothing.
pub fn draft_patch(draft: &PatchDraft, rate: f32) -> Arc<Patch> {
    Arc::new(compile(&draft.document, &draft.folder, rate))
}

/// Set, move or clear one edge of a zone's range in the draft and answer the compiled preview.
pub fn draft_set_zone_range(
    draft: &mut PatchDraft,
    zone: usize,
    edge: RangeEdge,
    key: Option<u8>,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    if apply_zone_range(&mut draft.document, zone, edge, key)? {
        draft.dirty = true;
    }
    Ok(Arc::new(compile(&draft.document, &draft.folder, rate)))
}

/// Set one zone's root in the draft and answer the compiled preview.
pub fn draft_set_zone_root(
    draft: &mut PatchDraft,
    zone: usize,
    root_hz: f32,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    apply_zone_root(&mut draft.document, zone, root_hz)?;
    draft.dirty = true;
    Ok(Arc::new(compile(&draft.document, &draft.folder, rate)))
}

/// Set one zone's level in the draft and answer the compiled preview.
pub fn draft_set_zone_level(
    draft: &mut PatchDraft,
    zone: usize,
    level: f32,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    apply_zone_level(&mut draft.document, zone, level)?;
    draft.dirty = true;
    Ok(Arc::new(compile(&draft.document, &draft.folder, rate)))
}

/// Remove one zone's entry from the draft and answer the compiled preview; the WAV stays in the folder.
pub fn draft_remove_zone(
    draft: &mut PatchDraft,
    zone: usize,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    apply_remove_zone(&mut draft.document, zone)?;
    draft.dirty = true;
    Ok(Arc::new(compile(&draft.document, &draft.folder, rate)))
}

/// Write a zone's region into the draft and answer the compiled preview, clamping against the compiled file's length.
pub fn draft_set_region(
    draft: &mut PatchDraft,
    zone: usize,
    region: Region,
    rate: f32,
) -> Result<Arc<Patch>, ImportError> {
    if zone >= draft.document.zones.len() {
        return Err(ImportError::Missing);
    }
    let mut patch = compile(&draft.document, &draft.folder, rate);
    let Some(compiled_zone) = patch.zones.get_mut(zone) else {
        return Err(ImportError::Missing);
    };
    let len = compiled_zone.sample.len();
    let clamped = apply_zone_region(&mut draft.document, zone, region, len, rate)?;
    compiled_zone.region = clamped;
    draft.dirty = true;
    Ok(Arc::new(patch))
}

/// Re-measure one zone's root from its current playback region and fold a hit into the draft, answering the compiled
/// preview. The draft is compiled once and the result patch is updated in place — no re-decode on a hit. On `None` the
/// document root, `dirty` flag and compiled patch are left as they were.
pub fn draft_detect_zone_root(
    draft: &mut PatchDraft,
    zone: usize,
    rate: f32,
) -> Result<DetectedRoot, ImportError> {
    if zone >= draft.document.zones.len() {
        return Err(ImportError::Missing);
    }
    let mut patch = compile(&draft.document, &draft.folder, rate);
    let Some(root_hz) =
        pitch::root_of_region(&patch.zones[zone].sample, rate, patch.zones[zone].region)
    else {
        return Ok(DetectedRoot {
            root_hz: None,
            patch: Arc::new(patch),
        });
    };
    draft.document.zones[zone].root_hz = root_hz;
    draft.dirty = true;
    patch.zones[zone].root_hz = root_hz;
    let ranges = document_ranges(&draft.document);
    for (zone, (key_low, key_high)) in patch.zones.iter_mut().zip(ranges) {
        zone.key_low = key_low;
        zone.key_high = key_high;
    }
    Ok(DetectedRoot {
        root_hz: Some(root_hz),
        patch: Arc::new(patch),
    })
}

/// Fold a typed rename into the draft, resolving a collision with `free_patch_name` provisionally; the folder waits for
/// [`save_draft`]. Returns the draft's provisional name.
pub fn draft_rename(
    draft: &mut PatchDraft,
    dir: &Path,
    typed: &str,
) -> Result<String, ImportError> {
    let folded = fold_rename(&draft.name, typed)?;
    if folded == draft.name {
        if draft.document.name != draft.name {
            draft.document.name = draft.name.clone();
            draft.dirty = true;
        }
        return Ok(draft.name.clone());
    }
    let name = free_patch_name(dir, &folded);
    if draft.document.name != name {
        draft.document.name = name.clone();
        draft.dirty = true;
    }
    Ok(name)
}

/// Land one WAV into the draft's folder, append its zone to the working document and record only the files this
/// call created as staged — a reused file was already the player's and CANCEL must leave it.
pub fn draft_stage_zone(
    draft: &mut PatchDraft,
    from: &Path,
    rate: f32,
) -> Result<ImportedPatch, ImportError> {
    let (zone, created) = land_into(&mut draft.document, &draft.folder, from, rate)?;
    if created {
        draft.staged.push(zone.source.clone());
    }
    let root_hz = Some(zone.root_hz);
    draft.dirty = true;
    let patch = compile(&draft.document, &draft.folder, rate);
    Ok(ImportedPatch {
        name: draft.document.name.clone(),
        patch,
        root_hz,
    })
}

/// Apply `normalise` to the selected zone's stored WAV in place and answer the recompiled draft.
///
/// The file keeps its own path and name: no copy is written and the document is unchanged. A silent or zero-peak WAV
/// answers [`ImportError::Silent`] and nothing is written. When two zones share the source, both recompile from the
/// rewritten file.
pub fn draft_normalise_zone(
    draft: &mut PatchDraft,
    zone: usize,
    rate: f32,
    normalise: Normalise,
) -> Result<Arc<Patch>, ImportError> {
    let source = draft
        .document
        .zones
        .get(zone)
        .ok_or(ImportError::Missing)?
        .source
        .clone();
    let file = persist::document_name(&source).ok_or(ImportError::NotAName)?;
    let path = draft.folder.join(&file);
    let bytes = std::fs::read(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => ImportError::Missing,
        _ => ImportError::Unreadable,
    })?;
    let mut samples: Vec<f32> = decoder::decode_any(&bytes, rate)
        .map_err(|_| ImportError::Undecodable)?
        .to_vec();
    if !crate::normalise::apply(&mut samples, rate, normalise) {
        return Err(ImportError::Silent);
    }
    let encoded = wav::encode(&samples, rate);
    persist::write_atomic(&path, &encoded).map_err(|error| {
        ImportError::Write(
            error
                .downcast_ref::<std::io::Error>()
                .map_or(std::io::ErrorKind::Other, |io| io.kind()),
        )
    })?;
    Ok(Arc::new(compile(&draft.document, &draft.folder, rate)))
}

/// Compile the draft's saved document against the current folder, so a caller can refresh its original baseline after
/// an in-place normalise and keep CANCEL consistent.
pub fn draft_original(draft: &PatchDraft, rate: f32) -> Arc<Patch> {
    Arc::new(compile(&draft.saved, &draft.folder, rate))
}

/// Discard a draft: a pending factory copy loses its whole staging folder (missing is fine), while a saved draft removes
/// only the WAVs it staged, ignoring files already gone. Never removes a file the saved document references.
pub fn draft_discard(draft: &PatchDraft) {
    if draft.pending {
        let _ = std::fs::remove_dir_all(&draft.folder);
        return;
    }
    for name in &draft.staged {
        if draft.saved.zones.iter().any(|zone| &zone.source == name) {
            continue;
        }
        let Some(file) = persist::document_name(name) else {
            continue;
        };
        let _ = std::fs::remove_file(draft.folder.join(file));
    }
}

/// The one write: move a renamed folder and write its document together (restoring the folder on a write error), compile
/// the saved patch, and leave the draft clean with its staged list emptied.
pub fn save_draft(
    draft: &mut PatchDraft,
    dir: &Path,
    rate: f32,
) -> Result<SavedDraft, ImportError> {
    let old = draft.name.clone();
    let name = draft.document.name.clone();
    let folder = if draft.pending || name != old {
        land_document(dir, &draft.folder, &mut draft.document, &name)?
    } else {
        write_document(&draft.folder, &draft.document)?;
        draft.folder.clone()
    };
    let patch = Arc::new(compile(&draft.document, &folder, rate));
    draft.name = name.clone();
    draft.folder = folder;
    draft.saved = draft.document.clone();
    draft.staged.clear();
    draft.dirty = false;
    draft.pending = false;
    Ok(SavedDraft { old, name, patch })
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

/// The first sounding zone's sample of the patch `name` in `dir` at `rate`: the one the audition loops, decoded alone
/// rather than through a full [`resolve`], which decodes every zone of a player's patch.
///
/// A factory patch decodes one bundled recording (the pool caches per rate); a player's patch reads and decodes its
/// document's zones in order until one yields audio, recording each bad zone's problem exactly as [`load_patch`] does.
/// A name with nothing readable behind it pushes `(name, error)` and answers `None`.
pub fn preview_sample(
    name: &str,
    rate: f32,
    dir: &Path,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<[f32]>> {
    if sampler_patches::ships(name) {
        return sampler_patches::preview_sample(name, rate);
    }
    let folder = match patch_folder(dir, name) {
        Ok(folder) => folder,
        Err(error) => {
            problems.push((name.to_string(), error));
            return None;
        }
    };
    let document = match read_document(&folder) {
        Ok(document) => document,
        Err(error) => {
            problems.push((name.to_string(), error));
            return None;
        }
    };
    document
        .zones
        .iter()
        .find_map(|zone| match read_zone_sample(zone, &folder, rate) {
            Ok(sample) if !sample.is_empty() => Some(sample),
            Ok(_) => None,
            Err(problem) => {
                problems.push(problem);
                None
            }
        })
}

/// The patch `name` resolved for `kind`, whether it is factory code or a folder the player brought in.
///
/// Own kind's folder first, then the other patch-kind folder, then the legacy flat root: a same-named patch in the
/// current kind's folder is the one this kind owns and uses. Reads only — resolving never copies a patch across kinds;
/// [`ensure_patch`] is the door that copies. A name with no folder anywhere pushes `NoDocument` and answers `None`.
pub fn resolve_for_kind(
    root: &Path,
    kind: DeviceKind,
    name: &str,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<Patch>> {
    if let Some(patch) = sampler_patches::named(name, rate) {
        return Some(patch);
    }
    let leaf = match persist::document_name(name) {
        Some(leaf) => leaf,
        None => {
            problems.push((name.to_string(), ImportError::BadName));
            return None;
        }
    };
    let found = patch_dirs(root, kind)
        .into_iter()
        .find(|dir| dir.join(&leaf).join(PATCH_FILE).is_file());
    let Some(dir) = found else {
        problems.push((name.to_string(), ImportError::NoDocument));
        return None;
    };
    match load_patch(&dir, name, rate) {
        Ok(loaded) => {
            problems.extend(loaded.problems);
            Some(Arc::new(loaded.patch))
        }
        Err(error) => {
            problems.push((name.to_string(), error));
            None
        }
    }
}

/// The audition sample for `name` resolved against `kind`'s folders, with the same precedence as [`resolve_for_kind`].
///
/// Never writes or copies: a patch that lives only in the other kind's folder previews from there.
pub fn preview_sample_for_kind(
    root: &Path,
    kind: DeviceKind,
    name: &str,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<[f32]>> {
    if sampler_patches::ships(name) {
        return sampler_patches::preview_sample(name, rate);
    }
    let leaf = match persist::document_name(name) {
        Some(leaf) => leaf,
        None => {
            problems.push((name.to_string(), ImportError::BadName));
            return None;
        }
    };
    let found = patch_dirs(root, kind)
        .into_iter()
        .find(|dir| dir.join(&leaf).join(PATCH_FILE).is_file());
    let Some(dir) = found else {
        problems.push((name.to_string(), ImportError::NoDocument));
        return None;
    };
    preview_sample(name, rate, &dir, problems)
}

/// Remove a patch's folder.
pub fn delete_patch(dir: &Path, name: &str) -> Result<(), ImportError> {
    let folder = patch_folder(dir, name)?;
    std::fs::remove_dir_all(&folder).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => ImportError::NoDocument,
        kind => ImportError::Write(kind),
    })
}

/// Move every legacy flat patch under `root` into each patch-kind folder, then remove the flat folder.
///
/// A kind folder that already holds a same-named patch is left alone, so an existing valid patch is never overwritten.
/// A destination that exists without a document, or a copy that fails, leaves the flat source in place and reports the
/// write error; retrying after a partial failure is safe because already-filled kind folders are skipped. A legacy patch
/// whose name collides with a kind folder (`patches/SAMPLER/` holding `patch.json`) copies only its files into each kind
/// folder, keeping the destination nested under the kind root intact.
pub fn migrate_legacy_patches(root: &Path) -> Result<(), ImportError> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(ImportError::Write(error.kind())),
    };
    let mut children: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    children.sort();
    let kind_segments: Vec<&'static str> = DeviceKind::ALL
        .iter()
        .filter_map(|kind| kind.patch_folder())
        .collect();
    let kind_folders: Vec<PathBuf> = kind_segments
        .iter()
        .map(|folder| root.join(folder))
        .collect();
    for child in children {
        let Some(name) = child.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !child.join(PATCH_FILE).is_file() {
            continue;
        }
        let Some(leaf) = persist::document_name(name) else {
            continue;
        };
        let kind_root_itself = kind_segments.contains(&name);
        for kind_root in &kind_folders {
            let destination = kind_root.join(&leaf);
            if destination.join(PATCH_FILE).is_file() {
                continue;
            }
            if destination.exists() {
                return Err(ImportError::Write(std::io::ErrorKind::AlreadyExists));
            }
            if kind_root_itself {
                copy_patch_files(&child, &destination)?;
            } else {
                copy_folder(&child, &destination)?;
            }
        }
        if kind_root_itself {
            remove_patch_files(&child)?;
        } else {
            std::fs::remove_dir_all(&child).map_err(|error| ImportError::Write(error.kind()))?;
        }
    }
    Ok(())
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

/// One file, copied into `folder`, measured, shaped and written raw — the zone that describes it and whether this
/// call created the file or reused one already in the folder.
fn land_one(from: &Path, folder: &Path, rate: f32) -> Result<(SavedPatchZone, bool), ImportError> {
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
    let (written, region) = shape(&samples, rate, root_hz).ok_or(ImportError::Undecodable)?;
    let encoded = wav::encode(&written, rate);
    let (source, created) = store_file(from, folder, &encoded, samples.len(), rate)?;
    Ok((
        SavedPatchZone {
            source,
            root_hz,
            level: 1.0,
            looped: region.sustain.is_some(),
            region: Some(region.to_saved(rate)),
            key_high: None,
        },
        created,
    ))
}

/// Store `encoded` in `folder` under the file's own name or the next free `-2`, `-3` name, reusing audio already
/// there: a source file already in `folder` keeps its own name, and an existing candidate whose bytes match is reused
/// without writing. Answers the name and whether this call created the file.
fn store_file(
    from: &Path,
    folder: &Path,
    encoded: &[u8],
    samples_len: usize,
    rate: f32,
) -> Result<(String, bool), ImportError> {
    let own_name = from
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| persist::document_name(name).is_some());
    let is_wav = from
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"));
    if lives_in_folder(from, folder)
        && is_wav
        && samples_len <= (MAX_SECONDS * rate) as usize
        && let Some(name) = own_name
    {
        return Ok((name.to_string(), false));
    }

    let stem = from
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or(ImportError::NotAName)?;
    let base = persist::document_name(stem).ok_or(ImportError::NotAName)?;
    let mut candidate = format!("{base}.wav");
    let mut suffix = 2;
    loop {
        let path = folder.join(&candidate);
        if path.is_file() {
            if std::fs::read(&path)
                .ok()
                .is_some_and(|bytes| bytes == encoded)
            {
                return Ok((candidate, false));
            }
            candidate = format!("{base}-{suffix}.wav");
            suffix += 1;
            continue;
        }
        persist::write_atomic(&path, encoded).map_err(|error| {
            ImportError::Write(
                error
                    .downcast_ref::<std::io::Error>()
                    .map_or(std::io::ErrorKind::Other, |io| io.kind()),
            )
        })?;
        return Ok((candidate, true));
    }
}

/// Whether `from` sits directly inside `folder`, comparing canonical paths so a relative or symlinked path still tells
/// the truth.
fn lives_in_folder(from: &Path, folder: &Path) -> bool {
    let Some(parent) = from.parent() else {
        return false;
    };
    if parent == folder {
        return true;
    }
    matches!(
        (std::fs::canonicalize(parent), std::fs::canonicalize(folder)),
        (Ok(parent), Ok(folder)) if parent == folder
    )
}

/// One document zone's file, read and decoded at `rate`; a failure names the file it belongs to, so the caller can
/// record it in `problems` or skip past it (the audition's one-zone decode).
fn read_zone_sample(
    zone: &SavedPatchZone,
    folder: &Path,
    rate: f32,
) -> Result<Arc<[f32]>, (String, ImportError)> {
    let file = persist::document_name(&zone.source)
        .ok_or_else(|| (zone.source.clone(), ImportError::NotAName))?;
    let bytes = std::fs::read(folder.join(&file)).map_err(|error| {
        let kind = match error.kind() {
            std::io::ErrorKind::NotFound => ImportError::Missing,
            _ => ImportError::Unreadable,
        };
        (zone.source.clone(), kind)
    })?;
    decoder::decode_any(&bytes, rate).map_err(|_| (zone.source.clone(), ImportError::Undecodable))
}

/// The key ranges a document's roots and overrides lay out — the one layout `build_zones` and detection both use, so a
/// detected root re-lays the map exactly as a reload would.
fn document_ranges(document: &SavedPatch) -> Vec<(u8, u8)> {
    let roots: Vec<f32> = document.zones.iter().map(|zone| zone.root_hz).collect();
    let overrides: Vec<Option<u8>> = document.zones.iter().map(|zone| zone.key_high).collect();
    lay_out_with_overrides(&roots, &overrides)
}

/// The zones a document describes, decoded, with the map laid out from their roots.
fn build_zones(
    document: &SavedPatch,
    folder: &Path,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Vec<Zone> {
    let ranges = document_ranges(document);
    document
        .zones
        .iter()
        .zip(ranges)
        .map(|(zone, (key_low, key_high))| {
            let sample = match read_zone_sample(zone, folder, rate) {
                Ok(samples) => samples,
                Err(problem) => {
                    problems.push(problem);
                    Arc::from(Vec::new())
                }
            };
            let whole = Region::whole(sample.len());
            let region = match &zone.region {
                Some(saved) => saved.to_region(rate, sample.len()),
                None if zone.looped && !sample.is_empty() => Region {
                    start: 0.0,
                    end: sample.len() as f32,
                    sustain: Some(Loop {
                        start: 0.0,
                        end: sample.len() as f32,
                    }),
                }
                .clamped(sample.len()),
                None => whole,
            };
            Zone {
                sample,
                root_hz: zone.root_hz,
                key_low,
                key_high,
                level: zone.level.clamp(0.0, 1.0),
                region,
            }
        })
        .collect()
}

/// Whether a slot edge edit changed the document; a fixed end of the map is a no-op.
fn apply_zone_range(
    document: &mut SavedPatch,
    zone: usize,
    edge: RangeEdge,
    key: Option<u8>,
) -> Result<bool, ImportError> {
    if zone >= document.zones.len() {
        return Err(ImportError::Missing);
    }
    let roots: Vec<f32> = document.zones.iter().map(|zone| zone.root_hz).collect();
    let slots = pitch_slots(&roots);
    let slot_count = slots.iter().copied().max().map_or(0, |slot| slot + 1);
    let selected = slots[zone];
    let target = match edge {
        RangeEdge::Low => {
            if selected == 0 {
                return Ok(false);
            }
            selected - 1
        }
        RangeEdge::High => {
            if selected + 1 == slot_count {
                return Ok(false);
            }
            selected
        }
    };
    let stored = match edge {
        RangeEdge::High => key,
        RangeEdge::Low => key.map(|low| low.saturating_sub(1)),
    };
    let representative = slots
        .iter()
        .position(|slot| *slot == target)
        .expect("every target slot has at least one zone");
    for (index, slot) in slots.iter().enumerate() {
        if *slot == target {
            document.zones[index].key_high = if index == representative {
                stored
            } else {
                None
            };
        }
    }
    Ok(true)
}

/// Set a zone's root, refusing a frequency no pitch can have.
fn apply_zone_root(
    document: &mut SavedPatch,
    zone: usize,
    root_hz: f32,
) -> Result<(), ImportError> {
    if !root_hz.is_finite() || root_hz <= 0.0 {
        return Err(ImportError::BadName);
    }
    let Some(saved) = document.zones.get_mut(zone) else {
        return Err(ImportError::Missing);
    };
    saved.root_hz = root_hz;
    Ok(())
}

/// Set a zone's level, clamped to `0.0..=1.0`.
fn apply_zone_level(document: &mut SavedPatch, zone: usize, level: f32) -> Result<(), ImportError> {
    let Some(saved) = document.zones.get_mut(zone) else {
        return Err(ImportError::Missing);
    };
    saved.level = level.clamp(0.0, 1.0);
    Ok(())
}

/// Drop one zone's document entry, leaving its WAV in the folder.
fn apply_remove_zone(document: &mut SavedPatch, zone: usize) -> Result<(), ImportError> {
    if zone >= document.zones.len() {
        return Err(ImportError::Missing);
    }
    document.zones.remove(zone);
    Ok(())
}

/// Clamp a region against the compiled file's length and write its seconds into the document's zone.
fn apply_zone_region(
    document: &mut SavedPatch,
    zone: usize,
    region: Region,
    len: usize,
    rate: f32,
) -> Result<Region, ImportError> {
    let Some(saved_zone) = document.zones.get_mut(zone) else {
        return Err(ImportError::Missing);
    };
    let clamped = region.clamped(len);
    saved_zone.region = Some(clamped.to_saved(rate));
    saved_zone.looped = clamped.sustain.is_some();
    Ok(clamped)
}

/// The one rename-fold rule: a printable name via [`name_from_stem`], refusing blank and factory names.
///
/// Confirming the prefilled suggestion unchanged (`typed.trim() == old`) keeps `old` exactly, so `GRAND PIANO (2)`
/// does not fold to `GRAND PIANO 2` when the player presses Enter on a pending factory copy's name.
fn fold_rename(old: &str, typed: &str) -> Result<String, ImportError> {
    if sampler_patches::ships(old) {
        return Err(ImportError::BadName);
    }
    if typed.trim() == old {
        return Ok(old.to_string());
    }
    let folded = name_from_stem(typed).ok_or(ImportError::BadName)?;
    if sampler_patches::ships(&folded) {
        return Err(ImportError::BadName);
    }
    Ok(folded)
}

/// Move `folder` to `dir/name`, write the document whose name is `name`, and restore the folder if the write fails.
fn land_document(
    dir: &Path,
    folder: &Path,
    document: &mut SavedPatch,
    name: &str,
) -> Result<PathBuf, ImportError> {
    let new_folder = dir.join(name);
    std::fs::rename(folder, &new_folder).map_err(|error| ImportError::Write(error.kind()))?;
    document.name = name.to_string();
    if let Err(error) = write_document(&new_folder, document) {
        let _ = std::fs::rename(&new_folder, folder);
        return Err(error);
    }
    Ok(new_folder)
}

/// Land a WAV into the folder and append its zone to the document — the shared half of import and staging. Answers the
/// zone and whether this call created its file.
fn land_into(
    document: &mut SavedPatch,
    folder: &Path,
    from: &Path,
    rate: f32,
) -> Result<(SavedPatchZone, bool), ImportError> {
    let (zone, created) = land_one(from, folder, rate)?;
    document.zones.push(zone.clone());
    Ok((zone, created))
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

/// What a file becomes on disk and the region it plays: mono, at the engine's rate, the whole recording raw (no gain
/// applied) and capped at ten seconds, with the region the old shaping baked recorded as numbers.
///
/// A loop is still cut by `refresh.py`'s arithmetic — one rising zero crossing to another, starting `ATTACK` past where
/// the sound does — and a one-shot from `attack_end`; the seam blend and the tail fade are now the voice's (one 10 ms
/// fade at playback), so no fade is written into the bytes.
fn shape(samples: &[f32], rate: f32, root_hz: f32) -> Option<(Vec<f32>, Region)> {
    let cap = (MAX_SECONDS * rate) as usize;
    let whole_len = samples.len().min(cap);
    if whole_len == 0 {
        return None;
    }
    let region = imported_region_of(&samples[..whole_len], rate, root_hz)?;
    let whole = samples[..whole_len].to_vec();
    let peak = whole
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    if whole.iter().any(|value| !value.is_finite()) || peak <= 0.0 {
        return None;
    }
    Some((whole, region))
}

/// The region an import records for this recording: the old loop cut for a held recording, or the one-shot attack trim.
///
/// Public so the edit card's `RESET` can restore the region the import would have recorded from the whole file.
pub fn imported_region(samples: &[f32], rate: f32, root_hz: f32) -> Region {
    let whole_len = samples.len().min((MAX_SECONDS * rate) as usize);
    imported_region_of(samples, rate, root_hz).unwrap_or_else(|| Region::whole(whole_len))
}

fn imported_region_of(samples: &[f32], rate: f32, root_hz: f32) -> Option<Region> {
    let whole_len = samples.len().min((MAX_SECONDS * rate) as usize);
    if whole_len == 0 {
        return None;
    }
    loop_region(samples, rate, root_hz)
        .or_else(|| one_shot_region(samples, rate))
        .map(|region| region.clamped(whole_len))
}

/// The region a held recording loops: past the room tone and the attack, to a rising crossing within the cap.
fn loop_region(samples: &[f32], rate: f32, root_hz: f32) -> Option<Region> {
    if !pitch::tail_is_sounding(samples, rate) {
        return None;
    }
    let cap = (MAX_SECONDS * rate) as usize;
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
    let start = start as f32;
    let end = end as f32;
    Some(Region {
        start,
        end,
        sustain: Some(Loop { start, end }),
    })
}

/// The region a one-shot plays: from the attack to the cap.
fn one_shot_region(samples: &[f32], rate: f32) -> Option<Region> {
    let cap = (MAX_SECONDS * rate) as usize;
    let start = attack_end(samples, rate);
    let end = (start + cap).min(samples.len());
    if end <= start {
        return None;
    }
    Some(Region {
        start: start as f32,
        end: end as f32,
        sustain: None,
    })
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
