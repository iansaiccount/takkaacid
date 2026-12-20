# 40.04 — LFO and ADSR boxes in the effects style

## What is wrong today

The ADSR and LFO1/LFO2 boxes still use a fieldset-style legend on the top border, 42 px dials, and a horizontal row of
controls. The effects band in `MIX` (`mixer_panel::band_rects`, `knob_cell`, `paint_key`, `draw_row_heading`) already
has a compact boxed language: a thin rectangular outline, a title in the top-left, three small dials, and a right-hand
column of stacked keys (or a single key). The face has two independent drawings for what should be one box idiom.

The player asked for the same effect-box look on `LFO1`, `LFO2` and `ADSR`:
- thin border + title inside the box (`LFO1`, `LFO2`, `ADSR`), no top-border legend;
- LFO1/LFO2: the shape and destination keys stacked vertically at the right end, like the reverb's `ON`/`SEND` pair;
- ADSR: `ATTACK`/`DECAY`/`SUSTAIN` as the three middle dials and `RELEASE` in the right-hand column where the stacked
  keys would be;
- boxes the same size as an effect row (312 × 56 design px at the design panel size);
- reuse the effect box rendering/geometry code so future changes apply to both surfaces.

## Design

### Shared boxed-control module

Create `ui/boxed.rs` owning the effect-row layout and painting previously embedded in `mixer_panel.rs`:

- `pub const BOX_HEIGHT: f32 = 56.0` design px.
- `pub fn column_width(area_width: f32) -> f32`: `(area_width - 2 * theme::GAP) / 3`, so an effect column and an
  LFO/ADSR box are the same width (312 design px on the 948-px content width). The mixer's column gap is unscaled in its
  existing geometry, so the shared helper keeps that exact arithmetic.
- `pub struct Rects { pub cell: Rect, pub inner: Rect, pub heading: Rect, pub knobs: [Rect; 3], pub keys: [Rect; 2],
  pub key: Rect, pub right: Rect, pub extras: [Rect; 2] }` and `pub fn rects(cell: Rect) -> Rects`.
  It carries the current effect geometry unchanged: 3 design-px padding, 30 % heading, 38 design-px right key column,
  three knob cells, stacked `keys` with the same 2-px gap and 2-px top, one centred `key` for non-split rows, `right`
  as the full inner-height right column, and the two `extras` under the heading.
- `pub fn outline(painter, rect, scale, palette)`: the mixer's 1.5-scaled thin block line.
- `pub fn heading(painter, heading_rect, title, subtitle, scale, palette)`: the mixer's 10 px monospace title at the
  top-left with fitted width and optional dim subtitle; LFO/ADSR pass no subtitle.
- `pub fn paint_knob(painter, rect, label, value, scale, palette)`: the mixer's circle/pointer/caption painter (30 design
  px dial, 9 px monospace caption shrunk to fit the cell so long LFO/ADSR labels such as `RETRIG OFF` stay whole,
  never an ellipsis).
- `pub fn paint_key(painter, rect, caption, lit, scale, palette)`: the mixer keycap painter with its 9 px caption
  shrunk to fit narrow stacked keys (`ENV MOD`).
- `pub fn dial(ui, rect, id, label, value: &mut f32, scale, palette) -> Response`: the effect look with the existing
  face-dial interaction (vertical drag, shift-fine, wheel, double-click centre), used by LFO and ADSR dials.

`mixer_panel.rs` keeps its own interaction/range/snap/tooltip logic in `knob_cell`, but paints through
`boxed::paint_knob`; its `band_rects` builds each `ColumnRects` from `boxed::rects`; `block_outline`, `paint_key`, and
`draw_row_heading` delegate to the shared module. The refactor must leave the mixer's geometry and pixels unchanged.
Remove `ui/group.rs` and its fieldset legend painter once LFO/ADSR no longer use it.

### LFO and ADSR boxes

- `layout::lfo_row` returns two boxes of `boxed::column_width` × 56 design px, left-aligned at the row's left edge with
  the normal `theme::GAP` between them; LFO1 is the left box, LFO2 the right. The patch select remains a 44 px button
  at the far right. Each LFO's cells map from `boxed::rects`: shape key `keys[0]`, destination key `keys[1]` (stacked,
  shape above destination), and `knobs[0..3]` = `RATE`, `DEPTH`, `RETRIG`. `lfo_cell` keeps its name and returns those
  rects so existing click tests address the same controls.
- `layout::knob_rows`'s env group is one box of the same width × 56 design px, left-aligned and vertically centred in
  the 68 px env band; its `cells` map to `knobs[0]` (`ATTACK`), `knobs[1]` (`DECAY`), `knobs[2]` (`SUSTAIN`) and
  `right` (`RELEASE`). `env.area` is the box cell.
- `row_lfo` draws `boxed::outline` + `boxed::heading("LFO1"/"LFO2", "")`, dials through `boxed::dial`, and shape/dest
  keys through `boxed::paint_key` with their current click/cycle/learn/hover behavior and their existing egui ids
  (`sampler-lfo-*` / `fm-lfo-*`; keys keep `ui.scope_id().with(id)`), and tooltips.
- `row_env` draws `boxed::outline` + `boxed::heading("ADSR", "")`, four `boxed::dial`s (the fourth in `right`) with
  existing `sampler-amp-knob-*` / `fm-amp-knob-*` ids, tooltips, learn outlines/picks and atomic publishes.
- Performance-row dials and 44 px keys are unchanged; the 30 px effect dials are only for the LFO/ADSR boxes.
- Guide text updates the LFO/ADSR descriptions to the boxed effect style; no screenshots until player review.

## Files and interfaces

- Create `rust/crates/acid-app/src/ui/boxed.rs` (geometry, outline, heading, knob/key painters, `dial`).
- Modify `rust/crates/acid-app/src/ui/mod.rs`: register `boxed`, remove `group` once unused.
- Modify `rust/crates/acid-app/src/ui/mixer_panel.rs`: `band_rects` calls `boxed::rects`/`boxed::column_width`,
  `knob_cell` paints via `boxed::paint_knob`, `paint_key`/`block_outline`/`draw_row_heading` delegate to `boxed`
  (`heading` keeps the existing row-prefix/subtitle behavior); remove duplicated constants/geometry/painting.
- Modify `rust/crates/acid-app/src/ui/layout.rs`: LFO row boxes (`sections`) and ADSR group use `boxed::column_width`
  and box cells; `LfoRow` gains the two box cells/sections; `knobs`/`cells` map to box controls; tests updated.
- Modify `rust/crates/acid-app/src/ui/row_lfo.rs`, `ui/row_env.rs`: draw boxed outlines/headings and use `boxed::dial`/
  `paint_key`; remove `group` frame calls and `knob::small_face` from these rows.
- Modify `rust/crates/acid-app/src/ui/group.rs`: delete.
- Modify tests: `acid-app/tests/{amp_env_live,face_groups_live,sampler_live,fm_live,panel_layout}.rs`,
  `acid-app/src/ui/{boxed,layout,knob,mixer_panel}.rs` tests as needed; update LFO order test to assert rate/depth/retrig
  left-to-right and shape/destination stacked at the right; update amp-env geometry tests from `small_face` to the box
  rects while keeping the wheel/hover/interaction assertions.
- Docs: `04-the-face`, `10-performance-row`, `20-reference`, `26-the-sampler`, `27-the-poly-sampler`,
  `28-the-fm-machine`, `README.md`, `docs/guide/check.sh` pins for the boxed style and titles; keep the FM release and
  44 px key notes from plan 03. No screenshot retakes before the player checks in again.

## Tests

- **Shared box geometry:** a `boxed::rects` cell of 312 × 56 has a 3 px inner inset, a 30 % heading, three equal knob
  cells, a 38 px right column with two stacked keys and a full-height right rect; `outline`/`heading`/`paint_knob`/
  `paint_key` paint the same shapes the mixer tests already verify; the mixer's `band_rects` geometry is unchanged.
- **LFO layout/live:** across sampler/poly/FM, the two LFO boxes are effect-sized (312 × 56) and left-aligned; their
  titles `LFO1`/`LFO2` are painted inside the boxes; shape/destination keys are stacked at the right (same x, shape
  above destination); rate/depth/retrig dials remain left-to-right and still click/wheel/cycle/learn; all existing LFO
  ids and tooltips work; the patch select remains at the far right.
- **ADSR layout/live:** the ADSR box is effect-sized and left-aligned in the env band; `ATTACK`/`DECAY`/`SUSTAIN` are
  in the middle dial cells and `RELEASE` is in the right column; wheel/drag/hover/learn still write the four atomics;
  the existing hover titles and values still show; no `small_face` geometry expectation remains for ADSR.
- **No regression:** all mixer tests keep passing; face-group tests expect `ADSR`/`LFO1`/`LFO2` titles and their box
  borders at the new rects, no AUTO group; full workspace tests, clippy `-D warnings`, fmt and guide check green.
- **Guide:** pages name the effect-style boxes and stacked buttons/right-hand `RELEASE`, with `check.sh` pins; `./docs/guide/check.sh` green.

## Non-goals

- No change to mixer audio, effect kinds, routing, mixer geometry or strip/normal controls.
- No change to performance-row dials or 44 px keys, step keys, top strip, cards or drum face.
- No screenshot retakes before the player's manual review.

## Tasks

1. **Extract boxed module and refactor mixer to it.** Create `ui/boxed.rs`, move geometry/painters out of `mixer_panel`,
   keep every mixer test and visual geometry unchanged; add shared box tests.
2. **LFO and ADSR boxes.** Update layout mapping and `row_lfo`/`row_env` to draw the boxed style with stacked LFO keys
   and the ADSR fourth knob at the right; remove `group.rs`; update panel/geometry/LFO-order tests.
3. **Docs, gates and review check-in.** Update guide text and pins, run all four gates, commit locally, and ask the
   player to review before retaking screenshots.

## Progress

- [x] **Task 1 — shared `ui/boxed.rs` and mixer refactor.** Extracted `column_width`, `rects`, `outline`, `heading`,
  `paint_knob`, `paint_key` and `dial` from `mixer_panel`; `band_rects`, `knob_cell`, `paint_key`, `block_outline` and
  `draw_row_heading` now delegate to `boxed`. Mixer tests (`mixer`, `mixer_live`) remain green and the band geometry is
  unchanged. Added `boxed` geometry tests. Caption fitting shrinks the font instead of using `text::fit`'s ellipsis so
  `RETRIG OFF` and `ENV MOD` stay whole (the no-font-glyph rule and existing painted-text tests).
- [x] **Task 2 — LFO/ADSR boxes.** `layout::lfo_row` and `knob_rows().env` now use 312 × 56 effect-sized box cells; LFO
  headings/boxes, three dials and stacked shape/destination keys; ADSR heading, three middle dials and `RELEASE` in the
  full right-hand column. `row_lfo`/`row_env` draw through `boxed`, preserving ids, click/wheel/drag, learn and tooltips;
  `ui/group.rs` deleted. Updated layout, knob, amp-env, LFO-order, panel-layout and face-group tests, including title
  placement inside the boxes and border-stroke colour.
- [x] **Task 3 — docs and gates.** Updated guide pages `04-the-face`, `20-reference`, `26-the-sampler`,
  `27-the-poly-sampler`, `28-the-fm-machine`, README and `docs/guide/check.sh` pins/guards for the effect-style boxes,
  stacked LFO buttons and right-hand `RELEASE`. Gates green on this working tree:
  `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.
- [ ] **Screenshots and player review.** No guide screenshot retaken; plan 02/03/04 face changes still await the player's
  manual review before any retake. Branch review and push follow that check-in.
