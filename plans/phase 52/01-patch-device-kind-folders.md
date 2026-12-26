# Device-Kind Patch Folders Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the end
> of every task.

**Goal:** Custom sampler patches are stored under a device-kind subfolder (`patches/SAMPLER/<PATCH>/` or
`patches/POLYSAMPLER/<PATCH>/`); using a patch from the other kind copies it into the using kind's folder, and edits,
renames and deletes stay in that kind's folder.

**Architecture:** `DeviceKind::patch_folder` names the two patch folders. `patch_library` keeps its per-folder path
functions and adds kind-aware helpers for directory lookup, union listing, copy-on-use, fallback resolution/preview and
legacy migration. `main`, `sampler_patches` and the sampler preview resolve each patch device through its own kind
folder.

**Tech Stack:** Rust workspace (`acid-app`), egui live-panel tests, mdBook guide.

**Spec:** `docs/superpowers/specs/2026-12-26-patch-device-kind-folders-design.md`

## Global Constraints

- Folder layout is `<data>/patches/SAMPLER/<PATCH>/` for `DeviceKind::Sampler` and
  `<data>/patches/POLYSAMPLER/<PATCH>/` for `DeviceKind::PolySampler`; factory patches stay code.
- Same-kind devices share one kind folder; cross-kind use copies the whole folder (document + WAVs) into the using
  kind's folder when that folder does not already have the patch.
- Patch card list is the de-duplicated union of names from both kind folders (plus any legacy flat folder not yet
  migrated); own kind's copy wins for play/edit/preview.
- Rename and delete act only on the selected kind's folder and only update/clear devices of that kind.
- Old flat `<data>/patches/<PATCH>/` folders migrate by copying into both kind folders where absent, then removing the
  flat folder; an existing valid same-named patch in a kind folder is not overwritten.
- `SAVE_VERSION` stays `46`; `SavedSampler.patch` stays the bare patch name; no save-field change.
- Audio path unchanged: no lock/allocation adds; `SharedState` and mixer untouched.
- No `_` arms on catalogue enums; no `==` on `DeviceKind` (compare `patch_folder()` / use full match); no font glyphs.
- Gates after every Rust task: `cd rust && cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Run `./docs/guide/check.sh` when the
  guide moves. Kill any `takka-acid`/`Xvfb` launched.

## Review Focus

- **Both copy directions:** Sampler→PolySampler and PolySampler→Sampler both copy the whole patch folder; neither
  direction only works by accident.
- **Own copy wins / no overwrite:** when both kinds already have a same-named patch, list/resolve/preview use the
  current kind's copy, and `ensure_patch` never overwrites an existing destination.
- **Isolation of rename and delete:** renaming or deleting a patch on one kind leaves the other kind's same-named copy
  and its devices untouched; devices of the same kind still follow the rename.
- **Migration safety:** retrying migration is harmless; a partial copy failure leaves the flat source in place; an
  existing same-named destination patch is preserved.
- **No writes on preview/list and missing names:** previewing an other-kind patch does not copy files; a missing or
  invalid patch name still leaves a silent patch and reports its problem rather than panicking or escaping the store.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/device.rs` — add `DeviceKind::patch_folder`.
- Modify `rust/crates/acid-app/src/patch_library.rs` — kind-aware storage helpers and migration; update module doc.
- Modify `rust/crates/acid-app/src/persist.rs` — comment on `PATCHES_DIR` mentions the kind subfolders; no save
  contract change.
- Modify `rust/crates/acid-app/src/sampler_patches.rs` — kind-aware `republish_samplers` and `land_rename`.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` — preview fallback through kind-aware lookup.
- Modify `rust/crates/acid-app/src/main.rs` — per-kind import/edit/rename/delete/select/fill/list, migration on first
  rate, `patches_migrated` flag.
- Modify guide: `docs/guide/src/02-install.md`, `26-the-sampler.md`, `20-reference.md`, `docs/guide/check.sh`.
- Test: `rust/crates/acid-app/tests/patch_library.rs`, `tests/mixer.rs`, `tests/sampler_live.rs`, plus existing callers
  of changed signatures (`tests/renderer.rs` if needed).

Interfaces later tasks rely on:

```rust
// device.rs
impl DeviceKind {
    /// The folder under `<data>/patches` for this kind's custom patches, if it has patches.
    pub fn patch_folder(self) -> Option<&'static str>;
    // Sampler => Some("SAMPLER"), PolySampler => Some("POLYSAMPLER"), every other variant => None
}

// patch_library.rs
pub fn kind_dir(root: &Path, kind: DeviceKind) -> Option<std::path::PathBuf>;
pub fn list_all_patches(root: &Path) -> Vec<String>;
pub fn ensure_patch(root: &Path, dest_dir: &Path, name: &str) -> Result<(), ImportError>;
pub fn resolve_for_kind(
    root: &Path,
    kind: DeviceKind,
    name: &str,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<Patch>>;
pub fn preview_sample_for_kind(
    root: &Path,
    kind: DeviceKind,
    name: &str,
    rate: f32,
    problems: &mut Vec<(String, ImportError)>,
) -> Option<Arc<[f32]>>;
pub fn migrate_legacy_patches(root: &Path) -> Result<(), ImportError>;

// sampler_patches.rs
pub fn republish_samplers(rack: &crate::device::Rack, rate: f32, root: &Path) -> usize;
pub fn land_rename(
    rack: &crate::device::Rack,
    kind: crate::device::DeviceKind,
    old: &str,
    renamed: &crate::patch_library::RenamedPatch,
) -> usize;
```

---

### Task 1: Kind folders and cross-kind patch library helpers

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Consumes: existing `patch_library::{list_patches, import_sample, load_patch, preview_sample,
  patch_folder, PATCH_FILE}`, `sampler_patches::{named, ships, preview_sample}`, `DeviceKind::ALL`,
  `DeviceKind::has_patch`.
- Produces: the `DeviceKind::patch_folder` and `patch_library` interfaces in the Files and Interfaces block.

- [ ] **Step 1: Write failing tests in `tests/patch_library.rs`.**

  Import the new functions (`ensure_patch`, `kind_dir`, `list_all_patches`, `migrate_legacy_patches`,
  `preview_sample_for_kind`, `resolve_for_kind`) and add:

  - `kind_folders_separate_sampler_and_polysampler_patches`: `kind_dir(&root, DeviceKind::Sampler)` is
    `Some(root.join("SAMPLER"))`, `kind_dir(&root, DeviceKind::PolySampler)` is
    `Some(root.join("POLYSAMPLER"))`, and a non-patch kind (`DeviceKind::Acid`) is `None`; importing the same source
    through each kind directory lands `SAMPLER/<name>/patch.json` and `POLYSAMPLER/<name>/patch.json` separately.
  - `a_patch_used_by_the_other_kind_is_copied_into_its_folder`: import a patch into `patches/SAMPLER`, then call
    `ensure_patch(&patches, &kind_dir(&patches, DeviceKind::PolySampler).unwrap(), "PIANO")`; assert
    `patches/POLYSAMPLER/PIANO/patch.json` and its WAV exist with identical document/WAV bytes, and repeat the copy in
    the PolySampler→Sampler direction with another patch name.
  - `ensure_patch_leaves_an_existing_destination_alone`: pre-create a distinct `POLYSAMPLER/PIANO` patch, run
    `ensure_patch` from the Sampler copy, and assert the destination's bytes/document are unchanged.
  - `listing_unions_kind_folders_without_duplicates`: put `ALPHA` in `SAMPLER`, `BETA` in `POLYSAMPLER`, and `ALPHA`
    in `POLYSAMPLER`; `list_all_patches(&patches)` returns `["ALPHA", "BETA"]` once each, sorted.
  - `legacy_flat_patches_migrate_into_both_kind_folders`: import `OLD` directly into `patches/` (the legacy flat
    location), run `migrate_legacy_patches(&patches)`, assert `SAMPLER/OLD` and `POLYSAMPLER/OLD` exist with the same
    document/WAV bytes and `patches/OLD` is gone; run migration again and assert it stays the same. Add a second case
    where `SAMPLER/OLD` already holds a distinct valid patch: migration preserves that copy, fills only
    `POLYSAMPLER/OLD`, and removes `patches/OLD`.
  - `resolving_and_previewing_prefer_own_kind_then_other_then_legacy`: with different roots/patches in
    `SAMPLER/PIANO`, `POLYSAMPLER/PIANO` and legacy `patches/PIANO`, assert `resolve_for_kind` and
    `preview_sample_for_kind` for a Sampler return the Sampler copy (compare a differing zone root or sample length),
    an other-kind-only patch resolves/previews for the missing kind, and a legacy-only patch still resolves/previews;
    previewing does not create the missing kind folder.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test patch_library -- kind_folders_separate`
  Expected: FAIL / compile error naming the missing `kind_dir`, `ensure_patch`, `list_all_patches`,
  `migrate_legacy_patches`, `resolve_for_kind`, `preview_sample_for_kind`.

- [ ] **Step 3: Implement the kind mapping and the patch-library helpers.**

  In `device.rs`, add `DeviceKind::patch_folder` with a full `match` over all eight variants returning `Some("SAMPLER")`,
  `Some("POLYSAMPLER")`, or `None` for the rest, with a doc comment saying it is the disk-layout segment under
  `<data>/patches`.

  In `patch_library.rs`, update the module doc to `<data>/patches/<KIND>/<PATCH>/` and add:
  - `kind_dir`: `kind.patch_folder().map(|folder| root.join(folder))`.
  - `list_all_patches`: collect `list_patches(root)` plus `list_patches(dir)` for every `DeviceKind::ALL` entry with a
    `patch_folder()`, into a `std::collections::BTreeSet<String>`, return `Vec` sorted; kind directories have no
    `patch.json` at their own top level so `list_patches(root)` sees only legacy flat patches.
  - private `copy_folder(from, to) -> Result<(), ImportError>`: create `to`, recursively copy regular files
    (create subdirectories if any), on any error remove `to` and return `ImportError::Write(kind)`.
  - `ensure_patch`: validate `name` via `patch_folder(dest_dir, name)` (so `..` or a bad name is refused); if
    `dest/patch.json` exists return `Ok(())`; search other patch-kind directories (every `DeviceKind::ALL` with
    `patch_folder()`, skipping the destination directory) then legacy `root/<name>/patch.json`; on the first valid
    source copy its folder to `dest`; if no source exists return `Ok(())` (resolution reports the missing patch).
  - `resolve_for_kind` / `preview_sample_for_kind`: try factory first (`sampler_patches::named`/`ships`), then each
    source directory in order — own kind directory, other patch-kind directories, legacy `root` — only calling
    `load_patch`/`preview_sample` on a directory where `<name>/patch.json` exists; if none has the folder, push the
    `NoDocument` error and return `None` (preserving the existing missing-patch behaviour). `preview_sample_for_kind`
    never writes or copies.
  - `migrate_legacy_patches`: if `root` is missing return `Ok(())`; for each direct child directory of `root` that has
    `patch.json` and whose name is not a patch-kind segment, copy it into every kind directory under the same name when
    the destination has no `patch.json`; skip (without error) a destination directory that already holds a valid same
    patch (its document is kept); if any destination exists without `patch.json` or a copy fails, leave the flat source
    in place and return the write error; only remove the flat source after every kind destination holds the patch.
  - Update `persist.rs`'s `PATCHES_DIR` comment to say kind subfolders, no storage API change there.

- [ ] **Step 4: Run the patch-library tests and the full gates for this task.**

  `cd rust && cargo test -p acid-app --test patch_library`
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  Expected: PASS.

- [ ] **Step 5: Commit.**

  `git add rust/crates/acid-app/src/device.rs rust/crates/acid-app/src/patch_library.rs rust/crates/acid-app/src/persist.rs rust/crates/acid-app/tests/patch_library.rs`
  `git commit -m "Store custom patches under their device kind folder"`

---

### Task 2: Wire kind folders through main, the rack and preview

**Files:**
- Modify: `rust/crates/acid-app/src/sampler_patches.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/mixer.rs`, `tests/patch_library.rs`, `tests/sampler_live.rs`,
  `tests/renderer.rs` (only if a changed call needs it)

**Interfaces:**
- Consumes: Task 1's `DeviceKind::patch_folder`, `patch_library::{kind_dir, list_all_patches, ensure_patch,
  resolve_for_kind, preview_sample_for_kind, migrate_legacy_patches}`, `DeviceKind::has_patch`.
- Produces: `sampler_patches::republish_samplers(rack, rate, root)` and
  `sampler_patches::land_rename(rack, kind, old, renamed)`; `main` stores/imports/edits/deletes under the selected
  kind's directory and sets/clears patch names only on devices of that kind; sampler preview uses kind-aware fallback.

- [ ] **Step 1: Update failing tests for the new signatures and isolation.**

  In `tests/mixer.rs`, update the two `land_rename` calls to pass `DeviceKind::Sampler` (matching their Sampler devices)
  and add:
  - `renaming_a_sampler_patch_leaves_a_polysampler_copy_untouched`: build a rack with one `Sampler` and one
    `PolySampler`; import a patch into `patches/SAMPLER`, copy it into `patches/POLYSAMPLER` via `ensure_patch`, set both
    devices' `want_patch`/patch to `PIANO`; rename only the Sampler folder with `rename_patch` and call
    `land_rename(&rack, DeviceKind::Sampler, "PIANO", &renamed)`; assert the Sampler device's want/patch moves to the new
    name while the PolySampler device remains `PIANO` and `patches/POLYSAMPLER/PIANO/patch.json` still exists.

  In `tests/patch_library.rs`, update the rate-change test's assertion call to `republish_samplers(&rack, ..., &patches)`
  with the patch imported into `patches/SAMPLER` (or verify fallback if left flat), and add:
  - `republish_samplers_uses_each_devices_kind_folder`: one Sampler and one PolySampler with distinct custom patches of
    the same name in their kind folders; `republish_samplers` returns 2 and each state's published patch keeps the
    kind-specific zone/root (prove they did not resolve the same folder).
  - `a_sampler_playing_a_patch_only_in_the_polysampler_folder_still_resolves`: place `PIANO` only in
    `patches/POLYSAMPLER`, call `resolve_for_kind(&patches, DeviceKind::Sampler, "PIANO", RATE, ...)`, assert `Some` and
    that `patches/SAMPLER/PIANO` was not created by resolution; preview through `preview_sample_for_kind` also succeeds
    without creating the folder.

  In `tests/sampler_live.rs`, add a preview fallback test: create a `Sampler` panel/state and a patch under
  `patches/POLYSAMPLER/<NAME>` only, set `panel.sampler_patches`/hover to that name, call
  `sampler_panel::service_preview(..., &patches)` and assert `state.global.preview` is `Some` and no
  `patches/SAMPLER/<NAME>` folder was created.

- [ ] **Step 2: Run the updated tests and confirm the expected failures.**

  `cd rust && cargo test -p acid-app --test mixer --test patch_library --test sampler_live`
  Expected: FAIL / compile error on `land_rename` arguments and missing per-kind behaviour.

- [ ] **Step 3: Implement `sampler_patches.rs` and preview.**

  In `sampler_patches.rs`:
  - `republish_samplers(rack, rate, root)`: for each device with `state.kind.has_patch()`, get its kind directory via
    `patch_library::kind_dir(root, state.kind)`; resolve the published patch name through
    `patch_library::resolve_for_kind(root, state.kind, &name, rate, &mut problems)` (so factory and kind/legacy fallback
    both work); republish and count changes.
  - `land_rename(rack, kind, old, renamed)`: only touch devices whose `state.kind.patch_folder() == kind.patch_folder()`
    (same kind); keep the existing want/patch follow logic and count.

  In `ui/sampler_panel.rs`, change `audition_sample` to call
  `patch_library::preview_sample_for_kind(dir, shared.kind, name, rate, &mut problems)` and update the doc comments
  saying `dir` is the `<data>/patches` root.

  In `main.rs`:
  - Add `patches_migrated: bool` to `TakkaApp` (initialize `false`). In `service_kits`, when a rate is known and not yet
    migrated, call `patch_library::migrate_legacy_patches(&patch_root)` and surface any error in the existing `said`
    notice.
  - In the per-device fill loop, for a kind with patches compute its kind directory, ensure any custom wanted patch is
    copied with `ensure_patch(&patch_root, &kind_dir, &wanted)` (notice a write error; skip this for shipped names), and
    call `sampler_patches::fill_if_silent` with that kind directory. Keep the open-draft skip.
  - Change `republish_samplers` call to pass `&patch_root`.
  - Change `service_kits`/`fill_mirrors` listing: `sampler_patches = patch_library::list_all_patches(&patch_root)`.
  - `open_patch_draft`: derive the selected device kind, its `kind_dir`, call `ensure_patch` before `open_draft_card`,
    and pass the kind directory; notice a copy error and return false.
  - `draft_rename_patch` and `save_patch_draft`: pass the selected kind directory to `draft_rename`/`save_draft`; in
    `save_draft`'s rename branch call `land_rename(&self.rack, selected_kind, old, &renamed)`.
  - `import_sample_from`: import into the selected kind directory.
  - `delete_a_patch`: delete from the selected kind directory and clear `want_patch` only on devices whose kind's
    `patch_folder()` matches the selected kind.
  - `SetPatch`: for the selected patch kind, ensure the custom patch is copied into its kind directory before resolving
    with `resolve_for_kind(&patch_root, selected_kind, &name, rate, &mut problems)`; keep the no-rate launch seeding.
    Surface a copy write error as a notice and leave the previous patch when copy fails.
  - Any helper added for the selected patch kind must use full `match`/`patch_folder()` comparisons, never `==` on
    `DeviceKind`.

- [ ] **Step 4: Run the targeted tests and the full gates.**

  `cd rust && cargo test -p acid-app --test mixer --test patch_library --test sampler_live`
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  Expected: PASS.

- [ ] **Step 5: Commit.**

  `git add rust/crates/acid-app/src/sampler_patches.rs rust/crates/acid-app/src/ui/sampler_panel.rs rust/crates/acid-app/src/main.rs rust/crates/acid-app/tests/mixer.rs rust/crates/acid-app/tests/patch_library.rs rust/crates/acid-app/tests/sampler_live.rs`
  `git commit -m "Resolve sampler patches by device kind and copy across kinds"`

---

### Task 3: Guide, pins and final review

**Files:**
- Modify: `docs/guide/src/02-install.md`
- Modify: `docs/guide/src/26-the-sampler.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/check.sh`
- Optionally modify tooltip wording in `rust/crates/acid-app/src/ui/tips.rs` if it states the flat path (it currently
  does not; say why in Progress if unchanged).

**Interfaces:**
- Consumes: Task 1 layout and Task 2 copy/isolation behaviour.
- Produces: the book and `check.sh` describe `<data>/patches/SAMPLER/<PATCH>/` and
  `<data>/patches/POLYSAMPLER/<PATCH>/`, the cross-kind copy rule, kind-local rename/delete, and legacy migration.

- [ ] **Step 1: Edit the three guide pages.**

  - `02-install.md`: replace the `patches/` bullet with the two kind subfolders, the cross-kind copy rule, and the note
    that old flat folders migrate into them.
  - `26-the-sampler.md`: state custom patches live under `<data>/patches/SAMPLER/<PATCH>/` or
    `<data>/patches/POLYSAMPLER/<PATCH>/` according to the device kind; picking/editing a patch made by the other kind
    copies it into this kind's folder; rename/delete affect this kind's copy only; old flat patches migrate into both
    kind folders.
  - `20-reference.md`: update the path table row to `patches/<KIND>/<PATCH>/` (with `KIND` = `SAMPLER` or
    `POLYSAMPLER`) and mention the cross-kind copy in the gesture/patch note.

- [ ] **Step 2: Update `docs/guide/check.sh` pins.**

  Replace the phase-50 flat path pin `'patches/<PATCH>/'` with `'patches/<KIND>/<PATCH>/'` (and the page-20 pin
  likewise). Add positive pins for `patches/SAMPLER/<PATCH>/`, `patches/POLYSAMPLER/<PATCH>/`, and a copy sentence
  (e.g. "copies it into this kind's folder"), plus `gone` guards for the retired flat-path wording if it would
  otherwise pass.

- [ ] **Step 3: Run the guide check and full gates.**

  `cd /home/ian/Projects/takkaacid && ./docs/guide/check.sh`
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  Expected: `guide: ok` and all gates green. Confirm no `takka-acid` or `Xvfb` process was left running.

- [ ] **Step 4: Commit.**

  `git add docs/guide/src/02-install.md docs/guide/src/26-the-sampler.md docs/guide/src/20-reference.md docs/guide/check.sh`
  `git commit -m "guide: patches live under their device kind folder"`

---

## Progress

- Task 1: done. `DeviceKind::patch_folder` maps `Sampler`/`PolySampler` to `SAMPLER`/`POLYSAMPLER` with a full `match`
  (`None` for the rest). `patch_library` gained `kind_dir`, `list_all_patches`, `ensure_patch` (with recursive
  `copy_folder`), `resolve_for_kind`, `preview_sample_for_kind` and `migrate_legacy_patches`; the module doc and the
  `persist::PATCHES_DIR` comment now describe `<data>/patches/<KIND>/<PATCH>/`.
- Task 1 tests (`tests/patch_library.rs`): `kind_folders_separate_sampler_and_polysampler_patches`,
  `a_patch_used_by_the_other_kind_is_copied_into_its_folder`, `ensure_patch_leaves_an_existing_destination_alone`,
  `listing_unions_kind_folders_without_duplicates`, `legacy_flat_patches_migrate_into_both_kind_folders`,
  `resolving_and_previewing_prefer_own_kind_then_other_then_legacy`.
- Task 1 gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` —
  all green.
- Rulings: migration treats a destination holding `patch.json` as a valid same patch to preserve; a destination directory
  existing without `patch.json` returns `ImportError::Write(AlreadyExists)` and leaves the flat source in place.
  Resolving and previewing never write; only `ensure_patch` (copy-on-use) and `migrate_legacy_patches` write.
- Task 2: done. `sampler_patches::republish_samplers(rack, rate, root)` resolves each patch device through
  `patch_library::resolve_for_kind(root, state.kind, ..)`; `land_rename(rack, kind, old, renamed)` only follows
  devices whose `patch_folder()` matches `kind`. `ui/sampler_panel::service_preview`/`audition_sample` call
  `preview_sample_for_kind` with the `<data>/patches` root. `main` adds `patches_migrated` and migrates legacy flat
  patches in `service_kits` at the first known rate (error goes to the notice); imports, draft open/rename/save,
  deletes and `SetPatch` target the selected device kind's folder; the per-device fill loop copies custom wanted
  patches with `ensure_patch` into the kind folder before `fill_if_silent`; `land_rename` gets the selected kind;
  `sampler_patches` listing uses `list_all_patches`.
- Task 2 tests: `tests/mixer.rs` — `land_rename` calls take `DeviceKind::Sampler`; new
  `renaming_a_sampler_patch_leaves_a_polysampler_copy_untouched`. `tests/patch_library.rs` — rate-change test imports
  into `patches/SAMPLER`; new `republish_samplers_uses_each_devices_kind_folder` and
  `a_sampler_playing_a_patch_only_in_the_polysampler_folder_still_resolves`. `tests/sampler_live.rs` — new
  `the_audition_falls_back_to_a_patch_in_the_other_kinds_folder`.
- Task 2 gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`
  — all green.
- Task 2 rulings: `fill_if_silent` keeps its `(state, rate, dir, problems)` interface; `main` passes the kind folder
  after its own `ensure_patch`, so the `sampler_patches` public surface is only the two functions the Interfaces block
  names. When `ensure_patch` fails in the fill loop or `SetPatch`, the device keeps its previous patch (the fill and
  the pick are skipped) and the write error is noticed; `SetPatch` ensures before setting `want_patch` so a failed
  copy leaves both the wanted and published patch unchanged. `patches_migrated` is set before the attempt so a
  persistent migration error is noticed once, not every frame.
- Task 3 untouched; noticed for it: `docs/guide/src/02-install.md`, `26-the-sampler.md`, `20-reference.md` and
  `docs/guide/check.sh` still describe the flat `patches/<PATCH>/` path, and `docs/guide/src/img/README.md` screenshot
  recipes still name `patches/GUIDE PAD/` (not listed in Task 3's files).
- Task 3: done. `docs/guide/src/02-install.md` replaces the single `patches/` bullet with the two kind folders
  (`patches/SAMPLER/`, `patches/POLYSAMPLER/`), the patch card's union listing, copy-on-pick/edit, kind-local edit/rename/
  delete and legacy migration. `docs/guide/src/26-the-sampler.md` states the two paths
  `<data>/patches/SAMPLER/<PATCH>/` and `<data>/patches/POLYSAMPLER/<PATCH>/`, the copy rule (whole folder, never
  overwriting an existing copy), kind-local rename/delete and migration; its RENAME and DELETE PATCH bullets now say
  devices of that kind follow or are cleared. `docs/guide/src/20-reference.md` updates the `patches/<KIND>/<PATCH>/`
  table row and the patch-row, pencil, RENAME and DELETE PATCH gestures. `docs/guide/check.sh` replaces the flat
  `patches/<PATCH>/` pins with `patches/<KIND>/<PATCH>/`, updates the page-2 pin, and adds Phase 52 pins for
  `patches/SAMPLER/<PATCH>/`, `patches/POLYSAMPLER/<PATCH>/`, the copy sentence, the union listing and migration, plus
  `gone` guards for `patches/<PATCH>/` and for the old `patches/` "one folder per" wording.
- Task 3 gates: `./docs/guide/check.sh` printed `guide: ok`; `cargo test --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check` — all green. No `takka-acid` or `Xvfb` process was left running.
- Task 3 rulings: `rust/crates/acid-app/src/ui/tips.rs` was left unchanged because none of its tips names the patch
  path or the folder layout (`SamplerPatch`, `SamplerEdit`, `SamplerRename`, `SamplerSave` and `SamplerDeletePatch`
  speak of the patch card, folder and document without a path), so no tooltip can contradict the kind folders.
  `docs/guide/src/img/README.md` screenshot recipes were left unchanged because they record past sessions and
  `check.sh` does not read that file.
- Branch review: read-only subagent on `main...HEAD` found no blockers, four P2 advisories; all four fixed on the branch:
  1. added `deleting_a_sampler_patch_leaves_a_polysampler_copy_untouched` (main test, via extracted
     `TakkaApp::delete_patch_for_kind` helper) proving delete isolation for the other kind's folder and device;
  2. updated `docs/guide/src/img/README.md` screenshot recipe paths from `patches/GUIDE PAD/` to
     `patches/SAMPLER/GUIDE PAD/` (and the two `/patches` temp paths) so future retakes do not recreate the flat layout;
  3. fixed legacy migration when a flat patch is literally named `SAMPLER` or `POLYSAMPLER`: it now copies only the
     patch's direct files into nested kind folders and removes only those files, with a new
     `a_legacy_patch_named_like_a_kind_is_still_migrated` test;
  4. removed the duplicated rate-reload comment in `service_kits`.
- Review-fix gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `./docs/guide/check.sh` — all green.
