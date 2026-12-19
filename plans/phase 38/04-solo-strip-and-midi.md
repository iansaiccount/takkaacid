# 38.04 — Solo on the strip cell, MIDI learn and templates

## What is wrong today

Phase 38 gave each mixer strip a `SOLO` key, but the top strip's device cell still has only its `M` mute key.
Solo is also deliberately outside the performance map: no `PerformanceTarget::Solo`, so neither the new strip
key nor the mixer `SOLO` key can be taught with `LEARN`, and the nanoKONTROL2 template's physical SOLO
buttons are mapped to device focus rather than solo. A new control can also arrive without anyone asking
whether it belongs in MIDI learn.

## Design

- **Strip cell:** add `solo_rect(cell)` left of `mute_rect(cell)` (S then M, matching the mixer's SOLO/MUTE
  order); lamp sits left of S; `on_a_key` includes S so drags on it do not pick the cell up. The S key is
  `transport_button` labelled `"S"`, lit while `PanelState.solo == Some(cell.number)`, has
  `tips::Control::DeviceSolo`, and either picks the learn target or asks `Request::ToggleSolo(index)`.
- **Performance target:** add `PerformanceTarget::Solo { device: DeviceScope }`, a `TargetKind::Toggle`, in
  `MappingSection::Mixer`, labelled `SOLO`/`DEV n SOLO`; added to `SavedTarget` (`Solo`) and all its
  conversions. `apply_button` toggles the shared rack solo.
- **Shared solo state:** move the soloed device number into `GlobalMix` (`solo` atomic with a `None`
  sentinel, accessors) so the MIDI thread and the UI both see and write the same value; `Rack::solo`,
  `toggle_solo` and `sync_solo` read/write that cell. The MIDI target updates the cell and fans
  `SharedState::set_solo` out to every slot in the bus — no lock, no allocation, same atomics as the panel.
- **Teach both face keys:** mixer `SOLO` key becomes a learn target (`Solo { device }`) and joins the strip's
  learn highlights; strip cell `S` does the same with its device number.
- **Templates where applicable:** the Korg nanoKONTROL2's physical `SOLO 1`–`SOLO 4` (CC 32–35) become rack
  strip solos (`TrackAt`, like its `MUTE 1`–`MUTE 4`), and `SOLO 5` (CC 36) becomes focused `SOLO` (like
  `MUTE 5`); `SOLO 6`–`SOLO 8` stay unmapped. Other templates have no solo-labelled control in their
  documented map, so none are invented.
- **Process:** add an `AGENTS.md` rule under code conventions: ask the player whether a new face control
  should also be learnable and added to applicable mapping templates before building it.
- **Guide:** strip page 18 describes the `S` key; page 20 adds the strip-cell gesture and the strip's
  printed words; pages 14/24/29 remove the "SOLO is not teachable" exception and document the new target and
  nanoKONTROL2 rows; `check.sh` pins the new strip gesture/template wording where appropriate.

## Tests

- `ui/strip.rs`: S and M keys share the right end, do not overlap, lamp/name stay left of both; geometry at
  0.65×–1.6× fits.
- `tests/devices_live.rs`: clicking `S` asks `ToggleSolo` for that cell; in learn mode it picks
  `Solo { Device(number) }` without toggling; `M` still mutes.
- `tests/mixer_live.rs`: SOLO key is pickable in learn mode (no request) and paints the learn outline;
  existing toggle/hover tests still pass.
- `midi/performance.rs`: `Solo` toggles the shared state, Fans solo gates to all slots, targets focused and
  explicit devices, and is saved/loaded through `SavedTarget`.
- `midi/templates.rs`: nanoKONTROL2 SOLO 1–4 are `TrackAt` solo and SOLO 5 is focused solo; counts updated.
- Full local gates; guide check; fresh-context branch review; PR.

## Non-goals

- No hardware mapping invented for controllers without documented solo controls; no new solo semantics
  beyond phase 38's single-solo monitoring state; no save-format bump (a new target tag only).

## Progress

- **Task 1 — branch/plan.** Plan and the `AGENTS.md` rule committed in `20313ff`.
- **Tasks 2–5 — code and tests.** `GlobalMix::solo` shared by rack and MIDI; `PerformanceTarget::Solo` (Toggle,
  Mixer section, label `SOLO`/`DEV n SOLO`, `SavedTarget::Solo`, no `SAVE_VERSION` bump); strip cell `S` left of
  `M` with its tip and learn pick; mixer `SOLO` learnable with highlight; nanoKONTROL2 `SOLO 1`–`4` are
  `TrackAt` solos and `SOLO 5` is focused solo (40 bindings). Tests added/updated: strip geometry;
  `the_solo_key_carries_the_cell_it_was_drawn_for_and_is_learnable`; mixer SOLO learn pick;
  performance round-trip including `Solo` and `a_solo_toggle_hears_one_machine_and_toggles_back`; templates
  nano SOLO rows and count.
- **Task 6 — guide and pictures.** Pages 14/18/20/24/29 and `check.sh` updated; 22 pictures showing the top
  strip retaken for the new `S` key with `/tmp/takka-guide-38-04-*`; settings/mapping full-panel cards and
  kit-browser unchanged; `img/README.md` session and rows updated (one-port card and `TIME 0.000` corrections).
- **Gates.** `cargo fmt --check`, clippy and `./docs/guide/check.sh` are green; full workspace test result to be
- **Gates.** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace` are green (138 test binaries, 0 failures); `./docs/guide/check.sh` is green.
  Branch commit, fresh subagent review and PR next.
