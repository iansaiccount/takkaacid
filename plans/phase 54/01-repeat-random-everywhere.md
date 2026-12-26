# REPEAT RANDOM everywhere — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Extend the CHOPPER's live per-bar `REPEAT RANDOM` to every non-drum device (reusing the existing randomiser
for the non-chopper kinds), add a `BARS` stepper that regenerates a whole fresh pattern every N bars, and move the acid
pick's knob row up to the other faces' top-row position.

**Architecture:** `SharedState::chopper_repeat_random` becomes the generic `repeat_random: AtomicBool` (plus
`repeat_random_bars`, and mirrored `repeat_random_density`/`repeat_random_scale`). `repeat_random::Runner::pump`
becomes an exhaustive match over `DeviceKind`; the chopper keeps `rerolled_slices` + `AMOUNT` on the bars between
regenerations, while every other non-drum kind calls `randomise::randomised` (ACID) or
`randomise::randomised_chords` (SAMPLER, POLYSAMPLER, FM, JUNO, TX81Z, RE-PLAYER) from its device's mirrored DENSITY and
SCALE controls. A shared upper-row face module draws `REPEAT RANDOM` + `BARS` on every non-drum face (the chopper keeps
`AMOUNT` too), and `layout()` exposes the tone-row cells the other faces already use so the acid's `row_knobs` draws
there.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), egui live-panel tests.

**Spec:** `docs/superpowers/specs/2026-12-26-repeat-random-everywhere-design.md`

## Global Constraints

- `DeviceKind` is a catalogue: every new or changed `match` is written out in full; no `_`, no `==` on `DeviceKind`,
  `Perform`, `Control`, or other catalogue enums.
- No guide page or screenshots this round: the player checks the behaviour first. Do not touch `docs/guide/`.
- The save file is a contract: append new fields with `#[serde(default)]`, bump `SAVE_VERSION` `47 → 48`, and older
  documents open with `REPEAT RANDOM` off and `BARS` one.
- No lock or allocation on the audio path; the re-roll stays a UI-thread publish (`Arc<Pattern>`).
- No font glyphs; all new captions are ASCII (`BARS`, `REPEAT RANDOM`).
- One catalogue per kind of control: `BARS` choices live in `repeat_random_control.rs`, not duplicated in the face,
  state and save sanitiser.
- Gates after every Rust task, from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Kill any `takka-acid` or `Xvfb` launched.
- Never push to `main`: branch `phase-54-repeat-random-everywhere`, PR at the end.

## Rulings recorded for this phase

1. **DENSITY/SCALE mirror (spec option 1).** `SharedState` gains per-device `repeat_random_density: AtomicF32` and
   `repeat_random_scale: AtomicU8` (a `ui::scale::Scale` index). `row_perform::draw` publishes the focused device's
   panel DENSITY/SCALE into its `SharedState` each frame; `main` seeds every rack device from the saved panel values on
   startup, song load and demo load. `SavedState.density`/`scale` stay the global panel fields; they are not saved per
   device. The runner reads only `SharedState`, so it has one code path for every kind. Defaults: density `0.5`,
   scale `Chromatic` (`CHROM`). Non-chopper re-rolls use these controls; with the default SCALE at `CHROM` they draw
   from Chromatic (chords via `Scale::harmony_members` as the existing randomiser does).
2. **`BARS` and `AMOUNT` both live.** `BARS` is a cadence of `[1, 2, 4, 8, 16]`, default `1`. On a bar wrap the
   runner increments a live per-device counter; when it reaches `BARS` it regenerates a whole fresh pattern through the
   kind's full randomiser (`randomised`, `randomised_chords`, or for the chopper `randomised_slices`) using the
   device's mirrored DENSITY (and SCALE where it applies) and resets the counter. On the bars between regenerations the
   chopper runs `rerolled_slices(live, seed, AMOUNT, steps)` (so `AMOUNT = 0` is the identity, pure
   regenerate-every-N); every non-chopper kind plays the pattern unchanged. At `BARS = 1` every bar is a regeneration
   bar, so a chopper's `AMOUNT` drift is live on the bars between when `BARS > 1`.
3. **All seven non-chopper kinds get the toggle.** The spec's Face paragraph says "six other non-drum kinds", which
   omits `ACID`; its Goals and Runner sections say every kind except `DRUMS`, and the step face is `ACID`. The faces
   that draw `REPEAT RANDOM` + `BARS` are therefore `Acid`, `Sampler`, `PolySampler`, `Fm`, `Juno`, `Tx81z`,
   `RePlayer` and `Chopper`; `Drums` draws neither.
4. **Chopper face keeps its controls and gains `BARS`.** `REPEAT RANDOM`, `AMOUNT` and the shared row's `RESET` keep
   their positions/behaviour; `BARS` sits beside them because ruling 2 keeps both live. The upper-row cluster is
   right-aligned so `RE-PLAYER`'s existing `REPITCH`/`RESTART` keys on the left do not overlap it.
5. **MIDI learn stays as the spec left it.** The chopper's existing `REPEAT RANDOM`/`AMOUNT`/`SPEED` learn targets
   remain; the new generic `REPEAT RANDOM` toggle and `BARS` stepper are not added as performance targets this round
   (the spec names no new targets and shipped templates are not extended for device-specific controls). This is
   recorded for the player to confirm; see the final Progress entry.
6. **Persistence split.** `SavedDevice.repeat_random: SavedRepeatRandom { on, bars }` owns the flag for every
   non-chopper kind (including the acid, whose whole half is the base device half); `SavedChopper` keeps its existing
   `repeat_random`/`amount` fields and appends `bars`. For a chopper the base field is written as the default and
   ignored on load; for other kinds the chopper half is not read. One fact is written once per kind.

## Review Focus

- **Randomiser parity:** each non-chopper kind's bar roll is byte-for-byte what `randomised`/`randomised_chords` gives
  for the device's seed, density and scale; the chopper's cadence roll is `randomised_slices` and its between-bar drift
  is `rerolled_slices` with the slice clamp still intact.
- **BARS counter:** regeneration every N wraps, counter reset on regeneration and on untick/off, no roll while stopped,
  `BARS = 1` regenerates every wrap, no double roll on a held last step.
- **Bank/save contract:** bank untouched while `REPEAT RANDOM` is on; untick emits a commit for every kind; v47 and
  older documents load at v48 with the generic flag off and `BARS = 1`; the chopper's existing half still loads.
- **No `UNDO RECORD` regression:** non-chopper re-roll publishes reach the record controller through
  `note_published_live` and do not count as manual edits.
- **Faces/layout:** every non-drum face shows `REPEAT RANDOM` and `BARS`; the chopper also shows `AMOUNT`; drums show
  neither; `RE-PLAYER`'s `REPITCH`/`RESTART` do not collide with the new cluster; the acid tone row sits at the other
  machines' top-row position and the shared performance row stays beneath it.

## Files and Interfaces

- Create `rust/crates/acid-app/src/repeat_random_control.rs` — the `BARS` catalogue and snapping:
  ```rust
  pub const BARS_STEPS: [usize; 5] = [1, 2, 4, 8, 16];
  pub const DEFAULT_BARS: usize = 1;
  pub fn bars_index(bars: usize) -> usize; // nearest entry
  pub fn bars_from_index(index: usize) -> usize;
  pub fn bars_nearest(bars: u8) -> u8;
  ```
- Modify `rust/crates/acid-app/src/state.rs` — generic repeat-random state:
  ```rust
  pub repeat_random: AtomicBool,          // replaces chopper_repeat_random; default false
  pub repeat_random_bars: AtomicU8,       // 1/2/4/8/16; default 1
  pub repeat_random_density: AtomicF32,   // 0..=1; default 0.5
  pub repeat_random_scale: AtomicU8,      // ui::scale::Scale index; default 0 (CHROM)
  pub chopper_amount: AtomicF32,          // unchanged
  pub fn repeat_random(&self) -> bool;
  pub fn set_repeat_random(&self, on: bool);
  pub fn repeat_random_bars(&self) -> usize;
  pub fn set_repeat_random_bars(&self, bars: usize);
  pub fn repeat_random_density(&self) -> f32;
  pub fn set_repeat_random_density(&self, density: f32);
  pub fn repeat_random_scale(&self) -> crate::ui::scale::Scale;
  pub fn set_repeat_random_scale(&self, scale: crate::ui::scale::Scale);
  ```
  The old `chopper_repeat_random` field/methods are removed and every caller/test updated.
- Modify `rust/crates/acid-app/src/chopper_control.rs` — `ChopperControl::RepeatRandom` reads/writes the generic flag;
  its tip becomes `tips::Control::RepeatRandom`.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — the chopper learn arms use the generic flag methods.
- Modify `rust/crates/acid-app/src/persist.rs`:
  ```rust
  pub const SAVE_VERSION: u32 = 48;
  #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
  pub struct SavedRepeatRandom {
      #[serde(default)] pub on: bool,
      #[serde(default = "default_repeat_random_bars")] pub bars: u8,
  }
  impl Default for SavedRepeatRandom { /* on false, bars 1 */ }
  // Appended at the end of SavedDevice, after chopper:
  #[serde(default)] pub repeat_random: SavedRepeatRandom,
  // Appended at the end of SavedChopper, after lfos:
  #[serde(default = "default_repeat_random_bars")] pub bars: u8,
  ```
  Save/apply helpers follow ruling 6 with exhaustive `DeviceKind` matches; sanitise snaps both `bars` values through
  `repeat_random_control::bars_nearest`; `SavedDevice::from_mirror` defaults to off/bars 1.
- Modify `rust/crates/acid-app/src/repeat_random.rs` — `Runner::pump` full `match` over `DeviceKind`; `Memory` gains
  `bars_run: u32`; ruling 2 cadence and drift; `Pump { published, commits }` and `commit(rack, number)` keep their
  shapes.
- Modify `rust/crates/acid-app/src/ui/row_perform.rs` — mirror `state.density`/`state.scale` into the focused device's
  `SharedState` each frame (not while learning), and call the upper-row repeat-random drawing.
- Create `rust/crates/acid-app/src/ui/row_repeat_random.rs` — shared upper-row geometry and drawing for all non-drum
  kinds: right-aligned cluster, `repeat_random_rect(l, s)`, `amount_cell(l, s)` (chopper), `bars_cell(kind, l, s)`,
  `draw(state, shared, ui, l, s, p)`. Exhaustive `DeviceKind` match: chopper draws toggle (learn target/id preserved)
  + `AMOUNT` + `BARS`; `Acid | Sampler | PolySampler | Fm | Juno | Tx81z | RePlayer` draw toggle + `BARS`; `Drums`
  draws nothing.
- Modify `rust/crates/acid-app/src/ui/chopper_panel.rs` — remove its private repeat-random/amount drawing and geometry;
  re-export/delegate `repeat_random_rect`/`amount_cell`/`bars_cell` wrappers so existing chopper tests keep naming
  them.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — rename/reword `ChopperRepeatRandom` to generic `RepeatRandom`
  (title `REPEAT RANDOM`), add `RepeatRandomBars` (title `BARS`); keep titles unique and ASCII.
- Modify `rust/crates/acid-app/src/ui/layout.rs` — `PanelLayout.knobs.cells` becomes the tone-row cells
  (`knob_rows(knobs_area).tone.cells`), so every existing `l.knobs.cells` click in the tests targets the moved acid
  row and equal other faces' top row; `knobs.area` stays the full band.
- Modify `rust/crates/acid-app/src/ui/row_knobs.rs` — draw into `l.knobs.cells` with
  `knob::tone_face_in(cell, l.knobs.area.height(), s)`.
- Modify `rust/crates/acid-app/src/main.rs` — seed each rack device's mirrored density/scale from the panel values on
  startup, song load and demo load.
- Tests: new `rust/crates/acid-app/tests/repeat_random_live.rs`; update `tests/persist.rs`, `tests/chopper_live.rs`,
  `tests/record.rs`, `tests/face_groups_live.rs` (or the new file), `tests/knob_live.rs`, and any other test hit by the
  method rename/field additions.

---

### Task 1: Generic state, BARS catalogue, and the v48 save contract

**Files:**
- Create: `rust/crates/acid-app/src/repeat_random_control.rs`
- Modify: `rust/crates/acid-app/src/lib.rs` (declare the module)
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/chopper_control.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/repeat_random.rs` (method names only; behaviour unchanged in this task)
- Modify: `rust/crates/acid-app/src/persist.rs`
- Modify: `rust/crates/acid-app/tests/persist.rs`
- Modify: any test calling the old `chopper_repeat_random` methods (`tests/chopper_live.rs`, `tests/record.rs`) to the
  generic names.

**Interfaces:**
- Consumes: `ui::scale::Scale`, `state::SharedState`, `SavedDevice`, `SavedChopper`.
- Produces: `repeat_random_control::{BARS_STEPS, DEFAULT_BARS, bars_index, bars_from_index, bars_nearest}`; generic
  `SharedState` methods listed above; `SavedRepeatRandom`, `SavedDevice.repeat_random`, `SavedChopper.bars`,
  `SAVE_VERSION = 48`.

- [x] **Step 1: Write the failing tests.**
  - `repeat_random_control` unit tests: `BARS_STEPS == [1, 2, 4, 8, 16]`, default 1, `bars_index`/`bars_from_index`
    round trip and nearest snapping for hand-edited values (`0 → 1`, `3 → 2`, `12 → 8`, `99 → 16`), ASCII/no glyphs.
  - `state` unit test: a fresh `SharedState` for each non-drum kind starts `repeat_random() == false`,
    `repeat_random_bars() == 1`, `repeat_random_density() == 0.5`, `repeat_random_scale() == Scale::Chromatic`;
    setters clamp density `0..=1`, snap bars to the catalogue, clamp scale index through `Scale::from_index`.
  - Persist tests:
    - pin `SAVE_VERSION == 48` and the written document says `"version": 48` (update the existing v47 pins and
      the two other `assert_eq!(SAVE_VERSION, 47)` pins in `tests/persist.rs`; update the version doc comment entry).
    - generic round trip: an acid and a sampler with `set_repeat_random(true)`, `set_repeat_random_bars(4)` (and a
      density/scale change to prove they are not part of the per-device half) survive `saved_device_from` →
      JSON/device → `saved_device_to_shared` on the base `SavedDevice.repeat_random` fields; bars is `4`, on is true.
    - chopper round trip: update `the_chopper_half_round_trips_at_v47` (rename to v48) to set `repeat_random(true)`,
      `bars` e.g. `8`, `amount` 0.6, and assert `SavedChopper.bars` round-trips and reloads to the generic state.
    - old document: a v47 document with the base `repeat_random` field removed from every device opens at
      `SAVE_VERSION` with `repeat_random.on == false` and `repeat_random.bars == 1`; a v46 document still opens with
      the default chopper half (update its expected upgraded version to 48, assert `chopper.bars == 1`).
    - sanitise snaps a hand-edited `SavedDevice.repeat_random.bars` and `SavedChopper.bars` to the catalogue.
  - Update every `SavedDevice`/`SavedChopper` struct literal in tests for the new fields.
- [x] **Step 2: Run the tests and confirm the failures** (missing module/fields/methods).
- [x] **Step 3: Implement** the catalogue, state methods (keep `DEFAULT_CHOPPER_AMOUNT` unchanged), save structs,
  `saved_device_from`/`apply_device`/`apply_chopper`/sanitise with exhaustive kind matches, then update callers of
  the renamed flag (`chopper_control`, `midi::performance`, `repeat_random.rs`).
- [x] **Step 4: Run the full gates** from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Expected PASS.
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Generalise REPEAT RANDOM state and bump the save to v48"`).

---

### Task 2: Runner generalisation, BARS cadence, and density/scale mirroring

**Files:**
- Modify: `rust/crates/acid-app/src/repeat_random.rs`
- Modify: `rust/crates/acid-app/src/ui/row_perform.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Create: `rust/crates/acid-app/tests/repeat_random_live.rs`
- Modify: `rust/crates/acid-app/tests/chopper_live.rs` (runner tests for the new BARS/AMOUNT semantics)
- Modify: `rust/crates/acid-app/tests/record.rs`

**Interfaces:**
- Consumes: Task 1's `SharedState` methods and `repeat_random_control`.
- Produces: `Runner::pump` full `match` over `DeviceKind`, live `bars_run` counter, per-kind regeneration and chopper
  between-bar drift; panel/main density/scale mirroring; `tests/repeat_random_live.rs`.

- [x] **Step 1: Write the failing tests in `tests/repeat_random_live.rs` (plus the record and chopper updates).**
  - Helper builds a rack with one device of a kind, sets a known pattern in bank and live state, playing transport,
    and runs a bar through `Runner::pump` (one frame per step, as `chopper_live` does).
  - `every_non_drum_kind_rerolls_at_a_bar_wrap_with_its_randomiser`: for `Acid` the published live pattern equals
    `randomise::randomised(start, seed, density, scale)`; for `Sampler`, `PolySampler`, `Fm`, `Juno`, `Tx81z`,
    `RePlayer` it equals `randomise::randomised_chords(start, seed, density, scale)`; for `Chopper` with `BARS = 1`
    it equals `randomise::randomised_slices(start, seed, density, steps)`. Set the device's mirrored density/scale
    explicitly (e.g. density 0.75, scale `Scale::Chromatic` and also `Scale::Minor` in one case) so the test proves
    both controls are read. `Drums` publishes nothing.
  - `repeat_random_off_keeps_the_pattern`: for `Acid`, `Sampler`, `Chopper`, running bars with the flag off leaves
    the live pattern and bank byte-identical and publishes nothing.
  - `bank_is_untouched_while_on_and_committed_on_untick`: for a non-chopper kind (e.g. `Acid` and `Sampler`) the bank
    stays as it began across several rolls; turning the flag off makes `pump.commits` contain the number, `commit`
    returns true and the bank slot now equals the evolved live pattern; a second commit returns false. A key flipped
    on and off with no roll commits nothing.
  - `bars_regenerates_every_n_bars_and_resets_its_counter`: on `Acid` and `Sampler` with `BARS = 4`, wraps 1–3 leave
    the pattern unchanged; wrap 4 equals the randomiser output for that frame's seed; counter resets, so wraps 5–7
    are unchanged and wrap 8 regenerates again. Also `BARS = 1` regenerates every wrap. Test `set_repeat_random_bars`
    and the face-independent state path.
  - `chopper_bars_cadence_and_amount_drift_both_stay_live`: chopper `BARS = 4`, `AMOUNT = 0`: wraps 1–3 unchanged,
    wrap 4 is `randomise::randomised_slices` with density. With `AMOUNT = 0.5`, an intermediate wrap equals
    `randomise::rerolled_slices(live_before, seed, 0.5, steps)`. `BARS = 1` regenerates every wrap and ignores
    `AMOUNT`. On a narrow grid with an out-of-range note, drift clamps every in-bar note to the slice rows
    `SLICE_BASE..SLICE_BASE + steps`.
  - `rerolls_do_not_double_fire_on_a_held_last_step`: playhead resting on the last step rolls once per bar, for both
    a non-chopper kind and the chopper.
  - `density_and_scale_controls_are_mirrored_from_the_panel`: drive an acid (and a sampler) face with real frames;
    change DENSITY/SCALE through `PanelState::set_density`/`set_scale` or the knobs, draw a frame, and assert the
    device's `SharedState` mirrors them; a `Runner` roll then follows the mirrored values.
  - Record tests in `tests/record.rs`: add a non-chopper (e.g. `Sampler` with `randomised_chords`, or `Acid`) version
    of the existing CHOPPER assertions — `song_record_captures_the_rerolled_pattern` and
    `repeat_random_rerolls_do_not_clear_record_undo` — proving a publish is adopted by `note_published_live` and the
    record-undo stack survives. Update the existing chopper record tests to the generic flag method names.
  - Update `tests/chopper_live.rs::repeat_random_rerolls_at_each_bar_wrap_and_is_deterministic` and
    `repeat_random_never_writes_the_bank_pattern` to the new BARS semantics: AMOUNT drift tests set `BARS = 16` (or
    `4`) so bars in between use `rerolled_slices`; add the cadence assertions; keep the `AMOUNT = 0` identity claim
    for bars between regenerations and `randomised_slices` for cadence bars.
- [x] **Step 2: Run the tests and confirm the failures.**
- [x] **Step 3: Implement the runner:**
  - `Memory { last_position, was_on, bars_run }`; reset `bars_run` on untick and when not on.
  - `pump` exhaustive `DeviceKind` match:
    - `Drums => {}`.
    - chopper path: same untick commit; at a bar wrap while on, increment `bars_run`; if it reaches `BARS`, publish
      `randomised_slices(*live, seed, density, steps)` and reset; else publish
      `rerolled_slices(*live, seed, amount, steps)` (publishing the same pattern is fine; an identity `AMOUNT = 0`
      roll still publishes so the record path sees it if needed).
    - acid path: cadence only — at a wrap, increment; if it reaches `BARS`, publish
      `randomised(*live, seed, density, scale)` and reset; otherwise nothing.
    - `Sampler | PolySampler | Fm | Juno | Tx81z | RePlayer`: same cadence with `randomised_chords`.
    - Keep the `Pump`/`commit` interface; untick commit check `live != bank.current_pattern()` applies to every
      non-drum kind.
  - `row_perform::draw`: publish `state.density` and `state.scale` into `shared` via the new setters each frame (not
    while learning), so focus switches and knob moves reach the focused device before the next frame's pump.
  - `main.rs`: after computing `saved_density`/`saved_scale` on startup, seed every rack device's atomics; do the
    same in `load_song_now` and the demo load path where `panel.set_density/set_scale` are called.
- [x] **Step 4: Run the full gates** from `rust/`; expected PASS.
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Run REPEAT RANDOM on every non-drum device with BARS"`).

---

### Task 3: The upper-row faces (`REPEAT RANDOM` + `BARS`), tips, and the chopper's `AMOUNT`

**Files:**
- Create: `rust/crates/acid-app/src/ui/row_repeat_random.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (declare the module)
- Modify: `rust/crates/acid-app/src/ui/row_perform.rs` (call the upper-row draw)
- Modify: `rust/crates/acid-app/src/ui/chopper_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Modify: `rust/crates/acid-app/src/chopper_control.rs` (tip mapping if not already done in Task 1)
- Modify: `rust/crates/acid-app/tests/chopper_live.rs`
- Modify: `rust/crates/acid-app/tests/repeat_random_live.rs` (face tests) or `tests/face_groups_live.rs`

**Interfaces:**
- Consumes: `repeat_random_control::{BARS_STEPS, bars_index, bars_from_index}`, `SharedState` repeat-random getters,
  `tips::Control::RepeatRandom`/`RepeatRandomBars`, `stepper::draw`, `controls::switch_key`.
- Produces: `ui::row_repeat_random::{repeat_random_rect, amount_cell, bars_cell, draw}`; chopper_panel wrappers for
  existing test names; exhaustive per-kind drawing.

- [x] **Step 1: Write the failing face tests.**
  - For every non-drum kind `DeviceKind::ALL` except `Drums` (all eight: Acid, Sampler, PolySampler, Fm, Juno, Tx81z,
    RePlayer, Chopper), build a face (via the `common` helper `face(kind)`), paint a frame, and assert the painted text
    contains `REPEAT RANDOM` and `BARS`; `AMOUNT` appears only on `Chopper`; `Drums` paints neither `REPEAT RANDOM`
    nor `BARS`. Assert the painted text is ASCII.
  - Geometry: `repeat_random_rect`, `amount_cell` (chopper) and `bars_cell(kind, l, s)` sit inside `l.perform_top`,
    do not intersect each other, do not intersect `l.perform.area`, and for `RePlayer` do not intersect
    `replayer_panel::repitch_rect`/`restart_rect`; test at 0.65×, 1.0× and 1.6×.
  - Interaction: click the toggle on an acid and a sampler face → `SharedState::repeat_random()` flips and
    `panel.dirty` becomes true; click the BARS up/down keys (through `stepper::layout_in(bars_cell(kind, &l, s),
    l.knobs.area.height(), s)`) → bars cycle `1 → 2 → 4 → 8 → 16 → 1` and down wraps, marking dirty; the display
    paints the current value (`1`, `2`, `4`, `8`, `16`).
  - Chopper regression: existing `the_chopper_face_draws_its_dials_speed_adsr_lfos_and_keys` gains `BARS` in the
    wanted list and `bars_cell` in the non-overlap geometry; `repeat_random_and_amount_change_state` still works;
    the learn test still finds `REPEAT RANDOM` and `AMOUNT` highlight rects/ids; the chopper toggle writes the
    generic flag.
  - Tips: `tips.rs` unit tests pass with unique titles; `Control::RepeatRandom.tip().title == "REPEAT RANDOM"` and
    `Control::RepeatRandomBars.tip().title == "BARS"`; both ASCII and ≥3 words in `what`. `help_live` stays green.
- [x] **Step 2: Run the tests and confirm the failures.**
- [x] **Step 3: Implement** `ui/row_repeat_random.rs`: right-aligned cluster in `l.perform_top` with design widths
  (reuse the chopper's `REPEAT_WIDTH`/`AMOUNT_WIDTH`/`KEY_GAP`, add a `BARS_WIDTH`), toggle via `controls::switch_key`
  (chopper keeps its learn target/highlight/id; other kinds toggle `shared.set_repeat_random`), `BARS` via
  `stepper::draw` with id `"repeat-random-bars"`, caption `"BARS"`, `tips::Control::RepeatRandomBars`, no learn
  target, value text the current bars, stepping through `BARS_STEPS` and calling `shared.set_repeat_random_bars`.
  Draw `AMOUNT` on chopper only using the existing dial code/`ChopperControl::Amount` and `amount_cell`.
  Remove the old private drawing/geometry from `chopper_panel.rs` and delegate its public test-facing rect helpers.
  Call the shared upper-row draw from `row_perform::draw` so every non-drum face gets it and `Drums` (which does not
  draw `row_perform`) gets nothing.
- [x] **Step 4: Run the full gates** from `rust/`; expected PASS.
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Draw REPEAT RANDOM and BARS on every non-drum face"`).

---

### Task 4: Move the acid knob row to the top-row position

**Files:**
- Modify: `rust/crates/acid-app/src/ui/layout.rs`
- Modify: `rust/crates/acid-app/src/ui/row_knobs.rs`
- Test: `rust/crates/acid-app/tests/knob_live.rs` / `tests/face_groups_live.rs` / `src/ui/layout.rs` tests

**Interfaces:**
- Consumes: `layout::knob_rows`, `knob::tone_face_in`.
- Produces: `PanelLayout.knobs.cells == layout::knob_rows(l.knobs.area).tone.cells`; acid `row_knobs::draw` paints its
  seven controls in the top tone row with the shared band height.

- [x] **Step 1: Write the failing geometry test.**
  - Add a test asserting that at 0.65×, 1.0× and 1.6×, `layout(window).knobs.cells` equals
    `knob_rows(l.knobs.area).tone.cells` (same rects, so the acid row sits where the sampler/FM/Juno/TX81Z/RE-PLAYER/
    chopper tone rows sit), that `knobs.area` is still the whole band, and that the acid face's performance row remains
    below the tone row. Also assert the acid face paints its six dial captions and `WAVE` inside those cells and that
    clicking/dragging a moved knob still writes its `SharedState` field (the existing `knob_live` tests now use the
    moved cells; update any expectation naming old full-band y).
- [x] **Step 2: Run the test and confirm the failure** (acid cells currently span the full knob band).
- [x] **Step 3: Implement.** In `layout()`, set `knobs.cells` from `knob_cells(knob_rows(knobs_area).tone.area,
  KNOB_COUNT)`; update the field/function docs. In `row_knobs::draw`, lay each tone face with
  `knob::tone_face_in(cell, l.knobs.area.height(), s)` (and keep the selector's existing `band_height`). Check every
  test that clicks `l.knobs.cells` — they now point at the moved row; fix any test that hard-coded the old y.
- [x] **Step 4: Run the full gates** from `rust/`; expected PASS.
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Move the acid knob row to the shared top-row position"`).

---

### Task 5: Branch review (read-only reviewer, strong tier)

**Files:** none edited by the reviewer.

- [x] Dispatch a fresh read-only reviewer subagent (strong tier) with this plan's **Files and Interfaces** and
  **Review Focus** blocks and the branch diff against `main`. It answers: does the branch do what the plan said and
  only that; does it break an AGENTS.md convention (no `_` arms, no `==` on catalogues, one list per fact, save
  contract, no audio-path allocation, no font glyphs, no guide edits); what is left untested and is that deliberate.
- [x] Apply the findings on the branch (or record the disagreement with the reason), re-run all gates, update
  `## Progress`, and commit. Do not merge until the branch is reviewed and green.
- [x] Push the branch and open a PR to `main` with `gh pr create` (never push directly to `main`).

## Non-goals

- No `REPEAT RANDOM` on `DRUMS`.
- No new `AMOUNT` control on the non-chopper kinds; they reuse `DENSITY` + `SCALE`.
- No new MIDI learn targets or shipped template changes for the new toggle/`BARS` (ruling 5).
- No guide page, guide edit, or screenshots until the player has checked the behaviour.
- No per-device saved DENSITY/SCALE; those stay the existing global panel fields.
- No change to the existing randomiser functions' algorithms beyond what the runner calls.

## Progress

- **Plan written:** branch `phase-54-repeat-random-everywhere` created off `main` (PR #99 merged as `74661e7b`).
  Plan file written; no code changed yet.
- Task 1: done. Generic repeat-random state and the v48 save contract: `repeat_random_control` (`BARS_STEPS = [1, 2, 4, 8, 16]`, `DEFAULT_BARS = 1`, `bars_index`/`bars_from_index`/`bars_nearest`); `SharedState::chopper_repeat_random` replaced by `repeat_random: AtomicBool` plus `repeat_random_bars` (default 1), `repeat_random_density` (0.5) and `repeat_random_scale` (`Scale::Chromatic`, read clamped through `Scale::from_index`) with their getters/setters; `chopper_amount` and the runner's phase-53 behaviour unchanged. `SAVE_VERSION` 47 -> 48: `SavedDevice::repeat_random: SavedRepeatRandom { on, bars }` appended after `chopper` and `SavedChopper::bars` appended after `lfos`. Ruling 6 wiring is exhaustive over `DeviceKind`: the chopper half owns the flag/bars for `Chopper` (base written default, ignored on apply), the base half owns it for every other kind (chopper half not read); sanitise snaps both `bars` fields through `bars_nearest`. Also renamed `tips::Control::ChopperRepeatRandom` to `RepeatRandom` (the minimal rename Task 1's tip mapping needed; Task 3 adds `RepeatRandomBars` and the reword) and updated the old callers in `ui/chopper_panel.rs`, `chopper_control`, `midi::performance`, `repeat_random` and the tests `persist.rs`, `chopper_live.rs`, `performance.rs`, `record.rs`, `rack_recall.rs`. Tests: `repeat_random_control` unit tests, `state::tests::repeat_random_defaults_and_setters_follow_the_catalogue`, the v48 pin plus generic acid/sampler round trip, chopper v48 round trip with bars, v47 and v46 old-document opens, and sanitise snapping. Gates: `cargo nextest run --workspace` 2650 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Commit `cd32f9a`. No guide change (phase non-goal).
- Task 2: done. Runner generalisation, `BARS` cadence and the density/scale mirror. `repeat_random::Runner::pump` matches every `DeviceKind` (no `_`): `Drums` is a no-op, `Acid` rolls `randomised`, the six roll faces roll `randomised_chords`, and the `Chopper` rolls `randomised_slices` on a cadence bar and `rerolled_slices` drift on the bars between; `Memory` gained a live `bars_run` counter reset on untick/off and on regeneration, with `BARS` read from `SharedState`. `ui::row_perform::draw` publishes `state.density`/`state.scale` into the focused device's `SharedState` each frame (not while learning), and `main` seeds every rack device's mirrored dials on startup, in `load_song_now` and in the demo load path via the new `seed_repeat_random_dials`. Tests: new `tests/repeat_random_live.rs` (the seven listed tests); `tests/record.rs` gained SAMPLER versions of song-record capture and record-undo survival; `tests/chopper_live.rs` runner tests set `BARS` 16 for their AMOUNT drift claims and assert the `BARS = 1` cadence. Gates: `cargo nextest run --workspace` 2659 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Commit `3c0f2697`. No guide change (phase non-goal).


- Task 3: done. Upper-row faces, tips, and the chopper's `AMOUNT`. New `ui::row_repeat_random` draws a right-aligned
  `BARS` / `REPEAT RANDOM` / `AMOUNT` cluster (design widths 100 / 132 / 104 with 6 px gaps, clamped inside
  `l.perform_top`) from `row_perform::draw`, so every non-drum face gets it and `Drums` (which draws no `row_perform`)
  gets nothing. The exhaustive `DeviceKind` match keeps the chopper's learnable `REPEAT RANDOM` id/target and `AMOUNT`
  dial, gives the seven other non-drum kinds a non-learnable `REPEAT RANDOM` toggle plus `BARS`, and draws nothing on
  `Drums`. The `BARS` stepper uses id `repeat-random-bars`, steps through `repeat_random_control::BARS_STEPS`
  (1-2-4-8-16, wrapping both ways), publishes through `set_repeat_random_bars`, paints its value in a well and marks
  the panel dirty; `chopper_panel` delegates its test-facing `repeat_random_rect` / `amount_cell` / `bars_cell`
  wrappers and no longer owns the upper-row drawing. Tips: `RepeatRandom` is reworded to cover every non-drum kind and
  `RepeatRandomBars` (`BARS`) is added, both ASCII with unique titles. Tests: three face tests in
  `tests/repeat_random_live.rs` (per-kind painting, geometry at 0.65x/1x/1.6x including RePlayer key clearance,
  toggle and stepper interaction with well text), a tips unit test, `tests/chopper_live.rs`'s face regression gains
  `BARS` and non-overlap, and `tests/sampler_live.rs`'s acid top-row tests now pin the cluster instead of an empty
  row. Gates: `cargo nextest run --workspace` 2663 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. Commit `8e79b04f`. No guide change (phase non-goal).

- Task 4: done. The acid tone row moved up to the shared top-row position. `layout()` sets `PanelLayout.knobs.cells`
  from `knob_rows(knobs_area).tone.cells`, so the acid's seven cells are rect-for-rect the tone cells every other face
  draws in, while `knobs.area` stays the full knob band (176 design px) and the acid performance row stays beneath it.
  `row_knobs::draw` lays each dial with `knob::tone_face_in(cell, l.knobs.area.height(), s)` (selector keeps its
  `band_height`), and the layout docs now describe `knobs.cells` as the shared top tone row and `perform_top` as the
  shared upper-row cluster. Tests: `panel_layout.rs::the_acid_tone_row_sits_in_the_shared_top_row_at_every_scale`
  (0.65x/1x/1.6x: cells == `knob_rows(knobs.area).tone.cells`, full band height, env row inside it, performance below)
  and `knob_live.rs::the_acid_tone_row_paints_in_the_shared_top_row_and_drags_from_there` (six dial captions + `WAVE`
  painted inside their moved cells; a drag from a moved cell writes `SharedState::cutoff`); `layout.rs`'s
  `tone_dials_fit_their_cells_at_every_scale` now checks the drawn `tone_face_in` with the band height. Existing
  `l.knobs.cells` click tests pass unchanged on the moved cells. Note for Task 5: `knob::tone_face` now has only test
  callers (`knob.rs`, `stepper.rs`, `layout.rs` tests) and was left in place as Task 4's files are layout/row_knobs/tests.
  Gates: `cargo nextest run --workspace` 2665 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. No guide change (phase non-goal).

- Task 5 review: read-only reviewer on the strong tier read the branch against the plan/spec and AGENTS.md and found no functional defects (randomiser parity, BARS counter, v48 save contract, exhaustive matches, record publish path, faces/layout all verified). Findings acted on: corrected Task 3's recorded commit hash (the earlier commit was amended to `8e79b04f`) and added Task 4's commit hash `160850af`. Noted for the ledger: `knob::tone_face` now has only test callers (rule 9; deferred in Task 4, kept for its test geometry and can be folded into tests in a later tidy); the guide still describes only the chopper's old two upper-row controls (the guide/screenshots are an explicit spec non-goal until the player checks the behaviour, and must follow before any guide-touching push); `SavedDevice.repeat_random` is written off for `Drums` though inert (ruling 6's exhaustive base ownership, harmless); untick-commit into the bank plus `panel.dirty` is the existing phase-53 main path and its publish path is tested for non-chopper kinds too, while a record-pass untick test remains a possible follow-up. Reviewer verdict: ready.

- PR opened: https://github.com/iansaiccount/takkaacid/pull/100 (`phase-54-repeat-random-everywhere` → `main`). Final gates re-run from `rust/`: `cargo nextest run --workspace` 2665 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No `takka-acid` or `Xvfb` left running. Guide untouched by spec; the guide/screenshots follow after the player checks the behaviour.

- UX follow-up after player testing (commit `67f82ca9`, supersedes ruling 2's chopper drift-between and the BARS catalogue): `BARS` is now any whole number `1..=16` (state clamps, save sanitiser clamps, picker steps one bar and wraps 1 ↔ 16); the BARS picker fills the full upper-row cell height with two stacked arrow keys and one value well, the value left-aligned and `BARS` right-aligned inside the well (no caption below, so it is the same height as the REPEAT RANDOM key); the CHOPPER now responds to `BARS` by rolling `rerolled_slices` at `AMOUNT` only every `BARS`-th bar wrap and playing unchanged in between (`AMOUNT = 0` is the identity; non-chopper kinds still roll their full randomiser every `BARS` bars, unchanged in between); and `shift+N` toggles `REPEAT RANDOM` on the focused non-drum device (`Shortcut::RepeatRandom`, mnemonic/tip `shift+N`, refused behind cards/learn, no-op on DRUMS). Tests updated/added in `repeat_random_control.rs`, `state.rs`, `persist.rs`, `repeat_random_live.rs`, `chopper_live.rs`, `shortcuts_live.rs` and `tips.rs`; gates re-run: `cargo nextest run --workspace` 2666 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Guide/screenshots remain deferred until the player confirms the behaviour.

- Follow-up review: a fresh read-only strong-tier reviewer verified all four UX requests and the conventions. Two stale items found and fixed: `row_repeat_random::draw_amount`'s comment now says the `AMOUNT` applies on a cadence-bar roll, and the unused `DeviceKind::Chopper` arm of `repeat_random_live::expected_roll` no longer claims `randomised_slices`, pointing to the dedicated `AMOUNT` cadence test instead. Gates re-run: `cargo nextest run --workspace` 2666 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No `takka-acid`/`Xvfb` left running.

- Layout follow-up after player testing (commits `dcac2c4f` and `90f4b372`): on the CHOPPER, `AMOUNT` now draws in the shared performance row's `SCALE` cell (where every other face keeps `CHROM`) and `RESET` sits in the upper row's left slot where `AMOUNT` was; on every face the shared right cluster (`RANDOM`/`DENSITY`/`SCALE` or `AMOUNT`) is derived from the upper-row constants so `RANDOM` centres directly under `REPEAT RANDOM`, the last dial's right edge equals `BARS`'s right wall, and all three cells are equal width one gap apart (even spacing at every scale including above 1.6× and below 0.65× because the horizontal geometry derives from the row band unit, not the clamped text scale). Tests: chopper face/move/reset/learn tests and `layout::alignment_tests::the_shared_right_cluster_aligns_with_the_upper_row_cluster` at 0.5×–2.0×. Follow-up review fixed the stale chopper module doc and the band-unit alignment above the 1.6× clamp. Gates re-run: `cargo nextest run --workspace` 2667 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Guide/screenshots remain deferred until the player confirms.

- Guide and screenshots done after player confirmation (commit `74d7d74a`): updated `04-the-face.md`, `10-performance-row.md` (new `REPEAT RANDOM`/`BARS` section, alignment, chopper `AMOUNT` in the `SCALE` cell, `RESET` in the upper row, `Shift+N`), `15-keyboard.md`, `20-reference.md`, `26-the-sampler.md`, `35-the-re-player.md`, `36-the-chopper.md` (new face, `BARS`/`AMOUNT`/`RESET`/`Shift+N` behaviour, learning and saved fields) and `docs/guide/check.sh` (phase-54 pins and gone guards). Retook 18 screenshots on fresh `/tmp/takka-guide-54-*` directories, `Xvfb :91` at 2000×1400 (window 1960×1340), pointer parked at 1990,1390: `first-sound`, `running`, `knob-row`, `clipboard-notice`, `device-card`, `theme-list`, `banks-card`, `two-devices`, `sampler-face`, `sampler-card`, `sampler-edit`, `poly-face`, `fm-face`, `fm-card`, `juno-face`, `tx81z-face`, `re-player-face`, `chopper-face`; `docs/guide/src/img/README.md` records the session, commands and updated states (patch/break heading centre now 1218,802; `COLOUR` at 866,720 on the two-port card). Gates re-run: `cargo nextest run --workspace` 2667 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` prints `guide: ok`. No `takka-acid` or `Xvfb` left running.
