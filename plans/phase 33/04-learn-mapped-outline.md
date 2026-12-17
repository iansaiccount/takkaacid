# Learn-mode mapped-control outline and hover details

## What is wrong today

- In a learn session every teachable control wears the same blue/cyan `learn_target` outline, whether it already has a
  binding or not. There is no way to see which controls are already mapped while choosing one.
- Hovering a control during learn shows only its normal help and value; it does not say which controller source(s) and
  inputs currently map it.

## Design

- **Already mapped** means any active controller layer has a binding that resolves to the same control, with
  `DeviceScope::Focused`/`EffectScope::Focused` resolved against the live focused device and effect focus. A focused
  factory binding therefore marks the selected device's control, while an explicit `DEV n` binding marks that device's
  control only.
- Add `Palette::learn_mapped`, a second learn-outline role distinct from `learn_target` (picked from the theme's colours
  or the fixed mapped hue, contrast ≥ 3:1 against the face and different from the normal learn cue/lights). The existing
  `panel::learn_highlight` takes a `learn::Outline` (`Pick` → `learn_target`, `Mapped` → `learn_mapped`).
- Add `PerformanceState::mapped_detail(target) -> Option<String>`: every matching binding in layer order renders
  `Mapped: <source> (<input>)` (source from `Binding::source_label`, input from `MidiInput::label`), with multiple
  controllers joined by `"; "`. `None` when nothing maps the control.
- `learn::outline(step, performance, target)` returns `None` when not highlighted, `Pick` when unmapped, `Mapped` when
  mapped. Replace all 33 `learn::highlight` + `panel::learn_highlight` pairs with it.
- Add `learn::hover` / `learn::hover_value` wrappers around `tips::hover_with`/`hover_with_value`: while
  `learn::active(state.learn)`, they pass `mapped_detail` as the tip's detail line, so a mapped control's normal tip gets a
  `Mapped: ...` line; outside learn, and for unmapped controls, the tip is unchanged. `controls::Key` carries an optional
  learn target so the shared `switch_key` uses the wrapper for teachable keys; direct knob/tape/strip/mixer/drum/sampler/
  FM/top-strip tip calls use the wrappers with their own targets.
- Guide updates: `14-midi.md` learn section, `20-reference.md` tip/outline wording, `check.sh` pins. No save-format change.

## Files and interfaces

- Modify `rust/crates/acid-app/src/midi/performance.rs`:
  - `PerformanceState::mapped_detail(&self, target: PerformanceTarget) -> Option<String>`;
    canonical target resolution for focused device/effect scopes; matching across every active layer.
- Modify `rust/crates/acid-app/src/ui/theme.rs`:
  - `Palette::learn_mapped`, `Tune::learn_mapped`, `learn_mapped_cue`, palette tests.
- Modify `rust/crates/acid-app/src/ui/learn.rs`:
  - `pub enum Outline { Pick, Mapped }`, `pub fn outline(step, performance, target) -> Option<Outline>`,
    `pub fn hover(...)`, `pub fn hover_value(...)`, `mapped_detail(...)`.
- Modify `rust/crates/acid-app/src/ui/panel.rs`:
  - `learn_highlight(painter, rect, scale, p, outline: learn::Outline)`.
- Modify `rust/crates/acid-app/src/ui/controls.rs`:
  - `Key { ..., target: Option<PerformanceTarget> }`; `switch_key` uses `learn::hover` when a target is present.
- Modify every learnable control call site in `row_knobs.rs`, `row_perform.rs`, `row_transport.rs`, `tape.rs`, `strip.rs`,
  `mixer_panel.rs`, `sampler_panel.rs`, `drum_panel.rs`, `fm_panel.rs`, `mod.rs`.
- Tests: `tests/learn_highlight_live.rs`, `tests/learn_live.rs` or new `tests/learn_mapped_live.rs`, `tests/tips_live.rs`,
  `tests/performance.rs`; update `Key` literals and existing highlight count expectations.

## Tests

- Theme tests: every scheme's `learn_mapped` differs from `learn_target` and the other lights and clears 3:1 contrast;
  `BLACK.learn_mapped` is clearly separated from its blue/cyan learn cue.
- Unit tests: mapped detail detects exact, `Focused`↔explicit device, effect-focus, multiple layer bindings; returns
  `None` for unmapped or different device; detail string lists every source and input in layer order.
- Live tests (`tests/learn_mapped_live.rs`): in learn mode a mapped control (e.g. CUT OFF on the factory map) draws the
  mapped outline colour and an unmapped one draws the blue/cyan cue; listening on a mapped control keeps the mapped
  colour; hovering a mapped control in learn mode includes `Mapped: <controller> (<input>)` (including two layers), while
  an unmapped control and a non-learn session show normal tips without `Mapped:`; toggling tooltips off hides it.
- Existing learn/highlight and tip tests updated for the split counts and `Outline`.
- `./docs/guide/check.sh` passes with new pins.

## Tasks

1. Add `learn_mapped` palette role and theme derivation/tests; update `panel::learn_highlight` signature.
2. Add canonical mapped lookup/details on `PerformanceState` and `learn::{Outline, outline, hover, hover_value}`; wire all
   control call sites and `Key.target`.
3. Add unit/live tests for outline colour and hover details; update existing expectations.
4. Update guide pages and `check.sh` pins; update `## Progress`.
5. Run full gates, fresh reviewer subagent on the diff, fix findings, commit and push PR #54.

## Non-goals

- No changes to what can be taught, mapping conflict resolution, save file format or MIDI-thread routing.
- No changes to tooltip wording for controls that are not mapped or when learn is idle.
