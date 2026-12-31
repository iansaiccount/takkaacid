# Phase 69.14 — Split the demo songs into a module folder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split the 38k-line `rust/crates/acid-app/src/demo.rs` into one file per song plus a shared song-authoring library and separate cross-song/shared-test modules, with no change to song data, public API, save format or rendered output.

**Architecture:** Keep `src/demo.rs` as the thin module root (`Demo`, `load_into`, `songs()`, `seed()`, `NEW_SONG`) and add a sibling `src/demo/` folder (modern Rust 2018 module-folder layout; `acid_app::demo` paths stay unchanged). `demo/authoring.rs` owns the shared pattern/chord/device/mix/effect/automation/form builders and the `patches` preset table. Each of the 16 songs gets `demo/<song>.rs` with its builder, its private original-line/drums/progression helpers, and its own `#[cfg(test)] mod tests` alongside it. Shared test helpers live in `demo/test_support.rs`; cross-song tests live in `demo/contract_tests.rs`.

**Tech Stack:** Rust, `acid-core` pattern/drum/pitch types, `acid-app` persistence/arrangement/automation data, cargo nextest/clippy/fmt, mdBook guide check.

**Spec:** Approved design from the player conversation (2026-12-31): per-song files + shared authoring library + co-located per-song tests, no behaviour/data change; final action is push, PR and phase close.

## Global Constraints

- **Pure refactor:** no changes to any song's patterns, devices, knobs, effects, mix, automation, envelopes, name/order, public API (`Demo`, `Demo::load_into`, `songs`, `seed`, `NEW_SONG`), `demo_render.rs`, save format/`SAVE_VERSION`, or UI. The only non-move edits are imports, module visibility, file/module docs, test-module placement and the song-skill path note.
- Preserve every test name and test count: `cargo nextest run --workspace` must report the same **3331 passed, 1 skipped** after each task.
- Use the Rust 2018 module layout: `src/demo.rs` plus `src/demo/*.rs` submodules declared in `demo.rs` (`mod authoring;`, `mod slow_acid;`, …). Do not introduce `mod.rs` or rename the public `demo` module.
- Shared helper names and signatures stay exactly as they are today (`line`, `bar`, `variations`, `drum_variations`, `saved_device`, `effect_slot`, `strip_mix`, `form`, `cycle`, `place_form`, `points`, `lane`, `clip_envelope`, chord/note/arp helpers, `patches`), moved once into `demo/authoring.rs`; no second copy and no wrapper re-export list in `demo.rs`.
- Visibility is minimal: `pub(super)` on `authoring` helpers and song `song()` builders, `pub(super)` on shared test helpers, and song-private helpers are private unless the temporary Task 1 test placement needs `pub(super)` (Task 2 restores privacy).
- Gates after every task: from `rust/` `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; from repo root `./docs/guide/check.sh`. After `cargo fmt`, re-read regions before any further anchored edit.
- Commit only the task's files; keep `## Progress` current; never push to `main`; leave pre-existing `takka-acid`/`Xvfb` processes alone.

## Review Focus

- **A song's data changed during the move:** hidden edits while cutting/pasting; catch with identical test count/names plus `git diff -M` review that the song functions are movement only, and the 16 full-song render tests.
- **A helper was duplicated or left in `demo.rs`:** shared builders split across two modules; catch with `grep` for each helper name showing one definition in `demo/authoring.rs` and imports elsewhere.
- **Public or private API drift:** `demo::songs/seed/NEW_SONG/Demo` signatures unchanged for main/persist/tests/examples; no new `pub` surface on song modules; `demo.rs` no longer carries tests.
- **Broken visibility after the test move:** per-song tests must still reach their own song-private helpers; cross-song tests must still use the shared test helpers from `test_support.rs` without duplicating a harness.
- **Oversized files or half-split:** `demo.rs` should be a thin facade, each song file holds its own data and tests, and `contract_tests.rs` holds only cross-song tests; the skill path note must point to the new layout.

## Task 1: Module folder, shared authoring library and 16 song files (tests temporarily stay in `demo.rs`)

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Create: `rust/crates/acid-app/src/demo/authoring.rs`
- Create: `rust/crates/acid-app/src/demo/slow_acid.rs`
- Create: `rust/crates/acid-app/src/demo/hard_techno.rs`
- Create: `rust/crates/acid-app/src/demo/blues.rs`
- Create: `rust/crates/acid-app/src/demo/rock.rs`
- Create: `rust/crates/acid-app/src/demo/funk.rs`
- Create: `rust/crates/acid-app/src/demo/acid_jazz.rs`
- Create: `rust/crates/acid-app/src/demo/fast_acid.rs`
- Create: `rust/crates/acid-app/src/demo/feeling_love.rs`
- Create: `rust/crates/acid-app/src/demo/stay.rs`
- Create: `rust/crates/acid-app/src/demo/bookem.rs`
- Create: `rust/crates/acid-app/src/demo/tabla_trance.rs`
- Create: `rust/crates/acid-app/src/demo/italo_rave.rs`
- Create: `rust/crates/acid-app/src/demo/canon_in_d.rs`
- Create: `rust/crates/acid-app/src/demo/bristol_rain.rs`
- Create: `rust/crates/acid-app/src/demo/velvet_soul.rs`
- Create: `rust/crates/acid-app/src/demo/made_to_love.rs`
- Modify: `plans/phase 69/14-split-demo-songs.md` (`## Progress`)
- Test: existing `demo.rs` unit tests (unchanged test bodies, unchanged count)

**Interfaces:**
- Consumes: the current `demo.rs` at `7ef9d785` (38,168 lines) whose shared helpers are at the top and lines ~9,350–9,638 and whose 16 song builders are `slow_acid`, `hard_techno`, `blues`, `rock`, `funk`, `acid_jazz`, `fast_acid`, `feeling_love`, `stay`, `bookem`, `tabla_trance`, `italo_rave`, `canon_in_d`, `bristol_rain`, `velvet_soul`, `made_to_love`.
- Produces: `demo.rs` facade (`Demo`, `load_into`, `songs()`, `seed()`, `NEW_SONG`, module declarations, temporary tests module); `demo/authoring.rs` with `pub(super)` shared helpers and `pub(super) mod patches` (`patch`, `SAW`, `SQUARE`); each `demo/<song>.rs` with `pub(super) fn song() -> Demo` plus that song's private helpers temporarily `pub(super)` where the tests in `demo.rs` call them (`<song>_line`, `<song>_drums`, `<song>_progression`).

- [ ] **Step 1: Create `demo/authoring.rs`.** Move every shared authoring helper out of `demo.rs` into `src/demo/authoring.rs` exactly as written, adding `pub(super)` visibility and the needed imports (`acid_core::*`, `crate::arrangement::*`, `crate::automation::*`, `crate::device::DeviceKind`, `crate::effects::*`, `crate::knobs::Knob`, `crate::persist::*`): `bank_of`, `Hit`, `line`, `GHOST`, `variations`, `sparser`, `Strike`, `bar`, `without`, `also`, `drum_variations`, `patches` (`patch`, `SAW`, `SQUARE`), `PlayedNote`, `MonoStep`, `note_bar`, `note_bar_on`, `slice_bar`, `broken_chord`, `chord_stabs_on`, `broken_chord_on`, `held_chord_on`, `add_chord`, `held_chord`, `stab_chords`, `arp_bar`, `arp_bar_in_order`, `saved_device`, `effect_slot`, `strip_mix`, `form`, `cycle`, `place_form`, `points`, `lane`, `clip_envelope`. Keep the existing helper doc comments; no bodies change.

- [ ] **Step 2: Create the 16 song files.** For each song, move its `fn <song>() -> Demo` block and its own private helpers (`<song>_line`, `<song>_drums`, `<song>_progression`, and any other helper used only by that song) into `src/demo/<song>.rs`, rename the public entry point to `pub(super) fn song() -> Demo`, import `use super::authoring::*;` (plus `crate::*`/`acid_core::*` types the song uses), and mark any helper the existing tests call as `pub(super)`. Do not change any literal, table, comment or name. The 16 files are the list above; keep each song's tests out of these files for this task.

- [ ] **Step 3: Shrink `demo.rs` to the facade plus the existing test module.** Keep the module doc (updated to describe `src/demo/<song>.rs` and `src/demo/authoring.rs`), `Demo`/`load_into`, `songs()` calling the 16 `pub(super) fn song()` builders in the same order, `seed()`, `NEW_SONG`, the `mod` declarations for `authoring` and the 16 songs, and the existing `#[cfg(test)] mod tests` unchanged in test names/assertions. In the tests module import the moved authoring helpers (`use super::authoring::*;`) and each moved song helper the tests call (`use super::slow_acid::{slow_acid_line, slow_acid_drums};` etc.), and original-test-only helpers (`bank`, `struck`, `pattern_audible`) stay in the tests module for now. Fix imports until the full suite compiles; no test logic changes.

- [ ] **Step 4: Verify, record Progress, commit.** Run all gates (`cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`). Confirm test count is still 3331 passed / 1 skipped and `demo.rs` is now ~700–900 lines (facade + tests). Record base/final line counts, commit hash and gates in Progress; commit only this task's files.

## Task 2: Move tests beside their songs, cross-song tests and shared test helpers; update skill paths

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Create: `rust/crates/acid-app/src/demo/test_support.rs`
- Create: `rust/crates/acid-app/src/demo/contract_tests.rs`
- Modify: all 16 `rust/crates/acid-app/src/demo/<song>.rs` (append `#[cfg(test)] mod tests`)
- Modify: `.agents/skills/takkaacid-song/SKILL.md` (path note: `src/demo.rs` facade, `src/demo/<song>.rs` songs, `src/demo/authoring.rs` shared helpers, co-located tests)
- Modify: `plans/phase 69/14-split-demo-songs.md` (`## Progress`)
- Test: all 16 per-song test modules plus `contract_tests.rs`

**Interfaces:**
- Consumes: Task 1 facade/song/authoring files; `#[cfg(test)] mod tests` currently in `demo.rs`.
- Produces: `demo.rs` ~150 lines with `#[cfg(test)] mod test_support;` and `#[cfg(test)] mod contract_tests;` and no test bodies; `demo/test_support.rs` with `pub(super) fn bank`, `pub(super) fn struck`, `pub(super) fn pattern_audible` (and only shared test helpers actually reused); each song file with its own `#[cfg(test)] mod tests { use super::*; use crate::demo::test_support::*; ... }`; `demo/contract_tests.rs` with the cross-song tests (`there_are_sixteen_demos_in_order_and_no_two_share_a_name`, `every_demo_plays_something_the_engine_can_reach`, `a_demos_sixteen_variations_are_all_different`, `every_demo_starts_from_its_own_line`, `every_demo_patch_is_inside_the_engine_and_its_own`, `a_first_run_opens_on_the_single_machine_starter_under_a_new_name`, `all_sixteen_demos_are_full_racks`, `every_demo_loads_its_whole_rack_and_timeline`, `every_demo_texzy_patch_keeps_its_native_algorithm_after_load`, `full_song_automation_contract_holds`, `dance_songs_end_every_drop_on_a_fill_or_turnaround`); song-private helpers (`<song>_line`, `<song>_drums`, `<song>_progression`) restored to private visibility.

- [ ] **Step 1: Extract shared test helpers.** Move `bank`, `struck` and `pattern_audible` from the test module into `src/demo/test_support.rs` as `pub(super)`, with their existing imports/doc comments; declare `#[cfg(test)] mod test_support;` in `demo.rs`. Keep any test-only helper that only one song uses inside that song's test module.

- [ ] **Step 2: Move cross-song tests.** Move the 11 cross-song tests listed in Interfaces (the per-demo order/shape tests at the top of `mod tests` and the automation-contract/drop-fill tests at the end) into `src/demo/contract_tests.rs`, with `use super::*; use super::test_support::*;` and only the extra imports they need, and declare `#[cfg(test)] mod contract_tests;` in `demo.rs`. Do not rename or alter assertions.

- [ ] **Step 3: Move per-song tests beside each song.** For each of the 16 songs, move that song's `#[test]` functions (the 6–7 tests named `<song>_...` in the current `mod tests`, e.g. Slow Acid's 7 tests through Made to Love's) into a `#[cfg(test)] mod tests` at the bottom of `src/demo/<song>.rs`, preserving every test name, helper-local closure and assertion exactly. Each module starts with `use super::*; use crate::demo::test_support::*;` plus needed imports. Restore song-private helpers (`<song>_line`, `<song>_drums`, `<song>_progression`) to private (the child test module can still call them through `use super::*`), leaving only `pub(super) fn song() -> Demo` visible to the facade. Remove the now-empty test module/helpers from `demo.rs`.

- [ ] **Step 4: Update skill path note and verify.** In `.agents/skills/takkaacid-song/SKILL.md`, replace the "Song data lives in `rust/crates/acid-app/src/demo.rs`" / `demo.rs` mentions with the new layout (`src/demo.rs` facade, one `src/demo/<song>.rs` per song with its tests, shared builders in `src/demo/authoring.rs`, shared test helpers in `src/demo/test_support.rs`, cross-song tests in `src/demo/contract_tests.rs`). Also `grep -rn "src/demo.rs" rust docs README.md EAR_TESTING.md .agents` and update live project docs/skill references (do not rewrite historical plans). Run all gates; test count must still be 3331 passed / 1 skipped. Record Progress and commit only this task's files.

## Task 3: Independent review, final gates, push branch and open the PR

**Files:**
- Modify: `plans/phase 69/14-split-demo-songs.md` (`## Progress`)
- Modify: `plans/phase 69/00-phase-69.md` (phase state complete, plan 14 entry, PR link)
- Test: full gates plus reviewer verdict

**Interfaces:**
- Consumes: Task 1–2 commits; base commit saved in Progress.
- Produces: reviewer-approved branch, green gates, pushed `phase-69-feeling-love` branch and a pull request against `main` with the phase's summary.

- [ ] **Step 1: Independent read-only review.** Save the full diff since the pre-refactor base (e.g. to `.superpowers/review-69-14-diff.txt` with `--stat`) and dispatch a fresh read-only reviewer subagent (did not write the code; strong tier) to judge the refactor against this plan and `AGENTS.md`: pure move/no data change, helper deduplication, visibility, test placement/count, skill path update, no missing/extra work. Record its findings and fixes in Progress; apply any findings yourself; re-run all gates.
- [ ] **Step 2: Close the phase and open the PR.** Update `plans/phase 69/00-phase-69.md` with plan 14 and the phase-complete state, commit the final Progress/overview, push the branch (`git push -u origin phase-69-feeling-love`), open a pull request against `main` describing all phase 69 work (plans 10–14: seven original demos as full songs, sketch-path retirement, BANKS pager + shared patch filter, docs/screenshots, demo module split) with gate results, then record the PR number/link in `00-phase-69.md` and plan 14 Progress and push the record commit. Never push to `main` directly.

## Non-goals

- No song data, musical, audio, save-file, UI or guide-content changes.
- No redesign of the song-authoring API or conversion to data tables.
- No change to `demo_render.rs` or `acid-core`.
- No merge of the PR by the executor unless the player asks; open it for review.

## Progress

- [x] Task 1 — module folder, authoring library, 16 song files (tests temporarily in demo.rs) — base `fa066d6`; implementation commit `fcb87d17`. `demo.rs` reduced from 38,168 to 13,764 lines (82-line facade + existing 13,681-line `mod tests` left in place for Task 2); `demo/authoring.rs` (472 lines) holds the shared helpers once, 16 `demo/<song>.rs` files hold their song builders and song-private helpers (helpers called by the still-resident tests are temporarily `pub(super)`); song/helper blocks verified identical apart from visibility/entry rename/imports and rustfmt wrapping. Gates: `cargo nextest run --workspace` 3331 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`.
- [x] Task 2 — per-song tests, test_support, contract_tests, skill paths — implementation commit `04ae219c`. `demo.rs` reduced from 13,764 to 87 lines: a facade with `#[cfg(test)] mod test_support;` and `#[cfg(test)] mod contract_tests;`, no test bodies. Created `demo/test_support.rs` (`pub(super) fn bank`, `struck`, `pattern_audible`, 36 lines) and `demo/contract_tests.rs` (the 11 cross-song tests, 705 lines). Moved all 106 per-song tests into `#[cfg(test)] mod tests` at the bottom of their 16 `demo/<song>.rs` files (7 each for slow_acid, hard_techno, blues, rock, funk, acid_jazz, fast_acid, feeling_love, bookem, tabla_trance; 6 each for stay, italo_rave, canon_in_d, bristol_rain, velvet_soul, made_to_love), preserving test names and assertions; restored song-private helpers (`<song>_line`, `<song>_drums`, `<song>_progression`) to private, leaving only `pub(super) fn song()`. Updated `.agents/skills/takkaacid-song/SKILL.md` live path references to the new layout (`demo.rs` facade, `demo/<song>.rs` with co-located tests, `demo/authoring.rs`, `demo/test_support.rs`, `demo/contract_tests.rs`). Gates: `cargo nextest run --workspace` 3331 passed, 1 skipped (identical test names); `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`.
- [x] Task 3 — independent review, phase close, push and PR — independent read-only review verdict: **OK with notes**, no P0/P1 findings. Verified pure move/no data change across all 16 song blocks, every shared helper defined once in `demo/authoring.rs`, `demo.rs` 87-line facade with no test bodies, 106 per-song tests + 11 cross-song tests preserved name-for-name, minimal visibility, no catalogue `_` arm/duplication/dead code, and skill paths accurate. Low notes applied: `docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md` path references updated to the split layout; Task 1 Progress `authoring.rs` line count corrected 458→472. Informational: songs without song-private helpers use minimal explicit imports instead of a `use super::*` glob (accepted, compiles/clippies clean). Final gates at HEAD after these doc edits: `cargo nextest run --workspace` 3331 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. Phase 69 closed in `00-phase-69.md` (state complete); branch pushed to `origin/phase-69-feeling-love` and PR #118 opened at https://github.com/iansaiccount/takkaacid/pull/118.
