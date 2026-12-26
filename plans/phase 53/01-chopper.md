# The CHOPPER — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the end
> of every task.

**Goal:** Add a ninth device kind, `CHOPPER` — a breakbeat slicer that imports a break, slices it into one section per
grid step, triggers each section by note at `HALF`/`NORM`/`DOUBLE` speed (repitch, no pitch tracking), re-rolls the
slice triggers each bar with a live `REPEAT RANDOM`, and ships nine genre break banks of eight licence-clean, normalised
breaks.

**Architecture:** A new `acid-core::chopper` machine reuses the sampler's ten-voice `PolyPlayer` runner, `Voice::sample`,
`Tone`, `AmpEnvSettings`, the two LFOs and the `FxBridge` seam, swapping the zone map for a derived slice table and pitch
tracking for a `SPEED` multiplier. The app adds the ninth `DeviceKind` (exhaustive matches enumerate the integration
points), a chopper half on `SharedState`/`SavedDevice`, a bar-marker break card, a sampler-family face with a
slice-limited roll, a UI-thread `REPEAT RANDOM`, a synth-bank-style break-bank picker, and bundled factory breaks.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), egui live-panel tests, mdBook guide.

**Spec:** `docs/superpowers/specs/2026-12-26-chopper-design.md`

## Global Constraints

- `DeviceKind::Chopper`; `name()` returns `"CHOPPER"`, default name `"CHOPPER n"` via `default_name`; `ALL` appends it
  after `RePlayer` (picker order).
- Capabilities: `has_kit` false, `has_patch` false, `has_roll` true, `has_lfos` true, `accepts_midi_fx` false,
  `has_sample` true, `patch_folder` None. Every arm written out — no `_`, no `==` on `DeviceKind`.
- Slice base note is MIDI `36` (C2); slice `i` is MIDI `36 + i`, one slice per `grid.steps_per_bar()` (16/32/12). Notes
  outside `36..36+n` are inaudible and not offered by the face.
- `SPEED` detents `HALF`/`NORM`/`DOUBLE` = playback rate `0.5`/`1.0`/`2.0`, repitch (no pitch tracking); default `NORM`.
  ASCII captions only — no `½×`/`×` (the no-font-glyph rule).
- Ten-voice polyphony (the sampler's `VOICES`), overlapping tails, no loop, no reverse.
- `REPEAT RANDOM`: toggle default off; `AMOUNT` `0.0..=1.0` default `0.25`, per-step mutation probability, the only
  randomise control (no coupling to the panel density knob). Runs on the **UI thread** at each bar wrap, publishes the
  mutated live pattern via `state.set_pattern(Arc::new(rolled))`; the stored bank pattern is untouched while the key is
  on, and turning the toggle off commits the evolved live pattern into the bank — like a hand edit — so it saves. No
  allocation on the audio path.
- Break banks: nine genres (Funk, Hip-Hop, Jungle/DnB, Breakbeat, House, Techno, Dub, IDM, Rock), eight breaks each,
  bundled via `include_bytes!`, read-only, peak-normalised to `CEILING` (0.89), licence-clean (CC0/royalty-free,
  attribution recorded). User banks under `<data>/breaks/` listed after factory banks.
- `SAVE_VERSION` bumps `46 → 47`; `SavedChopper` appended after `SavedDevice.replayer` with `#[serde(default)]` fields.
- No lock/allocation on the audio hot path; the break is published as one `Arc<[f32]>` (plus markers) through an
  `ArcSwap`.
- Gates after every Rust task: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide moves. Kill any `takka-acid`/`Xvfb` launched.

## Review Focus

- **Slice boundaries:** a note at the last slice plays to `bar_end`, not past it; a note outside `36..36+n` is silent,
  never a panic.
- **Grid re-slice:** changing the grid (16→32→12) re-slices without losing the marker span; a sounding voice keeps the
  region it was struck with until its next note-on.
- **`REPEAT RANDOM` non-destructiveness:** toggling off re-publishes the bank pattern; song record captures the re-rolled
  pattern, not the bank; the bank pattern is byte-identical after a pass.
- **Missing break:** a saved break name that is missing or undecodable leaves the device silent with `MISSING`, no panic.
- **Speed repitch:** `DOUBLE` plays an octave up, `HALF` an octave down, `NORM` native; the MIDI note selects the slice
  and never changes pitch.

---

## Files and Interfaces

- Create `rust/crates/acid-core/src/chopper.rs` — the `ChopperMachine` `PolySurface` and the `Chopper` engine.
- Create `rust/crates/acid-app/src/break_banks.rs` — the factory break-bank table and picker.
- Create `rust/crates/acid-app/src/chopper_panel.rs` (or `ui/chopper_panel.rs`, matching the sampler's home) — the face.
- Create `rust/crates/acid-app/breaks/<genre>/<name>.wav` — bundled factory breaks (Task 9 content).
- Modify `rust/crates/acid-app/src/device.rs` — `DeviceKind::Chopper` and its capability arms.
- Modify `rust/crates/acid-app/src/audio/renderer.rs` — `Machine::of` + `Machine::` dispatch arms.
- Modify `rust/crates/acid-app/src/state.rs` — the chopper half of `SharedState`.
- Modify `rust/crates/acid-app/src/persist.rs` — `SavedChopper`, `SAVE_VERSION = 47`, apply/round-trip.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — `PerformanceTarget::Chopper` and its arms.
- Modify `rust/crates/acid-app/src/record.rs` — the poly-note arms (slice-trigger semantics).
- Modify `rust/crates/acid-app/src/ui/mod.rs` / `ui/face.rs` / `ui/roll.rs` / `ui/layout.rs` — the chopper face and the
  slice-limited roll.
- Modify guide: `docs/guide/src/36-the-chopper.md` (new), `src/SUMMARY.md`, `18-a-rack-of-devices.md`,
  `20-reference.md`, `docs/guide/check.sh`.
- Tests: `rust/crates/acid-core/tests/chopper.rs`, `rust/crates/acid-app/tests/chopper_live.rs`,
  `rust/crates/acid-app/tests/break_banks_live.rs`, `rust/crates/acid-app/tests/persist.rs`,
  `rust/crates/acid-app/tests/devices_live.rs`, `rust/crates/acid-app/tests/record.rs`.

Interfaces later tasks rely on (exact names):

```rust
// acid-core/src/chopper.rs
pub const SLICE_BASE: u8 = 36; // C2: slice i is MIDI 36 + i

pub struct ChopperMachine { /* one break, a cached slice table, a ten-voice pool */ }
impl ChopperMachine {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set_break(&mut self, sample: Arc<[f32]>, bar_start: f32, bar_end: f32); // seconds; rebuilds the slice table
    pub fn set_grid(&mut self, grid: Grid);                                        // re-slice on grid change
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], speed: u8);    // speed: 0=HALF,1=NORM,2=DOUBLE
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings);
    pub fn set_transpose(&mut self, semitones: i32);
}
impl PolySurface for ChopperMachine { /* note_on(midi) -> slice = midi - SLICE_BASE, region at root_hz * speed */ }

pub struct Chopper { /* Sequencer + PolyPlayer<ChopperMachine> + FxBridge */ }
impl Chopper {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set_break(&mut self, sample: Arc<[f32]>, bar_start: f32, bar_end: f32);
    pub fn set_grid(&mut self, grid: Grid);
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; LFOS], speed: u8);
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings);
    pub fn set_pattern(&mut self, pattern: Arc<Pattern>); // also re-slices on grid change
    pub fn set_bpm(&mut self, bpm: f32);
    pub fn set_swing(&mut self, swing: f32);
    pub fn position(&self) -> usize;
    pub fn start(&mut self); pub fn stop(&mut self); pub fn panic(&mut self);
    pub fn pause(&mut self); pub fn resume(&mut self);
    pub fn set_reverse(&mut self, on: bool);
    pub fn bar_line(&self) -> Option<usize>;
    pub fn set_transpose(&mut self, semitones: i32);
    pub fn render(&mut self, out: &mut [f32]);
}

// acid-app/src/device.rs
// DeviceKind::Chopper; has_sample() == true for Chopper (and RePlayer).

// acid-app/src/break_banks.rs
pub struct BreakMeta { pub name: &'static str, pub bar_start: f32, pub bar_end: f32, pub default_grid: Grid }
pub struct BreakBank { pub name: &'static str, pub breaks: &'static [BreakMeta] }
pub const FACTORY_BANKS: &[BreakBank]; // nine entries; each break's WAV at breaks/<genre>/<name>.wav
pub fn factory_break_bytes(genre: &str, name: &str) -> Option<&'static [u8]>;

// acid-app/src/persist.rs
pub struct SavedChopper {
    pub break_name: Option<String>, pub bar_start: f32, pub bar_end: f32,
    pub speed: u8, pub repeat_random: bool, pub amount: f32, pub lfos: [SavedLfo; LFOS],
}
// SAVE_VERSION = 47; SavedDevice.chopper appended after .replayer.

// acid-app/src/midi/performance.rs
// PerformanceTarget::Chopper { control: ChopperControl } where ChopperControl ∈ { Speed, Amount, RepeatRandom }.
```

---

### Task 1: The chopper engine and slice table

**Files:**
- Create: `rust/crates/acid-core/src/chopper.rs`
- Create: `rust/crates/acid-core/tests/chopper.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (declare `pub mod chopper;`)

**Interfaces:**
- Consumes: `sampler::{Voice, Tone, Region, PolySurface, PolyPlayer, PolyPatternFx, FxBridge, LFOS, Owner, NoteId,
  PATTERN_TOKEN_BASE, COUNTDOWN_ARMED}`, `adsr::AmpEnvSettings`, `lfo::{Lfo, Setting}`, `sequencer::Sequencer`,
  `pattern::{Pattern, Grid}`, `voice::velocity_to_gain`.
- Produces: `chopper::{SLICE_BASE, ChopperMachine, Chopper}` with the signatures above; `ChopperMachine` implements
  `PolySurface`, `Chopper` exposes the transport/render surface the renderer will drive.

- [ ] **Step 1: Write failing tests in `tests/chopper.rs`.**
  - `slicing_follows_the_grid`: for `Grid::Sixteenth`/`ThirtySecond`/`EighthTriplet`, a break with markers over a whole
    bar yields `steps_per_bar()` slices, each of equal span `(bar_end - bar_start) / n`, the last ending at `bar_end`.
  - `a_note_plays_only_its_slice`: strike MIDI `36 + i` and assert the rendered audio is nonzero only over slice `i`'s
    span; a note at `36 - 1` and at `36 + n` starts no voice (`sounding() == 0`).
  - `speed_is_repitch_not_pitch_tracking`: the same slice struck at `NORM`/`DOUBLE`/`HALF` renders the same samples at
    half/double duration (compare zero-crossing density or rendered length), and striking different MIDI notes at the
    same speed changes only the slice, never the pitch ratio.
  - `tails_overlap_across_slices`: hold slice `i` past its cell and strike slice `i+1`; both voices sound at once
    (`sounding() == 2`), and the release fades via the amp envelope.
  - `grid_change_reslices_and_keeps_a_sounding_voice`: strike a note, then `set_grid`; the struck voice keeps its region,
    and the next note uses the new slice count.
- [ ] **Step 2: Run the tests and confirm they fail** (compile error naming `chopper::{ChopperMachine, Chopper, SLICE_BASE}`).
- [ ] **Step 3: Implement `ChopperMachine` and `Chopper`.** The slice table is derived (`[start_i, start_{i+1})` over the
  marker span), rebuilt on `set_break`/`set_grid`, cached, and never allocates per block. `note_on(midi)` maps
  `i = midi - SLICE_BASE`, ignores out-of-range, and strikes a voice at `root_hz * speed`. `Chopper` is the poly
  counterpart of `replayer::RePlayer`'s mono runner: `Sequencer` + `PolyPlayer<ChopperMachine>` + `FxBridge`, with the
  transport/render surface mirrored from `replayer.rs`.
- [ ] **Step 4: Run the chopper tests and the core gates.** `cd rust && cargo test -p acid-core --test chopper` then
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`. Expected: PASS.
- [ ] **Step 5: Commit.** `git add rust/crates/acid-core/src/chopper.rs rust/crates/acid-core/tests/chopper.rs
  rust/crates/acid-core/src/lib.rs && git commit -m "Add the chopper engine and slice table"`.

---

### Task 2: The ninth DeviceKind and the renderer

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs` (the `DeviceKind` arms: `zone_count`, `algo_count`, labels)
- Modify: `rust/crates/acid-app/src/record.rs` (the poly-note arms)
- Test: `rust/crates/acid-app/tests/devices_live.rs`, `tests/renderer.rs`

**Interfaces:**
- Consumes: Task 1's `chopper::{Chopper, SLICE_BASE}`.
- Produces: `DeviceKind::Chopper` with `name()` `"CHOPPER"` and the capability arms; `renderer::Machine` builds and
  drives a `Chopper` (sample reload on first frame and rate change via `has_sample`).

- [ ] **Step 1: Add `DeviceKind::Chopper` and write failing devices_live tests.** Add the variant, `ALL` entry after
  `RePlayer`, `name()` `"CHOPPER"`, and every capability arm (`has_kit` false, `has_patch` false, `has_roll` true,
  `has_lfos` true, `accepts_midi_fx` false, `has_sample` true, `patch_folder` None, `enabled` as every kind). The
  compiler now fails on every un-filled `DeviceKind` match — that is the task's checklist. Add a devices_live test that
  `CHOPPER` appears in the picker, adds as a device, and has roll/LFOs and no kit/patch.
- [ ] **Step 2: Fill every exhaustive match the compiler names.** `renderer.rs` (`Machine::of` builds a `Chopper`, and
  each `Machine::` dispatch arm — sample set, params, transpose, transport, pattern, render — routes to `Chopper`);
  `midi/performance.rs` `zone_count`/`algo_count`/labels answer for `Chopper` (a note face with `accepts_midi_fx` false);
  `record.rs`'s poly-note arms treat a chopper note as a slice trigger, not a pitch (add the `Chopper` arm deliberately,
  no `_`); MIDI routing routes notes to `Chopper` as it does the other note faces. No `==` on `DeviceKind`.
- [ ] **Step 3: Run `cargo check -p acid-app --all-targets` until it is green**, then the devices_live/renderer tests and
  the full gates (`cargo nextest run --workspace`, `clippy -D warnings`, `fmt --check`).
- [ ] **Step 4: Commit.** `git commit -m "Add the ninth device kind CHOPPER and wire the renderer"`.

---

### Task 3: State and the save contract

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`

**Interfaces:**
- Consumes: Task 1's `Chopper`, Task 2's `DeviceKind::Chopper`.
- Produces: `SharedState` chopper half (break `ArcSwap` + `bar_start`/`bar_end` + `speed: AtomicU8` + `repeat_random:
  AtomicBool` + `amount: AtomicF32`); `SavedChopper` (defaults: `break_name: None`, `bar_start: 0.0`, `bar_end: 0.0`
  meaning the whole sample, `speed: 1`, `repeat_random: false`, `amount: 0.25`, flat LFOs); `SAVE_VERSION = 47`.

- [ ] **Step 1: Write failing persist tests.** `a_v46_document_opens_with_the_default_chopper_half` (no break,
  full-range markers, `NORM`, repeat-random off, flat LFOs) and `the_chopper_half_round_trips_at_v47` (break name,
  markers, speed, repeat-random, amount, LFOs survive save→load). Update the version pin to 47.
- [ ] **Step 2: Run and confirm the failure (version pin + missing `SavedChopper`).**
- [ ] **Step 3: Implement the `SharedState` chopper half and `SavedChopper`.** `SavedChopper` appended after `.replayer`
  with `#[serde(default)]`; `apply_*` and `shared_to_saved` carry it (tone knobs/`amp_env` stay in
  `SavedDevice::knobs`/`amp_env`). `bar_end == 0.0` resolves to the decoded duration on load.
- [ ] **Step 4: Run persist tests and the full gates.**
- [ ] **Step 5: Commit.** `git commit -m "Save the chopper half and bump SAVE_VERSION to 47"`.

---

### Task 4: Break import and the bar-marker break card

**Files:**
- Modify: `rust/crates/acid-app/src/decoder.rs` (or the existing uncapped full-decode entry, as the RE-PLAYER's)
- Modify: `rust/crates/acid-app/src/main.rs` (the chopper `LOAD` door and the break card state)
- Modify: `rust/crates/acid-app/src/ui/` break card (waveform + `START`/`END` handles), following the RE-PLAYER sample card
- Test: `rust/crates/acid-app/tests/chopper_live.rs` (break card + missing-break), `tests/decoder.rs` (uncapped decode)

**Interfaces:**
- Consumes: Task 3's `SharedState` chopper half and `SavedChopper.break_name`.
- Produces: a break `LOAD` door that decodes whole to mono at the engine rate, normalises to `CEILING` (0.89), writes an
  i16 WAV under the break data path, and publishes `Arc<[f32]>` + markers; a break card that sets `START`/`END` in seconds
  (re-slicing live); the `MISSING`/`NO BREAK` face states.

- [ ] **Step 1: Write failing tests.** `importing_a_break_decodes_whole_and_normalises` (a long WAV decodes to its full
  length, mono, normalised to `CEILING`), `the_break_card_sets_bar_markers_and_reslices` (moving `START`/`END` re-slices),
  `a_missing_break_shows_missing_and_stays_silent`.
- [ ] **Step 2: Run and confirm the failure.**
- [ ] **Step 3: Implement the door, the card and the reload.** On song load read the saved break name from the break data
  path; missing/undecodable → silent + `MISSING`. On rate change re-decode and republish with markers preserved in
  seconds. `START`/`END` default to `0`/duration and clamp to each other and the duration.
- [ ] **Step 4: Run the tests and the full gates.**
- [ ] **Step 5: Commit.** `git commit -m "Import breaks and set the bar markers on a break card"`.

---

### Task 5: The face — tone row, SPEED, break heading, slice-limited roll, REPEAT RANDOM keys

**Files:**
- Create: `rust/crates/acid-app/src/ui/chopper_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` / `ui/face.rs` / `ui/layout.rs` / `ui/roll.rs`
- Test: `rust/crates/acid-app/tests/chopper_live.rs`

**Interfaces:**
- Consumes: Tasks 2–4 (`DeviceKind::Chopper`, the `SharedState` chopper half, the break card door).
- Produces: the chopper face — six `Knob::ALL` dials + `SPEED` (a `ChopperControl` catalogue, captions `HALF`/`NORM`/
  `DOUBLE`), the shared `ADSR`/`LFO1`/`LFO2` boxes, the break heading (`NO BREAK`/name/`MISSING`), `REPEAT RANDOM`/
  `AMOUNT` keys in the performance band's upper row, and the roll limited to the `n` slice rows from MIDI 36.

- [ ] **Step 1: Write failing chopper_live tests.** The face draws the six tone dials and `SPEED`; `SPEED` cycles
  `HALF`→`NORM`→`DOUBLE` and changes state/persists; the break heading reads `NO BREAK`; `REPEAT RANDOM`/`AMOUNT` keys
  change state; the roll shows exactly `n = grid.steps_per_bar()` rows and refuses a note outside `36..36+n`.
- [ ] **Step 2: Run and confirm the failure.**
- [ ] **Step 3: Implement the face.** `SPEED`, `REPEAT RANDOM` and `AMOUNT` live in a new `ChopperControl` catalogue (one
  catalogue per kind of control — not added to `Knob`). The roll is restricted to the slice rows (a roll-range option the
  other faces leave at full range). The break heading opens the Task 4 break card.
- [ ] **Step 4: Run chopper_live and the full gates.**
- [ ] **Step 5: Commit.** `git commit -m "Draw the chopper face with SPEED and a slice-limited roll"`.

---

### Task 6: REPEAT RANDOM

**Files:**
- Modify: `rust/crates/acid-app/src/main.rs` (or the panel/sequencer seam that observes the bar line)
- Modify: `rust/crates/acid-app/src/ui/randomise.rs` (reuse `Rng`)
- Test: `rust/crates/acid-app/tests/chopper_live.rs`, `tests/record.rs`

**Interfaces:**
- Consumes: Task 5's `REPEAT RANDOM`/`AMOUNT` state, `randomise::Rng`.
- Produces: a UI-thread per-bar re-roll that mutates a live `Pattern` copy and publishes it via
  `state.set_pattern(Arc::new(rolled))`; the bank pattern is untouched while the key is on, and turning the toggle off commits the evolved live pattern into the bank.

- [x] **Step 1: Write failing tests.** `repeat_random_rerolls_at_each_bar_wrap_and_is_deterministic` (seed + amount give
  the same roll; `AMOUNT = 0` changes nothing, `1.0` re-rolls every step; every rolled slice is inside `0..n`);
  `repeat_random_never_writes_the_bank_pattern` (the bank pattern is byte-identical after a pass, and becomes the evolved pattern once toggle-off commits it);
  `song_record_captures_the_rerolled_pattern` (record reads the published live pattern).
- [x] **Step 2: Run and confirm the failure.**
- [x] **Step 3: Implement the re-roll.** Observe the bar line on the UI thread (the signal that lights the playhead);
  mutate a running `Pattern` copy with the per-step `AMOUNT` rule; publish; commit the evolved live pattern into the bank on toggle-off.
  No allocation on the audio thread.
- [x] **Step 4: Run the tests and the full gates.**
- [x] **Step 5: Commit.** `git commit -m "Add REPEAT RANDOM, a live per-bar re-roll"`.

---

### Task 7: MIDI learn for the chopper controls

**Files:**
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/persist.rs` (the saved-target arms)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (tips for the new controls)
- Test: `rust/crates/acid-app/tests/learn_live.rs` (or `chopper_live.rs`)

**Interfaces:**
- Consumes: Task 5's `ChopperControl` catalogue.
- Produces: `PerformanceTarget::Chopper { control: ChopperControl }` (Speed/Amount/RepeatRandom), learnable and saved;
  the shipped controller templates are unchanged.

- [x] **Step 1: Write failing learn tests.** Each `ChopperControl` has a distinct learn target and learns/recalls
  through the existing `LEARN` flow; the shipped templates are not extended.
- [x] **Step 2: Run and confirm the failure.**
- [x] **Step 3: Implement the target and its exhaustive arms** (`kind`/`label`/`apply`/`apply_selector`/`learn`, the
  saved-target write/read), plus the `tips` entries for `SPEED`/`REPEAT RANDOM`/`AMOUNT`.
- [x] **Step 4: Run the tests and the full gates.**
- [x] **Step 5: Commit.** `git commit -m "Make SPEED, AMOUNT and REPEAT RANDOM learnable"`.

---

### Task 8: Break banks — the table and the picker

**Files:**
- Create: `rust/crates/acid-app/src/break_banks.rs`
- Create: `rust/crates/acid-app/breaks/<genre>/<name>.wav` (a small seed set — one or two breaks — to prove the pipeline)
- Modify: `rust/crates/acid-app/src/main.rs` (the break-bank picker requests and the load path)
- Test: `rust/crates/acid-app/tests/break_banks_live.rs`

**Interfaces:**
- Consumes: Task 4's break door, Task 3's chopper state.
- Produces: `break_banks::{BreakMeta, BreakBank, FACTORY_BANKS, factory_break_bytes}`; a synth-bank-style picker (genre
  dropdown + break list) that loads a break's sample and markers and marks the session dirty; factory banks read-only,
  user banks under `<data>/breaks/` listed after them.

- [x] **Step 1: Write failing tests.** `the_picker_lists_nine_factory_banks_and_their_eight_breaks`,
  `selecting_a_break_loads_it_and_marks_dirty`, `factory_banks_are_read_only`, `a_user_break_lands_beside_a_taken_name`.
- [x] **Step 2: Run and confirm the failure.**
- [x] **Step 3: Implement the table, the picker and the load path.** `FACTORY_BANKS` lists all 9 × 8 break names (decided
  here); bundle only a seed set (one or two WAVs) via `include_bytes!` under `breaks/<genre>/<name>.wav` to prove the
  pipeline — Task 9 bundles the rest. Selection resolves the WAV, decodes/normalises on the Task 4 door, and publishes.
  Factory banks are read-only (no delete/rename); user breaks import through the same door and list after them.
- [x] **Step 4: Run break_banks_live and the full gates.**
- [x] **Step 5: Commit.** `git commit -m "Add the break-bank table and picker"`.

---

### Task 9: Break-bank content — eight licence-clean breaks per genre

**Files:**
- Modify: `rust/crates/acid-app/breaks/<genre>/<name>.wav` (fill to eight per genre across all nine genres)
- Modify: `rust/crates/acid-app/src/break_banks.rs` (the metadata table and the attribution record)
- Test: `rust/crates/acid-app/tests/break_banks_live.rs` (content assertions)

**Interfaces:**
- Consumes: Task 8's table shape.
- Produces: 72 bundled, mono, `CEILING`-normalised breaks, each with `bar_start`/`bar_end` markers and a default grid,
  licence-clean (CC0/royalty-free) with attribution recorded.

- [ ] **Step 1: Write the failing content tests.** `every_factory_break_is_present_and_normalised` (all 9 × 8 break names
  resolve to bundled bytes; each decodes mono and peaks at `CEILING` ± a tolerance), `every_break_has_markers_and_a_grid`
  (`bar_end > bar_start`, grid is one of the three).
- [ ] **Step 2: Run and confirm the failure (missing breaks).**
- [ ] **Step 3: Source, normalise and bundle the breaks.** For each of the nine genres, find eight licence-clean breaks
  (CC0/royalty-free — SampleSwap, Freesound CC, Music Radar free packs, Bedroom Producers Blog); the Amen break ships
  only as a royalty-free recreation. Decode each to mono at the engine rate, normalise to `CEILING`, write i16 WAV under
  `breaks/<genre>/`, set `bar_start`/`bar_end`/`default_grid`, and record the attribution in the metadata table. If eight
  per genre genuinely cannot be found licence-clean, fewer is acceptable — note it in `## Progress` with the reason.
- [ ] **Step 4: Run the content tests and the full gates** (the bundled WAVs must not bloat the binary unreasonably; note
  the size in Progress).
- [ ] **Step 5: Commit.** `git commit -m "Bundle 72 normalised factory breaks across nine genres"`.

---

### Task 10: The book, the screenshot and the tips

**Files:**
- Create: `docs/guide/src/36-the-chopper.md`
- Modify: `docs/guide/src/SUMMARY.md`, `18-a-rack-of-devices.md`, `20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, `rust/crates/acid-app/src/ui/help.rs`

**Interfaces:**
- Consumes: the finished device (Tasks 1–9).
- Produces: a guide page covering the face, slicing, `SPEED` (repitch, not stretch), `REPEAT RANDOM`/`AMOUNT`, the break
  card and the break-bank picker; pinned facts and gone-guards in `check.sh`; a fresh face screenshot.

- [x] **Step 1: Write the guide page and cross-references.** `36-the-chopper.md`, a `SUMMARY.md` line under Part II after
  the RE-PLAYER, and a cross-reference from `18-a-rack-of-devices.md` naming `CHOPPER`; update `20-reference.md`.
- [x] **Step 2: Update `check.sh`** with pinned facts (the `CHOPPER` caption, the slice rule, `SPEED`'s three detents,
  `REPEAT RANDOM`), plus gone-guards for any removed claim.
- [x] **Step 3: Take the screenshot** through the README recipe with a fresh `TAKKA_ACID_DATA_DIR`; add its row to
  `docs/guide/src/img/README.md`. Update `ui/help.rs` wording.
- [x] **Step 4: Run `./docs/guide/check.sh` and the full gates.** Confirm no `takka-acid` or `Xvfb` process is left running.
- [x] **Step 5: Commit.** `git commit -m "guide: document the CHOPPER device"`.

---

## Progress

- Task 1: done. `acid-core::chopper` with `ChopperMachine` (ten-voice pool, derived slice table, note→slice at `SPEED` repitch, `SLICE_BASE = 36`) and the `Chopper` transport; 6 core tests. Review found voice-pool duplication (Important); fix round 1 extracted a shared `VoicePool` (`voice_pool.rs`) used by both `SamplerMachine` and `ChopperMachine`; re-review clean. Commits `f29cca0`, `7c7971d`.
- Task 2: done. `DeviceKind::Chopper` added to the catalogue (ninth in `ALL`, `name() = "CHOPPER"`, capabilities as specified) and every exhaustive `DeviceKind` match across `acid-app` filled; `Machine::Chopper` builds/drives the engine on its default empty break at `NORM`, routed through the poly note path and slice-trigger record notes; devices_live picker/kind tests and a renderer clock test. Ruling: the CHOPPER joins the rack-tempo/onset and MIDI-delay `ALL` loops once its break state lands (Task 3) — with no break it is silent, so those two loops exclude it for now; its face is left blank until Task 5 and `has_sample` reload still routes through the RE-PLAYER path until Task 3 splits it.
- Task 3: done. `SharedState` chopper half (`ChopperBreak` in an `ArcSwap` with `bar_start`/`bar_end`, `want_chopper_break`, `chopper_speed`, `chopper_repeat_random`, `chopper_amount`) and `SavedChopper` appended after `SavedDevice.replayer` with `#[serde(default)]`; `SAVE_VERSION = 47`. `apply_chopper`/`saved_chopper`/`sanitize_chopper` wired, and the RE-PLAYER reload path (`apply_replayer`, `fill_replayer_samples`, `republish_replayer_samples`) narrowed to `DeviceKind::RePlayer` so a saved CHOPPER never receives RE-PLAYER fields. Ruling: `bar_end == 0.0` stays unset through save/load until Task 4 decodes the break and resolves it to the duration; a loaded chopper publishes an empty break with its markers kept so they round-trip and the card can draw them. Tests: v46 default halves, v47 round trip, chopper-vs-replayer isolation.
- Task 4: done. Break `LOAD` door (`persist::import_break`/`load_break`, `break_card::land_break`, `SampleDoor::Chopper` and `main::land_chopper_break`): whole-file decode via `decode_any_full`, `CEILING` normalise, i16 mono WAV under `<data>/breaks/` with `-2`/`-3` beside a taken name; the renderer's `service_chopper` now swaps the published break and `SPEED` into the machine (one `Arc` compare per block). The break card draws the waveform with `START`/`END` drag handles and typed fields, live-clamping and re-slicing, with the `NO BREAK`/`MISSING` heading states and `LOAD`/`CLOSE`/Escape. Loads resolve `bar_end == 0.0` to the decoded duration and clamp markers (`MIN_BAR_SPAN` 1 ms keeps the span non-empty); rate changes re-decode with markers preserved in seconds. Tests: `chopper_live.rs` (import normalises and stores, card drags/clamps/re-slices through `AudioRenderer`, missing break shows `MISSING` and stays silent, saved-break load/republish markers) and `decoder.rs` (long stereo full decode).
- Task 5: done. `ui/chopper_panel.rs` draws the sampler/RE-PLAYER family face: the six `Knob::ALL` dials, `SPEED` as a three-detent stepper in the seventh tone cell reading `HALF`/`NORM`/`DOUBLE`, the shared `ADSR`/`LFO1`/`LFO2` boxes, the break heading in the shared performance row's middle cell, and `REPEAT RANDOM` (key) and `AMOUNT` (compact dial) in the performance band's upper row; `crate::chopper_control::ChopperControl` owns the labels, tips, `SPEED` captions and state read/write and is not added to `Knob` (tips entries added here, ahead of Task 7's learn target). The roll gains `RollRange` (`full`/`slices`), `layout_rows`, `row_of_midi_in` and a per-kind `range`: the chopper shows exactly `grid.steps_per_bar()` rows from MIDI 36, refuses an out-of-range step-entry note with a notice, and clamps drags/arrows to the slice rows, while every other roll face keeps its full keyboard. `selector_id(Chopper)` names the SPEED selector. `ui/face.rs` and `ui/layout.rs` needed no change: Task 2's `DeviceKind::Chopper` arms already covered the knob/amp-env read and the roll preview. Tests: `chopper_live.rs` (face text and geometry, SPEED cycle with a `SavedDevice` round trip, REPEAT RANDOM/AMOUNT state, the slice-row roll on 1/16, 1/8T and 1/32, out-of-range refusal) plus roll unit tests. Ruling: `ChopperControl::index`/`from_index` stand for Task 7's saved-target mapping. No guide change yet — the book is Task 10.
- Task 6: done. `ui::randomise::rerolled_slices(pattern, seed, amount, slices)` is the pure per-bar mutation (reuses `Rng`: each step, with probability `AMOUNT`, gets a fresh coin-flip gate and a random slice `SLICE_BASE + i`, `i` in `0..n`, otherwise it keeps its gate and slice; accent/velocity and a kept note's length stay with the note; only the bar's own steps are rolled, so a note held outside a narrower bar survives). The UI-thread hook is `crate::repeat_random::Runner` in a new lib module (like `record::Controller`): `main` pumps it once a frame right after `drain_pattern`, with a clock seed, reading `state.position` — the playhead signal — and treating the last step's arrival (or a backward jump that did not come from it) as the bar line so one roll lands before the next bar's first trigger and never twice on a held last step. The roll reads the live `state.pattern()`, publishes `state.set_pattern(Arc::new(rolled))`, and never writes the bank; turning the toggle off re-publishes `bank.current_pattern()` (a no-op when the live pattern is still the bank's). Ruling: the runner lives in `acid_app` rather than inside `main` because the integration tests (`chopper_live.rs`, `record.rs`) cannot call binary code; the plan's Files list named only `main.rs`, so `src/repeat_random.rs` + `lib.rs` are added beside it. Tests: `chopper_live.rs` (the three named tests: bar-wrap roll, determinism/AMOUNT 0/1/slice range, bank byte-identical and toggle-off, plus one-roll-per-bar on a held last step) and `randomise.rs` unit tests (grid kept and held notes outside the bar on all three grids, partial AMOUNT keeps some steps and moves others); `record.rs::song_record_captures_the_rerolled_pattern` proves the song pass's `RecordFill` carries the published rolled pattern, not the bank. Note: a re-roll publish is not registered with `record::Controller::check_manual`, so while `REPEAT RANDOM` runs it reads each bar as a manual edit and clears the record-undo stack — left alone as outside this task's brief; flagged for the controller.
- Task 7: done. `PerformanceTarget::Chopper { device, control: ChopperControl }` added with every exhaustive arm written out (`section` Device, `kind` Speed=Selector/RepeatRandom=Toggle/Amount=Dial, `takes_pickup` true for Speed/Amount, `device_scope`, `label`/`mapping_label`, `concrete_target`, selector/apply/button dispatch, and `device.rs::place_on_device`). `SPEED` selects its three detents absolutely by CC with the zone pickup, `AMOUNT` is a dial, `REPEAT RANDOM` toggles on the press edge. `SavedTarget::Chopper` write/read in `persist.rs` (index = `ChopperControl::index`, pinned bytes 0/1/2; the v47 doc comment notes the new targets). Face wiring: `ChopperControl::learn_target(device)` pairs each control with the target, and `chopper_panel.rs` now passes `Some(target)` to `SPEED`/`REPEAT RANDOM`, draws the learn outline on all three, and routes a `LEARN` click to `learn::pick` instead of acting. `ui/tips.rs` entries were already present from Task 5; shipped templates untouched. Tests: `learn_live.rs` (`a_chopper_control_can_be_learned`, `no_shipped_template_binds_a_chopper_control`), `chopper_live.rs` (`a_chopper_control_can_be_learned_from_the_face`), `performance.rs` (`a_chopper_control_learns_from_a_cc`, `chopper_targets_are_in_the_device_section`, `saved_chopper_control_bytes_are_pinned`), and the catalogue test in `midi/performance.rs`. No guide change yet — the book is Task 10.
- Task 8: done. `crate::break_banks` holds the table (`BreakMeta { name, bar_start, bar_end, default_grid }`, `BreakBank`, `FACTORY_BANKS` of nine genre banks × eight breaks with unique plain names) plus the picker catalogue (`banks(user_breaks)` = nine factory banks then the user breaks bank `YOUR BREAKS`), `factory_break_bytes` (bundled with `include_bytes!` for the two `Funk` seed WAVs `funk-one`/`cold-sweat`, `None` for Task 9's other seventy) and the name rules (`bank_of`, `is_factory_break_name`, `find_factory_break`). The picker reuses the shared synth-bank card (`ui::patch_card`, its import key now captioned per synth) through a thin `ui::break_picker` adapter on `PanelState::patch_card`: the break card gains a `BANKS` key (`BreakCardAnswer::Banks`, three keys LOAD/BANKS/CLOSE), a pick answers `Request::SetChopperBreak { bank, name }` and `main` lands it via `break_picker::land_break` — a factory break decodes its bundled bytes through `persist::decode_break` (whole, normalised to `CEILING`), takes its markers and default grid from the table and is never copied into the store (`load_break` resolves a factory name back to the bundle, including on reload and rate change), while a user break decodes its stored WAV and spans the whole sample. Factory names are reserved in `persist::store_plain_file` (`taken` predicate), so a user import named after a factory break lands beside it and a planted file cannot shadow it; `persist::list_breaks` lists only user WAVs. Ruling: factory selection does not copy the WAV into `<data>/breaks/` — the factory table is read-only and a saved break name resolves factory-first, so the user bank stays the player's own; the alternative (copy via the import door) would have duplicated every picked factory break into the user bank. Added `ui::break_picker.rs` (the plan named only `main.rs` + the table) so the card adapter and load path live in the lib and the live tests can call them, as `break_card::land_break` does. Tests: `tests/break_banks_live.rs` (the four named tests). No guide change yet — the book is Task 10.
- Task 9: done. All seventy-two factory breaks are bundled under `rust/crates/acid-app/breaks/<genre>/<name>.wav` (16.1 MB of mono 48 kHz i16 WAV, ~224 KB each, 1.5–3.1 s) and named in `break_banks.rs` with `bar_start = 0.0`, `bar_end` = the loop's length in seconds and `default_grid = Grid::Sixteenth`. Every one is a **CC0 1.0** sound from Freesound, downloaded as the sound's HQ preview, scrubbed of leading/trailing silence, cut to whole bars of its source loop at a 3.1 s cap (2.2 s where the tempo is unknown) with a 5 ms fade, and peak-normalised to `CEILING`; the `//!` attribution table in `break_banks.rs` records each break's page URL, uploader and licence. The three classic breaks are CC0 *recreations*, never the original recordings: `amen-recreation` (JapanYoshiTheGamer's from-scratch FL Studio remake), `amen-recreated` (extremonomia), `amen-reprise` (apoplexia.music), plus `think-recreation` (vekoN, synthetic SunVox drums), `funky-drummer` (vekoN), `hammerhead-fd` (Bronxio, Hammerhead), `grinder-break`/`pure-break` (vekoN) and `indian-slope` (BillytheFish). `BreakMeta::bytes` is now a plain `&'static [u8]` (every row is bundled, so the `None` placeholder row helper and `land_break`'s unreachable "no bundled WAV yet" arm are gone) and the Task 8 seed tones `funk-one.wav`/`cold-sweat.wav` are removed. Tests: `break_banks_live.rs` gains `every_factory_break_is_present_and_normalised` (all 9×8 bundled, each a mono 48 kHz i16 WAV that decodes non-empty and peaks at `CEILING`) and `every_break_has_markers_and_a_grid`; `selecting_a_break_loads_it_and_marks_dirty` now proves refusal with a factory name asked for under the wrong bank instead of an unbundled break (none is left). Ruling: sources were taken from Freesound's CC0 pool rather than the suggested SampleSwap/Music Radar/Bedroom Producers packs, because Freesound is the only one of them whose per-sound licence text is scrapable and verifiably CC0 without an account; every chosen sound's page was read for the CC0 link and its description checked for a rip of a commercial recording, and one candidate (Bronxio's Apache break, explicitly the Incredible Bongo Band recording) was dropped for that reason. `--midi-map`/guide untouched (the book is Task 10).
- Task 10: done. New guide page `docs/guide/src/36-the-chopper.md` (the face, slicing with slice `i` at MIDI 36 + i, `SPEED` as tape-style repitch in `HALF`/`NORM`/`DOUBLE`, live `REPEAT RANDOM`/`AMOUNT` with record to the timeline, the `BREAK` card's `START`/`END` markers and `LOAD`, the `BREAK BANKS` picker's nine genre banks of eight CC0 breaks plus `YOUR BREAKS`, the slice-row roll, learning and what a session keeps), added to `SUMMARY.md` under Part II after the RE-PLAYER and cross-referenced from `18-a-rack-of-devices.md`, `05-the-three-cards.md`, `02-install.md`, `20-reference.md` (gesture table, face, picker, roll, sample browser and files table) and the roll pages `27-the-poly-sampler.md`/`35-the-re-player.md`. `docs/guide/check.sh` pins the CHOPPER facts on page 36 and across the book, with gone guards for the retired eight-kind picker/roll lists. `ui/tips.rs` rewords the self-contradictory `ChopperSpeed` tip so the note picks the slice rather than its pitch; `ui/help.rs` gains the `CHOPPER` NOTES line and merges the two save/rack NOTES lines into one to stay inside the 0.65× card height (updated `tests/help_live.rs`); `img/chopper-face.png` is new and `img/picker.png`/`img/help-card.png` are retaken (1960×1340, fresh data dirs under `/tmp/takka-guide-53-*`, display geometry checked), all three recorded in `img/README.md`. Ruling: the picker and help-card pictures were retaken with the new face because the ninth kind and the help line made them stale; no claim was removed from the guide. Gates: `./docs/guide/check.sh` prints `guide: ok`; `cargo nextest run --workspace` 2635 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; no `takka-acid` or `Xvfb` left running.
- Follow-ups (post-task, player-requested): `acid_core::chopper::play_in_order` makes a new chopper open on the whole
  break in order, `RESET` (which replaces the chopper's `CHROM` scale cell in the shared row) restores it, and `CLEAR`
  stays a plain empty; the roll is relabelled with slice numbers (`1`…`n`, no piano shading) and `RANDOM` fills one-cell
  slice notes (no scale, no chords); `rerolled_slices` clamps kept notes onto the slice rows; `REPEAT RANDOM` off stops
  the roll and commits the evolved live pattern into the bank like a hand edit, so it saves. Ruling: the mono `SAMPLER`'s
  `RANDOM` stays the step randomiser (`Acid | Drums | Sampler`), only the roll faces get chords — pinned by
  `sampler_live.rs::randomise_rolls_a_samplers_pattern` (steps change, note half untouched). Spec for the phase-54
  `REPEAT RANDOM` extension (every non-drum device + a `BARS` cadence, plus the acid knob-row move) lives at
  `docs/superpowers/specs/2026-12-26-repeat-random-everywhere-design.md`.
