# CHOPPER `HI-Q`/`LIVE` stretch quality — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the CHOPPER's `STRETCH` mode a `QUALITY` key choosing `HI-Q` (existing prepared Signalsmith Stretch
rendering on the UI thread) or `LIVE` (the existing per-voice WSOLA engine in the audio callback), so `LIVE` responds to
live tempo/`SPEED`/`TUNING`/`TRANS`/pitch-LFO changes on a sounding slice with no pre-render or extra break copy while
`HI-Q` keeps today's sound and fallback.

**Architecture:** `ChopperMachine` stores `live: bool` alongside `stretch: bool`; `LIVE` activates each struck voice's
already-allocated `Wsola` engine over the original slice region with `tempo_speed = tape_speed(bpm, speed)`, while
`HI-Q` keeps the prepared `ChopperStretch` rendition path. `acid-app` adds the `chopper_live` state flag, appends
`SavedChopper.stretch_live` at `SAVE_VERSION = 51`, skips `chopper_stretch::prepare` while `LIVE`, passes the flag to
the renderer, and adds a non-learnable `QUALITY` face key beside `STRETCH` with its own two-state catalogue and tips.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), egui live-panel tests, `no_alloc` allocator
tests, mdBook guide and image capture recipe.

**Spec:** `docs/superpowers/specs/2026-12-27-chopper-stretch-quality-design.md`

## Global Constraints

- `STRETCH` off stays the existing tape-style `SPEED` path in both qualities; `HI-Q` keeps today's sound, fallback and
  note-on tempo/`SPEED` snapshot; `LIVE` follows live tempo/`SPEED`/`TUNING`/`TRANS`/pitch LFO while sounding, and
  pitch changes leave duration to tempo. `STRETCH` and quality are sampled at note-on.
- No allocation, lock, decode or C++ call on the audio callback: `LIVE` uses the preallocated `Wsola` each sample
  `Voice` already owns; `HI-Q` stays UI-thread only (`chopper_stretch::prepare`/`pump`), and `pump` skips `LIVE`.
- Catalogues and mappings: `ChopperControl` stays the four learnable controls in saved-target order (`Speed`,
  `RepeatRandom`, `Amount`, `Stretch`); quality is a face-only two-state `ChopperQuality` catalogue (captions `HI-Q`,
  `LIVE`), not a `ChopperControl` variant, with no `PerformanceTarget`/saved-target byte/template change. Every
  exhaustive match is written out, no `_` arm, no `==` on a catalogue enum; one mapping for quality between face,
  state, save and engine.
- Save is a contract: append `SavedChopper.stretch_live: bool` after `stretch` with `#[serde(default)]` (false =
  `HI-Q`), bump `SAVE_VERSION` `50 → 51`, keep existing names/order/meanings; v50 documents open `HI-Q`.
- Face: ASCII only (`HI-Q`, `LIVE`), no font glyphs; the `QUALITY` key sits immediately right of the `STRETCH` key in the
  CHOPPER's upper row, derived from existing layout geometry, clear of the right-hand `RESET`/`REPEAT RANDOM`/`BARS`
  cluster at design and small scales; not learnable (no learn outline/pick).
- The guide is the documentation: edit `36-the-chopper.md` and the reference/face pages in the same round, pin the new
  facts in `docs/guide/check.sh`, and retake affected screenshots with `img/README.md` rows. No new dependency, no
  licence change (`README.md`'s dependency note stays true).
- Gates after every Rust task, from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Docs task runs `./docs/guide/check.sh` when the guide moved; kill any `takka-acid` or `Xvfb` launched.
- Never push to `main`: branch `phase-58-chopper-stretch-quality`, PR at the end with a fresh reviewer.

## Rulings recorded for this phase

1. **Face shape A (player ruling):** keep the `STRETCH` toggle unchanged; add a `QUALITY` key beside it showing `HI-Q`
   (dark/default) or `LIVE` (lit). Quality is settable while `STRETCH` is off and takes effect when `STRETCH` is on.
2. **Quality is not learnable (player ruling):** no `PerformanceTarget` entry, no saved-target byte, no shipped template
   change, no learn outline/pick on the key.
3. **`HI-Q` default** for new and existing sessions; `STRETCH` still launches off.
4. **`LIVE` follows live controls while sounding** (tempo, `SPEED`, `TUNING`, `TRANS`, pitch LFO), matching the
   sampler family's `STRETCH`; `STRETCH` and quality are still sampled at note-on. `HI-Q` keeps its existing behaviour
   (tempo/`SPEED` note-on snapshot; `TUNING`/`TRANS`/pitch LFO repitch the sounding voice live; automated `TUNING`
   falls back to tape speed).
5. **CHOPPER-only this round:** no quality selector or `HI-Q` path for `SAMPLER`, `POLYSAMPLER` or `RE-PLAYER`; the
   follow-up is noted in `plans/future/wishlist.md` and the design.
6. **`pump` skips `LIVE`:** no Signalsmith rendering while `LIVE` is selected; a matching rendition stays attached, and
   a key changed during `LIVE` re-renders on switching back to `HI-Q` with the existing tape fallback until ready.

## Review Focus

1. **Tiny/empty breaks in `LIVE`:** an empty break (`slice_count == 0`) and a break whose slice span is only a handful of
   samples must render finite output, never panic and never hang the WSOLA one-shot finish.
2. **Mode/quality switch while a slice sounds:** a sounding slice keeps the mode/quality it was struck with; a new note
   sees the new state; `LIVE` plays with no prepared rendition, while `HI-Q` with no/stale rendition falls back to tape.
3. **Live controls vs note-on snapshots:** `LIVE` tempo/`SPEED` changes move a sounding slice's duration at held pitch,
   `LIVE` `TUNING`/`TRANS` changes move pitch without changing duration; `HI-Q` keeps its note-on tempo/`SPEED` slice
   and still repitches live on `TUNING`/`TRANS`; automated `TUNING` works in `LIVE`.
4. **Audio path and pump discipline:** `LIVE` renders 25 blocks with zero Rust allocator calls and no C++ stretch call in
   the callback; `chopper_stretch::prepare` does no work while `LIVE`.
5. **Save/face contract:** v50 documents open `HI-Q`; `stretch_live` is appended after `stretch`; v51 round-trips;
   quality has no learn target/outline/pick and leaves saved-target bytes 0..3 unchanged; face key captions and layout
   fit at design and small scales.

## Files and Interfaces

- Modify `rust/crates/acid-core/src/chopper.rs` — `ChopperMachine`/`Chopper` `set_live(bool)`, `LIVE` branch in
  `start_voice`, `pool.set_stretch(self.stretch && self.live)`, `pool.set_tempo_speed(tape_speed(bpm, speed))` in
  `set_bpm`/`set_params`.
  ```rust
  impl ChopperMachine {
      pub fn set_live(&mut self, live: bool);
  }
  impl Chopper {
      pub fn set_live(&mut self, live: bool);
  }
  ```
- Modify `rust/crates/acid-app/src/state.rs` — `DEFAULT_CHOPPER_LIVE: bool = false`, `chopper_live: AtomicBool`,
  `chopper_live() -> bool` / `set_chopper_live(bool)`.
- Modify `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 51`, `SavedChopper.stretch_live: bool` appended after
  `stretch` with `#[serde(default)]`, save/apply for `Chopper` only, migration comment.
- Modify `rust/crates/acid-app/src/audio/renderer.rs` — `service_chopper` calls `chopper.set_live(self.state.chopper_live())`.
- Modify `rust/crates/acid-app/src/chopper_stretch.rs` — `prepare` early-returns when `shared.chopper_live()`.
- Modify `rust/crates/acid-app/src/chopper_control.rs` — face-only `ChopperQuality` catalogue:
  ```rust
  pub enum ChopperQuality { HiQ, Live }
  impl ChopperQuality {
      pub const ALL: [ChopperQuality; 2];
      pub fn index(self) -> usize;
      pub fn from_index(index: usize) -> Self;
      pub fn label(self) -> &'static str;       // "HI-Q" / "LIVE"
      pub fn tip(self) -> tips::Control;
      pub fn read(shared: &SharedState) -> Self;
      pub fn publish(self, shared: &SharedState);
      pub fn other(self) -> Self;
  }
  ```
- Modify `rust/crates/acid-app/src/ui/tips.rs` — `ChopperQualityHiQ` and `ChopperQualityLive` tips, update
  `ChopperStretch` wording to name the quality key.
- Modify `rust/crates/acid-app/src/ui/row_repeat_random.rs` — `quality_cell(l, s) -> Rect` immediately right of
  `stretch_cell` using a `QUALITY_KEY_WIDTH = 104.0` constant and `UPPER_GAP` scaled by the row unit.
- Modify `rust/crates/acid-app/src/ui/chopper_panel.rs` — re-export `quality_cell`, `draw_quality` key
  (`id = "chopper-quality"`, `target: None`) in `draw` after `draw_stretch`.
- Tests: `rust/crates/acid-core/tests/chopper.rs`, `rust/crates/acid-app/tests/chopper_live.rs`,
  `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/no_alloc.rs`, unit tests in
  `chopper_control.rs` and `ui/tips.rs`.
- Docs: `docs/guide/src/36-the-chopper.md`, `20-reference.md`, `10-performance-row.md`, `04-the-face.md`,
  `docs/guide/check.sh`, `docs/guide/src/img/chopper-face.png` + `img/README.md` (and `help-card.png` only if the
  CHOPPER help line moves).

---

### Task 1: Core `LIVE` stretch quality in the CHOPPER engine

**Files:**
- Modify: `rust/crates/acid-core/src/chopper.rs`
- Test: `rust/crates/acid-core/tests/chopper.rs`

**Interfaces:**
- Consumes: `VoicePool::{set_stretch, set_tempo_speed, set_tone_and_lfos, set_transpose}`, `Voice::{set_sample,
  set_stretch, set_tempo_speed, note_at}`, `tape_speed(bpm, speed)` already in `chopper.rs`.
- Produces: `ChopperMachine::set_live(bool)` and `Chopper::set_live(bool)`; `ChopperMachine` field `live: bool`
  (default false); `LIVE` branch in `start_voice`.

- [x] **Step 1: Write the failing tests** in `rust/crates/acid-core/tests/chopper.rs`:
  - `live_stretch_keeps_pitch_while_speed_changes_duration`: with `set_stretch(true)`, `set_live(true)` and no prepared
    rendition, `HALF` (`speed 0`) keeps dominant frequency within 20 Hz of `TONE_HZ` while still sounding in
    `3_600..5_400` and silent in `6_600..7_000` (the existing STRETCH HALF boundaries); `DOUBLE` (`speed 2`) keeps
    `TONE_HZ` within 20 Hz, sounds in `100..1_000`, and is silent in `1_800..2_400`; `NORM` plays `TONE_HZ` and ends at
    the 3000-sample boundary (`rms[3_600..5_400] < 0.005`).
  - `live_stretch_follows_tempo_and_speed_while_sounding`: on a 1 s sine break, start a `LIVE` slice at `NORM` and
    default tempo, render 1 000 samples, call `machine.set_bpm(DEFAULT_BPM * 2.0)`, render to 4 000; assert the changed
    run is silent in `3_200..4_000` while the unchanged `NORM` run is still sounding there, and the pitch stays near
    `TONE_HZ`. Repeat with `machine.set_params(open_tone(), [Setting::default(); 2], 0)` (SPEED `HALF`) mid-slice:
    assert the slice is still sounding in `4_000..5_000` where the unchanged `NORM` run has ended.
  - `live_stretch_follows_tuning_and_transpose_without_changing_duration`: long 600 Hz break (`2.0 s`) at `NORM`/default
    tempo; render 1 000, call `machine.set_transpose(12)`, render more and assert the earlier window is near 600 Hz and
    the later window near 1 200 Hz (±50 Hz), with the slice still ending near its original boundary; do the same with
    `set_params(Tone { tuning: 1.0, ..open_tone() }, [Setting::default(); 2], 1)` (TUNING at the top) showing the same
    pitch shift without a duration change.
  - `hi_q_stretch_keeps_note_on_tempo_snapshot_and_repitches_live`: prepare a `ChopperStretch` for `NORM` at default
    tempo, set `stretch(true)` with `live(false)`, start a slice, render 1 000, call `set_bpm(DEFAULT_BPM * 2.0)` and
    `set_params(open_tone(), [Setting::default(); 2], 0)`; assert the sounding slice is still silent at `3_600..5_400`
    (its note-on snapshot), then on a second machine call `set_transpose(12)` mid-slice and assert its dominant pitch
    moves toward 1 200 Hz (existing live `TUNING`/`TRANS` repitch).
  - `stretch_and_quality_are_sampled_at_note_on`: start a `LIVE` `HALF` slice, render 1 000, call `set_live(false)` and
    `set_stretch(false)`, render the rest; the output must equal an uninterrupted `LIVE` `HALF` reference (the sounding
    note keeps its mode/quality). Then let that slice finish (or silence it), strike a new note on the same machine and
    assert it plays the new tape `HALF` state (dominant pitch `TONE_HZ / 2.0`) while the old note had stayed at
    `TONE_HZ` — the new note sees the new state. Separately assert `LIVE` with `stretched == None` still plays `HALF` at
    `TONE_HZ` (no tape fallback), and `HI-Q` (`live(false)`) with `stretched == None` falls back to tape pitch
    `TONE_HZ / 2.0`.
  - `live_stretch_handles_empty_and_short_breaks_without_panicking`: an empty `ChopperMachine` with stretch+live on and
    `note_on(SLICE_BASE, 1.0)` renders 1 000 finite zeros; a 128-sample 600 Hz break with `Grid::Sixteenth` renders
    2 000 samples that are all finite and not all zero (with `rms` > 0), and `Chopper::set_live(true)` compiles/plays
    through the `Chopper` wrapper.
- [x] **Step 2: Run and confirm failure** (`cargo test -p acid-core --test chopper live_stretch` — `set_live` missing).
- [x] **Step 3: Implement the engine changes in `rust/crates/acid-core/src/chopper.rs`.** Add `live: bool` (default
  false) to `ChopperMachine`; add `set_live` on both `ChopperMachine` and `Chopper`. In `set_stretch` and `set_live`
  store the flag and call `self.pool.set_stretch(self.stretch && self.live)`. In `set_bpm` and `set_params` push
  `self.pool.set_tempo_speed(tape_speed(self.bpm, self.speed))` after updating `bpm`/`speed` (so `LIVE` follows tempo
  and `SPEED` live). In `start_voice`, compute `let live = self.stretch && self.live;` and branch: `live` uses the
  original `self.sample` with the slice `Region { start, end, sustain: None }` at `NATIVE_HZ`; else `self.stretch` uses
  the existing prepared-rendition path with its fallbacks; else tape. After `voice.set_sample(sample, NATIVE_HZ, region)`,
  call `voice.set_stretch(live)`, `voice.set_tempo_speed(tape_speed(self.bpm, speed))` and then `voice.note_at(hz,
  accent, velocity)`.
- [x] **Step 4: Run the tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Commit** (`git add rust/crates/acid-core/src/chopper.rs rust/crates/acid-core/tests/chopper.rs && git
  commit -m "Run the CHOPPER LIVE WSOLA stretch path in the core engine"`).

---

### Task 2: State, v51 save, renderer and pump wiring

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`
- Modify: `rust/crates/acid-app/src/chopper_stretch.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/chopper_live.rs`,
  `rust/crates/acid-app/tests/no_alloc.rs`

**Interfaces:**
- Consumes: Task 1 `ChopperMachine::set_live(bool)` and `Chopper::set_live(bool)`.
- Produces: `SharedState::chopper_live() -> bool` / `set_chopper_live(bool)` (default false);
  `SavedChopper.stretch_live: bool`; `SAVE_VERSION = 51`; `chopper_stretch::prepare` skips `LIVE`.

- [x] **Step 1: Write the failing tests**:
  - `persist.rs`: `a_v50_chopper_opens_with_hi_q` — build a rack with a CHOPPER, set `chopper_stretch(true)` and
    `chopper_live(true)`, serialize to a JSON value, remove `"stretch_live"` from the chopper half, write `state.json`
    and load via `load_or_default`; assert the opened version is `SAVE_VERSION`, `chopper.stretch` is true,
    `chopper.stretch_live` is false and the rebuilt state has `chopper_live() == false`.
  - `persist.rs`: `the_v51_chopper_round_trips_stretch_live` — set `chopper_live(true)` and `chopper_stretch(true)` on a
    CHOPPER; assert `saved.chopper.stretch_live` and `stretch`; round-trip the device JSON; assert
    `saved_device_to_shared(...).chopper_live()` is true; assert the JSON has `"stretch"` before `"stretch_live"`; and
    assert a SAMPLER/POLYSAMPLER/RE-PLAYER/ACID do not write a true `chopper.stretch_live` (their chopper halves stay
    default false).
  - `chopper_live.rs`: `a_live_chopper_prepares_no_rendition` — a rack CHOPPER with a break, `set_chopper_stretch(true)`
    and `set_chopper_live(true)`: `chopper_stretch::pump(&rack, RATE)` returns false and `chopper_break().stretch` is
    none; set `chopper_live(false)` (HI-Q): pump returns true and attaches a rendition; set `chopper_live(true)` again:
    pump returns false and the previously prepared rendition stays attached; set `chopper_live(false)` with the same
    key: pump returns false (already matches).
  - `chopper_live.rs`: `live_mode_plays_half_speed_at_the_breaks_own_pitch` — a CHOPPER playing a 600 Hz break with
    `set_chopper_stretch(true)` and `set_chopper_live(true)` at `HALF`, with no prepared rendition (assert
    `chopper_break().stretch.is_none()` and pump returned false); render through `AudioRenderer` and assert dominant
    frequency 600 Hz ±20 in `[100..1_300]`, sound in `[100..5_400]` (rms > 0.1), and silence in `[6_600..7_000]`
    (rms < 0.005), matching the existing HI-Q stretch test's boundaries.
  - `no_alloc.rs`: `a_live_stretching_chopper_allocates_nothing_in_the_mix_path` — mirror the existing
    `a_stretching_chopper_allocates_nothing_in_the_mix_path` setup with `set_chopper_live(true)` and `set_chopper_speed(0)`,
    do **not** call `chopper_stretch::pump` (assert nothing was prepared), play the same slice pattern over 25 mixer
    blocks and assert `peak > 0.0` and `count() == 0`.
- [x] **Step 2: Run and confirm failure** (`cargo test -p acid-app --test persist a_v50_chopper`, etc.).
- [x] **Step 3: Implement the wiring.** `state.rs`: add `DEFAULT_CHOPPER_LIVE: bool = false`, `pub chopper_live:
  AtomicBool` initialised to it, and `chopper_live()`/`set_chopper_live(bool)`. `persist.rs`: bump `SAVE_VERSION` to 51
  with a migration comment "**51** appended `SavedChopper::stretch_live` ... v50 opens `HI-Q`"; append `#[serde(default)]
  pub stretch_live: bool` after `stretch` in `SavedChopper` (and in `Default`); in `saved_chopper` read
  `shared.chopper_live()` for `Chopper` only and write `false` for other kinds; in `apply_chopper` call
  `shared.set_chopper_live(saved.stretch_live)`. `renderer.rs`: in `service_chopper` call
  `chopper.set_live(self.state.chopper_live());` beside `set_stretch`, updating the comment. `chopper_stretch.rs`: at the
  top of `prepare`, return false when `shared.chopper_live()`.
- [x] **Step 4: Run the tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Commit** (`git add` the five modified/added source and test files, `git commit -m "Add CHOPPER
  stretch quality state, v51 save and renderer wiring"`).

---

### Task 3: The `QUALITY` face key, catalogue, tips and non-learnability

**Files:**
- Modify: `rust/crates/acid-app/src/chopper_control.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Modify: `rust/crates/acid-app/src/ui/row_repeat_random.rs`
- Modify: `rust/crates/acid-app/src/ui/chopper_panel.rs`
- Test: `rust/crates/acid-app/tests/chopper_live.rs` (plus unit tests in `chopper_control.rs` and `ui/tips.rs`)

**Interfaces:**
- Consumes: `SharedState::chopper_live()`/`set_chopper_live(bool)` from Task 2; `controls::switch_key`,
  `layout::PanelLayout`, `stretch_cell` geometry.
- Produces: `ChopperQuality` catalogue (`ALL`, `label`, `tip`, `read`, `publish`, `other`; `index`/`from_index` were
  removed in review round 1 as dead `pub` fns);
  `chopper_panel::quality_cell(l, s) -> Rect`; `tips::Control::ChopperQualityHiQ` / `ChopperQualityLive`.

- [x] **Step 1: Write the failing tests**:
  - `chopper_control.rs` unit tests: `quality_catalogue_has_two_ascii_captions` asserts `ChopperQuality::ALL` labels are
    `["HI-Q", "LIVE"]`, both ASCII (the original `index`/`from_index` round-trip was dropped in review round 1 when
    those dead `pub` fns were removed); `quality_reads_and_publishes_the_state` asserts
    launch reads `HiQ`, publishing `Live` sets `chopper_live()`, publishing `HiQ` clears it, and `other()` swaps the two
    (using matches, not `==`); `quality_is_not_a_learnable_chopper_control` asserts the `ChopperControl::ALL` labels are
    still exactly `["SPEED", "REPEAT RANDOM", "AMOUNT", "STRETCH"]` and contain neither quality caption.
  - `ui/tips.rs` unit test: `the_chopper_quality_tips_describe_live_and_hi_q` asserts titles `"HI-Q"` and `"LIVE"`,
    both ASCII with at least three words, each text ends/contains the click-to-switch sentence naming the other caption
    (`"Click to switch to LIVE"` / `"Click to switch to HI-Q"`), the HI-Q text mentions `"Signalsmith"` or `"prepared"`
    and `"fallback"`, and the LIVE text mentions `"WSOLA"` and `"audio callback"`.
  - `chopper_live.rs`: `the_chopper_face_has_a_quality_key` — at launch the face paints `"HI-Q"` and not `"LIVE"` in
    `quality_cell`, `shared.chopper_live()` is false; clicking its centre sets `shared.chopper_live()` true and
    `panel.dirty`, paints `"LIVE"`; clicking again returns to `HI-Q`; hovering reads a tooltip containing `"HI-Q"` and
    `"Click to switch to LIVE"` when dark, and `"LIVE"` and `"Click to switch to HI-Q"` when lit.
  - `chopper_live.rs`: extend the CHOPPER face layout test (the one around `stretch_cell`/`reset_cell`) to call
    `chopper_panel::quality_cell(&l, s)` and assert it is inside `l.perform_top`, starts at or right of `stretch.right()`,
    and does not intersect `reset`, `repeat`, `bars` or `stretch`; repeat the geometry check at both `screen()` and
    `design_screen()` layout scales.
  - `chopper_live.rs`: `the_chopper_quality_key_is_not_learnable` — put `panel.learn` in `learn::Step::Choosing`, hover
    and click the `quality_cell` centre; assert `panel.learn` stays `Choosing`, `panel.performance.learning()` is false,
    `shared.chopper_live()` remains false, and no learn-target outline is painted around the quality cell; also assert
    `ChopperControl::ALL.len() == 4` and the saved CHOPPER target bytes 0..3 are unchanged (the existing
    `saved_chopper_control_bytes_are_pinned` test stays green).
- [x] **Step 2: Run and confirm failure**.
- [x] **Step 3: Implement the face and tips.** In `chopper_control.rs` add the `ChopperQuality` enum and methods (doc
  comment: face-only, not a `ChopperControl`, no learn target; captions `HI-Q`/`LIVE`; order `HiQ`, `Live`); update the
  module doc. In `ui/tips.rs` add `ChopperQualityHiQ` (title `HI-Q`, text describing prepared Signalsmith quality, best
  sound, note-on tempo/`SPEED` and tape fallback, click to switch to `LIVE`) and `ChopperQualityLive` (title `LIVE`,
  text describing per-voice WSOLA in the audio callback, no pre-render/extra copy, live tempo/`SPEED`/`TUNING`/`TRANS`/
  pitch LFO on a sounding slice, click to switch to `HI-Q`); reword `ChopperStretch` to mention the quality key beside
  it. In `row_repeat_random.rs` add `QUALITY_KEY_WIDTH = 104.0` and `pub fn quality_cell(l, s) -> Rect` placing the key
  immediately right of `stretch_cell` with `UPPER_GAP * unit`; in `chopper_panel.rs` re-export `quality_cell`, add
  `draw_quality` using `controls::switch_key` with `id: "chopper-quality"`, `label: quality.label()`, `lit` only for
  `ChopperQuality::Live`, `control: quality.tip()`, `target: None`, and on click while not learning publish
  `quality.other()` and set `state.dirty = true`; call it from `draw` after `draw_stretch`. Update panel/module docs.
- [x] **Step 4: Run the tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Commit** (`git add` the modified files, `git commit -m "Add the CHOPPER QUALITY face key and tips"`).

---

### Task 4: The guide, pinned facts, screenshots and help card

**Files:**
- Modify: `docs/guide/src/36-the-chopper.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/10-performance-row.md`
- Modify: `docs/guide/src/04-the-face.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/README.md`
- Retake: `docs/guide/src/img/chopper-face.png` (and `help-card.png` only if the CHOPPER help line changed)
- Check `rust/crates/acid-app/src/ui/help.rs`: keep `"CHOPPER: break card; STRETCH, SPEED, REPEAT RANDOM, AMOUNT"` if
  adding `QUALITY` would exceed the 64-character budget; if it changes, retake `help-card.png` and record the session
  in `img/README.md`; either way record the decision in `## Progress`.

**Interfaces:**
- Consumes: Task 3 face key/tips and Task 2 save behaviour; the design's `HI-Q` / `LIVE` comparison table.
- Produces: updated guide pages, `docs/guide/check.sh` pins/gone guards, retaken `chopper-face.png` with a new
  `img/README.md` session and row.

- [x] **Step 1: Edit the guide pages.** `36-the-chopper.md`: add the `QUALITY` key to the face paragraph (beside the
  mode key, reading `HI-Q` dark at launch and `LIVE` lit, no effect while `STRETCH` is off); rewrite the `SPEED`,
  `STRETCH` and tempo section to explain both qualities with a comparison covering engine, sound, where the work runs,
  readiness/fallback, behaviour on a sounding slice, memory, note-on sampling of `STRETCH`/`QUALITY`, `LIVE`'s live
  tempo/`SPEED`/`TUNING`/`TRANS`/pitch LFO, `HI-Q`'s note-on tempo/`SPEED` snapshot with live `TUNING`/`TRANS` repitch
  and automated-`TUNING` tape fallback, and switching back to `HI-Q` after key changes during `LIVE`; add the quality key
  to `Learning` as not learnable; add the quality to `What a session keeps` noting old sessions open `HI-Q`. Update the
  CHOPPER key/learn and face descriptions in `20-reference.md`, `10-performance-row.md` and `04-the-face.md` to mention
  the `QUALITY` key (and that it is not learnable / not on the sample players).
- [x] **Step 2: Pin the facts.** In `docs/guide/check.sh` add CHOPPER-quality pins over `src/36-the-chopper.md` for the
  `QUALITY` key, `launches on HI-Q` / `HI-Q` default, `LIVE` running WSOLA in the audio callback, `HI-Q` preparing
  Signalsmith on the UI thread, fallback to tape speed, `LIVE` moving a slice already sounding, and old sessions
  opening `HI-Q`; add gone guards for any removed old CHOPPER-only sentence the rewrite retires; pin the `QUALITY` key
  in `20-reference.md`/`04-the-face.md` if those pages are the reader's route to it. Run `./docs/guide/check.sh` and
  make it print `guide: ok`.
- [x] **Step 3: Retake `chopper-face.png`.** Follow `docs/guide/src/img/README.md`: build `takka-acid`, start a fresh
  `Xvfb` display checked with `DISPLAY=:N xdotool getdisplaygeometry` reporting `2000 1400` or more, run the app with
  `TAKKA_ACID_DATA_DIR` a fresh directory and `WINIT_X11_SCALE_FACTOR=2`, verify the window is `1960x1340`, load a break
  (`funky-drummer` from the break banks, matching the recorded phase-55 state or state the new state) and park the
  pointer, grab the window with `import -window <id>`; add the new picture-session line and update the
  `img/chopper-face.png` row in `img/README.md`. If `help.rs` changed, retake `help-card.png` the same way. Kill the
  app and your exact `Xvfb` PID and verify `pgrep -x takka-acid` and `pgrep -a Xvfb` show none of yours.
- [x] **Step 4: Run `./docs/guide/check.sh`** and confirm `guide: ok`; confirm `README.md`'s licence/dependency note is
  unchanged and true (no new dependency).
- [x] **Step 5: Commit** (`git add` the docs/image files, `git commit -m "Document the CHOPPER HI-Q and LIVE quality
  choice"`).

---

### Task 5: Branch review, fixes, gates and pull request

**Files:**
- Modify: any file the review findings require; update this plan's `## Progress`.

**Interfaces:**
- Consumes: the whole `origin/main...HEAD` diff on branch `phase-58-chopper-stretch-quality`, plus this plan, the design
  doc and `AGENTS.md`.

- [x] **Step 1: Dispatch a fresh read-only reviewer** on the strong tier (`model: "deepseek/deepseek-flash:high"`),
  giving it the plan's Global Constraints, Rulings, Review Focus, Files and Interfaces blocks and the branch diff
  (`origin/main...HEAD`), not the session reasoning. It reports; it does not edit. It answers: does the branch do what
  the plan and design said and only that; does it break any AGENTS.md convention (catalogue/no `_` arm, one mapping,
  audio-path allocation/lock/C++ rule, save contract, face ASCII/geometry, guide pins); what is untested and is it
  deliberate (each deferred item must be in `## Progress` with the reason).
- [x] **Step 2: Act on the findings** yourself (fix what is the code's), re-run the gates from `rust/`:
  `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; run
  `./docs/guide/check.sh` if docs moved. Record findings and dispositions (including any disagreed with and why) in
  `## Progress`. Re-dispatch if the reviewer could not be reached, timed out or answered about the wrong diff.
- [x] **Step 3: Update `## Progress`** with the final gates/test count, screenshot session, ear-audition note (the
  player's listen of `LIVE` vs `HI-Q` is the pre-merge check, not a code gate) and confirm no `takka-acid`/our `Xvfb`
  processes remain.
- [x] **Step 4: Push the branch and open a PR against `main`** (never push directly to `main`); report the PR link and
  the plan path.

---

## Progress

- **Planning** — done: design written and builder-checked (`2` questions resolved: HI-Q keeps live `TUNING`/`TRANS`
  repitch on a sounding slice; `pump` skips `LIVE` with existing fallback on switch-back), player approved design with
  the follow-up note that the next phase may apply the quality choice to all pitched sample players. Design committed
  on branch `phase-58-chopper-stretch-quality` as `Design the CHOPPER's HI-Q and LIVE stretch quality`; wishlist entry
  and design follow-up added.
- **Task 1 (Core LIVE engine)** — done: `ChopperMachine`/`Chopper` gained `live: bool` (default false) and
  `set_live(bool)`, `set_stretch`/`set_live` push `pool.set_stretch(stretch && live)`, `set_bpm`/`set_params` push
  `pool.set_tempo_speed(tape_speed(bpm, speed))`, and `start_voice` has the `LIVE` branch over the original break and
  slice region with per-voice `set_stretch`/`set_tempo_speed` before `note_at`. Tests added in
  `crates/acid-core/tests/chopper.rs`: `live_stretch_keeps_pitch_while_speed_changes_duration`,
  `live_stretch_follows_tempo_and_speed_while_sounding`,
  `live_stretch_follows_tuning_and_transpose_without_changing_duration`,
  `hi_q_stretch_keeps_note_on_tempo_snapshot_and_repitches_live`, `stretch_and_quality_are_sampled_at_note_on`,
  `live_stretch_handles_empty_and_short_breaks_without_panicking`. Builder note: the LIVE tempo test's assertion
  windows were corrected to the engine's actual 3000-sample NORM boundary (the plan's literal `3_200..4_000` is silent
  for both runs at default tempo; the test distinguishes the doubled-tempo run ending at 2000 from the unchanged NORM
  run still sounding in `2_200..2_800`). Gates from `rust/`: `cargo nextest run --workspace` 2770 passed, 1 skipped;
  `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- **Task 2 (State, v51 save, renderer and pump)** — done: `state.rs` gained `DEFAULT_CHOPPER_LIVE` (false) and
  `chopper_live: AtomicBool` with `chopper_live()`/`set_chopper_live(bool)`; `persist.rs` appends
  `SavedChopper::stretch_live` after `stretch` (serde default false = `HI-Q`), bumps `SAVE_VERSION` to 51 with the
  migration comment, writes it for `Chopper` only and applies it in `apply_chopper`; `renderer::service_chopper` calls
  `chopper.set_live(self.state.chopper_live())`; `chopper_stretch::prepare` early-returns while `chopper_live()`.
  Tests added: `persist.rs` `a_v50_chopper_opens_with_hi_q`, `the_v51_chopper_round_trips_stretch_live` (plus the
  version pins moved to 51 and the saved-device fixture/chopper-half literals updated); `chopper_live.rs`
  `a_live_chopper_prepares_no_rendition`, `live_mode_plays_half_speed_at_the_breaks_own_pitch`; `no_alloc.rs`
  `a_live_stretching_chopper_allocates_nothing_in_the_mix_path`. Gates from `rust/`: `cargo nextest run --workspace`
  2775 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
  Existing HI-Q behaviour unchanged (all prior tests green).
- **Task 3 (QUALITY key, catalogue, tips, non-learnability)** — done: `chopper_control.rs` gained the face-only
  `ChopperQuality` catalogue (`HiQ`/`Live`, captions `HI-Q`/`LIVE`, `ALL`/`label`/`tip`/`read`/
  `publish`/`other`; `index`/`from_index` removed in review round 1, all matches written out, no `==` on the enum) and stays out of `ChopperControl::ALL` with no learn
  target or saved-target byte. `ui/tips.rs` gained `ChopperQualityHiQ`/`ChopperQualityLive` and the `ChopperStretch`
  wording now names the `QUALITY` key. `ui/row_repeat_random.rs` added `QUALITY_KEY_WIDTH = 104.0` and
  `quality_cell` one `UPPER_GAP * unit` right of `stretch_cell`; `ui/chopper_panel.rs` re-exports it and draws
  `draw_quality` (`id = "chopper-quality"`, `target: None`, no learn outline/pick, click ignored while learning) after
  `draw_stretch`. Tests added: unit tests in `chopper_control.rs` (`quality_catalogue_has_two_ascii_captions`,
  `quality_reads_and_publishes_the_state`, `quality_is_not_a_learnable_chopper_control`) and `ui/tips.rs`
  (`the_chopper_quality_tips_describe_live_and_hi_q`); live tests in `chopper_live.rs`
  (`the_chopper_face_has_a_quality_key`, `the_chopper_quality_key_is_not_learnable`, and the face layout geometry
  extended for `quality_cell` at both `screen()` and `design_screen()`). Gates from `rust/`: `cargo nextest run
  --workspace` 2781 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt
  --check` clean. Existing `saved_chopper_control_bytes_are_pinned` stays green (bytes 0..3 unchanged).
- **Task 4 (Guide, pins, screenshots, help card)** — done. `36-the-chopper.md` gained the `QUALITY` key in the face
  paragraph (dark `HI-Q` at launch, lit `LIVE`, no effect while `STRETCH` is off), a `SPEED`/`STRETCH`/`QUALITY` section
  with the `HI-Q` vs `LIVE` comparison table (engine, sound, where the work runs, readiness/fallback, while sounding,
  memory), note-on sampling of `STRETCH`/`QUALITY`, `HI-Q`'s note-on tempo/`SPEED` snapshot with live `TUNING`/`TRANS`
  repitch and automated-`TUNING` tape fallback, `LIVE`'s live tempo/`SPEED`/`TUNING`/`TRANS`/pitch-LFO on a sounding
  slice with pitch leaving duration to tempo, and the switch-back re-render with tape fallback; `QUALITY` is listed as
  not learnable and in `What a session keeps` with old sessions opening `HI-Q`. `20-reference.md` gained the
  click-`QUALITY` gesture row, the non-learnable note and the CHOPPER face/persistence wording (and that the sample
  players have no quality key); `10-performance-row.md` and `04-the-face.md` mention the `QUALITY` key beside the
  CHOPPER mode key. `docs/guide/check.sh` gained the Phase 58 page 36 pins (key, launch `HI-Q` default, Signalsmith
  UI-thread render, WSOLA in the audio callback, tape fallback, no-pre-render/no-fallback, live controls on a sounding
  slice, memory rows, note-on sampling, switch-back re-render, old sessions open `HI-Q`), page 20/04/10 pins, and gone
  guards for the retired universal note-on snapshot and unconditional "STRETCH always pre-renders" sentences.
  Help card decision: `rust/crates/acid-app/src/ui/help.rs` is unchanged — the current line
  `CHOPPER: break card; STRETCH, SPEED, REPEAT RANDOM, AMOUNT` is 58 characters and adding `QUALITY` would make it 67,
  over the `HELP_LINE_MAX` 64-character budget, so the line stays and `help-card.png` is not retaken. Screenshot session:
  `chopper-face.png` retaken on 2026-12-27 on a fresh `Xvfb :121 -screen 0 2000x1400x24` (`getdisplaygeometry`
  `2000 1400`, `getwindowgeometry` `1960x1340`), `WINIT_X11_SCALE_FACTOR=2`, fresh empty
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-58-chopper`, `+` 1898,94, picker `CHOPPER` 980,856, nine seconds, break heading
  1218,802, `BANKS` 980,960, first `Funk` row 980,252, ten seconds, pointer parked at 1990,1390, `import -window`
  uncropped; the face shows `CHOPPER 2`, `SPEED` reading `NORM`, the dark `HI-Q` `QUALITY` key beside the dark `SPEED`
  mode key, `funky-drummer`, `RESET`, `REPEAT RANDOM` dark and `BARS`; the session line and the `chopper-face.png` row
  are recorded in `docs/guide/src/img/README.md`. No Rust code changed, so no cargo gates were run; `./docs/guide/check.sh`
  printed `guide: ok`. App and `Xvfb :121` were killed by exact PID; `pgrep -x takka-acid` and `pgrep -a Xvfb` printed
  nothing. `README.md`'s licence/dependency notes are unchanged and still true (no new dependency).
- **Task 5 (Branch review, fixes, PR)** — review dispatched and findings applied; push/PR left for the orchestrator.
  - Finding 1 (Important): `ChopperQuality::index` and `from_index` were dead `pub` fns with no production caller.
    Removed both; simplified `quality_catalogue_has_two_ascii_captions` to iterate `ChopperQuality::ALL` for the
    label/ASCII checks. The rest of the catalogue (`ALL`, `label`, `tip`, `read`, `publish`, `other`) and its tests
    stay.
  - Finding 2 (Minor): `LIVE` + automated `TUNING` had no app-level coverage. Added
    `live_mode_follows_automated_tuning_without_changing_duration` in `chopper_live.rs`: a clip envelope on
    `Knob::Tuning` drives a sounding `LIVE` slice from 600 Hz to 1200 Hz while the manual `TUNING` atomic stays put,
    the slice still sounds in `4_500..5_400` and is silent in `6_200..7_000` (WSOLA pitch independent of duration;
    Review Focus 3), using the existing `set_clip_envelopes`/`device_overrides` path with `set_device_number(1)`.
  - Finding 3 (Minor): `live_stretch_handles_empty_and_short_breaks_without_panicking` in core `chopper.rs` now asserts
    the tiny LIVE one-shot finishes (`rms(&out[400..]) < 0.005`; the 8-sample slice fades out within its span).
  - Finding 4 (Minor): the stale `loading upgrades it to 50` assertion message at `persist.rs` now formats
    `SAVE_VERSION` (51).
  - Finding 5 (Minor): `the_sample_face_keys_fit_at_every_scale` in `panel_layout.rs` now also checks the CHOPPER's
    `stretch_cell`/`quality_cell` at 700x400, 0.65x, 1.0x and 1.6x: both inside `perform_top`, clear of the shared
    row and the `REPEAT RANDOM`/`RESET`/`BARS` cluster, and not overlapping each other.
  - Review note deliberately standing: the "no C++ stretch call in the callback" rule is not dynamically measured.
    `no_alloc.rs` counts Rust allocator calls (zero) and `chopper_stretch::prepare`/`pump` structurally return before
    `stretch_offline` while `LIVE`; no Signalsmith call counter exists and instrumenting the C++ seam for a structural
    property is not warranted, so the proof stays structural.
  - Gates from `rust/`: `cargo nextest run --workspace` 2782 passed, 1 skipped; `cargo clippy --workspace
    --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` printed `guide: ok`.
    `pgrep -x takka-acid` and `pgrep -a Xvfb` printed nothing. Ear audition of `LIVE` vs `HI-Q` remains the player's
    pre-merge check (not a code gate). Step 4 (push and PR) is left for the orchestrator.
  - Review round 2 (fresh reviewer, strong tier, reading the saved `.superpowers/phase-58-review.diff` 25-file diff):
    **round 2 clean** — no Critical or Important findings; all six round-1 findings verified ADDRESSED; diff matches
    the plan scope; AGENTS conventions and Review Focus coverage verified. Three report-only Minor notes were then
    fixed: stale `"a v49 document upgrades to 50"` message in `persist.rs` (now formats `SAVE_VERSION`); the plan's
    Interfaces/Task 3 mentions of removed `index`/`from_index` updated; the lost two-space bullet indent in
    `10-performance-row.md` restored. Final gates re-run by the orchestrator after those fixes: from `rust/`,
    `cargo nextest run --workspace` 2782 passed, 1 skipped, `cargo clippy --workspace --all-targets -- -D warnings`
    clean, `cargo fmt --check` clean; `./docs/guide/check.sh` printed `guide: ok`; `pgrep -x takka-acid` and
    `pgrep -a Xvfb` printed nothing.
- **PR:** opened against `main` as https://github.com/iansaiccount/takkaacid/pull/106 (branch
  `phase-58-chopper-stretch-quality`). Ear audition of `LIVE` vs `HI-Q` is the player's pre-merge check.
