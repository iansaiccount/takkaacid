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
  `TrackAt` solos and `SOLO 5` is focused solo (40 bindings). Tests cover scaled 0.65/1.0/1.6 strip geometry,
  the `S` key press and click/learn paths, mixer SOLO pick and learn outline, `Solo { Focused }` apply, the
  nano SOLO 1–5 template application, catalogue `Solo` labels/kinds, and the target JSON round trip.
- **Task 6 — guide and pictures.** Pages 04/14/18/20/24/29, root `README.md`, `check.sh` and the in-app help
  card updated; 21 pictures relative to the base retaken (19 showing the new `S`, `help-card.png` for the new
  help lines, `performance-card.png` for the current card); settings/mapping/kit unchanged; `img/README.md`
  session and each retaken row updated, one-port card coordinates corrected, and the stale `banks-card.png`
  recipe fixed (the retake at `BANKS` 1192,1126 matched the committed picture). `mixer.png` was retaken with
  all four kinds loaded on the player's request.
- **First branch review (fresh subagent, 2026-12-19).** Findings addressed: wrong `banks-card.png` retake
  restored and recipe corrected; per-row image commands updated; stale strip prose fixed in guide 04 and root
  README; plan-promised tests added; duplicate guide line and strip doc comments cleaned; help card updated
  and retaken; duplicate Gates line removed. The reviewer had no shell/git tool so could not see the committed
  diff; a second fresh review will be given the exported diff.
- **Second branch review (fresh subagent with exported diff).** No P0/P1 findings; plan conformance, catalogue
  and save/audio/thread conventions, template wiring and tests verified against the diff. P2s acted on:
  `theme-list.png` description corrected to twelve visible rows; the `mixer.png` recipe now clicks `+` before
  each added kind; the redundant mixer `SOLO` learn-pick branch was removed so the shared picks loop is the
  one learn path; tests added for the `S` mapped-learning outline, `S` tooltip and lit `S` key face. No
  deferred test.
- **Gates (final).** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (138 test binaries, 0 failures) and `./docs/guide/check.sh` are green.
- **PR #79 opened** for the branch; all gates green locally and review findings recorded.
