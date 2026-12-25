# Mute and solo chains — design

## Intent and why

A rack plays up to eight machines at once, but a player can only audition one of them at a time with `SOLO`: the
rack stores one soloed device number and every key lights for that one device. Mute is already independent per
device, but a normal mute click leaves every other mute where it was, so there is no way to say "only these two"
with one gesture or to clear a multi-device chain from an item in it.

The player asked for mute and solo to behave as **chains**: `Shift`-click adds a device to a chain, while a normal
click leaves just the clicked device in the chain apart from the current device. Solo still takes precedence over
manual mutes, and clearing solo restores the mute chain untouched.

## Goals

- Both mute and solo are chains of device numbers.
- With no chain (empty) or a one-device chain, a normal click behaves exactly as today: clicking the active sole
  device clears it; clicking an inactive device makes it the chain.
- With a multi-device chain, a normal click on any device leaves just that device in the chain (`{D}`), whether or
  not it was in the chain.
- `Shift`-click on a device outside the chain adds it (`C ∪ {D}`).
- `Shift`-click on a device already in the chain clears the whole chain (`{}`).
- While any device is soloed, every soloed device is heard and every other device is silent; a soloed device is
  heard even when muted by hand; clearing solo restores the manual mute chain exactly.
- The rule applies to the strip cell `S`/`M`, mixer `SOLO`/`MUTE`, device-card `MUTE`, and normal MIDI `SOLO`/`MUTE`
  performance presses (MIDI has no Shift modifier).
- Automation values, loaded songs, saved mutes and direct rack state edits are data, not clicks, and never clear a
  chain.
- Guide prose, tooltips and tests describe the new behaviour. No save-format change and no face geometry change.

## Non-goals

- No change to `SAVE_VERSION` (`45`), `SavedState`, `SavedDevice`, or solo persistence: solo is still monitoring
  state and never saved; each device's mute still saves as it does today.
- No new MIDI learn target, template row, or keyboard shortcut. MIDI `MUTE`/`SOLO` presses are normal clicks.
- No drum-voice mute change: the drum face's `Shift`-click voice mute is a separate voice-mask feature.
- No new screenshot: key captions and layout do not move; only modifier semantics and tooltip copy change.

## Approaches considered

- **Per-device solo membership (chosen).** Keep the existing per-device `solo_active`/`solo_me` atomics as the
  solo gate the audio path reads, and make `solo_me` on each device the membership of the solo chain. `Rack` and
  the MIDI handler collect the chain by scanning those atomics, apply one pure chain rule, and fan the new chain
  back out. Mute already lives in each device's `mute` atomic. No new lock, no shared mutable list, no audio-path
  allocation, and no change to the mixer's `solo_mutes()`/`is_silenced()` gate.
- **A shared solo list in `GlobalMix`.** Would replace the single `AtomicUsize` with an `ArcSwap<Vec<usize>>` or a
  mutex and then mirror it into the same per-device gates. Rejected: it adds a second source of truth alongside the
  gates the audio thread already reads, and a lock or CAS loop for a list the devices can hold themselves.

## Design, as approved

- `device::chain_after_click(chain: &[usize], number: usize, shift: bool) -> Vec<usize>` is the one implementation
  of the click rule:
  - `shift == true`: if `number` is in `chain`, return empty; otherwise return `chain` with `number` appended.
  - `shift == false`: if `chain == [number]`, return empty (today's second click); otherwise return `vec![number]`.
- `GlobalMix::solo`, `soloed()` and `set_soloed()` are removed. `Rack::soloed() -> Vec<usize>` reads the device
  numbers whose `SharedState::is_soloed()` is true, in rack order.
- `Rack::click_solo(index, shift)` and `Rack::click_mute(index, shift)` apply `chain_after_click` to the current
  chain and write membership back to every device. `Rack::sync_solo()` recomputes `solo_active` and `solo_me` from
  the devices' existing `solo_me` flags; add/remove/replace call it so a new device joins gated during a solo and
  removing the last soloed device clears the gates.
- `Request` carries click intent, not a desired boolean: `ClickMute { index, chain }` and
  `ClickSolo { index, chain }`, where `chain` is `true` when Shift is held. `main` calls the rack methods. The
  panel's `PanelState::solo: Vec<usize>` is the rack's soloed numbers and lights every soloed key.
- The MIDI `PerformanceTarget::Solo` and `Mute` handlers resolve the target number, collect the current chain from
  `BusState::slots`, apply `chain_after_click(..., false)`, and write the result to every slot's `set_solo` /
  `set_mute`. Automation and persistence keep writing per-device values directly.
- The UI reads `ui.input(|input| input.modifiers.shift)` on a click to the strip `S`/`M`, mixer `SOLO`/`MUTE` and
  card `MUTE`, and sends `chain: true`; learn-mode clicks still pick the target and ignore modifiers. Tooltips on
  those four controls state the normal/Shift-click chain rule.
- The guide's rack, mixer, card and reference pages describe the chain rule and remove the old "only one device can
  be soloed" claims; `docs/guide/check.sh` pins the new claims and rejects the removed ones.

## What is left to the builder

Exact test names, the file list and step ordering are recorded in `plans/phase 49/01-mute-solo-chains.md`. No
open player-facing decision remains.
