# Phase 27 — compact tone row and aligned performance dials

## What is wrong

- The six large tone dials are wider/taller than the `ALGO`/`ZONE` selector block and sit close enough to crowd their
  neighbours; their captions are on a different baseline from the selector caption.
- `SHUFFLE`, density and scale are laid out by their own width formula, so they sit slightly left of the second LFO's
  `RATE`, `DEPTH` and `RETRIG` columns instead of directly beneath them.

## Design

- Add `knob::tone_face(cell, s)` as the one geometry for a main tone control: a 78 design-pixel face height (also
  `knob::TONE_FACE_HEIGHT`), the same height for the selector block, centred vertically in the cell with its caption
  line underneath. The 303/Sampler/FM main dials, the waveform detents and `stepper::layout` all read it, so the
  dials, selector and labels stay on one line.
- Give `layout::perform_cells` its right-hand three cells from the LFO row's own last three columns (`layout::weighted_cells`
  and `sampler_panel::lfo_row_cells`), so `SHUFFLE`/density/scale align under the second LFO's `RATE`/`DEPTH`/`RETRIG`.
- Update the guide pages and retake the screenshots showing the changed face or its cards.

## Tests

- `stepper::tests::the_selector_and_a_tone_dial_share_a_height_and_label_line` (height, top/bottom, caption baseline,
  fit inside the cell at 0.65×/1×/1.6×).
- `layout::alignment_tests::the_performance_dials_align_with_the_second_lfos_dials` and
  `tone_dials_fit_their_cells_at_every_scale`.
- Existing live face/tips/perform tests and workspace gates; `./docs/guide/check.sh`.

## Progress

- **Complete.** Shared `knob::tone_face` gives the six tone dials, waveform detents and `ALGO`/`ZONE` selector the same
  78 design px face height and caption baseline; `stepper::layout` uses it. `layout::weighted_cells` is the one weighted
  row split, and `perform_cells` takes its right-hand three cells from the LFO row so `SHUFFLE`, density and scale line
  up under the second LFO's `RATE`, `DEPTH` and `RETRIG`. Geometry tests added; guide 04/26/28 and affected screenshots
  updated (first-sound, running, knob-row, picker, device-card, theme-list, two-devices, clipboard-notice, fm-face,
  sampler-face, poly-face, sampler-card, sampler-edit).
- **Review fixes:** `tone_face` now derives its scale from the cell's band height rather than the clamped font scale
  (so it scales at very large and very small windows and never outgrows its cell); the geometry test uses real cells
  from `layout()` at 500×340, design, 1600×1040 and 3840×2160 instead of hard-coded widths; the superseded
  `panel_layout` dial-width test and stale `layout` comments are gone; the LFO/performance row dial square is one
  `knob::row_dial` helper; guide 04 no longer swaps `ALGO`/`ZONE`; `knob-row.png` is a second `import -crop` grab.
  `layout::perform_cells` calling the sampler's `lfo_row_cells` stands: it reuses the LFO row's columns as the single
  source instead of copying its arithmetic, and the alignment test pins the result.
