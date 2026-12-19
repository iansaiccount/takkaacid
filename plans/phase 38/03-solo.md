# 38.03 — Solo

## What is wrong today

The mixer has `MUTE` on every strip and in the strip band/device card, but no solo: there is no way to
hear one machine without muting its neighbours by hand. Naively writing solo into the existing mute
atomics would overwrite the player's manual mutes, so un-soloing would not restore what they had muted.

## Design

- **State:** `Rack` owns `solo: Option<usize>` (the soloed device's stable **number**). `SharedState`
  gains two atomics, `solo_active` and `solo_me`; `Rack::sync_solo` writes them from `solo` for every
  device. The mixer's effective mute is `if solo_active { !solo_me } else { is_muted() }` — solo is
  monitoring-only and overrides manual mute on the soloed device; clearing solo restores every manual
  mute untouched. `SharedState::is_muted()` remains the manual flag, so save/restore, strip band `M`,
  device card and recording behave as before.
- **Control:** split the mixer strip's bottom row into two equal keys: `SOLO` and `MUTE`
  (`StripRects.solo`, `StripRects.mute`). `SOLO` lights when that device is soloed; clicking asks
  `device::Request::ToggleSolo(index)`; `Rack::toggle_solo` sets or clears `solo` and calls
  `sync_solo`. Only the face changes; solo is not saved, is cleared on rack/song load/device replacement,
  and works wherever the strip does (single solo, no multi-solo).
- **Design choices recorded:** the soloed strip plays even if manually muted while solo is active; other
  strips are gated in the mixer (dry, sends, meter), while their manual `M` remains lit as their own
  state. `SOLO` is face-only this round (no controller/learn target); guide 24's "every strip control is
  learnable" sentence names that exception.

## Tests

- `tests/mixer.rs` / `device.rs`: toggling solo on device A silences B in the rendered mix, keeps A
  audible even when A was manually muted, and clearing solo restores manual mutes; solo follows device
  numbers across reorder/removal (removing the soloed device clears solo); loading/replacing clears solo.
- `tests/mixer_live.rs`: clicking `SOLO` on strip B sets the rack's solo and lights the key; clicking
  again clears it; the tip names SOLO.
- `tests/persist.rs`: solo is not written and a saved manual mute survives a save/load while solo is on.
- Full gates plus guide 24/`check.sh` updates.

## Tasks

1. Add `Rack::solo`, `SharedState` solo atomics, `sync_solo`, mixer effective-mute derivation and tests.
2. Add the SOLO key to mixer strips, `Request::ToggleSolo`, mirror `PanelState.solo`, tips and live tests.
3. Update guide 24 and `check.sh` pins; verify no save-format change.

## Non-goals

- No multi-solo, solo-safe mode, solo on strip-band cells/device card, keyboard shortcut, or saved solo.
- No audio-path locks/allocation; no change to `SAVE_VERSION`.

## Progress

- **Tasks 1–3 — rack solo, strip key, guide.** `Rack::solo: Option<usize>` with `toggle_solo`,
  `sync_solo` and `SharedState::{solo_active, solo_me, set_solo, is_silenced}`; `mixer` uses
  `solo_mutes` / `is_silenced` for the effective mute; `Request::ToggleSolo`; `PanelState::solo` mirror; `StripRects::solo`
  beside `mute`; `tips::Control::MixSolo`. Tests: `solo_silences_neighbours_and_restores_manual_mutes`,
  `the_solo_key_asks_to_toggle_that_strip_and_explains_itself`,
  `solo_is_not_saved_and_a_manual_mute_survives_while_solo_is_on`; guide 24/20 and check.sh updated.
  Solo is not saved, not controller-learnable, and removed with its device.
