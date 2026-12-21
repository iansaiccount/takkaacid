# 40.02 — Grouped LFO / ADSR / AUTO face layout

## What is wrong today

The ADSR row is four equal cells spread across the whole knob band, so the four dials sit far apart and read as a
continuation of the tone row rather than as one machine envelope. The LFO row has no visual separation between LFO1,
LFO2 and the patch select, its three dials are 48 px (larger than the ADSR's 42 px), and the patch select sits at the
left of the row. On the shared performance row, `SHUFFLE` is mixed in with the dials that randomise the next roll while
`RANDOM` sits with the octave and clear keys; the row's keys and dials are visually taller than the LFO/ADSR controls.

The approved visual target is the static mockup at `.superpowers/phase41-ui-mockup.html` (git-ignored review scratch):
- `ADSR` is a thin bordered group with a legend, left-aligned, containing four 42 px dials.
- `LFO1` and `LFO2` are left-aligned bordered groups with matching legends, with their 42 px dials and 52 px keys.
- The patch select button moves to the far right of the LFO row.
- `SHUFFLE` moves to the left performance cluster (the old `RANDOM` slot); `RANDOM` moves to the right cluster's old
  `SHUFFLE` slot, inside a thin bordered `AUTO` group with `50%` and `CHROM`.
- Performance-row controls are 52 px high (42 px dials), matching the LFO/ADSR controls.
- The acid face keeps the shared performance row changes; the drum face is unchanged.

## Design

### Geometry

All new group boxes use the same 62 design-px height and the same thin border/legend treatment, with 4 design-px
horizontal padding and 5 design-px top/bottom padding around 52 design-px controls. The env row remains the band's
bottom 68 design px (176 − 102 tone − 6 gap); the ADSR box is 62 design-px high, centred in it (3 px top/bottom).

- `ADSR`: box starts at the knob band's left edge, width equal to one LFO section box; four cells inside at 42 px
  dials (`knob::small_face`), all left-grouped with the rest of the row empty.
- `LFO` row (`perform_top`): two equal section boxes starting at the row's left edge, separated by a 10 design-px gap,
  with the patch select button at the far right (98.7 design-px wide, 52 px high, vertically centred). Each section has
  its five controls in `LfoControl::ALL` order; shape/dest keys are 52 px high and the three dials use the same 42 px
  `small_face` as ADSR.
- Shared performance row (`perform.area`): the left cluster is `OCT -`, octave readout, `OCT +`, `CLEAR`, `SHUFFLE`;
  the right cluster is `RANDOM`, `50%`, `CHROM` inside a right-aligned AUTO box (252 design px wide, same 62 px height
  as the other groups). The left keys/well and AUTO key are 52 px high; all dials use the 42 px `small_face`. The
  control layout cells remain full row height so `small_face` can centre its 42 px dial plus 10 px caption, and
  `layout::control_rect(cell)` gives the 52 px hit/draw rect for keys and learn outlines.

The existing patch/LFO/ADSR/performance control egui ids stay unchanged: `sampler-lfo-*`, `fm-lfo-*`,
`sampler-amp-knob-*`, `fm-amp-knob-*`, `octave-down`, `octave-up`, `clear-pattern`, `shuffle`, `density`, `scale`,
`randomise`, `sampler-zone`, `fm-algo`, etc. Moving `SHUFFLE`/`RANDOM` changes their row cells, not their names.

### Drawing

A new `ui/group.rs` owns the one thin-border-with-legend painter: border in the palette's dim silkscreen stroke,
rounded corners, legend text in the palette's silkscreen, measured with `layout_no_wrap` and painted over a small
`panel`-coloured gap in the top border. All four groups use it, so legend height, inset and vertical placement cannot
drift. `row_env` draws `ADSR` around `rows.env.area`; `row_lfo` draws `LFO1`/`LFO2`; `row_perform` draws `AUTO`.

The duplicated LFO drawing blocks in `sampler_panel.rs` and `fm_panel.rs` are extracted into `ui/row_lfo.rs` (the same
shared-row pattern as `row_env`/`row_perform`). It takes the id prefix (`"sampler-lfo"` / `"fm-lfo"`), so existing
egui ids, learn-pick ids and tooltips stay the same. The patch heading remains per-face (`draw_heading`), now called
with the far-right `heading_cell`.

`knob::env_face` is generalised to `knob::small_face` (same 42 px face height) and used by ADSR, LFO and performance
dials; `knob::row_dial` is removed once it has no callers. `transport::transport_button_fitted` and `switch_key`
continue to draw the keys, now with `layout::control_rect` rects where the mockup has 52 px keys.

## Files and interfaces

- Modify `rust/crates/acid-app/src/ui/layout.rs`:
  - constants for group height 62, control height 52, group horizontal/vertical padding (4/5), LFO section gap 10,
    patch width 98.7, AUTO width 252;
  - `pub struct LfoRow { heading: Rect, sections: Vec<Rect>, cells: Vec<Rect> }` and
    `pub fn lfo_row(area: Rect) -> LfoRow`;
  - `pub fn control_rect(cell: Rect) -> Rect` (52/62 of the cell height, centred);
  - `pub fn perform_auto(area: Rect) -> Rect`;
  - change `knob_rows` so `env.area` is the left-aligned ADSR group (62 design px high, width equal to an LFO
    section) and `env.cells` are the four full-height cells inside it;
  - change `perform_cells` to the left 5-cell cluster + the 3 AUTO cells in `Perform::ALL` order, full row height.
- Modify `rust/crates/acid-app/src/ui/knob.rs`: replace `env_face` with `small_face`, remove `row_dial`; keep
  `tone_face_in`/`env` sizing tests and add small-face fit tests.
- Create `rust/crates/acid-app/src/ui/group.rs`: `pub fn frame(painter: &Painter, rect: Rect, legend: &str, scale: f32,
  p: &Palette)` and its geometry/legend helpers.
- Create `rust/crates/acid-app/src/ui/row_lfo.rs`: `pub(super) fn draw(state: &mut PanelState, shared: &SharedState,
  ui: &mut Ui, l: &PanelLayout, s: f32, p: &Palette, id_prefix: &'static str)`; owns both LFO groups, control drawing,
  learn/hover/tooltip paths and heading-cell placement.
- Modify `rust/crates/acid-app/src/ui/perform.rs`: `LEFT = [OctaveDown, OctaveReadout, OctaveUp, Clear, Shuffle]`,
  `RIGHT = [Randomise, Density, Scale]`, `ALL = LEFT ++ RIGHT`, exhaustive `in_the_left_cluster`; comments updated.
- Modify `rust/crates/acid-app/src/ui/row_perform.rs`: draw AUTO group, use `control_rect` for keys/wells and
  `small_face` for SHUFFLE/density/scale; SHUFFLE now from the left cluster, RANDOM from AUTO.
- Modify `rust/crates/acid-app/src/ui/row_env.rs`: draw ADSR group frame, use `small_face` with the env group cells.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` and `ui/fm_panel.rs`: remove duplicated LFO drawing, call
  `row_lfo::draw(..., "sampler-lfo" | "fm-lfo")`, use far-right `heading_cell`; update public helpers
  `lfo_cell`, `heading_cell`, `env_cells`/`tone_cells` to delegate to `layout`; remove `lfo_row_cells`/`lfo_row_len`
  and update callers/tests to `layout::lfo_row`.
- Modify `rust/crates/acid-app/src/ui/mod.rs`: register `group` and `row_lfo`.
- Modify tests: `rust/crates/acid-app/tests/{amp_env_live,face_groups_live,sampler_live,fm_live,panel_layout}.rs`,
  `rust/crates/acid-app/src/ui/{layout,perform,knob,group,row_lfo}.rs` test modules, plus any test that used
  `lfo_row_cells` or `knob::env_face`.
- Modify docs: `docs/guide/src/{10-performance-row,20-reference,26-the-sampler,27-the-poly-sampler,28-the-fm-machine}.md`,
  and `docs/guide/check.sh` pins for the new group labels/positioned controls. Guide images are **not** retaken until
  the player reviews the app.

## Tests

- **Layout tests (`ui/layout.rs`):**
  - ADSR box is left-aligned (`left == knob band left`), 62 design px high, vertically centred in the env band, and
    the same width as an LFO section; its four cells are 62 px high, equal, inside the box, and the area to its right
    is empty. `small_face` on every env cell gives a 42 px dial at 1× and still fits at 0.65×.
  - LFO row: two equal section boxes start at the row's left edge with a 10 px gap; `sections[0].left == area.left`;
    heading is at the far right (`heading.right == area.right`, 52 px high, centred); cells stay inside each section
    and do not overlap; shape/dest cells' `control_rect` is 52 px high.
  - Performance row: left cluster has 5 cells starting at the row's left edge; `perform_auto` is right-aligned and
    252 design px wide; right cells (RANDOM, density, scale) are inside AUTO; `control_rect` on key cells is 52 px;
    `small_face` on dial cells gives 42 px; all cells stay inside the row at 0.65×.
  - Existing geometry invariants (bands ordered, frames, 7 tone cells, 16 step keys, performance band rows) remain.
- **Catalogue tests (`ui/perform.rs`):** `LEFT` contains Shuffle and not Randomise; `RIGHT` contains Randomise,
  Density, Scale; `ALL` is `LEFT ++ RIGHT`; `perform_cells` has one cell per control and the left cluster reaches the
  left wall while the AUTO group reaches the right wall.
- **Knob tests (`ui/knob.rs`):** `small_face` gives the 42 px ADSR/LFO/performance dial at design size, scales down
  inside a 62 px cell at 0.65×, and `tone_face_in` stays the acid geometry.
- **Group painter tests (`ui/group.rs`):** the frame geometry/legend placement is identical for a 62 px LFO/ADSR/AUTO
  rect; border stays inside the rect; legend text is ASCII and measured; no font glyphs.
- **Live panel tests (`tests/face_groups_live.rs`):** on SAMPLER, POLYSAMPLER and FM the face paints `ADSR`, `LFO1`,
  `LFO2` and `AUTO`; on ACID it paints `AUTO` but not `ADSR`/`LFO1`/`LFO2`; on DRUMS it paints none of them. The
  existing `SHUFFLE` cell on the left changes swing, the `RANDOM` cell inside AUTO randomises the pattern, and the
  patch heading at the far right opens the patch card on sampler/FM.
- **Existing live/geometry tests updated:** `amp_env_live` uses `small_face` and the grouped ADSR geometry;
  `sampler_live`/`fm_live` fit tests use new LFO row layout and still click every control at design size and 0.65×;
  all other controls keep their existing egui ids and learn targets.
- **Gates:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`. No audio-path allocation/lock changes; no save-file changes.

## Non-goals

- No change to the acid tone row, drum face or drum kit; no change to ADSR audio, save format, MIDI learn targets or
  shipped templates.
- No new font glyphs or icons; borders/legends are ASCII text and egui strokes.
- No retake of guide screenshots until the player manually reviews the changed app; screenshot retakes follow the
  existing `docs/guide/src/img/README.md` recipe after approval.
- No layout changes to the top strip, tone row, step row, switch row or transport row.

## Tasks

1. **Plan and geometry.** Create this plan; implement `layout` group/section/control rects and `perform` catalogue
   reorder first, with failing layout/catalogue tests and the existing tests updated.
2. **Group painter and small faces.** Add `ui/group.rs`, rename `env_face` to `small_face`, remove `row_dial`, update
   ADSR/LFO/performance dial callers and unit tests.
3. **LFO row extraction and panel wiring.** Create `ui/row_lfo.rs`; wire sampler/FM, move the patch select to the
   right, draw ADSR/LFO/AUTO group frames, move SHUFFLE/RANDOM, and make the 52 px key rects.
4. **Panel coverage, docs and review check-in.** Add/update live and unit tests, update guide text (`check.sh` pins),
   run all gates, then stop and ask the player to review the app before retaking any guide screenshots.
5. **Screenshots and publish (after player approval).** Retake every affected guide screenshot through the documented
   Xvfb/Xvfb-display check recipe, update `docs/guide/src/img/README.md`, rerun gates, commit/push/PR and wait for CI.

## Progress

- **Plan written; approved mockup reference:** `.superpowers/phase41-ui-mockup.html`. The player approved the visual
  direction and asked for a check-in before guide screenshots are retaken.
- **Tasks 1–3 complete (2026-12-20):**
  - `layout::lfo_row`/`control_rect`/`perform_auto`/`knob_rows` now place the ADSR box left-aligned at one LFO section's
    width, LFO1/LFO2 boxes on the left with the patch select at the far right, and the AUTO group right-aligned; the
    `Perform` catalogue has `SHUFFLE` in `LEFT` and `RANDOM` leading `RIGHT`.
  - `ui/group.rs` draws one thin bordered fieldset with measured legend for `ADSR`, `LFO1`, `LFO2` and `AUTO`;
    `knob::env_face` became `small_face` (42 px dial, zero cell shrink so 62 px group cells centre it), and `row_dial`
    was removed.
  - `ui/row_lfo.rs` owns both LFO groups (same existing `sampler-lfo-*`/`fm-lfo-*` ids and learn targets);
    `row_env` and `row_perform` draw their group frames and 52 px key rects; the sampler/FM patch heading is at the far
    right. Existing tone/selector/LFO/performance/ADSR ids are preserved.
  - Tests added/updated: three layout/catalogue tests, knob small-face test, group painter test, `tests/face_groups_live.rs`
    (legends on each face, border geometry, moved SHUFFLE/RANDOM behaviour, far-right patch select), `amp_env_live`,
    `panel_layout`, `sampler_live` fit checks and `shortcuts_live` control rects. `cargo test --workspace`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `./docs/guide/check.sh` all green.
  - Guide text updated in `04-the-face`, `10-performance-row`, `20-reference`, `26-the-sampler`,
    `27-the-poly-sampler`, `28-the-fm-machine`, `README.md` and `docs/guide/check.sh` pins; **guide screenshots were not
    retaken** and await player review as requested.
- **Superseded detail by plan 03:** the `AUTO` border/legend was removed and rectangular keys became 44 px at the player's
  follow-up review.
- **Awaiting player manual review before Task 5 (screenshot retakes, image README, final gates and PR).**
