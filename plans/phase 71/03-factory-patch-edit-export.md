# Factory Patch Edit and Export Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let every sampler patch row open an edit; factory rows export an unsaved, renameable copy into
`Your Patches` so the player can inspect/tweak it and name it before `SAVE` lands it in their custom bank.

**Architecture:** Add `pending` drafts and a factory-copy builder in `patch_library` (staging under
`patches/<KIND>/.drafts/`, WAV copies from `sampler_patches::POOL`, explicit key-range overrides preserved). `main`
forks on `Request::EditPatch` for factory names, opens the edit card with the rename field focused, restores the
factory patch on cancel, and lands the copy into `Your Patches` on save. The sampler card's pencil becomes available on
every row.

**Tech Stack:** Rust workspace (`acid-app`), egui/eframe live tests, existing patch draft/edit-card flow.

**Spec:** [`docs/superpowers/specs/2026-12-31-factory-patch-edit-design.md`](../../docs/superpowers/specs/2026-12-31-factory-patch-edit-design.md)

## Global Constraints

- Save format (`SAVE_VERSION`, `SavedState`/`SavedDevice` fields) unchanged; factory patches remain code and are never
  written. A pending copy must not be visible in `Your Patches` or `list_patches` until `SAVE`.
- No new font glyphs, no `_` arms on catalogue enums, one catalogue per fact, no `pub fn` without a caller; one test
  harness in `tests/common/mod.rs`.
- Copy fidelity: every factory zone's key range, root, level, loop flag, sample PCM and the patch launch tone survive
  the export; factory-name refusal in rename stays.
- Gates: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Do not take screenshots; the guide/screenshot task is separate.

## Review Focus

- **Cancel leaves no bank entry:** opening a factory copy and cancelling removes `.drafts/<factory>` and leaves
  `list_all_patches`/`list_patches` unchanged; device returns to the factory patch and wanted name.
- **Rename before SAVE:** typing a name in the focused rename field commits to the draft title; `SAVE` lands the folder
  under that name (or next free collision name) and not the suggested auto name; renaming to a factory name is refused.
- **Split/kits fidelity:** exported patches with explicit key boundaries (e.g. `BASS AND LEAD`, `CHOIR SPLIT`,
  percussion kits) keep exact `key_low`/`key_high`, roots, levels and loop flags, not a re-derived geometric map.
- **Save then cancel/edit again:** after the first SAVE, further edits/cancel restore the saved copy, not the factory
  original; a second SAVE writes in place.
- **Delete on a pending copy:** `DELETE PATCH` discards the pending folder/draft without touching a banked folder.

---

### Task 1: Pending factory-copy drafts and editable pencil on every row

**Files:**
- Modify: `rust/crates/acid-app/src/sampler_patches.rs` (`spec`, `pool_entry`)
- Modify: `rust/crates/acid-app/src/patch_library.rs` (`PatchDraft::pending`, `open_factory_draft`,
  `free_copy_name`, `draft_discard`, `save_draft`, tests)
- Modify: `rust/crates/acid-app/src/main.rs` (`EditPatch`, `open_factory_draft_card`, `DraftSlot`, cancel/save/delete)
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` (`EditState` rename-focus path, editable predicate/tips)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (`SamplerEdit` text)
- Test: `rust/crates/acid-app/tests/patch_library.rs`, `rust/crates/acid-app/tests/sampler_live.rs`,
  `rust/crates/acid-app/tests/device_box_live.rs` or `patch_filter_live.rs` as appropriate; main unit tests

**Interfaces:**
- `sampler_patches`:
  ```rust
  pub fn spec(name: &str) -> Option<&'static PatchSpec>;
  pub fn pool_entry(name: &str) -> Option<&'static PoolEntry>;
  ```
  derived from the existing `all_patches()`/`POOL` tables.
- `patch_library::PatchDraft` adds `pub pending: bool`; existing constructors (`open_draft`, `import_sample`,
  `add_zone`, `draft_stage_zone` paths) set `pending: false`.
- `patch_library::open_factory_draft(dir: &Path, factory: &str, rate: f32) -> Result<PatchDraft, ImportError>`:
  - requires `sampler_patches::spec(factory)`; creates/clears `dir/.drafts/<factory>/` (hidden from `list_patches`,
    which only sees child folders with `patch.json`);
  - writes each unique `PoolEntry.bytes` used by the spec as `<pool-name>.wav` (reuse once per pool name);
  - builds `SavedPatch { name: free_copy_name(dir, factory), zones, launch: spec.launch }` with each zone's source
    `<pool-name>.wav`, `root_hz`, `level`, `looped`, `region: None`, and `key_high` overrides so the compiled copy
    reproduces the factory zone's exact `key_low..=key_high` (store `Some(zone.key_high)` on the first zone of each
    non-top pitch slot whose `key_high != 127`; omit on the top slot). Writes `patch.json`; compiles at `rate`; returns
    a `PatchDraft { name: suggested, folder: draft_folder, saved: document.clone(), document, staged: vec![], dirty:
    true, pending: true }`.
  - `free_copy_name(dir, factory)` tries `format!("{factory} ({n})")` for n = 2.. while `sampler_patches::ships` or
    `dir.join(candidate).exists()`.
  - `draft_discard`: if `pending`, `remove_dir_all(&draft.folder)` (and ignore missing); else existing staged-file
    removal.
  - `save_draft`: if `draft.pending || name != old`, `land_document(dir, &draft.folder, &mut draft.document, &name)`;
    set `draft.pending = false`; existing compile/update behavior.
- `main`: `Request::EditPatch(name)`:
  - if `sampler_patches::ships(&name)`: `open_factory_draft(&dir, &name, rate)`; keep the factory compiled patch as the
    cancel original (`sampler_patches::named(&name, rate)`); set device wanted patch to the factory name (copy not yet
    banked), adopt the copy original (same sound), open edit card with `dirty = true`, name = suggested copy name, and
    set `EditState.renaming = Some(suggested)` + `rename_focus = true` so the player can type/confirm their own name
    before SAVE. Store `DraftSlot { draft, original: factory_patch, device, restore_name: factory_name }`.
  - else existing user-draft path with `restore_name = name`.
  - `cancel_patch_draft`: after `draft_discard`, restore `slot.original` and `set_want_patch(Some(slot.restore_name))`;
    refresh patch-card/patch list (`patch_card.refresh`/`sampler_refresh`) if a pending copy was discarded; keep notice.
  - `save_patch_draft`: remember `was_pending = slot.draft.pending`; after `save_draft`, skip `land_rename` when
    `was_pending` (new copy), set `slot.restore_name = saved.name`, `slot.original = saved.patch`, refresh banks, keep
    existing notices/behavior; after save subsequent rename uses existing `land_rename`.
  - `Request::DeletePatch(name)`: when the open draft is pending for this device/name, call `cancel_patch_draft` with a
    "discarded copy" notice and do not call `delete_a_patch`.
- `ui/sampler_panel.rs`:
  - shared card adapter `editable` predicate returns true for every row; clicking pencil on factory sends
    `PatchAnswer::Edit { bank, name }` -> `CardAnswer::Edit(name)`.
  - `EditState` gains `pub fn open_with_rename(name: &str, device: usize) -> Self` (or `EditState::open` + set
    `renaming=Some(name)`, `rename_focus=true`) used by the factory-copy path; `edit_card` already refuses factory
    names via `ships(&patch.name)`, which stays for genuine factory patches; pending copy names are not factory
    names so render normally.
  - `tips::Control::SamplerEdit` text updated: every patch has the pencil; a factory patch is copied to `Your Patches`
    first, and `RENAME` can name it before `SAVE`.

- [ ] **Step 1: Write failing tests**

In `tests/patch_library.rs` add:
```rust
#[test]
fn factory_patch_exports_to_a_pending_copy_with_exact_zones_and_samples() {
    for spec in sampler_banks::all_patches() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("patches/SAMPLER");
        std::fs::create_dir_all(&dir).unwrap();
        let rate = 48_000.0;
        let draft = patch_library::open_factory_draft(&dir, spec.name, rate)
            .unwrap_or_else(|e| panic!("{}: {e}", spec.name));
        assert!(draft.pending, "{} is pending", spec.name);
        assert_eq!(draft.document.name, format!("{} (2)", spec.name));
        assert!(!patch_library::list_patches(&dir).iter().any(|n| n == &draft.document.name));
        let original = sampler_patches::named(spec.name, rate).unwrap();
        let copy = patch_library::draft_patch(&draft, rate);
        assert_eq!(original.zones.len(), copy.zones.len(), "{}", spec.name);
        for (a, b) in original.zones.iter().zip(&copy.zones) {
            assert_eq!((a.key_low, a.key_high, a.looped()), (b.key_low, b.key_high, b.looped()), "{}", spec.name);
            assert!((a.root_hz - b.root_hz).abs() < 1e-4, "{} root", spec.name);
            assert!((a.level - b.level).abs() < 1e-4, "{} level", spec.name);
            assert_eq!(a.sample.len(), b.sample.len(), "{} sample length", spec.name);
        }
        assert_eq!(original.launch, copy.launch, "{} launch", spec.name);
        // cancel removes the staging folder and reveals nothing in the bank
        let mut draft = draft;
        patch_library::draft_discard(&mut draft);
        assert!(!draft.folder.exists(), "{} draft folder removed", spec.name);
        assert!(patch_library::list_patches(&dir).is_empty());
    }
}

#[test]
fn a_factory_copy_can_be_renamed_and_saved_into_the_bank() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("patches/SAMPLER");
    std::fs::create_dir_all(&dir).unwrap();
    let rate = 48_000.0;
    let mut draft = patch_library::open_factory_draft(&dir, "GRAND PIANO", rate).unwrap();
    let suggested = draft.document.name.clone();
    patch_library::draft_rename(&mut draft, &dir, "my stage piano").unwrap();
    assert_eq!(draft.document.name, "MY STAGE PIANO");
    assert!(!dir.join(&suggested).exists(), "nothing written before SAVE");
    let saved = patch_library::save_draft(&mut draft, &dir, rate).unwrap();
    assert_eq!(saved.name, "MY STAGE PIANO");
    assert!(!draft.pending);
    assert!(dir.join("MY STAGE PIANO/patch.json").is_file());
    assert!(!draft.folder.starts_with(dir.join(".drafts")));
    assert_eq!(patch_library::list_patches(&dir), vec!["MY STAGE PIANO".to_string()]);
    // factory name still refused, and a taken (2) folder pushes the suggestion to (3)
    std::fs::create_dir_all(dir.join("GRAND PIANO (2)")).unwrap();
    let mut second = patch_library::open_factory_draft(&dir, "GRAND PIANO", rate).unwrap();
    assert_eq!(second.document.name, "GRAND PIANO (3)", "skips both factory and existing (2)");
    assert!(patch_library::draft_rename(&mut second, &dir, "GRAND PIANO").is_err());
}
```
(Adapt paths/imports to existing test helpers; the first test also checks every factory patch's ranges survive, including
splits and kits, and that the staged WAV bytes match the pool entries.) Add a main-bin unit test or live test for the
pending-copy `CANCEL` restoring the factory patch and wanted name and `.drafts` removal, `SAVE` setting the wanted patch
to the renamed copy, and `DELETE PATCH` discarding a pending copy. In `tests/sampler_live.rs` add a live card test:
open sampler card, pencil click on a factory row (`GRAND PIANO`) emits `Request::EditPatch("GRAND PIANO")`; then call
the panel edit-card open-with-rename path (`EditState`/`PanelState` helper used by main) and assert the rename field
is present/focused in the painted card and `SAVE` is lit.

- [ ] **Step 2: Run focused tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test patch_library --test sampler_live` (and the new main test).
Expected: FAIL — `open_factory_draft`, `pending`, rename path or pencil do not exist.

- [ ] **Step 3: Implement the factory-copy draft, main routing and UI pencil/rename**

Implement the Interfaces above. Keep existing user patch draft behavior unchanged (`pending` false); ensure
`list_patches`/`list_all_patches` ignore `.drafts`, `fold_rename` still refuses factory names, and `CANCEL`/`SAVE`/
`EDIT`/`DELETE PATCH` flows restore/normalize state exactly as described. Update `tips::Control::SamplerEdit` copy.

- [ ] **Step 4: Run focused tests and all gates**

Run: `cd rust && cargo nextest run -p acid-app --test patch_library --test sampler_live --test sample_browser_live`,
then `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 5: Update Progress and commit**

Add Task 1 evidence to `## Progress` and commit:
```bash
git add rust/crates/acid-app/src/sampler_patches.rs rust/crates/acid-app/src/patch_library.rs rust/crates/acid-app/src/main.rs rust/crates/acid-app/src/ui/sampler_panel.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/tests/patch_library.rs rust/crates/acid-app/tests/sampler_live.rs "plans/phase 71/03-factory-patch-edit-export.md"
git commit -m "feat(sampler): export factory patches to renameable custom copies"
```

## Progress

- Design approved in conversation: pencil on every row; factory copy stages under `.drafts/`, opens with rename field
  focused, `SAVE` lands it in `Your Patches`, `CANCEL` discards it.
- Task 1: `sampler_patches` gained `spec(name)` and `pool_entry(name)` (with `named`/`launch`/`ships`/`zone_count`
  reading through `spec`). `PatchDraft` gained `pending`: `free_copy_name` skips factory names and existing folders;
  `open_factory_draft` clears/creates `dir/.drafts/<factory>/`, stages each unique pool recording verbatim as
  `<pool>.wav`, builds zones with `region: None`, `looped` and per-pitch-slot `key_high` overrides preserving every
  factory range, writes the document under the suggested `NAME (2)` and compiles at the rate; `draft_discard` removes the
  whole pending folder (missing ignored); `save_draft` lands a pending or renamed folder through `land_document` even
  when the name is unchanged and clears `pending`. `main`: `DraftSlot.restore_name` tracks the factory name then the
  saved copy name; `open_factory_draft_card` forks a factory `EditPatch` into a pending copy, keeps the device wanting
  the factory name while adopting the identical copy, and opens a dirty edit card with the rename field focused via
  `PanelState::open_factory_copy_card`/`EditState::open_with_rename`; `cancel_draft_slot` removes the pending folder,
  restores the original factory/saved patch, its wanted name and refreshes the bank; `save_draft_slot` skips
  `land_rename` for the first save, sets the wanted name to the saved copy and refreshes `Your Patches`, while later
  renames take `land_rename`; `DELETE PATCH` discards a pending copy instead of deleting a bank folder. The sampler
  card's editable predicate now returns true for every row and `SamplerEdit` says factory patches are copied to
  `Your Patches` and can be renamed before `SAVE`. Tests added: every factory patch (112) exports with exact ranges,
  roots, levels, looped flags, sample length/PCM, staged WAV bytes and launch, and discard leaves no bank entry; rename +
  save lands the copy and refuses factory names; a taken `(2)` suggests `(3)`; pending save without rename still banks;
  main unit tests cover pending open/rename focus/wanted factory name, cancel restoration, first save + later rename,
  and pending delete discarding only the draft; live tests cover the pencil on every row, factory pencil emitting
  `EditPatch`, and the copy card's focused rename field with `RENAME` and lit `SAVE`. Gates: focused tests, then
  `cargo nextest run --workspace` (3395 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  and `cargo fmt --check` all passed. Files also included `ui/mod.rs` for the new panel helper.
- Follow-up from the Task 11 branch review: confirming the prefilled suggested copy name unchanged no longer folds
  `GRAND PIANO (2)` to `GRAND PIANO 2` (`fold_rename` returns `old` when `typed.trim() == old`, after the factory-name
  refusal) and the suggested `(2)` lands on `SAVE`; tests cover this in `tests/patch_library.rs` and the main flow,
  plus cancelling after the first `SAVE` restores the saved copy and its wanted name rather than the factory original.
