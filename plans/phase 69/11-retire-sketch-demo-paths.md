# Retire sketch-only demo paths Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** With all sixteen demos converted to full-rack arranged songs, remove every sketch-only demo path, helper, sidecar drum array, loader branch, guard wording and sketch-only test/render so there is one demo model and one loader.

**Architecture:** `Demo` becomes `{ name, state }`; `main`'s `LoadDemo` always runs the full-song rack/timeline load path; `ui::banks` loses `full_demos` and the sketch guard strings; `demo_render` keeps only full-song rendering (`render_song`); tests cover all sixteen full songs, the full-song automation contract over 16 songs, and drop-ending fills for the three acid songs plus the existing dance songs.

**Tech Stack:** Rust, `acid-app` demo/render/UI modules, cargo nextest/clippy/fmt, mdBook guide check.

**Spec:** `docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md` (`## Migration and cleanup`, `## Tests and gates`). Skill: `.agents/skills/takkaacid-song/SKILL.md`.

## Global Constraints

- No audio-engine, automation-engine, save-file/`SAVE_VERSION`, MIDI or device-catalogue change; no UI redesign beyond removing the retired sketch guard state.
- Keep `demo::songs()` at sixteen entries in the same order; all are full-rack songs with `Demo { name, state }`.
- Keep the single-303 starter for first run and `NEW` (`demo::seed()` = `persist::new_song()` named `New song`), never a full demo rack.
- Preserve all existing full-song data/tests except where the retired sidecar or `is_full_song` is referenced; no changes to the nine newer songs' music data.
- Every change ends with all gates green: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, then `./docs/guide/check.sh`. After `cargo fmt`, re-read changed regions before any further anchored edit.
- Commit only the task's files and record the result in `## Progress`.

## Review Focus

- **A sketch arm left behind:** `DemoRoute`, `Demo::route`, `Demo::is_full_song`, `Demo.drums`, `demo::drum_banks`, `load_drum_bank`, `apply_drum_bank`, `demo_drum_swing`, `full_demos`, `render_line`/`render_drums`/`render_together`, `engine_for` or sketch guard strings surviving or being called; grep the whole crate and examples/tests.
- **`LoadDemo` partially loading on a drum/chopper face:** any branch keeping `apply_saved`, `convert_demo_bank` or `clear_song_data` for demos; loading any index from any face must replace the whole rack, effects, arrangement and `PlaybackSource::Song` under a new unsaved `New song`.
- **Retired test files or tests still compiling against removed APIs:** `tests/drum_banks.rs`, sketch takes in `tests/demo_levels.rs`, `Demo { drums }` literals; delete/replace rather than leave `#[allow(dead_code)]`.
- **Contract counts left at 9:** the cross-song automation contract and any full-song filters still use `is_full_song` or expect 9; they must cover all 16 and drop-fill assertions cover Slow Acid, Hard Techno Acid and Fast Acid plus Feeling Love, Bookem, Tabla Trance and Italo Rave.
- **Original grooves no longer pinned:** deleting `tests/drum_banks.rs` must not drop the invariant that the first seven songs' Drums device `A1–A8` are their original `drum_variations(groove, turnaround)`, and that Acid Jazz/Fast Acid grids are `EighthTriplet`/`ThirtySecond`.

## Task 1: Retire the sketch demo model, loader, renders and sketch tests

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Modify: `rust/crates/acid-app/src/demo_render.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/banks.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/tests/demo_levels.rs`
- Modify: `rust/crates/acid-app/tests/songs_live.rs`
- Modify: `rust/crates/acid-app/examples/earcheck-demos.rs`
- Delete: `rust/crates/acid-app/tests/drum_banks.rs`
- Modify: `plans/phase 69/11-retire-sketch-demo-paths.md` (`## Progress`)
- Test: the modified test files plus `demo.rs` unit tests

**Interfaces:**
- Consumes: the seven converted songs from plan 69.10 (each already has `A1–A8` originals and full song state).
- Produces: `pub struct Demo { pub name: &'static str, pub state: SavedState }`; `Demo::load_into(&self, rack: &mut Rack)`; `pub fn songs() -> Vec<Demo>`; `pub fn seed() -> SavedState`; `demo_render::render_song` as the only demo render; `banks::paint(ui, panel, scale, songs, session, wants_help)` without a device-kind argument.

- [ ] **Step 1: Remove the sketch model and loader.**
  - `demo.rs`: delete `Demo.drums`, `DemoRoute`, `Demo::is_full_song`, `Demo::route`, `drum_banks`, `load_drum_bank`, `apply_drum_bank`, `demo_drum_swing`, and the old `song()` single-bank helper if no converted song calls it (verify with grep). Keep `bank_of`, `variations`, `line`, `bar`, `without`, `also`, `drum_variations`, `sparser`, `patches`, `seed` (single-303 `persist::new_song()` named `New song`) and all full-song helpers. Update all sixteen `Demo { name, state }` literals and the module doc/comments (all sixteen full-rack arranged songs, no sketch path). Keep `NEW_SONG`.
  - `demo.rs` tests: remove `demo.drums` comparison loops from all per-song bank tests and `Demo { drums: ... }` literals; delete tests `a_drum_bank_takes_the_drum_machines_shuffle_when_the_document_has_one`, `a_drum_bank_without_a_drum_machine_falls_back_to_the_first_device_swing`; update `every_demo_plays_something_the_engine_can_reach`, `a_demos_eight_variations_are_all_different`, `every_demo_is_a_line_and_a_drum_bank` comments/names where they say sketch (their first-device A1–A8 checks stay valid), and `the_nine_newer_songs_are_full_racks` becomes `all_sixteen_demos_are_full_racks` expecting all 16 full. Add `every_demo_loads_its_whole_rack_and_timeline`: for each of the 16 demos, `load_into` into a default rack and assert devices/tracks match the state, `PlaybackSource::Song`, arrangement `end_bar() > 0`, every track has automation, and rack reverb slot 0 / delay slot 1 are on. Keep the per-song tests from plan 69.10 (first seven assert `A1–A8` originals via `<song>_line`/`<song>_drums`, grids and patches).
  - `demo_render.rs`: remove `render_line`, `render_drums`, `render_together`, `rack_of`, `render_rack`, `engine_for`, `LEVEL_RMS`, `LEVEL_TOLERANCE_DB`, `distance_db`, `at_level`; keep `render_song`, `bar_samples`, `file_name`, `SAMPLE_RATE`, `BLOCK`, `AUDIBLE_RMS`, `Rendered`, `Bar`, `resolve_demo_devices`; update module docs (one take per song).
  - `main.rs`: `Request::LoadDemo(index)` looks up `demo::songs().into_iter().nth(index)`, runs `confirm_replace("loading a demo")`, cancels edits/draft, calls `demo.load_into(&mut self.rack)`, closes device card, adopts pattern, clears pending patterns, calls `after_document_load`, resolves `kit_wanted`/`load_wanted_kits`, sets session name `NEW_SONG`, clears file/bank_file/rack_file/card, marks dirty, copies tooltips/autosave/eco. Delete the `DemoRoute` match, sketch 'Device'/'DrumBank' arms, and `convert_demo_bank` (verify no other caller; remove unused imports).
  - `ui/banks.rs`: remove `full_demos` field, comments/docs about sketch rows; `Kind::guard(self)` has no `device`/`full_demo` arguments and `Kind::Demo` answers `(REPLACE_HINT, REPLACE_SESSION)` like a song; remove `armed_hint`, `guard_message` and their tests if unused; `paint` loses its `kind: DeviceKind` argument and updates the row guard call; remove `DeviceKind` import if only used there; update unit tests for the new guard/rows.
  - `ui/mod.rs`: remove `full_demos` from the `Banks` construction and remove the `kind` argument passed to `banks::paint`.
  - `tests/songs_live.rs`: remove `full_demos` usage; rewrite the drum-face guard tests so every demo row on a drum machine warns about replacing the session (delete the sketch-grid guard test / `open_card_on_drums` sketch fixture behaviour as needed), remove `the_card_marks_which_demo_rows_are_full_songs`, keep card state/request tests. Keep/add a live test that loading a demo row asks `LoadDemo(index)` and the card closes/arms as before.

- [ ] **Step 2: Retire sketch tests/example.** 
  - Delete `rust/crates/acid-app/tests/drum_banks.rs` with `git rm` (its original-groove/grid invariants are pinned by the per-song tests in `demo.rs`; add any missing per-song assertion there instead of keeping the file).
  - `tests/demo_levels.rs`: remove `for_each_sketch` and all sketch tests (`every_sketch_renders_three_audible_takes_of_eight_bars`, `the_drum_take_reads_the_slot_it_plays`, `the_band_catches_a_take_twice_as_loud`, `a_demos_wave_comes_from_the_catalogues_own_mapping`, `the_band_is_one_and_a_half_db_wide`), remove `is_full_song` filters/calls, remove the `load_drum_bank`/`demo.drums` blocks in all per-song load tests, change synthetic fixtures to `Demo { name, state }`. Keep all sixteen `<song>_loads_...` and `<song>_renders_...` tests, the synthetic full-song/chopper tests, the CORGY/CEAZY amp-env seeding test, and `a_full_song_demo_renders_every_arranged_bar_audibly`; update docs/comments; fix unused imports.
  - `examples/earcheck-demos.rs`: always `render_song` and write one `<stem>-song.wav` per demo (16 files), print per-bar RMS/peak and warnings; drop the line/drums/song sketch loop, `LEVEL_RMS`/`level_note` and `at_level` references; update module docs.
  - `demo.rs` tests: update `full_song_automation_contract_holds` to iterate all 16 songs (no `is_full_song`) and assert `full_songs == 16`; extend `dance_songs_end_every_drop_on_a_fill_or_turnaround` with the three acid songs: Slow Acid bars 47/79/119, Hard Techno Acid bars 47/79/119, Fast Acid bars 47/79/151 must play drum fill slots (tom/snare roll with toms/snare hits/snare roll as chosen in plan 69.10 Progress; assert the actual fill slots/patterns and pinned final-bar crash at 127/127/159). Also ensure `every_demo_texzy_patch_keeps_its_native_algorithm_after_load` and `every_demo_patch_is_inside_the_engine_and_its_own` loop all 16 cleanly.

- [ ] **Step 3: Run gates, record Progress, commit.** Run all three cargo gates and `./docs/guide/check.sh`. Record the commit, test counts and any deferred doc/screenshot work for plan 13 in Progress, then commit.

## Non-goals

- No musical data changes to the 16 songs, no browser paging/filter work (plan 12), no guide/README/EAR_TESTING/screenshot updates (plan 13).
- No new save fields, no automation/audio engine changes.

## Progress

- [x] Task 1 — retire sketch model/loader/renders/tests — commit `bdee8bc7`. `Demo` is now `{ name, state }`; removed `drums`, `DemoRoute`, `is_full_song`, `route`, `drum_banks`, `load_drum_bank`, `apply_drum_bank`, `demo_drum_swing` and the dead drum-only pattern tables from Bookem, Tabla Trance, Canon in D and Bristol Rain (the sidecar copies were their only users); Feeling Love/Stay/Italo Rave now build their Drums device bank directly. `demo::songs()` stays the sixteen full-rack songs in order; `seed()` stays the single-303 `New song` starter. `main::LoadDemo` always loads the whole rack/timeline under `NEW_SONG`; removed `DemoRoute` arms and `convert_demo_bank`. `demo_render` now keeps only `render_song` (removed sketch takes, `rack_of`/`render_rack`, `engine_for`, `LEVEL_RMS`/`LEVEL_TOLERANCE_DB`/`distance_db`/`at_level`). `ui::banks` lost `full_demos` and the drum/sketch guard strings (`armed_hint`/`guard_message`); `paint` no longer takes a device kind and every demo row guards as replacing the session. Tests: deleted `tests/drum_banks.rs` (original A1–A8 grooves and Acid Jazz/Fast Acid grids remain pinned by the per-song `demo.rs` tests); removed sketch tests/fixtures/flags from `tests/demo_levels.rs` and kept all sixteen per-song load+render tests, synthetic/CORGY/CEAZY/chopper tests; `songs_live.rs` now asserts every demo row warns about the session on a drum machine and removed `full_demos`; `demo.rs` adds `every_demo_loads_its_whole_rack_and_timeline` and `all_sixteen_demos_are_full_racks`, extends the automation contract to all sixteen, and `dance_songs_end_every_drop_on_a_fill_or_turnaround` pins Slow Acid (47/79/119 fills, 127 slot 15 crash), Hard Techno Acid (47/79/119 fills, 127 slot 15 crash) and Fast Acid (47/79/151 fills, 159 slot 15 crash). `examples/earcheck-demos.rs` writes one `<stem>-song.wav` per demo. Deferred to plan 13: guide/README/EAR_TESTING/skill text and screenshots still describe sketches/old demo rows and the retired `DEMO BANKS` path (all 16 guide-check pins still pass). Gates: `cargo nextest run --workspace` 3311 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`). No app or Xvfb launched.
