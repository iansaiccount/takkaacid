# LFO retrigger — a step-count reset per LFO

## What is wrong today

`SamplerMachine` owns two `Lfo`s and `render` ticks them every sample; nothing ever resets their phase. A player cannot
sync an LFO sweep to the bar, and a sweep started near the end of a pattern stays at whatever phase it happens to have when
the next pattern begins. The two LFOs are `Setting`s in `acid-core/src/lfo.rs` (rate, shape, dest, depth), surfaced as
four controls per LFO in `ui/sampler_panel.rs`, stored in `SharedState::lfos` and `SavedLfo` in `persist.rs`.

## Design

- **Setting.** `lfo::Setting` gains `pub retrigger: u8`, with `RETRIGGER_OFF: u8 = 0` and `RETRIGGER_MAX: u8 = 64`:
  `0` is `OFF` (the default), `1..=64` is a whole-step interval. Values are clamped to `0..=64` at every boundary (save
  load, state atomic read, machine `set_params`). Rule: `OFF` keeps today's free-running behaviour; an interval is counted
  in clock steps, independent of the pattern's length.
- **LFO phase reset.** `Lfo::retrigger(&mut self)` resets `phase` to 0 and the cached `value` to the shape's phase-0 value.
  A phase jump is deliberate; it is the point of retrigger.
- **Machine scheduler.** `SamplerMachine` keeps a fixed `retrigger_countdown: [u8; LFOS]`. Both `MonoPlayer::arm` and
  `PolyPlayer::arm` call `machine.arm_lfos()` (zeroing the countdowns), and both `Performer::step` implementations call
  `machine.step_lfos()` at the top of the step, before notes or slides are processed.
  On each step, for each LFO independently:
  - if its interval is `0`, the countdown is cleared and the LFO is untouched (free-running);
  - if the countdown is `0`, reset the phase and set the countdown to the interval;
  - decrement the countdown if it is above zero.
  So an interval of 4 resets on steps 1, 5, 9, 13…, matching "4 steps restarts on the 5th and 9th". `set_params` resets
  that LFO's countdown when its `retrigger` value changes, so a turn of the dial takes effect at the next step.
  `MonoPlayer`/`PolyPlayer::step` are called once per clock step regardless of the sounding index, so a pattern change
  never resets the countdown and a count larger than the pattern (up to 64 steps) lands on a later pattern's step; `REVERSE`
  likewise counts clock steps. A start and a resume call `arm()`, so their first step resets the phase; stopping leaves the
  free-running LFO ticking as it does today until the next start/resume re-arms the retrigger.
- **Persistence and state.** `SavedLfo` gains `#[serde(default)] pub retrigger: u8` after `depth`, clamped on load;
  `SAVE_VERSION` becomes **25** with its version note, and a v24 document opens with every LFO retrigger `OFF`. `state::LfoParams`
  gains an `AtomicU8` for it; `SharedState::lfo`/`set_lfo` carry all five numbers. `Setting::default()` has retrigger 0.
- **UI.** `LfoControl` gains `Retrig` as the fifth control of each LFO (after `Depth`), making the row a 1.25-width
  heading plus ten equal control cells. It is a **detent dial**: `OFF` at the bottom of travel, then `1..=64` whole
  steps. `ui::sampler_panel` maps the dial position to/from the integer with pure helpers (`retrigger_position`,
  `retrigger_from_position`) and keeps a continuous drag position in `PanelState` (`lfo_retrig_knob: [f32; LFOS]`) plus
  which LFO is being dragged (`lfo_retrig_dragging: Option<usize>`), snapping through `knob::snap_to_detent` on release;
  wheel and double-click also land on detents. The caption under the dial reads `RETRIG OFF` or `RETRIG 4`;
  `SHAPE`/`DEST`/`RATE`/`DEPTH` run in that order with `RETRIG` after them, keeping their behaviour. New tip `tips::Control::SamplerLfoRetrig` says `RETRIG`, that `OFF` runs
  free, and that a whole step count restarts the LFO on steps 1, N+1, 2N+1… across pattern changes.
- **Book and pictures.** Page 26 updates the LFO section/table and the cell count, page 20 updates the sampler face words,
  page 27 stops calling the LFOs simply free-running; `EAR_TESTING.md` gains a retrigger listening check; `check.sh` pins
  `RETRIG`, `RETRIG OFF`/`RETRIG 4`, and the carry-across-patterns sentence. Because the LFO row changes shape, retake
  `sampler-face.png`, `sampler-lfo.png` and `poly-face.png` on a verified 2000×1400 display, and update `img/README.md`.

## Tests that make it safe

- `acid-core/src/lfo.rs` unit tests: `retrigger_resets_phase_and_value`, `retrigger_position_maps_off_and_whole_steps`,
  `retrigger_values_clamp_to_the_catalogue`.
- `acid-core/src/sampler.rs` unit tests: `retrigger_counts_are_per_lfo` (one LFO resets while the other keeps its
  countdown); `changing_the_retrigger_setting_resets_its_countdown`; `arm_lfos_zeros_the_countdowns`.
- `acid-core/tests/sampler.rs` (and matching PolySampler test in `poly_sampler.rs`):
  - `a_four_step_retrigger_restarts_on_steps_one_five_and_nine` — with a pan-routed saw LFO, the pan after steps 5 and 9
    equals the pan after step 1, while a free-running LFO differs.
  - `retrigger_off_keeps_the_lfo_free_running` — no reset and no change to existing LFO behaviour.
  - `a_retrigger_longer_than_the_pattern_keeps_counting_across_a_pattern_switch` — 20 steps on a 16-step pattern: switch
    patterns at the bar line, the LFO resets on step 21 (the 5th step of the new pattern), and stepping backwards under
    `REVERSE` still counts clock steps.
  - `changing_the_retrigger_mid_run_takes_effect_at_the_next_step`.
- `rust/crates/acid-app/tests/persist.rs`: version pin moves to 25; `a_v24_document_opens_with_lfo_retrigger_off`;
  `a_sampler_survives_a_round_trip` carries retrigger 4 and 20; an over-large saved value clamps to 64.
  Update `SavedLfo`/`Setting` literals in `rack_recall.rs`, `renderer.rs`, `mixer.rs`, `no_alloc.rs`, `sampler_live.rs`
  and the core tests; the v24 data fixture is added alongside the v23 one.
- `rust/crates/acid-app/tests/sampler_live.rs`: `the_lfo_row_writes_retrigger_detent_and_off` — the `Retrig` cell exists
  for both LFOs, starts at `OFF`, wheel/drag moves it to an integer 1..=64 and paints `RETRIG <n>`, wheel back to the
  bottom lands `OFF`; the other LFO is unchanged; the label fits its cell at 0.65×; the tip title is `RETRIG`.
  Existing `the_lfo_row_writes_shape_and_destination` and the 0.65× layout test stay green with 11 cells.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Tasks

1. **Core LFO retrigger** — `Setting.retrigger`, constants and pure position helpers, `Lfo::retrigger`, `SamplerMachine`
   countdown/set_params/arm/step hooks in both players, all `Setting` literal updates; core tests above.
2. **Persistence, state and version 25** — `LfoParams`/`SavedLfo`/`SAVE_VERSION` and migration/round-trip/clamp tests;
   update fixtures and literals.
3. **Detent dial and LFO row** — `LfoControl::Retrig`, `PanelState` drag-position scratch, snapped dial drawing/caption
   `RETRIG OFF`/`RETRIG N`, tip, 11-cell layout and fit/live tests.
4. **Book, ear checks and pictures** — pages 26/20/27, `EAR_TESTING.md`, `check.sh` pins, retake the three LFO-row
   screenshots and update `img/README.md`; `./docs/guide/check.sh` green.
5. **Round review** — fresh read-only subagent over the round diff; apply findings with tests, ledger rulings, re-run gates,
   commit and leave the branch ready for PR.

## Non-goals

- No redo/time-sync-to-bars or free-ms interval; no phase offset; no per-patch or per-voice retrigger; no note/key retrigger;
  no change to the 303/drums; no new switch key; no roll undo for LFO settings.
- No smoothing of the phase jump; no reset on pattern change (the count deliberately carries across patterns).

## Progress

- **Design approved in conversation** 2026-12-15: detent dial with `OFF`; max chosen as 64 steps (twice the longest 1/32
  bar, four 1/16 bars) so a count can cross pattern boundaries.
- **Plan written**; branch `phase-22-lfo-retrigger` cut from `origin/main` (`c17e961`).
- **Tasks 1–2 complete** — `lfo::Setting.retrigger` (`RetriggerOff=0`, `RetriggerMax=64`, `clamp_retrigger`,
  `retrigger_position`/`retrigger_from_position`), `Lfo::retrigger`, `SamplerMachine::retrigger_countdown`,
  `arm_lfos`/`step_lfos` called from both players, `set_params` countdown reset on interval changes; `LfoParams` atomic and
  `SavedLfo.retrigger` with `SAVE_VERSION` 25. Tests: 3 `lfo` unit, 3 `sampler` unit, 5 mono sampler integration, 1 PolySampler
  integration, v24 migration + over-large clamp + retrigger round-trip in `persist`; all `Setting`/`SavedLfo` literals updated.
  Ruling: Tasks 1 and 2 landed together because adding `Setting.retrigger` breaks workspace compilation until the atomic and
  saved half carry it — cost if wrong: the per-LFO countdown and save field cannot be reviewed as separate commits.
  Ruling: max is 64 steps (twice the 32-step 1/32 bar, four 1/16 bars) chosen in conversation after the detent-dial/off
  choice — cost if wrong: longer free-running intervals need a later range bump.
- **Task 3 complete** — `LfoControl::Retrig` as the fifth control of each LFO (11-cell row), each a detent dial with continuous
  drag scratch in `PanelState::{lfo_retrig_knob, lfo_retrig_dragging}`, `RETRIG OFF`/`RETRIG N` caption, wheel/double-click
  snapping and the `SamplerLfoRetrig` tooltip. Tests `the_lfo_row_writes_retrigger_detent_and_off` and
  `the_retrigger_caption_fits_its_cell_at_the_smallest_window`, full `sampler_live` 69 passed; workspace test/clippy/fmt
  green. Ruling: the heading cell is 1.25 control widths, not an equal 11th of the row, because equal cells truncated
  `SAMPLER INIT`/`MY PIANO` headings at 1× and broke the existing heading tests — cost if wrong: each control is about 1.8 px
  narrower at 1× than an equal 11-cell row.
- **Task 4 complete** — page 26's LFO section/table/cell count and `RETRIG` behaviour, page 20's sampler key table and eleven-cell
  wording, page 27's LFO wording, `EAR_TESTING.md`'s retrigger listening checks, and `check.sh` pins for `RETRIG`, `RETRIG OFF`,
  `RETRIG 4` and the carry-across-patterns sentence. Retook `sampler-face.png`, `sampler-lfo.png` and `poly-face.png` on
  `Xvfb :97` (`getdisplaygeometry` 2000×1400, window 1960×1340) with fresh scratch dirs and parked pointer; updated
  `img/README.md` with the retake row and session notes. `./docs/guide/check.sh` green. Ruling: the pinned carry-across sentence
  starts with a capital `A` after `pattern. ` on the same line, because `check.sh`'s positive pins are case-sensitive
  `grep -rqF` substring searches; cost if wrong: the sentence starts a new sentence instead of continuing after a colon.
- **Task 5 complete — fresh read-only review** (subagent `d6a7fd08…`, diff `c17e961..907468e`, no blockers): 8 findings
  applied. (1) Pause/resume documented backwards: corrected `EAR_TESTING.md` item 4 and page 26 (a pause delivers no clock
  steps; start/resume re-arms the first reset) and pinned both with `resuming_re_arms_the_retrigger` and
  `a_poly_sampler_resume_re_arms_the_retrigger`. (2) Fixed plan Design to "1.25-width heading plus ten equal control cells"
  and corrected the Progress arithmetic (`~1.8 px`) and the `check.sh` pin ruling (case-sensitive substring, not line search).
  (3) Fixed stale prose in page 20, `state.rs` LFO comments, `sampler_panel::lfo_cell` doc and the two `persist.rs` test
  comments. (4) Replaced `!=` on catalogue `Dest`/`Shape` in the rewritten LFO key block with `.index()` comparisons.
  (5) Named the countdown sentinel `COUNTDOWN_ARMED` instead of reusing `RETRIGGER_OFF`. (6) Clear `lfo_retrig_dragging`
  when the LFO row stops drawing (end of `draw_panel`, `pattern_swap::follow`; `load_edit` already did) with test
  `hiding_the_lfo_row_spends_an_ongoing_retrigger_drag`. (7) Added live test `double_click_centres_the_retrigger_dial` and
  the release-snap assertion; the test exposed that shared `knob::knob` used `Sense::drag()`, which never reports
  `double_clicked`, so it now uses `Sense::click_and_drag()` (shared `tests/common::double_click_at` replaces the copy in
  `poly_sampler_live.rs`). (8) `no_alloc` now runs a retriggered sampler (`retrigger: 4`) under an explicitly playing
  transport. Ruling: the shared `knob::knob` sense fix is in scope because the plan promises double-click detent snapping;
  cost if wrong: knob drag start goes through egui's click/drag disambiguation. Gates after fixes: workspace tests, clippy
  `-D warnings`, `cargo fmt --check` and `./docs/guide/check.sh` all green.
- **Follow-up: LFO-row order** (2026-12-15, user request) — per-LFO order `SHAPE`, `DEST`, `RATE`, `DEPTH`, `RETRIG`, so the
  three dials sit consecutively. Reordered `LfoControl`/`ALL` and label/tip matches; kept the prior numeric egui ids by
  assigning stable discriminants (`Shape = 2`, `Dest = 0`, `Rate = 1`, `Depth = 3`, `Retrig = 4`) and keying ids off the
  discriminant rather than visual position. Test `the_lfo_row_runs_shape_dest_then_the_three_dials` covers both LFOs;
  `the_lfo_row_writes_shape_and_destination` and the existing retrigger tests stay green. Updated page 26's LFO order/table
  and page 20's face wording; retook `sampler-face.png`, `sampler-lfo.png` and `poly-face.png` on `Xvfb :97`
  (`2000 1400`, window `1960x1340`) in fresh dirs `/tmp/takka-guide-22c`/`22d` and updated `img/README.md`. Ruling: preserving
  the numeric egui ids via discriminants keeps the reorder from renaming drag ids; cost if wrong: the enum carries explicit
  discriminants that are not the visual order. Gates: workspace tests, clippy `-D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` green.
- **Follow-up: LFO DEST tip** (2026-12-15, user request) — `SamplerLfoDest` now names all four destinations and describes AMP
  modulation explicitly ("swings the level like a tremolo"). Unit test `the_lfo_dest_tip_explains_amp_modulation` pins the
  four names and the AMP/level/tremolo wording. Ruling: this tip fix stays in phase 22; the additional destinations and
  LFO 2 rate modulation are planned for phase 23 rather than added here. Gates: workspace tests, clippy `-D warnings`,
  `cargo fmt --check` and `./docs/guide/check.sh` green.
