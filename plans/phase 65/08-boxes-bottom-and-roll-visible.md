# Performance boxes always at the drum band, keyboard/roll moved up, roll keeps boxes, aligned spares — plan 08

> Follow-up to plans [`01`](01-ux-tidy-up.md)–[`07`](07-mute-solo-clicks.md), requested by the player during the layout
> review. Branch `ux-tidy-up`; no push to `main`. Screenshots stay on hold until the player checks in/approves the new
> layout; after approval the guide pictures are retaken again.

## What is wrong today

- `DEVICE`, `PATTERN` and `RANDOM` sit at `y 327..439` on non-drum faces and only at `layout::drum_boxes`
  (`y 499..611`) on drums. There is an 88 px empty band under the non-drum step row.
- When the mini piano roll is clicked (`state.roll`, `roll_open`), `draw_panel` draws only `roll::draw` over
  `roll_area` (`y 151..529`) and skips the three boxes, so they disappear while the editor is open.
- In the large boxes the bottom-left spare keys (`COPY`/`PASTE`/CHOPPER `RESET`, `RANDOM` mode/`SWAP RESET`, drum
  `RESET`) bottom out at `outer.bottom - 4` design px while the bottom-row large keys (`CLEAR`/`REVERSE`, `NOW`/`SWAP`,
  device face keys) are centred in the 62 px shared row and bottom out at `outer.bottom - 10` (42 px keys in 62 px row).
  The player wants the bottom borders aligned.

## Design

### Bands and box placement

- Keep the panel 980 × 670 and the bottom action row at `617..649`. New five `BANDS_PX` (top to bottom):
  - top `(87, 143)` (unchanged)
  - knobs `(151, 315)` (unchanged)
  - **steps** `(409, 489)` — the keyboard / mini piano roll moves up 40 design px, keeps its 80 px height, and ends
    10 px above the boxes, the same 10 px gap the drum grid keeps above the boxes;
  - **perform / boxes** `(499, 611)` — the three boxes always live here, identical to `drum_boxes(l)` (112 px, 6 px above
    the action row);
  - actions `(617, 649)` (unchanged).
- `layout()` maps band 2 to `l.steps` and band 3 to `perform_rows` → `l.perform_top`/`l.perform`; `PERFORM_BAND_HEIGHT`
  is derived from `BANDS_PX[3]` (112) and `STEP_BAND_HEIGHT` from `BANDS_PX[2]` (80). `drum_boxes(l)` returns
  `l.perform_top.union(l.perform)` (the same `499..611` at design), so drums and every other face share one band.
- `section_box::section(l, column)` lays sections in `drum_boxes(l)`; `device_box`/`pattern_box`/`random_box` stop
  choosing a band by kind (both branches are now the same) and use `layout::drum_boxes(l)`/`section_box::section`
  unconditionally. Box-internal geometry is unchanged.
- `roll_area(l)` stays `knobs.area.top` to `steps.bottom` → `151..489` at design (338 px tall), which now stops above
  the boxes. There is no change to `roll` layout maths.
- **Roll editor keeps the boxes:** the `roll_open` branch of `draw_panel` draws `roll::draw` over `roll_area` and then
  calls `row_perform::draw(state, shared, ui, &l, s, p)`. The boxes remain visible, interactive and hit-testable while
  the mini roll is expanded; `face::step_row` remains skipped while roll is open. (On drums the grid and boxes already
  coexist; mixer/timeline are separate full views and unchanged.)
- All faces keep their existing faces/controls; only the band positions and roll-open box draw change.

### Bottom-left spare alignment in the large boxes

- The large boxes' bottom-row keys are 42 design px tall centred in the 62 px shared row, so their bottom is
  `outer.bottom - (PERFORM_ROW_HEIGHT - boxed::DIAL_BAND_HEIGHT)/2` = `outer.bottom - 10` design px (unchanged).
- Move the **section boxes' spare keys** up so their bottom border shares that line:
  - add a `pub(super)`/`pub` bottom-inset parameter helper in `boxed` (e.g. `spare_key_at`/`spare_keys_at`) so effect
    boxes keep `boxed::SPARE_BOTTOM_INSET = 4` (and the mixer lock-row inset stays 4), while
    `section_box::section_in` and `random_box`'s heading spares use the 10 design px bottom inset above.
  - `section_box::section_in` spares (`COPY`/`PASTE`/CHOPPER `RESET`) and `random_box` mode/`SWAP RESET`/drum `RESET`
    keys therefore bottom-align with `CLEAR`/`REVERSE`, `NOW`/`SWAP` and the device face keys; no change to their
    width/height (26.6 × 18 design px) or top anchoring.
  - Effects-box/LFO/mixer spare keys and their 4 px inset are untouched.

### Guide and pins

- Update guide prose/pins for: five bands with the boxes at `499..611` on every face, keyboard/mini roll moved up to
  `409..489`, 10 px gap above the boxes, expanded roll editor keeping the boxes visible, and the aligned spare-key
  bottom in the large boxes. Check `04-the-face`, `10-performance-row`, `18-a-rack-of-devices`, `20-reference`,
  `22-the-drum-machine`, `24-the-mixer`, `26-the-sampler`, `27-the-poly-sampler`, `28-the-fm-machine`,
  `30-song-and-timeline`, `32-the-texzy`, `35-the-re-player`, `36-the-chopper`, `37-the-ceazy`, `38-the-corgy`,
  `docs/guide/check.sh` pins/gone guards. Screenshots and `img/README.md` stay untouched until the player approves
  the layout.

## Tests

- `ui/layout.rs` / `tests/panel_layout.rs`: five bands order/top-bottom (`top 87..143`, `knobs 151..315`,
  `steps 409..489`, `boxes 499..611`, `actions 617..649`); `steps.bottom == drum_boxes.top - 10`; boxes band equals
  `l.perform_top.union(l.perform)` and `drum_boxes(l)`; `roll_area` is `151..489`, contains knobs+steps and does not
  intersect boxes/actions; bands clear screws at 0.65×/1.0×/1.6×.
- `ui/section_box.rs`, `ui/device_box.rs`, `ui/pattern_box.rs`, `ui/random_box.rs`, `tests/*_live.rs`: box layouts
  at the new band; live tests deriving rects from layout still pass; add a live test on a roll face (e.g.
  PolySampler) that clicking the mini preview expands the roll while `DEVICE`, `PATTERN`, `RANDOM` titles/controls stay
  painted and interactive (e.g. clicking a box control while roll is open works); update the existing
  `grid_and_paste_while_the_roll_is_open_are_undoable` if grid is now directly clickable.
- Spare alignment tests: `section_box` spares bottom == large key bottom (outer.bottom - 10 design px) on every face;
  `pattern_box_live` COPY/PASTE/RESET bottom aligns with CLEAR/REVERSE; `random_box_live` mode/SWAP RESET/RESET bottom
  aligns with NOW/SWAP; effect-box spares and mixer lock inset remain 4 design px.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`. No screenshots until the player approves the layout.

## Task list

- [x] **Task 1:** Reflow layout bands (steps up, boxes always at drum band), make box layouts unconditional, draw
  `row_perform` in the roll-open branch; update all layout/face tests and add the roll-open boxes test; run gates;
  update Progress; commit `feat(ui): place the performance boxes at the drum band on every face`.
- [x] **Task 2:** Align the large boxes' spare-key bottoms with the bottom-row large keys (10 design px inset in
  section boxes/random box, effect/mixer spares stay 4); update tests; run gates; update Progress; commit
  `fix(ui): align section spare keys with the bottom row keys`.
- [x] **Task 3:** Update guide prose and `docs/guide/check.sh` pins/gone guards for the new band positions, roll-open
  boxes and spare alignment; run `./docs/guide/check.sh` + gates; update Progress; commit
  `docs: guide and pins for the bottom boxes layout`. Then check in with the player before retaking screenshots.

## Player follow-up — taller mini piano roll

The player asked after Task 3: "the mini piano roll should be taller now (piano roll before we click it). It should
expand so the bottom border distance from the DEVICE, PATTERN etc should match the top border distance to the ADSR,
LFO1 etc.. We will work on what needs to appear for the monophonic synths there in the next phase."

- Keep `l.steps` at `409..489` (80 px) for the monophonic acid/sampler step keyboard; the monophonic space is next
  phase's work.
- Add `layout::roll_preview_band(l) -> Rect` for the roll faces' mini preview: full content width, from
  `l.knobs.area.bottom() + gap` to `l.steps.bottom()`, where `gap = drum_boxes(l).top() - l.steps.bottom()` (10 design
  px). At design that is `y 325..489` (164 px tall): its bottom gap to the boxes (`499 - 489 = 10`) equals its top gap
  to the ADSR/LFO box row (`325 - 315 = 10`). It scales with the band unit at 0.65×/1.6×.
- `face::step_row` calls `roll::preview` with `roll_preview_band(l)` instead of `l.steps` on the roll faces; mono
  step keys keep `l.steps`. The expanded roll editor `roll_area` stays `151..489` and the boxes stay visible.
- Update `layout`/panel tests and a live roll test for the preview geometry (equal 10 px top/bottom gaps, height 164 at
  design); update guide prose/pins for the taller preview and the equal gaps (monophonic keyboard unchanged until the
  next phase). No screenshots until the player approves.

- [x] **Task 4:** Add `layout::roll_preview_band`, use it for `roll::preview` on roll faces, update tests and guide
  pins/prose; run gates + guide check; update Progress; commit `feat(ui): make the mini piano roll fill the space above
  the boxes`.
## Non-goals

- No panel/window size change, no mixer/timeline layout change, no change to box internals or controls beyond the band
  placement and spare bottom inset.
- No screenshot retake or `img/README.md` edits until the player approves the layout.
- No save format, MIDI template, audio path or behaviour changes.

## Progress

- [x] Task 1 — boxes always at the drum band; keyboard/mini roll moved up; roll editor keeps boxes visible.
  `layout::BANDS_PX` is now top `87..143`, knobs `151..315`, steps `409..489`, perform/boxes `499..611`, actions
  `617..649`; `layout()` maps band 2 to `l.steps` and band 3 to `perform_rows`/`l.perform_top`/`l.perform`;
  `PERFORM_BAND_HEIGHT` derives from `BANDS_PX[3]` and `STEP_BAND_HEIGHT` from `BANDS_PX[2]`; `drum_boxes(l)` is
  `l.perform_top.union(l.perform)`. `section_box::section` and `device_box`/`pattern_box`/`random_box` layouts use the
  boxes band unconditionally (kind-dependent band choice removed). `draw_panel`'s `roll_open` branch draws
  `row_perform::draw` after `roll::draw`; `roll_area` is `151..489` and stops above the boxes. Tests updated in
  `ui/layout.rs`, `ui/section_box.rs`, `ui/device_box.rs`, `ui/pattern_box.rs`, `ui/panel.rs`, and `tests/panel_layout.rs`,
  `device_box_live.rs`, `pattern_box_live.rs`, `random_box_live.rs`, `repeat_random_live.rs`; added
  `poly_sampler_live::the_boxes_stay_painted_and_interactive_while_the_roll_is_open` (titles painted and GRID /
  REPEAT RANDOM / transpose clickable during roll) and updated `grid_and_paste_while_the_roll_is_open_are_undoable` to
  click GRID directly. Evidence: `cargo nextest run --workspace` 3143 passed (1 skipped);
  `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No spare-key alignment
  (Task 2), guide prose/pins (Task 3) or screenshots touched.
- [x] Task 2 — large-box spare keys align bottom with bottom-row large keys.
  `boxed` gained `spare_key_at`/`spare_keys_at` (a bottom-inset design-px parameter); `spare_keys` is now private
  and keeps `boxed::SPARE_BOTTOM_INSET` (4) for the effect/LFO/mixer spares and the mixer lock row.
  `section_box::SPARE_BOTTOM_INSET` is `(PERFORM_ROW_HEIGHT - DIAL_BAND_HEIGHT) / 2` = 10; `section_in` spares and
  `random_box`'s mode/SWAP RESET keys use it, so COPY/PASTE/CHOPPER RESET, mode/SWAP RESET/drum RESET bottom-align with
  CLEAR/REVERSE, NOW/SWAP and the device face keys (width 26.6, height 18 unchanged). Tests updated: `boxed`
  (`a_spare_key_bottoms_the_requested_design_inset_above_the_box`), `section_box` (spare inset 10, alignment with the
  bottom-row key line, new `the_spares_align_with_the_bottom_row_keys_at_every_scale`, LFO extras still 4), `device_box`
  (`key_cells` bottom on the section line), `tests/pattern_box_live` (inset 10/top 40 and COPY/PASTE/RESET bottom ==
  CLEAR/REVERSE bottom), `tests/random_box_live` (mode bottom == NOW, RESET bottom == SWAP, LFO spare inset 4),
  `tests/device_box_live` (new `the_device_face_keys_bottom_align_with_the_section_spares_and_the_bottom_row` pinning
  device keys at `outer.bottom - 10` and the LFO spare inset 4 at 0.65x/1.0x/1.6x). Evidence:
  `cargo nextest run --workspace` 3146 passed (1 skipped); `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. No guide prose/pins (Task 3) or screenshots touched.
- [x] Task 3 — guide prose and pins updated for the bottom boxes layout; player check-in before photos.
  `docs/guide/src/04-the-face.md` gives the six bands in physical order (strip, top strip, knob row, step row,
  performance row, bottom action row), moves the step-row section above the performance-row section, states the three
  boxes sit in the same 112 design px band above the bottom action row on every face with the step row/mini roll ending
  10 design px above them, says the expanded roll leaves the boxes visible and interactive, and adds the spare-key
  bottom alignment with the bottom-row large keys. `10-performance-row.md` puts the row between the step keys and the
  action row, makes the shared band apply to every face with the keyboard/mini roll and drum grid 10 px above, and adds
  the spare-bottom alignment while effects boxes keep their 4 px inset. `20-reference.md`, `22-the-drum-machine.md`,
  `24-the-mixer.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md` and `36-the-chopper.md`
  updated for the new band order, roll taking only knob+step bands and keeping the boxes, and the large-box vs
  effects-box spare inset distinction. Pages `18`, `28`, `30`, `32`, `37`, `38` scanned and carried no stale
  band/roll/spare claim. `docs/guide/check.sh` gained 23 positive pins (six-band order, 10 px gaps, roll-open boxes,
  spare bottom alignment, mini-preview placement) and gone guards for the retired "shorter band of their own", "short
  band", "between the knobs and the step keys", "performance and step bands", "performance band above the step row",
  "Under/Below those is the shared" and roll-hides-boxes claims. Evidence: `./docs/guide/check.sh` -> `guide: ok`;
  `cargo nextest run --workspace` 3146 passed (1 skipped); `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean. No code, screenshots or `img/README.md` touched; player check-in still open before
  retaking photos.
- [x] Task 4 — taller mini piano roll preview for roll faces; monophonic keyboard unchanged until next phase; player
  check-in still open before photos.
  `layout::roll_preview_band(l)` returns the full content width from `l.knobs.area.bottom() + gap` to
  `l.steps.bottom()`, where `gap = drum_boxes(l).top() - l.steps.bottom()` (10 design px; y `325..489`, 164 design px
  tall at design), giving equal 10 design px gaps above and below at 0.65x/1.0x/1.6x. `face::step_row` passes
  `roll_preview_band(l)` to `roll::preview` on all roll faces; mono step keys keep `l.steps` (`409..489`, 80 design px)
  and `roll_area` stays `151..489` with the boxes visible. Tests added: `layout::strip_tests::
  the_roll_preview_band_sits_ten_design_px_below_the_knobs_and_above_the_boxes` (0.65x/1.0x/1.6x),
  `tests/panel_layout::the_roll_preview_band_fills_the_space_above_the_boxes_with_equal_gaps` (including 700x400),
  and `tests/poly_sampler_live::the_mini_preview_fills_the_band_between_the_knobs_and_the_boxes_with_equal_gaps`
  (painted preview well equals the band, equal top/bottom gaps, mono Sampler keycaps stay inside `l.steps`). Guide
  prose updated in `04-the-face.md`, `10-performance-row.md`, `27-the-poly-sampler.md` and `20-reference.md` for the
  taller preview, equal gaps, unchanged monophonic keyboard space recorded as next phase; `docs/guide/check.sh` gained
  8 positive pins for those claims and a gone guard for the preview sharing the shorter step band. Evidence:
  `./docs/guide/check.sh` -> `guide: ok`; `cargo nextest run --workspace` 3149 passed (1 skipped);
  `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No screenshots or
  `img/README.md` touched; player check-in still open before photos.
