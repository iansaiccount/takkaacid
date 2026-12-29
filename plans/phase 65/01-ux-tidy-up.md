# UX tidy-up Implementation Plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of the task. Steps use checkbox (`- [ ]`) syntax for tracking. Use
> superpowers:subagent-driven-development (fresh context per task) and a fresh read-only reviewer at the end.

**Goal:** right-size the bottom two rows into one 32 px action row, move `COPY`/`PASTE`/`CLEAR`/`REVERSE`/`SHUFFLE`
into the `PATTERN` box, replace the scale dial with an arrow picker over sixteen scales, and bring the drum face up to
the three performance boxes with a filter picker, kit picker, mapped-voice `SWAP` mode, hit rolls, learnable
`SWAP`/`SWAP RESET` and working `STEP` entry.

**Architecture:** `ui::layout` drops `switches`/`transport` for a 32 px `actions` band and a drum-only
`layout::drum_boxes(l)` band above it; `ui::bottom_row` owns the seven-action catalogue; `ui::pattern_box` owns
copy/paste/clear/reverse/shuffle and the drum variant; `ui::random_box` owns the scale arrow picker and the drum
`SWAP`/`RESET`/density controls; `ui::section_box::section_in` lets `device_box`/`pattern_box`/`random_box` lay out in
the drum band. The drum voice permutation lives in `acid_core::drums::DrumMachine` fed by `SharedState::drum_swap`
(`AtomicU64`) and resolved by the drum face, with hit rolls in `ui::randomise` and `RollFace::Hits` wired through
`actions`/`repeat_random`.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests (`tests/*_live.rs`), mdBook
guide and screenshot recipe.

**Spec:** [`docs/superpowers/specs/2026-12-29-ux-tidy-up-design.md`](../../docs/superpowers/specs/2026-12-29-ux-tidy-up-design.md)

## Global Constraints

- Follow the design spec's rulings exactly: panel stays 980×670; actions band 32 design px at y `617..649`; drum boxes
  band 112 px at y `499..611` (`l.actions.top() - 6`), drum grid ends at `489`; non-drum 88 px gap is left clear this
  round.
- No `SavedState` schema change and no `SAVE_VERSION` bump: `drum_swap`, `drum_swap_mode` and mapped labels are runtime
  state; scale index keeps `SavedRandom::scale` and old indices 0..5 keep their meaning; `RandomBoxControl` appends
  `Swap`, `SwapReset` after `Mode` (saved-target bytes 0..5 unchanged).
- No shipped MIDI template changes. `SWAP` and `SWAP RESET` are new learnable `RandomBox` controls (device-scoped,
  `MappingSection::Pattern`); the kit picker is non-learnable; existing learn targets/bytes (`Scale`, `DrumFilter`,
  `DrumDial`, `DrumVoice`, `DrumVoiceMute`, `Swing`, `TransposeUp/Down`, `Reverse`, `StepMode`, `RollFace`, `MixFace`)
  keep their identities.
- Catalogue discipline: exhaustive matches (no `_` on catalogue enums, no `==` on catalogue enums), derived indices/
  lengths from `ALL`, one test harness (`tests/common/mod.rs`), stable egui ids for moved controls (`copy-pattern`,
  `paste-pattern`, `clear-pattern`, `pattern-reverse`, `songs`, `save`, `mix`, `roll`, `step-mode`, `learn`, `song`).
- Audio path: no allocations or locks in `DrumMachine::render`/`hit`; mapping is an atomic `u64` loaded once per block
  in `service_drums`; no `Arc` drops added.
- Gates after every Rust task from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Guide task runs
  `./docs/guide/check.sh`. Kill every `takka-acid`/`Xvfb` you start (`pkill -x takka-acid`, exact Xvfb PID).
- Never push to `main`; one PR from branch `ux-tidy-up` with a fresh read-only reviewer (strong tier) at the end.
- Screenshots are retaken only after the player checks the new layout; record that in Progress.

## Rulings recorded for this phase

1. `COPY`/`PASTE` in `PATTERN` spares 0/1, CHOPPER `RESET` in spare 2; bottom row `SHUFFLE` (42-wide strip aligned to
   `GRID` left) then `CLEAR` and `REVERSE` (~77.1 each).
2. Bottom action row: `BANKS SAVE MIX ROLL STEP LEARN SONG` on every device; `ROLL` greyed/disabled on ACID, SAMPLER
   and DRUMS; every other action enabled on every kind (including `STEP` on drums).
3. Scale picker 42-high arrow selector in the old scale cell, wrapping all 16 scales; appended scales:
   `PHRYG`, `LYDIAN`, `MIXO`, `LOCRIAN`, `HARMIN`, `MELMIN`, `PHR DOM`, `BLUES`, `WHOLE`, `DIMIN`.
4. Drums: no `OCT`, `GRID` full top row; `SHUFFLE` leaves the dial row for `PATTERN` (dial row 9 cells); `DEVICE` has
   kit picker + `TR`; filter is a 42-high wrapping arrow selector (`FLT`) with `L/B/P` keys and `DrumFilter` target.
5. Drum `SWAP`: permutation of trigger row → played voice, applied to steps/HIT/MIDI; labels/dials/filter/mute follow
   mapped voice; `NOW` and each `REPEAT RANDOM` cadence reshuffle when `SWAP` is on else roll hits at `DENSITY`;
   `RESET` restores identity and leaves `SWAP`; mapping/SWAP mode not saved; `DENSITY` dial dimmed and face-inert
   while `SWAP` is lit (learned/CC writes still update stored value).
6. Drum hit roll: each voice×step cell at `DENSITY` (1000-tick), surviving accents kept, new hits plain, cleared
   accents cleared, at least one plain `KICK` on step 0 if none land, 303 note fields and out-of-bar steps untouched,
   deterministic by seed.
7. `STEP` on drums: GM MIDI note-on while editing writes a hit into the selected step (accent from velocity) and on the
   matching note-off while `STEP` is lit walks; unknown notes ignored; computer keys stay MIDI-only; 303 MIDI arm
   untouched.
8. Builder-check rulings: drum STEP walks on release (pending note tracked); drum `PATTERN` contents explicit;
   `DENSITY` disabled look while `SWAP` lit.

## Review Focus

1. **Saved-file/learn-map stability:** old scale bytes 0..5 and target bytes 0..5 load with the same meaning; no
   `SAVE_VERSION` bump; `SavedRandom::scale` clamps 0..15; `RandomBoxControl` appended variants round-trip; unknown
   target bytes clamp.
2. **Controls that moved or became disabled:** moved keys keep their ids/learn targets/tips; `COPY`/`PASTE`/`CLEAR`/
   `REVERSE`/`GRID`/`TR` work on every face (including drums where applicable); `PASTE` disabled without payload;
   `ROLL` disabled on ACID/SAMPLER/DRUMS has no click/learn pick; drum `DENSITY` dimmed/inert while `SWAP` lit and
   normal after; no font glyphs; ASCII labels.
3. **Audio mapping safety:** `DrumMachine::hit(trigger)` maps to the target's voice/kit/choke/tuning for sequencing,
   `HIT` and MIDI; mute mask and labels follow target; mapping pack/unpack is exact for all 16 entries; render allocates
   and locks nothing; a mapping change mid-block takes effect on the next block only.
4. **Geometry and fit at extremes:** bands end at 649 clear of frame/screws; actions 32 px; drum boxes 112 px at
   `499..611`; grid ends 489 and a 0.65× cell is >8 px; dials ≥58 px; boxes 312 wide; shuffle dial left edge equals
   grid selector left edge at 0.65×/1.0×/1.6×; no overlap/clipping at 700×400.
5. **Edge inputs:** empty/foreign clipboard paste, armed `CLEAR` disarmed by rolls/edits, density 0 and 1 hit rolls,
   `SWAP` while stopped/playing, `RESET`/load, drum MIDI unknown note / release without entry / `STEP` toggled
   mid-note / card modal, `STEP` off plays live — no panics, no dirtying for runtime state.

## Files and Interfaces

- `rust/crates/acid-app/src/ui/scale.rs` — `Scale` appends 10 variants to `ALL`; `name`, `members`,
  `harmony_members` exhaustive; remove `scale_position`/`scale_from_position`.
- `rust/crates/acid-app/src/ui/random_box.rs` — scale arrow picker; `RandomBoxLayout` adds `scale_picker`, `swap`,
  `swap_reset`; drum `SWAP`/`RESET` keys, disabled density, drum toggle/bars/now wiring; `draw_density` helper.
- `rust/crates/acid-app/src/ui/pattern_box.rs` — `copy`/`paste` spares, `clear`/`reverse` bottom keys, shuffle strip;
  drum variant; copy/paste clipboard cache/draw moved here.
- `rust/crates/acid-app/src/ui/device_box.rs` — `section_in`-based layout including drum `patch` kit picker rect.
- `rust/crates/acid-app/src/ui/section_box.rs` — `section_in(band: Rect, column: Column) -> Section`.
- `rust/crates/acid-app/src/ui/layout.rs` — five bands, `actions` band (`ACTION_BAND_HEIGHT = 32.0`),
  `drum_boxes(l) -> Rect`; remove switches/transport fields/constants.
- `rust/crates/acid-app/src/ui/bottom_row.rs` (new) — seven-action catalogue and draw; delete `ui/switches.rs`,
  `ui/row_transport.rs`; remove `transport::Cell`/`cell`.
- `rust/crates/acid-app/src/ui/drum_panel.rs` — boxes via `row_perform`/layout, kit picker, 9-cell dial row, filter
  arrow picker, mapped labels/dials/filter/mute/HIT, grid bottom.
- `rust/crates/acid-app/src/ui/row_perform.rs` — all faces including DRUMS, band chosen by kind.
- `rust/crates/acid-app/src/ui/mod.rs` — clipboard copy/paste moved out; bottom row draw; waiting drain drums arm.
- `rust/crates/acid-app/src/ui/actions.rs` — drum randomise swap-vs-hits branch; `roll_for`.
- `rust/crates/acid-app/src/ui/randomise.rs` — `randomised_hits`, `shuffled_mapping`.
- `rust/crates/acid-app/src/device.rs`, `repeat_random.rs` — `RollFace::Hits`, drums pump/branch.
- `rust/crates/acid-app/src/random_control.rs`, `midi/performance.rs`, `persist.rs` — `Swap`/`SwapReset` targets and
  mapping resolution; tests for byte stability.
- `rust/crates/acid-core/src/drums.rs` — `Drum` identity mapping helper, `DrumMachine.mapping`,
  `Drums::set_mapping`, mapped `hit`.
- `rust/crates/acid-app/src/state.rs` — `drum_swap: AtomicU64`, `drum_swap_mode: AtomicBool` + accessors/reset,
  `pending_drum_step` on `PanelState`/edit snapshot as needed.
- `rust/crates/acid-app/src/audio/renderer.rs` — `service_drums` publishes mapping.
- `rust/crates/acid-app/src/ui/tips.rs` — drum tips/scale list/random hints.
- Tests: update existing layout/pattern/device/random/transport/drum/repeat/step/learn/performance/tips/persist suites
  and add focused live tests; `tests/drum_live.rs`, `tests/pattern_box_live.rs`, `tests/device_box_live.rs`,
  `tests/random_box_live.rs`, `tests/repeat_random_live.rs`, `tests/step_mode_live.rs`, `tests/panel_layout.rs`,
  `tests/transport_live.rs`, `tests/clear_live.rs`, `tests/clipboard.rs`, `tests/learn_live.rs`,
  `tests/random_box_live.rs`, `tests/common/mod.rs` as needed.
- Docs/plan: `docs/guide/src/*.md`, `docs/guide/src/img/README.md`, `docs/guide/check.sh`, this plan's Progress.

### Task 1: Scale catalogue and RANDOM scale picker

**Files:**
- Modify: `rust/crates/acid-app/src/ui/scale.rs`, `ui/random_box.rs`, `ui/mod.rs`
- Test: `ui/scale.rs`, `tests/random_box_live.rs`, `tests/perform_live.rs`, `tests/pickup_live.rs`,
  `tests/state_live.rs`, `tests/persist.rs`, `src/midi/performance.rs` tests

**Interfaces:**
- Consumes: `Scale`, `arrow_selector::{layout, paint_arrow, paint_well}`, `RandomBoxLayout`, `RandomBoxControl::Scale`.
- Produces: 16-variant `Scale` (`ALL`, `name`, `members`, `harmony_members` per design table);
  `RandomBoxLayout { …, pub scale_picker: Rect }` (`Rect::NOTHING` on Drums/Chopper; 42-design-px-high rect centred
  in the bottom-right cell, full cell width); ids `random-scale-up`, `random-scale-down`, `random-scale-display`.

- [ ] **Step 1: Failing tests.** Extend `scale.rs` tests: `ALL.len() == 16`; 0..5 saved indices unchanged; every new
  scale starts at 0, ascending, <12, ≥5 members, distinct ASCII ≤7-char names, `pitches()` count == members;
  `harmony_members` starts at 0/in range; `from_index` clamps 15+ and usize::MAX. Add `random_box_live` tests: picker
  geometry 42 high/full cell width at 0.65×/1.0×/1.6×; arrows step and wrap `CHROM`↔`DIMIN`; well paints
  `scale.name()` + `SCALE`; click dirties/shared random scale changes; learn outline/pick still `Scale`; CC pickup
  and MIDI note stepping use 16 entries (update existing count expectations).
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Append the ten scales in `ALL` order after `MajorPentatonic`; write out `name`/`members`/
  `harmony_members`; replace the scale dial branch in `random_box::draw` with the picker; remove
  `scale_position`/`scale_from_position` and `PanelState::scale_knob` init/reset/use and the `snap_to_detent` import.
- [ ] **Step 4: Run gates** from `rust/`; all green. Update `## Progress`; commit
  `feat(ui): scale picker and extended scale catalogue`.

### Task 2: Bottom action row, layout bands, and PATTERN box actions

**Files:**
- Create: `rust/crates/acid-app/src/ui/bottom_row.rs`
- Delete: `rust/crates/acid-app/src/ui/switches.rs`, `rust/crates/acid-app/src/ui/row_transport.rs`
- Modify: `rust/crates/acid-app/src/ui/transport.rs`, `ui/pattern_box.rs`, `ui/mod.rs`, `ui/layout.rs`
- Test: `ui/layout.rs`, `ui/bottom_row.rs`, `ui/pattern_box.rs`, `ui/transport.rs`, `tests/panel_layout.rs`,
  `tests/pattern_box_live.rs`, `tests/clear_live.rs`, `tests/clipboard.rs`, `tests/transport_live.rs`,
  `tests/face_groups_live.rs`, `tests/shortcuts_live.rs`, `tests/performance_complete_live.rs`, `tests/learn_live.rs`,
  `tests/sticky_learn_live.rs`, `tests/tips_live.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: existing clipboard state/cache, `display::format_pattern`, `actions::{clear, reverse, banks, save, mix,
  roll, step, learn_toggle, timeline}`, `transport::transport_button_*`, `shortcuts::mnemonic`,
  `section_box::{section, cells}`, `arrow_selector`.
- Produces: `PanelLayout { …, pub actions: Rect }` (no `switches`/`transport`), `layout::ACTION_BAND_HEIGHT = 32.0`,
  `BANDS_PX = [(87,143),(151,315),(327,439),(449,529),(617,649)]`; `ui::bottom_row::{Action, ALL, label, enabled,
  cell, draw}` with `Action::{Banks, Save, Mix, Roll, Step, Learn, Song}`, `enabled(kind)` false only for `Roll` when
  `!kind.has_roll()`; stable ids `songs`, `save`, `mix`, `roll`, `step-mode`, `learn`, `song`; `PatternBoxLayout { …,
  copy, paste, reset, clear, shuffle, reverse }` with copy=spares[0], paste=spares[1], reset=spares[2] (CHOPPER only),
  shuffle 42-wide strip at `main_bottom.left()`, clear/reverse equal ~77.1-wide 42-high keys right of shuffle in
  order `CLEAR`, `REVERSE`; `transport::{Cell, cell}` removed.

- [ ] **Step 1: Failing tests.** Layout: five bands, actions `617..649` 32 high, frame/screw clearance at 0.65×/1/1.6×
  and 700×400, no overlap. Bottom row: 7 cells all faces, labels/ids/mnemonics, `ROLL` disabled on ACID/SAMPLER/DRUMS
  and clickable on roll faces, clicks dispatch the same actions as before, disabled has no learn/hover response.
  PATTERN: copy/paste spares geometry/work (copy text/collar/notice; paste disabled without payload, requests paste
  when payload present; CHOPPER reset spare[2]); shuffle face left == grid selector left at 0.65×/1×/1.6×; clear/reverse
  rects ~77.1 wide and 42 high; clear arms/empties; reverse toggles/learns; no duplicate copy/paste ids.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Cut `layout` to five bands and add `actions`; rewrite switches/transport into
  `bottom_row`; move copy/paste drawing and clipboard cache from `mod.rs` into `pattern_box` and remove copy/paste
  from the old switch row before deletion; update PATTERN geometry/draw (clear as 42-high key, shuffle strip aligned,
  reverse narrowed, reset spare[2]); delete `row_transport`/`transport::Cell`/`switches`. Rewrite/update all tests that
  clicked the old rows (transport key tests move to `device_box`/`pattern_box`; drums get their boxes in Task 3).
- [ ] **Step 4: Run gates**; update Progress (note drum boxes land in Task 3); commit
  `feat(ui): bottom action row, layout bands and PATTERN box actions`.

### Task 3: Drum boxes, dial row, filter picker, kit picker, SWAP/RESET keys

**Files:**
- Modify: `rust/crates/acid-app/src/ui/layout.rs`, `ui/section_box.rs`, `ui/device_box.rs`, `ui/pattern_box.rs`,
  `ui/random_box.rs`, `ui/row_perform.rs`, `ui/drum_panel.rs`, `ui/mod.rs`, `src/state.rs`
- Test: `ui/layout.rs`, `ui/section_box.rs`, `ui/drum_panel.rs` tests, `tests/drum_live.rs`,
  `tests/pattern_box_live.rs`, `tests/device_box_live.rs`, `tests/random_box_live.rs`, `tests/panel_layout.rs`,
  `tests/kits_live.rs`, `tests/learn_live.rs`, `tests/performance_live.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: `section_box::{Column, Section, cells}`, `layout::PanelLayout`, `boxed::{spare_key, DIAL_BAND_HEIGHT}`,
  `arrow_selector`, `DrumKey`, `FilterKind::ALL`, `kits::open`, `Control::DeviceKit`, `boxed::paint_key*`.
- Produces: `layout::drum_boxes(l) -> Rect` (content width, 112 design px tall, bottom `l.actions.top() - 6*unit`, top
  `499` at design); `section_box::section_in(band: Rect, column: Column) -> Section`; `RowPerform::draw` for DRUMS in
  the drum band; `DeviceBoxLayout`/`PatternBoxLayout`/`RandomBoxLayout` drum arms (`Drums` no longer `empty()`);
  `RandomBoxLayout { …, swap, swap_reset }`; `DrumKey::ALL = [Filter, Hit]`, `dial_cells` 9; filter selector rect 42
  high centred in the filter cell; `SharedState::{drum_swap: AtomicU64, drum_swap_mode: AtomicBool}` with
  `drum_mapping`, `set_drum_mapping`, `reset_drum_swap`, `drum_swap_mode`, `set_drum_swap_mode` (identity default);
  new ids `drum-filter-up`, `drum-filter-down`, `drum-filter-display`.

- [ ] **Step 1: Failing tests.** Geometry: `drum_boxes` is 112 high (`499..611` at design) with 312-wide columns;
  drum grid ends at 489, height ≈262.6, cell >8 px at 0.65×; dials ≥58 px; 9 dial cells. Drum PATTERN: copy/paste
  spares, shuffle/clear/reverse, full-width grid, no octave; shuffle dial left == grid selector left; actions work
  with hit masks. Drum DEVICE: patch cell shows current kit name and opens the kit browser, non-learnable; `TR`
  selector works/learns unchanged. Drum RANDOM: repeat random/bars/now/density/swap/reset geometry; swap toggles
  `drum_swap_mode`/lit (not dirty), reset restores identity mapping; no scale/mode. Filter picker: arrows wrap
  LP→BP→HP→LP, well shows label + `FLT`, learn outline/pick `DrumFilter`, L/B/P keys still work; no shuffle in dial row.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add `drum_boxes`/`section_in`; switch box layouts by band; add drum box draw and call from
  `drum_panel`/`row_perform`; add state swap fields/accessors; draw kit picker in `device_box` patch on drums; move
  `SHUFFLE` draw to PATTERN and drop it from dial row; replace filter segments with arrow selector while keeping
  `L/B/P`/`DrumFilter`; point `grid_area` at `drum_boxes.top() - 10 design px`; update tests (old 296 pin replaced by
  the new geometry/8 px floor check).
- [ ] **Step 4: Run gates**; update Progress; commit `feat(ui): drum performance boxes, filter picker and kit picker`.

### Task 4: Drum SWAP mapping engine, labels and face resolution

**Files:**
- Modify: `rust/crates/acid-core/src/drums.rs`, `rust/crates/acid-app/src/audio/renderer.rs`, `src/state.rs`,
  `src/ui/randomise.rs`, `src/ui/drum_panel.rs`, `src/midi/performance.rs`
- Test: `rust/crates/acid-core/tests/drums.rs` (or module tests in `drums.rs`), `tests/drum_live.rs`,
  `tests/no_alloc.rs`, `tests/state_live.rs`, `tests/performance_live.rs`

**Interfaces:**
- Consumes: `SharedState::drum_mapping/set_drum_mapping/drum_swap_mode`, `Drum::ALL`, `DrumMachine::hit`.
- Produces: `acid_core::drums::Drum::identity_mapping() -> [Drum; Drum::ALL.len()]`;
  `Drums::set_mapping(mapping: [Drum; Drum::ALL.len()])`; `DrumMachine` stores mapping default identity and `hit(trigger)`
  plays `mapping[trigger.index()]`; renderer `service_drums` calls `drums.set_mapping(self.state.drum_mapping())` each
  block; `ui::randomise::shuffled_mapping(seed: u64) -> [Drum; Drum::ALL.len()]` (seeded permutation, no duplicates);
  drum face resolves open row label, dials, filter, mute, `HIT`/audition and `DrumDial`/`DrumFilter`/`DrumVoiceMute`
  edits through the mapping.

- [ ] **Step 1: Failing tests.** Core: mapped `step`/`midi_note_on`/`audition` trigger target's sample/voice/choke/
  tuning; default identity unchanged; `set_mapping` mid-play takes effect next block; `no_alloc` still passes.
  `shuffled_mapping`: deterministic per seed, all 16 unique, identity possible but rare; different seeds differ.
  State: identity default, pack/unpack round-trip for a permutation. Face live: with a permutation set, labels paint
  mapped labels, selecting a row and moving dials/filter/mute edits mapped voice, `HIT`/MIDI play mapped voice, `RESET`
  returns labels/dials/mutes to identity.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add mapping to `DrumMachine`/`Drums`; wire renderer; resolve mapping in `drum_panel`
  (`selected_voice(shared)` helper, mapped label/mute bit, edit voice at mapped index) and the drum performance
  handlers; implement `shuffled_mapping` with the existing seeded RNG; keep mapping runtime-only.
- [ ] **Step 4: Run gates**; update Progress; commit `feat(drums): mapped voices for SWAP mode`.

### Task 5: Drum hit rolls, REPEAT RANDOM/NOW wiring, learn targets and disabled DENSITY

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `repeat_random.rs`, `actions.rs`, `ui/randomise.rs`, `ui/random_box.rs`,
  `random_control.rs`, `midi/performance.rs`, `persist.rs`, `ui/tips.rs`, `ui/drum_panel.rs`
- Test: `tests/repeat_random_live.rs`, `tests/random_box_live.rs`, `tests/perform_live.rs`, `tests/drum_live.rs`,
  `tests/learn_live.rs`, `tests/sticky_learn_live.rs`, `tests/performance_live.rs`, `tests/tips_live.rs`,
  `tests/persist.rs`, `src/midi/performance.rs`, `src/ui/randomise.rs`

**Interfaces:**
- Consumes: `randomised_hits`, `shuffled_mapping`, `SharedState::{random_density, drum_swap_mode, set_drum_mapping,
  reset_drum_swap}`, `RollFace`, `RandomBoxControl`, `PerformanceTarget::RandomBox`, `learn::{outline, pick, hover}`.
- Produces: `DeviceKind::roll_face(Drums) == RollFace::Hits`; `randomise::randomised_hits(pattern: Pattern, seed: u64,
  density: f32) -> Pattern`; `RollFace::Hits` variant with exhaustive matches (`actions::roll_for`, `repeat_random::
  Runner`/`Roll`, random hints); `RandomBoxControl::Swap`/`SwapReset` appended after `Mode` (labels `SWAP`,
  `SWAP RESET`, bytes 6/7); `perform` resolves Swap toggle / SwapReset trigger per device (inert non-drum); drum
  RANDOM `NOW`/`REPEAT RANDOM` branch: swap on → reshuffle mapping, leave pattern, no dirty/commit; swap off → hit roll
  publish/commit/dirty; DENSITY dial grey/dim and face-inert (drag/click/wheel ignored) while swap lit, normal after.

- [ ] **Step 1: Failing tests.** `randomised_hits`: deterministic seed; density 0 → exactly one plain KICK at step 0;
  density 1 → all 16 voices every step; accents survive only where hit remains; accents cleared on cleared hits; 303
  note fields and steps outside bar preserved; `on == (hits != 0)`. `NOW`/repeat live: drum `NOW` rolls hits when swap
  off, reshuffles mapping when swap on (pattern unchanged, not dirty); repeat cadence does same every BARS, commit on
  off only for hit rolls; non-drum random behaviour unchanged. Learn: `SWAP` toggle / `REPEAT RANDOM` / `BARS` / `NOW` /
  `DENSITY` pick+hover+outline+trigger; `SWAP RESET` resets; labels distinct ASCII; saved-target byte 0..5 pinned,
  new bytes round-trip; templates unchanged. Face: density dim/inert while swap on, restores value/drag when off;
  learned/CC density still writes stored density.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add `RollFace::Hits`, `randomised_hits`, drum pump/branch in `repeat_random` and
  `actions` (learned `NOW` path in `main` shares the same branch); append RandomBox variants and resolve in
  performance/persist; draw/guard learn outlines and picks for Swap/SwapReset; grey density via a local disabled knob
  treatment while swap lit; dynamic drum tips.
- [ ] **Step 4: Run gates**; update Progress; commit `feat(drums): hit rolls, SWAP wiring and RANDOM learn targets`.

### Task 6: STEP entry on drums

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mod.rs`, `ui/drum_panel.rs` (helper as needed), `src/ui/actions.rs` as needed
- Test: `tests/step_mode_live.rs`, `tests/drum_live.rs`, `tests/common/mod.rs`

**Interfaces:**
- Consumes: `Drum::from_midi_note`, `midi::message::is_accent`, `WaitingNote { note, velocity, on }`,
  `Pattern::steps[selected].hit(drum, accented)`, `shared.set_step`, `selection::walk`, `clear::disarm`.
- Produces: `PanelState::pending_drum_step: Option<u8>` (transient, copied through `PanelEdit` if panel edits are
  snapshotted) and the `DeviceKind::Drums` arm in the waiting-note drain: while `editing`, note-on writes the mapped
  GM drum hit into the selected step, marks dirty/disarms CLEAR, records the note; matching note-off while `step_mode`
  is lit walks the selection and clears the pending note; non-editing/unknown notes ignored.

- [ ] **Step 1: Failing tests.** Via `draw_panel`/MIDI waiting queue: drum GM note-on while `STEP` lit writes hit
  into selected step (mirror updated, dirty, CLEAR disarmed); fast velocity sets accent; matching release walks
  selection; release with `STEP` off does not walk; release without entry does not walk; unknown note ignored; `STEP`
  off note-on does not write; computer keys do not write drum steps; card-open refuses writes; 303 behaviour unchanged.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add pending field + drain arm; keep drum walk on release with the pending note; leave
  303 MIDI arm unchanged; ensure pending clears on mode/card changes as needed.
- [ ] **Step 4: Run gates**; update Progress; commit `feat(drums): STEP entry from GM drum MIDI notes`.

### Task 7: Guide, pins and screenshots (after player checks the layout)

**Files:**
- Modify: `docs/guide/src/{04-the-face,09-playing,10-performance-row,14-midi,15-keyboard,20-reference,
  22-the-drum-machine,23-pattern-grids}.md` and any other page naming the old bottom rows/copy-paste/clear/reverse/
  shuffle/scale/drum filter/step; `docs/guide/src/SUMMARY.md` if a page is needed; `docs/guide/check.sh`;
  `docs/guide/src/img/README.md` and affected screenshots; `plans/phase 65/01-ux-tidy-up.md` Progress.

**Interfaces:**
- Consumes: implemented face; existing screenshot recipe.
- Produces: updated guide prose/pins/gone guards for bottom action row, PATTERN actions, scale picker + scale list,
  drum boxes/kit picker/filter picker/SWAP/RESET/hit rolls/STEP, disabled controls; updated image rows.

- [ ] **Step 1: Update prose and `check.sh` pins/gone guards**; record the help-card 64-char budget decision in
  Progress. Ask the player to check the new layout before screenshots.
- [ ] **Step 2: Retake affected screenshots** with the documented recipe (fresh data dir, Xvfb geometry check,
  1960×1340 window, pointer parked, exact PIDs killed); update `img/README.md` row/session lines.
- [ ] **Step 3: Run `./docs/guide/check.sh` and the cargo gates**; update Progress; commit
  `docs: guide, pins and screenshots for the UX tidy-up`.

### Task 8: Branch review, fixes, PR

**Files:** any file findings require; this plan's `## Progress`.

**Interfaces:**
- Consumes: branch diff vs `main`, design spec, this plan.
- Produces: fresh read-only reviewer verdict and dispositions in Progress; green gates/guide check; pushed branch and
  PR against `main`.

- [ ] **Step 1: Dispatch a fresh read-only reviewer** (strong tier) with the design spec's rulings, this plan's Files
  and Interfaces/Review Focus and the branch diff against `main`; it reports, does not edit.
- [ ] **Step 2: Act on findings** (fix code/tests/docs, add missing tests, record stood rulings with cost) in Progress;
  run the full gates and `./docs/guide/check.sh`; run `graphify update .`.
- [ ] **Step 3: Commit and push** `ux-tidy-up`; open PR against `main`; confirm no owned `takka-acid`/`Xvfb` remains.

## Non-goals

- No panel/window size or screenshot-recipe geometry change; no filling the 88 px non-drum gap this round.
- No save-format change/`SAVE_VERSION` bump; no shipped MIDI template changes; no per-device migration.
- No drum sequencer redesign beyond the `STEP` rule (wishlist entry stands).
- No changes to other machines' audio/randomisers/LFO/ADSR/mixer/timeline/top strip; no kit format or per-voice
  sends.

## Progress

- [x] Design written and approved (2026-12-29): `docs/superpowers/specs/2026-12-29-ux-tidy-up-design.md`; builder check
  run, questions settled (drum STEP walks on release; drum PATTERN contents explicit; DENSITY dimmed/inert while SWAP
  lit); player rulings recorded above.
- [x] Plan written (2026-12-29), phase 65 overview created, drum step sequencer revisit added to
  `plans/future/wishlist.md`.
- [x] Task 1 — scale catalogue and RANDOM scale picker: `Scale` grew to 16 entries (ten appended after
  `MajorPentatonic`, saved bytes 0..15 pinned, `harmony_members` exhaustive); `RandomBoxLayout::scale_picker` is the
  42-design-px arrow selector (`random-scale-up`/`random-scale-down`/`random-scale-display`) wrapping all 16 scales;
  `PanelState::scale_knob`, `scale_position`/`scale_from_position` and the `snap_to_detent` plumbing removed. Tests in
  `ui/scale.rs`, `tests/random_box_live.rs`, `tests/perform_live.rs`, `tests/performance.rs`, `tests/persist.rs`;
  gates green: `cargo nextest run --workspace` (3091 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`.
- [x] Task 2 — bottom action row, layout bands, PATTERN box actions: `ui::layout` cut to five bands with the 32 px
  `actions` band at `617..649` (no `switches`/`transport`); `ui::bottom_row` owns the seven-action catalogue
  (`BANKS SAVE MIX ROLL STEP LEARN SONG`, stable ids kept, `ROLL` disabled with no click/hover/learn pick when
  `!kind.has_roll()`, `STEP` enabled on drums); `ui::switches`, `ui::row_transport` and `transport::{Cell, cell}` removed
  and `transport_button_disabled` now fits its caption; `ui::pattern_box` gained `copy`/`paste` spares (`spares[0]`/`[1]`,
  clipboard cache/collar/notice moved from `ui/mod.rs`, paste disabled without payload and requests paste with one),
  CHOPPER `reset` at `spares[2]`, `clear`/`reverse` as equal ~77.1-wide 42-high bottom keys and the 42-wide `SHUFFLE`
  strip aligned to the GRID selector's left edge. First failing tests added in `ui/layout.rs` and `ui/pattern_box.rs`
  before the change; tests updated/added across `ui/layout.rs`, `ui/bottom_row.rs`, `ui/pattern_box.rs`,
  `ui/transport.rs`, `tests/panel_layout.rs`, `tests/pattern_box_live.rs`, `tests/transport_live.rs`,
  `tests/clear_live.rs`, `tests/common/mod.rs`, `tests/device_box_live.rs`, `tests/face_groups_live.rs`, `tests/fm_live.rs`,
  `tests/grid_live.rs`, `tests/learn_highlight_live.rs`, `tests/learn_live.rs`, `tests/mixer_live.rs`,
  `tests/performance_complete_live.rs`, `tests/performance_live.rs`, `tests/poly_sampler_live.rs`,
  `tests/random_box_live.rs`, `tests/repeat_random_live.rs`, `tests/save_live.rs`, `tests/shortcuts_live.rs`,
  `tests/songs_live.rs`, `tests/step_mode_live.rs`, `tests/sticky_learn_live.rs`, `tests/timeline_live.rs`.
  Drum boxes, drum PATTERN layout and drum grid bottom land in Task 3 as planned; guide prose/pins/screenshots are
  deferred to Task 7 after the player's layout check. Ruling: the new action band sits under the modal BANKS card's
  footer, so a click on the face's `BANKS` key while the card is open hits the card; the card is modal and closes via its
  own controls or a click elsewhere (tests updated accordingly). Gates green: `cargo nextest run --workspace`
  (3092 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] Task 3 — drum boxes, dial row, filter picker, kit picker, SWAP/RESET keys: `layout::drum_boxes` is the
  112-design-px band at `499..611` (`l.actions.top() - 6*unit`), `section_box::section_in` lays the three boxes in it,
  `RowPerform` draws all three on drums, and `DeviceBoxLayout`/`PatternBoxLayout`/`RandomBoxLayout` have drum arms (kit
  picker + `TR`; full-width `GRID`, no `OCT`, `SHUFFLE`/`CLEAR`/`REVERSE`/`COPY`/`PASTE` on hits; `REPEAT RANDOM`/`BARS`/
  `NOW`/`DENSITY`/`SWAP`/`RESET` with no scale or mode). `DrumKey::ALL` is `[Filter, Hit]` (9 dial cells, no `SHUFFLE`
  in the dial row) and the filter is a 42-design-px wrapping arrow selector (`drum-filter-up`/`drum-filter-down`/
  `drum-filter-display`, well `LP`/`BP`/`HP` + `FLT`, `DrumFilter` learn target, `L`/`B`/`P` keys kept). Grid ends ten
  design px above the drum box band (`489`, ~262.6 px tall, cells > 8 px at 0.65×). `SharedState` gained runtime-only
  `drum_swap: AtomicU64` and `drum_swap_mode: AtomicBool` with identity default and `drum_mapping`/`set_drum_mapping`/
  `reset_drum_swap`/`drum_swap_mode`/`set_drum_swap_mode`; `SWAP` toggles the mode lit without dirtying and `RESET`
  restores identity without dirtying, leaving `SWAP` set. Ruling: clicking drum `NOW` is a no-op this task so it cannot
  fall through to the 303 step randomiser before Task 5 wires `RollFace::Hits`; `SWAP`/`RESET` tips and learn targets,
  hit rolls and the disabled `DENSITY` treatment stay in Task 5. Tests added/updated in `ui/layout.rs`,
  `ui/section_box.rs`, `ui/device_box.rs`, `ui/pattern_box.rs`, `ui/drum_panel.rs`, `src/state.rs`,
  `tests/panel_layout.rs`, `tests/drum_live.rs`, `tests/pattern_box_live.rs`, `tests/device_box_live.rs`,
  `tests/random_box_live.rs`, `tests/repeat_random_live.rs`, `tests/performance_complete_live.rs`, `tests/kits_live.rs`.
  Gates green: `cargo nextest run --workspace` (3100 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`.
- [x] Task 4 — drum SWAP mapping engine, labels and face resolution: `Drum::identity_mapping()` is the catalogue in
  grid order; `DrumMachine` holds a `mapping` defaulting to identity, `hit(trigger)` resolves `mapping[trigger.index()]`
  so the target's sample, voice slot, choke group, tuning and accent play for sequenced steps, `HIT`/audition and GM
  MIDI notes, and `Drums::set_mapping` is published by `renderer::service_drums` from `SharedState::drum_mapping()` once
  per block (no allocation/lock). `SharedState`'s identity pack derives from `Drum::identity_mapping()`; `randomise::shuffled_mapping(seed)`
  is a seeded Fisher-Yates permutation of all 16 voices. `drum_panel::selected_voice(shared)` resolves the selected
  trigger row to its played voice: row labels, dials, filter picker/keys, shift-click mute and `DrumDial`/`DrumFilter`/
  `DrumVoiceMute` MIDI targets read and edit the mapped voice, while `drum_voice`/`DrumVoice` still name the row and
  `HIT`/`DrumHit`/`DrumMachine::audition`/MIDI resolve through the engine mapping; `RESET` restores identity labels,
  dials and mutes. Tests added in `acid-core/tests/drums.rs` (identity, target sample/tuning/choke, audition+MIDI,
  next-block change), `ui/randomise.rs`, `tests/state_live.rs`, `tests/drum_live.rs` (mapped labels/selection, dials/
  filter/mute/HIT/MIDI edits, RESET), `tests/performance_live.rs` and `tests/no_alloc.rs` (mapped render and MIDI paths
  allocate nothing). Gates green: `cargo nextest run --workspace` (3112 passed, 1 skipped), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] Task 5 — drum hit rolls, REPEAT RANDOM/NOW wiring, learn targets and disabled DENSITY:
  `RollFace::Hits` replaces `NoBox` for DRUMS and `ui::randomise::randomised_hits` rolls each step's sixteen hit bits at
  `DENSITY` (1000-tick), keeps accents only on surviving hits, clears accents on cleared hits, keeps the 303 fields and
  out-of-bar steps, and guarantees a plain `KICK` on step 0. `repeat_random::Runner` pumps drums: SWAP off publishes a
  hit roll at the `BARS` cadence and commits on untick; SWAP on reshuffles `shuffled_mapping(seed)` at the cadence with
  no publish/commit and leaves the pattern untouched. `actions::randomise_shared` answers `Option<Pattern>` so a drum
  `NOW` with SWAP on reshuffles the mapping without dirtying or disarming CLEAR; the face `NOW` and the learned `NOW`
  path in `main` share that branch. `RandomBoxControl` appended `Swap` (byte 6, label `SWAP`, toggle) and `SwapReset`
  (byte 7, label `SWAP RESET`, trigger), resolved in `midi/performance` as drum-only and inert off drums, with saved
  target bytes 0..5 pinned, bytes 6/7 round-tripping, unknown bytes clamping to `SwapReset`, and shipped templates
  unchanged. `SWAP`/`RESET` now have learn outlines, picks and hover tips (`drum_swap_tip`/`drum_swap_reset_tip`), and
  the drum `DENSITY` dial draws through `knob::knob_disabled` (dim face/caption, unlit arc, no drag/click/wheel) while
  SWAP is lit, returning when SWAP turns off; learned/CC density writes still reach the stored value. Drum arms added
  to `random_now_tip`/`random_density_tip`/`random_scale_tip`/`repeat_random_tip` and the static RANDOM control tips.
  Ruling: `shift+N` (`dispatch::RepeatRandom`) now toggles REPEAT RANDOM on drums too, matching the face key and its
  tip; `tests/shortcuts_live.rs` updated. Tests added/updated in `ui/randomise.rs`, `tests/perform_live.rs`,
  `tests/repeat_random_live.rs`, `tests/random_box_live.rs`, `tests/performance_live.rs`, `tests/persist.rs`,
  `tests/tips_live.rs`, `tests/shortcuts_live.rs` and `main.rs` (learned NOW). Gates green:
  `cargo nextest run --workspace` (3125 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.
- [x] Task 6 — STEP entry on drums: `PanelState::pending_drum_step: Option<u8>` (transient, carried in `PanelEdit` beside
  `placed`) tracks the GM drum note that last wrote a step; the `DeviceKind::Drums` arm of the waiting-note drain writes
  `Drum::from_midi_note`'s voice through `drum_panel::place_hit` while `editing` (`step_mode` or Shift, card-modal), sets
  the hit with the accent from `midi::message::is_accent`, mirrors the pattern, marks dirty and disarms `CLEAR`, and walks
  the selection with `selection::walk` on the matching note-off while `step_mode` is lit; unknown notes and non-editing
  notes are ignored, a card opening clears the pending note, and the 303 MIDI arm is unchanged (it still walks on note-on).
  Tests: nine drum cases in `tests/step_mode_live.rs` (GM write/walk, soft plain hit, STEP off no write, STEP toggled off
  before release, release without entry, unknown note, mismatched release, card refusal, CLEAR disarm) and
  `tests/drum_live.rs`'s keyboard/note-queue test renamed and reworded for the drum-only keyboard and unknown notes. Gates
  green: `cargo nextest run --workspace` (3134 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Guide/tips prose stays for Task 7.
- [x] Task 7 — guide, pins, screenshots: Step 1 (guide prose and `docs/guide/check.sh` pins/gone guards) done — updated
  `04-the-face`, `05-the-three-cards`, `09-playing`, `10-performance-row`, `11-the-bank`, `12-songs-and-demos`, `14-midi`,
  `15-keyboard`, `18-a-rack-of-devices`, `19-a-devices-card`, `20-reference`, `21-copy-and-paste`, `22-the-drum-machine`,
  `23-pattern-grids`, `24-the-mixer`, `26-the-sampler`, `27-the-poly-sampler`, `28-the-fm-machine`, `29-performance-templates`,
  `30-song-and-timeline`, `35-the-re-player`, `36-the-chopper`, `37-the-ceazy` and `38-the-corgy` for the bottom action row,
  PATTERN copy/paste/clear/reverse/shuffle, the sixteen-scale arrow picker, the drum boxes/kit picker/filter picker/SWAP/
  RESET/hit rolls/STEP entry and the drum SWAP runtime state; `check.sh` updated for the retired rows, filter key, six-scale
  dial and drum-face claims and pins the new facts. Help-card budget ruling: `ui/help.rs` stays unchanged — `HELP_LINE_MAX`
  remains 64 characters and the card still has under one pixel of slack at 0.65× height (phase 60's measurement), so
  SWAP/RESET and the kit picker are documented on the hover tips and in the guide rather than new card lines. Screenshots
  (Step 2) and `img/README.md` row updates are pending the player's layout approval; no `takka-acid` or `Xvfb` was started.
  `./docs/guide/check.sh` green; `cargo nextest run --workspace` (3134 passed, 1 skipped), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`. Step 2 (screenshots and `img/README.md` rows/sessions) done after
  player layout approval and again after the plan-08 bottom-boxes layout: commits `dae19441`, `0c836c0d`, `c4997282`
  (core face/mixer, machine faces, effects band/overlays) and `3a297276`, `d55cba5d` (final layout core/cards and
  machine faces); all fresh-data Xvfb sessions at 2000×1400 with window 1960×1340, pointer parked, exact app/Xvfb PIDs
  killed and `pgrep` confirmed no owned processes; `./docs/guide/check.sh` green after each pass.
- [x] Task 8 — branch review, fixes, PR: fresh read-only strong-tier reviewer on the whole branch diff vs `main`
  returned **OK with notes** — 0 Critical, 4 Important, 7 Minor, all accepted and fixed (no rulings stood).
  Important (all `4ff2ace7`): (1) `15-keyboard` still claimed the retired drum filter underline — rewritten to `H` on
  `HIT` underlined / filter picker tooltip names `l`/`b`/`p`, `check.sh:151` pin replaced plus gone guard; (2)
  `24-the-mixer` lock paragraph tied locks to `S` and `M` after mute's rule inverted — now "same click rule as `S`" plus
  gone guard; (3) `36-the-chopper` alt text described the retired PATTERN layout — updated to COPY/PASTE spares, RESET
  third spare, GRID/OCT, SHUFFLE/CLEAR/REVERSE; (4) `img/README.md` current-state rows still named digital ALGO/ZONE,
  seven-segment LEN, drums OCT, CHOPPER RESET in RANDOM, stale sampler-lfo crop — updated current-state/command text,
  historical session notes kept. Minor fixed in `ab5e7136`/`4ff2ace7`: exhaustive `DeviceKind` match in
  `device_box::draw` (no `matches!`); dead `pub` `BUTTON_HEIGHT`/`control_rect_in`/`raised_face_in` made private and
  unused `kind` params removed; stale comments/test names corrected; `pending_drum_step` cleared on device switch with
  a live test; new tests pin drum mapping reset on rack/song load and `CLEAR` disarm on a swap-off drum `NOW`; both
  `FilterKind` position sites in `midi/performance` use `FilterKind::index()`; plan 01 follow-up bullets checked.
  Post-fix gates: `cargo nextest run --workspace` (3152 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green. Branch pushed and PR opened:
  https://github.com/iansaiccount/takkaacid/pull/114 (ux-tidy-up → main).
- [x] Player layout feedback (2026-12-29): the COPY/PASTE spare-key style was requested throughout the other boxes'
  bottom-left keys, with the keys made a little bigger for the hard-to-read font; tracked in
  [`02-spare-key-style.md`](02-spare-key-style.md); done in `a9fe1338` and `aecf8572`.
- [x] Player layout feedback (2026-12-29, second pass): drop the seven-segment halo font for the normal face font in the
  pattern/tempo readouts and every `ZONE`/`ALGO`/`LEN` display well, and match the drum filter selector's height to the
  voice dials; tracked in [`03-display-font-and-drum-filter.md`](03-display-font-and-drum-filter.md); done in
  `abf76fd1` and `57e7afdb`.
- [x] Player layout feedback (2026-12-29, third pass): larger value-well fonts, `PTN`/`BPM` captions in the pattern and
  tempo wells, and one picker value-ink scheme (accent values, dim neutral `TR`/`OCT` zero and dim captions); tracked in
  [`04-well-font-and-colours.md`](04-well-font-and-colours.md); done in `1c2d269d` and `c01ca9d6`.
- [x] Player layout feedback (2026-12-29, fourth pass): in the mix view, lower the effects/EQ band to an 8 px gap above
  the bottom action row, move the strip bottom to keep the 8 px gap, and grow the fader/meter row with the rows below
  pushed down; tracked in [`05-mixer-layout.md`](05-mixer-layout.md); done in `8f0ce32e`.
- [x] Player layout feedback (2026-12-29, fifth pass): match the mixer strip's bottom lock-key inset to the effects-box
  spare-key inset, enlarge the four send knobs using the freed space, and trim the mixer's bottom gaps a little further
  to make the sends bigger; tracked in [`06-mixer-send-knobs.md`](06-mixer-send-knobs.md); done in `7c206b79`.
- [x] Player layout feedback (2026-12-29, sixth pass): mute click toggles only that strip and Shift+mute isolates it
  (unmutes the other muted strips); solo stays normal-isolate / Shift-adds; tracked in
  [`07-mute-solo-clicks.md`](07-mute-solo-clicks.md); done in `4230b444`.
- [x] Player layout feedback (2026-12-29, seventh pass): keep `DEVICE`/`PATTERN`/`RANDOM` always at the drum band,
  move the keyboard/mini piano roll up above them, keep the boxes visible when the roll editor is expanded, and align
  the large boxes' spare-key bottoms with the bottom-row large keys; tracked in
  [`08-boxes-bottom-and-roll-visible.md`](08-boxes-bottom-and-roll-visible.md); done in `5881d125`, `671e2786` and
  `7453858d`, with the screenshots retaken in `3a297276` and `d55cba5d`.
