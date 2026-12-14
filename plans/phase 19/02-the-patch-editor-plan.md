# The Patch Editor — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** replace the patch card’s flat `TRIM` row with a pencil on each patch the player owns, opening one edit card that
renames the patch, edits its zones (root, level, auto-map boundary overrides) and trims the selected zone on the existing
drawn wave.

**Architecture:** `acid-core` gains one range calculation with boundary overrides beside `lay_out`; `patch_library` stores an
optional `key_high` split override per zone and exposes path functions for range/root/level/remove/rename; `main` owns every
write and publish; `ui/sampler_panel` turns the patch card into a picker with pencils and folds the phase-18 trim card into
the new edit card.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (`eframe`/`egui` 0.37, `cpal`, `midir`, `serde`, `rfd`),
`cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 19/01-the-patch-editor.md`. Read it first, especially `## The player's call`, `## Constraints`,
`## Approaches` and `## The tests that make it safe`.

**Base:** `main` with phase 18 merged (PR #38, `ce62179` plus the trim round). The planning branch was cut from
`phase-18-the-trim` at `d7609b3` while #38 was open; once #38 merges, rebase this branch on `main` before Task 2.

## Global Constraints

- **Nothing that already ships may move.** Factory patches, the 303, drums, mixer, `SAVE_VERSION` 22, `tests/persist.rs`
  bytes, `the_console_still_writes_these_bytes`, `tests/fixtures/console_default.bin`, `tests/accent.rs`,
  `tests/gain_staging.rs` and the non-sample `tests/voice_*.rs` pass unmodified. A document with no `key_high` compiles
  exactly as phase 18’s.
- **One range calculation.** `lay_out_with_overrides(roots_hz, key_high)` owns the pitch-slot grouping, geometric midpoints
  and the one-key-minimum clamp; `lay_out` is its all-`None` case. Duplicate roots keep phase 16’s shared slot/range; an
  override on a slot is stored on its first zone in document order and moves the whole slot.
- **The document’s one new optional field.** `SavedPatchZone.key_high: Option<u8>` with `#[serde(default,
  skip_serializing_if = "Option::is_none")]`. No `SAVE_VERSION` bump, no session-file change. `key_high` on the highest
  pitch slot is ignored at compile; the last slot always ends at key 127.
- **AUTO has two edges.** `low` and `high` each have `-`/`+` and their own `AUTO`; `RangeEdge { Low, High }` is a catalogue
  with `ALL`, derived `index()` and full matches; `Option<u8>` is `None` for AUTO. Editing low writes the previous pitch
  slot’s representative zone’s `key_high`; editing high writes the selected slot’s.
- **One request per gesture.** Trim drag commits on `drag_stopped()`; range/root/level/loop/snap/reset keys commit on the
  press; rename commits on Enter or focus loss; add/remove/delete ask once (delete asks twice). Zone selection writes
  `SharedState::zone` only, not the document. One document write, one `Arc<Patch>` publish per edit.
- **The edit card opens after the patch is adopted.** `Request::EditPatch(name)` resolves and adopts/replaces the selected
  sampler’s patch before `main` opens the card; the card closes itself if the selected device is not a sampler or the
  published patch name no longer matches the open name.
- **Zone edits publish on the selected device only**, like phase 18’s trim; rename follows every device whose `want_patch`
  or playing patch named the old name. Removing a zone changes `patch.json` only; the WAV stays in the folder.
- **The face never reads the disk.** All writes go through `patch_library` path functions called by `main`; the face paints
  the compiled `Arc<Patch>`. Pencil and wave are egui shapes, no font glyph, no image. All ids are derived from catalogues or
  the row name, never a literal drag id.
- **No `_` arm and no `==` on a catalogue.** `RangeEdge`, `Handle`, `TrimKey`, `Request`, `Row`/`CardAnswer`/`EditAnswer`
  written out in full; `ALL` and `index()` derived where they are catalogues.
- **Tests:** panel behaviour through `draw_panel` in `tests/sampler_live.rs` with `tests/common/mod.rs`; path functions in
  `tests/patch_library.rs`; core map in `tests/sampler.rs`; modal sweep in `tests/modal_live.rs`; `tests/no_alloc.rs` green.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **Two zones claiming one key, or a key belonging to none, through an override.** Task 1 and Task 2 —
   `an_override_is_clamped_to_keep_every_zone_one_key`, `a_hand_edited_override_is_clamped_on_load`, and duplicate-root
   parity in `two_zones_on_one_note_share_their_range`.
2. **A duplicate-root slot split by accident.** Task 1 — `every_existing_map_is_the_no_override_case`,
   `a_duplicate_root_slot_takes_its_first_override`.
3. **A rename leaving the folder and document disagreeing, or a device holding a dead name.** Task 4 and Task 5 —
   `rename_moves_the_folder_and_keeps_the_document_agreeing`, `rename_updates_every_device_that_named_the_patch`.
4. **Renaming to the same folded name creating `MY PIANO (2)`.** Task 4 — `renaming_to_the_same_folded_name_is_a_no_op`,
   case/ASCII folding tests.
5. **A range edit that silently clears the wrong edge.** Task 2 and Task 7 — `auto_clears_only_the_selected_edge`,
   `editing_a_key_edge_asks_for_one_boundary_change`.
6. **The pencil missing, or present on a factory patch, or opening the wrong patch.** Task 6 —
   `the_patch_card_offers_a_pencil_on_your_patches_and_not_factory_ones`,
   `clicking_the_pencil_picks_the_patch_and_opens_the_edit_card`, `the_edit_card_closes_if_the_published_patch_changes`.
7. **A zone removal deleting a WAV another zone shares, or leaving the last zone unaddable.** Task 3 and Task 7 —
   `remove_zone_drops_the_entry_leaves_the_wav_and_compiles_the_rest`, and the edit card fits with zero zones/add door.
8. **A file written per frame or the session marked dirty by a patch edit.** Task 5, Task 7 and Task 8 —
   request-count tests through `draw_panel`, and `main` marks dirty only when a rename changes a device’s stored name.
9. **A card that does not fit at 0.65×, a literal drag id, or a font glyph for the pencil.** Task 6, Task 7 and Task 8 —
   `the_edit_card_fits_the_smallest_window`, pencil drawn with `Shape`s, ids from `Handle::index()` / `TrimKey::index()` /
   row name.
10. **A phase-18 trim test deleted instead of moved into the edit card.** All trim tests from `tests/sampler_live.rs` and
    the modal sweep still exist with the edit card and the `TRIM` row gone; `## Progress` records each moved test.

---

### Task 1: The range calculation with boundary overrides in the core

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`

**Interfaces:**
- Consumes: `lay_out`, `midi_to_hz`, `hz_to_midi`.
- Produces:
  - `pub fn lay_out_with_overrides(roots_hz: &[f32], key_high: &[Option<u8>]) -> Vec<(u8, u8)>`.
  - `pub fn pitch_slots(roots_hz: &[f32]) -> Vec<usize>` — maps each input zone to its distinct-pitch slot, the same
    grouping `lay_out` already performs (used by `patch_library::set_zone_range`).
  - `lay_out(roots_hz)` delegates to `lay_out_with_overrides(roots_hz, &vec![None; roots_hz.len()])` (no allocation in
    audio code; this is compile-time data).

**Steps:**

- [ ] **Step 1: Write the failing tests** in `acid-core/tests/sampler.rs`:

```rust
#[test]
fn every_existing_map_is_the_no_override_case() {
    // root sets incl. one, two, eight and both orders; lay_out == lay_out_with_overrides(all None);
    // two_zones_on_one_note_share_their_range still holds.
}

#[test]
fn an_override_moves_the_split_and_its_neighbour() {
    // roots [220.0, 880.0]; key_high [Some(60), None] -> zone 1 high 60, zone 2 low 61, zone 2 high 127.
    // three roots: moving the first slot leaves the second boundary auto.
}

#[test]
fn an_override_is_clamped_to_keep_every_zone_one_key() {
    // 3 slots: setting slot 1 high to 127 clamps to leave slot 2 and slot 3 one key each;
    // setting slot 1 high 0 with 3 slots leaves later slots one key; first low always 0, last high always 127.
}

#[test]
fn an_override_on_the_top_zone_is_ignored() {
    // key_high[last] == Some(60) still answers 127 for the highest-root slot.
}

#[test]
fn a_duplicate_root_slot_takes_its_first_override() {
    // roots [440.0, 440.0], key_high [Some(60), Some(80)] -> both zones (0, 60);
    // key_high [None, Some(80)] -> both zones (0, 80) (first Some in document order).
}
```

- [ ] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test sampler`. Expected: no
  `lay_out_with_overrides` / `pitch_slots`.
- [ ] **Step 3: Implement** the pitch-slot grouping once in `sampler.rs`; `lay_out` and `lay_out_with_overrides` both use
  it. Keep the existing geometry boundary formula untouched; clamp each slot high to
  `prev_high + 1 ..= 127 - remaining_slots` (the last slot is 127), and map the slot range back to every input zone in
  that slot. `pitch_slots` returns each input zone's slot index in pitch-slot order.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-core`.
- [ ] **Step 5: Gates and commit** — `feat(core): an auto map with per-split key overrides`.

---

### Task 2: The document’s `key_high`, the compile path and `set_zone_range`

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Consumes: Task 1’s `lay_out_with_overrides`, `pitch_slots`; `patch_library::{read_document, write_document, compile,
  patch_folder, ToSavedRegion}`.
- Produces:
  - `SavedPatchZone.key_high: Option<u8>` with `#[serde(default, skip_serializing_if = "Option::is_none")]`.
  - `pub enum RangeEdge { Low, High }` with `ALL`, `index()`, full matches.
  - `pub fn set_zone_range(dir: &Path, name: &str, zone: usize, edge: RangeEdge, key: Option<u8>, rate: f32)
    -> Result<Arc<Patch>, ImportError>`.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/patch_library.rs`:

```rust
#[test]
fn an_override_round_trips_through_the_document() {
    // import two zones; set_zone_range High Some(60) on zone 0; reload -> high 60, zone 1 low 61;
    // JSON has "key_high": 60 on zone 0 and omits it on zone 1.
}

#[test]
fn a_hand_edited_override_is_clamped_on_load() {
    // hand-written patch.json with crossing overrides (both 0/127) loads, every zone has >= 1 key,
    // first low 0, last high 127, ranges contiguous; Voice plays it.
}

#[test]
fn set_zone_range_writes_the_document_and_answers_the_patch() {
    // set_zone_range High/Low writes once, answers Arc<Patch> with the new compiled key_low/key_high;
    // Auto clears that edge; low edit writes the previous pitch slot.
}

#[test]
fn auto_clears_only_the_selected_edge() {
    // three zones: override high of slot 0 and high of slot 1; Auto Low on zone 1 clears slot 0's
    // override only, slot 1's stays.
}

#[test]
fn a_duplicate_root_slot_stores_one_override() {
    // two zones same root; set high on the second -> both compile to the same range and only the
    // slot's first zone carries key_high.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** `key_high` (default `None`, omitted from JSON when `None`); `build_zones` collects the
  overrides in document order and calls `lay_out_with_overrides`; `set_zone_range` reads the document, computes
  `pitch_slots`, clears the slot’s override(s), writes the edge (High writes selected slot; Low writes the previous slot
  high as `key.saturating_sub(1)`; fixed ends first low / last high do nothing), compiles once, writes the document and
  answers the compiled patch. Existing auto documents keep emitting no range fields
  (`a_hand_edited_document_cannot_leave_a_gap` stays green). Update every `SavedPatchZone` literal with `key_high: None`.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): override a zone’s key split in its document`.

---

### Task 3: Root, level and removing a zone

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Produces:
  - `pub fn set_zone_root(dir: &Path, name: &str, zone: usize, root_hz: f32, rate: f32)
    -> Result<Arc<Patch>, ImportError>` — rejects non-finite/`<= 0` as `ImportError::BadName`.
  - `pub fn set_zone_level(dir: &Path, name: &str, zone: usize, level: f32, rate: f32)
    -> Result<Arc<Patch>, ImportError>` — clamps `0.0..=1.0`.
  - `pub fn remove_zone(dir: &Path, name: &str, zone: usize, rate: f32) -> Result<Arc<Patch>, ImportError>` —
    out-of-range `ImportError::Missing`; removes the document entry only, leaving WAV files.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/patch_library.rs`:

```rust
#[test]
fn set_zone_root_and_level_round_trip_through_the_document() {
    // set root 330 Hz and level 0.6; reload: document and compiled zone have them; a level outside 0..1 clamps;
    // non-finite root is BadName; root edit re-lays an auto map (boundaries move) but keeps an override.
}

#[test]
fn remove_zone_drops_the_entry_leaves_the_wav_and_compiles_the_rest() {
    // import two zones via add_zone; remove zone 0; document has one zone; both WAV files still exist;
    // remaining zone compiles with its sample; removing the last zone answers a zero-zone patch (silent).
}

#[test]
fn remove_zone_refuses_a_zone_that_is_not_there() {
    // zone index past the end -> ImportError::Missing, document untouched.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the three path functions sharing the read/compile-once/write/answer shape of `set_region`.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): edit a zone’s root and level, and remove a zone`.

---

### Task 4: Rename a patch

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Produces:
  - `pub struct RenamedPatch { pub name: String, pub patch: Arc<Patch> }`.
  - `pub fn rename_patch(dir: &Path, old: &str, typed: &str, rate: f32) -> Result<RenamedPatch, ImportError>`.
  - Folding: `name_from_stem(typed)`; blank/non-printable/factory result → `BadName`; a fold equal to `old` is a no-op
    (no folder move, no `(2)`); a different taken name uses `free_patch_name(dir, &wanted)`.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/patch_library.rs`:

```rust
#[test]
fn rename_moves_the_folder_and_keeps_the_document_agreeing() {
    // import PIANO; rename_patch(OLD "PIANO", typed "Electric Piano"); folder ELECTRIC PIANO exists,
    // PIANO gone; patch.json name == ELECTRIC PIANO; list_patches has the new name; patch.name matches;
    // samples still load.
}

#[test]
fn rename_a_taken_name_lands_beside_with_the_suffix() {
    // two patches, rename one to the other's name -> lands "OTHER (2)"; RenamedPatch.name == "OTHER (2)".
}

#[test]
fn rename_refuses_a_factory_or_invalid_name() {
    // typed "SAMPLER INIT" or "??" or "   " -> BadName; old folder untouched.
}

#[test]
fn renaming_to_the_same_folded_name_is_a_no_op() {
    // typed "my piano" folds to PIANO == old; no "(2)", folder still PIANO, document name PIANO.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** `rename_patch` with the failure ordering left to the builder (prefer moving the folder then
  writing the document, restoring the folder on a write error). Refuse `sampler_patches::ships(old)` and shipped folded
  names before touching disk; no-op returns the existing compiled patch after ensuring `name == old`.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): rename a patch folder and document together`.

---

### Task 5: Requests, `main` arms and the rename fan-out seam

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `rust/crates/acid-app/src/main.rs`,
  `rust/crates/acid-app/src/sampler_patches.rs`
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: Task 2–4 path functions, `patch_library::RangeEdge`, `patch_library::RenamedPatch`, `sampler_patches::land_import`.
- Produces:
  - `device::Request` variants: `RenamePatch { old: String, typed: String }`,
    `SetZoneRange { zone: u8, edge: RangeEdge, key: Option<u8> }`, `SetZoneRoot { zone: u8, root_hz: f32 }`,
    `SetZoneLevel { zone: u8, level: f32 }`, `RemoveZone { zone: u8 }`; `Request` keeps `PartialEq` only.
  - `sampler_patches::land_rename(rack: &crate::device::Rack, old: &str, renamed: &RenamedPatch) -> usize`: for every
    device whose `want_patch() == Some(old)` sets `Some(renamed.name)` and whose published patch name is `old` calls
    `set_patch(Arc::clone(&renamed.patch))`; answers how many devices it touched.
  - `main`: edit arms call the path functions and publish on the selected device with `set_patch` (not `adopt_patch`), then
    notice `"edited ZONE N"` / `"removed ZONE N"` or the error; `RenamePatch` calls `rename_patch`,
    `sampler_patches::land_rename`, refreshes the list, marks dirty only if any device changed name, and notices
    `renamed OLD to NEW`. (`EditPatch` and opening the edit card arrive with Task 6 so this task compiles without the edit
    card; `AddZoneToPatch` already leaves any open card up.)

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/mixer.rs`:

```rust
#[test]
fn a_renamed_patch_follows_every_device_that_named_it() {
    // two sampler devices both naming/playing PIANO; land_rename(rack, "PIANO", renamed) -> 2;
    // both want_patch == new name and published patch name == new name; a third unrelated sampler unchanged.
}

#[test]
fn a_zone_edit_reaches_the_selected_machine() {
    // import patch, land_import/state set, set_zone_root then set_patch -> published zone root is new;
    // Arc::ptr_eq shows the answered patch is what was published, no second compile.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the request variants, `land_rename`, and the `main` arms (written out in full — no `_`). Keep
  `TrimZone` and the new edit arms using the same publish/notice/error pattern.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test mixer`.
- [ ] **Step 5: Gates and commit** — `feat(panel): patch edits and renames reach the machine`.

---

### Task 6: The pencil, the picker card and opening the edit card

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `rust/crates/acid-app/src/ui/mod.rs`,
  `rust/crates/acid-app/src/ui/tips.rs`, `rust/crates/acid-app/src/ui/dispatch.rs`, `rust/crates/acid-app/src/device.rs`,
  `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `rust/crates/acid-app/tests/modal_live.rs`

**Interfaces:**
- Produces:
  - `device::Request::EditPatch(String)`; `main`'s arm resolves/adopts the patch (or notices `"the stream is not open yet"`
    / the resolve problem) and then calls `panel.open_edit_card(&name)`.
  - `sampler_panel::CardAnswer::Edit(String)` (pencil), `EditState` (open patch name, scroll, rename field, handle,
    preview, last loop, rate, delete armings) and `PanelState::sampler_edit: Option<EditState>`;
    `PanelState::open_edit_card(&mut self, name: &str)`, `close_edit_card(&mut self)`.
  - `pub fn pencil_rect(row: Rect, s: f32) -> Rect` for tests/hit rect.
  - `sampler_panel::edit_card(ui, state, shared, panel, s) -> Option<EditAnswer>` shell (title/`RENAME`, zone list
    placeholder, `DELETE PATCH`, `CLOSE`); `EditAnswer` maps in `ui/mod.rs` to `Request`s.
  - Patch card rows become `Row::Factory`, `Row::Yours`, `Row::NewFromWav`; `TRIM`/`ADD A ZONE`/`DELETE` leave it.
- **Pencil**: drawn with egui `Shape`s at `pencil_rect`; only `Row::Yours` rows have one; `Edit` tip; clicking row still
  returns `Play`, clicking pencil returns `Edit(name)`.
- **Open flow**: `ui/mod.rs` maps `CardAnswer::Edit(name)` to `Request::EditPatch(name)`; `EditPatch` in `main` adopts the
  patch then calls `panel.open_edit_card(&name)`. The card closes itself when the selected device is not a sampler or
  `shared.patch()?.name != state.patch_name`.
- **State replacement**: `sampler_trim*` fields leave `PanelState`; `put_cards_away`, `a_card_is_up`, `dispatch::escape`
  and `modal_live.rs` include `sampler_edit`; Escape inside the rename field cancels the field first.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/sampler_live.rs` (and update `modal_live.rs`):

```rust
#[test]
fn the_patch_card_offers_a_pencil_on_your_patches_and_not_factory_ones() {
    // user patch row: pencil painted/drawn and clickable; factory row: no pencil rect / no EDIT tip.
}

#[test]
fn clicking_the_pencil_picks_the_patch_and_opens_the_edit_card() {
    // click row -> Request::SetPatch; click pencil -> Request::EditPatch("MY PIANO");
    // PanelState::open_edit_card("MY PIANO") shows EDIT + name + RENAME; a mismatched shared patch closes the card.
}

#[test]
fn the_patch_card_has_no_trim_add_zone_or_delete_rows() {
    // painted card text has NEW PATCH FROM A SAMPLE and not TRIM/ADD A ZONE; DELETE only in edit card.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the `EditPatch` request/main arm, the pencil geometry/paint/click, patch card cleanup,
  `EditState`/`open_edit_card`/`close_edit_card`, edit-card shell + rename field,
  `Control::SamplerEdit`/`Rename`/`DeleteZone`/`DeletePatch`/`AddZone` tips, `ui/mod.rs` request mapping and
  `dispatch::escape` handling, modal sweep update.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live`.
- [ ] **Step 5: Gates and commit** — `feat(panel): a pencil on your patches opens the edit card`.

---

### Task 7: The zone editor — list, selection, range, root and level

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `rust/crates/acid-app/src/ui/mod.rs`,
  `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`

**Interfaces:**
- Produces: `edit_card` zone list rows (fixed-height wheel window), selection writes `shared.set_zone(index as u8)`;
  `+ ADD A ZONE` → `EditAnswer::AddZone` → existing `Request::AddZoneToPatch`; `DELETE ZONE` two-click →
  `EditAnswer::RemoveZone(zone)`; `DELETE PATCH` two-click → `EditAnswer::DeletePatch(name)`;
  `RANGE low/high` four steppers + two `AUTO` keys → `EditAnswer::SetZoneRange { zone, edge, key: Option<u8> }`;
  `ROOT -/+` → `EditAnswer::SetZoneRoot { zone, root_hz }`; `LEVEL -/+` → `EditAnswer::SetZoneLevel { zone, level }`.
  Root step is `root_hz * 2^(±1/12)`, level step `0.05` clamped; range stepper ±1 key, fixed ends no-op.
- Add `Control` entries for the pencil/rename/range/root/level steppers, `AUTO`, add/delete zone, delete patch.
- `main` arms already exist from Task 5; `ui/mod.rs` maps `EditAnswer` to them; a failure clears preview and notices.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `tests/sampler_live.rs`:

```rust
#[test]
fn the_edit_card_lists_zones_and_selects_the_shared_zone() {
    // three-zone user patch; rows painted in document order; click row 2 -> shared.zone() == 1; ZONE knob reads it back.
}

#[test]
fn editing_a_key_edge_asks_for_one_boundary_change() {
    // click HIGH - -> one Request::SetZoneRange { zone: 0, edge: High, key: Some(high - 1) };
    // click HIGH AUTO -> key None; click LOW + -> edits previous slot's high; one request per click only.
}

#[test]
fn root_and_level_steppers_ask_for_one_edit_per_press() {
    // ROOT + -> root_hz * 2^(1/12) within epsilon; LEVEL - -> level - 0.05; one request per press.
}

#[test]
fn deleting_a_zone_takes_two_clicks_and_leaves_the_wav() {
    // first DELETE ZONE arms only; second asks RemoveZone(selected); with one zone left it still asks;
    // after removal the edit card handles zero zones and still offers ADD A ZONE.
}

#[test]
fn the_edit_card_lists_a_zero_zone_patch_and_accepts_a_zone() {
    // empty zones -> no zone rows, RANGE/ROOT/LEVEL/trim disabled/absent, ADD A ZONE present.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the zone-list window and controls using `Patch.zones` (compiled ranges/roots/levels), the
  `RangeEdge` steppers/AUTO, root/level steppers, two-click arms, tips, and exact `EditAnswer` mapping. The range readout
  is read from `zone.key_low`/`zone.key_high`, never re-derived in the view.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live`.
- [ ] **Step 5: Gates and commit** — `feat(panel): the zone editor — select, add, remove, range, root and level`.

---

### Task 8: Fold the trim card into the edit card, and the 0.65× fit

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `rust/crates/acid-app/src/ui/mod.rs`,
  `rust/crates/acid-app/src/ui/dispatch.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `rust/crates/acid-app/tests/modal_live.rs`

**Interfaces:**
- Consumes: Task 6/7 `edit_card`/`EditState`; phase 18’s `Handle`, `TrimKey`, wave drawing, drag/key gestures.
- Produces: the edit card’s lower wave/readout/`- + SNAP LOOP RESET CLOSE` section for the selected zone; removes the
  phase-18 `trim_card`, `CardAnswer::OpenTrim`/`Trim`, `PanelState::sampler_trim*`, and `Control` duplicates if any.
  `Handle` and `TrimKey` remain the catalogues; their interactions keep `Id::unique(("trim-handle", Handle::index()))` and
  `"trim-key-{}"`. Drag/keys use `EditState.preview/last_loop/rate`; one request per gesture unchanged.

**Steps:**

- [ ] **Step 1: Move, do not delete, the phase-18 trim tests** in `tests/sampler_live.rs` onto the edit card:
  `dragging_the_start_handle_moves_the_start`, `the_period_keys_move_by_one_period`,
  `snap_moves_a_loop_handle_to_a_rising_crossing`, `loop_toggles_without_losing_the_pair`,
  `dragging_commits_once_and_not_once_a_frame`, `dragging_commits_at_the_release_position`,
  `turning_the_loop_off_keeps_a_visible_selection`, `snap_cannot_collapse_a_region_or_drop_its_loop`,
  `reset_restores_the_region_the_import_recorded`,
  `the_trim_card_keeps_the_running_rate_when_the_stream_fails`,
  `every_handle_in_the_catalogue_is_shown_when_it_applies` — plus the new fit test. (The old patch-card TRIM tests
  `the_patch_card_offers_trim_for_your_own_patch` and `a_factory_patch_has_no_trim_row` become the Task 6 pencil tests;
  `the_trim_card_fits_the_smallest_window` becomes `the_edit_card_fits_the_smallest_window`; the patch_library tests
  `reset_region_matches_the_import_for_a_capped_long_recording` stay in `patch_library.rs` unchanged.)

```rust
#[test]
fn the_edit_card_fits_the_smallest_window() {
    // DESIGN_SIZE * 0.65, long patch name, three zones, zero zones: every layout rect inside panel,
    // no overlaps among title/zone window/range/root/level/wave/readout/keys/delete/close;
    // every painted text rect inside the panel; key labels and RENAME/AUTO present.
}
```

- [ ] **Step 2: Run and watch them fail** (missing edit-card trim interaction / old trim card still referenced).
- [ ] **Step 3: Implement** the wave/readout/trim keys inside `edit_card` for `shared.zone()` selected zone; delete the
  old trim card and its state/answers; update `ui/mod.rs` mapping and `modal_live.rs` (only `edit` card, no trim card);
  keep the wave/key geometry within the card at 0.65× (measure the vertical split; scroll the zone list, never the whole
  card).
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live && cargo test -p
  acid-core --test voice_trim`.
- [ ] **Step 5: Gates and commit** — `feat(panel): the edit card owns the wave and trim for the selected zone`.

---

### Task 9: The book and the pictures

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, `docs/guide/src/img/sampler-card.png`,
  `docs/guide/src/img/sampler-edit.png` (new), `EAR_TESTING.md`

**Steps:**

- [ ] **Step 1: The prose.** Page 26 turns `### Trimming a zone` into `### Editing a patch of your own`: the pencil on your
  patch rows, starting a new patch, `EDIT`, `RENAME`, the zone list and `+ ADD A ZONE`/`DELETE ZONE`, `ROOT`/`LEVEL`,
  `RANGE` with `AUTO` and the auto-map-override sentence (the map stays gapless; duplicate roots share a slot), then the
  trim section. State that deleting a zone leaves the WAV, a trim/zone edit stays in the patch document and is not carried
  by re-importing the file, a factory patch has no pencil, a song file naming an old patch name must be re-picked after a
  rename. `20-reference.md` gains the pencil/edit-card/rename/zone gestures. `EAR_TESTING.md` gains two items: an override
  split changing which zone a key plays, and a renamed patch still playing under its new name.
- [ ] **Step 2: The pins.** `check.sh` gains `EDIT`, `RENAME`, `AUTO` and the range sentence (rewrapped one line each).
  `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: The pictures.** Through `img/README.md`'s procedure (`AGENTS.md`: display 2000×1400, window 1960×1340, a
  fresh `TAKKA_ACID_DATA_DIR`, a seeded user patch, pointer parked): retake `sampler-card.png` (no `TRIM` row, pencil on
  your patch rows) and take `sampler-edit.png` with the edit card open showing zones, range/root/level and the wave.
  Read each grab back, update both rows in `img/README.md`, including the state and clicks.
- [ ] **Step 4: Gates and commit** — `docs(guide): the patch editor — a pencil, zones and a range you can override`.

---

### Task 10: The review

- [ ] Dispatch a fresh read-only reviewer over `git diff main..HEAD` with `AGENTS.md`, the plan’s **Files**/**Interfaces**
  blocks, **Review Focus** and the plan’s Progress rulings. It reports; it does not edit. Fix what it finds with
  RED→GREEN tests, record each finding and ruling in `## Progress`, run all four gates, then open the PR. No self-review
  fallback (`AGENTS.md`); ask the player before pushing/opening/merging.

---

## Non-goals

- **No factory-patch editing / `SAVE AS MY PATCH`**; factory rows have no pencil.
- **No free-form key ranges, gaps or overlaps**; overrides move a partition slot’s boundary.
- **No zone/sample reordering**, no sample-file deletion on zone removal, no shared sample pool.
- **No sample processing, slicing, velocity layers, per-zone sends or new formats.**
- **No `SAVE_VERSION` bump**, no session-field change, no song-file rewrite on rename.
- **No font glyphs or waveform/pencil images.**

## Progress

- **Base:** `main` at `bb58033` ("Phase 18 — the trim (#38)"); planning commit `6983f88` cherry-picked onto branch `phase-19-the-patch-editor`.
- **Rulings carried in from the design:** pencil per owned patch row, edit card, boundary overrides on the auto map with
  `AUTO` per edge, rename in the edit card with free-name `(2)` suffix, zone edits publish on the selected device, remove
  zone changes the document only (WAV stays), hand-edited overrides clamp, duplicate roots keep one shared slot.
- **Builder-check questions settled in the design:** duplicate roots share one pitch slot and its override; each range
  edge has its own `AUTO`; the card opens from `main` after `EditPatch` adopts the patch and closes on mismatch; rename
  folds through `name_from_stem` with a same-name no-op; `DELETE ZONE` leaves the WAV; zone edits are selected-device-only.
- **Task 1 — the range calculation with overrides.** `lay_out_with_overrides` + `pitch_slots` in `acid-core::sampler`;
  `lay_out` delegates to the all-`None` case; tests for auto parity, moved boundary, clamping, top-zone ignore and duplicate
  slots. Gates green. Ruling: the plan's duplicate-root test used a lone `[440,440]` slot expecting `(0,60)`, which
  contradicts "last slot is 127"; it now puts the duplicate slot below `880 Hz` and asserts a lone top slot stays `(0,127)`.
- **Task 2 — the document's `key_high` and `set_zone_range`.** `SavedPatchZone.key_high: Option<u8>` omitted when `None`,
  `RangeEdge { Low, High }` with `ALL`/`index()`, `build_zones` through `lay_out_with_overrides`, `set_zone_range` for
  High/Low/AUTO with shared-slot representative and fixed ends. Tests round-trip, hand-edited clamp, duplicate slot, AUTO
  clears one edge. Ruling: duplicate-root slot test also uses `[440,440,880]` for the same fixed-top reason.
- **Task 3 — root, level, remove zone.** `set_zone_root` (finite/positive → `BadName`), `set_zone_level` (clamped), `remove_zone`
  (document entry only, WAV stays, zero-zone patch allowed, `Missing` past the end). Gates green.
- **Task 4 — rename a patch.** `RenamedPatch` + `rename_patch` folding through `name_from_stem`, refusing factory/blank,
  same-fold no-op, collision via `free_patch_name`. Rulings: folder moves first then document write, restoring the folder on a
  write error; the plan's same-fold test types `"piano"` (a true case-only fold) because `"my piano"` folds to `MY PIANO`.
- **Task 5 — requests, main arms and rename fan-out.** `EditPatch` arrives Task 6; `RenamePatch`, `SetZoneRange/Root/Level`,
  `RemoveZone`; `land_rename` follows every device naming the old patch; `main` edits publish `set_patch` and notice
  `edited ZONE N` / `removed ZONE N` (1-based), rename refreshes the list and marks dirty only when a device's stored name
  changed. Ruling: missing `kit_rate` on rename says `the stream is not open yet`; a no-op rename marks clean.
- **Task 6 — pencil, picker card and edit-card shell.** `Request::EditPatch` resolves/adopts then opens; pencil drawn with
  egui shapes at `pencil_rect`, EDIT tip, pencil on owned rows only; patch card rows are Factory/Yours/NewFromWav with no
  TRIM/ADD A ZONE/DELETE; edit card shell with `EDIT <name>`, RENAME field (Enter/blur commits once, Escape cancels),
  DELETE PATCH two-click, CLOSE; modal sweep gained edit and kept trim until Task 8. Rulings: EditPatch marks session dirty
  like SetPatch; rename updates the open edit card name so it follows and stays open; edit_card also guards factory names;
  geometry chosen (`EDIT_WIDTH` 0.62/min 420, 3 zone rows, wave 208 design before measurement) then measured in Task 8.
- **Task 7 — the zone editor.** Fixed 3-row wheel-scrolled list with shared `ZONE` selection and per-zone preview reset;
  `+ ADD A ZONE`, two-click `DELETE ZONE` (removal leaves card open, zero zones keeps add door), four range steppers + two
  `AUTO` keys with fixed-end guards from compiled keys, ROOT ±semitone, LEVEL ±5% clamped, readouts from compiled zones,
  10 new tip controls. Rulings: root readout `note + rounded Hz`, level integer percent; fixed ends read from compiled range;
  zone change resets preview/loop/delete-zone arming.
- **Task 8 — trim folded into the edit card.** Wave/four handles/readout/six keys moved into `edit_card` using `EditState`
  preview/last_loop/rate; `trim_card`, `TrimLayout`, `CardAnswer::Trim`, `sampler_trim*` and the trim modal rung removed;
  `main.rs` TrimZone error clears edit preview; all phase-18 trim tests moved onto the edit card and `the_trim_card_fits_the_smallest_window`
  became `the_edit_card_fits_the_smallest_window`; modal sweep has nine cards (edit, no trim). **Measured at 0.65×:**
  panel 637×435.5, edit card 394.9×338 screen px (607.6×520 design), 3 visible zone rows, wave 190.0 design / 123.5 screen px
  high; every leaf rect inside the card with no overlaps, three-zone/long-name and zero-zone painted inside panel. Ruling:
  Task 8's Files block omitted `main.rs`, whose one removed `sampler_trim_preview` reference had to go.
- **Task 9 — the book and the pictures.** Page 26's `### Trimming a zone` became `### Editing a patch of your own` with the
  pencil, `EDIT`, `RENAME`, zone list/add/remove/delete, `ROOT`/`LEVEL`, `RANGE`/`AUTO` and the range sentence, trim, WAV/limits;
  page 20 reference updated; `check.sh` pins `EDIT`, `RENAME`, `AUTO`, `DELETE ZONE`, `DELETE PATCH` and the range sentence
  (old `TRIM` pin removed), `./docs/guide/check.sh` → `guide: ok`; `EAR_TESTING.md` items 15-17 now name the edit card and
  added 18 (override split) and 19 (renamed patch plays under its new name). Screenshots retaken/added on `Xvfb :86`
  2000×1400 / window 1960×1340 with fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-19` holding a hand-written two-zone
  `GUIDE PAD`: `sampler-card.png` (pencil on the owned row, no TRIM/ADD A ZONE/DELETE) and new `sampler-edit.png` (edit
  card with zones, range/root/level, wave and keys); both read back before installing and `img/README.md` rows updated.
- **Builder-check answers:** `DELETE PATCH` sits in the actions row beside `+ ADD A ZONE` and `DELETE ZONE`; the request
  grouping is one `Request` per edit arm (`RenamePatch`, `SetZoneRange/Root/Level`, `RemoveZone`) plus `EditPatch`, with
  `EditAnswer` mapping; the zone list shows index/range/root/level and no sample stem (`Patch` carries no source, so adding
  it did not earn its place); root reads nearest note + rounded Hz and level integer percent; rename moves folder then
  document with rollback on write error; readouts and fit geometry measured in Task 8.
- **Task 10 — the branch review.** A fresh read-only subagent reviewed `git diff main..HEAD` against AGENTS.md, the plan's
  Files/Interfaces blocks and all ten Review Focus items (model `deepseek/deepseek-v4-pro`). No Critical. Findings and
  resolutions: **Important** — the page-20 sampler gesture table still described the removed `ADD A ZONE`/`TRIM`/`DELETE`
  rows and trim card; rewritten to the pencil, `EDIT`/`RENAME`, `ZONE` rows, `ADD A ZONE`/`DELETE ZONE`/`DELETE PATCH`,
  `RANGE`/`AUTO`, `ROOT`/`LEVEL` and edit-card `CLOSE`, and `check.sh` gained negative guards for `` `TRIM` `` and
  `trim card` plus a direct range-sentence check (`./docs/guide/check.sh` → `guide: ok`). **Minor** — a duplicated
  `SavedPatchZone` doc-comment line removed. **Minor** — `EditPatch` marked the session dirty only on a successful resolve
  while `SetPatch` marks unconditionally; hoisted `self.panel.dirty = true` beside `set_want_patch` for parity (main is a
  binary with no unit seam, so covered by the same convention as SetPatch rather than a new test). **Minor** — rename on
  blur was untested; added `renaming_commits_when_the_field_loses_focus` (clicks outside after typing) — it passed against
  the existing `lost_focus` handling, confirming the hazard was untested rather than present. The reviewer declined to
  judge the PNG contents (the executor read both grabs back before installing and verified each against its img/README
  row), the exact egui focus timing (now pinned by the new blur test), and the gates (the executor ran `cargo test
  --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `./docs/guide/check.sh`
  all green after the fixes). No extra work found; the branch is ready for the player's push/PR decision.
