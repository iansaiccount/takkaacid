# The PATTERN and DEVICE boxes, and the BARS-style transpose selector — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the non-drum performance band into three matching bordered sections — `DEVICE` on the left (under `ADSR`),
`PATTERN` in the middle (under `LFO1`) and `RANDOM` on the right (under `LFO2`), each 312 × 112 design px — moving the
octave cluster, `CLEAR`, `SHUFFLE` and `REVERSE` into `PATTERN` (with `CLEAR`/CHOPPER `RESET` in the LFO `SHAPE`/`DEST`
spare-key slots) and the patch/sample/break heading, the face's own keys and a new BARS-style transpose arrow selector
into `DEVICE`. Leave `DRUMS` and the transport row exactly as they are for now (transport row keeps its old
`REVERSE`/`TRANS -`/readout/`TRANS +` cells alongside the new box copies until the drums follow-up).

**Architecture:** `ui::section_box` owns the shared 312 × 112 section geometry (`Section`, `Column`, `cells`), aligned with
the knob band's three columns via a shared `layout::box_columns`; `ui::arrow_selector` owns the two-arrow + value-well
geometry/painting shared by `BARS` and the new `TRANS` selector; `ui::random_box`, `ui::pattern_box` and `ui::device_box`
are thin users. `layout::perform_cells`/`ui::perform`/`row_perform`'s old left cluster and `layout::patch_cell`/old
upper-row helpers are removed and their callers delegate to the new box layouts. `DRUMS` keeps its old path as recorded
technical debt.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui live-panel tests, mdBook guide and screenshot recipe.

**Spec:** `docs/superpowers/specs/2026-12-28-pattern-and-device-boxes-design.md`

## Global Constraints

- `DRUMS` face and the transport row are **unchanged** (no cell, id, read, paint or logic change). Temporary duplication
  is deliberate: transport row still draws `REVERSE`, `TRANS -`, readout, `TRANS +`, `GRID`, grid well, `LEARN`; PATTERN
  adds its own `REVERSE` (`pattern-reverse` id) and DEVICE adds its own transpose arrows (`device-transpose-up`/`-down`
  ids). `REVERSE` / `TRANS` learn targets may outline in both places until the drums/transport follow-up; record in
  Progress.
- Three boxes are 312 × 112 design px each, at the knob band's column x/width (under ADSR / LFO1 / LFO2), flush with the
  performance band (`322..434`): border `boxed::outline`, title `boxed::heading`, top-row key band = `boxed::dial_band`
  (7 inset, 42 high), bottom row = shared row top..outer bottom (50..112, 62 high).
- PATTERN: title `PATTERN`; `CLEAR` = heading-column spare slot 0, CHOPPER `RESET` = spare slot 1 (same small-key cells
  as LFO `SHAPE`/`DEST`); top `cells(main_top, 3)` = `OCT -`, octave readout well, `OCT +`; bottom `cells(main_bottom, 2)`
  = `SHUFFLE` dial cell and `REVERSE` key (key height = 42, centred). No `PATTERN` box on DRUMS.
- DEVICE: title `DEVICE`; patch/sample/break heading button = heading-column width × 42, centred vertically in bottom
  row (absent on `ACID`); top `cells(main_top, count)` = face keys (count 2: `STRETCH`,`QUALITY` on
  SAMPLER/POLYSAMPLER/CHOPPER; count 4: `REPITCH`,`RESTART`,`STRETCH`,`QUALITY` on RE-PLAYER; count 0 on
  FM/JUNO/TX81Z/ACID); bottom = transpose selector right-aligned, width `layout::BARS_WIDTH` (100), height 42, centred
  vertically: BARS-style two stacked arrow keys + value well showing signed semitones (`+0`, `-2`, …) and `TRANS`;
  arrows dispatch `state.transport_request = Some(transport::Request::Transpose(±1))` when not learning and pick
  `TransposeUp`/`TransposeDown` when learning; existing learn targets/bytes and tips unchanged; no DEVICE box on DRUMS.
- No change to LFO boxes, RANDOM controls' behaviour (`NOW`/`DENSITY`/`SCALE`/`AMOUNT`/`REPEAT RANDOM`/`BARS`), other
  control behaviours, patch/sample/break cards, mixer, switch rows, state, save format (no bump), MIDI learn targets,
  saved-target bytes or shipped templates; no audio-engine change.
- One catalogue per kind; no `_` arm on a catalogue enum, no `==` on a catalogue enum, no dead `pub fn`, no second
  hand-kept list, derived constants (no magic numbers beside catalogues), stable egui ids for existing controls.
  Reuse `section_box` / `arrow_selector` / `boxed` helpers rather than duplicating geometry.
- Guide pages, `docs/guide/check.sh` pins/gone guards, help-card 64-char budget decision, and screenshots retaken
  **only after the player checks the new layout** (the player explicitly asked to be consulted before screenshots).
  Kill any `takka-acid`/our `Xvfb`.
- Gates from `rust/` after every Rust task: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets --
  -D warnings`, `cargo fmt --check`; docs task runs `./docs/guide/check.sh`.
- Never push to `main`; one PR on branch `phase-60-lfo-random-sections` at the end with a fresh read-only reviewer.

## Rulings recorded for this phase

1. Three boxes `DEVICE`/`PATTERN`/`RANDOM`, each 312 × 112, aligned under `ADSR`/`LFO1`/`LFO2`.
2. PATTERN contains `OCT -`, octave readout, `OCT +`, `SHUFFLE`, `REVERSE`, plus `CLEAR` in the LFO `SHAPE` spare slot
   and CHOPPER `RESET` in the `DEST` spare slot.
3. DEVICE contains the patch/sample/break heading button, the face's own keys, and a BARS-style transpose arrow selector
   replacing the big TRANS buttons/readout inside the box; `TRANSPOSE` arrows keep `TransposeUp`/`TransposeDown` targets.
4. Transport row stays exactly as-is for now (two lots of transpose controls and the old REVERSE copy remain);
   `DRUMS` stays exactly as-is for now — both recorded as technical debt for the next round.
5. Shared code: `ui::section_box` + `ui::arrow_selector` + `layout::box_columns`; remove old performance-band middle
   pieces (`perform`, `perform_cells`, `patch_cell`, `row_repeat_random` upper-row helpers).

## Review Focus

1. **Box geometry & alignment:** all three boxes 312 × 112 at design, x/width match ADSR/LFO1/LFO2 at 0.65×/1.0×/1.6×;
   title/spares/top-row/bottom-row insets; fit at 700×400 with no overlap or clipped text; `DRUMS` paints none.
2. **PATTERN interactions & learn:** OCT-/OCT+ transpose and disarm CLEAR, readout reflects median note; CLEAR still
   double-click-arms; SHUFFLE still writes `shared.swing`; REVERSE toggles `shared.is_reversed()` and action; CHOPPER
   RESET resets pattern and stays in PATTERN spare slot 1 (not RANDOM); learn targets (`OctaveDown`, `OctaveUp`,
   `Swing`, `Reverse`) unchanged; transport-row copies unchanged.
3. **DEVICE contents & transpose selector:** each face's heading button opens its existing card; STRETCH/QUALITY and
   REPITCH/RESTART work/learn as before from new cells; FM/JUNO/TX81Z/ACID show only their applicable content; TRANS
   arrows step ±1 via `Request::Transpose` (not direct writes), well shows signed value and `TRANS`, arrows learn
   `TransposeUp`/`TransposeDown`; transport-row transpose/readout still present and unchanged.
4. **Reuse & conventions:** no duplicate geometry; no `_`/`==` on catalogue enums; no dead `pub fn`; stable ids for moved
   controls, new ids only for duplicated PATTERN reverse and DEVICE transpose arrows; `DRUMS` untouched.
5. **Docs/pins/screenshots:** guide truthfully describes the three boxes, temporary transport-row duplication and the
   drums exception; pins/gone guards green; help-card decision recorded; screenshots retaken after player approval with
   the recipe and `img/README.md` updated; no stray processes.

## Files and Interfaces

- Create `rust/crates/acid-app/src/ui/section_box.rs` — shared 312 × 112 section geometry:
  ```rust
  pub enum Column { Device, Pattern, Random }
  pub struct Section { pub outer: Rect, pub inner: Rect, pub heading: Rect, pub spares: [Rect; 3],
      pub main_top: Rect, pub main_bottom: Rect }
  pub fn section(l: &layout::PanelLayout, column: Column) -> Section; // drums not consulted; callers skip
  pub fn cells(area: Rect, count: usize) -> Vec<Rect>;
  ```
- Create `rust/crates/acid-app/src/ui/arrow_selector.rs` — `ArrowLayout { up, down, display }`,
  `pub fn layout(cell: Rect) -> ArrowLayout`, plus shared painting helpers (arrow keys + value well), used by BARS and
  TRANS.
- Modify `rust/crates/acid-app/src/ui/layout.rs` — add `pub fn box_columns(area: Rect) -> [Rect; 3]` (used by
  `knob_rows` and section boxes); remove `perform_cells`/`patch_cell`; `PanelLayout.perform` keeps its shared row
  `area` (no cells).
- Modify `rust/crates/acid-app/src/ui/boxed.rs` — expose `heading_width` / `DIAL_INSET` / `DIAL_BAND_HEIGHT` as needed
  (existing `dial_band` stays) so section geometry derives from boxed rather than duplicating constants.
- Create `rust/crates/acid-app/src/ui/pattern_box.rs` — `PatternBoxLayout { outer, heading, clear, reset, octave_down,
  octave_readout, octave_up, shuffle, reverse }`, `layout(&PanelLayout, DeviceKind) -> PatternBoxLayout`, `draw(...)`.
- Create `rust/crates/acid-app/src/ui/device_box.rs` — `DeviceBoxLayout { outer, heading, patch, trans, trans_up,
  trans_down, trans_display }` (plus `top_keys: [Rect; 4]` or `cells`), `layout(&PanelLayout, DeviceKind)`,
  `top_cells(&DeviceBoxLayout, count) -> Vec<Rect>`, `draw_frame(...)` / `draw_transpose(...)` (or one `draw` that draws
  frame, title and transpose selector).
- Modify `rust/crates/acid-app/src/ui/random_box.rs` — use `section_box` + `arrow_selector`; remove `RESET` drawing and
  `draw_reset`; keep ids/geometry/behaviour.
- Delete `rust/crates/acid-app/src/ui/perform.rs`; rewrite `rust/crates/acid-app/src/ui/row_perform.rs` as the section
  row orchestrator drawing the three boxes (DEVICE frame/transpose, PATTERN, RANDOM) and keeping no old left-cluster
  drawing; update `ui/mod.rs` exports/draw paths.
- Modify face panels/helpers only where their cells move: `ui/sampler_panel.rs`, `ui/fm_panel.rs`, `ui/tx81z_panel.rs`,
  `ui/juno_panel.rs`, `ui/replayer_panel.rs`, `ui/chopper_panel.rs`, `ui/sample_stretch.rs`, `ui/break_card.rs`,
  `ui/row_repeat_random.rs` (removed or reduced to nothing), `ui/row_transport.rs` **unchanged**.
- Tests: `rust/crates/acid-app/tests/{panel_layout,perform_live,random_box_live,repeat_random_live,chopper_live,
  sampler_live,poly_sampler_live,replayer_live,fm_live,juno_live,tx81z_live,drum_live,face_groups_live,learn_live,
  performance_complete_live,transport_live}.rs` (as applicable), new `pattern_box_live.rs` / `device_box_live.rs` (or
  folded into existing files), `layout.rs`/`section_box.rs`/`arrow_selector.rs` unit tests.
- Docs: `docs/superpowers/specs/2026-12-28-pattern-and-device-boxes-design.md`, guide pages and `docs/guide/check.sh`,
  `docs/guide/src/img/README.md` and affected screenshots; `plans/phase 60/00-phase-60.md` and plan Progress.

---

### Task 1: Shared section-box geometry and arrow selector (RANDOM refactor)

**Files:**
- Create: `rust/crates/acid-app/src/ui/section_box.rs`, `rust/crates/acid-app/src/ui/arrow_selector.rs`
- Modify: `rust/crates/acid-app/src/ui/{layout.rs, boxed.rs, random_box.rs, mod.rs}`
- Test: `rust/crates/acid-app/src/ui/{section_box.rs, arrow_selector.rs, layout.rs}`, `tests/random_box_live.rs`

**Interfaces:**
- Consumes: existing `boxed::{column_width, dial_band, rects, outline, heading}`, `layout::{PanelLayout, perform_rows, BARS_WIDTH, REPEAT_RANDOM_WIDTH, PERFORM_BAND_HEIGHT}`, `random_box::layout`/`draw`.
- Produces: `section_box::{Column, Section, section, cells}`; `arrow_selector::{ArrowLayout, layout, paint...}`; `layout::box_columns(area) -> [Rect; 3]`; `boxed::heading_width`.

- [ ] **Step 1: Failing tests.** In `section_box.rs` unit tests: three `box_columns`/`section` outer rects are 312×112 at
  design (`16..328`, `334..646`, `652..964`, y `322..434`), match `knob_rows` ADSR/LFO boxes' x/width at 0.65×/1.0×/1.6×,
  `inner` is inset 3, `spares` match LFO extras geometry (3 slots, 14 high, bottom inset 4), `main_top` is the dial band
  (7..49 relative), `main_bottom` is y 50..112, `cells(area, n)` splits equally with the gap. In `arrow_selector.rs`:
  BARS-style layout yields two stacked arrows (`24` wide, 2 gap) and a display well to the right for a 100×42 cell, at
  0.65×/1.0×/1.6×. Existing `random_box_live` tests stay green unchanged (same geometry/behaviour).
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** `layout::box_columns` reproduces `knob_rows` box placement and `knob_rows` uses it;
  `section_box::section` computes `Section` from the performance band + column (heading width per box:
  `boxed::heading_width` for Device/Pattern, derived for Random — pass/compute inside; expose what the later tasks
  need); `section_box::cells`; `arrow_selector` owns the arrow+well layout and painting used by `random_box::draw_bars`
  (and later TRANS); refactor `random_box::layout`/`draw` to use `section_box`/`arrow_selector` with identical
  rects/ids/behaviour (RandomBoxLayout fields preserved or mapped; tests unchanged except new unit tests). Leave
  CHOPPER RESET in `random_box` until Task 2.
- [ ] **Step 4: Run gates** from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`. All green.
- [ ] **Step 5: Commit** (`Extract shared section-box geometry and arrow selector`).

---

### Task 2: PATTERN and DEVICE modules; switch ACID, FM, TX81Z and JUNO to the three-box band

**Files:**
- Create: `rust/crates/acid-app/src/ui/pattern_box.rs`, `rust/crates/acid-app/src/ui/device_box.rs`
- Modify: `rust/crates/acid-app/src/ui/{row_perform.rs, random_box.rs, layout.rs, mod.rs, fm_panel.rs, tx81z_panel.rs, juno_panel.rs}`, `ui/mod.rs` acid path
- Test: new `tests/pattern_box_live.rs`, `tests/device_box_live.rs`; update `rust/crates/acid-app/tests/{fm_live, tx81z_live, juno_live, panel_layout, face_groups_live, learn_live, performance_complete_live, transport_live}.rs`; unit tests in `pattern_box.rs`/`device_box.rs`

**Interfaces:**
- Consumes: `section_box::section(Column::Pattern)`, `section_box::section(Column::Device)`, `section_box::cells`, `arrow_selector::{layout, paint_arrow, paint_well}`, `controls::switch_key`, `random_box::perform_knob`, `actions::{clear, reverse}`, `clear::is_armed/disarm`, `learn::outline/pick/hover_value`, `tips::{Clear, ChopperReset, OctaveDown, OctaveUp, Shuffle, Reverse, TransposeUp, TransposeDown}`, `transport::Request::Transpose`, `fm_panel::draw_heading`, `tx81z_panel::draw_heading`, `juno_panel::draw_heading`.
- Produces: `pattern_box::{PatternBoxLayout, layout(&PanelLayout, DeviceKind), draw(...)}` (empty on DRUMS); `device_box::{DeviceBoxLayout, layout(&PanelLayout, DeviceKind), top_cells(&DeviceBoxLayout, count), draw(...)}` (empty on DRUMS): `outer, heading, patch, top_keys, trans, trans_up, trans_down, trans_display`; `row_perform::draw` draws the new three-box path for `Acid | Fm | Juno | Tx81z` and keeps the old left-cluster/RANDOM path for `Sampler | PolySampler | Chopper | RePlayer` until Task 3 (old `ui::perform`/`patch_cell` stay alive for those faces).

- [ ] **Step 1: Failing tests.** New/update tests for the switched faces (`Acid`, `Fm`, `Juno`, `Tx81z`): PATTERN box
  painted at column 1 (`boxed::outline`, title `PATTERN` top-left), `DRUMS` none; `CLEAR` key in `spares[0]`
  (bottom-left heading slot, same geometry as LFO SHAPE) clears with the same two-click arm; `OCT -` / octave readout
  / `OCT +` sit in `cells(main_top, 3)` and transpose/readout/CLEAR-disarm still work; `SHUFFLE` dial in
  `cells(main_bottom, 2)[0]` writes/publishes swing; `REVERSE` key in `cells(main_bottom, 2)[1]` (42 high, centred)
  toggles `shared.is_reversed()`/`actions::reverse`, is learnable as `PerformanceTarget::Reverse` with id
  `pattern-reverse`; learn targets OctaveDown/OctaveUp/Swing still pick/listen. DEVICE box at column 0 (title `DEVICE`),
  312×112, aligned under ADSR: on FM/TX81Z/JUNO the patch heading button sits bottom-left in the heading column
  (heading-column width × 42, centred in bottom row) and opens the same patch card; on ACID there is no heading; the
  transpose selector is BARS-style right-aligned `100 × 42` in the bottom row: up arrow +1 / down -1 through
  `Request::Transpose`, well shows signed value (`+0` dim at zero, accent otherwise) and `TRANS`, arrows learn
  `TransposeUp`/`TransposeDown` with ids `device-transpose-up`/`-down`; fit and no overlap at 700×400/0.65×/1.0×/1.6×;
  transport row still draws its old `reverse`, `transpose-down`, readout, `transpose-up`, `grid`, `learn` unchanged on
  all faces (incl. DRUMS); unswitched faces (sampler/poly/chopper/replayer) keep their old performance band and tests
  green.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** `pattern_box` drawing as in the spec/layout (heading/title, spares CLEAR/RESET geometry
  with RESET only on CHOPPER — CHOPPER still on old path this task so `random_box` keeps drawing RESET until Task 3;
  top octave cells; bottom SHUFFLE dial + REVERSE key). `device_box` layout (heading title, patch rect = heading column
  width × 42 centred in `main_bottom` left at `inner.left()`, `top_cells(count)` across `main_top`, trans selector rect
  right-aligned `layout::BARS_WIDTH` × 42 centred in `main_bottom`) + draw (border, title, transpose selector with
  `arrow_selector` geometry/painting: well paints signed semitones left + `TRANS` right dim; arrows carry learn
  outline/pick + tips TransposeUp/Down and dispatch `Request::Transpose`). `row_perform::draw`: exhaustive match on
  `state.showing_kind()` — new three-box path (`device_box::draw`, `pattern_box::draw`, `random_box::draw`) for
  `Acid | Fm | Juno | Tx81z`, old left-cluster + `random_box::draw` path for `Sampler | PolySampler | Chopper | RePlayer`
  (DRUMS never reaches row_perform). FM/TX81Z/JUNO heading draws receive `device_box::layout(...).patch`; Acid draws no
  heading. Keep `row_transport.rs` and `drum_panel.rs` untouched; ids `octave-down`, `octave-up`, `clear-pattern`,
  `shuffle`, `pattern-reverse`, `device-transpose-up`/`-down`.
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Add PATTERN and DEVICE boxes on the acid, FM, TX81Z and Juno faces`).

---

### Task 3: Switch the rich faces (SAMPLER, POLYSAMPLER, CHOPPER, RE-PLAYER) and remove the old performance-band code

**Files:**
- Modify: `rust/crates/acid-app/src/ui/{row_perform.rs, layout.rs, sampler_panel.rs, sample_stretch.rs, replayer_panel.rs, chopper_panel.rs, break_card.rs, row_repeat_random.rs, random_box.rs, mod.rs}`; delete `ui/perform.rs`
- Test: update `rust/crates/acid-app/tests/{sampler_live, poly_sampler_live, replayer_live, chopper_live, perform_live, random_box_live, repeat_random_live, clear_live, face_groups_live, learn_live, performance_complete_live, panel_layout}.rs`; extend `pattern_box_live.rs`/`device_box_live.rs` for the rich faces

**Interfaces:**
- Consumes: `pattern_box::layout`/`draw`, `device_box::layout`/`draw`/`top_cells` from Task 2, face heading/key draws (`sampler_panel::draw_heading`, `break_card::draw_heading`, `replayer_panel::draw_heading`, `sample_stretch::draw`/`draw_quality`, `replayer_panel::draw_keys`, `chopper_panel::draw_stretch`/`draw_quality`).
- Produces: all non-drum faces on the three-box band; old performance-band pieces removed (`ui::perform`, `layout::perform_cells`, `layout::patch_cell`, `row_repeat_random` upper-row cell helpers, `row_perform` old path); CHOPPER RESET drawn from `pattern_box` spare slot 1 and removed from `random_box`; face cell helpers delegate to `device_box` cells.

- [ ] **Step 1: Failing tests.** Extend the Task 2 tests to `Sampler`/`PolySampler`/`Chopper`/`RePlayer`: PATTERN box
  on each; CHOPPER `RESET` in `spares[1]` (and no longer drawn by `random_box`), other faces no RESET; DEVICE box on each;
  patch/sample/break heading button in DEVICE heading column opens its existing card; `STRETCH`/`QUALITY` in
  `device_box::top_cells(2)` on sampler/poly/chopper, `REPITCH`/`RESTART`/`STRETCH`/`QUALITY` in `top_cells(4)` on
  re-player, working and learnable as before; transpose selector works/learns as in Task 2; fit/no-overlap at
  700×400/0.65×/1.0×/1.6×; DRUMS none; transport row unchanged; update old tests that used `perform::Perform`,
  `perform_cells`, `patch_cell`, `row_repeat_random::{stretch_cell,quality_cell,reset_cell}` etc. to the box cells.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Switch `row_perform::draw` to always draw DEVICE + PATTERN + RANDOM for non-drums (remove
  old left-cluster branch); move CHOPPER RESET drawing out of `random_box` into `pattern_box`; change face heading/key
  helpers (`sampler_panel::heading_cell`, `break_card::heading_cell`, `replayer_panel::heading_cell`,
  `sample_stretch::{stretch_cell,quality_cell}`, `chopper_panel::{stretch_cell,quality_cell,reset_cell}`,
  `replayer_panel::{repitch_rect,restart_rect,stretch_rect,quality_rect}`, `layout::patch_cell`) to delegate to
  `device_box`/`pattern_box` cells or update their callers/tests; delete `ui::perform` and `layout::{perform_cells,
  patch_cell}` and `row_repeat_random` if empty (remove module export), simplify `PanelLayout.perform` to the shared row
  `area`; keep existing egui ids for moved controls (new only `pattern-reverse`, `device-transpose-up`/`-down`); leave
  `row_transport.rs` and `drum_panel.rs` untouched.
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Switch the remaining faces to the PATTERN and DEVICE boxes`).

---

### Task 4: Guide, pins, help-card decision and screenshots (after player check)

**Files:**
- Modify: guide pages (`04-the-face.md`, `10-performance-row.md`, `18-a-rack-of-devices.md`, `20-reference.md`,
  `26-the-sampler.md`, `27-the-poly-sampler.md`, `28-the-fm-machine.md`, `31-the-juno-106.md`, `32-the-tx81z.md`,
  `35-the-re-player.md`, `36-the-chopper.md`, `22-the-drum-machine.md`, `14-midi.md`, `15-keyboard.md`, any other
  page describing performance-row placement), `docs/guide/check.sh`, `docs/guide/src/img/README.md`,
  `rust/crates/acid-app/src/ui/help.rs` only if 64-char budget allows.
- Retake (after player says go): affected face screenshots (`first-sound`, `running`, `sampler-face`, `sampler-lfo`,
  `poly-face`, `re-player-face`, `chopper-face`, `fm-face`, `juno-face`, `tx81z-face`, `drum-face`)
  `help-card.png` only if help lines change.

**Interfaces:**
- Consumes: Tasks 1–3 behaviour; design wording; player's approval to take screenshots.
- Produces: updated guide/pins/screenshots/help decision.

- [ ] **Step 1: Edit the guide** for the `DEVICE`/`PATTERN`/`RANDOM` three-box band, PATTERN placement of
  `OCT -`/readout/`OCT +`/`SHUFFLE`/`REVERSE`/`CLEAR` (and CHOPPER `RESET`), DEVICE contents per face, BARS-style
  `TRANS` arrows/well, temporary transport-row duplication (two lots of transpose controls and old `REVERSE` copy), and
  DRUMS unchanged (technical debt); update `docs/guide/check.sh` pins/gone guards; run `./docs/guide/check.sh` →
  `guide: ok`.
- [ ] **Step 2: Help-card decision** check 64-char line budget; edit only if fits; record decision in Progress.
- [ ] **Step 3: Screenshots — ONLY after the player has checked the new layout** (the parent asks the player first, then
  sets this checkbox/steers). Follow `img/README.md`/AGENTS recipe: free Xvfb display verified ≥ 2000×1400, fresh data
  dir, `WINIT_X11_SCALE_FACTOR=2`, verify window 1960×1340, grab each affected face/state, add a phase-60b picture
  session line and update rows, kill exact app/Xvfb PIDs and verify none remain.
- [ ] **Step 4: Run `./docs/guide/check.sh`** (`guide: ok`) and cargo gates if any Rust file changed.
- [ ] **Step 5: Commit** (`Document the PATTERN and DEVICE boxes and transpose selector`).

---

### Task 5: Branch review, fixes and pull request

**Files:**
- Modify any file findings require; update `## Progress`.

**Interfaces:**
- Consumes: whole `origin/main...HEAD` diff (plan 01 + plan 02), both designs, AGENTS.md.

- [ ] **Step 1: Fresh read-only reviewer** (strong tier) on saved branch diff + specs/plans/AGENTS; report only.
- [ ] **Step 2: Act on findings**, re-run cargo gates + `./docs/guide/check.sh`, record dispositions; re-dispatch if review
  invalid.
- [ ] **Step 3: Round review** if fixes non-trivial; confirm no Critical/Important.
- [ ] **Step 4: Push branch and open PR against `main`**; record PR link; verify no processes left.

---

## Progress

- **Planning** — done: player approved the three-box design (`DEVICE` under ADSR, `PATTERN` under LFO1, `RANDOM` under
  LFO2; `CLEAR`/CHOPPER `RESET` in LFO `SHAPE`/`DEST` spare slots; BARS-style transpose selector with arrows+value well
  keeping existing `TransposeUp`/`TransposeDown` learn targets; transport row left untouched so both the new selector
  and old transport-row transpose/reverse copies exist for now; `DRUMS` left untouched as technical debt for the next
  round). Design: `docs/superpowers/specs/2026-12-28-pattern-and-device-boxes-design.md`.
- **Task 1 (Shared section geometry + arrow selector)** — done: `ui::section_box` (`Column`, `Section`, `section`, `cells`),
  `ui::arrow_selector` (`ArrowLayout`, `layout`, `paint_arrow`, `paint_well`), `layout::box_columns` shared by `knob_rows`,
  `boxed::{heading_width, spare_keys, PAD}`; `random_box::layout`/`draw_bars` now use them with the same ids and behaviour
  (RESET still in `random_box`; `RandomBoxLayout.heading` now maps to the full-height `Section.heading`, title paint
  unchanged; arrow geometry uses `DIAL_BAND_HEIGHT` so a 42-high cell gives the spec's 24-wide keys, previously 44-based).
  Tests: unit tests in `section_box.rs` (312×112 alignment at 0.65×/1.0×/1.6×, insets, spares vs LFO extras, dial-band
  `main_top`, shared-row `main_bottom`, `cells` split), `arrow_selector.rs` (100×42 layout at 0.65×/1.0×/1.6×),
  `layout.rs` (`box_columns` vs knob band); `tests/random_box_live.rs` unchanged and green. Gates: `cargo nextest run
  --workspace` (2861 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check` all green. Commit:
  `Extract shared section-box geometry and arrow selector`.
- **Task 2 (PATTERN/DEVICE modules + switch ACID, FM, TX81Z, JUNO)** — done: `ui::pattern_box`
  (`PatternBoxLayout`, `layout`, `draw`) and `ui::device_box` (`DeviceBoxLayout`, `layout`, `top_cells`, `draw`) built
  on `section_box`/`arrow_selector`/`boxed`; `row_perform::draw` matches `showing_kind()` exhaustively — three boxes on
  `Acid | Fm | Juno | Tx81z`, the old left cluster + `RANDOM` box on `Sampler | PolySampler | Chopper | RePlayer`, nothing
  on `Drums`. FM/TX81Z/JUNO heading buttons draw into `device_box::layout(l, kind).patch`; ACID draws only the DEVICE
  frame and transpose selector. PATTERN holds `CLEAR` (id `clear-pattern`, two-click armed small key), `OCT -`/well/
  `OCT +` (`octave-down`/`octave-up`), `SHUFFLE` (id `shuffle`) and `REVERSE` (new id `pattern-reverse`); DEVICE holds the
  BARS-style transpose selector with new ids `device-transpose-up`/`device-transpose-down`, well `{:+}` + `TRANS`,
  `Request::Transpose(±1)` on click and `TransposeUp`/`TransposeDown` learn picks. `random_box` still draws CHOPPER
  `RESET` (rich faces stay on the old path); `row_transport`/drum face untouched. Tests: new `tests/pattern_box_live.rs`
  and `tests/device_box_live.rs` (geometry/borders/titles, CLEAR/RESET spare slot, octave/readout/disarm, shuffle,
  reverse + lit/request, learn pick/listen and outlines, patch heading opens cards, transpose well/arrows, fit and no
  overlap at 700×400/0.65×/1.0×/1.6×, DRUMS none, transport row old cells on every face), unit tests in both modules,
  plus updates to `fm_live`, `tx81z_live`, `juno_live`, `patch_paging_live`, `face_groups_live`, `learn_live`,
  `learn_highlight_live`, `perform_live`, `clear_live`, `grid_live`, `shortcuts_live`, `sticky_learn_live`, `tips_live`,
  `sampler_live` acid-face assertions. Note: `REVERSE` / `TransposeUp` / `TransposeDown` learn targets outline in both
  their new box and the unchanged transport row until the drums/transport follow-up (so `learn_highlight_live`'s counts
  now include those duplicate outlines — deliberate temporary duplication). Gates: `cargo nextest run --workspace`
  (2880 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check` all green. Commit:
  `Add PATTERN and DEVICE boxes on the acid, FM, TX81Z and Juno faces`.
- **Task 3 (Switch SAMPLER/POLYSAMPLER/CHOPPER/RE-PLAYER, remove old band)** — done: `row_perform::draw` now draws
  `device_box` + `pattern_box` + `random_box` for every non-drum face (exhaustive match, `Drums => {}`), with the old
  left-cluster branch removed. CHOPPER `RESET` is removed from `random_box` and drawn only by `pattern_box` in spare slot 1;
  `chopper_panel::reset_cell` delegates to `pattern_box::layout(l, kind).reset`. Rich faces switched: sampler/poly patch
  heading and `STRETCH`/`QUALITY` come from `device_box::layout(...).patch` and `top_cells(2)`; CHOPPER break heading,
  `STRETCH`/`QUALITY` and `RESET` likewise; RE-PLAYER sample heading and `REPITCH`/`RESTART`/`STRETCH`/`QUALITY` map to
  `top_cells(4)` in order. `layout::perform` is now the shared-row `Rect`; `perform_cells`, `patch_cell`, `PERFORM_COUNT`,
  `PERFORM_CELL_WIDTH`, `UPPER_GAP`, `RESET_WIDTH`, `PATCH_WIDTH`, `ui::perform` (`octave_value` moved to `pattern_box`) and
  `ui::row_repeat_random` are deleted, and `layout`/`knob` unit tests pin the new box layouts. `boxed::paint_key_revealed`
  keeps CLEAR's held-modifier mnemonic underline, and `transport_button_revealed` fits overflowing captions so the four
  RE-PLAYER keys fit their narrower cells at 0.65x/700x400. Tests: `pattern_box_live` and `device_box_live` extended to all
  eight non-drum faces (PATTERN/DEVICE geometry/titles, CLEAR two-click, CHOPPER RESET once in PATTERN spare[1] and never in
  RANDOM, heading buttons open each rich face's card, STRETCH/QUALITY and RE-PLAYER keys work and learn from the top cells,
  fit/no overlap at 700x400/0.65x/1.0x/1.6x, DRUMS none, transport row old cells on every face); updated
  `perform_live`, `random_box_live`, `repeat_random_live`, `chopper_live`, `sampler_live`, `poly_sampler_live`, `replayer_live`,
  `learn_live`, `break_banks_live`, `face_groups_live`, `panel_layout` and `shortcuts_live`. Gates: `cargo nextest run
  --workspace` (2882 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check` all green. Commit:
  `Switch the remaining faces to the PATTERN and DEVICE boxes`.
- **Player review adjustments (three-box band)** — done: `PATTERN`'s `CLEAR` and CHOPPER `RESET` nudged 4 design px right of the
  spare slot's left wall (`pattern_box::SPARE_INSET`, still one `GAP` apart and inside the heading column); unlit small boxed keys
  wear a 1 px inside `silkscreen_stroke(1.0)` outline at `KEY_CORNER` radius (`boxed::paint_key_revealed`, lit keys unchanged);
  `DEVICE` rows swapped — the top row (`main_top`, 42 high) holds the patch/sample/break heading button from `main_top.left()` to
  one `GAP` left of the right-aligned `BARS_WIDTH` transpose selector, and the bottom row (`main_bottom`) holds the face's keys
  through renamed `device_box::key_cells` (full cell width, 42 high, centred vertically), with all callers, docs and geometry tests
  updated; transpose well label shortened from `TRANS` to `TR`. Tests: new `pattern_box_live`
  `unlit_small_boxed_keys_wear_a_one_pixel_outline` plus updated `pattern_box`/`device_box`/`layout` unit tests and
  `pattern_box_live`, `device_box_live`, `panel_layout`, `chopper_live`, `replayer_live`, `sampler_live`, `poly_sampler_live`,
  `random_box_live`, `repeat_random_live` geometry/click expectations. No guide, help or screenshot changes yet (player checks the
  layout before screenshots). Gates: `cargo nextest run --workspace` (2883 passed, 1 skipped), clippy `-D warnings`,
  `cargo fmt --check` all green. Commit: `5e24204` (`Nudge CLEAR, outline unselected small keys, reorder DEVICE rows and shorten
  TRANS`).
- **Player correction (second review)** — done: the player reverted the two visual nudges — **unlit small-key outlines
  removed** from `boxed::paint_key_revealed` (the dark-black theme needed none; other themes already read fine) and
  **`CLEAR`/CHOPPER `RESET` back at the original spare slots** inside the `PATTERN` box (the 4 px inset removed;
  `pattern_box` layout/tests again assert `clear == spares[0]` and `reset == spares[1]`); the `DEVICE` row swap
  (patch name right of title + `TR` transpose selector on top, face keys in the bottom row) and `TRANS`→`TR` label stay.
  Tests updated (`pattern_box` unit tests, `pattern_box_live`, `random_box_live`, `repeat_random_live`, `panel_layout`;
  the one-pixel-outline test removed). Gates: `cargo nextest run --workspace` (2882 passed, 1 skipped), clippy
  `-D warnings`, `cargo fmt --check` green. Commit: `3b025b8` (`Revert unlit key outlines and CLEAR nudge`).
- **Ruling (task split):** Tasks 2–3 split along the simple/rich face seam so every commit keeps gates green: Task 2 builds
  both box modules and switches Acid/FM/TX81Z/Juno (old left-cluster path stays alive for the rich faces); Task 3
  switches Sampler/PolySampler/Chopper/RePlayer, moves CHOPPER RESET to PATTERN and removes the old performance-band
  code.
- **Player top-row tweaks (third review)** — done: in the top band (logo/deck/tempo), the extra outline plate around the
  tempo stepper was removed (`tape.rs` no longer strokes `panel::tempo_section_rect`; that helper deleted) and the two
  tempo nudge keys now paint with the shared `arrow_selector::paint_arrow` (up/down triangle faces like BARS/TRANS)
  instead of drawn +/− bars; the whole top band moved down 2 design px (`BANDS_PX[0]` 78..134 → 80..136; knobs band
  unchanged at 146..310) and its top/bottom hairline borders were removed (the strip shelf hairline in `strip.rs` and
  the closing rule under the top strip in `panel.rs::paint_panel`). Layout pins updated. No changes to other bands,
  transport row, tempo ids/targets/behaviour, guides or screenshots. Gates: `cargo nextest run --workspace` (2882 passed,
  1 skipped), clippy `-D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green. Commit: `afa1bb9`
  (`Simplify the top row and move it down two pixels`).
- **Player layout nudge (fourth review)** — done: the top band moved down another 2 design px, and the whole content
  (strip band through bottom transport row) shifted down 5 design px so nothing overlaps the four corner screws:
  strip `21..83`, bands now top `87..143`, knobs `151..315`, perform `327..439`, steps `449..529`, switches `541..595`,
  transport `605..649` (heights and gaps unchanged except strip→top gap 4 and top→knobs gap 8 from the top-row extra
  2 px; content now sits 10 design px inside the engraved frame top and bottom, 1 px clear of the screw circles).
  Layout/section-box pins and `panel_layout` updated; new `panel::tests::the_bands_clear_the_corner_screws` test pins
  no band/screw overlap at 0.65×/1.0×/1.6×; `notice_live`'s second click on the session name (now over the song card)
  changed to a click in the window margin outside the card so it still tests shield dismissal. Gates:
  `cargo nextest run --workspace` (2883 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` all green. Commit: `4342903` (`Move the content down five pixels clear of the corner screws`).
- **Player layout refinement (fifth review: PATTERN top row)** — done: the PATTERN box's top row is now two equal cells
  from `cells(main_top, 2)` — `CLEAR` on the left as a normal 42-high `controls::switch_key` key (id `clear-pattern`,
  `CLEAR`/`CLEAR?`, lit while armed, `Control::Clear`, `target: None`, same two-click `actions::clear`) and the new BARS-style
  **octave selector** on the right (`arrow_selector::layout` in `PatternBoxLayout.octave_selector` with `octave_up`/
  `octave_down` stacked arrows ids `octave-up`/`octave-down`, learn outline/pick for `OctaveUp`/`OctaveDown`, tips
  `OctaveUp`/`OctaveDown`, clicking transposes `state.pattern.transposed(12 * delta)` and disarms CLEAR; value well
  `octave_display` paints signed median octave `{:+}` dim at `+0` else `led_accent`, caption `OCT`, via
  `arrow_selector::paint_well`). The bottom row is `cells(main_bottom, 2)` — `SHUFFLE` under `CLEAR` and `REVERSE` at the
  top-row 42 height centred vertically, full cell width, so `REVERSE.width() == octave_selector.width()` exactly (the DEVICE
  `TR`/`HI-Q` pairing); CHOPPER `RESET` stays in `spares[1]`. Old three-cell `OCT -`/well/`OCT +` layout and old
  `boxed::paint_key_revealed` CLEAR draw removed (`paint_key_revealed` still used by `paint_key`). Tests: `pattern_box` unit
  geometry (two-cell rows at 0.65x/1.0x/1.6x, arrows+well inside selector, exact REVERSE/selector width, SHUFFLE under
  CLEAR, RESET == spares[1]) and updated `pattern_box_live` (CLEAR two-click, OCT selector transpose/readout/CLEAR disarm,
  learn pick/listen, SHUFFLE/REVERSE unchanged, fit at 700x400/0.65x/1.0x/1.6x with `OCT`/`+0` in the well, DRUMS none,
  CHOPPER RESET), plus `layout` unit test, `face_groups_live`, `sampler_live` (top-row text now `OCT`/`+0`), `perform_live`,
  `clear_live` comment. Transport row untouched (its old cells still covered by `device_box_live`); no guide/help/screenshot
  changes. Gates: `cargo nextest run --workspace` (2883 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` (`guide: ok`) all green. Commit: `7cf7a45` (`Combine the PATTERN octave selector and move CLEAR
  beside it`).
- **Player request (sampler stretch key caption + REPITCH/STRETCH matrix)** — done: on the pitched sample players
  (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`) the shared stretch toggle key now reads `TAPE` while off (dark) and `STRETCH`
  while on (lit), matching the CHOPPER's `SPEED`/`STRETCH` mode-key pattern without changing CHOPPER:
  `sample_stretch_control` gained `LABEL_TAPE`/`LABEL_STRETCH` + `label(on: bool)` (keeping `target_label()` =
  `STRETCH MODE`, ids and behaviour unchanged) and `ui::sample_stretch::draw` uses it; the `SampleStretch` hover tip now
  notes the key reads `TAPE` while off. Guide pages 04, 10, 20, 26, 27 and 35 updated to state the `TAPE`/`STRETCH`
  captions, and page 35's two-bullet stretch-on list replaced with the four-combination `REPITCH` x `STRETCH` table in
  plain English (launch default chromatic tape, fixed tape, keys pitch-only, native pitch with tempo duration). Tests:
  `sample_stretch_control` unit tests for `label(false)`/`label(true)`; `sampler_live`, `poly_sampler_live`,
  `replayer_live` now assert launch `TAPE` silkscreen, lit `STRETCH` after click and no `TAPE` while on;
  `device_box_live` fit/legend labels now `TAPE` for the sample players and RE-PLAYER (CHOPPER stays `SPEED`). Gates:
  `cargo nextest run --workspace` (2883 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` (`guide: ok`) all green. Commit: `193cee2` (`Label the samplers' stretch-off mode TAPE and
  document the REPITCH/STRETCH matrix`).
- **Player layout refinement (sixth review: PATTERN grid selector)** — done: the player asked to turn the grid
  control into a BARS/OCT-style selector in the PATTERN box where CLEAR had been, and move CLEAR back to the small
  bottom-left key. PATTERN's top row is still `cells(main_top, 2)`: left cell is now the **grid selector**
  (`PatternBoxLayout.{grid_selector, grid_up, grid_down, grid_display}` via `arrow_selector::layout`, arrow ids
  `pattern-grid-up`/`pattern-grid-down`, tips `Control::Grid` on arrows and well, **not learnable** — no outline/pick and
  clicks ignored while learning), right cell is the unchanged octave selector. The grid well paints `state.pattern.grid.name()`
  (`1/16`/`1/32`/`1/8T`) and caption `GRID`, dim at `Sixteenth` and `led_accent` otherwise. `CLEAR` is back in
  `section.spares[0]` as the old small `boxed::paint_key_revealed` key (id `clear-pattern`, `CLEAR`/`CLEAR?`, lit=armed,
  `shortcuts::mnemonic(Control::Clear, shift, ctrl)`, two-click `actions::clear`); CHOPPER `RESET` stays `spares[1]`.
  Bottom row unchanged except SHUFFLE now sits under the GRID selector and `REVERSE.width() == octave_selector.width() ==
  grid_selector.width()`. Grid changes have one implementation: `actions::apply_grid` private behind `actions::grid`
  (next) and `actions::grid_previous` (down); `acid-core` gained an exhaustive `Grid::previous()` match mirroring
  `Grid::next()` with inverse tests. `arrow_selector::paint_well` now measures value+caption and shrinks both together when they
  overflow the padded well width (gap `2 * unit`); TR/OCT already fit and are unchanged, BARS measured ~4.8 px over its
  padded width and now fits cleanly, and GRID fits at 0.65x/1.0x/1.6x. The transport row's old `GRID` key and well are
  untouched (temporary duplicate with the PATTERN selector, same technical debt as the transpose/reverse copies). Tests:
  `pattern_box` unit geometry (two top selectors, grid arrows/well inside, REVERSE/OCT/GRID equal widths, SHUFFLE under
  GRID, CLEAR == spares[0], RESET == spares[1]); `acid-core` `Grid::previous` inverse/cycle test; `pattern_box_live`
  (CLEAR small spare at spares[0] two-click + Shift mnemonic underline, GRID selector arrows step/wrap/notice/held/dirty/
  disarm, well value+accent colour, non-learnable + tip no action while choosing/listening, value+caption fit no overlap at
  0.65x/1.0x/1.6x, fit/no overlap at 700x400/0.65x/1.0x/1.6x, transport-row GRID/well unchanged, CHOPPER RESET, DRUMS
  none); updated `layout`, `face_groups_live`, `sampler_live`, `clear_live` and `grid_live` comments. No guide/help/
  screenshot changes. Gates: `cargo nextest run --workspace` (2887 passed, 1 skipped), clippy `-D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green. Commit: `7b56ef9` (`Add the PATTERN GRID
  selector and restore CLEAR as the small spare key`).
- **Player border thinning (fifth review)** — done: `boxed::outline` (the one shared border for the mixer effect rows and
  blocks, LFO/ADSR boxes, Juno's own LFO/VCF boxes and the DEVICE/PATTERN/RANDOM sections) changed from
  `(1.5 * scale).max(1.0)` (1.5 design px / 3 physical px at 2×) to `scale.max(1.0)` (1 design px / 2 physical px at
  2×, floored at 1 px at small scales; 1.6 px at 1.6×). No other border value changed; gates `cargo nextest run
  --workspace` (2887 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green.
  Commit: `cfca97e` (`Thin the shared boxed outline to one design pixel`).
- **Task 4 (Guide, pins, help, screenshots)** — done: guide pages updated for the three-box band, `GRID`/`OCT`/`TR` selectors, `CLEAR`/CHOPPER `RESET` spare slots, `TAPE`/`STRETCH` captions and the `REPITCH`×`STRETCH` table, the top band's arrow-key tempo nudge and clear-of-screws layout, the unchanged transport row with its temporary duplication, and the unchanged `DRUMS` face (technical debt): `04-the-face`, `09-playing`, `10-performance-row`, `14-midi`, `16-sound-like-acid`, `17-trouble`, `18-a-rack-of-devices`, `20-reference`, `22-the-drum-machine`, `23-pattern-grids`, `26-the-sampler`, `27-the-poly-sampler`, `28-the-fm-machine`, `29-performance-templates`, `31-the-juno-106`, `32-the-tx81z`, `35-the-re-player`, `36-the-chopper`. `docs/guide/check.sh` pins the three boxes and titles, the BARS-style selectors and well captions (`TR`, `GRID`, `OCT`), the spare keys, `TAPE`/`STRETCH`, the four-combination table, the temporary transport duplication, the `DRUMS` exception and the top-band changes; gone guards keep the old open-middle/upper-row/left-cluster placement and retired `OCT -`/`OCT +` and `-`/`+` tempo keys out, while still-true earlier pins were kept (`62 px shared row`, STRETCH quality and stretch facts). Help-card decision: no `help.rs` change — the new layout adds no new gesture name the card lists, and the card already has under one pixel of slack at 0.65× height and a 64-character line budget; `help-card.png` was not retaken. Screenshots retaken in the phase-60b three-box session (`docs/guide/src/img/README.md` session line and rows updated): `first-sound`, `running`, `clipboard-notice`, `top-strip` (`-crop 1960x112+0+174`), `strip` (two-device, `-crop 1960x124+0+42`), `knob-row`, `step-row` (`-crop 1960x160+0+898`), `switches` (`-crop 1960x108+0+1082`), `transport` (`-crop 1960x88+0+1210`), `35-grid`, `drum-face`, `drum-playing` (`-crop 1896x606+32+453`), `sampler-face`, `sampler-lfo` (`-crop 1908x136+26+500`), `sampler-card`, `sampler-edit`, `poly-face`, `poly-roll`, `fm-face`, `fm-card`, `juno-face`, `tx81z-face`, `re-player-face`, `chopper-face`, `picker`, `device-card`, `theme-list`, `two-devices`, `mixer`, `delay-column` (`-crop 640x272+660+786`), `effect-picker`, `amp-face`, `amp-face-page2`, `compressor-face`, `compressor-face-page2`, `sidechain-card`, `vocoder-face`, `vocoder-face-page2`, `robot-face`; the unchanged opaque full-panel cards (`banks-card`, `help-card`, `kit-browser`, `mapping-card`, `performance-card`, `sample-browser`, `settings-card`) were left. All retaken images verified at 1960×1340 or the documented crop and non-black; the temporary `examples/print_rects.rs` was deleted; exact-PID kills left no `takka-acid` or `Xvfb` running. `./docs/guide/check.sh` → `guide: ok`. Commit: `f5e90b5` (`Document the three-box performance band and retake the guide screenshots`).
- **Task 5 (Review, fixes, PR)** — done: fresh independent read-only reviewer (strong tier) reviewed the full
  `origin/main...HEAD` diff against both plans/designs and AGENTS.md: **OK with notes**, no Critical or Important code
  defects. Findings acted on in `4bf63bb` (`Apply the final review findings`): **Important** — `04-the-face.md` no longer
  claims the `DEVICE`/`PATTERN`/`RANDOM` keys share the 44 px transport/switch height (it now says 42 px, the LFO dial
  visual band, keeping the `44 px` pin true); **Minor** — deleted dead `pub fn random_box::bars_layout` (tests now call
  `arrow_selector::layout`), fixed stale `panel::tempo_stepper_cells` doc (no plate/`+`/`−`), removed duplicate
  `the_save_version_is_fifty_three` pin test (existing 53 pin remains), corrected the sixth-review Progress wording for
  `Grid::previous()` (exhaustive match mirroring `next()`, not derived from `ALL`). Reviewer's non-blocking notes
  (thinned outline width / removed top-band hairlines / arrow tempo keys not shape-pinned; `perform_knob` helper lives in
  `random_box`; screenshots/process cleanup verified only from Progress) accepted as deliberate/recorded. Round-2 review
  not needed (fixes were one doc sentence, dead-code deletion, comments and a duplicate test). Gates after fixes:
  `cargo nextest run --workspace` (2886 passed, 1 skipped), clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` (`guide: ok`) all green. Branch pushed and **PR #109** opened against `main`:
  https://github.com/iansaiccount/takkaacid/pull/109 . No `takka-acid`/`Xvfb` processes left.
