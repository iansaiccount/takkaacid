# Editor Normalise, Raw Import and Sample Folders Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the end
> of every task.

**Goal:** Make imports raw and deduplicated, reopen the sample editor after load, move the `STD`/`MAX` normalise action into
the sampler edit card and RE-PLAYER sample card with an in-place rewrite, and give each RE-PLAYER sample its own folder
under `<data>/sounds/<NAME>/<NAME>.wav` (patches already one folder per patch; vocoder stays flat).

**Architecture:** `patch_library` and `persist` drop import-time normalisation and add dedupe/migration plus two
in-place normalise functions over the existing `normalise::apply`. `sample_browser` loses its `NORM` key; the sampler
`EditState`/`TrimKey` and RE-PLAYER `SampleCardLayout` gain `NORM STD` / `NORM MAX` actions routed through
`device::Request` to `main`, and the three landing paths reopen the editor card. Guide, tips, pins and the
`sampler-edit.png` screenshot follow.

**Tech Stack:** Rust workspace (`acid-app`), egui/eframe live panel tests, mdBook guide, existing WAV/decoder/normalise.

**Spec:** `docs/superpowers/specs/2026-12-25-editor-normalise-and-sample-folders-design.md`

## Global Constraints

- No normalisation on import: `import_sample`, `add_zone`, `draft_stage_zone`, `import_sound` store raw decoded samples
  (samplers still capped/shaped to the kept ten-second slice; RE-PLAYER whole file). Remove the `*_with` import variants
  and the import `normalise` parameter. `normalise::apply` is called only by the explicit editor actions.
- One folder per instrument: sampler/polysampler patches remain `<data>/patches/<PATCH>/` (patch.json + WAVs); RE-PLAYER
  sound `name` lives at `<data>/sounds/<name>/<name>.wav` via `persist::sound_path` (add `sound_folder`); legacy flat
  `<data>/sounds/<name>.wav` migrates by rename into that folder on load/import; `vocoder/` stays flat.
- Dedupe: a source already in the target folder is reused by its own name; identical encoded audio under a candidate name
  is reused (`stem.wav`, `stem-2.wav` or `name/`, `name-2/`); only genuinely different audio takes the next free name.
  `draft_stage_zone` stages only files it created, so CANCEL never deletes a reused pre-existing file.
- Normalise is explicit and in place: `Normalise::Standard` = peak to `0.89`; `Normalise::Max` = peak, then RMS `0.25`
  under the `0.89` ceiling, already-loud unchanged. Sampler edit card keys `NORM STD`/`NORM MAX` normalise the selected
  zone's stored WAV in place (`draft_normalise_zone`); RE-PLAYER card keys `NORM STD`/`NORM MAX` normalise the whole
  stored sound in place (`normalise_sound`); same path, no new copy/name. A manual normalise is an immediate write (no
  undo); sampler `slot.original` is recompiled from `draft.saved` after the write so CANCEL stays consistent.
- Editors open on load: sampler `NEW PATCH FROM A SAMPLE` opens the new patch's draft edit card; `+ ADD A ZONE` returns
  to the edit card; RE-PLAYER `LOAD` reopens the sample card.
- Sample browser has no normalise key/state/layout for any door (`Browser::normalise`, `Rows::normalise`,
  `SampleDoor::offers_normalise` removed); vocoder footer unchanged; `sample-browser.png` unchanged.
- `SAVE_VERSION` stays 46; `SavedRePlayer.sample` keeps the bare name; no save field change. No audio-path lock/allocation.
- No `_` arms or `==` on catalogue enums; no font glyphs; existing `egui::Id`s unchanged, new keys get new ids.
- Gates after every Rust task: `cd rust && cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide
  moves. Kill any `takka-acid`/`Xvfb` launched: `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true`.

## Review Focus

- **Import raw and dedupe boundaries:** a quiet file imports at its original amplitude; repeated import of the same
  external file reuses the existing name/path and writes nothing; different audio with the same stem gets `-2`; a source
  inside the patch folder/store folder is reused without rewriting; `draft_stage_zone` cancelled removes only files it
  wrote; RE-PLAYER legacy flat file migrates once to `sounds/<name>/<name>.wav` and does not leave a duplicate.
- **In-place normalise:** both modes rewrite the exact same path and never create a sibling; sampler `Standard`/`Max` and
  RE-PLAYER `Standard`/`Max` produce expected peaks/RMS; a shared WAV used by two zones updates both; silent file returns
  `Silent`/`Empty` with no write and leaves the old sample; cancel/close after normalise does not resurrect raw samples
  into the compiled patch.
- **Editor opening and action routing:** sampler new-patch import opens the edit card (not just the face), `+ ADD A ZONE`
  reopens the card on the draft, RE-PLAYER landing sets `replayer_card`; clicking `NORM STD`/`NORM MAX` sends the right
  zone/mode request; no `NORM` key paints in any browser door; keyboard/click geometry of the edit card and sample card
  does not overlap at 0.65×/1.0×/1.6× and keys fit their labels; empty RE-PLAYER sample card's normalise keys do nothing.
- **Save/storage contract:** `SAVE_VERSION` 46 unchanged, saved name resolves to the new folder path, a hand-edited name
  cannot escape the store, old flat store files load, guide pins and screenshot match the new face.

---

## Files and Interfaces

- Modify: `rust/crates/acid-app/src/normalise.rs` — remove the unused cycling `next` (keep `Standard`/`Max`, `label`,
  `ALL`/`index` where used; no algorithm change).
- Modify: `rust/crates/acid-app/src/patch_library.rs` — raw `import_sample`/`add_zone`/`draft_stage_zone`, `shape` without
  normalise, dedupe `land_one` returning `(zone, created)`, `draft_normalise_zone`, `draft_original`,
  `ImportError::Silent`.
- Modify: `rust/crates/acid-app/src/persist.rs` — `sound_path`/`sound_folder` folder layout, legacy migration in
  `load_sound`, raw dedupe `import_sound` (remove `import_sound_with`), `normalise_sound`, make `write_atomic`
  `pub(crate)`.
- Modify: `rust/crates/acid-app/src/ui/sample_browser.rs`, `ui/mod.rs` — remove browser normalise key/fields/door method
  and import plumbing; add edit-card normalise answers, replayer card answers, reopen-on-land helpers.
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` — `TrimKey::{NormaliseStd, NormaliseMax}`, labels/tips,
  `EditAnswer::Normalise { zone, normalise }`, draw keys.
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs` — `SampleCardLayout::{normalise_std, normalise_max}`,
  `SampleCardAnswer::Normalise(Normalise)`, card keys, `land_replayer_sample` reopens card, new
  `normalise_replayer_sample` helper.
- Modify: `rust/crates/acid-app/src/device.rs` — `Request::NormaliseZone { zone, normalise }` and
  `Request::NormaliseRePlayerSample { device, normalise }`.
- Modify: `rust/crates/acid-app/src/main.rs` — open edit card after sampler import/staging, drop door mode plumbing,
  handle the two normalise requests.
- Modify: `rust/crates/acid-app/src/ui/tips.rs` — add `NormaliseStd` / `NormaliseMax` tips.
- Modify guide: `docs/guide/src/02-install.md`, `20-reference.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `33-the-vocoder.md`, `35-the-re-player.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`, and retake
  `docs/guide/src/img/sampler-edit.png`.
- Test files: `tests/patch_library.rs`, `tests/persist.rs`, `tests/sampler_live.rs`, `tests/replayer_live.rs`,
  `tests/sample_browser_live.rs`, `tests/persist.rs`, `tests/mixer.rs` / other callers of removed `_with` APIs,
  inline `sampler_panel.rs` / `replayer_panel.rs` geometry tests.

Interfaces later tasks rely on:

```rust
// acid-app/src/patch_library.rs
pub fn import_sample(from: &Path, dir: &Path, rate: f32, launch: Tone)
    -> Result<ImportedPatch, ImportError>; // raw
pub fn add_zone(from: &Path, dir: &Path, name: &str, rate: f32)
    -> Result<ImportedPatch, ImportError>; // raw
pub fn draft_stage_zone(draft: &mut PatchDraft, from: &Path, rate: f32)
    -> Result<ImportedPatch, ImportError>; // raw, stages only created files
pub fn draft_normalise_zone(
    draft: &mut PatchDraft,
    zone: usize,
    rate: f32,
    normalise: Normalise,
) -> Result<Arc<Patch>, ImportError>;
pub fn draft_original(draft: &PatchDraft, rate: f32) -> Arc<Patch>;
pub enum ImportError { /* ...existing..., */ Silent }

// acid-app/src/persist.rs
pub fn sound_folder(data_dir: &Path, name: &str) -> Option<PathBuf>; // <sounds>/<name>
pub fn sound_path(data_dir: &Path, name: &str) -> Option<PathBuf>;   // <sounds>/<name>/<name>.wav
pub fn import_sound(source: &Path, wanted: &str, rate: f32, data_dir: &Path)
    -> Result<(String, Arc<[f32]>), SoundError>; // raw, dedupe/migrate
pub fn load_sound(name: &str, rate: f32, data_dir: &Path)
    -> Result<Arc<[f32]>, SoundError>; // migrates legacy flat
pub fn normalise_sound(
    name: &str,
    rate: f32,
    data_dir: &Path,
    normalise: Normalise,
) -> Result<Arc<[f32]>, SoundError>;

// acid-app/src/ui/mod.rs
impl SampleDoor { /* offers_normalise removed */ }
// acid-app/src/ui/sampler_panel.rs
pub enum EditAnswer {
    Normalise { zone: u8, normalise: Normalise },
    // ...existing...
}
pub enum TrimKey {
    Minus, Plus, Snap, Loop, Reset, Mash, NormaliseStd, NormaliseMax, Close,
}
// acid-app/src/ui/replayer_panel.rs
pub struct SampleCardLayout {
    pub area: Rect, pub wave: Rect, pub start_field: Rect,
    pub load: Rect, pub normalise_std: Rect, pub normalise_max: Rect, pub close: Rect,
}
pub enum SampleCardAnswer { Load, Normalise(Normalise) }
pub fn land_replayer_sample(panel, shared, path, rate, data_dir) -> Result<String, SoundError>;
pub fn normalise_replayer_sample(
    panel: &mut PanelState,
    shared: &SharedState,
    rate: f32,
    normalise: Normalise,
    data_dir: &Path,
) -> Result<String, SoundError>;
// acid-app/src/device.rs
pub enum Request {
    NormaliseZone { zone: u8, normalise: Normalise },
    NormaliseRePlayerSample { device: usize, normalise: Normalise },
    // ...existing...
}
```

---

### Task 1: Raw imports, dedupe, sample folders and in-place normalise functions

**Files:**
- Modify: `rust/crates/acid-app/src/normalise.rs`
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`, `tests/persist.rs`, `tests/mixer.rs` (and any other caller of
  removed `_with` import APIs), `src/normalise.rs` inline tests

**Interfaces:**
- Consumes: existing `decoder::decode_any`/`decode_any_full`, `normalise::apply`, `persist::{document_name, free_name,
  numbered_name, write_atomic}`, `patch_library::{shape, read_zone_sample, compile, PatchDraft}`.
- Produces: the Task 1 interfaces in the Files/Interfaces block above.

- [ ] **Step 1: Write failing raw-import, dedupe, folder and in-place-normalise tests.**

  In `tests/patch_library.rs`:
  - Update existing import tests to expect raw audio (a quiet file keeps its quiet amplitude; remove/replace the Task 1
    `import_sample_with_max_...`/`draft_stage_zone_with_...` tests). Add:
    - `import_sample_stores_raw_audio_and_reuses_identical_files`: import the same external file twice into one patch
      folder (via `import_sample`/`add_zone`) and assert only one WAV name is used, its stored samples are raw (peak not
      0.89), and a second import of different bytes with the same stem lands as `stem-2.wav`.
    - `a_source_already_in_the_patch_folder_is_reused`: copy a WAV into a patch folder and add it as a zone; assert the
      folder's WAV list did not grow and the zone names the existing file.
    - `draft_stage_zone_stages_only_created_files`: stage a new file (staged grows), then stage the same bytes again (reused,
      staged unchanged); `draft_discard` removes the created one and leaves a pre-existing reused file.
    - `draft_normalise_zone_rewrites_in_place_for_both_modes`: build a quiet high-crest WAV in a patch folder, open a
      draft, run `draft_normalise_zone(..., Standard)` and `Max`; assert no new WAV file appears, the same source path's
      bytes changed, peak `<= normalise::CEILING`, `Max` RMS louder than `Standard`, `draft_original` sees the normalized
      sample, and a silent zone returns `ImportError::Silent` without changing the patch.

  In `tests/persist.rs`:
  - Update `import_sound_decodes_normalises_and_stores_the_whole_file` to assert raw whole-file storage at
    `<data>/sounds/<name>/<name>.wav` (no peak 0.89 lift), length unchanged.
  - `import_sound_reuses_identical_audio_and_migrates_legacy_flat_files`: importing the same external bytes twice reuses
    one name/folder; different audio with the same stem gets `<stem>-2/<stem>-2.wav`; writing a legacy flat
    `<sounds>/legacy.wav` then `load_sound("legacy", ...)` moves it to `<sounds>/legacy/legacy.wav` and leaves no flat
    duplicate; a bad name stays refused.
  - `normalise_sound_rewrites_the_stored_file_in_place`: import a quiet whole file raw, call `normalise_sound(name, rate,
    data, Standard/Max)`; assert the same `<name>/<name>.wav` path is rewritten (folder still has one WAV), `Max` RMS
    louder than `Standard`, peak `<= normalise::CEILING`, and returned samples match the stored file.

  Update callers of removed `*_with` import functions in tests (e.g. `tests/mixer.rs`, `tests/sampler_live.rs`,
  `tests/replayer_live.rs`) as needed; keep `tests/patch_library.rs`'s existing region/cap tests passing on raw imports.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test patch_library --test persist` — expected FAIL/not compile (`_with` removed,
  `draft_normalise_zone`, `sound_folder`, `normalise_sound`, folder layout missing).

- [ ] **Step 3: Implement raw import, dedupe/migration, folders and in-place normalise.**

  - `normalise.rs`: remove `Normalise::next` (no cycling key) and its dedicated test; keep `apply`, `Standard`, `Max`,
    `CEILING`, `MAX_RMS`, `label` (and `ALL`/`index` only if still used by code/tests).
  - `patch_library.rs`: remove normalise from `shape`/`land_one`/`land_into`/`import_sample`/`add_zone`/
    `draft_stage_zone`; delete `_with` import functions. Add a private `store_file(from, folder, encoded, samples_len,
    rate)` implementing the reuse/same-bytes/free-name rule and return `(name, created)`; `land_one` returns
    `(SavedPatchZone, bool)`, `land_into` pushes `zone.source` to `draft.staged` only when created. Add
    `ImportError::Silent` with Display and `draft_normalise_zone`/`draft_original` as in Interfaces.
  - `persist.rs`: make `write_atomic` `pub(crate)`; change `sound_path` to `<sounds>/<name>/<name>.wav`, add
    `sound_folder`; rewrite `import_sound` raw with stored-path/legacy reuse and same-bytes candidate scanning, writing
    `sounds/<name>/<name>.wav`; make `load_sound` migrate legacy flat path by `create_dir_all` + rename; add
    `normalise_sound` using `load_sound` + `normalise::apply` + atomic same-path write; keep `SoundError` variants and
    `SOUND_PEAK` alias where still referenced (update doc comments to raw/folder paths).
  - Update `tests/patch_library.rs`/`tests/persist.rs` existing expected peaks/names and any helper paths
    (`sounds_dir(data).join("name.wav")` -> `sounds_dir(data).join("name").join("name.wav")`).

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "samples: raw imports, per-instrument folders and in-place normalise"`

---

### Task 2: Editor normalise keys, automatic edit-card opening, remove browser normalise

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sample_browser.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs`
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/sample_browser_live.rs`, `tests/sampler_live.rs`, `tests/replayer_live.rs`,
  `tests/devices_live.rs`, inline geometry tests in `sampler_panel.rs` / `replayer_panel.rs`

**Interfaces:**
- Consumes: Task 1's `draft_normalise_zone`, `draft_original`, `normalise_sound`, raw import signatures.
- Produces: `EditAnswer::Normalise`, `TrimKey::{NormaliseStd, NormaliseMax}`, `SampleCardAnswer::Normalise`,
  `SampleCardLayout::{normalise_std, normalise_max}`, `land_replayer_sample` card reopening, `normalise_replayer_sample`,
  `Request::{NormaliseZone, NormaliseRePlayerSample}`, tips entries, and the removed browser normalise surface.

- [ ] **Step 1: Write failing live and geometry tests.**

  In `tests/sample_browser_live.rs`: replace the Task 2 browser-normalise tests with:
  - `no_sample_door_shows_a_normalise_key`: open sampler/vocoder/replayer doors; assert no `NORM` painted text and the
    footer label starts beside `LOAD`; `SampleDoor::offers_normalise` no longer exists (compile-level removal).

  In `tests/sampler_live.rs`:
  - Replace `the_sampler_import_door_offers_and_carries_the_normalise_choice` with
    `the_sampler_edit_card_offers_both_normalise_actions`: open an edit card on a patch draft, assert `NORM STD` and
    `NORM MAX` paint on the card and clicking them sets `Request::NormaliseZone { zone, normalise }` for the selected
    zone (Standard/Max); click `+ ADD A ZONE` -> after the browser door (or the main staging path used by tests) the
    edit card is open again.
  - Add a main/live test that a sampler new-patch import opens the draft edit card (if the binary harness cannot call
    `TakkaApp`, pin the landing helper/open path used by `main` and note it in Progress).
  - Extend geometry tests: `TrimKey::ALL` has nine rects, none overlap, all inside the card at 0.65×/1.0×/1.6× and the
    `NORM STD`/`NORM MAX` labels fit at the tested scales.

  In `tests/replayer_live.rs`:
  - `land_replayer_sample_reopens_the_sample_card_and_is_raw`: `land_replayer_sample` publishes raw samples and sets
    `panel.replayer_card == true`.
  - `sample_card_normalise_keys_send_their_mode_and_do_nothing_empty`: open the card with a quiet sample, click
    `layout.normalise_std`/`normalise_max` and assert `Request::NormaliseRePlayerSample { device, normalise }`; with no
    sample the click sends nothing/has no sample to change; geometry test asserts the four bottom keys fit inside the
    card without overlap at 0.65×/1.0×/1.6×.
  - `normalise_replayer_sample_rewrites_in_place_for_both_modes`: call the helper with `Standard` then `Max` on the same
    stored sound; assert same name/path and one WAV in the folder, `Max` RMS louder, peak `<= CEILING`.

  In `tests/devices_live.rs` or `main.rs` unit tests: pin `Request::NormaliseZone` / `Request::NormaliseRePlayerSample`
  dispatch (where testable) and that learn mode does not swallow the new card keys.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test sample_browser_live --test sampler_live --test replayer_live --test devices_live`
  — expected FAIL/not compile.

- [ ] **Step 3: Implement the card actions, auto-open and browser cleanup.**

  - `sample_browser.rs`: remove `Browser::normalise`, `Rows::normalise`, `NORMALISE_WIDTH`, the key drawing/click block
    and the `Normalise` import; footer label starts at `rows.load.right()` always. Remove `SampleDoor::offers_normalise`
    and `open_sampler_import`/`open_draft_zone`/`open_replayer_sample` stay doors only.
  - `tips.rs`: add `NormaliseStd` and `NormaliseMax` entries (titles `NORM STD`/`NORM MAX`; explain standard peak 0.89
    vs MAX RMS 0.25 under ceiling 0.89 on the whole stored sample/selected zone, rewriting in place, no copy).
  - `sampler_panel.rs`: extend `TrimKey` with `NormaliseStd`/`NormaliseMax` before `Close`, labels `NORM STD`/`NORM MAX`,
    tips, ids in the existing key scheme, `EditAnswer::Normalise { zone, normalise }`; draw keys in the existing trim row
    and update fit tests.
  - `replayer_panel.rs`: add the two rects to `SampleCardLayout` (four bottom keys `LOAD`, `NORM STD`, `NORM MAX`,
    `CLOSE`), draw them with ids `replayer-normalise-std`/`replayer-normalise-max`, only answer when `has_sample`;
    `SampleCardAnswer::Normalise(Normalise)`; `land_replayer_sample` sets `panel.replayer_card = true` after a successful
    import; add `normalise_replayer_sample` helper calling `persist::normalise_sound`, republishing the same name with
    clamped start and marking `panel.dirty`.
  - `device.rs`: add `Request::NormaliseZone { zone: u8, normalise: Normalise }` and
    `Request::NormaliseRePlayerSample { device: usize, normalise: Normalise }`.
  - `ui/mod.rs`: map `EditAnswer::Normalise` and `SampleCardAnswer::Normalise` to those requests; drop browser mode
    plumbing from `apply_sample_door`/open helpers; `open_sampler_draft_zone` keeps closing the card while the draft
    survives.
  - `main.rs`: drop normalise from `apply_sample_door`, `import_sample_from`, `stage_draft_zone_from`,
    `land_replayer_sample`; after sampler import call `open_patch_draft(&name)`; after staging call
    `panel.open_edit_card(&name)`; add handlers for `NormaliseZone` (draft edit, update `slot.original` with
    `draft_original`, device patch, dirty, notice `normalised ZONE n (STD|MAX)`) and `NormaliseRePlayerSample`
    (`replayer_panel::normalise_replayer_sample`, notice/error).

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "sampler: normalise actions in the editors and reopen them on load"`

---

### Task 3: Guide, tips pins and screenshot

**Files:**
- Modify: `docs/guide/src/02-install.md`, `20-reference.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `33-the-vocoder.md`, `35-the-re-player.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`
- Modify: `rust/crates/acid-app/src/ui/tips.rs` only if Task 2 left wording stale (existing lock tips unchanged)
- Test: `./docs/guide/check.sh`, `tests/tips_live.rs`, `tests/help_live.rs`

**Interfaces:**
- Consumes: Task 2's exact keys `NORM STD`/`NORM MAX`, auto-open editors, raw import/dedupe, folder path.
- Produces: guide prose, `check.sh` pins/gone guards, retaken `sampler-edit.png` and updated img README row.

- [ ] **Step 1: Update the guide and pins.**

  - `02-install.md` and `20-reference.md`: document `patches/<PATCH>/` (patch.json + WAVs), `sounds/<NAME>/<NAME>.wav`
    (one folder per RE-PLAYER sample; old flat files migrate), vocoder flat; sampler/PolySampler `NORM STD`/`NORM MAX`
    keys on the edit card and RE-PLAYER keys on the sample card; import is raw, in-place normalise, no copies; browser has
    no normalise key; editor opens after import/staging.
  - `26-the-sampler.md`, `27-the-poly-sampler.md`: remove the browser normalise paragraph; state raw import (kept
    ten-second slice), dedupe reuse (inside folder / identical bytes, `-2` only for different audio), `NEW PATCH FROM A
    SAMPLE` opens the edit card and `+ ADD A ZONE` returns to it, edit-card `NORM STD`/`NORM MAX` rewrites the selected
    zone's WAV in place (STD peak 0.89, MAX RMS 0.25 under ceiling; already-loud unchanged; no copy).
  - `35-the-re-player.md`: raw whole-file import into `sounds/<name>/<name>.wav`, sample card reopens after `LOAD`,
    `NORM STD`/`NORM MAX` rewrites that file in place, identical re-import reuses the name/folder (no `-2`), legacy flat
    migration; remove browser normalise wording.
  - `33-the-vocoder.md`: remove the browser normalise-key contrast or say the browser has no normalise key; keep footer
    and flat store facts.
  - `check.sh`: replace the phase-50 browser-normalise pin block with pins for `NORM STD`/`NORM MAX` on 26/27/35/20,
    in-place/no-copy/raw-import/dedupe/folder path/edit-card-opens facts, and `gone` guards for the retired browser-key
    and import-normalise sentences; keep the lock pins unchanged.
  - `tips.rs`: ensure the two new tips' words match the guide; update any `tips_live`/`help_live` expectations.

- [ ] **Step 2: Retake `sampler-edit.png` and update `img/README.md`.**

  Follow the AGENTS.md display-check/screenshot recipe: build the app, start an `Xvfb` on a free display with
  `2000x1400x24`, verify `getdisplaygeometry` and the app window `1960x1340`, use a fresh `TAKKA_ACID_DATA_DIR` holding
  the `GUIDE PAD` patch folder, open `GUIDE PAD`'s edit card, park the pointer away, `import -window` into
  `docs/guide/src/img/sampler-edit.png`, update its `img/README.md` row with the retake note/state/command, then kill the
  exact app and Xvfb PIDs and verify `pgrep` shows neither.

- [ ] **Step 3: Run the guide check and affected tests, then commit.**

  `./docs/guide/check.sh` -> `guide: ok`.
  `cd rust && cargo test -p acid-app --test tips_live --test help_live && cargo fmt --check` -> PASS.
  `git add docs/guide rust/crates/acid-app/src/ui/tips.rs && git commit -m "guide: editor normalise, raw imports and sample folders"`

---

### Task 4: Whole-branch review and final gates

**Files:**
- Read: `plans/phase 50/01-re-player.md`, `02-import-normalise-and-lock-chains.md`, this plan, both specs, branch diff
  against `main`.
- Modify: findings plus `## Progress` here.

- [ ] **Step 1: Dispatch a fresh read-only reviewer (strong tier).**

  Give it the plans' Files/Interfaces/Global Constraints, this spec, the branch diff, and the deferred-minors list.
  Ask the AGENTS.md three questions.

- [ ] **Step 2: Fix findings in one fix wave, re-review scoped, update Progress, run all gates.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  `./docs/guide/check.sh`
  `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true`
  Commit review record + fixes; push `phase-50-re-player` and update PR #95. Do not push to `main`.

---

## Progress

- [x] Task 1 — done (commit `92436dc`). Raw imports: `import_sample`/`add_zone`/`draft_stage_zone` and
  `persist::import_sound` store decoded audio without normalising (`shape` still caps/shapes the ten-second slice and
  refuses empty/non-finite/zero-peak); all `*_with` import variants and `Normalise::next` removed; `normalise::apply`
  remains for explicit actions. Dedupe: `patch_library::store_file` reuses an in-folder `.wav` that fits the cap, reuses
  any candidate whose encoded bytes match, and writes only at the first free `stem.wav`/`stem-N.wav`; `land_one` returns
  `created` and `draft_stage_zone` stages only created files. RE-PLAYER store is `<data>/sounds/<name>/<name>.wav`
  (`sound_folder`/`sound_path`); `import_sound` scans candidates for matching bytes, migrates a legacy flat source by
  rename, and writes only new folders; `load_sound` lazily migrates legacy flat files. In-place normalise:
  `draft_normalise_zone` rewrites the zone's stored WAV atomically at the same path and recompiles, `draft_original`
  recompiles the saved document after the write, `persist::normalise_sound` rewrites the stored sound at the same path,
  and `ImportError::Silent`/`SoundError::Empty` cover silence. Transitional ignored `_normalise` params and the browser
  `NORM` key remain only so the tree compiles until Task 2. Tests cover raw storage, identical-file reuse, in-folder
  reuse, draft staging only created files, silent normalise refusal, `sounds/<name>/<name>.wav`, legacy migration and
  in-place Standard/Max rewrites. Gates green. Task review: approved; P2s recorded — stale `PatchDraft` doc still says
  nothing touches disk before SAVE (Task 4 cleanup), `import_sound` from outside the store with an existing legacy flat
  file can leave the flat duplicate (Task 4 cleanup: call `migrate_legacy_sound` before candidate scan), duplicated
  numbering/audible/same-file helpers (Task 4 cleanup if cheap), and a pre-existing >48-char zone-source-name edge in the
  rewritten naming loop (Task 4). No blockers.
- [x] Task 2 — done (commit `71911cd`). Browser normalise surface removed (`Browser::normalise`, `Rows::normalise`,
  `NORMALISE_WIDTH`, the `NORM` key, `SampleDoor::offers_normalise`), footer label again starts beside `LOAD`; doors pass
  no mode. Sampler edit card gained `TrimKey::{NormaliseStd, NormaliseMax}` (`NORM STD`/`NORM MAX`, 9-key trim row, existing
  key ids kept, `CLOSE` remains `trim-key-6`) and `EditAnswer::Normalise { zone, normalise }`; RE-PLAYER sample card
  gained `normalise_std`/`normalise_max` in a four-key bottom row (`LOAD`, `NORM STD`, `NORM MAX`, `CLOSE`, inert with no
  sample) and `SampleCardAnswer::Normalise`. `Request::{NormaliseZone, NormaliseRePlayerSample}` route to `main`:
  `normalise_draft_zone` rewrites the selected zone in place, refreshes `slot.original` via `draft_original`, sets the
  device patch, dirties and notices `normalised ZONE n (STD|MAX)`; `normalise_replayer_sample` rewrites the stored sound
  in place through `persist::normalise_sound`, keeps name/start, dirties and notices. Editors reopen on load: sampler
  new-patch import calls `open_patch_draft`, `+ ADD A ZONE` reopens via `reopen_sampler_edit`, RE-PLAYER landing sets
  `replayer_card = true`. `tips::Control::{NormaliseStd, NormaliseMax}` added. Tests: browser no-NORM across doors; edit
  card keys/requests/learn-mode/geometry and reopen; replayer keys/requests/empty/inert/geometry, raw landing + card
  reopen, in-place Standard/Max helper test; main import→edit and CANCEL-baseline unit tests. Gates green. Task review:
  approved; P2s recorded — `normalise_replayer_sample` empty case returns `SoundError::Name` instead of `Empty` (Task 4
  cleanup); inert normalise keys on empty sample card use full palette (left as-is: face dimming is a player choice);
  `leaves_card` uses `matches!` on two-variant enum (case exhaustiveness still caught in ui/mod, Task 4 can write it out);
  `normalise_patch_zone` notice not directly unit-tested (documented boundary); guide is Task 3. No blockers.
- [x] Task 3 — done (commit `d8cf9d2`, fix `e842695`). Guide pages `02-install`, `20-reference`, `26`, `27`, `33`, `35`
  and `check.sh` updated to the raw-import/dedupe/edit-card-normalise/folder layout, including phase-50 pins and gone
  guards for the retired browser-key/import-normalise wording; `sampler-edit.png` retaken at 1960×1340 showing the
  nine-key trim row (`NORM STD`, `NORM MAX`, `CLOSE`), `img/README.md` row and session bullet updated, `sample-browser.png`
  unchanged. Task review first pass found one Important guide overstatement (sampler `NEW PATCH FROM A SAMPLE` dedupe
  implied cross-patch reuse; it lands as `NAME (2)`) plus three P2s (sample-card list missing `NORM STD`/`NORM MAX`,
  missing blank line, missing `vocoder/` files row); `e842695` fixed all four and scoped the matching `check.sh` pins.
  Scoped re-review: all findings addressed, no new breakage. `check.sh` prints `guide: ok`, `tips_live`/`help_live` pass,
  fmt clean; no app/Xvfb left running. Remaining out-of-scope note: `02-install` could mention `NAME (2)` too (cosmetic).
- [x] Task 4 — done (fix commit `b17c3cc`). Fresh read-only whole-branch review on the strong tier read all three phase-50
  plans/specs and the `main...HEAD` diff: plan 03 compliant and plans 01/02 remain compliant; no convention breaks
  (catalogue matches exhaustive, no font glyph, save version 46, normalise off the audio path, `TrimKey::Close` keeps its
  historic `trim-key-6` id). No Critical/Important findings. Reviewer triage fixed three P2s in `b17c3cc`: the stale
  `PatchDraft` doc now names `draft_normalise_zone` as the one immediate WAV write; `import_sound` now calls
  `migrate_legacy_sound(data_dir, &wanted)?` before the candidate scan so an existing legacy flat file migrates to its
  folder and is reused by identical bytes (new test
  `import_sound_migrates_a_legacy_flat_duplicate_before_reusing_it`), and `normalise_replayer_sample`'s no-sound case
  returns `SoundError::Empty` instead of `Name`. Scoped re-review: all findings addressed, no new Critical/Important
  breakage. Accepted/deferred with rulings: shared-source normalise test and >10 s in-folder non-reuse guard not added
  (mechanisms correct by construction, low risk); duplicated `-N` numbering/`48` literal, `audible` guard and `same_file`
  helpers not consolidated (documented polish); pre-existing >48-char zone source name edge (pre-existing, not introduced
  here); inert RE-PLAYER normalise keys painted undimmed on an empty card (face dimming is a player-visible choice);
  `leaves_card` `matches!` on a two-variant enum (exhaustiveness still checked in `ui/mod.rs`); `normalise_patch_zone`
  notice thin wrapper over tested `normalise_draft_zone` + live `Request` tests; `02-install` / `check.sh` comment
  cosmetics; legacy flat `sounds/<name>-2.wav` migration beyond the asked name. Final gates on `b17c3cc`:
  `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and
  `./docs/guide/check.sh` (`guide: ok`) green; no `takka-acid`/`Xvfb` left running. PR #95 updated and branch pushed.
