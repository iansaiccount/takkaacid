# Draft patch editing, note preview and the muted device

## What is wrong today

- **The edit card saves on every gesture.** `SetZoneRange`, `SetZoneRoot`, `SetZoneLevel`, `TrimZone`, `RemoveZone` and
  `RenamePatch` each call a `patch_library` path function that writes `patch.json` (and moves a folder), and `AddZoneToPatch`
  writes a WAV and the document. There is no draft, no `SAVE`, and no way to cancel an edit.
- **A preview plays the saved patch.** The computer keyboard and MIDI notes sound the published `Arc<Patch>`, which is the
  saved document; there is no note field or preview key in the edit card to audition a note through an unsaved change.
- **A song forgets which machines were muted.** `SavedDevice` has no `muted` field; `SharedState::mute` is live state, so
  loading a song or restarting resets every machine to audible.

## The player's call

Settled 2026-12-14 after phase 19's branch review:

- **Whole-card draft.** Every document edit in the edit card — `RENAME`, add/remove zone, root/level/range, trim — is held
  in a draft and only written on `SAVE`; `CANCEL` (and closing the card) discards it. `DELETE PATCH` stays an immediate
  two-click delete of the whole folder.
- **Preview notes.** Pressing the computer or MIDI keyboard while the card is open plays the draft. The card also gets a
  note field (for example `C3`, `A#2`, or a MIDI number) and a `PREVIEW` key that plays a short note through the draft.
- **Mute in the save file.** A song saves each device's mute state and restores it on load.

## The draft model

### `patch_library`

```rust
pub struct PatchDraft {
    /// The folder's name on disk when the draft opened — the identity the card was opened for.
    pub name: String,
    pub folder: PathBuf,
    /// The document as it was when the draft opened, and the working copy.
    pub saved: SavedPatch,
    pub document: SavedPatch,
    /// WAV names written into `folder` by ADD A ZONE while drafting; removed on discard, kept on save.
    pub staged: Vec<String>,
    pub dirty: bool,
}

pub struct SavedDraft {
    /// The name the patch had when the draft opened, and the name that actually landed.
    pub old: String,
    pub name: String,
    pub patch: Arc<Patch>,
}
```

- `open_draft(dir, name, rate) -> Result<(PatchDraft, Arc<Patch>), ImportError>` reads the document, compiles the saved
  patch once, and returns the draft plus the original compiled `Arc<Patch>` for cancel to restore.
- `draft_patch(&draft, rate) -> Arc<Patch>` compiles the working document with the folder's WAVs and no disk writes.
- Draft edit functions share the same document-mutation helpers as the existing path functions — one mapping per
  question — and return the compiled draft `Arc<Patch>` without writing:
  `draft_set_zone_range`, `draft_set_zone_root`, `draft_set_zone_level`, `draft_remove_zone`, `draft_set_region`
  (the last compiles once to know the sample length and swaps the clamped region into the compiled zone like `set_region`).
  Existing `set_zone_*`/`remove_zone`/`set_region` path functions keep their signatures and stay the immediate-write
  functions tests already use; they call the same inner helpers.
- `draft_rename(&mut draft, dir, typed) -> Result<String, ImportError>` folds through `name_from_stem`, refuses
  blank/non-printable/factory names, makes a fold equal to the open name a no-op, and resolves a collision through
  `free_patch_name` (so a taken name lands as `(2)`). It changes only `draft.document.name`; the folder move is deferred.
  The returned name is the draft's provisional name.
- `draft_stage_zone(&mut draft, from, rate) -> Result<ImportedPatch, ImportError>` runs the same decode/measure/shape/
  write-WAV path as `land_one`, but appends the new zone to `draft.document` only and records the new WAV's file name in
  `draft.staged`; it does not write `patch.json`.
- `draft_discard(&draft)` removes every file in `draft.staged` from `draft.folder` (ignoring NotFound); it never deletes a
  WAV referenced by `draft.saved`.
- `save_draft(&mut draft, dir, rate) -> Result<SavedDraft, ImportError>` is the one write:
  1. If `draft.document.name != draft.name`, rename the folder to `dir.join(document.name)` first (restoring it on any
     later error), exactly as `rename_patch` does.
  2. Write `draft.document` to the (possibly moved) folder once.
  3. Compile the saved patch and return `SavedDraft { old: draft.name, name: document.name, patch }`.
  4. Update the draft in place for a card that stays open: `saved = document`, `folder`/`name` move with the folder,
     `staged.clear()`, `dirty = false`; return the patch that was written.
  A write error restores a moved folder and returns the error; the draft stays dirty for another `SAVE`.

### The draft in `main`

`TakkaApp` holds `patch_draft: Option<DraftSlot>` with `{ draft: PatchDraft, original: Arc<Patch>, device: usize }`
where `device` is the selected device's stable number, and `EditState.device` records the same number so the card cannot
silently edit a different sampler.

- `Request::EditPatch(name)` opens a draft (`open_draft`), publishes the compiled original on the selected device with
  `adopt_patch` (same seed), stores the slot, sets the panel edit state dirty false and opens the card on that name.
  Opening another draft first cancels/discards any existing draft.
- All draft edit requests (`RenamePatch`, `SetZoneRange`, `SetZoneRoot`, `SetZoneLevel`, `RemoveZone`, `TrimZone`,
  `AddZoneToPatch` when a draft is open) mutate the draft, publish the returned compiled `Arc<Patch>` on the selected
  device with `set_patch` (never `adopt_patch`), and mark `panel.sampler_edit.dirty = true`; they write no document. A
  `RenamePatch` updates the card's open/display name to the provisional name so the title follows and the mismatch guard
  does not close the card. On error they notice the error and clear the edit preview.
- `Request::SavePatch` calls `save_draft`. On success: if the name changed, call `land_rename` for every device naming the
  old patch, set `sampler_refresh`, and mark the session dirty only if a device's stored name changed; publish the saved
  patch on the draft's device; update the card name to the landed name and `dirty = false`; update `slot.original` to the
  saved patch; keep the card open; notice `renamed OLD to NEW` when renamed or `saved NAME` otherwise. On error: notice,
  leave draft and card intact.
- `Request::CancelPatch` takes the slot, calls `draft_discard` (staged WAVs removed), restores `slot.original` on the
  device with `slot.device`, closes the edit card, and notices `discarded patch changes` when the draft was dirty.
- `DELETE PATCH` cancels any draft for that device/patch first, then deletes the folder (two clicks, immediate). Changing
  the selected device, adding/removing/duplicating a device, a song or rack load, or picking another patch cancels an open
  draft first (`discard` + restore original where the device still exists; if the device is gone only discard).
- Closing the card by `CANCEL`, `CLOSE`, Escape, a click outside, or the card's mismatch guard asks `main` to cancel the
  draft through `Request::CancelPatch`; the panel may close its own card state in the same frame so a panel-only test sees
  it close, but the request is what restores the published patch and removes staged files.

## The face

### Edit card, after

```
EDIT  MY PIANO        [ RENAME ] [ CANCEL ] [ SAVE ]
ZONES  (wheel-scroll window)
  ZONE 1  C1-B2  A3 220 Hz  100%
  ZONE 2  C3-G7  A4 440 Hz  100%
  + ADD A ZONE      DELETE ZONE      DELETE PATCH
RANGE  low C1 [ - ] [ + ] AUTO   high B2 [ - ] [ + ] AUTO
ROOT A3 220 Hz [ - ] [ + ]   LEVEL 100% [ - ] [ + ]
NOTE  [ C3                 ]  [ PREVIEW ]
[ the wave, four handles, readout ]
start 0.000 s  end 2.140 s  sustain 0.120 - 2.140 s
-  +  SNAP  LOOP  RESET  CLOSE
```

- Title row: `RENAME`, `CANCEL` and `SAVE`; `SAVE` is lit while the draft is dirty. `RENAME` still swaps the row for the
  prefilled field (the field spans the title row, hiding the three keys until Enter/blur/Escape leaves it). `CANCEL` (and
  `CLOSE`/Escape/click-outside) discards and closes. The card's mismatch guard also uses `EditState.device` — a selected
  device number different from the open draft's closes/cancels, so switching to another sampler playing the same patch
  name cannot edit the wrong machine.
- NOTE row: a single-line text field for a note name or MIDI number (default `C3`); `PREVIEW` (or Enter in the field)
  plays it through the selected device's published draft. Invalid text is refused with a notice and plays nothing.
- Fit: adding the note row takes vertical height from the wave; the layout stays inside the panel at 0.65× with the new
  title keys and note row, and the wave is measured and recorded in the plan's Progress.
- Tips: `Control::SamplerPreview` for the new key (title distinct, ASCII); `CANCEL`/`SAVE`/`RENAME` have their own
  controls; every existing trim/zone tip stays.

## Note preview

- The draft is published on the selected device's `SharedState` while the card is open, so the existing computer keyboard
  (`A W S E D F T G Y H U J K`, with `Z`/`X` octave) and MIDI keys already sound the draft. No audio-path code changes:
  voices read the published `Arc<Patch>` and `SharedState::notes` is the same lock-free note set.
- `pitch::parse_note(&str) -> Option<u8>` parses a note name: letter `A..=G` (case-insensitive), optional `#` or `b`,
  then an octave `-1..=9` (so `C4` is MIDI 60), or a decimal MIDI number `0..=127`. Whitespace is trimmed; anything else
  is `None`.
- `EditAnswer::PreviewNote(String)` maps in `ui/mod.rs` to `PanelState::play_preview(shared, text)`:
  parse; if `None` call `notify("that is not a note name")`; if `Some(midi)` release any previous preview note,
  `shared.notes.press(midi)`, and remember `PanelState::preview_note = Some((midi, Instant::now() + 600 ms))`.
- `draw_panel` ticks the preview: after 600 ms it calls `shared.notes.release(midi)` and clears the slot; while held it
  asks egui to repaint soon (<= 50 ms) so the release lands near the deadline. Closing the edit card releases a held
  preview note immediately. Typing in the note/rename field does not trigger computer-keyboard notes (existing
  `text_edit_focused` gate).

## The mute in the save file

- `SavedDevice.muted: bool` is appended after `sampler` with `#[serde(default)]`; `SAVE_VERSION` becomes **23** with the
  version note: 23 adds a device's mute, absent in older files and therefore `false` (a version-22 song opens unmuted).
- `saved_device_from` writes `muted: device.state.is_muted()`; `apply_device` writes `shared.set_mute(saved.muted)` so
  the session, every loaded song and every loaded rack device arrive with their mute. `SavedDevice::from_mirror` writes
  `false` (a v11 file had no mute).
- **Rack recall stays unmuted.** `RackDocument::of` writes `muted: false` for every device and `RackDocument::into_saved`
  clears it, because rack recall's pinned rule is "what a restart forgets, a recall forgets: nothing is muted". Song and
  session documents keep the field.
- The save format changes: `the_console_still_writes_these_bytes` and `tests/fixtures/console_default.bin` (and any other
  byte-pinned fixture carrying a `SavedDevice`) are regenerated for version 23 and the new field, deliberately in this
  change. `SAVE_VERSION` test updates 22 → 23. `tests/persist.rs` must keep a v22-shaped document fixture/JSON without
  `muted` that opens with every device unmuted.

## Constraints

- **Nothing on the audio path.** Draft compile and preview happen on the UI thread; the audio callback reads the same
  `Arc<Patch>` and lock-free notes. `tests/no_alloc.rs` stays green.
- **The face never reads disk.** Draft state and every document/folder write live in `patch_library`/`main`; the face
  paints the compiled patch and sends requests/answers.
- **One write per save.** No edit request writes `patch.json`; `save_draft` writes the document once and moves the folder
  once (folder restored on write failure). `CANCEL` removes only WAVs written by `draft_stage_zone` and never touches an
  original or shared WAV.
- **One mapping per question.** Existing path functions and draft functions share the zone/range/root/level/trim/rename
  helpers; `<NAME>`/note text folds through the existing rules; `RangeEdge`, `TrimKey`, `Handle`, `Request`, `EditAnswer`
  matches are full (no `_` arm), ids derive from catalogues/row names, and no font glyph is introduced.
- **Save file contract:** one `SAVE_VERSION` bump 22 → 23 and the pinned bytes move with it; no other document fields move.
- **Tests:** panel behaviour through `draw_panel` in `tests/sampler_live.rs` / `tests/modal_live.rs`; draft/path functions
  in `tests/patch_library.rs`; save/load in `tests/persist.rs`; rack recall in `tests/rack_recall.rs`; seam/publish in
  `tests/mixer.rs`; parser tests beside `pitch.rs`; `tests/no_alloc.rs` stays green.
- **Book is part of the round:** page 26 gets the SAVE/CANCEL and preview journey, page 20 the gestures, page 12 the mute
  in a song, `check.sh` pins `SAVE`, `CANCEL`, `PREVIEW` and the mute sentence, `EAR_TESTING.md` gains the preview and
  mute ear checks, `img/README.md` records the retaken `sampler-edit.png` showing the new title keys and note row.

## The tests that make it safe

- **Mute:** `every_devices_mute_round_trips_through_a_song` (two devices, one muted; save/load brings both states back),
  `a_v22_song_without_muted_opens_every_device_unmuted`, `a_rack_still_recalls_every_machine_unmuted` (existing rack
  recall test plus an explicit rack with a muted note; save/recall leaves it unmuted), `the_save_version_is_23`.
- **Draft no-write:** `a_draft_edit_changes_the_preview_and_not_the_document` (root/level/range/trim/remove mutate the
  returned compiled patch, disk `patch.json` bytes unchanged, `dirty` true), `a_draft_rename_waits_for_save`
  (collision gets `(2)`, folder stays until save), `a_staged_zone_writes_a_wav_and_cancel_removes_it` (document untouched,
  WAV staged; `draft_discard` removes it and leaves original WAVs), `saving_a_draft_writes_once_and_stays_clean`
  (document written, `dirty` false, staged keeps its WAV, second edit can save again), `saving_a_renamed_draft_moves_the_folder`.
- **Draft lifecycle:** `a_draft_edit_reaches_the_machine_without_writing` (publish answered `Arc::ptr_eq`, disk untouched),
  `a_saved_rename_follows_every_device_that_named_the_patch` (draft rename + save + `land_rename`).
- **Panel:** `save_and_cancel_ask_for_the_draft_actions` (SAVE lit when dirty, SAVE asks `SavePatch` once and keeps card,
  CANCEL asks `CancelPatch` and closes), `closing_the_edit_card_asks_main_to_cancel_the_draft` (CLOSE, outside click,
  Escape, and a published-patch mismatch emit `CancelPatch`), `the_edit_card_closes_if_another_device_is_selected`
  (`EditState.device` guard), `the_edit_card_fits_the_smallest_window` (new title keys + note row, measured).
- **Preview:** `parse_note` unit cases (`C3`→48, `C#4`/`Db4`→61, `A4`→69, `C-1`→0, `G9`→127, numbers, invalid),
  `previewing_a_typed_note_sounds_and_releases_once` (PREVIEW plays `C3` on the selected device's notes and releases after
  600 ms; invalid text notices and plays nothing), `keyboard_keys_preview_while_the_edit_card_is_open` (key press adds a
  note, release removes it), Enter in the note field also previews.
- **Modal sweep:** edit card still dims/dismisses from outside; dismissing it now also asks `CancelPatch`.
- **Book:** `check.sh` pins SAVE/CANCEL/PREVIEW and the mute sentence; page 26/20/12 say what the panel does; the
  retaken `sampler-edit.png` matches its README row.
