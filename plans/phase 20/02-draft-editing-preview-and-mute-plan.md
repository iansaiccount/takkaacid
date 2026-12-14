# Draft Patch Editing, Note Preview and the Muted Device — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** make the edit card a whole-card draft with explicit `SAVE`/`CANCEL`, let keyboard and typed-note
`PREVIEW` audition the draft, and carry every device's mute state in the song save.

**Architecture:** `patch_library` gains a `PatchDraft` over the patch's folder (`open_draft`, in-memory edit functions,
staged add-zone WAV, deferred rename, one `save_draft`, `draft_discard`); `main` owns the open draft for its device and
publishes the compiled draft so the existing note path sounds it; `persist::SavedDevice` gains `muted` with a
`SAVE_VERSION` 23 bump; `ui/sampler_panel` adds `RENAME`/`CANCEL`/`SAVE` and a NOTE/PREVIEW row.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (`eframe`/`egui` 0.37, `cpal`, `midir`, `serde`, `rfd`),
`cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 20/01-draft-editing-preview-and-mute.md`. Read it first.

**Base:** `phase-19-the-patch-editor` at `df84534` (phase 19 is complete on its branch but unmerged); this branch is
`phase-20-draft-editing`. If phase 19 merges first, rebase this branch onto `main`.

## Global Constraints

- **Nothing on the audio path.** Draft compile and preview are UI-thread work; voices read the published `Arc<Patch>` and
  `SharedState::notes` as today; never hold a lock or allocate on the audio path; `tests/no_alloc.rs` stays green.
- **The face never reads disk.** `PatchDraft`, writes and folder moves live in `patch_library`; `main` owns the one open
  draft and publishes its compiled `Arc<Patch>`; the edit card paints only the published patch and sends answers/requests.
- **One write per save.** No edit request writes `patch.json`. `save_draft` moves a renamed folder at most once, writes
  the document once, restores a moved folder on write error, and updates the draft to clean so a second `SAVE` can follow.
  `CANCEL`/`draft_discard` removes only WAVs written by `draft_stage_zone` and never deletes an original/shared WAV.
- **Whole-card draft.** `RENAME`, root, level, range, trim, add zone and remove zone are draft edits; `DELETE PATCH`
  remains the immediate two-click folder delete. Every close path (`CANCEL`, `CLOSE`, Escape, click outside, mismatch)
  asks `main` for `Request::CancelPatch` so the saved patch is restored and staged files removed. A selected device number
  different from the open draft closes/cancels it.
- **One mapping per question.** Existing `patch_library` path functions and the draft functions share the document-mutation
  helpers (range/root/level/remove/trim/rename); no second range or name rule. `Request`, `EditAnswer`, `RangeEdge`,
  `TrimKey`, `Handle` matches are written out in full (no `_` arm); no font glyph; egui ids derive from catalogues/names.
- **Save file contract:** `SavedDevice.muted: bool` with `#[serde(default)]` appended after `sampler`; `SAVE_VERSION`
  22 → 23; old v22 files open unmuted; rack recall still leaves every machine unmuted (pinned). Update the pinned bytes and
  version assertions deliberately in Task 1.
- **Phase 19 rules stay:** factory patches unchanged, no factory editing/`SAVE AS MY PATCH`, no free-form key ranges,
  duplicate roots share one slot/range, the auto map stays `lay_out_with_overrides`, DELETE ZONE leaves WAVs, rename moves
  folder/document together with `(2)` suffix, `SAVE_VERSION` bumps only for the mute field, session file shape otherwise
  unchanged.
- **Gates, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **A draft edit writing the document or a cancel leaving it changed.** Task 2 — every draft operation leaves the
   on-disk `patch.json` byte-identical; `draft_discard` leaves the folder/document as opened (staged WAVs removed only).
2. **A staged add-zone WAV orphaned on cancel, or a shared/original WAV deleted.** Task 2 — staged file removed on discard,
   original WAVs untouched, save keeps the staged WAV and clears the staged list; a saved-but-not-cancelled add survives.
3. **Rename leaving folder and document disagreeing, losing the collision suffix, or not following devices on save.**
   Task 2 and Task 3 — provisional rename, `(2)` collision, folder/document move together on save with rollback, old name
   gone, saved folder loads, `land_rename` updates every device naming old name.
4. **Preview sounding the saved patch instead of the draft, or a typed note held forever / invalid note crashing.**
   Task 3 and Task 5 — draft compiled/published before save, `Arc::ptr_eq` publish test, parser cases, release after
   600 ms, notice on invalid text, release on card close.
5. **A close path that forgets to restore the saved patch or leaves staged files.** Task 3 and Task 4 — `CANCEL`, `CLOSE`,
   Escape, outside click, mismatch and device switch all request/perform cancel; panel closes itself in panel-only tests
   but the request carries the restore.
6. **Save not writing, writing twice, or marking the session dirty for a non-rename draft.** Task 2, Task 3 and Task 7 —
   one `save_draft` write per save; save without rename leaves session dirty unchanged; save with rename dirties only when
   a device’s stored name changed; save error keeps the draft dirty/open.
7. **A save-file field breaking old files, the version pin, or rack recall’s unmuted rule.** Task 1 — v22 JSON without
   `muted` opens unmuted; version assertion 23; song/session round trip per-device mute; rack document writes/loads mute
   false; byte fixtures regenerated intentionally.
8. **New title keys/note row breaking the 0.65× fit or the trim/wave geometry.** Task 4 and Task 5 — fit test measured
   with every leaf rect; wave height recorded; no literals for drag/key ids; existing trim tests still pass.
9. **The existing phase-19 UI tests assuming immediate close or no draft request.** Task 4 and Task 5 — update modal
   sweep to allow the edit card’s `CancelPatch`, Escape/close tests, mismatch tests, and keep all phase-18 trim tests
   moved onto the edit card.
10. **Preview keyboard blocked while the card is open, or typing in the note/rename field playing notes.** Task 5 —
    keyboard key press/release adds/removes a note while the card is open; with a field focused no note is added; Enter in
    the note field previews once.

---

### Task 1: The muted device in the save file

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/rack_recall.rs`
- Regenerate: `rust/crates/acid-app/tests/fixtures/console_default.bin` (if its bytes carry a `SavedDevice`)

**Interfaces:**
- `SavedDevice` gains `#[serde(default)] pub muted: bool` appended after `sampler`.
- `SAVE_VERSION: u32 = 23` with the **23** note.
- `saved_device_from` sets `muted: device.state.is_muted()`; `apply_device` calls `shared.set_mute(saved.muted)`;
  `SavedDevice::from_mirror` sets `muted: false`.
- `RackDocument::of` forces every device’s `muted = false`; `RackDocument::into_saved` clears `muted` on every device.

**Steps:**
- [ ] **Step 1: Write the failing tests** in `tests/persist.rs`:
```rust
#[test]
fn every_devices_mute_round_trips_through_a_song() {
    // two devices, one muted; rack_to_saved/save/load (or save_song/load_song) -> the muted device loads muted,
    // the other unmuted; a second song/session save after toggling writes the new state.
}

#[test]
fn a_v22_song_without_muted_opens_every_device_unmuted() {
    // hand-written version-22 JSON with devices but no "muted": sanitize/load -> version 23 and no device muted.
}
```
Update `the_version_number_is_part_of_the_contract` (or the test at `tests/persist.rs` asserting `SAVE_VERSION == 22`)
to assert `23`. In `tests/rack_recall.rs`, keep the existing unmute-after-recall assertion and add/adjust a test that a
muted source device recalled from a rack document is unmuted (and `RackDocument::of` writes `muted: false`).
- [ ] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test persist --test rack_recall`.
  Expected: missing field/`SAVE_VERSION` 22 / round trip failure.
- [ ] **Step 3: Implement** the field, version bump and conversions; regenerate the byte pin deliberately:
  run the byte-pin test once to obtain the new expected bytes or use its documented fixture command, update
  `tests/fixtures/console_default.bin`, and confirm the test asserts version 23 and the new `"muted": false` shape. Do not
  mask a genuine mismatch: compare the diff is only the version bump and appended `muted` fields.
- [ ] **Step 4: Run and make green** — `cd rust && cargo test -p acid-app --test persist --test rack_recall` then the
  workspace gates.
- [ ] **Step 5: Commit** — `feat(save): a song remembers every device's mute`.

---

### Task 2: The draft patch in `patch_library`

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- `pub struct PatchDraft { pub name: String, pub folder: PathBuf, pub saved: SavedPatch, pub document: SavedPatch,
  pub staged: Vec<String>, pub dirty: bool }`.
- `pub struct SavedDraft { pub old: String, pub name: String, pub patch: Arc<Patch> }`.
- `pub fn open_draft(dir: &Path, name: &str, rate: f32) -> Result<(PatchDraft, Arc<Patch>), ImportError>`.
- `pub fn draft_patch(draft: &PatchDraft, rate: f32) -> Arc<Patch>`.
- `pub fn draft_set_zone_range(draft: &mut PatchDraft, zone: usize, edge: RangeEdge, key: Option<u8>, rate: f32)
  -> Result<Arc<Patch>, ImportError>`.
- `pub fn draft_set_zone_root(draft: &mut PatchDraft, zone: usize, root_hz: f32, rate: f32) -> Result<Arc<Patch>, ImportError>`.
- `pub fn draft_set_zone_level(draft: &mut PatchDraft, zone: usize, level: f32, rate: f32) -> Result<Arc<Patch>, ImportError>`.
- `pub fn draft_remove_zone(draft: &mut PatchDraft, zone: usize, rate: f32) -> Result<Arc<Patch>, ImportError>`.
- `pub fn draft_set_region(draft: &mut PatchDraft, zone: usize, region: Region, rate: f32) -> Result<Arc<Patch>, ImportError>`.
- `pub fn draft_rename(draft: &mut PatchDraft, dir: &Path, typed: &str) -> Result<String, ImportError>`.
- `pub fn draft_stage_zone(draft: &mut PatchDraft, from: &Path, rate: f32) -> Result<ImportedPatch, ImportError>`.
- `pub fn draft_discard(draft: &PatchDraft)`.
- `pub fn save_draft(draft: &mut PatchDraft, dir: &Path, rate: f32) -> Result<SavedDraft, ImportError>`.
- Existing `set_zone_range`, `set_zone_root`, `set_zone_level`, `remove_zone`, `set_region` keep their signatures and
  delegate to shared private document-mutation helpers.

**Steps:**
- [ ] **Step 1: Write the failing tests** in `tests/patch_library.rs`:
```rust
#[test]
fn a_draft_edit_changes_the_preview_and_not_the_document() {
    // open_draft on a two-zone patch; draft_set_zone_root/level/range/remove/region;
    // returned Arc<Patch> reflects the edit, draft_patch agrees, dirty true; read patch.json bytes and assert unchanged.
}

#[test]
fn a_draft_rename_waits_for_save() {
    // draft_rename("Electric Piano") returns ELECTRIC PIANO; draft document name changes, old folder/doc on disk unchanged;
    // collision with an existing OTHER returns OTHER (2); blank/factory refused BadName leaving the name alone.
}

#[test]
fn a_staged_zone_writes_a_wav_and_cancel_removes_it() {
    // draft_stage_zone adds a zone and a WAV in the folder, patch.json unchanged; draft_discard removes the new WAV,
    // leaves the original WAVs and the document as opened.
}

#[test]
fn saving_a_draft_writes_once_and_stays_clean() {
    // draft edit + save_draft: document changed on disk, returned SavedDraft old/name/patch, draft.dirty false,
    // draft.saved == document, a staged WAV stays; a second edit can save again and writes once.
}

#[test]
fn saving_a_renamed_draft_moves_the_folder() {
    // draft rename then save_draft: old folder gone, new folder has document name and WAVs, patch.name matches,
    // sample loads, SavedDraft.old/name correct; a collision lands at (2).
}
```
Keep the existing path-function tests green (they test immediate writes).
- [ ] **Step 2: Run and watch them fail** — missing draft API.
- [ ] **Step 3: Implement** `PatchDraft`/`SavedDraft` and the functions. Extract the document mutations from the existing
  path functions so both immediate and draft paths call one helper each:
  `apply_zone_range(&mut SavedPatch, zone, edge, key)`, `apply_zone_root`, `apply_zone_level`, `apply_remove_zone`,
  `apply_zone_region` (with compiled length), and `fold_rename` (name folding/factory refusal/free-name). `open_draft`
  reads the document, compiles the original, and builds `folder` with `patch_folder`; `draft_patch` compiles
  `draft.document` with `draft.folder`; `draft_set_region` compiles once, clamps to that compiled zone’s sample length,
  updates the document zone/looped and swaps the clamped region into the compiled Arc like `set_region`;
  `draft_stage_zone` runs `land_one` into `draft.folder`, pushes the zone, records its `source` in `staged`, compiles
  and returns `ImportedPatch` with `name = draft.document.name`; `save_draft` moves the folder when the name differs
  (restoring on write error), writes once, compiles, updates `draft.{name,folder,saved,staged,dirty}` and returns
  `SavedDraft`; `draft_discard` removes staged files (ignoring NotFound).
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library` then the workspace gates.
- [ ] **Step 5: Commit** — `feat(sampler): a patch edit card holds a draft until saved`.

---

### Task 3: Draft lifecycle in `main` and the request seam

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `rust/crates/acid-app/src/main.rs`, `rust/crates/acid-app/src/ui/mod.rs`
  (only if an EditAnswer mapping changes in this task), `rust/crates/acid-app/src/sampler_patches.rs` (if a helper is
  needed for `land_rename`)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- `device::Request` gains `SavePatch` and `CancelPatch` (no fields); `Request` keeps `PartialEq` only.
- `TakkaApp` holds `patch_draft: Option<DraftSlot>` (private) with `DraftSlot { draft: PatchDraft, original: Arc<Patch>,
  device: usize }`.
- Main draft helpers: `open_patch_draft(name) -> bool` (open_draft + adopt original + store slot + panel open),
  `draft_edit(zone, verb, closure)`-style handling for each existing edit arm, `save_patch_draft()`, `cancel_patch_draft()`.
- `land_rename` is the fan-out helper reused on save when the draft renamed.
- `EditState.dirty` is updated by main after a successful draft edit/save/open.

**Steps:**
- [ ] **Step 1: Write the failing tests** in `tests/mixer.rs`:
```rust
#[test]
fn a_draft_edit_reaches_the_machine_without_writing() {
    // import a user patch; open_draft; draft_set_zone_root(..., 330); publish the answered Arc on the state;
    // state.patch root is 330 and Arc::ptr_eq with answered; on-disk patch.json unchanged; keyboard/voice uses it.
}

#[test]
fn a_saved_draft_rename_follows_every_device_that_named_the_patch() {
    // two sampler devices naming PIANO; open_draft/ draft_rename("Electric Piano")/ save_draft;
    // land_rename(&rack, "PIANO", &RenamedPatch{...}) -> both want_patch == ELECTRIC PIANO and play answered patch;
    // disk folder moved and document agrees.
}
```
- [ ] **Step 2: Run and watch them fail** — missing draft functions/`Request` variants.
- [ ] **Step 3: Implement** the main arms:
  - `EditPatch(name)`: cancel any existing draft first; open_draft; `state.set_want_patch(Some(name))` / `adopt_patch`
    original; store `DraftSlot` with the selected device’s stable number; `panel.sampler_edit.dirty = false`;
    `panel.open_edit_card(&name)`.
  - `RenamePatch { old, typed }`: require a draft for the selected device; `draft_rename`; publish `draft_patch` with
    `set_patch`; update `panel.sampler_edit.patch` to the provisional name; mark dirty; no folder write/fanout.
  - `SetZoneRange/Root/Level`, `RemoveZone`, `TrimZone`: require draft; call the draft function; publish returned Arc
    with `set_patch`; mark dirty; notice `edited ZONE N` / `removed ZONE N` or the error (clear edit preview on error);
    no document write.
  - `AddZoneToPatch`: with a draft open, file dialog then `draft_stage_zone`; publish compiled draft with `set_patch`;
    mark dirty; notice the import words; without a draft behave as before/refuse notice.
  - `SavePatch`: require draft; if not dirty return (no write); `save_draft`; on Ok if `old != name` call `land_rename`
    with `RenamedPatch { name: saved.name.clone(), patch: saved.patch.clone() }`, set `sampler_refresh`, dirty session
    only if `touched > 0`; always publish `saved.patch` on the draft device with `set_patch`; update
    `panel.sampler_edit.patch = saved.name`, `dirty = false`, `slot.original = saved.patch`, keep card open; notice
    `renamed OLD to NEW` or `saved NAME`; on Err notice and keep draft.
  - `CancelPatch`: take slot; `draft_discard`; restore `slot.original` on the device with `slot.device` if present;
    `panel.close_edit_card()`; notice `discarded patch changes` if dirty; clear edit preview.
  - `DeletePatch`: cancel/discard any matching draft first, then the existing folder delete.
  - Cancel any open draft before `switched_device` (device switch/add/duplicate/move/remove), `SetPatch`, song/rack
    load, and rack replacement; close the edit card.
  - Add `pub dirty: bool` to `EditState` (default `false` in `EditState::open`) so the main arms can set it; Task 4 draws
    the lit `SAVE` key from it.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test mixer` then the workspace gates.
- [ ] **Step 5: Commit** — `feat(panel): patch edits are a draft until SAVE or CANCEL`.

---

### Task 4: The edit card's SAVE/CANCEL, device guard and close requests

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `rust/crates/acid-app/src/ui/mod.rs`,
  `rust/crates/acid-app/src/ui/dispatch.rs`, `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `rust/crates/acid-app/tests/modal_live.rs`

**Interfaces:**
- `EditState` gains `pub device: usize` and `pub dirty: bool`; `EditState::open(name, device)` or `open_edit_card`
  stores the selected strip cell’s `number`.
- `EditLayout` title row has `rename`, `cancel`, `save` rects (and `rename_field` spanning the row while typing);
  `rename` keeps its existing field semantics.
- `EditAnswer` gains `SavePatch` and `CancelPatch`.
- `PanelState::open_edit_card(name)` fills `device` from the selected strip cell and `dirty = false`;
  `close_edit_card` clears state.
- `edit_card` guard closes/cancels on selected device number mismatch, non-sampler or published patch name mismatch,
  returning `CancelPatch` for `ui/mod` to forward.
- `dispatch::escape`: rename field cancels first; otherwise edit card closes and sets `panel.device_request =
  Some(Request::CancelPatch)`. `CLOSE`, `CANCEL`, shield click do the same (card closes locally; request forwarded).
- `Control::SamplerSave` (`SAVE`) and `Control::SamplerCancel` (`CANCEL`) tips; titles distinct/ASCII.

**Steps:**
- [ ] **Step 1: Write the failing tests** in `tests/sampler_live.rs`:
```rust
#[test]
fn save_and_cancel_ask_for_the_draft_actions() {
    // open edit card, dirty true, run frame: SAVE key lit / CANCEL present; click SAVE -> Request::SavePatch once,
    // card stays; click CANCEL -> Request::CancelPatch and card closes.
}

#[test]
fn closing_the_edit_card_asks_main_to_cancel_the_draft() {
    // CLOSE key, click at 4,4 outside, Escape, and a published-patch mismatch each leave panel.sampler_edit none and
    // set Request::CancelPatch (Escape field-cancel still does not).
}

#[test]
fn the_edit_card_closes_if_another_device_is_selected() {
    // edit.device=1; change selected strip cell number to 2 playing the same patch name -> card closes/cancel request.
}
```
Update `the_edit_card_closes_if_the_published_patch_changes` to assert the cancel request; update `tests/modal_live.rs`
`every_card_dismisses_on_a_click_outside_the_panel` to allow the edit card’s `Request::CancelPatch` as its own dismissal
(and assert it equals `CancelPatch`). Update `the_edit_card_fits_the_smallest_window` leaves to include `edit.cancel`
and `edit.save` and assert they do not overlap.
- [ ] **Step 2: Run and watch them fail** — missing keys/variants/requests.
- [ ] **Step 3: Implement** the title-row keys (when not renaming: `RENAME`, `CANCEL`, `SAVE`; `SAVE` lit on
  `edit.dirty`; when renaming the field spans the row), `EditAnswer::SavePatch/CancelPatch`, the device guard, close
  paths returning `CancelPatch` while closing local state, Escape forwarding `CancelPatch`, tips, and the layout update.
  Keep every existing rename/zone/trim/delete test passing; update only the deliberate close/cancel expectations above.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live` then the workspace
  gates.
- [ ] **Step 5: Commit** — `feat(panel): SAVE and CANCEL in the patch edit card`.

---

### Task 5: Note parsing and the NOTE/PREVIEW preview

**Files:**
- Modify: `rust/crates/acid-app/src/pitch.rs`, `rust/crates/acid-app/src/ui/sampler_panel.rs`,
  `rust/crates/acid-app/src/ui/mod.rs`, `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs` (and unit tests in `pitch.rs`)

**Interfaces:**
- `pub fn parse_note(text: &str) -> Option<u8>` in acid-app `pitch.rs` (case-insensitive `A..=G`, optional `#`/`b`,
  octave `-1..=9`, or decimal MIDI `0..=127`; trim whitespace).
- `EditState.preview_note: String` (default `"C3"`); `EditLayout` gains `note_field: Rect`, `preview: Rect` (a NOTE row
  between root/level and the wave; the wave loses the row height and stays >= 120 design px at 0.65×; measured in
  Progress).
- `EditAnswer::PreviewNote(String)`; `PanelState` gains `preview_note: Option<(u8, Instant)>`,
  `play_preview(shared, text)` and `tick_preview(shared, ctx)`, with a 600 ms hold and `request_repaint_after` <= 50 ms;
  closing the card / cancelling releases it.
- `ui/mod.rs` maps `EditAnswer::PreviewNote(text)` to `state.play_preview(shared, &text)` (no `device::Request`);
  `draw_panel` ticks the preview each frame and releases when the card is closed.
- `Control::SamplerPreview` (`PREVIEW`) unique ASCII tip; note field has no tip but Enter triggers preview.

**Steps:**
- [ ] **Step 1: Write the failing tests**:
  - `pitch.rs` unit test `parse_note` table: `C3`→48, `C#4`→61, `Db4`→61, `c4`→60, `A4`→69, `C-1`→0, `G9`→127,
    `" 60 "`→60, invalid `""`, `"H3"`, `"C10"`, `"60x"` → `None`.
  - `tests/sampler_live.rs` `previewing_a_typed_note_sounds_and_releases_once`: open a user edit card at a running
    48 kHz status; type/click PREVIEW with `C3`; `shared.notes.last()` is `Some(48)`; run frames with time advancing
    past 600 ms; `shared.notes.last()` is `None`; closing the card while a preview is held releases it immediately;
    invalid `H9` leaves notes empty and sets a notice containing `not a note name`; Enter in the note field previews
    once.
  - `keyboard_keys_preview_while_the_edit_card_is_open`: with the edit card open and no field focused, a key press event
    (`Event::Key` for `A` / `Event::Text` not required) makes `shared.notes.last()` Some; the release clears it; with a
    note/rename field focused, the same key press adds no note.
  - Update `the_edit_card_fits_the_smallest_window` leaves with `edit.note_field`/`edit.preview` and measure/record the
    new wave height.
- [ ] **Step 2: Run and watch them fail** — missing parser/preview row/state/tips.
- [ ] **Step 3: Implement** `parse_note`, the NOTE/PREVIEW row in `edit_card` (singleline `TextEdit` id derived from
  scope, hint `C3`; `PREVIEW` key; Enter on lost focus), `EditState.preview_note` + dirty handling untouched,
  `PanelState::play_preview/tick_preview`, `draw_panel` tick/repaint/release-on-close, `EditAnswer::PreviewNote` mapping
  and `Control::SamplerPreview` tip. Ensure the published draft already sounds keyboard keys (no extra path).
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live` and workspace gates.
- [ ] **Step 5: Commit** — `feat(panel): preview notes from the keyboard and a typed note`.

---

### Task 6: The book and the picture

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/12-songs-and-demos.md`,
  `docs/guide/check.sh`, `EAR_TESTING.md`, `docs/guide/src/img/README.md`, `docs/guide/src/img/sampler-edit.png`

**Steps:**
- [ ] **Step 1: The prose.** Page 26's edit-card section says edits are a draft with `SAVE`/`CANCEL` (whole card; closing
  discards; `DELETE PATCH` immediate), the `NOTE` field and `PREVIEW` key play through the draft, keyboard keys audition
  it while the field is not focused, and invalid note text is refused with a notice. Page 20's sampler gestures table gains
  `SAVE`/`CANCEL`/`PREVIEW` and says close/outside cancels. Page 12 says a song saves every device's mute state (and rack
  recall still starts machines unmuted). `EAR_TESTING.md` adds: an unsaved level/root edit heard on keyboard/PREVIEW
  without saving and discarded by CANCEL; a saved song reopening with the same devices muted. Wrap the pinned sentences so
  `check.sh`'s per-file `grep -F` sees them on one line.
- [ ] **Step 2: The pins.** `check.sh` adds `SAVE`, `CANCEL`, `PREVIEW` and a mute sentence (e.g. `a song remembers which
  devices were muted`), plus any negative guard for the old per-gesture claim you remove; `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: The picture.** Retake `sampler-edit.png` through `img/README.md`'s procedure (fresh
  `TAKKA_ACID_DATA_DIR`, display geometry 2000×1400 / window 1960×1340, pointer parked, read the grab back): the edit
  card now shows `RENAME` `CANCEL` `SAVE`, the NOTE field + `PREVIEW` key, zones, range/root/level, wave/readout/keys;
  update its `img/README.md` row in the same commit. `sampler-card.png` is unchanged.
- [ ] **Step 4: Gates and commit** — `./docs/guide/check.sh` plus the workspace gates; commit
  `docs(guide): draft editing, preview and the muted device`.

---

### Task 7: The review

- [ ] Dispatch a fresh read-only subagent over `git diff main..HEAD` (base `main` once phase 19 merges; otherwise note
  the phase-19 base) with AGENTS.md, this plan's **Files**/**Interfaces** blocks, **Review Focus** and the plan’s
  Progress rulings. It reports; it does not edit. Fix findings with RED→GREEN tests, record each finding/ruling in
  `## Progress`, run all four gates, then ask the player before pushing/opening/merging. No self-review fallback.

---

## Non-goals

- No undo/redo, multiple drafts, or saving a draft as a new patch; no factory-patch editing or `SAVE AS MY PATCH`.
- No free-form key ranges, gaps/overlaps, sample deletion on zone removal, sample processing, or song-file rewrite on
  rename.
- No rack recall mute persistence (the pinned recall rule stays); mute is added to the song/session save format and
  `RackDocument` writes/loads it false.
- No new audio path code, no font glyphs/images for the pencil/wave/preview, no changes to `SAVE_VERSION` beyond 23.

## Progress

- **Task 1: complete.** `SavedDevice.muted` appended after `sampler` with `#[serde(default)]`, `SAVE_VERSION` 22 → 23,
  `apply_device` sets mute, `saved_device_from` reads it, `from_mirror` writes `false`, `RackDocument::of`/`into_saved`
  force/clear `false`. Tests: `every_devices_mute_round_trips_through_a_song`,
  `a_v22_song_without_muted_opens_every_device_unmuted`,
  `a_rack_recall_leaves_every_machine_unmuted_even_when_the_document_was_muted`,
  `the_save_version_is_pinned_at_twenty_three`; persist 99 passed, rack_recall 2 passed, workspace gates green.
  `console_default.bin` carries raw mixer samples, not a `SavedDevice`, so it was unchanged.

- **Task 2: complete.** `patch_library` gains `PatchDraft`/`SavedDraft`, `open_draft`, `draft_patch`, the draft edit
  functions, `draft_rename` (provisional collision via `free_patch_name`), `draft_stage_zone`, `draft_discard`, and
  `save_draft` (deferred folder move via shared `land_document` with write rollback). Existing path functions share the
  extracted `apply_zone_range`/`root`/`level`/`remove`/`region` and `fold_rename`/`land_into` helpers. Tests:
  `a_draft_edit_changes_the_preview_and_not_the_document`, `a_draft_rename_waits_for_save`,
  `a_staged_zone_writes_a_wav_and_cancel_removes_it`, `saving_a_draft_writes_once_and_stays_clean`,
  `saving_a_renamed_draft_moves_the_folder`,
  `a_failed_save_restores_the_moved_folder_and_keeps_the_draft_dirty`; patch_library 58 passed, workspace gates green.

- **Task 3: complete.** `device::Request` gains `SavePatch`/`CancelPatch`; `TakkaApp` holds `patch_draft: Option<DraftSlot>`
  tied to the device's stable number; `EditState.dirty` added. Main helpers `open_patch_draft`, `draft_edit`,
  `draft_rename_patch`, `stage_draft_zone`, `save_patch_draft`, `cancel_patch_draft` implement the draft lifecycle:
  edit requests publish with `set_patch` and write no document; `SAVE` calls `save_draft`, `land_rename` fan-out, publishes
  the saved patch and keeps the card open clean; `CANCEL`/close/device switch/patch pick/song/rack/demo/new/remove discards,
  restores the original and removes staged WAVs; `DELETE PATCH` cancels a matching draft first and deletes the opened
  folder; `service_kits` skips `fill_if_silent` for the draft's device so a provisional rename preview is not overwritten.
  Tests: `a_draft_edit_reaches_the_machine_without_writing`,
  `a_saved_draft_rename_follows_every_device_that_named_the_patch`; mixer 94 passed, workspace gates green.
  - Ruling: `EditState` lives in `ui/sampler_panel.rs` (not `ui/mod.rs`), so its `dirty` field was added there; Task 4
    draws it. Cost if wrong: none — the field is in the one struct the plan names.
  - Ruling: `want_patch` stays at the opened name until SAVE, and `service_kits` skips `fill_if_silent` for the draft's
    device while a draft is open. This keeps a provisional rename sounding as the draft and lets `land_rename` on SAVE
    count the draft's own device (`touched > 0`) to mark the session dirty. Cost if wrong: a rate change while a draft is
    open republishes from disk in `republish_samplers` (outside this path).

- **Task 4: complete.** `EditState` gains `device`; `EditLayout` has `rename`/`cancel`/`save` rects and the title row paints
  `RENAME`, `CANCEL`, `SAVE` (`SAVE` lit on `edit.dirty`; the rename field spans the row while typing); `EditAnswer` gains
  `SavePatch`/`CancelPatch` mapped to `device::Request`; the edit-card guard closes on selected-device number mismatch,
  non-sampler or published-patch mismatch and returns `CancelPatch`; `CANCEL`/`CLOSE`/outside/shield/Escape close locally
  and set `Request::CancelPatch` (Escape in the rename field only cancels the field); `Control::SamplerSave` (`SAVE PATCH`)
  and `Control::SamplerCancel` (`CANCEL EDIT`) tips added. Tests: `save_and_cancel_ask_for_the_draft_actions`,
  `closing_the_edit_card_asks_main_to_cancel_the_draft`,
  `the_edit_card_closes_if_another_device_is_selected`, fit test leaves include `cancel`/`save`, modal sweep allows
  `CancelPatch`, updated close/mismatch/rename tests; sampler_live 46 passed, modal_live green, workspace gates green.
  - Ruling: clicking outside while the rename field is focused closes the card and asks `CancelPatch` instead of committing
    the typed rename (the phase-19 `renaming_commits_when_the_field_loses_focus` test was updated): whole-card draft means
    closing discards, so the pending rename must not escape as a separate request. Cost if wrong: a player who types a
    name and clicks outside loses the rename, which is the approved discard-on-close rule.

- **Task 5: complete.** `pitch::parse_note` accepts A–G with optional `#`/`b` and octave -1..=9 or decimal MIDI 0..=127;
  the edit card has a NOTE row (`EditState.preview_note` default `C3`, `EditLayout.note_field`/`preview`, Enter in the field
  previews) and a `PREVIEW` key with `Control::SamplerPreview`; `EditAnswer::PreviewNote` maps to
  `PanelState::play_preview`/`release_preview`/`tick_preview` with a 600 ms hold, `request_repaint_after` <= 50 ms, a notice
  `that is not a note name` on invalid text, and release on card close. Keyboard keys audition the draft while the card is
  open and no field is focused. Tests: `parse_note_reads_names_and_midi_numbers`,
  `previewing_a_typed_note_sounds_and_releases_once`, `keyboard_keys_preview_while_the_edit_card_is_open`, fit test leaves
  include `note_field`/`preview`. Measured wave height at 0.65×: **102.7 px = 158.0 design px** (>= 120). sampler_live 48
  passed, workspace gates green.

- **Task 6: complete.** Page 26's edit-card section now describes the whole-card draft (`SAVE`/`CANCEL`/close discards,
  `DELETE PATCH` immediate, staged add-zone WAV removed on cancel, one write on save), the `NOTE` field and `PREVIEW` key,
  keyboard audition through the draft, and the invalid-note notice; page 20's sampler gestures gain `SAVE`/`CANCEL`/`PREVIEW`
  and the discard-on-close rows (and the keyboard/word sections); page 12 carries `a song remembers which devices were muted`
  with rack recall still unmuted; `EAR_TESTING.md` gains checks 20 (unsaved edit heard on keyboard/PREVIEW, discarded by
  CANCEL) and 21 (song restores mutes; rack recall does not) and updates 19 for `SAVE`; `check.sh` pins `CANCEL`, `SAVE`,
  `PREVIEW`, the mute sentence and removes the old per-gesture claim; `sampler-edit.png` retaken (fresh
  `/tmp/takka-guide-20`, `Xvfb :105` verified `2000 1400` / `1960x1340`, pointer parked, grab read back) and its
  `img/README.md` row updated; `sampler-card.png` unchanged. `./docs/guide/check.sh` → `guide: ok`; workspace gates green.

- **Task 7 (review): complete.** A fresh read-only reviewer subagent reviewed the branch-head files against AGENTS.md, the
  spec, the plan's Files/Interfaces and Review Focus (it reported no shell/diff access, so it reviewed the branch-head file
  inventory plus the plan's claims; base `main` `a731fb4` → head `e440948`). It found no Critical, 4 Important and 5 Minor.
  - **Important #1 fixed:** a preview note now records the device number its card started on; a release after switching
    devices is queued (`PanelState::take_preview_release`) and drained by `main` onto the old machine's note set
    (`release_preview_on`). Tests: `a_preview_release_lands_on_the_device_it_started_on` (main unit) and
    `a_preview_is_released_on_the_device_it_started_on_after_a_device_switch` (sampler_live), RED→GREEN.
  - **Important #2 fixed:** `on_exit` cancels an open draft before saving (discards staged WAVs, restores the on-disk
    patch), and `session_for_disk` names the draft's folder on disk via `name_saved_draft`, so a mid-session save or exit
    cannot record a provisional rename. Test: `a_session_written_while_a_draft_is_renamed_names_the_folder_on_disk`,
    RED→GREEN.
  - **Important #3 fixed:** the edit card's title and SAVE lamp now mirror `slot.draft.dirty` through `mirror_draft_card`
    in the edit/rename/stage/save arms, so a no-op rename cannot light SAVE with nothing to write. Test:
    `a_no_op_rename_does_not_light_the_save_lamp`, RED→GREEN.
  - **Important #4 resolved:** `main`'s frame-loop arms cannot be constructed in tests (the binary needs an audio device);
    the pure decisions they use are extracted as free functions and tested in `main.rs`'s unit tests, and the remaining
    frame-ordering gap is recorded here rather than hidden. Cost if wrong: an ordering bug inside a frame arm is caught by
    review, not by the suite.
  - **Minor #5 regraded and fixed:** `Control::SamplerRename`'s tip still described phase 19's immediate rename and
    contradicted the draft model; the tip now says Enter/clicking away folds into the draft, SAVE moves the folder and
    document, and closing throws a pending rename away, pinned by `the_rename_tip_tells_the_draft_story`.
  - **Final: minor (deferred):** dead filler assertion lines in `tests/mixer.rs` (`let _ = Request::SavePatch;` etc.);
    `EditState`'s doc comment does not list `device`/`dirty`/`preview_note`; preview test gaps (a second PREVIEW inside the
    hold releasing the first, the RENAME field's focus gate, an assertion on `request_repaint_after` ≤ 50 ms).
  - **Final: Ruling:** PREVIEW releases and re-presses the shared note set before its 600 ms hold, so a controller-held note
    of the same pitch can be cut — accepted as the existing shared note-set behavior — cost if wrong: a held controller
    note of that pitch is released by a preview.
  - **Review Declined-to-judge lines, each ruled to stand:** (1) opening the edit card re-seeds the six tone knobs via
    `adopt_patch` and marks the session dirty — approved in the design; (2) `service_kits` skipping `fill_if_silent` for
    the draft's device — recorded ruling; (3) a rate change republishing from disk while a draft is open
    (`republish_samplers`) — recorded ruling's cost; (4) staging a zone, deleting it, then SAVE leaves the unreferenced WAV
    — pinned "DELETE ZONE leaves WAVs"; (5) `Rack::duplicate` inheriting the source mute through `saved_device_from` —
    consistent with a copy being the file's description of the machine; (6) rename back to the opened name handled by the
    no-op branch — folder and document agree; (7) a `(2)` collision appearing between rename and save fails safe as a
    write error with the folder restored — only reachable externally; (8) `sleep(650 ms)` in one preview test — acceptable
    cost, no clock injection; (9) computer-keyboard notes across a device switch — pre-existing behavior, not introduced
    here; (10) Escape needing two presses when a field is focused — pre-existing documented rule.

- **Base:** `main` at `a731fb4` (phase 19 merged as PR #39); branch `phase-20-draft-editing`, plan commit `03e667b`.
- **Rulings carried from the design:** whole-card draft with explicit `SAVE`/`CANCEL`; closing cancels; preview sounds
  the published draft and a typed `NOTE`/`PREVIEW`; a song saves every device’s mute, `SAVE_VERSION` 23, rack recall
  stays unmuted.
- **Builder-check questions settled in the design:** draft lives in `patch_library`/`main`; `SAVE` keeps the card open
  clean; `DELETE PATCH` stays immediate; add-zone WAV staged and removed on cancel; note parsing accepts names/MIDI;
  preview holds 600 ms with UI tick; rack documents write/load mute false.
