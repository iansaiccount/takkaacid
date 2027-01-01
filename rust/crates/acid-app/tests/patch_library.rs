//! A patch the player brought in: a folder, a document, and a map that lays itself out from the roots.

use std::path::Path;

use acid_app::device::DeviceKind;
use acid_app::normalise::{self, Normalise};
use acid_app::patch_library::{
    ImportError, RangeEdge, SavedDraft, SavedLoop, SavedPatch, SavedRegion, ToSavedRegion,
    add_zone, delete_patch, detect_notice, draft_detect_zone_root, draft_discard,
    draft_normalise_zone, draft_original, draft_patch, draft_remove_zone, draft_rename,
    draft_set_region, draft_set_zone_level, draft_set_zone_range, draft_set_zone_root,
    draft_stage_zone, ensure_patch, free_patch_name, import_notice, import_sample, kind_dir,
    list_all_patches, list_patches, load_patch, migrate_legacy_patches, name_from_stem, open_draft,
    open_factory_draft, preview_sample_for_kind, remove_zone, rename_patch, resolve_for_kind,
    root_warning_notice, root_warning_text, save_draft, set_region, set_zone_level, set_zone_range,
    set_zone_root,
};
use acid_app::wav;
use acid_core::sampler::{Loop, Region, RootKeyWarning, Tone};
use acid_core::sequencer::Performer;
use acid_core::voice::Voice;

const RATE: f32 = 48_000.0;

/// A file the player might have brought: a sine at `hz`, written where `import_sample` can read it.
fn a_wav_file(dir: &Path, name: &str, hz: f32) -> std::path::PathBuf {
    let path = dir.join(name);
    let seconds = 0.6;
    let n = (RATE * seconds) as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| 0.5 * (core::f32::consts::TAU * hz * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&path, wav::encode(&samples, RATE)).expect("a test writes its own wav");
    path
}

fn launch() -> Tone {
    Tone::LAUNCH
}

/// A recording whose first half sounds `first_hz` and whose second half sounds `second_hz`.
fn a_two_tone_wav(dir: &Path, name: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    let half = (RATE * 0.4) as usize;
    let mut samples = Vec::with_capacity(half * 2);
    for hz in [220.0_f32, 440.0_f32] {
        for i in 0..half {
            samples.push(0.5 * (core::f32::consts::TAU * hz * i as f32 / RATE).sin());
        }
    }
    std::fs::write(&path, wav::encode(&samples, RATE)).expect("a test writes its own wav");
    path
}

#[test]
fn an_import_writes_a_document_and_its_wav() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("my piano.wav");
    std::fs::copy(a_wav_file(root.path(), "seed.wav", 220.0), &source).expect("half of a test");
    std::fs::rename(&source, root.path().join("my piano.wav")).expect("a name with a space in it");

    let imported = import_sample(&root.path().join("my piano.wav"), &patches, RATE, launch())
        .expect("an import");
    assert_eq!(imported.name, "MY PIANO");
    assert_eq!(imported.patch.zones.len(), 1, "one file, one zone");
    assert_eq!(imported.patch.zones[0].key_low, 0);
    assert_eq!(imported.patch.zones[0].key_high, 127);
    let rooted = imported.root_hz.expect("a sine has a root");
    assert!((rooted - 220.0).abs() < 2.2, "rooted at {rooted}, not 220");

    let folder = patches.join("MY PIANO");
    assert!(folder.join("patch.json").is_file(), "the document landed");
    assert_eq!(
        std::fs::read_dir(&folder)
            .expect("the folder reads")
            .count(),
        2,
        "a document and one wav, and nothing else"
    );
    assert_eq!(list_patches(&patches), vec!["MY PIANO".to_string()]);
    let region = imported.patch.zones[0].region;
    assert!(
        region.sustain.is_some(),
        "the zone carries the region the import recorded"
    );
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert!(
        document.zones[0].region.is_some(),
        "the region travels in the document"
    );
}

#[test]
fn an_import_keeps_the_recording_whole() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "whole.wav", 220.0);
    let imported = import_sample(&source, &patches, RATE, launch()).expect("a tone imports");

    let folder = patches.join(&imported.name);
    let wav = std::fs::read_dir(&folder)
        .expect("the folder reads")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .expect("the import landed a wav");
    let written = wav::decode(&std::fs::read(&wav).expect("the file reads"), RATE)
        .expect("the file the import wrote decodes");
    assert_eq!(
        written.len(),
        (RATE * 0.6) as usize,
        "the written file is the whole decoded recording, not the trimmed loop"
    );
    let peak = acid_core::analysis::peak(&written);
    assert!(
        (peak - 0.5).abs() < 0.01,
        "the import keeps the recording raw at its own amplitude, got {peak}"
    );
}

#[test]
fn an_import_records_the_region_it_used_to_bake() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let held = a_wav_file(root.path(), "held.wav", 220.0);
    let imported = import_sample(&held, &patches, RATE, launch()).expect("a held tone imports");
    let zone = &imported.patch.zones[0];
    let region = zone.region;
    assert!(
        region.start >= 0.119 * RATE && region.start <= 0.13 * RATE,
        "the loop starts past the attack: {:.4}s",
        region.start / RATE
    );
    assert!(
        region.end <= region.start + 10.0 * RATE,
        "the region is capped at ten seconds"
    );
    assert_eq!(
        region.sustain,
        Some(acid_core::sampler::Loop {
            start: region.start,
            end: region.end,
        }),
        "a held tone's whole region is its loop"
    );
    assert_eq!(region.clamped(zone.sample.len()), region);

    // A decaying pluck is not looped: its region is a one-shot over the attack.
    let pluck: Vec<f32> = (0..(RATE * 0.4) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            0.5 * (-8.0 * t).exp() * (core::f32::consts::TAU * 220.0 * t).sin()
        })
        .collect();
    let pluck_path = root.path().join("pluck.wav");
    std::fs::write(&pluck_path, wav::encode(&pluck, RATE)).expect("a test writes its own wav");
    let plucked =
        import_sample(&pluck_path, &patches, RATE, launch()).expect("a pluck still imports");
    assert_eq!(
        plucked.patch.zones[0].region.sustain, None,
        "a decaying pluck plays out, with no sustain loop"
    );
}

#[test]
fn a_second_import_appends_and_re_lays_the_map() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);

    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    let added = add_zone(&high, &patches, "LOW", RATE).expect("a second file");

    assert_eq!(added.patch.zones.len(), 2);
    let mut zones = added.patch.zones.clone();
    zones.sort_by_key(|zone| zone.key_low);
    assert_eq!(zones[0].key_low, 0, "the lower zone starts at the bottom");
    assert_eq!(zones[1].key_high, 127, "the upper ends at the top");
    assert_eq!(
        zones[1].key_low,
        zones[0].key_high + 1,
        "no gap between them"
    );
    // 220 and 880 split an octave apart, at the midpoint in pitch: 440 Hz, key 69.
    assert!(
        (i32::from(zones[0].key_high) - 69).abs() <= 1,
        "the split should be near 440 Hz, got key {}",
        zones[0].key_high
    );
}

/// The warning words use one-based zone numbers and the note name at the warning's MIDI key, in the card's
/// uppercase.
#[test]
fn root_warning_text_names_the_zone_and_note_in_the_cards_words() {
    assert_eq!(
        root_warning_text(
            1,
            &RootKeyWarning::Shared {
                key: 69,
                first_zone: 0,
            }
        ),
        "ZONE 2 ROOT A4 SHARED WITH ZONE 1"
    );
    assert_eq!(
        root_warning_text(0, &RootKeyWarning::NotInRange { key: 45 }),
        "ZONE 1 ROOT A2 OUTSIDE ITS RANGE"
    );
    assert_eq!(
        root_warning_text(3, &RootKeyWarning::OutsideKeyboard { note: 130 }),
        "ZONE 4 ROOT OUTSIDE KEYBOARD"
    );
}

/// A unique-root import notice carries no warning suffix; a duplicate root appends the shared-root warning naming
/// the earlier zone.
#[test]
fn import_notices_carry_root_warnings_only_when_the_map_warns() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    let unique = add_zone(&high, &patches, "LOW", RATE).expect("a distinct root");
    assert_eq!(root_warning_notice(&unique.patch), None);
    assert_eq!(
        import_notice(&unique, true),
        "ADDED TO LOW - 2 ZONES, ROOTED A5, LOOPED"
    );

    let first = a_wav_file(root.path(), "dup.wav", 440.0);
    let second = a_wav_file(root.path(), "dup2.wav", 440.0);
    import_sample(&first, &patches, RATE, launch()).expect("a first duplicate import");
    let duplicate = add_zone(&second, &patches, "DUP", RATE).expect("the same root again");
    assert_eq!(
        root_warning_notice(&duplicate.patch).as_deref(),
        Some("warning: ZONE 2 ROOT A4 SHARED WITH ZONE 1")
    );
    assert_eq!(
        import_notice(&duplicate, true),
        "ADDED TO DUP - 2 ZONES, ROOTED A4, LOOPED; warning: ZONE 2 ROOT A4 SHARED WITH ZONE 1"
    );
}

/// A root edit that makes two zones share a note produces the shared-root warning, and moving the root back clears it.
#[test]
fn a_root_edit_can_create_and_clear_a_shared_root_warning() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");
    assert_eq!(
        root_warning_notice(
            &load_patch(&patches, "LOW", RATE)
                .expect("the auto map")
                .patch
        ),
        None,
        "distinct roots start clean"
    );

    let shared = set_zone_root(&patches, "LOW", 1, 220.0, RATE).expect("a duplicate root");
    assert_eq!(
        root_warning_notice(&shared).as_deref(),
        Some("warning: ZONE 2 ROOT A3 SHARED WITH ZONE 1")
    );
    let cleared = set_zone_root(&patches, "LOW", 1, 880.0, RATE).expect("the root moves back");
    assert_eq!(root_warning_notice(&cleared), None);
}

/// Draft root edits and detections report root warnings on their returned compiled patch.
#[test]
fn draft_root_edits_and_detections_report_root_warnings() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let second = a_wav_file(root.path(), "second.wav", 220.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&second, &patches, "LOW", RATE).expect("a second same-root file");
    set_zone_root(&patches, "LOW", 1, 440.0, RATE).expect("a clean distinct root");

    let (mut draft, _) = open_draft(&patches, "LOW", RATE).expect("a draft opens");
    let shared = draft_set_zone_root(&mut draft, 1, 220.0, RATE).expect("a duplicate root");
    assert_eq!(
        root_warning_notice(&shared).as_deref(),
        Some("warning: ZONE 2 ROOT A3 SHARED WITH ZONE 1")
    );
    let cleared = draft_set_zone_root(&mut draft, 1, 440.0, RATE).expect("the root moves back");
    assert_eq!(root_warning_notice(&cleared), None);

    let detected = draft_detect_zone_root(&mut draft, 1, RATE).expect("a detection");
    assert!(detected.root_hz.is_some(), "the 220 Hz file detects a root");
    assert_eq!(
        root_warning_notice(&detected.patch).as_deref(),
        Some("warning: ZONE 2 ROOT A3 SHARED WITH ZONE 1"),
        "a detection that creates a duplicate root reports the warning on its returned patch"
    );
}

#[test]
fn an_import_never_overwrites() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let first = a_wav_file(root.path(), "piano.wav", 220.0);
    let second = root.path().join("other").join("piano.wav");
    std::fs::create_dir_all(second.parent().expect("a parent")).expect("a folder");
    std::fs::copy(&first, &second).expect("a second file of the same name");

    import_sample(&first, &patches, RATE, launch()).expect("a first import");
    let again = import_sample(&second, &patches, RATE, launch()).expect("a second import");
    assert_eq!(
        again.name, "PIANO (2)",
        "the name that was free, not the one that was taken"
    );
    assert_eq!(list_patches(&patches).len(), 2, "both patches are on disk");
}

#[test]
fn an_import_refuses_a_factory_name() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "sampler init.wav", 220.0);
    assert_eq!(
        import_sample(&source, &patches, RATE, launch()).unwrap_err(),
        ImportError::BadName,
        "a factory patch is code, and a folder may not stand in for it"
    );
}

#[test]
fn a_stem_that_is_not_ascii_is_folded() {
    assert_eq!(name_from_stem("Café Piano").as_deref(), Some("CAF PIANO"));
    assert_eq!(name_from_stem("piano-c3").as_deref(), Some("PIANO C3"));
    assert_eq!(
        name_from_stem("???"),
        None,
        "nothing printable names no patch"
    );
}

#[test]
fn a_missing_zone_file_still_loads_the_patch() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");

    // The player deleted one of the files in their file manager.
    let folder = patches.join("LOW");
    let gone = std::fs::read_dir(&folder)
        .expect("the folder reads")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .expect("a wav to delete");
    std::fs::remove_file(&gone).expect("the file goes");

    let loaded = load_patch(&patches, "LOW", RATE).expect("the patch still loads");
    assert_eq!(loaded.patch.zones.len(), 2, "the map is intact");
    assert_eq!(
        loaded.problems.len(),
        1,
        "one zone plays nothing and says so"
    );
    assert_eq!(loaded.problems[0].1, ImportError::Missing);
    assert!(
        loaded.patch.zones.iter().any(|zone| zone.sample.is_empty()),
        "the zone whose file went is silent"
    );
    let mut zones = loaded.patch.zones.clone();
    zones.sort_by_key(|zone| zone.key_low);
    assert_eq!(
        zones[1].key_low,
        zones[0].key_high + 1,
        "a missing file does not move its neighbour's range"
    );
}

#[test]
fn a_patch_round_trips_through_its_document() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    let imported = import_sample(&source, &patches, RATE, launch()).expect("an import");

    let loaded = load_patch(&patches, "PIANO", RATE).expect("a load");
    assert_eq!(loaded.patch.name, imported.patch.name);
    assert_eq!(loaded.patch.zones.len(), 1);
    assert_eq!(
        loaded.patch.launch, imported.patch.launch,
        "the tone travels"
    );
    let before = imported.patch.zones[0].root_hz;
    let after = loaded.patch.zones[0].root_hz;
    assert!(
        (before - after).abs() < f32::EPSILON,
        "the root survives the round trip"
    );
    assert!(loaded.problems.is_empty());
}

#[test]
fn a_document_nobody_can_read_is_refused_not_guessed() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let folder = patches.join("BROKEN");
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("patch.json"), b"{ not json at all").expect("a broken document");
    assert_eq!(
        load_patch(&patches, "BROKEN", RATE).unwrap_err(),
        ImportError::UnreadableDocument
    );

    let absent = patches.join("NOWHERE");
    std::fs::create_dir_all(&absent).expect("a folder with nothing in it");
    assert_eq!(
        load_patch(&patches, "NOWHERE", RATE).unwrap_err(),
        ImportError::NoDocument
    );
}

#[test]
fn a_deleted_patch_leaves_the_library() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    delete_patch(&patches, "PIANO").expect("a delete");
    assert!(list_patches(&patches).is_empty());
    assert_eq!(
        free_patch_name(&patches, "PIANO"),
        "PIANO",
        "the name is free again"
    );
}

/// The document as a hand-editor would write it, so a test can prove the map is the roots' and not the file's.
#[test]
fn a_hand_edited_document_cannot_leave_a_gap() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");

    let folder = patches.join("LOW");
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    // The document has no ranges at all: this is the whole point.
    let json = serde_json::to_string(&document).expect("json");
    assert!(
        !json.contains("key_low") && !json.contains("\"low\""),
        "a range in the document would be a second answer: {json}"
    );
}

/// The one lookup: a factory name and a library folder resolve through the same function, and code is asked first.
#[test]
fn a_factory_name_wins_over_a_folder_of_the_same_name() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    // A folder wearing a factory patch's name, which only a hand could have made.
    std::fs::rename(patches.join("PIANO"), patches.join("SAMPLER INIT")).expect("a rename");

    let mut problems = Vec::new();
    let factory = acid_app::patch_library::resolve("SAMPLER INIT", RATE, &patches, &mut problems)
        .expect("a factory name always resolves");
    let shipped = acid_app::sampler_patches::first_patch(RATE);
    assert_eq!(
        factory.zones.len(),
        shipped.zones.len(),
        "a folder may not stand in for a patch that is code"
    );
    assert!(problems.is_empty());
}

#[test]
fn a_user_patch_resolves_from_its_folder() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    let mut problems = Vec::new();
    let patch = acid_app::patch_library::resolve("PIANO", RATE, &patches, &mut problems)
        .expect("a user patch");
    assert_eq!(patch.name, "PIANO");
    assert!(problems.is_empty(), "a whole patch has nothing to report");
}

#[test]
fn a_patch_whose_file_went_still_resolves_and_says_which() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");
    let wav_file = std::fs::read_dir(&folder)
        .expect("the folder reads")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .expect("a wav");
    std::fs::remove_file(wav_file).expect("the file goes");

    let mut problems = Vec::new();
    let patch = acid_app::patch_library::resolve("PIANO", RATE, &patches, &mut problems)
        .expect("a patch with a hole still resolves");
    assert_eq!(patch.zones.len(), 1, "the name and the map survive");
    assert_eq!(problems.len(), 1, "and the hole is named");
    assert_eq!(problems[0].1, ImportError::Missing);
}

#[test]
fn a_name_nobody_has_resolves_to_nothing() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let mut problems = Vec::new();
    assert!(
        acid_app::patch_library::resolve("NOBODY'S PATCH", RATE, &patches, &mut problems).is_none(),
        "a name with neither code nor folder behind it is not a patch"
    );
}

/// A rate change re-reads a player's patch from its folder: the same file at twice the rate is twice as many samples and
/// the same pitch. The arm this guards is `main`'s rate change, which must go through the one lookup — asking only the
/// factory table leaves a user patch decoded at the old rate, playing sharp or flat for ever.
#[test]
fn a_rate_change_re_reads_a_patch_at_the_new_rate() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    let at_48k = load_patch(&patches, "PIANO", RATE).expect("a load");
    let at_96k = load_patch(&patches, "PIANO", RATE * 2.0).expect("a load at twice the rate");
    let slow = at_48k.patch.zones[0].sample.len();
    let fast = at_96k.patch.zones[0].sample.len();
    assert!(
        (fast as f32 - 2.0 * slow as f32).abs() <= 2.0,
        "a file decoded at twice the rate is twice as long: {slow} then {fast}"
    );
    assert!(
        (at_48k.patch.zones[0].root_hz - at_96k.patch.zones[0].root_hz).abs() < f32::EPSILON,
        "and the root is the document's, not the decoder's"
    );
}

/// Two seconds of room tone, then a tone: the loop has to begin inside the tone.
///
/// A loop cut from the room tone wraps through it once per cycle, so the patch plays as a mostly quiet file with a burst
/// in the middle of it — which is what the player heard as an import that had come in "silent". The one-shot branch has
/// always found where a recording's sound begins; the looped one started a fixed `ATTACK` into the file.
#[test]
fn a_loop_is_cut_from_the_sound_and_not_from_the_room_before_it() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let room = 2.0;
    let tone = 0.8;
    let mut samples = room_tone(room);
    samples.extend(
        (0..(RATE * tone) as usize)
            .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin()),
    );
    let source = root.path().join("roomy.wav");
    std::fs::write(&source, wav::encode(&samples, RATE)).expect("a test writes its own wav");

    let imported = import_sample(&source, &patches, RATE, launch()).expect("a tone imports");
    assert!(
        imported.patch.zones[0].looped(),
        "a held tone is looped, not played out"
    );

    let zone = &imported.patch.zones[0];
    let region = zone.region;
    assert!(
        region.start / RATE >= room,
        "the loop begins inside the tone, not in the {room}s room before it: starts at {:.2}s",
        region.start / RATE
    );
    let seconds = region.span() / RATE;
    assert!(
        seconds <= tone + 0.05,
        "the loop begins inside the tone: {seconds:.2}s landed of a {tone}s tone, so most of it is the room before it"
    );
    let slice = &zone.sample[region.start as usize..region.end as usize];
    let level = acid_core::analysis::rms(slice) / acid_core::analysis::peak(slice);
    assert!(
        level > 0.5,
        "a tone is a wave: rms is {level:.2} of its peak, so the loop is mostly quiet"
    );
    assert_eq!(
        region.sustain.map(|sustain| sustain.start),
        Some(region.start)
    );
    assert_eq!(region.sustain.map(|sustain| sustain.end), Some(region.end));
}

/// Room tone: a recording's own hiss at about -55 dBFS, made deterministic so the test says the same thing twice.
fn room_tone(seconds: f32) -> Vec<f32> {
    let mut state = 0x2545_f491_u32;
    (0..(RATE * seconds) as usize)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / 16_777_216.0 * 0.006 - 0.003
        })
        .collect()
}

/// A patch's name becomes a path, so it is a name and never a path — the rule every other named thing follows.
///
/// The name arrives from a document and from a card's click, so a hand-edited song or a shared folder can carry anything.
/// `delete_patch("..")` used to remove `<data>` itself.
#[test]
fn a_name_that_is_not_a_name_cannot_reach_the_disk() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    for name in ["..", "", "a/b", "."] {
        assert_eq!(
            delete_patch(&patches, name),
            Err(ImportError::BadName),
            "{name:?} is not a patch name, so nothing may be deleted with it"
        );
        assert_eq!(
            load_patch(&patches, name, RATE).unwrap_err(),
            ImportError::BadName,
            "{name:?} is not a patch name, so nothing may be loaded with it"
        );
    }
    assert_eq!(list_patches(&patches), vec!["PIANO".to_string()]);
}

/// A refused import leaves nothing behind: not a patch row, and not a folder that takes the name for ever.
#[test]
fn a_refused_import_leaves_no_patch_behind() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("notes.wav");
    std::fs::write(&source, b"this is not a wav").expect("a test writes its own junk");

    assert_eq!(
        import_sample(&source, &patches, RATE, launch()).unwrap_err(),
        ImportError::Undecodable
    );
    assert!(
        list_patches(&patches).is_empty(),
        "a card row that could never play is worse than no row at all"
    );
    assert!(
        !patches.join("NOTES").exists(),
        "and the folder went with the failure, so the name is free"
    );

    let landed = a_wav_file(root.path(), "seed.wav", 220.0);
    std::fs::copy(&landed, &source).expect("a real file under the same name");
    let imported = import_sample(&source, &patches, RATE, launch()).expect("now it lands");
    assert_eq!(
        imported.name, "NOTES",
        "the name it was always going to get"
    );
}

/// A file whose tail is still sounding but which is too short to hold a loop plays out, and is not called unreadable.
///
/// The looped cut starts `ATTACK` past where the sound does, so a file shorter than that has no loop point to find. A WAV this
/// build decoded perfectly must not come back as "is not a WAV, MP3, FLAC, OGG or M4A file this build can read".
#[test]
fn a_file_too_short_to_hold_a_loop_plays_out() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("blip.wav");
    let samples: Vec<f32> = (0..(RATE * 0.10) as usize)
        .map(|index| 0.5 * (core::f32::consts::TAU * 220.0 * index as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, wav::encode(&samples, RATE)).expect("a test writes its own wav");

    let imported =
        import_sample(&source, &patches, RATE, launch()).expect("a short file still imports");
    assert!(
        !imported.patch.zones[0].looped(),
        "there is no loop point in a tenth of a second, so it plays out"
    );
    let zone = &imported.patch.zones[0];
    assert_eq!(
        zone.region.sustain, None,
        "there is no sustain loop in a tenth of a second"
    );
    let whole = Region::whole(zone.sample.len());
    assert!(
        (zone.region.start - whole.start).abs() < 1.0 && (zone.region.end - whole.end).abs() < 1.0,
        "a readable WAV is still the whole file, not refused: {:?}",
        zone.region
    );
}

/// A looped import's region loops inside its sustain span and the voice blends the wrap: this renders the loaded zone
/// through `Voice` and measures the wrap against the wave's own RMS sample step, because "both ends near zero" cannot
/// hold at a kilohertz. The seam now lives where the player can move it, so the test reads the voice rather than bytes.
#[test]
fn a_looped_import_is_a_wave_at_its_seam() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "wave.wav", 220.0);
    let imported = import_sample(&source, &patches, RATE, launch()).expect("a tone imports");
    assert!(imported.patch.zones[0].looped(), "a held tone is looped");

    let loaded = load_patch(&patches, &imported.name, RATE).expect("the document loads");
    let zone = &loaded.patch.zones[0];
    let mut voice = Voice::sample(RATE, zone.sample.clone(), zone.root_hz, zone.region);
    voice.set_cutoff_knob(1.0);
    voice.set_env_mod_knob(0.0);
    voice.set_resonance_knob(0.0);
    voice.set_decay_knob(1.0);
    voice.note_on(zone.root_hz, false);

    let mut buf = vec![0.0f32; (RATE * 2.0) as usize];
    voice.render(&mut buf);

    let sustain = zone.region.sustain.expect("a looped import has a sustain");
    let wrap = (sustain.end - zone.region.start) as usize;
    let steady = rms_step(&buf[4_000..wrap - 2_000]);
    let around = max_step(&buf[4_000..]);
    assert!(
        around <= steady * 3.0,
        "the looped import stepped at its wrap: {around:.5} against a wave that moves {steady:.5} a sample"
    );
}

fn rms_step(samples: &[f32]) -> f32 {
    let energy: f32 = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).powi(2))
        .sum();
    (energy / samples.len().saturating_sub(1).max(1) as f32).sqrt()
}

fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_re_import_sounds_like_a_phase_16_import() {
    // Pins the numbers the phase-16 cut produced — root, the zone's level field, region start and sustain span. It does
    // not pin the loop's gain: the import stores the whole recording raw, so a loud moment outside the region changes
    // the loop's level against what phase 16's region-only normalisation gave.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let room = 2.0;
    let tone = 0.8;
    let mut samples = room_tone(room);
    samples.extend(
        (0..(RATE * tone) as usize)
            .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin()),
    );
    let source = root.path().join("roomy.wav");
    std::fs::write(&source, wav::encode(&samples, RATE)).expect("a test writes its own wav");

    let imported = import_sample(&source, &patches, RATE, launch()).expect("a tone imports");
    let zone = &imported.patch.zones[0];
    let rooted = imported.root_hz.expect("a held tone has a root");
    assert!(
        (rooted - 220.0).abs() < 2.2,
        "the root is still the tone's 220 Hz, got {rooted}"
    );
    assert_eq!(zone.root_hz, rooted);
    assert_eq!(zone.level, 1.0);

    let [start, end] = zone
        .region
        .sustain
        .map(|s| [s.start, s.end])
        .unwrap_or_default();
    assert!(
        start >= (room + 0.12) * RATE && start <= (room + 0.12) * RATE + RATE / 220.0 + 2.0,
        "the loop starts at the old cut past the attack and the room: {:.4}s",
        start / RATE
    );
    let span = (end - start) / RATE;
    assert!(
        span > 0.5 && span <= tone + 0.02,
        "the sustain span is the old loop's, about {tone}s: {span:.3}s"
    );
    assert_eq!(zone.region.start, start);
    assert_eq!(zone.region.end, end);
    assert_eq!(
        zone.region.clamped(zone.sample.len()),
        zone.region,
        "the recorded region is valid against the whole recording"
    );
}

/// The rate-change arm re-reads a **player's** patch from its folder, through the one lookup: the factory table alone would
/// leave its files decoded at the old rate, so the machine plays them at the wrong pitch and says nothing.
///
/// The arm itself, not the decoder: `a_rate_change_re_reads_a_patch_at_the_new_rate` proves two rates through `load_patch`,
/// which a re-introduced factory-only lookup in `main` would leave green.
#[test]
fn a_rate_change_re_reads_a_user_patch_through_the_one_lookup() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    import_sample(&source, &sampler, RATE, launch()).expect("an import");

    let mut rack = acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
    let index = rack
        .add(acid_app::device::DeviceKind::Sampler)
        .expect("a sampler fits");
    let state = rack.devices()[index].state.clone();
    let loaded = load_patch(&sampler, "PIANO", RATE).expect("a load");
    state.set_patch(std::sync::Arc::new(loaded.patch));
    let slow = state.patch().expect("a patch").zones[0].sample.len();

    assert_eq!(
        acid_app::sampler_patches::republish_samplers(&rack, RATE * 2.0, &patches),
        1,
        "the arm republished the player's patch"
    );
    let fast = state.patch().expect("a patch").zones[0].sample.len();
    assert!(
        (fast as f32 - 2.0 * slow as f32).abs() <= 2.0,
        "a file decoded at twice the rate is twice as long: {slow} then {fast}"
    );
}

/// A zone added to the patch that is **already playing** reaches the machine on the same frame.
///
/// `ADD A ZONE` does not rename anything: the patch keeps its name, and `fill_if_silent` settles on the name — so a frame that
/// only waits for one to resolve has nothing to do, and the player adds a zone, reads `ADDED TO PIANO - 2 ZONES, ROOTED A4,
/// ONE SHOT` and hears the one-zone patch until the next load. The import hands back a compiled patch, and landing it is a
/// publish rather than a wait.
#[test]
fn a_zone_added_to_the_playing_patch_reaches_the_machine() {
    use acid_app::device::DeviceKind;
    use acid_app::sampler_patches::{fill_if_silent, land_import};
    use acid_app::state::SharedState;
    use std::sync::Arc;

    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "piano.wav", 220.0);
    let imported = import_sample(&low, &patches, RATE, launch()).expect("an import");

    let state = SharedState::for_kind(DeviceKind::Sampler);
    land_import(&state, &imported);
    let first = state.patch().expect("the import is what plays");
    assert_eq!(first.name, "PIANO");
    assert_eq!(first.zones.len(), 1, "one file, one zone");

    // The player chooses a second file for the patch they are hearing, with the same name on both sides of it.
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    let added = add_zone(&high, &patches, "PIANO", RATE).expect("a second file");
    land_import(&state, &added);

    let patch = state.patch().expect("a patch");
    assert_eq!(
        patch.zones.len(),
        2,
        "the new zone is on the machine, not only on disk"
    );
    let mut zones = patch.zones.clone();
    zones.sort_by_key(|zone| zone.key_low);
    assert_eq!(
        zones[1].key_low,
        zones[0].key_high + 1,
        "and the map was re-laid around both roots"
    );
    assert!(
        Arc::ptr_eq(&patch, &state.patch().expect("a patch")),
        "it is the published patch the engine reads"
    );

    // The frame after it has nothing to do, which is the whole reason a wait could not have published the zone.
    let mut problems = Vec::new();
    assert!(
        !fill_if_silent(&state, RATE, &patches, &mut problems),
        "the name did not change, so the frame's publisher is settled: the publish had to be the import's"
    );
}

/// A committed fixture (phase 17): the same 220 Hz tone as a WAV, an MP3 and a FLAC. The suite never runs `ffmpeg`;
/// `tests/fixtures/README.md` records the command each file came from.
fn a_fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// The one WAV inside a patch's folder, by name, and its bytes.
fn the_wav_in(folder: &Path) -> (String, Vec<u8>) {
    let names: Vec<String> = std::fs::read_dir(folder)
        .expect("a patch's folder reads")
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.to_lowercase().ends_with(".wav"))
        .collect();
    assert_eq!(
        names.len(),
        1,
        "a patch of one file holds one wav: {names:?}"
    );
    let bytes = std::fs::read(folder.join(&names[0])).expect("the wav reads");
    (names[0].clone(), bytes)
}

#[test]
fn an_mp3_imports_as_a_wav() {
    // The door widened and nothing behind it moved: what lands in the folder is a WAV this build's own decoder reads.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(&a_fixture("tone.mp3"), &patches, RATE, launch())
        .expect("an mp3 this build reads");
    assert_eq!(imported.name, "TONE");
    let (name, bytes) = the_wav_in(&patches.join("TONE"));
    assert!(name.to_lowercase().ends_with(".wav"));
    assert!(
        bytes.starts_with(b"RIFF"),
        "an import writes a wav, whatever it read"
    );
    let samples = wav::decode(&bytes, RATE).expect("and the wav decoder reads what it wrote");
    assert!(!samples.is_empty());
    let rooted = imported.root_hz.expect("a tone has a root");
    assert!((rooted - 220.0).abs() < 2.2, "rooted at {rooted}, not 220");
}

#[test]
fn a_flac_imports_as_a_wav() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(&a_fixture("tone.flac"), &patches, RATE, launch())
        .expect("a flac this build reads");
    assert_eq!(imported.name, "TONE");
    let (_, bytes) = the_wav_in(&patches.join("TONE"));
    assert!(bytes.starts_with(b"RIFF"));
    let rooted = imported.root_hz.expect("a tone has a root");
    assert!((rooted - 220.0).abs() < 2.2, "rooted at {rooted}, not 220");
}

#[test]
fn an_ogg_imports_as_a_wav() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(&a_fixture("tone.ogg"), &patches, RATE, launch())
        .expect("an ogg this build reads");
    assert_eq!(imported.name, "TONE");
    let (_, bytes) = the_wav_in(&patches.join("TONE"));
    assert!(bytes.starts_with(b"RIFF"));
    let rooted = imported.root_hz.expect("a tone has a root");
    assert!((rooted - 220.0).abs() < 2.2, "rooted at {rooted}, not 220");
}

#[test]
fn an_m4a_imports_as_a_wav() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(&a_fixture("tone.m4a"), &patches, RATE, launch())
        .expect("an m4a this build reads");
    assert_eq!(imported.name, "TONE");
    let (_, bytes) = the_wav_in(&patches.join("TONE"));
    assert!(bytes.starts_with(b"RIFF"));
    let rooted = imported.root_hz.expect("a tone has a root");
    assert!((rooted - 220.0).abs() < 2.2, "rooted at {rooted}, not 220");
}

#[test]
fn a_compressed_file_dropped_into_a_folder_loads() {
    // A player who copies a file into a patch's folder by hand and renames it in `patch.json` should not get a silence: the
    // load path goes through the same one entry the import does, and that is the asymmetry this test exists to prevent.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(
        &a_wav_file(root.path(), "piano.wav", 220.0),
        &patches,
        RATE,
        launch(),
    )
    .expect("an import");
    let folder = patches.join(&imported.name);
    let (name, _) = the_wav_in(&folder);
    std::fs::copy(a_fixture("tone.mp3"), folder.join(&name)).expect("a hand-placed file");

    let loaded = load_patch(&patches, &imported.name, RATE).expect("the patch still loads");
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    let zone = &loaded.patch.zones[0];
    assert!(
        !zone.sample.is_empty(),
        "a compressed file in a folder is decoded, not a silent zone"
    );
    assert!(
        (zone.root_hz - 220.0).abs() < 2.2,
        "and it is the file's own root: {}",
        zone.root_hz
    );
}

/// A quiet, high-crest body: low-amplitude tone with a few tall spikes, so `MAX` has a body to lift above `STD`.
fn quiet_spiky_tone(seconds: f32) -> Vec<f32> {
    let count = (RATE * seconds) as usize;
    let mut samples: Vec<f32> = (0..count)
        .map(|at| 0.02 * (core::f32::consts::TAU * 220.0 * at as f32 / RATE).sin())
        .collect();
    let stride = count / 8;
    assert!(stride > 0, "a spiky tone is long enough to carry spikes");
    for k in 1..=8 {
        samples[k * stride - 1] = 0.5;
    }
    samples
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn import_sample_stores_raw_audio_and_reuses_identical_files() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("quiet.wav");
    std::fs::write(&source, wav::encode(&quiet_spiky_tone(0.6), RATE))
        .expect("a test writes its own wav");

    let imported = import_sample(&source, &patches, RATE, launch()).expect("an import");
    assert_eq!(imported.name, "QUIET");
    let folder = patches.join("QUIET");
    let raw_peak = imported.patch.zones[0]
        .sample
        .iter()
        .fold(0.0_f32, |worst, value| worst.max(value.abs()));
    assert!(
        (raw_peak - 0.5).abs() < 0.01,
        "the import stores the file raw, peak {raw_peak}"
    );
    assert!(
        raw_peak < normalise::CEILING,
        "the raw import is not lifted to the ceiling: {raw_peak}"
    );

    // The same external file again into the same patch folder reuses its one WAV.
    let again = add_zone(&source, &patches, "QUIET", RATE).expect("the same file again");
    assert_eq!(again.patch.zones.len(), 2);
    assert_eq!(
        saved_sources(&folder),
        vec!["quiet.wav".to_string(), "quiet.wav".to_string()],
        "identical encoded audio reuses the existing file"
    );
    assert_eq!(
        wav_names(&folder),
        vec!["quiet.wav".to_string()],
        "no copy was written"
    );

    // Different audio under the same stem takes the next free name.
    let other_dir = root.path().join("other");
    std::fs::create_dir_all(&other_dir).expect("a folder");
    let other = other_dir.join("quiet.wav");
    std::fs::write(&other, wav::encode(&quiet_spiky_tone(0.5), RATE)).expect("different audio");
    let added = add_zone(&other, &patches, "QUIET", RATE).expect("different audio lands");
    assert_eq!(added.patch.zones.len(), 3);
    assert_eq!(
        saved_sources(&folder).last().map(String::as_str),
        Some("quiet-2.wav"),
        "different audio under the same stem takes the next free name"
    );
    assert_eq!(
        wav_names(&folder),
        vec!["quiet-2.wav".to_string(), "quiet.wav".to_string()]
    );
}

#[test]
fn a_source_already_in_the_patch_folder_is_reused() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");
    let existing = a_wav_file(&folder, "existing.wav", 440.0);
    let before = wav_names(&folder);
    assert_eq!(before.len(), 2);

    let added = add_zone(&existing, &patches, "PIANO", RATE).expect("a file already in the folder");
    assert_eq!(added.patch.zones.len(), 2);
    assert_eq!(
        saved_sources(&folder).last().map(String::as_str),
        Some("existing.wav"),
        "the folder's own file is reused by name"
    );
    assert_eq!(wav_names(&folder), before, "no WAV was added");
}

#[test]
fn draft_stage_zone_stages_only_created_files() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");
    let keep = a_wav_file(&folder, "keep.wav", 330.0);
    let originals = wav_names(&folder);

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    let new = a_wav_file(root.path(), "new.wav", 440.0);
    draft_stage_zone(&mut draft, &new, RATE).expect("a new file stages");
    assert_eq!(
        draft.staged,
        vec!["new.wav".to_string()],
        "a created file is staged"
    );
    assert!(folder.join("new.wav").is_file());

    // The same bytes again reuses the file and stages nothing new.
    draft_stage_zone(&mut draft, &new, RATE).expect("the same bytes reuse");
    assert_eq!(
        draft.staged,
        vec!["new.wav".to_string()],
        "a reused file is not staged again"
    );

    // A file already in the folder is reused by its own name and never staged.
    draft_stage_zone(&mut draft, &keep, RATE).expect("a folder file reuses");
    assert_eq!(
        draft.staged,
        vec!["new.wav".to_string()],
        "a pre-existing file is never staged"
    );

    draft_discard(&draft);
    assert!(
        !folder.join("new.wav").exists(),
        "discard removes the file it created"
    );
    assert!(
        folder.join("keep.wav").is_file(),
        "discard leaves a reused pre-existing file"
    );
    assert_eq!(wav_names(&folder), originals, "only the created file went");
}

#[test]
fn draft_normalise_zone_rewrites_in_place_for_both_modes() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let quiet = root.path().join("quiet.wav");
    std::fs::write(&quiet, wav::encode(&quiet_spiky_tone(0.6), RATE))
        .expect("a test writes its own wav");
    import_sample(&quiet, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("QUIET");
    let (mut draft, _) = open_draft(&patches, "QUIET", RATE).expect("a draft opens");
    let source_name = draft.document.zones[0].source.clone();
    let path = folder.join(&source_name);
    let before_bytes = std::fs::read(&path).expect("the raw file reads");
    let before_names = wav_names(&folder);

    let standard_patch = draft_normalise_zone(&mut draft, 0, RATE, Normalise::Standard)
        .expect("Standard normalises");
    assert_eq!(
        wav_names(&folder),
        before_names,
        "normalise creates no new WAV"
    );
    let standard_bytes = std::fs::read(&path).expect("the normalised file reads");
    assert_ne!(standard_bytes, before_bytes, "the same path was rewritten");
    let standard_stored = wav::decode(&standard_bytes, RATE).expect("the rewritten WAV decodes");
    let standard_peak = acid_core::analysis::peak(&standard_stored);
    assert!(
        standard_peak <= normalise::CEILING + 1e-4
            && (standard_peak - normalise::CEILING).abs() < 0.002,
        "Standard peaks at the ceiling, got {standard_peak}"
    );
    let standard_rms = rms(&standard_stored);
    let compiled_error = standard_patch.zones[0]
        .sample
        .iter()
        .zip(standard_stored.iter())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        compiled_error < 1e-3,
        "the draft compiles the rewritten sample, lost {compiled_error}"
    );
    let original = draft_original(&draft, RATE);
    let original_rms = rms(&original.zones[0].sample);
    assert!(
        (original_rms - standard_rms).abs() < 1e-3,
        "draft_original sees the normalised sample: {original_rms} against {standard_rms}"
    );

    let max_patch =
        draft_normalise_zone(&mut draft, 0, RATE, Normalise::Max).expect("Max normalises");
    assert_eq!(wav_names(&folder), before_names, "Max creates no new WAV");
    let max_bytes = std::fs::read(&path).expect("the max file reads");
    assert_ne!(max_bytes, standard_bytes, "Max rewrites the same path");
    let max_stored = wav::decode(&max_bytes, RATE).expect("the rewritten WAV decodes");
    let max_peak = acid_core::analysis::peak(&max_stored);
    assert!(
        max_peak <= normalise::CEILING + 1e-4,
        "Max stays under the ceiling, got {max_peak}"
    );
    let max_rms = rms(&max_stored);
    assert!(
        max_rms > standard_rms + 0.05,
        "Max lifts the body: STD {standard_rms}, MAX {max_rms}"
    );
    assert!(
        (rms(&max_patch.zones[0].sample) - max_rms).abs() < 1e-3,
        "the draft compiles the Max sample"
    );

    // A silent zone is refused with Silent and leaves the patch and its file untouched.
    let silent_patches = root.path().join("silent-patches");
    let silent_folder = silent_patches.join("SILENT");
    std::fs::create_dir_all(&silent_folder).expect("a folder");
    let silent_bytes = wav::encode(&vec![0.0_f32; 480], RATE);
    std::fs::write(silent_folder.join("silent.wav"), &silent_bytes).expect("a silent wav writes");
    let document = serde_json::json!({
        "name": "SILENT",
        "zones": [{ "source": "silent.wav", "root_hz": 220.0, "level": 1.0, "looped": false }],
        "launch": Tone::LAUNCH
    });
    std::fs::write(
        silent_folder.join("patch.json"),
        serde_json::to_vec(&document).expect("json"),
    )
    .expect("the document writes");
    let (mut silent_draft, _) =
        open_draft(&silent_patches, "SILENT", RATE).expect("a silent draft opens");
    let before_document = silent_draft.document.clone();
    match draft_normalise_zone(&mut silent_draft, 0, RATE, Normalise::Standard) {
        Err(error) => assert_eq!(error, ImportError::Silent, "a silent zone is refused"),
        Ok(_) => panic!("a silent zone must not normalise"),
    }
    assert_eq!(
        silent_draft.document, before_document,
        "a silent zone leaves the patch untouched"
    );
    assert_eq!(
        std::fs::read(silent_folder.join("silent.wav")).expect("the silent wav reads"),
        silent_bytes,
        "and its file untouched"
    );
}

#[test]
fn a_long_song_lands_as_ten_seconds() {
    // `26-the-sampler.md` says a file longer than ten seconds is cut at ten, and until now a file longer than 21.8 s was
    // refused instead. A player sampling a track should be able to.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let long = root.path().join("long take.wav");
    let count = (30.0 * RATE) as usize;
    let samples: Vec<f32> = (0..count)
        .map(|at| 0.5 * (core::f32::consts::TAU * 220.0 * at as f32 / RATE).sin())
        .collect();
    std::fs::write(&long, wav::encode(&samples, RATE)).expect("a test writes its own wav");

    let imported =
        import_sample(&long, &patches, RATE, launch()).expect("a long file is cut, not refused");
    let (_, bytes) = the_wav_in(&patches.join(&imported.name));
    let kept = wav::decode(&bytes, RATE).expect("the written file reads");
    let seconds = kept.len() as f32 / RATE;
    assert!(
        (9.0..=10.5).contains(&seconds),
        "the import keeps ten seconds of a thirty-second file, and kept {seconds}"
    );
}

#[test]
fn a_file_cut_mid_copy_leaves_no_patch_behind() {
    // A file copied while it was being written: refused, and the folder it made is gone, so the next import of the same name
    // gets the name back. (Cut to 120 bytes rather than to half — this build's decoder salvages a partially readable MP3 on
    // purpose, so "half" would import the readable part, which is the behaviour Task 2 wanted. A refusal needs a file that is
    // refused.)
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let mut bytes = std::fs::read(a_fixture("tone.mp3")).expect("the fixture reads");
    bytes.truncate(120);
    let half = root.path().join("half.mp3");
    std::fs::write(&half, &bytes).expect("a cut file");

    let refused = import_sample(&half, &patches, RATE, launch());
    assert!(refused.is_err(), "a file cut mid-copy is refused");
    assert!(!patches.join("HALF").exists(), "and its folder is gone");
    assert!(
        list_patches(&patches).is_empty(),
        "and the library holds nothing"
    );
}

#[test]
fn a_file_that_is_not_audio_names_the_formats_this_build_reads() {
    // A refusal a player can act on: which formats *would* read, not which layer said no. `check.sh` pins the same words.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let notes = root.path().join("notes.txt");
    std::fs::write(&notes, b"a shopping list").expect("a file that is not audio");

    let refused =
        import_sample(&notes, &patches, RATE, launch()).expect_err("a text file is refused");
    assert_eq!(refused, ImportError::Undecodable);
    assert_eq!(
        refused.to_string(),
        "is not a WAV, MP3, FLAC, OGG or M4A file this build can read"
    );
}

#[test]
fn an_mp3_s_encoder_delay_is_trimmed() {
    // An MP3 carries about 50 ms of encoder delay at its head. The import's attack trim already removes it, so the file that
    // lands opens on the tone rather than on the encoder's silence.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let imported = import_sample(&a_fixture("tone.mp3"), &patches, RATE, launch())
        .expect("an mp3 this build reads");
    let (_, bytes) = the_wav_in(&patches.join(&imported.name));
    let samples = wav::decode(&bytes, RATE).expect("the written file reads");
    let open = &samples[..(0.010 * RATE) as usize];
    let peak = samples.iter().fold(0.0f32, |loud, one| loud.max(one.abs()));
    let opening = open.iter().fold(0.0f32, |loud, one| loud.max(one.abs()));
    assert!(
        opening > peak * 0.5,
        "the written file opens at {opening} against a peak of {peak}: the encoder's delay is still in front of the sound"
    );
}

#[test]
fn a_stem_with_a_dot_and_a_tag_still_folds_to_a_name() {
    // A file's name is its **stem**: the extension is gone by the time the import looks, and what is left is folded to what
    // the bundled font can draw — upper-case ASCII, with any run of other characters collapsed to one space. A tag, an
    // artwork or a bitrate never reaches here at all: the decoder throws metadata away rather than handing it a name.
    assert_eq!(name_from_stem("my.take"), Some("MY TAKE".to_string()));
    assert_eq!(
        name_from_stem("my-take_v2"),
        Some("MY TAKE V2".to_string()),
        "a hyphen and an underscore are not letters either"
    );
    assert_eq!(
        name_from_stem("Take... 2 (final)"),
        Some("TAKE 2 FINAL".to_string()),
        "a run of punctuation is one space, not four"
    );
    assert_eq!(
        name_from_stem("???"),
        None,
        "nothing printable names no patch"
    );
}

const PATCH_V16: &str = include_str!("fixtures/patch_v16.json");

#[test]
fn a_v16_patch_document_opens_as_the_whole_file() {
    assert!(
        PATCH_V16.contains("\"looped\": true") && !PATCH_V16.contains("\"region\""),
        "the fixture is a phase-16 document with no region field"
    );
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let folder = patches.join("V16 PATCH");
    std::fs::create_dir_all(&folder).expect("a patch folder");
    std::fs::write(folder.join("patch.json"), PATCH_V16).expect("the fixture document");
    a_wav_file(&folder, "tone.wav", 220.0);

    let loaded = load_patch(&patches, "V16 PATCH", RATE).expect("a v16 document loads");
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    assert_eq!(loaded.patch.zones.len(), 1);
    let zone = &loaded.patch.zones[0];
    let len = zone.sample.len() as f32;
    assert_eq!(
        zone.region,
        Region {
            start: 0.0,
            end: len,
            sustain: Some(Loop {
                start: 0.0,
                end: len,
            }),
        },
        "an absent region means the whole file, looped over the whole file"
    );
    assert!(zone.looped());
}

#[test]
fn a_region_round_trips_through_its_document() {
    let region = Region {
        start: 1_234.0,
        end: 48_000.0,
        sustain: Some(Loop {
            start: 4_800.0,
            end: 40_000.0,
        }),
    };
    let saved = region.to_saved(RATE);
    let json = serde_json::to_string(&saved).expect("a saved region serializes");
    assert!(
        json.contains("\"sustain\""),
        "the document spells the loop `sustain`: {json}"
    );
    let read: SavedRegion = serde_json::from_str(&json).expect("a saved region reads");
    let back = read.to_region(RATE, 48_000);
    assert!((back.start - region.start).abs() < 1.0);
    assert!((back.end - region.end).abs() < 1.0);
    let (original, round) = (
        region.sustain.expect("the original has a sustain"),
        back.sustain.expect("the round trip has a sustain"),
    );
    assert!((round.start - original.start).abs() < 1.0);
    assert!((round.end - original.end).abs() < 1.0);
}

#[test]
fn a_hand_edited_region_is_clamped_on_load() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let folder = patches.join("BROKEN REGION");
    std::fs::create_dir_all(&folder).expect("a patch folder");
    a_wav_file(&folder, "tone.wav", 220.0);
    let document = serde_json::json!({
        "name": "BROKEN REGION",
        "zones": [{
            "source": "tone.wav",
            "root_hz": 220.0,
            "level": 1.0,
            "looped": true,
            "region": {
                "start": 9.0,
                "end": 2.0,
                "sustain": { "start": 40.0, "end": 10.0 }
            }
        }],
        "launch": Tone::LAUNCH
    });
    std::fs::write(
        folder.join("patch.json"),
        serde_json::to_vec(&document).expect("json"),
    )
    .expect("a hand-edited document");

    let loaded = load_patch(&patches, "BROKEN REGION", RATE).expect("a bad region still loads");
    let zone = &loaded.patch.zones[0];
    assert_eq!(
        zone.region.clamped(zone.sample.len()),
        zone.region,
        "the loaded region holds every invariant"
    );
    assert!(zone.region.start < zone.region.end);
    if let Some(sustain) = zone.region.sustain {
        assert!(sustain.start >= 0.0 && sustain.start < sustain.end);
        assert!(sustain.end <= zone.sample.len() as f32);
    }
    let mut voice = Voice::sample(RATE, zone.sample.clone(), zone.root_hz, zone.region);
    voice.note_on(zone.root_hz, false);
    voice.render(&mut vec![0.0f32; 128]);
}

#[test]
fn a_sustain_loop_can_run_past_the_playback_end_to_the_sample_end() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "tone.wav", 220.0);
    let imported = import_sample(&source, &patches, RATE, launch()).expect("an import");
    let region = Region {
        start: 0.1 * RATE,
        end: 0.3 * RATE,
        sustain: Some(Loop {
            start: 0.3 * RATE,
            end: 0.5 * RATE,
        }),
    };
    let answered = set_region(&patches, &imported.name, 0, region, RATE).expect("the trim writes");
    let sustain = answered.zones[0]
        .region
        .sustain
        .expect("the sustain loop survives the compile");
    assert!((sustain.start - 0.3 * RATE).abs() <= 1.0);
    assert!((sustain.end - 0.5 * RATE).abs() <= 1.0);
    let loaded = load_patch(&patches, &imported.name, RATE).expect("the patch reloads");
    assert!((loaded.patch.zones[0].region.end - 0.3 * RATE).abs() <= 1.0);
    let sustain = loaded.patch.zones[0]
        .region
        .sustain
        .expect("the loop is in the document");
    assert!((sustain.start - 0.3 * RATE).abs() <= 1.0);
    assert!((sustain.end - 0.5 * RATE).abs() <= 1.0);
}

#[test]
fn a_region_in_seconds_lands_on_the_same_samples() {
    let region = SavedRegion {
        start: 0.5,
        end: 2.0,
        sustain: Some(SavedLoop {
            start: 0.75,
            end: 1.5,
        }),
    };
    let at_48k = region.to_region(48_000.0, 200_000);
    let at_44k = region.to_region(44_100.0, 200_000);
    assert_eq!(at_48k.start, 24_000.0);
    assert_eq!(at_48k.end, 96_000.0);
    assert_eq!(at_44k.start, 22_050.0);
    assert_eq!(at_44k.end, 88_200.0);
    let (s48, s44) = (
        at_48k.sustain.expect("sustain"),
        at_44k.sustain.expect("sustain"),
    );
    assert_eq!(s48.start, 36_000.0);
    assert_eq!(s44.start, 33_075.0);
    assert_eq!(s48.end, 72_000.0);
    assert_eq!(s44.end, 66_150.0);
}

#[test]
fn set_region_writes_the_document_and_answers_the_patch() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    let region = Region {
        start: 0.1 * RATE,
        end: 0.5 * RATE,
        sustain: Some(Loop {
            start: 0.2 * RATE,
            end: 0.4 * RATE,
        }),
    };
    let answered = set_region(&patches, "PIANO", 0, region, RATE).expect("a trim is written");
    assert_eq!(answered.zones.len(), 1);
    assert_eq!(answered.zones[0].region, region);

    let folder = patches.join("PIANO");
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    let saved = document.zones[0]
        .region
        .expect("the document carries the new region");
    assert!(
        (saved.start * RATE - region.start).abs() < 1.0
            && (saved.end * RATE - region.end).abs() < 1.0,
        "the document changed to the new region: {saved:?}"
    );
    let loaded = load_patch(&patches, "PIANO", RATE).expect("the document loads");
    assert_eq!(loaded.patch.zones[0].region, region);
    assert_eq!(
        answered.zones[0].sample.len(),
        loaded.patch.zones[0].sample.len(),
        "the answered patch carries the same sample"
    );
}

#[test]
fn a_rate_change_keeps_the_region_and_the_pitch() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    let at_48k = load_patch(&patches, "PIANO", RATE).expect("a load");
    let at_96k = load_patch(&patches, "PIANO", RATE * 2.0).expect("a load at twice the rate");
    let zone_48 = &at_48k.patch.zones[0];
    let zone_96 = &at_96k.patch.zones[0];
    assert!(
        (zone_48.root_hz - zone_96.root_hz).abs() < f32::EPSILON,
        "the root is the document's at both rates"
    );
    let (r48, r96) = (zone_48.region, zone_96.region);
    assert!(
        (r48.start / RATE - r96.start / (RATE * 2.0)).abs() < 1.0 / RATE
            && (r48.end / RATE - r96.end / (RATE * 2.0)).abs() < 1.0 / RATE,
        "the region's seconds are the same at both rates: {r48:?} and {r96:?}"
    );
    if let (Some(s48), Some(s96)) = (r48.sustain, r96.sustain) {
        assert!((s48.start / RATE - s96.start / (RATE * 2.0)).abs() < 1.0 / RATE);
        assert!((s48.end / RATE - s96.end / (RATE * 2.0)).abs() < 1.0 / RATE);
    } else {
        panic!("a held tone keeps its sustain at both rates");
    }
    assert_seam_is_wave(zone_48, RATE);
    assert_seam_is_wave(zone_96, RATE * 2.0);
}

fn assert_seam_is_wave(zone: &acid_core::sampler::Zone, rate: f32) {
    let mut voice = Voice::sample(rate, zone.sample.clone(), zone.root_hz, zone.region);
    voice.set_cutoff_knob(1.0);
    voice.set_env_mod_knob(0.0);
    voice.set_resonance_knob(0.0);
    voice.set_decay_knob(1.0);
    voice.note_on(zone.root_hz, false);
    let mut buf = vec![0.0f32; (rate * 2.0) as usize];
    voice.render(&mut buf);
    let sustain = zone.region.sustain.expect("a looped zone");
    let wrap = (sustain.end - zone.region.start) as usize;
    let steady = rms_step(&buf[4_000..wrap - 2_000]);
    let around = max_step(&buf[4_000..]);
    assert!(
        around <= steady * 3.0,
        "the seam at {rate} Hz stepped: {around:.5} against a wave that moves {steady:.5} a sample"
    );
}

#[test]
fn reset_region_matches_the_import_for_a_capped_long_recording() {
    // A recording longer than ten seconds that is loud at the cap and silent by its real end: the stored WAV is the capped
    // file, and RESET recomputes from it, so the import must have cut its region from that same capped recording.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("long-take.wav");
    let samples: Vec<f32> = (0..(RATE * 15.0) as usize)
        .map(|i| {
            if (i as f32) < RATE * 10.2 {
                0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin()
            } else {
                0.0
            }
        })
        .collect();
    std::fs::write(&source, wav::encode(&samples, RATE)).expect("a test writes its own wav");
    let imported = import_sample(&source, &patches, RATE, launch()).expect("a long file imports");
    let zone = &imported.patch.zones[0];
    assert_eq!(zone.sample.len(), (RATE * 10.0) as usize);
    let recomputed = acid_app::patch_library::imported_region(&zone.sample, RATE, zone.root_hz);
    assert_eq!(
        recomputed, zone.region,
        "RESET recomputes the region the import recorded, even past the ten-second cap"
    );
}

#[test]
fn an_override_round_trips_through_the_document() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");

    let answered = set_zone_range(&patches, "LOW", 0, RangeEdge::High, Some(60), RATE)
        .expect("an override writes");
    assert_eq!(answered.zones[0].key_high, 60);
    assert_eq!(answered.zones[1].key_low, 61);
    assert_eq!(answered.zones[1].key_high, 127);

    let folder = patches.join("LOW");
    let document: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(
        document["zones"][0]
            .get("key_high")
            .and_then(|key| key.as_u64()),
        Some(60),
        "zone 0 carries the override: {document}"
    );
    assert!(
        document["zones"][1].get("key_high").is_none(),
        "an auto zone omits the field: {document}"
    );
    let loaded = load_patch(&patches, "LOW", RATE).expect("the document loads");
    assert_eq!(loaded.patch.zones[0].key_high, 60);
    assert_eq!(loaded.patch.zones[1].key_low, 61);
}

#[test]
fn a_hand_edited_override_is_clamped_on_load() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let folder = patches.join("CROSSED");
    std::fs::create_dir_all(&folder).expect("a patch folder");
    a_wav_file(&folder, "low.wav", 220.0);
    a_wav_file(&folder, "high.wav", 880.0);
    let document = serde_json::json!({
        "name": "CROSSED",
        "zones": [
            { "source": "low.wav", "root_hz": 220.0, "level": 1.0, "looped": false, "key_high": 127 },
            { "source": "high.wav", "root_hz": 880.0, "level": 1.0, "looped": false, "key_high": 0 }
        ],
        "launch": Tone::LAUNCH
    });
    std::fs::write(
        folder.join("patch.json"),
        serde_json::to_vec(&document).expect("json"),
    )
    .expect("a hand-edited document");

    let loaded = load_patch(&patches, "CROSSED", RATE).expect("a crossing override still loads");
    let zones = &loaded.patch.zones;
    assert_eq!(zones.len(), 2);
    assert_eq!(zones[0].key_low, 0);
    assert_eq!(zones[1].key_high, 127);
    assert_eq!(
        zones[1].key_low,
        zones[0].key_high + 1,
        "no gap and no overlap: {:?}",
        zones
            .iter()
            .map(|zone| (zone.key_low, zone.key_high))
            .collect::<Vec<_>>()
    );
    for zone in zones {
        assert!(zone.key_low <= zone.key_high, "every zone keeps one key");
    }
    let mut voice = Voice::sample(
        RATE,
        zones[0].sample.clone(),
        zones[0].root_hz,
        zones[0].region,
    );
    voice.note_on(zones[0].root_hz, false);
    voice.render(&mut vec![0.0f32; 128]);
}

#[test]
fn set_zone_range_writes_the_document_and_answers_the_patch() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");
    let auto = load_patch(&patches, "LOW", RATE).expect("the auto map");
    let auto_split = auto.patch.zones[0].key_high;
    assert_eq!(auto.patch.zones[1].key_low, auto_split + 1);

    let moved =
        set_zone_range(&patches, "LOW", 0, RangeEdge::High, Some(60), RATE).expect("high override");
    assert_eq!((moved.zones[0].key_low, moved.zones[0].key_high), (0, 60));
    assert_eq!((moved.zones[1].key_low, moved.zones[1].key_high), (61, 127));

    // Low on the second zone writes the previous pitch slot's high, clamped to keep the lower zone's root key.
    let low_moved =
        set_zone_range(&patches, "LOW", 1, RangeEdge::Low, Some(50), RATE).expect("low override");
    assert_eq!(low_moved.zones[0].key_high, 57);
    assert_eq!(low_moved.zones[1].key_low, 58);

    // AUTO on the high edge clears that edge back to the geometric split.
    let high_auto =
        set_zone_range(&patches, "LOW", 0, RangeEdge::High, None, RATE).expect("high auto");
    assert_eq!(high_auto.zones[0].key_high, auto_split);
    assert_eq!(high_auto.zones[1].key_low, auto_split + 1);

    // AUTO on the low edge clears the previous slot's override.
    set_zone_range(&patches, "LOW", 0, RangeEdge::High, Some(60), RATE).expect("high override");
    let low_auto = set_zone_range(&patches, "LOW", 0, RangeEdge::Low, None, RATE)
        .expect("low auto does nothing on the first slot");
    assert_eq!(low_auto.zones[0].key_high, 60, "first low is fixed");
    let cleared = set_zone_range(&patches, "LOW", 1, RangeEdge::Low, None, RATE)
        .expect("low auto on the second slot");
    assert_eq!(
        cleared.zones[0].key_high, auto_split,
        "AUTO Low on zone 1 clears the previous slot's override"
    );
}

#[test]
fn auto_clears_only_the_selected_edge() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "tone.wav", 55.0);
    let mid = a_wav_file(root.path(), "mid.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&mid, &patches, "TONE", RATE).expect("a second file");
    add_zone(&high, &patches, "TONE", RATE).expect("a third file");
    let auto = load_patch(&patches, "TONE", RATE).expect("the auto map");
    assert_eq!(auto.patch.zones.len(), 3);

    set_zone_range(&patches, "TONE", 0, RangeEdge::High, Some(40), RATE).expect("slot 0 high");
    set_zone_range(&patches, "TONE", 1, RangeEdge::High, Some(60), RATE).expect("slot 1 high");
    let both = load_patch(&patches, "TONE", RATE).expect("both overrides load");
    assert_eq!(both.patch.zones[0].key_high, 40);
    assert_eq!(both.patch.zones[1].key_high, 60);
    assert_eq!(both.patch.zones[2].key_low, 61);

    // AUTO Low on zone 1 clears slot 0's override only; slot 1's stays.
    let cleared =
        set_zone_range(&patches, "TONE", 1, RangeEdge::Low, None, RATE).expect("auto low");
    assert_eq!(
        cleared.zones[0].key_high, auto.patch.zones[0].key_high,
        "slot 0 is back on the geometric split"
    );
    assert_eq!(cleared.zones[1].key_high, 60, "slot 1 keeps its override");
    assert_eq!(cleared.zones[2].key_low, 61);
}

#[test]
fn a_duplicate_root_slot_stores_one_override() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let first = a_wav_file(root.path(), "dup.wav", 440.0);
    let second = a_wav_file(root.path(), "dup2.wav", 440.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&first, &patches, RATE, launch()).expect("a first import");
    add_zone(&second, &patches, "DUP", RATE).expect("the same root again");
    add_zone(&high, &patches, "DUP", RATE).expect("a higher root");

    let answered = set_zone_range(&patches, "DUP", 1, RangeEdge::High, Some(60), RATE)
        .expect("editing the second duplicate moves the slot");
    assert_eq!(
        (answered.zones[0].key_low, answered.zones[0].key_high),
        (0, 69),
        "the override clamps to keep the shared root key"
    );
    assert_eq!(
        (answered.zones[1].key_low, answered.zones[1].key_high),
        (0, 69),
        "a duplicate root shares the one range"
    );
    assert_eq!(
        (answered.zones[2].key_low, answered.zones[2].key_high),
        (70, 127)
    );

    let document: serde_json::Value = serde_json::from_slice(
        &std::fs::read(patches.join("DUP").join("patch.json")).expect("doc"),
    )
    .expect("json");
    assert_eq!(
        document["zones"][0]
            .get("key_high")
            .and_then(|key| key.as_u64()),
        Some(60),
        "the slot's first zone carries the requested override: {document}"
    );
    assert!(document["zones"][1].get("key_high").is_none());
    assert!(document["zones"][2].get("key_high").is_none());
}

#[test]
fn set_zone_root_and_level_round_trip_through_the_document() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");
    let before = load_patch(&patches, "LOW", RATE).expect("the auto map");
    let auto_split = before.patch.zones[0].key_high;

    let rooted = set_zone_root(&patches, "LOW", 0, 330.0, RATE).expect("a root edit");
    assert!((rooted.zones[0].root_hz - 330.0).abs() < 0.01);
    assert_ne!(
        rooted.zones[0].key_high, auto_split,
        "a root edit re-lays an auto map"
    );
    let document: serde_json::Value = serde_json::from_slice(
        &std::fs::read(patches.join("LOW").join("patch.json")).expect("the document"),
    )
    .expect("json");
    assert!(
        (document["zones"][0]["root_hz"].as_f64().expect("a number") - 330.0).abs() < 0.01,
        "the document holds the new root: {document}"
    );

    let levelled = set_zone_level(&patches, "LOW", 0, 0.6, RATE).expect("a level edit");
    assert!((levelled.zones[0].level - 0.6).abs() < 1e-6);
    let loaded = load_patch(&patches, "LOW", RATE).expect("reload");
    assert!((loaded.patch.zones[0].level - 0.6).abs() < 1e-6);
    assert!((loaded.patch.zones[0].root_hz - 330.0).abs() < 0.01);

    let topped = set_zone_level(&patches, "LOW", 0, 5.0, RATE).expect("a level above unity clamps");
    assert_eq!(topped.zones[0].level, 1.0);
    let floored = set_zone_level(&patches, "LOW", 0, -2.0, RATE).expect("a negative level clamps");
    assert_eq!(floored.zones[0].level, 0.0);

    for bad in [f32::NAN, f32::INFINITY, 0.0, -5.0] {
        assert_eq!(
            set_zone_root(&patches, "LOW", 0, bad, RATE).unwrap_err(),
            ImportError::BadName,
            "a root must be finite and positive, got {bad}"
        );
    }

    // A root edit keeps the override the slot carries.
    set_zone_range(&patches, "LOW", 0, RangeEdge::High, Some(60), RATE).expect("an override");
    let rooted_again =
        set_zone_root(&patches, "LOW", 0, 440.0, RATE).expect("a root edit with an override");
    assert_eq!(
        rooted_again.zones[0].key_high, 69,
        "the override is stored and clamps to the new root key"
    );
    assert_eq!(rooted_again.zones[1].key_low, 70);
}

fn wav_files(folder: &Path) -> Vec<std::path::PathBuf> {
    let mut found: Vec<_> = std::fs::read_dir(folder)
        .expect("the folder reads")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .collect();
    found.sort();
    found
}

#[test]
fn remove_zone_drops_the_entry_leaves_the_wav_and_compiles_the_rest() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");
    let folder = patches.join("LOW");
    let wavs = wav_files(&folder);
    assert_eq!(wavs.len(), 2);

    let answered = remove_zone(&patches, "LOW", 0, RATE).expect("remove the first zone");
    assert_eq!(answered.zones.len(), 1);
    assert!(
        !answered.zones[0].sample.is_empty(),
        "the remaining zone still compiles with its sample"
    );
    assert!((answered.zones[0].root_hz - 880.0).abs() < 20.0);
    assert_eq!(
        (answered.zones[0].key_low, answered.zones[0].key_high),
        (0, 127)
    );
    assert_eq!(
        wav_files(&folder),
        wavs,
        "the document entry goes and every WAV stays"
    );
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.zones.len(), 1);
    assert_eq!(document.zones[0].source, "high.wav");

    let empty = remove_zone(&patches, "LOW", 0, RATE).expect("the last zone can go");
    assert!(empty.zones.is_empty(), "a zero-zone patch is silent");
    assert_eq!(list_patches(&patches), vec!["LOW".to_string()]);
    assert_eq!(
        wav_files(&folder),
        wavs,
        "even the last removal keeps the WAV"
    );
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert!(document.zones.is_empty());
}

#[test]
fn remove_zone_refuses_a_zone_that_is_not_there() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "low.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    let document_path = patches.join("LOW").join("patch.json");
    let before = std::fs::read(&document_path).expect("the document");
    assert_eq!(
        remove_zone(&patches, "LOW", 1, RATE).unwrap_err(),
        ImportError::Missing
    );
    assert_eq!(
        std::fs::read(&document_path).expect("the document"),
        before,
        "a refused removal leaves the document untouched"
    );
}

fn wav_names(folder: &Path) -> Vec<String> {
    wav_files(folder)
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// The source file names of every zone in a patch folder's document, in document order.
fn saved_sources(folder: &Path) -> Vec<String> {
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    document.zones.into_iter().map(|zone| zone.source).collect()
}

#[test]
fn rename_moves_the_folder_and_keeps_the_document_agreeing() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    let wavs = wav_names(&patches.join("PIANO"));
    assert_eq!(wavs.len(), 1);

    let renamed = rename_patch(&patches, "PIANO", "Electric Piano", RATE).expect("a rename lands");
    assert_eq!(renamed.name, "ELECTRIC PIANO");
    assert_eq!(renamed.patch.name, "ELECTRIC PIANO");
    assert_eq!(renamed.patch.zones.len(), 1);
    assert!(
        !renamed.patch.zones[0].sample.is_empty(),
        "the renamed patch still carries its sample"
    );
    assert!(!patches.join("PIANO").exists(), "the old folder moved away");
    let folder = patches.join("ELECTRIC PIANO");
    assert!(folder.join("patch.json").is_file());
    assert_eq!(wav_names(&folder), wavs, "the WAV moved with the folder");
    assert_eq!(list_patches(&patches), vec!["ELECTRIC PIANO".to_string()]);
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.name, "ELECTRIC PIANO");
    let loaded = load_patch(&patches, "ELECTRIC PIANO", RATE).expect("the renamed patch loads");
    assert_eq!(loaded.patch.name, "ELECTRIC PIANO");
    assert!(!loaded.patch.zones[0].sample.is_empty());
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
}

#[test]
fn rename_a_taken_name_lands_beside_with_the_suffix() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    let other = a_wav_file(root.path(), "other.wav", 880.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    import_sample(&other, &patches, RATE, launch()).expect("a second import");

    let renamed = rename_patch(&patches, "PIANO", "other", RATE).expect("a taken name lands");
    assert_eq!(renamed.name, "OTHER (2)");
    assert_eq!(renamed.patch.name, "OTHER (2)");
    assert!(!patches.join("PIANO").exists());
    assert!(patches.join("OTHER").join("patch.json").is_file());
    let folder = patches.join("OTHER (2)");
    assert!(folder.join("patch.json").is_file());
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.name, "OTHER (2)");
    assert_eq!(
        list_patches(&patches),
        vec!["OTHER".to_string(), "OTHER (2)".to_string()]
    );
}

#[test]
fn rename_refuses_a_factory_or_invalid_name() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");
    for typed in ["SAMPLER INIT", "sampler init", "???", "   ", "!!"] {
        assert_eq!(
            rename_patch(&patches, "PIANO", typed, RATE).unwrap_err(),
            ImportError::BadName,
            "rename to {typed:?} must be refused"
        );
        assert!(
            patches.join("PIANO").join("patch.json").is_file(),
            "a refused rename leaves the old folder untouched"
        );
    }
    assert_eq!(list_patches(&patches), vec!["PIANO".to_string()]);
    assert_eq!(
        rename_patch(&patches, "SAMPLER INIT", "MY PATCH", RATE).unwrap_err(),
        ImportError::BadName,
        "a factory patch cannot be renamed"
    );
}

#[test]
fn renaming_to_the_same_folded_name_is_a_no_op() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("an import");

    let renamed = rename_patch(&patches, "PIANO", "piano", RATE).expect("a case fold is a no-op");
    assert_eq!(renamed.name, "PIANO");
    assert_eq!(renamed.patch.name, "PIANO");
    assert!(
        !patches.join("PIANO (2)").exists(),
        "a no-op never suffixes a second folder"
    );
    assert!(patches.join("PIANO").join("patch.json").is_file());
    let document: SavedPatch = serde_json::from_slice(
        &std::fs::read(patches.join("PIANO").join("patch.json")).expect("the document"),
    )
    .expect("json");
    assert_eq!(document.name, "PIANO");
    assert_eq!(list_patches(&patches), vec!["PIANO".to_string()]);
}

/// A draft holds every edit until it is saved: the compiled patch it answers reflects the edit, `draft_patch` agrees,
/// `dirty` is set, and the document on disk is byte for byte what it was.
#[test]
fn a_draft_edit_changes_the_preview_and_not_the_document() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let low = a_wav_file(root.path(), "low.wav", 220.0);
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&low, &patches, RATE, launch()).expect("a first import");
    add_zone(&high, &patches, "LOW", RATE).expect("a second file");
    let folder = patches.join("LOW");
    let before = std::fs::read(folder.join("patch.json")).expect("the document");

    let (mut draft, original) = open_draft(&patches, "LOW", RATE).expect("a draft opens");
    assert!(!draft.dirty, "a fresh draft is clean");
    assert_eq!(draft.name, "LOW");
    assert_eq!(draft.document.zones.len(), 2);
    assert_eq!(original.zones.len(), 2);

    let rooted = draft_set_zone_root(&mut draft, 0, 440.0, RATE).expect("a root move");
    assert!((rooted.zones[0].root_hz - 440.0).abs() < 1e-3);
    assert!(draft.dirty, "a root edit marks the draft dirty");
    assert!((draft_patch(&draft, RATE).zones[0].root_hz - 440.0).abs() < 1e-3);

    let leveled = draft_set_zone_level(&mut draft, 0, 0.5, RATE).expect("a level move");
    assert!((leveled.zones[0].level - 0.5).abs() < 1e-6);
    assert!((draft_patch(&draft, RATE).zones[0].level - 0.5).abs() < 1e-6);

    let ranged =
        draft_set_zone_range(&mut draft, 0, RangeEdge::High, Some(60), RATE).expect("a range move");
    assert_eq!(ranged.zones[0].key_high, 69);
    assert_eq!(draft.document.zones[0].key_high, Some(60));
    assert_eq!(draft_patch(&draft, RATE).zones[0].key_high, 69);

    let region = Region {
        start: 100.0,
        end: 2_000.0,
        sustain: Some(Loop {
            start: 100.0,
            end: 2_000.0,
        }),
    };
    let trimmed = draft_set_region(&mut draft, 0, region, RATE).expect("a region move");
    let expected = region.clamped(trimmed.zones[0].sample.len());
    let got = trimmed.zones[0].region;
    assert!(
        (got.start - expected.start).abs() < 0.05,
        "the draft region starts where the clamped region does"
    );
    assert!(
        (got.end - expected.end).abs() < 0.05,
        "and ends where it does"
    );
    assert!(got.sustain.is_some(), "the sustain loop is carried");
    let preview = draft_patch(&draft, RATE);
    assert!((preview.zones[0].region.start - got.start).abs() < 0.05);
    assert!((preview.zones[0].region.end - got.end).abs() < 0.05);

    let removed = draft_remove_zone(&mut draft, 1, RATE).expect("a zone removal");
    assert_eq!(removed.zones.len(), 1);
    assert_eq!(draft.document.zones.len(), 1);
    assert_eq!(draft_patch(&draft, RATE).zones.len(), 1);

    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "no draft edit writes patch.json"
    );
}

/// Detection measures the zone's playback region, folds a hit into the draft and the compiled preview, and writes
/// nothing to disk.
#[test]
fn a_draft_detect_measures_the_region_and_updates_the_preview() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let two = a_two_tone_wav(root.path(), "two.wav");
    let high = a_wav_file(root.path(), "high.wav", 880.0);
    import_sample(&two, &patches, RATE, launch()).expect("the two-tone file imports");
    add_zone(&high, &patches, "TWO", RATE).expect("a second zone");

    // Root the first zone wrongly and trim it to the half where 440 sounds.
    set_zone_root(&patches, "TWO", 0, 110.0, RATE).expect("a wrong root");
    let half = RATE * 0.4;
    let region = Region {
        start: half,
        end: half * 2.0,
        sustain: None,
    };
    set_region(&patches, "TWO", 0, region, RATE).expect("a trimmed region");

    let folder = patches.join("TWO");
    let before = std::fs::read(folder.join("patch.json")).expect("the document");
    let (mut draft, original) = open_draft(&patches, "TWO", RATE).expect("a draft opens");
    assert!(!draft.dirty, "a fresh draft is clean");
    assert!((draft.document.zones[0].root_hz - 110.0).abs() < 1e-3);
    let boundary_before = original.zones[0].key_high;

    let detected = draft_detect_zone_root(&mut draft, 0, RATE).expect("a detection");
    let hz = detected.root_hz.expect("the second half sounds 440");
    assert!((hz - 440.0).abs() < hz * 0.01, "detected {hz}, not 440");
    assert!(draft.dirty, "a detected root marks the draft dirty");
    assert!((draft.document.zones[0].root_hz - hz).abs() < 1e-3);
    assert!((detected.patch.zones[0].root_hz - hz).abs() < 1e-3);

    let preview = draft_patch(&draft, RATE);
    for (index, zone) in detected.patch.zones.iter().enumerate() {
        assert_eq!(
            zone.key_low, preview.zones[index].key_low,
            "zone {index} low range"
        );
        assert_eq!(
            zone.key_high, preview.zones[index].key_high,
            "zone {index} high range"
        );
    }
    assert_eq!(
        detected.patch.zones[1].key_low,
        detected.patch.zones[0].key_high + 1,
        "the map stays gapless after the root moved"
    );
    assert_ne!(
        detected.patch.zones[0].key_high, boundary_before,
        "the boundary moved with the new root"
    );
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "detection writes no patch.json"
    );
}

/// A region with no pitch leaves the draft's root, dirty flag and compiled preview untouched.
#[test]
fn a_draft_detect_with_no_pitch_leaves_the_root_and_dirty_flag_alone() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let tone = a_wav_file(root.path(), "tone.wav", 220.0);
    import_sample(&tone, &patches, RATE, launch()).expect("a tone imports");
    set_zone_root(&patches, "TONE", 0, 110.0, RATE).expect("a wrong root");
    let region = Region {
        start: 0.0,
        end: 3_000.0,
        sustain: None,
    };
    set_region(&patches, "TONE", 0, region, RATE).expect("a short region");

    let folder = patches.join("TONE");
    let before = std::fs::read(folder.join("patch.json")).expect("the document");
    let (mut draft, _) = open_draft(&patches, "TONE", RATE).expect("a draft opens");
    let detected = draft_detect_zone_root(&mut draft, 0, RATE).expect("a detection");
    assert_eq!(detected.root_hz, None, "a short region has no pitch");
    assert!(!draft.dirty, "no pitch leaves the draft clean");
    assert!((draft.document.zones[0].root_hz - 110.0).abs() < 1e-3);
    assert!((detected.patch.zones[0].root_hz - 110.0).abs() < 1e-3);
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "a no-pitch detection writes no patch.json"
    );
}

/// Detection of a zone that is not in the draft is an error, and the notice owns the hit and miss wording.
#[test]
fn a_draft_detect_refuses_a_missing_zone_and_the_notice_names_the_result() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let tone = a_wav_file(root.path(), "tone.wav", 220.0);
    import_sample(&tone, &patches, RATE, launch()).expect("a tone imports");
    let (mut draft, _) = open_draft(&patches, "TONE", RATE).expect("a draft opens");
    assert_eq!(
        draft_detect_zone_root(&mut draft, 1, RATE).unwrap_err(),
        ImportError::Missing
    );
    assert!(!draft.dirty, "a refused detection leaves the draft clean");

    assert_eq!(
        detect_notice(0, Some(220.0)),
        "detected ZONE 1 root A3 220 Hz"
    );
    assert_eq!(
        detect_notice(1, None),
        "no pitch found in ZONE 2; root unchanged"
    );
    assert_eq!(
        detect_notice(2, Some(440.0)),
        "detected ZONE 3 root A4 440 Hz"
    );
}

/// A rename folds and resolves its collision provisionally, but the folder and the document on disk wait for SAVE.
#[test]
fn a_draft_rename_waits_for_save() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    let other = a_wav_file(root.path(), "other.wav", 880.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    import_sample(&other, &patches, RATE, launch()).expect("a second import");
    let folder = patches.join("PIANO");
    let before = std::fs::read(folder.join("patch.json")).expect("the document");

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    assert_eq!(
        draft_rename(&mut draft, &patches, "Electric Piano").expect("a rename folds"),
        "ELECTRIC PIANO"
    );
    assert_eq!(draft.document.name, "ELECTRIC PIANO");
    assert_eq!(
        draft.name, "PIANO",
        "the folder identity is still the old name"
    );
    assert!(draft.dirty);
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "a draft rename leaves patch.json untouched"
    );
    assert!(
        !patches.join("ELECTRIC PIANO").exists(),
        "the folder has not moved yet"
    );

    assert_eq!(
        draft_rename(&mut draft, &patches, "other").expect("a collision resolves"),
        "OTHER (2)"
    );
    assert_eq!(draft.document.name, "OTHER (2)");
    assert!(
        !patches.join("OTHER (2)").exists(),
        "the collision suffix is provisional too"
    );
    assert!(
        patches.join("OTHER").join("patch.json").is_file(),
        "the patch already called OTHER is untouched"
    );

    for bad in ["???", "   ", "SAMPLER INIT", "sampler init"] {
        assert_eq!(
            draft_rename(&mut draft, &patches, bad).unwrap_err(),
            ImportError::BadName,
            "rename to {bad:?} must be refused"
        );
        assert_eq!(
            draft.document.name, "OTHER (2)",
            "a refused rename leaves the draft's name alone"
        );
    }
}

/// ADD A ZONE stages its WAV in the folder and leaves the document alone; discarding removes only that staged file.
#[test]
fn a_staged_zone_writes_a_wav_and_cancel_removes_it() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");
    let before = std::fs::read(folder.join("patch.json")).expect("the document");
    let originals = wav_names(&folder);

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    let extra = a_wav_file(root.path(), "extra.wav", 440.0);
    let added = draft_stage_zone(&mut draft, &extra, RATE).expect("a staged zone lands");
    assert_eq!(added.name, "PIANO");
    assert_eq!(added.patch.zones.len(), 2);
    assert!(added.root_hz.is_some());
    assert_eq!(draft.document.zones.len(), 2);
    assert_eq!(draft.staged, vec!["extra.wav".to_string()]);
    assert!(draft.dirty);
    assert!(
        folder.join("extra.wav").is_file(),
        "the WAV is written into the patch folder"
    );
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "staging a zone writes no document"
    );
    assert_eq!(draft_patch(&draft, RATE).zones.len(), 2);

    draft_discard(&draft);
    assert!(
        !folder.join("extra.wav").exists(),
        "discard removes the staged WAV"
    );
    assert_eq!(
        wav_names(&folder),
        originals,
        "the original WAVs are untouched"
    );
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "discard leaves the document as it was opened"
    );

    // Even if a saved WAV's name somehow sat in the staged list, discard never deletes a file the saved patch uses.
    let mut tampered = draft;
    tampered.staged.push(originals[0].clone());
    draft_discard(&tampered);
    assert!(
        folder.join(&originals[0]).is_file(),
        "a WAV the saved patch references is never removed by discard"
    );
}

/// SAVE is the one write: the document lands once, the draft turns clean, the staged WAV stays, and a second edit can be
/// saved again.
#[test]
fn saving_a_draft_writes_once_and_stays_clean() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    draft_set_zone_level(&mut draft, 0, 0.25, RATE).expect("a level move");
    let extra = a_wav_file(root.path(), "extra.wav", 440.0);
    draft_stage_zone(&mut draft, &extra, RATE).expect("a staged zone lands");
    assert!(draft.dirty);

    let saved: SavedDraft = save_draft(&mut draft, &patches, RATE).expect("the draft saves");
    assert_eq!(saved.old, "PIANO");
    assert_eq!(saved.name, "PIANO");
    assert_eq!(saved.patch.name, "PIANO");
    assert_eq!(saved.patch.zones.len(), 2);
    assert!(!draft.dirty, "a save leaves the card clean");
    assert_eq!(
        draft.saved, draft.document,
        "the saved copy is the document"
    );
    assert!(
        draft.staged.is_empty(),
        "the staged list is cleared once the WAV is kept"
    );
    assert!(
        folder.join("extra.wav").is_file(),
        "a staged WAV survives the save that keeps it"
    );
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.zones.len(), 2);
    assert!((document.zones[0].level - 0.25).abs() < 1e-6);

    draft_set_zone_level(&mut draft, 0, 0.75, RATE).expect("a second edit");
    assert!(draft.dirty, "a second edit marks the draft dirty again");
    let second = save_draft(&mut draft, &patches, RATE).expect("the second save");
    assert_eq!(second.old, "PIANO");
    assert_eq!(second.name, "PIANO");
    assert!((second.patch.zones[0].level - 0.75).abs() < 1e-6);
    assert!(!draft.dirty);
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert!((document.zones[0].level - 0.75).abs() < 1e-6);
}

/// A renamed draft moves its folder on SAVE with its document and WAVs together, and a colliding name lands at `(2)`.
#[test]
fn saving_a_renamed_draft_moves_the_folder() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    let other = a_wav_file(root.path(), "other.wav", 880.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    import_sample(&other, &patches, RATE, launch()).expect("a second import");

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    draft_rename(&mut draft, &patches, "Electric Piano").expect("a rename folds");
    let saved = save_draft(&mut draft, &patches, RATE).expect("the rename saves");
    assert_eq!(saved.old, "PIANO");
    assert_eq!(saved.name, "ELECTRIC PIANO");
    assert_eq!(saved.patch.name, "ELECTRIC PIANO");
    assert_eq!(draft.name, "ELECTRIC PIANO");
    assert_eq!(draft.folder, patches.join("ELECTRIC PIANO"));
    assert!(!draft.dirty);
    assert!(!patches.join("PIANO").exists(), "the old folder moved away");
    let folder = patches.join("ELECTRIC PIANO");
    assert!(folder.join("patch.json").is_file());
    assert!(folder.join("piano.wav").is_file(), "the WAV moved too");
    let document: SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.name, "ELECTRIC PIANO");
    let loaded = load_patch(&patches, "ELECTRIC PIANO", RATE).expect("the moved patch loads");
    assert_eq!(loaded.patch.name, "ELECTRIC PIANO");
    assert!(!loaded.patch.zones[0].sample.is_empty());
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);

    // A second draft whose rename collides with the one that just landed gets the `(2)` suffix on save.
    let (mut second, _) = open_draft(&patches, "OTHER", RATE).expect("a second draft opens");
    assert_eq!(
        draft_rename(&mut second, &patches, "Electric Piano").expect("a collision folds"),
        "ELECTRIC PIANO (2)"
    );
    let collided = save_draft(&mut second, &patches, RATE).expect("the colliding rename saves");
    assert_eq!(collided.old, "OTHER");
    assert_eq!(collided.name, "ELECTRIC PIANO (2)");
    assert_eq!(collided.patch.name, "ELECTRIC PIANO (2)");
    assert!(!patches.join("OTHER").exists());
    assert!(
        patches
            .join("ELECTRIC PIANO (2)")
            .join("patch.json")
            .is_file()
    );
    assert!(patches.join("ELECTRIC PIANO").join("patch.json").is_file());
}

/// A write that fails after the folder moved restores the folder and leaves the draft dirty and open for another SAVE.
#[test]
fn a_failed_save_restores_the_moved_folder_and_keeps_the_draft_dirty() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&piano, &patches, RATE, launch()).expect("an import");
    let folder = patches.join("PIANO");

    let (mut draft, _) = open_draft(&patches, "PIANO", RATE).expect("a draft opens");
    draft_set_zone_level(&mut draft, 0, 0.5, RATE).expect("a level move");
    draft_rename(&mut draft, &patches, "Electric Piano").expect("a rename folds");

    // Make the document unwritable by putting a directory where the file must be written.
    std::fs::remove_file(folder.join("patch.json")).expect("the document goes");
    std::fs::create_dir(folder.join("patch.json")).expect("a directory blocks the write");

    let error = save_draft(&mut draft, &patches, RATE).expect_err("the write fails");
    assert!(
        matches!(error, ImportError::Write(_)),
        "a failed document write is a write error, got {error:?}"
    );
    assert!(
        patches.join("PIANO").is_dir(),
        "the folder is restored to the name it had"
    );
    assert!(
        !patches.join("ELECTRIC PIANO").exists(),
        "no half-renamed folder is left behind"
    );
    assert_eq!(draft.name, "PIANO", "the draft still names its old folder");
    assert_eq!(draft.folder, folder);
    assert!(draft.dirty, "a failed save stays dirty for another SAVE");
}

/// A wav of a chosen tone and length, for tests that need two patches of the same name to differ.
fn a_wav_of(dir: &Path, name: &str, hz: f32, seconds: f32) -> std::path::PathBuf {
    let path = dir.join(name);
    let count = (RATE * seconds) as usize;
    let samples: Vec<f32> = (0..count)
        .map(|at| 0.5 * (core::f32::consts::TAU * hz * at as f32 / RATE).sin())
        .collect();
    std::fs::write(&path, wav::encode(&samples, RATE)).expect("a test writes its own wav");
    path
}

#[test]
fn kind_folders_separate_sampler_and_polysampler_patches() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    assert_eq!(
        kind_dir(&patches, DeviceKind::Sampler),
        Some(patches.join("SAMPLER")),
        "a sampler's patches live in the SAMPLER folder"
    );
    assert_eq!(
        kind_dir(&patches, DeviceKind::PolySampler),
        Some(patches.join("POLYSAMPLER")),
        "a polysampler's patches live in the POLYSAMPLER folder"
    );
    assert_eq!(
        kind_dir(&patches, DeviceKind::Acid),
        None,
        "a kind without patches has no patch folder"
    );

    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    import_sample(&source, &sampler, RATE, launch()).expect("a sampler import");
    import_sample(&source, &poly, RATE, launch()).expect("a polysampler import");
    assert!(sampler.join("PIANO").join("patch.json").is_file());
    assert!(poly.join("PIANO").join("patch.json").is_file());
}

#[test]
fn a_patch_used_by_the_other_kind_is_copied_into_its_folder() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let piano = a_wav_file(root.path(), "piano.wav", 220.0);

    import_sample(&piano, &sampler, RATE, launch()).expect("a sampler import");
    ensure_patch(&patches, &poly, "PIANO").expect("copy into the polysampler folder");
    let from = sampler.join("PIANO");
    let to = poly.join("PIANO");
    assert!(to.join("patch.json").is_file(), "the document copied");
    assert_eq!(
        std::fs::read(from.join("patch.json")).expect("the source document reads"),
        std::fs::read(to.join("patch.json")).expect("the copy document reads"),
        "the document bytes are the source's"
    );
    let (_, from_wav) = the_wav_in(&from);
    let (_, to_wav) = the_wav_in(&to);
    assert_eq!(to_wav, from_wav, "the wav bytes are the source's");

    // The direction the other way: a polysampler patch copied into the sampler folder.
    let bass = a_wav_file(root.path(), "bass.wav", 110.0);
    import_sample(&bass, &poly, RATE, launch()).expect("a polysampler import");
    ensure_patch(&patches, &sampler, "BASS").expect("copy into the sampler folder");
    let from = poly.join("BASS");
    let to = sampler.join("BASS");
    assert!(to.join("patch.json").is_file(), "the document copied back");
    assert_eq!(
        std::fs::read(from.join("patch.json")).expect("the source document reads"),
        std::fs::read(to.join("patch.json")).expect("the copy document reads"),
        "the reverse copy keeps the document bytes"
    );
    let (_, from_wav) = the_wav_in(&from);
    let (_, to_wav) = the_wav_in(&to);
    assert_eq!(to_wav, from_wav, "the reverse copy keeps the wav bytes");
}

#[test]
fn ensure_patch_leaves_an_existing_destination_alone() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let sampler_source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&sampler_source, &sampler, RATE, launch()).expect("a sampler import");

    let other = root.path().join("other");
    std::fs::create_dir_all(&other).expect("a folder");
    let poly_source = a_wav_of(&other, "piano.wav", 440.0, 0.4);
    import_sample(&poly_source, &poly, RATE, launch()).expect("a polysampler import");
    let destination = poly.join("PIANO");
    let before = std::fs::read(destination.join("patch.json")).expect("the document reads");
    assert_ne!(
        before,
        std::fs::read(sampler.join("PIANO").join("patch.json"))
            .expect("the sampler document reads"),
        "the two copies are genuinely different patches"
    );

    ensure_patch(&patches, &poly, "PIANO").expect("an existing destination is left alone");
    assert_eq!(
        std::fs::read(destination.join("patch.json")).expect("the document reads"),
        before,
        "the existing destination's document is unchanged"
    );
}

#[test]
fn listing_unions_kind_folders_without_duplicates() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let alpha = a_wav_file(root.path(), "alpha.wav", 220.0);
    import_sample(&alpha, &sampler, RATE, launch()).expect("alpha in the sampler folder");

    let other = root.path().join("other");
    std::fs::create_dir_all(&other).expect("a folder");
    let beta = a_wav_file(&other, "beta.wav", 330.0);
    import_sample(&beta, &poly, RATE, launch()).expect("beta in the polysampler folder");
    let second_alpha = a_wav_of(&other, "alpha.wav", 440.0, 0.4);
    import_sample(&second_alpha, &poly, RATE, launch()).expect("alpha in the polysampler folder");

    assert_eq!(
        list_all_patches(&patches),
        vec!["ALPHA".to_string(), "BETA".to_string()],
        "both folders' names appear once each, sorted"
    );
}

#[test]
fn legacy_flat_patches_migrate_into_both_kind_folders() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "old.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("a legacy flat import");
    let flat = patches.join("OLD");
    let flat_document = std::fs::read(flat.join("patch.json")).expect("the document reads");
    let (_, flat_wav) = the_wav_in(&flat);

    migrate_legacy_patches(&patches).expect("the legacy patch migrates");
    assert!(!flat.exists(), "the flat folder is gone");
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
        let folder = kind_dir(&patches, kind)
            .expect("a patch kind folder")
            .join("OLD");
        assert!(folder.join("patch.json").is_file(), "the copy landed");
        assert_eq!(
            std::fs::read(folder.join("patch.json")).expect("the copy reads"),
            flat_document,
            "the document copied into the kind folder"
        );
        let (_, wav) = the_wav_in(&folder);
        assert_eq!(wav, flat_wav, "the wav copied into the kind folder");
    }

    migrate_legacy_patches(&patches).expect("a second migration is harmless");
    assert!(!flat.exists());
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
        let folder = kind_dir(&patches, kind)
            .expect("a patch kind folder")
            .join("OLD");
        assert_eq!(
            std::fs::read(folder.join("patch.json")).expect("the copy reads"),
            flat_document,
            "retrying migration leaves the copies alone"
        );
    }

    // A second case: one kind already holds a distinct valid patch of that name.
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let legacy_source = a_wav_file(root.path(), "old.wav", 220.0);
    import_sample(&legacy_source, &patches, RATE, launch()).expect("a legacy flat import");
    let flat = patches.join("OLD");
    let flat_document = std::fs::read(flat.join("patch.json")).expect("the document reads");
    let (_, flat_wav) = the_wav_in(&flat);

    let other = root.path().join("other");
    std::fs::create_dir_all(&other).expect("a folder");
    let sampler_source = a_wav_of(&other, "old.wav", 440.0, 0.4);
    import_sample(&sampler_source, &sampler, RATE, launch()).expect("a distinct sampler patch");
    let sampler_document =
        std::fs::read(sampler.join("OLD").join("patch.json")).expect("the document reads");
    assert_ne!(sampler_document, flat_document, "the copies are distinct");

    migrate_legacy_patches(&patches).expect("the legacy patch migrates around the existing one");
    assert!(!flat.exists(), "the flat folder is gone");
    assert_eq!(
        std::fs::read(sampler.join("OLD").join("patch.json")).expect("the sampler document reads"),
        sampler_document,
        "an existing valid sampler copy is preserved"
    );
    let migrated = poly.join("OLD");
    assert_eq!(
        std::fs::read(migrated.join("patch.json")).expect("the migrated document reads"),
        flat_document,
        "the missing kind folder was filled from the flat patch"
    );
    let (_, wav) = the_wav_in(&migrated);
    assert_eq!(wav, flat_wav, "the missing kind folder got the wav too");
}

#[test]
fn a_legacy_patch_named_like_a_kind_is_still_migrated() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = a_wav_file(root.path(), "sampler.wav", 220.0);
    import_sample(&source, &patches, RATE, launch()).expect("a legacy flat import named SAMPLER");
    let flat = patches.join("SAMPLER");
    assert!(flat.join("patch.json").is_file());
    let flat_document = std::fs::read(flat.join("patch.json")).expect("the document reads");
    let (_, flat_wav) = the_wav_in(&flat);

    migrate_legacy_patches(&patches).expect("a kind-named legacy patch migrates");
    for kind in [DeviceKind::Sampler, DeviceKind::PolySampler] {
        let folder = kind_dir(&patches, kind)
            .expect("a patch kind folder")
            .join("SAMPLER");
        assert!(
            folder.join("patch.json").is_file(),
            "the copy lands under {kind:?}"
        );
        assert_eq!(
            std::fs::read(folder.join("patch.json")).expect("the copy reads"),
            flat_document
        );
        let (_, wav) = the_wav_in(&folder);
        assert_eq!(wav, flat_wav);
    }
    assert!(
        !flat.join("patch.json").exists(),
        "the legacy document is gone"
    );
    assert!(flat.join("SAMPLER").join("patch.json").is_file());
    migrate_legacy_patches(&patches).expect("retrying is harmless");
}

#[test]
fn resolving_and_previewing_prefer_own_kind_then_other_then_legacy() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let seeds = root.path().join("seeds");
    std::fs::create_dir_all(&seeds).expect("a folder");

    let sampler_source = a_wav_of(&seeds, "piano.wav", 220.0, 0.4);
    import_sample(&sampler_source, &sampler, RATE, launch()).expect("a sampler piano");
    let poly_seed = seeds.join("poly");
    std::fs::create_dir_all(&poly_seed).expect("a folder");
    let poly_source = a_wav_of(&poly_seed, "piano.wav", 440.0, 0.6);
    import_sample(&poly_source, &poly, RATE, launch()).expect("a polysampler piano");
    let legacy_seed = seeds.join("legacy");
    std::fs::create_dir_all(&legacy_seed).expect("a folder");
    let legacy_source = a_wav_of(&legacy_seed, "piano.wav", 880.0, 0.8);
    import_sample(&legacy_source, &patches, RATE, launch()).expect("a legacy piano");

    let own = load_patch(&sampler, "PIANO", RATE).expect("the sampler copy loads");
    let other = load_patch(&poly, "PIANO", RATE).expect("the polysampler copy loads");
    assert_ne!(
        own.patch.zones[0].sample.len(),
        other.patch.zones[0].sample.len(),
        "the kind copies are distinguishable"
    );

    let mut problems = Vec::new();
    let resolved = resolve_for_kind(&patches, DeviceKind::Sampler, "PIANO", RATE, &mut problems)
        .expect("the sampler copy resolves");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        resolved.zones[0].sample.len(),
        own.patch.zones[0].sample.len(),
        "resolution prefers the kind's own copy"
    );
    let previewed =
        preview_sample_for_kind(&patches, DeviceKind::Sampler, "PIANO", RATE, &mut problems)
            .expect("the sampler copy previews");
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        previewed.len(),
        own.patch.zones[0].sample.len(),
        "preview prefers the kind's own copy"
    );

    let poly_preview = preview_sample_for_kind(
        &patches,
        DeviceKind::PolySampler,
        "PIANO",
        RATE,
        &mut problems,
    )
    .expect("the polysampler copy previews");
    assert_eq!(
        poly_preview.len(),
        other.patch.zones[0].sample.len(),
        "the other kind gets its own copy, not the sampler's"
    );

    // A patch only the other kind has still resolves and previews for a sampler, without creating a folder.
    let only_other = seeds.join("only-other");
    std::fs::create_dir_all(&only_other).expect("a folder");
    let other_source = a_wav_of(&only_other, "other.wav", 660.0, 0.5);
    import_sample(&other_source, &poly, RATE, launch()).expect("a polysampler-only patch");
    let mut problems = Vec::new();
    let resolved = resolve_for_kind(&patches, DeviceKind::Sampler, "OTHER", RATE, &mut problems)
        .expect("the other kind's patch resolves");
    assert_eq!(
        resolved.zones[0].sample.len(),
        (RATE * 0.5) as usize,
        "the fallback found the other kind's copy"
    );
    let previewed =
        preview_sample_for_kind(&patches, DeviceKind::Sampler, "OTHER", RATE, &mut problems)
            .expect("the other kind's patch previews");
    assert_eq!(previewed.len(), (RATE * 0.5) as usize);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        !sampler.join("OTHER").exists(),
        "resolving and previewing across kinds copies nothing"
    );

    // A patch only in the legacy flat root still resolves and previews, and still copies nothing.
    let flat_seed = seeds.join("flat");
    std::fs::create_dir_all(&flat_seed).expect("a folder");
    let flat_source = a_wav_of(&flat_seed, "legacy.wav", 330.0, 0.3);
    import_sample(&flat_source, &patches, RATE, launch()).expect("a legacy-only patch");
    let mut problems = Vec::new();
    let resolved = resolve_for_kind(&patches, DeviceKind::Sampler, "LEGACY", RATE, &mut problems)
        .expect("the legacy patch resolves");
    assert_eq!(resolved.zones[0].sample.len(), (RATE * 0.3) as usize);
    let previewed =
        preview_sample_for_kind(&patches, DeviceKind::Sampler, "LEGACY", RATE, &mut problems)
            .expect("the legacy patch previews");
    assert_eq!(previewed.len(), (RATE * 0.3) as usize);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        !sampler.join("LEGACY").exists(),
        "previewing the legacy patch copies nothing"
    );
}

#[test]
fn republish_samplers_uses_each_devices_kind_folder() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let sampler_seed = root.path().join("sampler-seed");
    let poly_seed = root.path().join("poly-seed");
    std::fs::create_dir_all(&sampler_seed).expect("a folder");
    std::fs::create_dir_all(&poly_seed).expect("a folder");
    let sampler_source = a_wav_of(&sampler_seed, "piano.wav", 220.0, 0.4);
    let poly_source = a_wav_of(&poly_seed, "piano.wav", 440.0, 0.6);
    assert_eq!(
        import_sample(&sampler_source, &sampler, RATE, launch())
            .expect("a sampler import")
            .name,
        "PIANO"
    );
    assert_eq!(
        import_sample(&poly_source, &poly, RATE, launch())
            .expect("a polysampler import")
            .name,
        "PIANO"
    );

    let mut rack = acid_app::device::Rack::from_saved(&acid_app::persist::SavedState::default());
    let sampler_device = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let poly_device = rack
        .add(DeviceKind::PolySampler)
        .expect("a polysampler fits");
    rack.devices()[sampler_device]
        .state
        .set_patch(acid_app::sampler_patches::silent("PIANO"));
    rack.devices()[poly_device]
        .state
        .set_patch(acid_app::sampler_patches::silent("PIANO"));

    assert_eq!(
        acid_app::sampler_patches::republish_samplers(&rack, RATE, &patches),
        2,
        "both patch devices republished"
    );
    let sampler_patch = rack.devices()[sampler_device]
        .state
        .patch()
        .expect("a republished patch");
    let poly_patch = rack.devices()[poly_device]
        .state
        .patch()
        .expect("a republished patch");
    assert_eq!(
        sampler_patch.zones[0].sample.len(),
        (RATE * 0.4) as usize,
        "the sampler resolved its own kind folder"
    );
    assert_eq!(
        poly_patch.zones[0].sample.len(),
        (RATE * 0.6) as usize,
        "the polysampler resolved its own kind folder"
    );
    assert!((sampler_patch.zones[0].root_hz - 220.0).abs() < 2.2);
    assert!((poly_patch.zones[0].root_hz - 440.0).abs() < 4.4);
}

#[test]
fn a_sampler_playing_a_patch_only_in_the_polysampler_folder_still_resolves() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler = kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly = kind_dir(&patches, DeviceKind::PolySampler).expect("a polysampler folder");
    let source = a_wav_file(root.path(), "piano.wav", 220.0);
    import_sample(&source, &poly, RATE, launch()).expect("a polysampler-only import");

    let mut problems = Vec::new();
    let resolved = resolve_for_kind(&patches, DeviceKind::Sampler, "PIANO", RATE, &mut problems)
        .expect("the other kind's patch resolves for a sampler");
    assert!(problems.is_empty(), "{problems:?}");
    assert!((resolved.zones[0].root_hz - 220.0).abs() < 2.2);
    assert!(
        !sampler.join("PIANO").exists(),
        "resolving across kinds copies nothing"
    );
    let previewed =
        preview_sample_for_kind(&patches, DeviceKind::Sampler, "PIANO", RATE, &mut problems)
            .expect("the other kind's patch previews for a sampler");
    assert!(!previewed.is_empty());
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        !sampler.join("PIANO").exists(),
        "previewing across kinds copies nothing"
    );
}

#[test]
fn factory_patch_exports_to_a_pending_copy_with_exact_zones_and_samples() {
    for spec in acid_app::sampler_banks::all_patches() {
        let root = tempfile::tempdir().unwrap();
        let patches_root = root.path().join("patches");
        let dir = patches_root.join("SAMPLER");
        std::fs::create_dir_all(&dir).unwrap();
        let draft = open_factory_draft(&dir, spec.name, RATE)
            .unwrap_or_else(|error| panic!("{}: {error}", spec.name));
        assert!(draft.pending, "{} is pending", spec.name);
        assert!(draft.dirty, "{} copy is dirty", spec.name);
        assert_eq!(draft.document.name, format!("{} (2)", spec.name));
        assert!(
            draft.folder.starts_with(dir.join(".drafts")),
            "{} stages under .drafts",
            spec.name
        );
        assert!(
            !list_patches(&dir).iter().any(|n| n == &draft.document.name),
            "{} copy is hidden",
            spec.name
        );
        assert!(
            list_patches(&dir).is_empty() && list_all_patches(&patches_root).is_empty(),
            "{} leaves no bank entry",
            spec.name
        );

        // Every unique pool recording was staged verbatim as `<pool>.wav`.
        let mut seen = std::collections::BTreeSet::new();
        for zone in spec.zones {
            let acid_app::sampler_patches::SampleSource::Bundled(pool) = zone.sample;
            if seen.insert(pool) {
                let entry = acid_app::sampler_patches::pool_entry(pool)
                    .unwrap_or_else(|| panic!("{}: missing pool entry {pool}", spec.name));
                let staged = std::fs::read(draft.folder.join(format!("{pool}.wav")))
                    .unwrap_or_else(|e| panic!("{}: {pool}.wav: {e}", spec.name));
                assert_eq!(staged, entry.bytes, "{} {pool} bytes", spec.name);
            }
        }

        let original = acid_app::sampler_patches::named(spec.name, RATE).unwrap();
        let copy = draft_patch(&draft, RATE);
        assert_eq!(original.zones.len(), copy.zones.len(), "{}", spec.name);
        for (a, b) in original.zones.iter().zip(&copy.zones) {
            assert_eq!(
                (a.key_low, a.key_high, a.looped()),
                (b.key_low, b.key_high, b.looped()),
                "{} range and loop",
                spec.name
            );
            assert!((a.root_hz - b.root_hz).abs() < 1e-4, "{} root", spec.name);
            assert!((a.level - b.level).abs() < 1e-4, "{} level", spec.name);
            assert_eq!(
                a.sample.len(),
                b.sample.len(),
                "{} sample length",
                spec.name
            );
            assert!(
                a.sample
                    .iter()
                    .zip(b.sample.iter())
                    .all(|(x, y)| (x - y).abs() < 1e-6),
                "{} sample PCM",
                spec.name
            );
        }
        assert_eq!(original.launch, copy.launch, "{} launch", spec.name);

        draft_discard(&draft);
        assert!(!draft.folder.exists(), "{} draft folder removed", spec.name);
        assert!(list_patches(&dir).is_empty());
    }
}

#[test]
fn a_factory_copy_can_be_renamed_and_saved_into_the_bank() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("patches/SAMPLER");
    std::fs::create_dir_all(&dir).unwrap();
    let mut draft = open_factory_draft(&dir, "GRAND PIANO", RATE).unwrap();
    let suggested = draft.document.name.clone();
    assert_eq!(suggested, "GRAND PIANO (2)");
    draft_rename(&mut draft, &dir, "my stage piano").unwrap();
    assert_eq!(draft.document.name, "MY STAGE PIANO");
    assert!(
        !dir.join(&suggested).exists(),
        "nothing written before SAVE"
    );
    assert!(
        !dir.join("MY STAGE PIANO").exists(),
        "the renamed folder waits for SAVE"
    );
    let saved = save_draft(&mut draft, &dir, RATE).unwrap();
    assert_eq!(saved.name, "MY STAGE PIANO");
    assert!(!draft.pending);
    assert!(dir.join("MY STAGE PIANO/patch.json").is_file());
    assert!(!draft.folder.starts_with(dir.join(".drafts")));
    assert_eq!(list_patches(&dir), vec!["MY STAGE PIANO".to_string()]);
    // The saved copy keeps the factory sound's zones and launch tone.
    let original = acid_app::sampler_patches::named("GRAND PIANO", RATE).unwrap();
    let loaded = load_patch(&dir, "MY STAGE PIANO", RATE).unwrap();
    assert_eq!(loaded.patch.zones.len(), original.zones.len());
    for (a, b) in original.zones.iter().zip(&loaded.patch.zones) {
        assert_eq!(
            (a.key_low, a.key_high, a.looped()),
            (b.key_low, b.key_high, b.looped())
        );
        assert_eq!(a.sample.len(), b.sample.len());
    }
    assert_eq!(loaded.patch.launch, original.launch);
    // A factory name is still refused, even on the now-saved copy.
    assert_eq!(
        draft_rename(&mut draft, &dir, "GRAND PIANO").unwrap_err(),
        ImportError::BadName
    );
    // A taken (2) folder pushes the next suggestion to (3), and factory names stay refused.
    std::fs::create_dir_all(dir.join("GRAND PIANO (2)")).unwrap();
    let mut second = open_factory_draft(&dir, "GRAND PIANO", RATE).unwrap();
    assert_eq!(
        second.document.name, "GRAND PIANO (3)",
        "skips both the factory name and the existing (2)"
    );
    assert!(draft_rename(&mut second, &dir, "GRAND PIANO").is_err());
}

#[test]
fn a_pending_copy_saved_without_a_rename_still_lands_in_the_bank() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("patches/SAMPLER");
    std::fs::create_dir_all(&dir).unwrap();
    let mut draft = open_factory_draft(&dir, "SAMPLER INIT", RATE).unwrap();
    let name = draft.document.name.clone();
    assert_eq!(name, "SAMPLER INIT (2)");
    let saved = save_draft(&mut draft, &dir, RATE).unwrap();
    assert_eq!(saved.name, name);
    assert!(!draft.pending);
    assert!(dir.join(&name).join("patch.json").is_file());
    assert_eq!(list_patches(&dir), vec![name]);
}

#[test]
fn confirming_the_suggested_copy_name_keeps_the_parenthesised_suffix() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("patches/SAMPLER");
    std::fs::create_dir_all(&dir).unwrap();
    let mut draft = open_factory_draft(&dir, "GRAND PIANO", RATE).unwrap();
    assert_eq!(draft.document.name, "GRAND PIANO (2)");
    let confirmed = draft_rename(&mut draft, &dir, "GRAND PIANO (2)").unwrap();
    assert_eq!(confirmed, "GRAND PIANO (2)");
    assert_eq!(
        draft.document.name, "GRAND PIANO (2)",
        "confirming the prefilled suggestion does not fold the suffix away"
    );
    let saved = save_draft(&mut draft, &dir, RATE).unwrap();
    assert_eq!(saved.name, "GRAND PIANO (2)");
    assert!(dir.join("GRAND PIANO (2)/patch.json").is_file());
    assert_eq!(
        list_patches(&dir),
        vec!["GRAND PIANO (2)".to_string()],
        "the copy lands under the suggested name"
    );
    // Factory refusal stays intact, including on a pending copy.
    let mut another = open_factory_draft(&dir, "GRAND PIANO", RATE).unwrap();
    assert_eq!(another.document.name, "GRAND PIANO (3)");
    assert_eq!(
        draft_rename(&mut another, &dir, "GRAND PIANO").unwrap_err(),
        ImportError::BadName
    );
}
