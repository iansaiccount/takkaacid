# Effect-style LFO boxes and the RANDOM section — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restyle the shared LFO boxes like effect rows with a real `ON`/`OFF` switch on the right and `SHAPE`/`DEST`
keys on the left under the heading; and move `REPEAT RANDOM`, `BARS`, the random button (renamed `NOW`), `DENSITY` and
the scale/`AMOUNT` dial into a bordered `RANDOM` section in the performance band, one LFO-box wide and two LFO-box high
(312 × 112 design px), with the performance band 112 px tall and the knob band 164 px so everything aligns.

**Architecture:** `acid-core::lfo::Setting`/`Lfo` and `SharedState::LfoParams` gain an `on: bool` (default true; off
outputs zero modulation while phase advances; saved as `SavedLfo.on` in `SAVE_VERSION = 53`). `layout.rs` band
geometry changes (`KNOB_BAND_HEIGHT 164`, `PERFORM_BAND_HEIGHT 112`, top row 44, shared row 62); `Perform` shrinks to
the five left-cluster controls; a new `ui::random_box` module owns the 312 × 112 bordered box and its five controls and
draws `NOW`/`DENSITY`/scale or `AMOUNT`; `layout::knob_rows` maps LFO Shape/Dest to `boxed::rects.extras[0..1]` and the
new ON/OFF key to `boxed::rects.key`, drawn by `row_lfo`; `LfoControl::On` is appended if the player rules learnable.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui live-panel tests, mdBook guide and screenshot recipe.

**Spec:** `docs/superpowers/specs/2026-12-27-lfo-and-random-sections-design.md`

## Global Constraints

- No change to LFO modulation maths, randomisation results, `REPEAT RANDOM`/`BARS`/`DENSITY`/`SCALE`/`AMOUNT`
  behaviour, `Shift+R`/`Shift+N` shortcuts, mixer effect rows, Juno's own LFO/VCF boxes, or the transport/switch rows.
  `NOW` is the old `RANDOM` action with the new face caption. CHOPPER `RESET` stays outside the RANDOM box, left of it.
- LFO on/off: `Setting.on` default true; while off, `Lfo::tick`/`tick_with_rate_offset` still advance phase but return
  `0.0`, `value()` returns `0.0`, `retrigger()` leaves value `0.0`; turning on resumes at the current phase. Existing
  sessions open LFOs on.
- Save is a contract: `SavedLfo.on: bool` appended after `retrigger` with serde default true; bump `SAVE_VERSION`
  `52 → 53`; keep existing field names/order/meanings; v52 opens ON; v53 round-trips; update pinned field order.
- Layout: design bands top 78..134, knobs 146..310 (164), perform 322..434 (112: top 44 + gap 6 + shared 62), steps
  444..524, switches 536..590, transport 600..644; `KNOB_BAND_HEIGHT = 164`, `PERFORM_BAND_HEIGHT = 112`,
  `PERFORM_TOP_ROW_HEIGHT = 44`, `PERFORM_ROW_HEIGHT = 62`; tone dials keep derived sizes; LFO/ADSR boxes fill their
  56 px row. The RANDOM box is right-aligned in the performance band, width `boxed::column_width` (312 design), height
  `2 * boxed::BOX_HEIGHT` (112), border `boxed::outline`, title `RANDOM` top-left; top row `REPEAT RANDOM` + `BARS`;
  bottom row `NOW` + `DENSITY` + scale (CHOPPER `AMOUNT`); three equal bottom cells; fitted ASCII text only.
- Tags/catalogues: `Perform` is the five left-cluster controls; `random_box` owns the box cells/drawing; `LfoControl`
  keeps existing saved-target control indices 0..4 and appends `On` at index 5 only if the player rules learnable;
  no `_` arm, no `==` on catalogue enums, no dead `pub fn`; stable egui ids for existing controls (renaming a drag id
  is a behaviour change).
- **Open player ruling before coding the LFO ON/OFF key:** ask whether it is MIDI-learnable (proposed: yes, appended
  `LfoControl::On` after `Retrig`, target kind Toggle, shipped templates unchanged) or face-only like `QUALITY`. Record
  the ruling in Progress; Task 3 implements the chosen branch.
- Guide: update every affected page, `docs/guide/check.sh` pins/gone guards, and retake affected screenshots with
  `img/README.md` session/rows; check `help.rs` 64-char line budget and record whether help-card changes. Kill any
  `takka-acid`/our `Xvfb`.
- Gates from `rust/` after every Rust task: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets --
  -D warnings`, `cargo fmt --check`; docs task runs `./docs/guide/check.sh`.
- Never push to `main`: branch `phase-60-lfo-random-sections`, PR at the end with a fresh read-only reviewer.

## Rulings recorded for this phase

1. LFO boxes use `boxed::rects` effect geometry: `SHAPE` and `DEST` keys in `extras[0]`/`extras[1]` under the heading,
   `RATE`/`DEPTH`/`RETRIG` in `knobs[0..2]`, `ON`/`OFF` key in `key` on the right; ON lit when on, OFF dark; default ON.
2. LFO off = zero modulation with free-running phase; persisted as `SavedLfo.on` (default true), v53.
3. RANDOM box: 312 × 112 design (one LFO box wide, two LFO boxes high), bordered like effect boxes, title `RANDOM`,
   top row `REPEAT RANDOM` + `BARS`, bottom row `NOW` + `DENSITY` + scale (`AMOUNT` on CHOPPER); `RANDOM` button face
   caption changes to `NOW`; box appears on every non-drum face; CHOPPER `RESET` stays outside/left of it.
4. Band reflow: knob band 164, performance band 112 (44/6/62); steps/switches/transport unchanged; tone dials keep size.
5. LFO ON/OFF learnability: **player ruled learnable (A)** — append `LfoControl::On` after `Retrig` at index 5, target
   kind Toggle, shipped mapping templates unchanged, saved-target indices 0..4 keep their meaning; face-only (`QUALITY`
   style) rejected.

## Review Focus

1. **LFO off/on audio semantics:** while off, modulation is exactly zero for both LFOs on sampler/FM/TX81Z/RE-PLAYER and
   CHOPPER (including LFO 1 → LFO 2 rate routing and pan), phase still advances, turning on resumes without a jump;
   existing depth/shape/dest behaviour unchanged.
2. **Saved LFO state:** v52 documents open LFOs ON; v53 round-trips `on` after `retrigger`; `SavedLfo::default` matches
   `Setting::default`; no other saved fields/order change; `SAVE_VERSION = 53` pins updated.
3. **RANDOM box geometry & interactions:** box is exactly one LFO-box wide and two LFO-box high at all scales, fits the
   performance band, border/title inside; top `REPEAT RANDOM`/`BARS` and bottom `NOW`/`DENSITY`/scale (CHOPPER `AMOUNT`)
   clickable/learnable as before; `NOW` randomises with the same result as old `RANDOM`; no box on DRUMS; `Reset` on
   CHOPPER outside; no overlap with left cluster, headings, or STRETCH/QUALITY/REPITCH keys at 700×400/0.65×/1.0×/1.6×.
4. **LFO box geometry & ON/OFF key:** Shape/Dest fit in the left extras, Rate/Depth/Retrig in middle, ON/OFF key right;
   all faces using `row_lfo` (SAMPLER/POLYSAMPLER/RE-PLAYER/CHOPPER/FM/TX81Z) paint and click it; Juno's own LFO box
   untouched; click toggles state+dirty; learnability behaves per player ruling; no dead `pub` APIs.
5. **Docs/screenshots/help:** guide names `NOW`, the RANDOM box rows, LFO ON/OFF + left/right layout, v53 old sessions
   ON, learnability ruling, Juno/DRUMS exceptions; pins/gone guards green; affected screenshots retaken and recorded;
   help-card decision recorded.

## Files and Interfaces

- Modify `rust/crates/acid-core/src/lfo.rs` — `Setting.on: bool` default true; `Lfo.on`; `Setting::apply_to`; `Lfo::set`
  (adds on flag); off returns 0 from tick/value/retrigger while phase advances; update all `Setting { ... }` literals.
- Modify `rust/crates/acid-app/src/state.rs` — `LfoParams.on: AtomicBool`; `get`/`set` include it; add
  `lfo_on(index) -> bool` and `set_lfo_on(index, bool)` (used by face/learn/save); `set_lfo` writes it.
- Modify `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 53`, `SavedLfo.on` appended after `retrigger` serde
  default true, `From<Setting>`/`From<&SavedLfo>`, migration comment.
- Modify `rust/crates/acid-app/src/ui/layout.rs` — `BANDS_PX`, `KNOB_BAND_HEIGHT 164`, `PERFORM_BAND_HEIGHT 112`,
  `PERFORM_TOP_ROW_HEIGHT 44`, `PERFORM_COUNT/LEFT` (five left controls, no right cluster); `patch_cell` between left
  cluster and RANDOM box; `knob_rows` LFO cells (`Shape -> extras[0]`, `Dest -> extras[1]`, `Rate/Depth/Retrig ->
  knobs[0..2]`, ON key -> `key`); `lfo` rows fill 56 px.
- Create `rust/crates/acid-app/src/ui/random_box.rs` — box/cell geometry and drawing:
  ```rust
  pub struct RandomBoxLayout { pub outer: Rect, pub heading: Rect, pub repeat_random: Rect, pub bars: Rect,
      pub now: Rect, pub density: Rect, pub scale: Rect }
  pub fn layout(l: &layout::PanelLayout, kind: DeviceKind) -> RandomBoxLayout;
  pub(super) fn draw(state: &mut PanelState, shared: &SharedState, ui: &mut Ui, l: &layout::PanelLayout,
      s: f32, p: &theme::Palette);
  ```
  (right-aligned in performance band, width `boxed::column_width`, height `2.0*boxed::BOX_HEIGHT`; draws border,
  `RANDOM` heading, `REPEAT RANDOM` key, `BARS` stepper, `NOW` key, `DENSITY` dial, scale/`AMOUNT` dial; publishes
  density/scale; keeps existing egui ids `repeat-random`, `choose...`, `randomise`, `density`, `scale`, `chopper-amount`
  and chopper `repeat-random`/learn ids).
- Modify `rust/crates/acid-app/src/ui/perform.rs`, `row_perform.rs` — `Perform` only left cluster; `row_perform::draw`
  draws left cluster + calls `random_box::draw`; remove right-cluster drawing/publishing.
- Refactor `rust/crates/acid-app/src/ui/row_repeat_random.rs` — move RANDOM-box cells to `random_box`; keep upper-row
  `stretch_cell`/`quality_cell`/`reset_cell` helpers (or move to a focused upper-row helper) with `reset_cell` placed
  immediately left of the RANDOM box; update callers (`chopper_panel`, `sample_stretch`, `panel_layout`, tests).
- Modify `rust/crates/acid-app/src/ui/row_lfo.rs`, `ui/tips.rs`, `lfo_control.rs`, `midi/performance.rs` — effect-style
  LFO draw, ON/OFF key, `SamplerLfoOn` tip, `LfoControl::On` (if learnable) appended after Retrig, exhaustive arms,
  `tips::Control::Randomise` title `NOW` and Density/Scale/RepeatRandom/ChopperAmount wording; `perform` shortcut text.
- Modify `rust/crates/acid-app/src/ui/{chopper_panel,replayer_panel,sampler_panel,fm_panel,tx81z_panel}.rs` only where
  their upper-row key cells/callers move; Juno panel untouched except band reflow.
- Tests: `rust/crates/acid-core/src/lfo.rs` unit tests; `rust/crates/acid-app/tests/persist.rs`, `panel_layout.rs`,
  `perform_live.rs`, `face_groups_live.rs`, `repeat_random_live.rs`, `chopper_live.rs`, `sampler_live.rs`,
  `poly_sampler_live.rs`, `replayer_live.rs`, `fm_live.rs`, `juno_live.rs`, `tx81z_live.rs`, `drum_live.rs`,
  `learn_live.rs`, `performance.rs`, `no_alloc.rs`; `layout.rs`/`perform.rs` unit tests.
- Docs: `docs/guide/src/{04-the-face,10-performance-row,20-reference,26-the-sampler,27-the-poly-sampler,
  28-the-fm-machine,31-the-juno-106,32-the-tx81z,35-the-re-player,36-the-chopper}.md` and any other page naming old
  RANDOM placement; `docs/guide/check.sh`; screenshots `first-sound.png`, `sampler-face.png`, `poly-face.png`,
  `re-player-face.png`, `chopper-face.png`, `fm-face.png`, `juno-face.png`, `tx81z-face.png`, `drum-face.png`,
  `sampler-lfo.png`, `running.png` (and `help-card.png` only if help lines move) with `img/README.md`.

---

### Task 1: LFO on/off state, engine semantics and save v53

**Files:**
- Modify: `rust/crates/acid-core/src/lfo.rs` (and every `Setting { ... }` literal in core/app/tests)
- Modify: `rust/crates/acid-app/src/state.rs`, `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-core/src/lfo.rs` unit tests, `rust/crates/acid-app/tests/persist.rs`, state tests

**Interfaces:**
- Consumes: existing `Setting`/`Lfo`/`LfoParams`/`SavedLfo`.
- Produces: `Setting.on: bool` (default true); `Lfo::set(rate, shape, dest, depth, on)` (or `set_on`), `Lfo`
  off-returns-zero semantics; `SharedState::lfo_on(index) -> bool`/`set_lfo_on(index, bool)`; `SavedLfo.on` with
  `SAVE_VERSION = 53`.

- [ ] **Step 1: Write failing tests**:
  - `lfo.rs`: `setting_default_is_on`; `an_off_lfo_outputs_zero_while_its_phase_advances` (`Lfo::set(... on=false)`:
    `tick`/`tick_with_rate_offset` return 0, `value()==0`, phase moves, `retrigger` value 0; turning on resumes with
    non-zero oscillating value and no phase reset); `apply_to_carries_on`; existing rate/retrigger/offset tests updated
    for the new flag.
  - `state`: default LFOs on; `set_lfo_on(0,false)` makes `lfo(0).on` false, `lfo_on(0)` false; `set_lfo` round-trips
    `on`.
  - `persist.rs`: `a_v52_document_opens_with_lfos_on` — save a rack with LFO off then remove `"on"` from each LFO
    object and load; version `SAVE_VERSION` (53), LFO `on` true and rebuilt `lfo_on` true; `the_v53_lfos_round_trip_on`
    — off survives save/load for sampler/chopper/replayer; JSON field order `"retrigger"` before `"on"`; version pins
    old→new (use `SAVE_VERSION` in messages), `SavedLfo::default() == Setting::default().into()`; existing v50/52 field
    order tests still green.
- [ ] **Step 2: Run and confirm failure**.
- [ ] **Step 3: Implement.** Add `on: bool` to `Setting` (`Default` true), `Lfo` `on` field, update `Lfo::set` and
  `Setting::apply_to`; in `tick_with_rate_offset` keep advancing phase and `self.value` store raw phase value? Store
  returned value 0 when off and make `value()` return `if on { stored } else { 0.0 }`; `retrigger` sets stored value
  to shape phase-0 or 0 if off. Update every `Setting { ... }` literal across the workspace. Add `LfoParams.on`
  `AtomicBool` default true, include in `get`/`set`, add `SharedState::lfo_on`/`set_lfo_on`. `persist.rs`: bump
  `SAVE_VERSION` to 53 with migration comment, append `SavedLfo.on` after `retrigger` serde default true, conversions.
- [ ] **Step 4: Run gates** from `rust/`: nextest, clippy `-D warnings`, fmt check.
- [ ] **Step 5: Commit** (`Add LFO on/off state and save v53`).

---

### Task 2: Band reflow, the RANDOM box and the NOW rename

**Files:**
- Modify: `rust/crates/acid-app/src/ui/{layout.rs, perform.rs, row_perform.rs, row_repeat_random.rs, tips.rs,
  chopper_panel.rs, sample_stretch.rs}`, `sample_stretch.rs` callers, tests
- Create: `rust/crates/acid-app/src/ui/random_box.rs`
- Test: `rust/crates/acid-app/tests/{panel_layout.rs, perform_live.rs, face_groups_live.rs, repeat_random_live.rs,
  chopper_live.rs, sampler_live.rs, poly_sampler_live.rs, replayer_live.rs, fm_live.rs, juno_live.rs, tx81z_live.rs,
  drum_live.rs, learn_live.rs}` and `layout.rs`/`perform.rs` unit tests

**Interfaces:**
- Consumes: current `Perform`/`row_perform`/`row_repeat_random`/`panel_layout`/`chopper_panel`/`sample_stretch`.
- Produces: band sizes 164/112/44/62; five-control `Perform`; `random_box::{layout, draw}` and box/cell accessors;
  `NOW` caption/tips; old `RANDOM` action unchanged; `RESET` cell left of box on CHOPPER.

- [ ] **Step 1: Write/update failing tests**:
  - `layout.rs` unit tests: band heights/positions (knobs 164 at 146..310, perform 112 at 322..434, top row 44, shared
    row 62, steps unchanged), `perform_cells` has 5 left cells, `patch_cell` sits between left cluster and RANDOM box,
    RANDOM box is 312×112 at design and flush with the band's right wall (left edge 652 in the 948 px content area);
    `knob_rows` LFO cells mapping (via Task 3 geometry or now).
  - `random_box`/live tests: `the_random_box_is_one_lfo_box_wide_and_two_tall` for every non-drum face (width equals
    `rows.lfo[0].area.width()` / `boxed::column_width`, height equals `2*boxed::BOX_HEIGHT`); border painted at outer
    rect; title `RANDOM` inside top-left; top row contains `REPEAT RANDOM` and `BARS`, bottom row contains `NOW`,
    `DENSITY` and scale (CHOPPER `AMOUNT`), all clear; `DRUMS` paints no `RANDOM` box or `NOW`.
  - Interactions: clicking `NOW` on sampler/acid/chopper randomises pattern same as old RANDOM; `REPEAT RANDOM` toggles
    and `BARS` steps from their new cells; chopper `REPEAT RANDOM` learns from its box cell; `DENSITY`/scale dial still
    write/emit; CHOPPER `AMOUNT` still learns; CHOPPER `RESET` remains outside left of box and resets pattern; layout
    fit at 700×400/0.65×/1.0×/1.6× (box inside performance band, clear of left cluster/patch headings/STRETCH/QUALITY/
    REPLAYER keys/RESET); tips/legends updated (`NOW` face caption, no old `RANDOM` button caption; `RANDOM` title
    still painted).
  - Update old tests referencing `Perform::{Randomise,Density,Scale}`, `row_repeat_random` cells, band numbers, and
    `RANDOM` button clicks to the new geometry/`NOW`.
- [ ] **Step 2: Run and confirm failure**.
- [ ] **Step 3: Implement.** Change `BANDS_PX`/constants in `layout.rs`; shrink `Perform` to `OctaveDown, OctaveReadout,
  OctaveUp, Clear, Shuffle` (`LEFT`/`ALL`, no `RIGHT`), `perform_cells` only left cluster, `patch_cell` uses left end
  and RANDOM box left. Create `ui/random_box.rs` with box geometry/drawing as in Files and Interfaces: border
  `boxed::outline`, heading `RANDOM`, top row repeat/bars, bottom row three equal cells `NOW`/`DENSITY`/scale or
  `AMOUNT`; draw keys with existing `controls::switch_key`/`perform_knob`/`draw_chopper_amount` logic and ids; move
  `repeat_random`/`bars`/`randomise`/`density`/scale/chopper-amount drawing and density/scale publishing out of
  `row_perform.rs`; `row_perform.rs` draws only left cluster then `random_box::draw`. Refactor `row_repeat_random.rs`:
  move box cells to `random_box`, keep upper-row helpers (`stretch_cell`, `quality_cell`, `reset_cell` placed at
  `box.left() - gap - RESET_WIDTH`); update callers. `tips.rs`: `Randomise` title `NOW` and text "generate a random
  pattern now"; `Density`/`Scale`/`RepeatRandom`/`ChopperAmount` refer to `NOW` where the old button was named; tests.
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Add the RANDOM box and rename RANDOM to NOW`).

---

### Task 3: Effect-style LFO boxes with the ON/OFF key

**Files:**
- Modify: `rust/crates/acid-app/src/{ui/layout.rs, ui/row_lfo.rs, ui/tips.rs, lfo_control.rs, midi/performance.rs,
  ui/sampler_panel.rs, ui/fm_panel.rs, ui/tx81z_panel.rs, persist.rs if needed}`
- Test: `rust/crates/acid-app/tests/{sampler_live.rs, poly_sampler_live.rs, replayer_live.rs, chopper_live.rs,
  fm_live.rs, tx81z_live.rs, juno_live.rs, face_groups_live.rs, performance_complete_live.rs, learn_live.rs,
  performance.rs, panel_layout.rs}`, unit tests in `ui/tips.rs`/`lfo_control.rs`

**Interfaces:**
- Consumes: `SharedState::lfo_on`/`set_lfo_on` from Task 1; band/LFO box geometry from Task 2.
- Produces: `knob_rows` LFO cells Shape→extras[0], Dest→extras[1], Rate/Depth/Retrig→knobs, On→key; `row_lfo::draw`
  effect-style keys + ON/OFF key; `SamplerLfoOn` tip; if learnable, `LfoControl::On` appended at index 5 with
  `PerformanceTarget::Lfo` arms and saved-target index 5.

- [ ] **Step 0: Ask the player the open ruling** (LFO ON/OFF MIDI-learnable or face-only; proposed learnable with
  `LfoControl::On` appended after Retrig, templates unchanged). Record ruling in Progress before coding the key.
- [ ] **Step 1: Write failing tests**:
  - LFO box layout: `lfo_cell`/`knob_rows` tests verify Shape/Dest are the two left extras (`box_rects.extras[0..2]`),
    Rate/Depth/Retrig are `knobs[0..2]`, ON/OFF is `box_rects.key`; all cells inside the 56 px box; boxes no longer
    use `keys[0]/keys[1]`; fit at 0.65×/1.0×/1.6×; face_groups border/title tests updated.
  - Face/live tests on every face drawing `row_lfo` (`Sampler`, `PolySampler`, `RePlayer`, `Chopper`, `Fm`, `Tx81z`):
    at launch ON key paints `ON` lit (shared LFOs on), clicking its centre sets `shared.lfo_on(lfo)==false`, paints
    `OFF` dark and marks dirty; clicking again back ON; tooltip title `LFO ON` / description; Shape/Dest clicks in new
    left cells still cycle catalogue and existing learn targets pick/listen; dials still work; `Juno` unchanged (no
    shared LFO ON/OFF painted); `DRUMS`/`Acid` no LFO boxes.
  - Sound/state: core/app test with sampler `lfo depth >0`, destination pitch/cutoff: with LFO off, rendered audio has
    no modulation (steady pitch/level vs modulating control); toggling on restores modulation; LFO 1 → LFO 2 rate
    routing yields no offset while LFO1 off.
  - Learnability per ruling: if learnable, `LfoControl::On` label/tip/target listed, `TargetKind::Toggle`, CC toggles
    `shared.lfo_on`, saved-target bytes pinned 0..4 unchanged + On=5, every exhaustive `performance.rs` match updated,
    shipped templates unchanged; if face-only, `ChopperQuality`-style no learn outline/pick/click ignored while
    choosing, `LfoControl::ALL` remains 5 and saved-target bytes unchanged; record ruling and tests accordingly.
  - Tips: `SamplerLfoOn` (or chosen tip) ASCII/title distinct, says on/off and phase/disables modulation; existing
    `Lfo` tips still describe Shape/Dest.
- [ ] **Step 2: Run and confirm failure**.
- [ ] **Step 3: Implement.** `layout::knob_rows` maps LFO cells to extras/dials/key; `row_lfo` draws outline/title,
  Shape/Dest keys as `boxed::paint_key` in extras with existing cycle/learn/tip/click code, Rate/Depth/Retrig dials,
  ON/OFF key in `box_rects.key` (effect-like `paint_key` ON lit/OFF dark; click toggles `shared.set_lfo_on(lfo,!on)` +
  dirty; if learnable draw learn outline/pick/target and add `LfoControl::On` appended after Retrig with `label`,
  `is_dial=false`, tip, and all exhaustive `performance.rs` arms/read/apply/label; else face-only `target: None`, click
  ignored while learning). Update `lfo_cell` helper and tests; add tip(s) and update docs comments; leave Juno box alone.
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Make the LFO boxes effect-style with an ON/OFF switch`).

---

### Task 4: The guide, pinned facts, screenshots and help-card decision

**Files:**
- Modify: guide pages `04-the-face.md`, `10-performance-row.md`, `20-reference.md`, `26-the-sampler.md`,
  `27-the-poly-sampler.md`, `28-the-fm-machine.md`, `31-the-juno-106.md`, `32-the-tx81z.md`, `35-the-re-player.md`,
  `36-the-chopper.md` (and any other page naming the old RANDOM/LFO placement), `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, rust/crates/acid-app/src/ui/help.rs if lines fit.
- Retake: `first-sound.png`, `sampler-face.png`, `poly-face.png`, `re-player-face.png`, `chopper-face.png`,
  `fm-face.png`, `juno-face.png`, `tx81z-face.png`, `drum-face.png`, `sampler-lfo.png`, `running.png` (and
  `help-card.png` only if help lines change).
- Test: `./docs/guide/check.sh` pins/gone guards.

**Interfaces:**
- Consumes: Tasks 1–3 face/state/save behaviour; design wording; player's learnability ruling.
- Produces: updated guide pages, pins, retaken screenshots and `img/README.md` rows/session, README/help decision.

- [ ] **Step 1: Edit the guide.** Document effect-style LFO boxes (title left; `SHAPE` and `DEST` keys under heading on
  the left; `RATE`/`DEPTH`/`RETRIG` middle; `ON`/`OFF` switch right, lit ON at launch, off zero modulation with phase
  kept running; saved, old sessions ON; learnability per ruling; Juno's own LFO box unchanged). Document the bordered
  `RANDOM` section (one LFO-box wide × two high; title `RANDOM`; top row `REPEAT RANDOM` + `BARS`; bottom row **`NOW`**
  (the old `RANDOM` button, generates now; `Shift+R` unchanged), `DENSITY`, scale (`AMOUNT` on CHOPPER); no section on
  DRUMS; CHOPPER `RESET` stays just left of it; per-face LFO/performance pages and reference gesture/learn lists
  updated). Update `docs/guide/check.sh` pins/gone guards for `NOW`, RANDOM box, LFO ON/OFF, left Shape/Dest, old queue
  placement gone; run `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 2: Help card decision.** Check `ui/help.rs` line budgets (64 chars); add `NOW`/LFO on/off wording only if
  lines fit; record decision in Progress; retake `help-card.png` only if changed.
- [ ] **Step 3: Retake screenshots.** Follow `img/README.md` recipe: fresh `Xvfb` display verified >= 2000×1400,
  fresh data dir, `WINIT_X11_SCALE_FACTOR=2`, verify window 1960×1340, capture each affected face/first-run state with
  the new LFO boxes and RANDOM box visible; add a phase-60 picture-session line and update rows in `img/README.md`; kill
  exact app/Xvfb PIDs and verify `pgrep -x takka-acid` and `pgrep -a Xvfb` show none of yours.
- [ ] **Step 4: Run `./docs/guide/check.sh`** (`guide: ok`).
- [ ] **Step 5: Commit** docs/images/plan progress (`Document the effect-style LFO boxes and RANDOM section`).

---

### Task 5: Branch review, fixes and pull request

**Files:**
- Modify any file findings require; update `## Progress`.

**Interfaces:**
- Consumes: whole `origin/main...HEAD` diff, plan, design, `AGENTS.md`.

- [ ] **Step 1: Fresh read-only reviewer** (strong tier) on saved branch diff artifact + plan/design/AGENTS. Report
  only; checks scope, conventions (catalogues/no `_`/no `==`, no dead `pub`, audio path, save contract v53, layout
  scales, stable ids, guide pins/learnability ruling), untested gaps.
- [ ] **Step 2: Act on findings**, re-run cargo gates + `./docs/guide/check.sh`, record dispositions in Progress;
  re-dispatch if review invalid.
- [ ] **Step 3: Round-2 review** if fixes non-trivial; confirm no Critical/Important.
- [ ] **Step 4: Push `phase-60-lfo-random-sections` and open PR against `main`**; record PR link; verify no processes
  left.

---

## Progress

- **Planning** — done: design written on branch `phase-60-lfo-random-sections` from `main`; player clarified RANDOM
  box height = 2 × LFO panel height (112 design px). Player ruled (before Task 3): LFO ON/OFF is MIDI-learnable (A) —
  `LfoControl::On` appended after `Retrig` at index 5, Toggle, templates unchanged. Face-only (B) rejected.
- **Task 1 (LFO on/off + save v53)** — done: added `Setting.on` (default true) and `Lfo.on`; while off, `tick`/`tick_with_rate_offset` advance the phase and return 0.0, `value()` returns 0.0, `retrigger()` reports 0.0, and turning on resumes at the current phase without a reset; `Lfo::set` now takes the flag and `Setting::apply_to` carries it; every `Setting`/`SavedLfo` literal updated. `SharedState::LfoParams.on: AtomicBool` (default true, included in `get`/`set`), plus `SharedState::lfo_on(index)`/`set_lfo_on(index, bool)`. `persist.rs`: `SAVE_VERSION = 53` with migration comment (`SavedLfo::on` appended after `retrigger`, serde default true), conversions updated. Tests added: `setting_default_is_on`, `an_off_lfo_outputs_zero_while_its_phase_advances`, `apply_to_carries_on` (lfo.rs); `lfos_start_on_and_round_trip_their_switch` (state.rs); `a_v52_document_opens_with_lfos_on`, `the_v53_lfos_round_trip_on`, `saved_lfo_default_matches_setting_default` (persist.rs); version pins moved to 53. Gates: `cargo nextest run --workspace` (2831 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` green. Commit `897f8d6`.
- **Task 2 (Band reflow + RANDOM box + NOW)** — done: `layout.rs` bands now top 78..134, knobs 146..310 (164 = 102 tone + 6 gap + 56 boxes), perform 322..434 (112 = 44 upper + 6 gap + 62 shared), steps 444..524, switches 536..590, transport 600..644, with derived `PERFORM_BAND_HEIGHT`/`PERFORM_TOP_ROW_HEIGHT`; `Perform` shrinks to the five left-cluster controls (`ALL == LEFT`, no `RIGHT`/`in_the_left_cluster`), `perform_cells` is the left cluster alone and `patch_cell` sits between its end and the RANDOM box. New `ui::random_box` owns the 312×112 right-aligned bordered section (`RandomBoxLayout`, `layout`, `bars_layout`, `draw`): title `RANDOM`, top row `REPEAT RANDOM`+`BARS`, bottom row three equal cells `NOW`+`DENSITY`+scale (`AMOUNT` on CHOPPER), keeping ids `repeat-random`, `repeat-random-bars-*`, `randomise`, `density`, `scale`, `chopper-amount`, chopper repeat/learn ids; density/scale publishing moved there, `row_perform` draws only the left cluster + box, and CHOPPER `RESET` is drawn immediately left of the box in the upper row. `row_repeat_random` keeps `stretch_cell`/`quality_cell`/`reset_cell`; `tips::Randomise` is `NOW` ("Generate a random pattern now") and DENSITY/SCALE/REPEAT RANDOM/AMOUNT refer to NOW/RANDOM box. Tests: new `tests/random_box_live.rs` (geometry/border/title/bottom cells on every non-drum face, DRUMS none, fit at 700×400/0.65×/1.0×/1.6×, NOW reroll), layout/perform unit tests (band positions/heights, five cells, patch gap, box width/height/left 652, cell mapping), updated `panel_layout`, `perform_live`, `face_groups_live`, `repeat_random_live`, `chopper_live`, `sampler_live`, `poly_sampler_live`, `replayer_live`, `fm_live`, `juno_live`, `tx81z_live`, `drum_live`, `learn_live`, `shortcuts_live`, `tips_live`, `clear_live`, plus drum band-derived dials test; tips unit test pins NOW. Gates: `cargo nextest run --workspace` (2839 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit `9c8ae5d`. Guide/screenshots remain Task 4.
- **Task 3 (Effect-style LFO boxes + ON/OFF key)** — done: LFO boxes now use the `boxed::rects` effect geometry — `SHAPE`/`DEST` in `extras[0]/extras[1]` on the left, `RATE`/`DEPTH`/`RETRIG` in `knobs[0..2]`, and the ON/OFF key in `boxed::rects.key` (ON lit, OFF dark) on the right; `row_lfo` draws/cycles the keys, toggles `shared.set_lfo_on` and marks dirty, and keeps learn outlines/picks/tips; Juno's own LFO/VCF boxes and the DRUMS/ACID faces are untouched. Player ruling A implemented: `LfoControl::On` appended after `Retrig` at index 5 (`label` ON, `is_dial` false, `SamplerLfoOn` tip `LFO ON`), `TargetKind::Toggle`; every exhaustive `performance.rs` match updated (kind/takes_pickup/selector_len/target_current/apply_dial/apply_button/selector paths); saved-target bytes 0..4 pinned unchanged with On=5; shipped templates unchanged. Tests: layout mapping and 0.65×/1.0×/1.6× box-fit unit tests; `face_groups_live` ON/OFF paint/toggle/dirty/tooltip/fit across Sampler/PolySampler/RePlayer/Chopper/Fm/Tx81z plus Juno/DRUMS/Acid exceptions; `sampler_live` layout and retrigger/destination fit; core `sampler.rs` off-zero/toggle-on pitch and cutoff audio plus LFO 1 → LFO 2 rate offset while LFO 1 is off; `performance_complete_live` ON learn outline/pick/listen and CC toggle; `performance.rs` saved-byte pin/round-trip/toggle and no-shipped-template-binds-LFO check; `lfo_control`/`tips` unit tests. Gates: `cargo nextest run --workspace` (2850 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` green. Commit `62fa8ae`.
- **Task 4 (Guide, pins, screenshots, help)** — done: updated the guide pages (`04-the-face`, `10-performance-row`, `14-midi`, `15-keyboard`, `17-trouble`, `18-a-rack-of-devices`, `20-reference`, `22-the-drum-machine`, `23-pattern-grids`, `24-the-mixer`, `26-the-sampler`, `27-the-poly-sampler`, `28-the-fm-machine`, `29-performance-templates`, `31-the-juno-106`, `32-the-tx81z`, `35-the-re-player`, `36-the-chopper`) for the effect-style LFO boxes (title left, `SHAPE`/`DEST` keys left under the heading, `RATE`/`DEPTH`/`RETRIG` middle, `ON`/`OFF` switch right, lit `ON` at launch, off = zero modulation with phase kept running, saved and old sessions opening `ON`, learnable as `LfoControl::On` at saved-target index 5 with shipped templates unchanged, Juno's own LFO box and DRUMS exceptions) and the bordered 312 × 112 `RANDOM` box (title `RANDOM`; top row `REPEAT RANDOM` + `BARS`; bottom row `NOW` (the old `RANDOM` button; `Shift+R` unchanged), `DENSITY` and scale/`AMOUNT`; no box on DRUMS; CHOPPER `RESET` immediately left of it), plus the reflowed band heights (164/112/44/62, 356 px mixer span, 75 px drum dial band) and corrected learn lists. `docs/guide/check.sh`: added a Phase 60 pins/gone block (`RANDOM` box, `NOW`, left Shape/Dest, `ON`/`OFF`, saved-target index 5, no shipped template mapping it, old `RANDOM` under `REPEAT RANDOM`, right-cluster, right-stacked-LFO-keys, old 98/30 px band and five-LFO-controls wording gone); updated the stale Phase 40/47/54 pins. Help-card decision: unchanged — adding the LFO/RANDOM wording as new NOTES lines needs 454.9 px at 0.65× against 430.3 px of card height (under 1 px slack existed), so `help.rs` is untouched and `help-card.png` was not retaken. Screenshots retaken (`first-sound`, `running`, `sampler-face`, `sampler-lfo`, `poly-face`, `re-player-face`, `chopper-face`, `fm-face`, `juno-face`, `tx81z-face`, `drum-face`) on fresh `Xvfb :261–:269` at 2000×1400 / window 1960×1340 with fresh `/tmp/takka-guide-60-*` data dirs (`sampler-lfo` crop `1908x128+26+502 +repage`); `img/README.md` has the phase-60 picture-session line and updated rows; app/Xvfb killed by exact PID and `pgrep` confirmed none of ours remained. `./docs/guide/check.sh` → `guide: ok`. Docs-only change (no Rust diff), so cargo gates were not rerun. Commit `68833ce` (docs/images), plus this Progress record.
- **Task 5 (Review, fixes, PR)** — done: initial review findings applied (see Post-Task-4 line above); the face/screenshots were retaken after the plan 02 layout and player check, and the branch was reviewed again and opened as PR #109 (https://github.com/iansaiccount/takkaacid/pull/109) — tracked in `02-pattern-and-device-boxes.md` Tasks 4–5.
- **Post-Task-4 alignment direction and reviewer fixes** — done: player-directed `RANDOM` box alignment applied — the bottom row (`NOW`, `DENSITY`, scale/CHOPPER `AMOUNT`) is right-aligned from `REPEAT RANDOM`'s left edge to the box's inner right wall in three equal cells, leaving the area under the `RANDOM` heading open; `NOW` is a key the same height as `REPEAT RANDOM` (42 design px), centred vertically in its bottom-row cell with its left edge aligned to `REPEAT RANDOM`; and the top row (`REPEAT RANDOM`/`BARS`) now sits on the same inset visual band as an LFO box's dials (`boxed::DIAL_INSET = PAD + KNOB_DROP = 7`, `boxed::DIAL_BAND_HEIGHT = 42`, exposed via `boxed::dial_band`) so both keys clear the top border while the `RANDOM` heading stays at the top-left. Reviewer findings: Important #1 fixed by collapsing `Perform` to one `ALL` catalogue (removed duplicate `LEFT` and layout `PERFORM_LEFT`, derived count is `Perform::ALL.len()`, assertions now content/order on the single list); Minor #2 `TONE_ROW_HEIGHT` derived from `KNOB_BAND_HEIGHT - theme::GAP - boxed::BOX_HEIGHT`; Minor #3 drum `DIAL_BAND` docs updated to the 164 px band / ~58.8 px dials; Minor #4 bottom-row top derived from `perform_rows(band).shared.top()`; Minor #5 `row_lfo` doc updated for left extras keys + right ON/OFF key; Minor #6 `shortcuts` comment now says `NOW`, the explicit `NOW`/`R` test exception carries a clear comment, and the guide's Shift-reveal wording now says the letter is underlined where in the caption or appended where not (`NOW R`); untested gaps closed by extending the sampler off-LFO test to `Dest::Pan` (through the machine's pan request, since PAN lands in the mixer rather than the mono sum) and adding `on:false` == depth-zero baseline tests for FM (`tests/fm_machine.rs`), TX81Z (`src/tx81z/machine.rs`) and RE-PLAYER (`tests/replayer.rs`); no remaining gap deferred. No screenshots retaken and `help.rs`/`help-card.png` untouched (player asked to check first). Gates on `0a4cada`: `cargo nextest run --workspace` (2854 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` → `guide: ok`.
