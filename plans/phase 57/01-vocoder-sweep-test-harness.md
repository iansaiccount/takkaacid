# Vocoder sample sweep and shared core test helpers — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sweep orphaned WAV files from the vocoder sample store when the session save succeeds, finish moving the
genuinely shared `acid-core` test audio helpers into `tests/common/mod.rs`, and remove the stale compressor makeup
wishlist entry.

**Architecture:** `acid-app`'s `persist::save` remains the commit point for `state.json`. After the atomic state write
succeeds it derives the referenced vocoder sample names from the `SavedState` it just committed (device slots plus the
rack's global slots), enumerates `<data>/vocoder`, and removes only regular files named as canonical `<name>.wav` files
that are not referenced. Missing stores are a no-op; unreadable stores report an error and delete nothing. In
`acid-core`, `tests/common/mod.rs` owns the single copy of shared measurement/fixture helpers; file-specific fixtures
stay local.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), `cargo nextest`, clippy, rustfmt; mdBook
guide check (`docs/guide/check.sh`) because the guide gains one save-time behaviour sentence.

## What is wrong today

1. **Orphaned vocoder sample files.** `rust/crates/acid-app/src/persist.rs::store_vocoder_sample` copies a loaded
   modulator into `<data>/vocoder/<name>.wav` using `free_name`, but nothing removes a file once no slot references it.
   `persist::save(dir, state)` only serializes `state` and calls `write_atomic(&dir.join(STATE_FILE), &json)`. The kit
   store's existing sweep is in `write_folder` (`persist.rs`, the `Drum::ALL` loop after writing kit voices) and only
   knows kit folder names; it does not cover the vocoder store. A player who loads many modulators keeps every old WAV.
   `plans/future/wishlist.md` names this in "The vocoder / A sample store that sweeps orphaned files".
2. **Remaining duplicated test helpers.** `rust/crates/acid-core/tests/common/mod.rs` already owns `SR`, `sine`, `saw`,
   `open_tone`, `flat`, `swing`, `attack_ratio`, `last_audible`, `amplitude_at` and `last_audible_at`, but these test
   crates still declare local copies:
   - `amp_env.rs`: `const SR`, `sine`, `open_tone` (its `decay: 0.35` fixture differs from the shared open tone), `flat`.
   - `chopper.rs`: `const SR`, `sine_break` (a 600 Hz `sine`), `open_tone`.
   - `replayer_no_alloc.rs`: `const SR`, `open_tone`, `flat`, note-based `pattern_with`.
   - `voice_trim.rs`: `const SR`, `sine` (0.5 amplitude), `open_the_filter`.
   - Audit beyond those four:
     - `voice_source.rs`: local rate-parameter `sine` (all callers use 48 kHz) and `open_the_filter`.
     - `poly_sampler.rs` and `replayer.rs`: identical note-based `pattern_with` and `decaying_env` fixture (poly_sampler
       wraps `set_amp_env` in its helper, replayer returns `AmpEnvSettings`).
     - `sampler.rs` and `sequencer.rs`: identical step-based `pattern_with`.
3. **Stale wishlist entry.** `plans/future/wishlist.md` still lists `### A compressor with makeup gain` under
   `## The next round, most likely`, but `MAKEUP` shipped in phase 44/45
   (`plans/phase 44/01-vocoder.md`, runtime `Task F3`; `rust/crates/acid-core/src/effects/compressor.rs` has
   `MIN_MAKEUP_DB`/`MAX_MAKEUP_DB` and `makeup_gain`; guide page 25 documents the page-2 `MAKEUP` dial). The wishlist's
   vocoder-sweep entry is also this plan's subject and should leave the file once the plan exists.

## Design

### Vocoder store sweep

**Placement: `persist::save`, not `store_vocoder_sample`.** `store_vocoder_sample` only knows the one name being
stored; sweeping there would either delete other live samples or do no useful sweep without a full live-state
argument. `persist::save` is the one place that has both the committed `SavedState` and the data directory, and every
session save path calls it: `main::save` calls `persist::save`, and `main::write_song` calls `save_song` then
`persist::save`. `save_recovery`, `save_song` alone, `export_song` and `import_song` do not sweep; recovery is not a
committed save and song/export files are documents elsewhere. No save-file field, order or version changes:
`SAVE_VERSION` stays `50`, and the keep set is read from the already-existing `SavedSlot.sample` field.

**Keep set.** Derive names from the `SavedState` passed to `save`, not from a second traverse of the live rack:
`state.devices.iter().flat_map(|device| device.mix.slots.iter())` plus `state.global.slots.iter()`, taking every
`slot.sample` that is `Some`. This is exactly the set `rack_to_saved` just wrote for the session (including a
`ROBOT` slot, which shares the same field), and using the committed document means a failed edit or a later UI change
cannot make the sweep keep or delete the wrong file. A `VOCODER`/`ROBOT` name whose file is missing is kept in the set
trivially; no file is created or removed for it.

**Sweep rules.**
- After `serde_json::to_vec_pretty` and `write_atomic` succeed, run the sweep. Serialization or state-write failure
  returns before the sweep, so a failed save never deletes anything.
- `vocoder_samples_dir(dir)` (`<data>/vocoder`): if `read_dir` returns `NotFound`, return `Ok(())` and do not create
  the directory. An empty directory yields no removals. Any other `read_dir` error (permission denied, path is not a
  directory) is returned as a save error with context, and nothing is removed.
- For each directory entry: skip anything whose `file_type` is not a regular file (this skips directories, symlinks,
  and special files); require a UTF-8 file name; require an exact `.wav` suffix; strip `.wav` and require
  `document_name(stem).as_deref() == Some(stem)` so only the canonical `<name>.wav` files the store itself writes are
  candidates. Non-`.wav` files, temporary files, MP3s, notes, and path-shaped or non-canonical names are untouched.
  This mirrors `write_folder`'s "only names this module writes are ever removed" rule.
- If the canonical stem is in the keep set, leave it. Otherwise `remove_file` the direct entry path; treat a
  `NotFound` race as already gone and propagate any other removal error.
- Never recurse and never construct a removal path from a slot's stored name; removal paths come only from
  directory entries under the constant `vocoder` directory, so files outside `<data>/vocoder` are unreachable.
- Removal errors and unreadable directories propagate through `persist::save`'s existing `Result<()>`, so
  `main::save`/`panel.write_finished` report them on the status line rather than silently swallowing a write. If a
  sweep fails after the state file was committed, the state remains saved; the player sees the failure, the dirty
  lamp remains until a later save succeeds, and referenced files were never candidates for deletion. This matches the
  kit save's behaviour of propagating a folder-write error and is the chosen ruling (the alternative, silently
  ignoring cleanup errors, would hide a write failure; the cost if this ruling is wrong is a retry notice after the
  session itself has already landed).

**Not consulted: old saved songs not currently open.** The brief's rule is live slots' names in the committed
session; sweeping only the session's slots means a non-open song that still names a sample no current slot names can
lose that file after another session saves. That limitation is recorded here and in the guide wording says "no slot
in the session names". Expanding the keep set to scan `<data>/songs` would be a larger change and is not this round.

### Shared `acid-core` test helpers

Move only helpers with more than one caller or a clear place in the shared harness into
`rust/crates/acid-core/tests/common/mod.rs`:

- Existing `SR`, `sine`, `saw`, `open_tone`, `flat`, `swing`, `attack_ratio`, `last_audible`, `amplitude_at`,
  `last_audible_at` stay. `sine` keeps its amplitude-1.0, 48 kHz, `Arc<[f32]>` signature.
- Add `sine_amp(hz, seconds, amplitude) -> Arc<[f32]>`; `sine` delegates to it with `1.0`. This lets `voice_trim`
  keep its exact 0.5-amplitude fixture without a local copy.
- Add `open_the_filter(voice: &mut Voice)` with the two settings `voice_source` used (`cutoff = 1.0`, `env_mod = 0.0`),
  so `voice_source` is unchanged; `voice_trim` calls it and then sets `resonance = 0.0` and `decay = 1.0` at its
  existing sites to preserve its exact fixture.
- Add `decaying_env() -> AmpEnvSettings` (attack `0.0`, decay `0.2`, sustain `0.2`, release `0.0`), shared by
  `poly_sampler` (calls `sampler.set_amp_env(decaying_env())` at its five sites) and `replayer` (passes it to
  `set_amp_env`).
- Add `pattern_with_notes(notes: &[Note]) -> Arc<Pattern>` and `pattern_with_steps(steps: &[(usize, Step)]) ->
  Arc<Pattern>`; callers alias them to their local `pattern_with` name with `use common::... as pattern_with;` so
  call sites and test logic do not move.

Keep local because they are file-specific fixtures or have one caller: `amp_env::open_tone` (`decay: 0.35` legacy
fixture), `chopper::{per_slice_break, scaled_break, flat_env, ...}`, the differently-shaped `two_zones` fixtures in
`amp_env`/`poly_sampler`/`sampler`, `live_stretch`'s sample-count `sine(len, freq, amp)`/render helpers, `drums`'s
`noise`/`sine_at`/kit fixtures, `stretch`'s `sine_440`/`burst_at`, the per-binary allocation counters (`count`/`reset`
with each file's own `#[global_allocator]`), and typed `render`/`render_step` helpers. The audit found no other
exact multi-file audio-helper duplicates; this avoids turning file-specific fixtures into a general API.

This is a pure refactor: no production code under `acid-core/src` changes, no test assertion or fixture value
changes, and no tests are deleted. The test count must be identical before and after.

### Guide and wishlist

The save-time cleanup is a player-visible file behaviour, so update the guide pages that describe the vocoder store:
`docs/guide/src/33-the-vocoder.md` (vocoder store paragraph), `34-the-robot-voice.md` (it shares the same store and
sentence), and `20-reference.md` (the data-directory table's `vocoder/` row). State that on a saved session, files in
`vocoder/` that no slot in the session names are removed, named files are kept, and non-store files are left alone.
Pin the new sentence in `docs/guide/check.sh` (comment the Phase 57 block, add exactly the printed phrase to the
page 33/34/20 fact lists) and run `./docs/guide/check.sh`. No screenshot rows change because no face changed.

`plans/future/wishlist.md`: remove `### A compressor with makeup gain` from `## The next round, most likely` (its
subject shipped in phase 44/45), remove `### A sample store that sweeps orphaned files` and the now-empty
`## The vocoder` section under which it sits, and remove the now-empty `## The next round, most likely` heading if
nothing remains under it. Do not design any compressor work.

## Files and Interfaces

- Modify `rust/crates/acid-app/src/persist.rs`:
  - Keep `pub fn save(dir: &Path, state: &SavedState) -> Result<()>` signature and `SAVE_VERSION = 50`.
  - After `write_atomic(&dir.join(STATE_FILE), &json)?`, call a private sweep. Private helpers only:
    `referenced_vocoder_samples(state: &SavedState) -> BTreeSet<String>` and
    `sweep_vocoder_store(dir: &Path, keep: &BTreeSet<String>) -> Result<()>`; reuse `vocoder_samples_dir`,
    `document_name`, `vocoder_sample_path` and `write_atomic`. No new public function is required and no new module.
- Modify `rust/crates/acid-app/tests/persist.rs`: add the sweep tests beside the existing vocoder tests
  (`a_vocoder_sample_name_survives_save_and_load`/`a_robot_slot...`). No kit tests need changing; existing
  `rust/crates/acid-app/tests/kits.rs::{a_save_removes_a_wav_for_a_voice_that_lost_its_sample,
  a_save_keeps_a_wav_that_will_not_decode}` remain the proof the kit sweep is unchanged.
- Modify `rust/crates/acid-core/tests/common/mod.rs`: add `sine_amp`, `open_the_filter`, `decaying_env`,
  `pattern_with_notes`, `pattern_with_steps`; keep `#![allow(dead_code)]` and existing exports.
- Modify `rust/crates/acid-core/tests/amp_env.rs`, `chopper.rs`, `replayer_no_alloc.rs`, `voice_trim.rs`,
  `voice_source.rs`, `poly_sampler.rs`, `replayer.rs`, `sampler.rs`, `sequencer.rs`: remove only the duplicated
  helpers/constants listed above, import the shared copy, and remove now-unused imports. No assertions or fixture
  values change. `replayer_no_alloc` keeps its local allocator/count/reset.
- Modify `docs/guide/src/33-the-vocoder.md`, `34-the-robot-voice.md`, `20-reference.md`, `docs/guide/check.sh`.
- Modify `plans/future/wishlist.md`.

## Tests and proof

New `acid-app/tests/persist.rs` tests (write first; they fail before the sweep exists):

1. `a_save_keeps_referenced_vocoder_samples_and_removes_orphans`: make live names in both a device slot and a rack
   global slot, write their files plus an unreferenced `Orphan.wav` into `<data>/vocoder`, save; assert both live files
   still exist, the orphan is gone, `state.json` exists, and the saved slots still name the files.
2. `a_save_leaves_unrelated_files_outside_and_inside_the_vocoder_store`: with an orphan present, put `notes.txt`,
   `Voice.mp3`, a directory named `Folder.wav`, and sibling `<data>/outside.wav` (plus a file under `<data>/kits/`);
   save; assert only the canonical orphan `.wav` is removed and every unrelated path is byte-for-byte untouched.
3. `a_save_with_a_missing_or_empty_vocoder_store_is_safe`: saving with no `<data>/vocoder` succeeds and does not
   create it; saving with an empty store succeeds and leaves it empty.
4. `a_failed_state_save_does_not_sweep_the_vocoder_store`: reference a live file and put an orphan beside it; make
   the state write fail (create a directory at `<data>/state.tmp`, the temp path `write_atomic` writes) and assert
   `save` is `Err`, both WAVs remain, and live references are untouched.
5. `an_unreadable_vocoder_store_is_reported_and_touches_no_files`: put a regular file at `<data>/vocoder`, save a
   valid state, and assert `save` is `Err` with the store path in the error, the state file was still committed, and
   the blocking path's bytes are unchanged. (This is the portable unreadable/not-a-directory case; no permission
   bits are relied on.)
6. The existing kit sweep tests above run unchanged and stay green; the existing vocoder name/save/load tests run
   unchanged (a missing store is now a no-op) and stay green.

Helper-refactor proof: `cargo nextest run --workspace` must report the same passed/skipped counts before and after
(no tests deleted); `cargo clippy --workspace --all-targets -- -D warnings` catches any leftover unused imports;
`cargo fmt --check` is clean. A grep audit after the move confirms no remaining declarations of `sine`, `flat`,
`open_tone`, `open_the_filter`, `decaying_env` or either `pattern_with` outside `tests/common/mod.rs` (except the
documented file-specific variants).

### TDD task list

- [x] **Task 1: Vocoder store sweep on successful save**
  - **Files:** `rust/crates/acid-app/src/persist.rs`; `rust/crates/acid-app/tests/persist.rs`.
  - **Step 1:** Write the failing tests 1–5 in `tests/persist.rs` (use `store_vocoder_sample`/`vocoder_sample_path`
    for realistic names and direct byte writes for orphans; build a `SavedState` with a device slot plus a
    `global.slots[0].sample` reference, or a `Rack` plus a global slot where convenient).
  - **Step 2:** Run `cargo test -p acid-app --test persist` from `rust/` and confirm the tests fail for the expected
    reasons (orphan remains; unreadable store is currently ignored). Note the failure in `## Progress`.
  - **Step 3:** Implement `referenced_vocoder_samples` and `sweep_vocoder_store` in `persist.rs` and call the sweep
    from `save` only after `write_atomic` succeeds. Keep the `save` signature, `SAVE_VERSION`, JSON shape and kit
    `write_folder` code unchanged. Import `BTreeSet`; add concise module doc comments explaining why the sweep lives
    in `save`, the canonical-`.wav` rule, and the missing/unreadable-dir rule.
  - **Step 4:** Run gates from `rust/`:
    `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
    Confirm the existing `kits.rs` sweep tests and existing vocoder/robot persistence tests are green.
  - **Step 5:** Update `## Progress` and commit (e.g. `Sweep orphaned vocoder samples on save`).

- [x] **Task 2: Finish deduplicating `acid-core` test helpers**
  - **Files:** `rust/crates/acid-core/tests/common/mod.rs`, `amp_env.rs`, `chopper.rs`, `replayer_no_alloc.rs`,
    `voice_trim.rs`, `voice_source.rs`, `poly_sampler.rs`, `replayer.rs`, `sampler.rs`, `sequencer.rs`.
  - **Step 1:** Record a baseline from `rust/`: `cargo nextest run -p acid-core` (or count from the last workspace
    run), and confirm the duplicate declarations listed in "What is wrong today" with grep. This is a pure refactor,
    so there is no new failing test; the proof is unchanged tests plus the same test count.
  - **Step 2:** Add the shared helpers to `common/mod.rs` as designed (`sine_amp`; `open_the_filter`;
    `decaying_env`; `pattern_with_notes`; `pattern_with_steps`) and move each duplicated implementation out of the
    nine test files. Preserve exact fixture values: `amp_env` keeps its local `open_tone` (`decay: 0.35`);
    `voice_trim` uses `sine_amp(..., 0.5)` and calls the shared two-setting `open_the_filter` before setting
    resonance 0 and decay 1; `voice_source` uses the shared 48 kHz `sine` (all its `sample_rate` locals are
    `48_000.0`); `poly_sampler` updates its five `decaying_env(&mut sampler)` calls to
    `sampler.set_amp_env(decaying_env())`; `sampler`/`sequencer` alias `pattern_with_steps as pattern_with`;
    `poly_sampler`/`replayer`/`replayer_no_alloc` alias `pattern_with_notes as pattern_with`. Remove now-unused
    imports. Do not edit any file under `rust/crates/acid-core/src/`.
  - **Step 3:** Run gates from `rust/`:
    `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
    Confirm the test count is unchanged and no test assertions moved.
  - **Step 4:** Update `## Progress` and commit (e.g. `Share the remaining acid-core test helpers`).

- [x] **Task 3: Document the sweep and clean the wishlist**
  - **Files:** `docs/guide/src/33-the-vocoder.md`, `34-the-robot-voice.md`, `20-reference.md`,
    `docs/guide/check.sh`; `plans/future/wishlist.md`.
  - **Step 1:** Add the save-time sweep sentence to pages 33 and 34 and the `vocoder/` row of page 20, precisely
    naming the live-session limit ("no slot in the session names"), kept files and untouched non-store files. Add the
    matching Phase 57 pins to each page's fact list in `docs/guide/check.sh`.
  - **Step 2:** In `plans/future/wishlist.md`, delete the stale compressor-with-makeup entry (shipped phase 44/45)
    and the vocoder-sweep entry this phase takes, cleaning up the now-empty headings. Do not add compressor work.
  - **Step 3:** From the repo root run `./docs/guide/check.sh` and confirm `guide: ok`. (Docs/wishlist only: the Rust
    gates are not required for this task, but the branch as a whole is rerun before review.)
  - **Step 4:** Update `## Progress` and commit (e.g. `Document the vocoder sweep and clear the wishlist`).

- [x] **Task 4: Branch review (read-only reviewer, strong tier)**
  - **Files:** none (review only; findings are fixed by the executor on this branch).
  - **Step 1:** Dispatch a fresh read-only reviewer (one that did not write the code; strong tier as AGENTS.md names)
    with the branch diff against `main`, this plan's Files/Interfaces, Design, Review Focus and Global Constraints,
    and `AGENTS.md`. It answers: does the branch do what this plan said and only that; does it break any AGENTS.md
    convention; what is left untested and is that deliberate; are the Review Focus cases covered.
  - **Step 2:** Act on findings: fix code/test/doc findings on the branch, rerun the Rust gates and
    `./docs/guide/check.sh`, record what was found and done in `## Progress`, and commit.
  - **Step 3:** Confirm no `takka-acid` or `Xvfb` is left running and the branch is ready for the PR (never push to
    `main`).

## Global Constraints

- Save contract: do not change `SAVE_VERSION` (`50`), `SavedState`/`SavedSlot` field names or order, or the JSON
  written by `save`; the sweep reads existing `sample` names only. No new dependency.
- No UI/face change, no new control, no screenshot. No CHOPPER/Signalsmith signal-path change or dependency removal.
- Sweep only files the module itself writes: canonical regular `<name>.wav` direct entries under `<data>/vocoder`;
  never follow symlinks, recurse or remove anything outside that directory.
- A failed state write must return before any sweep; a missing vocoder directory is a no-op; an unreadable store
  deletes nothing and reports an error through `persist::save`'s existing result.
- The test-helper task is a pure refactor: no production code, no test deletions, no assertion or fixture-value
  changes, and the same test count.
- Gates after every Rust task, from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Run `./docs/guide/check.sh` from the repo root when the guide moved. Kill any `takka-acid`/`Xvfb` you launch (none
  are expected this round); never push directly to `main`.
- Branch from merged `main` (`4e97b83a`) on a narrow phase-57 branch (e.g. `phase-57-cleanups`); PR at the end after
  review.

## Review Focus

- **Sweep safety:** every device-slot and global-slot `sample` name is kept; only unreferenced canonical `.wav`
  regular files under `<data>/vocoder` are removed; non-WAVs, directories, symlinks, temporary files and files outside
  the store are untouched; a missing directory is a no-op; an unreadable/not-a-directory store reports an error and
  deletes nothing.
- **Save ordering:** serialization/write failure means no deletion; a successful state write is committed before any
  removal; removal errors surface, and no referenced file is ever a candidate. No save format/version change.
- **Kit sweep unchanged:** `write_folder` is untouched and its existing stale/undecodable-WAV tests stay green.
- **Test harness:** shared helpers live only in `tests/common/mod.rs`; no test file keeps a duplicate of the moved
  helpers; fixture-specific variants stay local; no assertion, fixture value or test count changes; no production
  code is edited.
- **Book and wishlist:** guide pages 33/34/20 describe the save-time cleanup with the live-session limit and pins pass
  `docs/guide/check.sh`; the stale compressor makeup entry and the vocoder sweep wishlist entry are gone; no
  compressor work is added; no screenshots changed.

## Non-goals

- No new feature, dependency, save-version bump, save-field change, UI/face change or screenshot retake.
- No change to `store_vocoder_sample`, `restore_vocoder_sample`, `write_folder`, kit saving or the sample store
  location/format.
- No sweeping on recovery snapshots, exported song files, or imported songs; no scanning of `<data>/songs` for names
  referenced by non-open songs.
- No CHOPPER/Signalsmith signal-path change or dependency removal (left recorded in phase 55/56).
- No compressor work; only removal of the stale wishlist entry.
- No production-code changes in `acid-core` and no new tests for the helper refactor beyond the existing suite.

## Player decisions

None that cannot be settled from the brief and existing code/conventions. The design rulings above (sweep in
`persist::save`, committed-state keep set, canonical `.wav` only, missing-is-no-op/unreadable-is-error, live-session
only) are recorded with their costs in the Design section so a reviewer can challenge them.

## Progress

- Branch `phase-57-cleanups` planned from merged `main` (`4e97b83a`); plan written. No task started yet.
- Task 1 (vocoder store sweep): done. Added tests 1–5 in `rust/crates/acid-app/tests/persist.rs`; the targeted run
  (`cargo test -p acid-app --test persist`) failed for the expected reasons before implementation (orphans remained in
  tests 1 and 2; the unreadable store returned `Ok` in test 5; tests 3 and 4 passed because no sweep existed yet).
  Implemented `referenced_vocoder_samples` and `sweep_vocoder_store` in `rust/crates/acid-app/src/persist.rs`, called
  from `save` only after `write_atomic` succeeds; `SAVE_VERSION` stays `50`, save JSON unchanged and `write_folder`
  untouched. Gates from `rust/`: `cargo nextest run --workspace` (2763 passed, 1 skipped), `cargo clippy --workspace
  --all-targets -- -D warnings` and `cargo fmt --check` all green; existing kit sweep and vocoder/robot persistence
  tests stay green.
- Task 2 (shared `acid-core` test helpers): done. Baseline `cargo nextest run -p acid-core` was 623 passed,
  0 skipped. Added `sine_amp`, `open_the_filter`, `decaying_env`, `pattern_with_notes` and `pattern_with_steps` to
  `rust/crates/acid-core/tests/common/mod.rs`; `sine` now delegates to `sine_amp`. Removed the duplicated
  declarations/consts from all nine test files (`amp_env`, `chopper`, `replayer_no_alloc`, `voice_trim`,
  `voice_source`, `poly_sampler`, `replayer`, `sampler`, `sequencer`) and imported/aliased the shared copies;
  file-specific fixtures stayed local (`amp_env::open_tone`, `chopper`'s per-slice/scaled breaks and flat env,
  `voice_trim`'s resonance/decay settings at each site, `live_stretch`/`drums`/`stretch` helpers, per-binary
  allocator counters and typed render helpers). No production code changed, no test deleted, no assertion or fixture
  value changed. Gates from `rust/`: `cargo nextest run --workspace` (2763 passed, 1 skipped — same as Task 1),
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` all green; grep audit leaves only
  the documented local `amp_env::open_tone` and the file-specific `drums`/`live_stretch` sines plus unrelated `SR`
  consts in files outside this task's list.
- Task 3 (guide pages/pins and wishlist cleanup): done. Added the save-time sweep wording to
  `docs/guide/src/33-the-vocoder.md`, `34-the-robot-voice.md` and the `vocoder/` row of `20-reference.md` — files in
  `vocoder/` that no slot in the session names are removed, named files are kept, non-store files are left alone, and the
  sweep reads only the session being saved (a non-open song does not keep its samples). Added the Phase 57 pin block to
  `docs/guide/check.sh` for pages 33/34/20. Removed the stale `A compressor with makeup gain` entry and its now-empty
  `## The next round, most likely` heading, and the `A sample store that sweeps orphaned files` entry with its now-empty
  `## The vocoder` heading, from `plans/future/wishlist.md`; no compressor work added. `./docs/guide/check.sh` from the
  repo root: `guide: ok`. No screenshots (no face change).
- Task 4 (branch review): done. Fresh read-only strong-tier reviewer read the complete `4e97b83a..f982e774`
  diff against the plan and `AGENTS.md`; no Critical or Important findings. Minor findings acted on: (1) ticked Task 3's
  checkbox; (2) coverage gap for the symlink entry guard, non-canonical `.wav` name guard and nested-store guard — added
  a leading-space `" Padded.wav"` non-canonical name and a `#[cfg(unix)]` symlink entry to
  `a_save_leaves_unrelated_files_outside_and_inside_the_vocoder_store`, added
  `#[cfg(unix)] a_save_does_not_follow_a_symlinked_vocoder_store`, and tightened `sweep_vocoder_store` to skip a
  symlinked `<data>/vocoder` directory via `symlink_metadata` (so no file outside the data dir is reachable); (3) page 02's
  short `vocoder/` bullet was left as-is as the reviewer allowed: it stays true and pages 20/33/34 carry the save-time
  rule; (4) keep-set semantics (any slot's `sample` name, regardless of current kind) accepted as matching the plan and
  loader; (5) removal-error propagation remains covered by the propagated `?` path rather than a new failure-injection
  test (the NotFound race is ignored as planned). Gates after the review fixes from `rust/`:
  `cargo nextest run --workspace` (2764 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh` was `guide: ok` after Task 3 and the guide did not move again. No
  `takka-acid`/`Xvfb` launched. Branch ready for PR; do not push to `main`.
