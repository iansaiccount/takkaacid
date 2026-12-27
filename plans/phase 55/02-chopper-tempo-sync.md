# CHOPPER extra tempo control and mode caption

## What is wrong today

The phase-55 CHOPPER treats `SPEED`'s `HALF`/`NORM`/`DOUBLE` as absolute playback rates (`0.5`/`1`/`2`), which the
player wants kept. The rack `TEMPO` only changes when slices trigger; it never adds to the break's playback rate. So
changing tempo sounds identical in `SPEED` and `STRETCH`, and `STRETCH` appears not to work for tempo changes. The mode
key also has the fixed caption `STRETCH`, whether it is on or off.

The player's intended behaviour (tempo is extra on top of `SPEED`):

- `SPEED` remains the absolute detents `HALF = 0.5`, `NORM = 1`, `DOUBLE = 2`.
- Tempo adds a multiplier relative to the app's default tempo (`DEFAULT_BPM = 130`): `tempo_speed(bpm) = bpm / 130`.
  At the launch tempo, `SPEED` behaves exactly as it did before.
- With `STRETCH` off (`SPEED` mode), the voice reads the original break at `NATIVE_HZ * tape_speed`, where
  `tape_speed = tempo_speed(bpm) * speed_ratio(speed)`, and tuning/transpose applies its own ratio too. Raising tempo
  therefore raises pitch and speeds playback like tape.
- With `STRETCH` on, `SPEED` and tempo change duration while pitch stays fixed; `TUNING`/`TRANS` shift pitch without
  changing duration.
- The mode key's caption reads `SPEED` when off and `STRETCH` when on.

## Design

All time/pitch mappings live in `acid-core::chopper`:

- `pub fn tempo_speed(bpm: f32) -> f32` = `bpm / crate::timing::DEFAULT_BPM` (invalid values fall back to 1).
- `pub fn tape_speed(bpm: f32, speed: u8) -> f32` = `tempo_speed(bpm) * SPEED_RATIOS[speed]`.
- `pub fn pitch_semitones(tuning_knob, transpose)` and `pub fn pitch_ratio(tuning_knob, transpose)`.
- `SPEED` mode: `start_voice` uses the original sample at `NATIVE_HZ * tape_speed`; `Voice`'s tuning/transpose applies
  `pitch_ratio`, so final read ratio is `tape_speed * pitch_ratio` (tempo and speed and transpose all repitch).
- `STRETCH` mode: `chopper_stretch::prepare` renders the whole break with `stretch_offline` at
  `playback_rate = tape_speed / pitch_ratio` (rendered length = `input_len * pitch_ratio / tape_speed`); the voice reads
  it at `NATIVE_HZ` at `pitch_ratio`, so final duration scales with `1 / tape_speed` and final pitch with `pitch_ratio`
  alone. Tempo and `SPEED` change duration without repitching; `TRANS`/`TUNING` repitch without changing duration.
- `ChopperStretch` carries its key `{ speed, tempo_bpm, tuning_knob, transpose, sample_rate }` and stretched `sample`.
  `chopper_stretch::prepare` recomputes when any key field changes or the sample changes; the UI-thread pump runs once
  a frame as before. `ChopperMachine::start_voice` uses the rendition only when its key matches the machine's current
  state and its length matches `rendered_len`; otherwise falls back to tape speed. Marker edits keep the same key and the
  same sample, so they keep the rendition.
- The face key's caption is `SPEED` when off and `STRETCH` when on; its tooltip follows the visible state.

## Tests

- Core: tempo changes scale tape pitch (`600 Hz` at NORM at 130 BPM becomes `1200 Hz` at 260, `300 Hz` at 65); STRETCH
  keeps pitch across tempo changes and scales duration; `TRANS`/`TUNING` shifts STRETCH pitch without changing duration;
  `HALF`/`NORM`/`DOUBLE` stay absolute; stale/wrong-length renditions fall back to tape.
- App: `prepare` recomputes on tempo, transpose, tuning, speed and sample changes, not on same-key calls; live renderer
  tests prove tempo extra in both modes; `no_alloc` still passes; face tests show `SPEED` off / `STRETCH` on and caption
  changes on click.
- Docs: update `36-the-chopper.md`, `20-reference.md`, `04-the-face.md`, `10-performance-row.md`, `check.sh`, retake
  `chopper-face.png`, and record in this plan's `## Progress`.

## Non-goals

- No change to `HALF`/`NORM`/`DOUBLE` absolute meanings; no per-voice streaming stretcher; no change to pitched sample
  players; no save-format change (the rendition is derived; the existing `stretched` bool still means the mode).


## Progress

- Implemented tempo-extra playback and the dynamic mode caption: `acid-core::chopper` exposes `tempo_speed`,
  `tape_speed`, `pitch_semitones`, `pitch_ratio`, `stretch_rate`, `rendered_len` and `ChopperStretch`; `start_voice`
  reads `NATIVE_HZ * tape_speed` in `SPEED` mode and the keyed rendition at `NATIVE_HZ` in `STRETCH` mode;
  `chopper_stretch::prepare` recomputes on tempo/speed/tuning/transpose/sample changes; `renderer::service_chopper`
  attaches the single keyed rendition; the face key reads `SPEED` off / `STRETCH` on. Tests: core tempo/transpose/
  stretch tests, app recompute and live tempo/transpose tests, face caption tests; all 2694 tests pass (1 skipped),
  clippy and fmt green. Docs updated (`36`, `20`, `04`, `10`, `check.sh`, `img/README.md`), `chopper-face.png` retaken
  showing the `SPEED` mode key, `./docs/guide/check.sh` prints `guide: ok`.
- Re-review of the whole branch against `main`, both plans and the spec found three Important items, all settled here:
  1. `chopper::pitch_semitones`/`pitch_ratio` duplicated the voice's pitch mapping: moved to
     `acid_core::param::{pitch_semitones, pitch_ratio}`, used by `voice_pool` and the other transpose sites
     (`engine`, `replayer`, `fm`, `tx81z`), and `chopper` now calls `param::pitch_ratio`; `tempo_speed`/`tape_speed`
     are private (they had no external caller) and the duplicate `chopper` pitch helpers are gone. Added a `param` unit
     test.
  2. Automating `TUNING` silently defeated `STRETCH` because the prepared rendition keys on the manual dial position
     while the renderer pushes automated `params.tuning`: recorded as a known limitation in `36-the-chopper.md`
     ("automating `TUNING` falls back to tape speed"), pinned in `check.sh`, with the plan-02 fallback design unchanged.
  3. The promised stale-rendition fallback test was missing: added
     `stretch_mode_falls_back_when_a_rendition_has_a_stale_key` covering each of speed/tempo/tuning/transpose/sample
     rate, plus `stretch_mode_tuning_pitches_without_changing_duration` and a live tuning-length assertion.
  Minor cleanups: `chopper_stretch::prepare` no longer loops every frame after a refused render (the key match is the
  early-out; `start_voice` still rejects a wrong-length rendition); the mode key takes its caption from the catalogue
  and uses a dedicated `SPEED MODE` tip when off (title distinct from the `SPEED` stepper's, with live hover checks);
  `check.sh` pins the mode caption, `130` BPM baseline and automated-`TUNING` fallback; stale plural "renditions"
  comments and the duplicated `set_params` doc line are cleaned up. Accepted risk note: at extreme controls
  (`HALF` + very low tempo + `TUNING`/`TRANS` both at their ends) `stretch_rate` can make a very large rendition and
  each key change during a drag recomputes it synchronously on the UI thread; this is the plan's UI-thread design and
  is left uncapped for this round. Gates after the fixes: `cargo nextest run --workspace` (2697 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; `./docs/guide/check.sh` prints
  `guide: ok`.
- Ear audition: after the tempo-extra and dynamic-caption follow-up the player checked `funky-drummer` at `HALF` and
  `DOUBLE` in `STRETCH` by ear and is happy with the sound; the pre-merge listen is satisfied.

- Branch review round 2 (explicit `origin/main...HEAD` diff artifact): clean — no Critical or Important findings. The
  three round-1 Important fixes were verified in the diff; tempo-extra maths, key matching/fallback, renderer wiring,
  save/learn bytes, face caption/tooltip and guide all match the plans and the amended spec. Minor dispositions:
  removed the duplicated `tuning_semitones` doc line in `param.rs`; added a sentence to the spec amendment that
  `NORM` uses the original only at the neutral key (superseding the earlier sentence); tightened the phase-54 `RESET`
  pin in `check.sh` to "`RESET` key at the left of `REPEAT RANDOM`"; the off-state naming, the history-only
  `rendition_matches` wording in plan 01 and the pre-plan AGENTS.md commits are recorded as notes only. Gates after
  the cleanup: `cargo nextest run --workspace` (2697 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; `./docs/guide/check.sh` prints
  `guide: ok`.
