# Sampler root DETECT Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Add a `DETECT` key to the sampler edit card's `ROOT` row that re-measures the selected zone's root from its
current playback region and writes it into the draft, leaving the root unchanged with a notice when no pitch is found.

**Architecture:** `acid-app/src/pitch.rs` gains `root_of_region`, slicing the zone's clamped playback region into the
existing whole-file estimator. `patch_library` gains `DetectedRoot`, `draft_detect_zone_root` and `detect_notice`;
the draft compile measures the zone and on a hit updates the document root, the compiled zone and the key-range layout
in place without re-decoding. The sampler edit card gets a `DETECT` key and `EditLayout::root_detect`, wired through
`EditAnswer::DetectZoneRoot` -> `device::Request::DetectZoneRoot` to a `main` handler that publishes the draft and
notices the result. Guide page 26 and the reference describe it.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** [`docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md`](../../docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md)

## Global Constraints

- **Label:** the key's face text is exactly `DETECT`; ASCII only; tooltip title `ROOT DETECT`.
- **Measurement window:** the selected zone's current playback region (`Region.start..Region.end`), clamped to the
  sample, passed through the existing `pitch::root_of` loudest-window-after-0.15s-skip logic. A region shorter than
  4096 samples or with no pitch returns `None`. Import's whole-file `root_of` behaviour is unchanged.
- **No pitch is not C3:** a button press with `None` leaves the draft's root and `dirty` flag untouched and notices
  `no pitch found in ZONE N; root unchanged`. A hit sets the root to the measured Hz, marks the draft dirty, updates the
  compiled patch's root and re-lays key ranges, and notices `detected ZONE N root <note> <hz> Hz`.
- **Draft contract:** nothing is written to disk; `SAVE`/`CANCEL`/`CLOSE`/outside-click semantics stay exactly as they
  are. `draft_detect_zone_root` compiles the draft at most once and does not re-decode on a hit.
- **Learnability:** the edit card's keys are not MIDI-learnable; `DETECT` adds no `PerformanceTarget` and no shipped
  template edit.
- **No save-format or audio-path change:** no `SAVE_VERSION` bump, no allocation/lock on the audio path.
- **Layout:** add `EditLayout::root_detect` in the root row beside `ROOT -/+`; no overlap at 0.65x/1x/1.6x; `DETECT`
  label fits its key at every scale; the `ROOT` readout still paints and fits at 0.65x; the key is absent when no zone
  is selected (zero-zone card). Use a named width constant, not a bare number.
- **Catalogues:** add `tips::Control::RootDetect` through the `catalogue!` list (one entry emits enum/ALL/tip); no `_`
  arm or `==` on a catalogue enum.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete.
- **Screenshots:** do not take one without checking with the player first.
- **Branch:** `phase-76-sampler-root-detect` from `main`. Every task commits on the branch.

## Review Focus

- **Region, not whole file:** a recording whose first half is 220 Hz and second half is 440 Hz re-detects to 220 Hz with
  the region trimmed to the first half and 440 Hz with the region trimmed to the second; a silent or sub-4096-sample
  region returns `None`. (Task 1 tests.)
- **Draft semantics:** a wrong-rooted zone re-detects to the measured root, `draft.dirty` becomes true, the returned
  compiled patch's root and auto ranges match the new root, and `patch.json` bytes are unchanged; a no-pitch zone stays
  clean with its old root. (Task 1 tests.)
- **Panel wiring:** clicking `DETECT` emits exactly one `Request::DetectZoneRoot { zone }` for the selected zone and the
  next frame emits none; hover shows the `ROOT DETECT` tip; `ROOT` and `DETECT` are absent when zero zones are
  selected. (Task 2 live tests.)
- **Fit:** the `DETECT` key and all edit rects lie inside the card with no overlaps at 0.65x/1x/1.6x, and the painted
  `DETECT` label is inside `root_detect` at every scale. (Task 2 tests.)
- **Guide matches the face:** `26-the-sampler.md` and `20-reference.md` describe `DETECT`, the current-playback-region
  assumption, and the no-pitch behaviour; `./docs/guide/check.sh` green; picture row updated only if the picture is
  retaken with the player's approval. (Task 3.)

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/pitch.rs` — `pub fn root_of_region(samples: &[f32], rate: f32, region: Region)
  -> Option<f32>` plus unit tests.
- Modify `rust/crates/acid-app/src/patch_library.rs` — `DetectedRoot`, `draft_detect_zone_root`,
  `detect_notice`; shared `document_ranges` layout helper used by `build_zones` and detection.
- Modify `rust/crates/acid-app/tests/patch_library.rs` — detection draft tests.
- Modify `rust/crates/acid-app/src/device.rs` — `Request::DetectZoneRoot { zone: u8 }`.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` — `EditAnswer::DetectZoneRoot { zone: u8 }`,
  `EditLayout::root_detect`, key width constant, `DETECT` key drawing and tooltip.
- Modify `rust/crates/acid-app/src/ui/mod.rs` — map `EditAnswer::DetectZoneRoot` to `Request::DetectZoneRoot`.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — `Control::RootDetect` entry.
- Modify `rust/crates/acid-app/src/main.rs` — handle `Request::DetectZoneRoot` (draft detect, publish on hit, mirror
  card, notice `detect_notice`).
- Modify `rust/crates/acid-app/tests/sampler_live.rs` — DETECT click/request, tooltip, layout and fit tests.
- Modify `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md` (and `docs/guide/check.sh` if a pinned
  fact is added), `docs/guide/src/img/README.md` only if the picture is retaken with the player's approval.

Interfaces later tasks rely on:

```rust
// acid-app/src/pitch.rs
pub fn root_of_region(samples: &[f32], rate: f32, region: Region) -> Option<f32>;

// acid-app/src/patch_library.rs
pub struct DetectedRoot {
    pub root_hz: Option<f32>,
    pub patch: Arc<acid_core::sampler::Patch>,
}
pub fn draft_detect_zone_root(
    draft: &mut PatchDraft,
    zone: usize,
    rate: f32,
) -> Result<DetectedRoot, ImportError>;
pub fn detect_notice(zone: usize, root_hz: Option<f32>) -> String;

// acid-app/src/ui/sampler_panel.rs
pub struct EditLayout { /* existing fields ... */ pub root_detect: Rect }
pub enum EditAnswer { /* existing ... */ DetectZoneRoot { zone: u8 } }

// acid-app/src/device.rs
pub enum Request { /* existing ... */ DetectZoneRoot { zone: u8 } }

// acid-app/src/ui/tips.rs
pub enum Control { /* existing ... */ RootDetect }
```

## What is wrong today

Import auto-detects a root once, at `patch_library::land_one` (`pitch::root_of`), and stores it in the document. The
edit card shows `ROOT <note> <hz> Hz` with `-`/`+` semitone steppers only, so a player who trims the recording or
whose import picked the wrong partial has no way to re-measure; they must nudge semitones by hand. There is no
region-aware measurement API, no draft detect action, and no face control or notice for re-detection.

## The design

- Add `root_of_region` in `pitch.rs`: clamp the region to the sample length, slice `start..end`, and call the existing
  `root_of` on that slice. That keeps the proven loudest-window-after-attack-skip heuristic and reuses the whole-file
  estimator unchanged for import.
- Add `draft_detect_zone_root` in `patch_library.rs`: compile the draft once, read the compiled zone's sample and
  clamped region, measure with `root_of_region`, and return `DetectedRoot { root_hz: None, patch }` unchanged when no
  pitch is found. On a hit, apply the root to `draft.document`, mark `draft.dirty`, set the compiled zone's root, and
  re-lay the key ranges using the same helper `build_zones` uses.
- Add `detect_notice` owning the two status-line sentences.
- Add `tips::Control::RootDetect` and `EditLayout::root_detect`: a `DETECT` key immediately right of `ROOT +`, in the
  root row. Clicking emits `EditAnswer::DetectZoneRoot` -> `Request::DetectZoneRoot`.
- In `main`, handle the request like the other draft edits: require the stream rate and matching draft, call
  `draft_detect_zone_root`, on a hit publish the returned patch with `set_patch` and mirror the card dirty state, then
  notice `detect_notice`. On `Err`, clear the card preview and notice the error as `draft_edit` does.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `pitch::tests::a_root_is_measured_in_the_region_and_not_the_whole_file` | Two-tone file: first region detects 220, second detects 440 |
| `pitch::tests::a_region_with_no_full_window_or_no_sound_has_no_root` | Short/silent regions return `None` |
| `patch_library` draft detect tests | Wrong root becomes measured root, draft dirty, compiled root + ranges update, document on disk byte-identical; no-pitch leaves root/dirty unchanged; missing zone errors |
| `patch_library::detect_notice` assertions | Exact hit and no-pitch wording for zone index |
| `sampler_live::detect_root_key_asks_for_one_detection_per_press` | Click emits one `Request::DetectZoneRoot` for selected zone, not repeated next frame; hover tip text |
| `sampler_live::the_edit_card_fits_the_smallest_window` (extended) | `root_detect` inside card, no overlap, `DETECT` painted, zero zones has no `DETECT`, `ROOT` still fits |
| `sampler_live` DETECT label fit at 0.65x/1x/1.6x | Painted `DETECT` rect is centred in and contained by `root_detect` |
| Guide `./docs/guide/check.sh` | Pages and pinned facts still exist |

## Task list

1. **Detection in the seam (`pitch` + `patch_library`).** Add `root_of_region` with unit tests; add `DetectedRoot`,
   `draft_detect_zone_root`, `detect_notice` and the shared range-layout helper; add `tests/patch_library.rs` coverage
   for hit/no-pitch/disk-unchanged/missing-zone and notice wording. Run the three cargo gates and commit. **Green
   commit.**
2. **Edit card DETECT key and request wiring.** Add `Control::RootDetect` tip; `EditAnswer::DetectZoneRoot`;
   `EditLayout::root_detect` and DETECT drawing; `Request::DetectZoneRoot`; `ui/mod.rs` mapping; `main` handler and
   notice. Extend `tests/sampler_live.rs` with click/request, tooltip, layout fit, label fit, and zero-zone coverage.
   Run the three cargo gates and commit. **Green commit.**
3. **Guide wording and book check.** Update `docs/guide/src/26-the-sampler.md` (ROOT bullet) and
   `docs/guide/src/20-reference.md` (control table). Run `./docs/guide/check.sh`. Ask the player before retaking
   `img/sampler-edit.png` or updating `img/README.md`; record the answer in Progress. Commit. **Green commit.**
4. **Final gates, branch review, Progress.** Run full cargo gates and `./docs/guide/check.sh`; dispatch a fresh read-only
   reviewer subagent with the plan's Files/Interfaces/Global Constraints/Review Focus and the branch diff against `main`;
   apply any findings, re-run gates, record results in `## Progress`, and commit. Do not push or open a PR until the
   player asks.

## Non-goals

- No change to `dominant_hz`/`root_of` estimator search range or the partial-root heuristic.
- No detection in the sample browser or import path; import keeps its automatic measurement and C3 fallback.
- No undo history for DETECT beyond the existing draft `CANCEL`/`SAVE`.
- No MIDI learn target, automation target, or mapping-template change.
- No save-file or audio-path change.

## Progress

- [x] Task 1 — done in `c7dc36db`: `pitch::root_of_region` + unit tests (`a_root_is_measured_in_the_region_and_not_the_whole_file`, `a_region_with_no_full_window_or_no_sound_has_no_root`); `patch_library::{DetectedRoot, draft_detect_zone_root, detect_notice, document_ranges}`; draft detect hit/no-pitch/missing-zone and notice-wording tests in `tests/patch_library.rs`. Gates: `cargo nextest run --workspace` 3468 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- [x] Task 2 — done in `4ca39b03`: `tips::Control::RootDetect` (`ROOT DETECT`); `EditAnswer::DetectZoneRoot` and `Request::DetectZoneRoot { zone }` mapped in `ui/mod.rs`; `EditLayout::root_detect` with `DETECT_KEY` beside `ROOT -/+` and `DETECT` key (`sampler-edit-root-detect`, tooltip `RootDetect`); `main::detect_patch_root` publishing on a hit, mirroring the card dirty/name, noticing `detect_notice`, and clearing the preview on error. Tests in `tests/sampler_live.rs`: `detect_root_key_asks_for_one_detection_per_press` (one request per click for selected zone, no repeat next frame, tooltip title and playback-region wording), `the_edit_card_fits_the_smallest_window` (includes `root_detect`, paints `DETECT`, zero-zone has no `ROOT`/`DETECT`), `the_root_detect_label_fits_its_key_at_every_scale` (label centred/contained at 0.65x/1x/1.6x and `ROOT` readout fits its cell), and zero-zone `DETECT` absence. Gates: `cargo nextest run --workspace` 3470 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- [x] Task 3 — done in `ea50f852`: `docs/guide/src/26-the-sampler.md` gained the `DETECT` bullet (beside `ROOT -`/`ROOT +`, re-measures from the current playback region, draft until `SAVE`, no-pitch notice `no pitch found in ZONE N; root unchanged`, hit notice `detected ZONE N root <note> <hz> Hz`); `docs/guide/src/20-reference.md` gained the `click DETECT` control-table row and mentions `DETECT` in the sampler face summary; `docs/guide/check.sh` pins the four DETECT facts. `./docs/guide/check.sh` passed (`guide: ok`). The `img/sampler-edit.png` retake was **approved by the player** and is recorded as done in plan 02 Task 4 (2027-01-01): retaken on fresh `Xvfb :76` with `DETECT` visible, and the `img/README.md` row updated.
- [x] Task 4 — done in `90360764`: final gates green (`cargo nextest run --workspace` 3470 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` ok). Fresh read-only reviewer subagent (strong tier) checked the branch against the plan/spec: no P0/P1 findings; three P2 findings, all fixed in `90360764` — (1) removed an inaccurate "gone guard" comment in `docs/guide/check.sh` rather than adding a guard that would false-match existing `RESET` wording; (2) `the_root_detect_label_fits_its_key_at_every_scale` now asserts the painted `ROOT` readout contains `ROOT A3 220 Hz` with no `…`, so truncation is caught; (3) that test now also checks `root_detect` is disjoint from the root/level row rects at 0.65x/1x/1.6x, and the 0.65x leaf sweep includes `root_detect`. Reviewer noted `main::detect_patch_root` is untested directly, consistent with the other draft-edit handlers; seam + live tests cover the mutation/request. Screenshot housekeeping: the player approved the retake, and plan 02 Task 4 completed `img/sampler-edit.png` (with `DETECT` visible) and its `img/README.md` row on 2027-01-01; no push or PR opened.
