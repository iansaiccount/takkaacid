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
