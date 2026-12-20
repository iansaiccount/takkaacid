# 40.05 — one row of three effect boxes

## What is wrong today

Plan 04 gave `ADSR`, `LFO1` and `LFO2` the effect-box look, but left them on two different rows: `ADSR` alone on the
left of the band under the tone dials, and `LFO1`/`LFO2` on the left of the performance band's upper row beside the
patch select. Each row is mostly empty on its right. In `MIX` the three effect columns already fill the full width in one
row; the three face boxes should read as the same row, with `ADSR` first, then `LFO1`, then `LFO2`.

## Design

- **One row, three effect columns.** Under the tone row, the env band holds three boxes across the full content width,
  in the same `boxed::column_width(area.width())` columns the mixer's effects band uses: `ADSR` (left), `LFO1` (middle),
  `LFO2` (right). Each box is 312 × 56 design px with the mixer's 6 px column gap and is vertically centred in the 68 px
  band (6 px of air above and below). No box is wider or taller than an effects row.
- **Layout API.** `layout::KnobRows` gains `lfo: [Row; LFOS]` beside `tone` and `env`:
  - `env.area` remains the `ADSR` box and `env.cells` its four controls (`knobs[0..3]` and `right`), so the existing
    ADSR callers and hit-test geometry keep their names.
  - `lfo[0].area` is the middle box (`LFO1`) and `lfo[1].area` the right box (`LFO2`); their five cells map from
    `boxed::rects` in `LfoControl::ALL` order (shape and destination stacked at the right, rate/depth/retrig across the
    middle), exactly as plan 04's `lfo_row` did.
  - `layout::lfo_row` and `LfoRow` are removed; `row_lfo` reads `knob_rows(l.knobs.area).lfo`, and `sampler_panel::lfo_cell`
    takes the knob band area that holds the row.
- **The patch select's home.** Three full-width boxes leave no room for the patch select on the right of the box row.
  It moves into the open middle of the shared performance row (`layout::patch_cell(l.perform.area)`): the left performance
  cluster ends well before the right cluster starts, so the 98.7 × 44 design-px patch heading fits centred in that gap
  without moving any shared control. `sampler_panel::heading_cell` and `fm_panel` read that rect; the shared performance
  cells and their positions on every face are unchanged.
- **The freed upper performance row** stays empty on the sampler and FM faces too (it is already the 303's reserved upper
  row); no band height, shared-row position or panel size changes. The sampler/FM face keeps its tone row above the
  ADSR/LFO box row.
- **Guides** name the one row (`ADSR`, `LFO1`, `LFO2`) and the patch select's place in the shared performance row; no
  screenshots are retaken until the player reviews the app.

## Files and interfaces

- Create `plans/phase 40/05-one-effect-row.md` (this plan) and update `00-phase-40.md`.
- Modify `rust/crates/acid-app/src/ui/layout.rs`:
  - `KnobRows { tone, env, lfo: [Row; LFOS] }`.
  - `knob_rows(area)` lays the three boxes across the env band (`ADSR`, `LFO1`, `LFO2`) through `boxed::column_width`
    and `boxed::rects`; `env` is the first box, `lfo` the next two.
  - Add `patch_cell(perform_area) -> Rect` in the open middle of the shared performance row using `perform_cells`' two
    clusters; remove `LfoRow`/`lfo_row`.
- Modify `rust/crates/acid-app/src/ui/row_lfo.rs`: draw from `knob_rows(l.knobs.area).lfo`; unchanged box paint, ids,
  interactions, learn and tooltips.
- Modify `rust/crates/acid-app/src/ui/row_env.rs`: no visual change, keeps the first box (`rows.env`).
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs`: `lfo_cell` reads `knob_rows(area).lfo`; `heading_cell` reads
  `layout::patch_cell(area)`; draw the patch heading in `l.perform.area`; update module doc comments.
- Modify `rust/crates/acid-app/src/ui/fm_panel.rs`: draw the patch heading in `l.perform.area`.
- Modify tests and callers: `ui/{layout,knob}.rs` tests; `tests/{amp_env_live,face_groups_live,sampler_live,fm_live,
  panel_layout,performance_complete_live,patch_paging_live}.rs` (LFO cell/area calls now take `l.knobs.area`; patch
  heading tests use `layout::patch_cell(l.perform.area)`; box row tests expect `ADSR`/`LFO1`/`LFO2` across the env band).
- Docs/pins: `docs/guide/src/{04-the-face,10-performance-row,20-reference,26-the-sampler,27-the-poly-sampler,
  28-the-fm-machine}.md`, `README.md`, `docs/guide/check.sh`.

## Tests

- **Layout:** `knob_rows(l.knobs.area)` gives three equal 312 × 56 boxes at design size, in order `ADSR` left (`env.area`),
  `LFO1` middle (`lfo[0].area`), `LFO2` right (`lfo[1].area`), separated by 6 px, filling the content width and centred
  in the env band; each LFO's cells map to its box; ADSR cells stay `knobs[0..3]` + `right`; at 0.65× and 500 × 340 all
  three boxes stay inside the knob band and their cells inside them.
- **Live LFO/ADSR:** LFO shape/destination clicks, rate/depth/retrig wheels/drags, tooltips and learn still work through
  the new row; ADSR wheel/hover/learn/atomics remain green; the titles `ADSR`, `LFO1`, `LFO2` are painted in the three
  boxes; shape/destination remain stacked at the right.
- **Patch select:** the patch heading is centred in the gap between the shared performance clusters, inside
  `l.perform.area`, clear of every shared control cell; clicking it still opens the sampler/FM card on both faces and at
  the smallest window.
- **Mixer untouched:** `mixer` and `mixer_live` stay green.
- **Gates:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Non-goals

- No change to the tone row, mixer, effects rendering, shared performance controls' positions, band heights, panel
  size, ADSR/LFO behaviour or MIDI mappings.
- No screenshot retakes before the player reviews the new face.

## Tasks

1. **Layout the three boxes and patch cell.** Extend `KnobRows` and `knob_rows` to put `ADSR`, `LFO1`, `LFO2` across the
   env band; add `patch_cell` in the shared performance row; remove `lfo_row`/`LfoRow`; update `row_lfo`, `row_env`
   callers, `sampler_panel`/`fm_panel` heading and LFO cell helpers.
2. **Update tests and docs.** Rewrite layout/face/LFO/patch tests for the one row and patch position; update guide prose
   and check pins; run all four gates.
3. **Commit and check in.** Commit locally, leave screenshots for player review, and report the patch-select ruling.

## Progress

- [x] **Task 1 — one row and patch cell.** `layout::KnobRows` now carries `tone`, `env` (`ADSR`, first box) and `lfo: [Row; LFOS]`
  (`LFO1`, `LFO2`), all three full-width 312 × 56 boxes across the env band via `boxed::column_width`/`boxed::rects`.
  `layout::patch_cell` puts the patch select in the open middle of the shared performance row, and `lfo_row`/`LfoRow` are
  removed. `row_lfo` reads the new LFO rows; `row_env` keeps the first box. `sampler_panel::heading_cell` and the draw
  calls in `sampler_panel`/`fm_panel` use `l.perform.area`.
- [x] **Task 2 — tests, guide and gates.** Updated layout tests (three boxes in order `ADSR`, `LFO1`, `LFO2`, gap 6,
  centred in the env band; LFO cell mapping; patch cell between the performance clusters and clear of every shared cell),
  plus `amp_env_live`, `face_groups_live`, `sampler_live`, `fm_live`, `panel_layout`, `performance_complete_live` and
  `patch_paging_live` call sites. Guide/README/check pins now describe the one row and the patch select's new place.
  All four gates green on the working tree: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh`.
- [x] **Screenshots.** Player approved the face; all stale pictures were retaken on 2026-12-20 on fresh `Xvfb :181`
  (`2000x1400`, window `1960x1340`, 2× software GL) with fresh `/tmp/takka-guide-40-final-*` data directories: the acid
  face/crops, drum face, kit card, mixer/effect picker/sidechain, sampler face + ADSR/LFO crop + card + edit, poly face +
  roll, FM face + card. `docs/guide/src/img/README.md` records the new states, crops and the shared-row patch-heading
  coordinate 1159,802. `./docs/guide/check.sh` green.
- [x] **Branch review (independent subagent, full `main...HEAD` diff).** Verdict: one P1 and several P2s; all acted on:
  - **P1 fixed — neutral toggle during FM VCA release.** `FmVoice::apply_amp_env` now key-ups an active-VCA-released DX7
    note when returning to neutral, retires a voice whose VCA release already reached Idle instead of resurrecting the
    note, and keeps bypass for a releasing neutral DX7 tail when activating the VCA mid-release; `start_voice` re-syncs
    the voice's VCA mode. Added core regressions: `fm_switching_to_neutral_during_a_vca_release_hands_the_tail_to_the_dx7_envelope`,
    `fm_switching_to_active_during_a_neutral_release_keeps_the_dx7_tail`, `fm_active_vca_zero_release_is_an_immediate_fade`.
  - **P2 fixed:** SHUFFLE learn outline/pick rect restored to the full dial cell; amp-envelope tooltip uses the edited
    value same frame; dead `AMP_ENV_COUNT` now sizes the env cell list; `SavedTarget::AmpEnv` byte pin test
    (`saved_amp_env_control_bytes_are_pinned`); duplicate `face`/`showing` test builders centralized in
    `tests/common/mod.rs`; doc/comment drift fixed in layout/sampler/fm docs, guide 20 and README, with the FM neutral
    guide wording naming `ATTACK`/`SUSTAIN`/`RELEASE`.
  - No findings left open. Ruling recorded for the reviewer: the patch select moved from the LFO row's far right into the
    open middle of the shared performance row, because three full-width boxes leave no room for it in the box row; shared
    controls did not move.
- [ ] **PR and CI.** Push the reviewed branch, update PR #81 and wait for CI green.
