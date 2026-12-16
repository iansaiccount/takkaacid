# Phase 27 — digital ALGO and ZONE selectors with up/down keys

## What is wanted

The seventh knob cell of the FM and sampler faces should not be a rotary knob. `ALGO` (FM) and `ZONE` (sampler /
PolySampler) should read like the tempo/patch digital selectors: a seven-segment value well with stacked up and down
keys that step the value one at a time.

## Design

- Add a reusable `ui/stepper.rs` digital selector: a compact section with stacked up/down shape-drawn keys on the left
  and a `display::paint_display` seven-segment well on the right, plus a caption (`ALGO` / `ZONE`) underneath. The
  display occupies the cell centre so the existing hover-value path still answers there.
- `fm_panel`: replace `draw_algo`'s knob with the stepper. Display `01`..`32` (1-based algorithm as the tooltip already
  says); click up/down steps and wraps `0..31`; update `shared.set_fm_algo` and dirty the session on change. Keep `algo_cell`
  and the tooltip value; remove the old dial position helpers once the knob is gone.
- `sampler_panel`: replace `draw_zone`'s knob with the same stepper. Display the current zone number `01`.. rounded
  two-digit/clamped; click up/down moves `shared.zone` around `0..zone_count-1` and wraps; a one-zone patch still shows `01` and
  clamps. Tooltip still gives `Zone n of m`, keys, root and level.
- Up/down keys are drawn with egui shapes (no glyphs), use stable ids derived from `"fm-algo"` / `"sampler-zone"`,
  and carry the same control tooltip/value line as the display.
- Update tests that drove these controls by wheel; add live tests clicking up/down and clamping. Update guide pages
  20/26/27/28.

## Tests

- `tests/fm_live.rs`: `ALGO` caption and digital display, clicking up/down steps and wraps 01..32; value tooltip remains.
- `tests/sampler_live.rs`: two-zone patch steps `ZONE` up/down and wraps; one-zone patch stays at 01; existing face fit
  stays green.
- `tests/tips_live.rs` value hovers still pass (display is at cell centre).
- Workspace gates and guide check.

## Progress

- **Complete.** Added `ui/stepper.rs` (stacked shape-drawn up/down keys, seven-segment display, caption aligned to the
  dial face and label line, shared hover/value lines). `fm_panel::draw_algo` shows `01`..`32` and steps `fm_algo` 0..31;
  `sampler_panel::draw_zone` shows the two-digit zone number and steps `zone` within the patch count (clamped on one-zone
  patches). Tips, guide pages 20/26/27/28 and `check.sh` updated. Retook `fm-face.png`, `sampler-face.png` and
  `poly-face.png`, with rows in `docs/guide/src/img/README.md` updated.
- Tests: `fm_live::the_six_fm_dials_and_algo_write_their_atomics` (click up/down and clamp); new
  `sampler_live::the_zone_up_and_down_keys_step_and_clamp`; `tips_live::knob_tooltips_show_their_current_value` still
  answers at the cell centre. Workspace gates and `./docs/guide/check.sh` green.
- **Review fixes:** added the one-zone `ZONE` clamp assertion to `sampler_live`; removed the dead
  `algo_position`/`algo_from_position` public pair and their dial round-trip test; shared `stepper::number_text` with a
  unit test pinning one-based `01`..`32` formatting; aligned the selector's label-height/font floor with `knob::knob`;
  updated stale guide page 04 and `sampler_panel`/`tips` comments.
- **Keyboard/wrap follow-up:** clicking the value well or either arrow focuses the selector; the plain keyboard
  `up`/`down` arrows (consumed by `stepper::draw`, with `dispatch::take_presses` leaving them for the selector) cycle
  it, wrapping at both ends through shared `stepper::stepped`. `shift+up`/`shift+down` stays the tempo shortcut; a card
  blocks selector keys. Tests added/updated in `fm_live`, `sampler_live`, `tests/keys`, `ui::tests` and `stepper` units;
  guide pages 20/26/28 and tips updated.
- **Follow-up review fixes:** `ui::selector_id` is the one exhaustive kind-to-selector mapping used by `main` and pinned
  by a unit test; arrow keys use non-focusable `Sense::CLICK` and consumed arrows clear egui focus navigation with
  `move_focus(None)`; `take_arrows` counts same-frame presses and dispatch/take both exclude any modified arrow; FM live
  tests cover a card blocking selector arrows and focus release after clicking another control. The local key helper
  copies in `tests/drum_live.rs` and `tests/step_mode_live.rs` are pre-existing and were not touched by this follow-up.
- **Second review notes:** fixed guide page 20's "seven dials" count, stale `state.rs` "dial/knob" comments, the
  `play_preview_midi` doc caller, and matched `stepper::number_text` coverage; no live shape-capture test for the lit
  segments themselves (digits are shapes), so the unit test pins `01`/`02`/`32` and `tips_live` pins the display hit
  region — accepted as a deliberate limit of headless shape capture.
