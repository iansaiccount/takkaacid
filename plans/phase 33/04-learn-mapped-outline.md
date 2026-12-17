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

## Progress

- **Task 1 — mapped palette cue.** Done. Added `Palette::learn_mapped` and `Tune::learn_mapped` with
  `learn_mapped_cue` (a palette colour clear of the pick cue/lights, or the fixed magenta blended away from
  the face until it clears 3:1) and `panel::learn_highlight(..., Outline)` selecting `learn_target` for
  `Pick` and `learn_mapped` for `Mapped`. Theme tests assert every scheme's mapped cue differs from the pick
  cue and lights and clears contrast; `BLACK.learn_mapped` is separated from the blue/cyan pick cue.
- **Task 2 — mapped lookup and tooltips.** Done. `PerformanceState::{is_mapped, mapped_detail}` resolve
  `DeviceScope::Focused`/`EffectScope::Focused` against the live focus device and effect focus and list
  every active layer's source/input (`Mapped: <source> (<input>)`, joined with `; `). `learn::{Outline,
  outline, mapped_detail, hover, hover_with, hover_value, hover_with_value, hover_detail}` centralise the
  mapped outline and the learn-only tip detail; `controls::Key` carries an optional learn target; all
  face, top-strip, tape, strip, mixer, drum, sampler and FM call sites use the wrappers (including mixed
  surface detail + mapped detail on mixer knobs/SC key and a detail-only hover on the drum voice label).
- **Task 3 — tests.** Done. `tests/performance.rs` covers focused/explicit/effect-focus resolution and
  multi-layer detail; `tests/learn_highlight_live.rs` covers the 11 mapped vs 13 pick outlines on the
  factory map, mapped/unmapped listening borders, mapped key + knob hover tooltips with two layers,
  unmapped/non-learn/tooltips-off omissions, and mapped/pick colour separation; `performance_complete_live`
  counts both outline cues.
- **Task 4 — guide/pins.** Done. `14-midi.md` explains the mapped outline colour and `Mapped: <controller>
  (<input>)` tip detail; `20-reference.md` lists the tooltip line; `docs/guide/check.sh` pins both facts.
- **Gates:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` and `./docs/guide/check.sh` (`guide: ok`) all pass.
- **Branch review:** fresh reviewer subagent read the feature patch (`21e3ec1..HEAD`) and plan; it verified
  mapping canonicalization, per-scheme mapped palette contrast, tooltip routing across control helpers,
  action-row/mixer/drum/sampler/FM wiring, guide/pins and no MIDI-path allocation or `_` arms, and found
  2 P1 + 5 P2 items. All acted on:
  - P1 `hover_detail` ignored `state.help()` (tooltips off/card up); `hover_details` now returns early
    unless `state.help()` and learn is active.
  - P1 drum voice/mute label could claim the wrong target was mapped while listening; its outline now
    comes from `learn::outline` per target (both in Choosing map to mapped if either is mapped; one
    highlighted target uses its own outline).
  - P2 drum label hover now lists mapped detail for both voice and mute targets via `hover_details`,
    aligning it with the shared outline; `hover_detail` dead wrapper removed.
  - P2 stale comments fixed in `controls.rs`, `ui/mod.rs`, `panel.rs`; guide says “pick outline”
    rather than a scheme-specific blue/cyan colour.
  - P2 theme test now asserts `learn_mapped != led_accent` and the live colour test checks the BLACK
    mapped cue against the accent too.
  - P2 live tests: zero mapped outlines verified outside learn, factory test renamed to
    `every_teachable_control_wears_a_learn_outline_while_choosing`, strip mapped outline test added,
    and mapped detail added to `PERFORMANCE` action-row hovers in learn mode (using `mapped_detail`).
  - Gates re-run after the fixes: `cargo fmt --check`,
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and
    `./docs/guide/check.sh` (`guide: ok`) all pass.
