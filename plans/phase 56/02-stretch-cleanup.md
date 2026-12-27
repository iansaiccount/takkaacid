# Phase 56 cleanup — deferred minors from PR #103

> Branch `stretch-cleanup` off merged `main` (`9ff48529`). This is a narrow follow-up round for the six deferred
> items recorded in PR #103; it adds no feature and does not change the CHOPPER's signal path.

## What was wrong today

PR #103 shipped phase 56's `STRETCH` engine and faces, with six small debts recorded as deferred:

1. `sample_stretch_control::control_id` returned a shared `"sample-stretch"` fallback for every non-sample
   `DeviceKind`, an id no face can ever draw.
2. The sample-player engine and live audio tests each carried their own copies of the same measurement helpers
   (`sine`, `amplitude_at`, `last_audible`, `pitch_of`, `stretch_sample`/`stretch_sine`, filter opening, renderer
   rendering).
3. `SampleWindow::read` still matched `region.sustain` inline instead of deriving its loop/one-shot decision from
   `Region::is_looped()`.
4. On non-tape-identical material the WSOLA search cost ~147 source reads per output sample per voice, so a
   stretching chord could hold a notable slice of a core.
5. The f64 fade arithmetic introduced when `SampleWindow` became the shared reader had no exact-value test pinning
   the one-shot end fade and loop crossfade.
6. `replayer_live::the_replayer_face_has_a_stretch_key` used `screen()` while its learn pair used `design_screen()`.

## Design

- Make `control_id(DeviceKind) -> Option<&'static str>` with `Some` only for `Sampler`, `PolySampler` and
  `RePlayer`; keep the three ids unchanged. `ui::sample_stretch::draw` returns early on `None`.
- Add `crates/acid-core/tests/common/mod.rs` for `SR`, `sine`, `saw`, `open_tone`, `flat`, `swing`, `attack_ratio`,
  `last_audible`, `amplitude_at`, `last_audible_at`. Extend `crates/acid-app/tests/common/mod.rs` with the live-audio
  helpers (`AUDIO_RATE`, `stretch_sample`, `last_audible`, `pitch_of`, `amplitude_at`, `last_audible_at`,
  `open_sampler_window`, `render_audio`, `stretch_sampler_shared`). Test files import the shared module instead of
  declaring their own copies.
- Introduce one private `ReadBounds` mapping in `live_stretch.rs` from `Region::is_looped()` + `sustain` to
  one-shot / loop / malformed. Both `SampleWindow::read` and `read_interpolated` use it; malformed loops keep
  reading nothing as the existing live_stretch test requires.
- Decimate the WSOLA similarity template by `SEARCH_TEMPLATE_STRIDE = 2` (every second continuation sample),
  preserving the grain/hop sizes and one-sample refinement. Measure before/after with a temporary release-mode
  benchmark on non-periodic noise and sine at tempo/pitch mismatches; keep the existing non-periodic
  continuity/pitch/duration tests green.
- Pin the exact f64 fade values in `tests/live_stretch.rs` for a one-shot end fade and a loop crossfade. Voice reads
  through the same `SampleWindow`, and the existing `voice_trim`/`voice_source` tests cover its broader fade
  semantics.

## Tests

- `sample_stretch_control::tests::face_control_ids_are_stable_and_ascii`: only the three sample kinds have ids;
  ids are stable, distinct and ASCII.
- Existing `live_stretch`, `voice_trim`, `voice_source`, `sampler`, `poly_sampler`, `replayer` engine tests and the
  `acid-app` live audio/panel/no_alloc tests stay green after the shared-helper move and refactors.
- New `sample_window_fades_are_exact_f64_values_rounded_once`: exact one-shot end fade and loop crossfade values.
- `replayer_live::the_replayer_face_has_a_stretch_key` aligned to `design_screen()` like its learn pair.

## Non-goals

- No change to the CHOPPER's signal path or offline stretch.
- No new dependency, save version/field, face control, MIDI target or algorithm swap.
- No change to `STRETCH` behaviour, only the deferred cleanups and a WSOLA search-cost reduction.

## Tasks

- [x] Task 1: Tighten `sample_stretch_control::control_id` to `Option<&'static str>` and update callers/tests.
- [x] Task 2: Consolidate duplicated core and app audio-test helpers into `tests/common/mod.rs`.
- [x] Task 3: Unify `SampleWindow` loop/one-shot reading through `Region::is_looped()` in one bounds mapping.
- [x] Task 4: Measure WSOLA search cost on non-tape material and decimate the search template.
- [x] Task 5: Add exact-value `SampleWindow` fade tests.
- [x] Task 6: Align the `replayer_live` face stretch-key test to `design_screen()`.
- [x] Task 7: Run gates, branch review, fix findings and open the PR.

## Progress

- Task 1 — done: `control_id` returns `Option<&'static str>`; callers and unit test updated; three face ids unchanged.
- Task 2 — done: new `acid-core/tests/common/mod.rs` and extended `acid-app/tests/common/mod.rs`; sampler, poly
  sampler, replayer, live stretch, sampler/poly/replayer live and no_alloc tests now share the helpers and fixtures.
- Task 3 — done: `ReadBounds` in `live_stretch.rs` derives loop/one-shot/malformed from `Region::is_looped()` and is
  used by both `read` and `read_interpolated`; existing malformed-loop and fade tests stay green.
- Task 4 — done: temporary release-mode benchmark (48 kHz, 10 voices, 5×1 s, 4 s non-periodic noise/sine) measured
  ~824 ns/output-sample/voice at noise tempo 2 / pitch 1, ~817 ns at tempo 1 / pitch 2, ~684 ns at tempo 0.5 / pitch 1
  and ~723 ns for 600 Hz sine tempo 2 / pitch 1 (~2.5x realtime for 10 voices, ~40% of one core) before tuning.
  `SEARCH_TEMPLATE_STRIDE = 2` halves the template reads; after tuning the same runs measured ~413 / ~399 / ~340 /
  ~345 ns (~5.0x realtime for 10 voices, ~20% of one core), with tape-identical tempo == pitch still ~24 ns because
  the Cauchy-Schwarz early exit remains. All non-periodic continuity/pitch/duration and live_stretch tests stayed
  green; temporary example removed. Decision: keep stride 2 (conservative decimation, no algorithm swap, no new
  deps, no audio-path allocation).
- Task 5 — done: `sample_window_fades_are_exact_f64_values_rounded_once` pins exact one-shot end fade and loop
  crossfade results; the Voice path reads through the same `SampleWindow`, so no separate Voice-level exact test was
  added.
- Task 6 — done: `the_replayer_face_has_a_stretch_key` now uses `design_screen()` and `click_in` like its learn pair.
- Gates after the work wave: `cargo nextest run --workspace` (2758 passed, 1 skipped), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check` all green; `./docs/guide/check.sh` unchanged (guide did not move,
  but run before PR).
- Task 7 — done: fresh read-only branch reviewer (strong tier, `origin/main...HEAD` diff artifact plus plan/spec/AGENTS)
  found no Critical or Important findings. Minor fixes applied: removed a duplicate `01` bullet and updated the phase 56
  overview opening; routed `SampleWindow::read`'s loop wrap through the single `wrap_position` helper and corrected
  its doc to point at `read_bounds`; changed the one-shot exact fade sample to `0.1f32` so the old f32 product and
  the new f64 product round differently, pinning single rounding. Reviewer's optional note that other core test files
  (`amp_env`, `chopper`, `replayer_no_alloc`, `voice_trim`) still carry local helper copies is outside PR #103's named
  deferred set and left as a follow-up so this branch stays narrow. Gates after review fixes: `cargo nextest run
  --workspace` (2758 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` (`guide: ok`) all green; branch committed and PR opened against `main`.
