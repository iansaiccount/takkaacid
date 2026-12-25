# Mute and Solo Chains Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at
> the end of every task.

**Goal:** Make mute and solo work as chains of devices: a normal click isolates the clicked device (or toggles a
one-device chain off), and a `Shift`-click adds an inactive device to the chain or clears the chain when the
clicked device is already in it, across the strip, mixer, device card and MIDI controls, with solo still taking
precedence over manual mutes.

**Architecture:** Per-device `mute` and `solo_me` atomics remain the audio path's source of truth. A pure
`device::chain_after_click` rule turns a click on the current chain into the next chain; `Rack` and the MIDI
handler collect the chain from those atomics, apply the rule, and fan membership back out. The single
`GlobalMix::solo` number and `Request::SetMute`/`Request::ToggleSolo` are replaced with chain-aware
`Rack::click_solo`/`click_mute` and `Request::ClickSolo`/`ClickMute`.

**Tech Stack:** Rust workspace (`acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** `docs/superpowers/specs/2026-12-25-mute-solo-chains-design.md`

## Global Constraints

- The exact click rule, for both mute and solo chains (`C` is the current set of device numbers in that chain,
  `D` the clicked device):
  - `shift == false`: if `C == {D}` return `{}` (today's second click); otherwise return `{D}` (empty, one-other,
    or multi chain all become just the clicked device; an empty/single chain behaves as today).
  - `shift == true`: if `D ∈ C` return `{}` (clears the whole chain); otherwise return `C ∪ {D}`.
- Solo precedence is unchanged in kind, now for every soloed device: while any solo is active, every device not in
  the solo chain is silenced; every device in the chain is heard even if muted by hand; clearing solo restores the
  manual mute chain untouched. Mute automation remains suspended while solo is active (existing behaviour).
- Automation, song/rack load, and direct `SharedState::set_mute` / `set_solo` calls are data paths and do **not**
  clear a chain. Only the face/MIDI click handlers use the chain rule.
- No `SAVE_VERSION` bump (stays `45`), no `SavedState`/`SavedDevice` field or order change, no new file field.
- Audio path unchanged: no lock, no allocation, no new atomic; `SharedState::solo_mutes`/`is_silenced` still drive
  the mixer.
- No `_` arms or `==` on catalogue enums added; no font glyphs; no face geometry/caption changes.
- MIDI `SOLO`/`MUTE` presses are normal clicks (`shift == false`) because MIDI has no Shift modifier. Learn-mode
  clicks still pick their target and ignore Shift.
- Run the gates at the end of every task that touches Rust: `cd rust && cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Run `./docs/guide/check.sh` when the
  guide moves. Kill any `takka-acid` or `Xvfb` you launch.

## Review Focus

- **Stale "one solo" assumptions:** every `rack.solo()` / `panel.solo == Some(...)` / `GlobalMix.solo` use is
  replaced; no second solo list or stale single-solo doc claim remains.
- **A multi chain is not cleared by a data path:** song load, rack recall, automation mute writes and
  `SharedState::set_mute(true)` on two devices stay in a multi mute chain; only clicks apply the rule.
- **Solo precedence across a chain:** with `{A, B}` soloed and `A`/`B`/`C` in any manual mute state, `A` and `B`
  are audible and `C` is silent; clearing the chain restores exactly the manual mutes of all three.
- **Device-number identity:** chains store stable device numbers, not rack indices, so reordering devices keeps
  the same devices soloed/muted and removing one soloed device of a multi chain leaves the others soloed.
- **Remove/add during a chain:** a device added or duplicated while a solo chain is active starts gated; removing
  the last soloed device clears every remaining device's `solo_active`.
- **Modifier plumbing:** a `Shift`-click on strip `S`/`M`, mixer `SOLO`/`MUTE` and card `MUTE` sends `chain: true`;
  a normal click sends `chain: false`; learn mode still ignores the modifier and only picks.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/device.rs` — `chain_after_click`, remove `GlobalMix` solo field/methods,
  `Rack::soloed`, `Rack::click_solo`, `Rack::click_mute`, `Rack::sync_solo`, `Request::ClickSolo`/`ClickMute`.
- Modify `rust/crates/acid-app/src/state.rs` — comments on `solo_active`/`solo_me`/`solo_mutes` describe the solo
  chain; no logic change.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — `apply_button` `Solo`/`Mute` arms use
  `chain_after_click(..., false)` and write the whole chain to `BusState::slots`.
- Modify `rust/crates/acid-app/src/main.rs` — `fill_mirrors` sets `panel.solo = rack.soloed()`, request drain calls
  `rack.click_solo` / `rack.click_mute`.
- Modify `rust/crates/acid-app/src/ui/mod.rs` — `PanelState::solo: Vec<usize>`, default `Vec::new()`.
- Modify `rust/crates/acid-app/src/ui/strip.rs`, `ui/mixer_panel.rs`, `ui/device_card.rs` — soloed lit checks use
  `.contains(&number)`; clicks send `ClickSolo`/`ClickMute` (Task 1 sends `chain: false`; Task 2 reads Shift).
- Modify `rust/crates/acid-app/src/ui/tips.rs` — four tooltips state the click/Shift-click chain rule (Task 2).
- Modify tests: `tests/mixer.rs`, `tests/performance.rs`, `tests/persist.rs`, `tests/rack_recall.rs`,
  `tests/templates.rs`, `tests/devices_live.rs`, `tests/mixer_live.rs`, `tests/device_card_live.rs`,
  `tests/poly_sampler_live.rs`.
- Modify guide: `docs/guide/src/18-a-rack-of-devices.md`, `24-the-mixer.md`, `20-reference.md`,
  `19-a-devices-card.md`, `docs/guide/check.sh` (Task 3).

Interfaces later tasks rely on:

```rust
// device.rs
pub(crate) fn chain_after_click(chain: &[usize], number: usize, shift: bool) -> Vec<usize>;
impl Rack {
    pub fn soloed(&self) -> Vec<usize>;
    pub fn click_solo(&mut self, index: usize, shift: bool);
    pub fn click_mute(&mut self, index: usize, shift: bool);
    pub fn sync_solo(&self);
}
pub enum Request {
    ClickMute { index: usize, chain: bool },
    ClickSolo { index: usize, chain: bool },
    // ...existing variants...
}
// ui/mod.rs
pub struct PanelState { pub solo: Vec<usize>, /* ... */ }
```

---

### Task 1: Chain rule, rack/MIDI model and request plumbing

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`, `ui/strip.rs`, `ui/mixer_panel.rs`, `ui/device_card.rs`
- Test: `src/device.rs` unit tests, `tests/mixer.rs`, `tests/performance.rs`, `tests/persist.rs`,
  `tests/rack_recall.rs`, `tests/templates.rs`, `tests/devices_live.rs`, `tests/mixer_live.rs`,
  `tests/device_card_live.rs`, `tests/poly_sampler_live.rs`

**Interfaces:**
- Consumes: existing `SharedState::{is_muted,set_mute,is_soloed,set_solo}` and `BusState::{slots,numbers}`.
- Produces: the `chain_after_click` / `Rack` / `Request` / `PanelState::solo` interfaces above.

- [ ] **Step 1: Add failing model tests in `device.rs` and the rack/MIDI integration tests.**

  In `src/device.rs`, add unit tests for `chain_after_click` pinning every transition:
  - empty normal `2` -> `[2]`;
  - `[1]` normal `1` -> `[]`;
  - `[1]` normal `2` -> `[2]`;
  - `[1, 2]` normal `1` -> `[1]`; `[1, 2]` normal `3` -> `[3]`;
  - `[1]` shift `2` -> `[1, 2]`;
  - `[1, 2]` shift `1` -> `[]`; `[1, 2]` shift `3` -> `[1, 2, 3]`;

  In `tests/mixer.rs`, update `solo_silences_neighbours_and_restores_manual_mutes` and
  `a_device_added_or_duplicated_during_solo_starts_gated` to the new API and add:
  - `solo_and_mute_chains_follow_the_click_rule`: a three-device rack; normal/shift `click_solo` and `click_mute`
    sequences produce the exact chains above (`rack.soloed()` for solo; `is_muted()` per device for mute), and
    `set_mute(true)` directly on two devices does not clear the mute chain (it is data, not a click).
  - `a_multi_solo_chain_hears_every_soloed_device`: three devices playing; mute device 0 manually, build solo chain
    `{device0, device1}`, render the mixer and assert devices 0,1 peak above 0.01 while device 2 peaks 0.0; clear
    solo and assert device 0 is silent again (manual mute restored) and devices 1,2 audible.
  - `removing_one_soloed_device_keeps_the_rest_of_the_solo_chain`: four devices, solo 0 and shift-solo 1, move
    device 0/1 and assert membership follows numbers; remove device 0 and assert device 1 remains the sole soloed
    device; remove device 1 and assert no solo remains and `solo_active()` is false on the survivors.

  In `tests/performance.rs`, update existing `rack.solo()` assertions to `rack.soloed()` and add:
  - `midi_solo_and_mute_are_normal_clicks_on_the_chain`: build multi solo `{first, second}` and multi mute
    `{first, second}` with `click_solo(.., true)` / `click_mute(.., true)`; a MIDI `Solo` press on `first` leaves
    `rack.soloed() == vec![first]`, a second press clears it; a MIDI `Mute` press on `first` leaves only `first`
    muted, a second press unmutes all.

- [ ] **Step 2: Run the new tests and confirm they fail/do not compile against the old API.**

  `cd rust && cargo test -p acid-app --test mixer --test performance` — expected FAIL (missing `soloed`,
  `click_solo`, `click_mute`, `chain_after_click`).

- [ ] **Step 3: Implement the chain rule and rack state in `device.rs`.**

  Add `pub(crate) fn chain_after_click(chain: &[usize], number: usize, shift: bool) -> Vec<usize>` with the exact
  rule above. Remove `GlobalMix::solo` field, `soloed()`, `set_soloed()` and the `Default` initialiser; update the
  `GlobalMix` doc comment. Add `Rack::soloed()` collecting `device.number` where `device.state.is_soloed()`.
  Replace `Rack::toggle_solo` with `Rack::click_solo(index, shift)` and add `Rack::click_mute(index, shift)`;
  both return on an out-of-range index, collect the current chain (`soloed()` or muted numbers by `is_muted()`),
  call `chain_after_click`, and write membership to every device (`set_solo(!next.is_empty(), next.contains(&n))`
  / `set_mute(next.contains(&n))`). Rewrite `sync_solo` to recompute `active = any is_soloed()` and fan that
  `active` plus each device's existing `is_soloed()` back out. In `replace_devices_from` drop the
  `global.set_soloed(None)` call and keep `sync_solo()`. In `remove` drop the single-solo clear block and keep
  `sync_solo()`; update the comment. Update `Request` to `ClickMute { index, chain }` and
  `ClickSolo { index, chain }` with doc comments saying `chain` is Shift held and the normal/Shift rule.
  Update `state.rs` comments: `solo_active`/`solo_me` describe membership in the rack's solo chain, and
  `solo_mutes`/`is_silenced` say a strip is silent when a solo is active and it is not in the chain.

- [ ] **Step 4: Update the MIDI `Solo` and `Mute` handlers in `midi/performance.rs`.**

  In `apply_button`, resolve the target number exactly as today (`Focused => state.automation_device()`, explicit
  number; return if `!bus.numbers.contains(&number)`). For `Solo`: collect current soloed numbers from
  `bus.slots.iter().zip(&bus.numbers)` where `slot.is_soloed()`, call `chain_after_click(&current, number, false)`,
  then for every slot call `slot.set_solo(!next.is_empty(), next.contains(slot_number))`. For `Mute`: do the same
  with `is_muted()` and `set_mute(next.contains(slot_number))`; do not call `resolve_device` for the mutation (the
  existing `resolve_device` stays for other targets). Keep no new allocation in the audio callback (this runs on
  the MIDI thread).

- [ ] **Step 5: Update `main.rs`, `PanelState` and the UI compile path.**

  In `ui/mod.rs` change `PanelState::solo` to `pub solo: Vec<usize>` (doc: the device numbers the rack has soloed,
  in rack order) and default `Vec::new()`. In `main.rs::fill_mirrors` set `self.panel.solo = self.rack.soloed()`;
  in `apply_device_request` replace the two arms with `Request::ClickSolo { index, chain } =>
  self.rack.click_solo(index, chain)` and `Request::ClickMute { index, chain } =>
  self.rack.click_mute(index, chain)` (drop the old `SetMute` body). In `ui/strip.rs` and `ui/mixer_panel.rs`
  replace `state.solo == Some(number)` with `state.solo.contains(&number)`. At the three UI click sites
  (`strip.rs` S and M, `mixer_panel.rs` SOLO and MUTE, `device_card.rs` MUTE) send the new `ClickSolo`/`ClickMute`
  with `chain: false` for now (Task 2 wires the Shift modifier); leave learn-mode behaviour unchanged.

- [ ] **Step 6: Update existing tests for the new API and semantics.**

  - `tests/mixer.rs`: `rack.toggle_solo(i)` -> `rack.click_solo(i, false)`; `rack.solo()` -> `rack.soloed()`
    compared as `vec![...]` / `Vec::<usize>::new()`.
  - `tests/persist.rs`: `solo_is_not_saved_and_a_manual_mute_survives_while_solo_is_on` uses `click_solo(second,
    false)` and asserts `rebuilt.soloed().is_empty()`; keep the manual mute assertions.
  - `tests/rack_recall.rs`: use `click_solo(0, false)` and assert `rack.soloed().is_empty()`.
  - `tests/templates.rs`: assertions become `rack.soloed() == vec![device_number]` and `Vec::<usize>::new()`.
  - `tests/performance.rs`: remaining `rack.solo()` checks become `rack.soloed() == vec![...]` / empty.
  - `tests/devices_live.rs`: `panel.solo = Vec::new()` / `vec![1]`; request assertions use
    `Request::ClickMute { index: 1, chain: false }` and `Request::ClickSolo { index: 1, chain: false }`.
  - `tests/mixer_live.rs`: `panel.solo = vec![...]` / `Vec::new()`; request assertion `Request::ClickSolo {
    index: 0, chain: false }`.
  - `tests/device_card_live.rs`: request assertion `Request::ClickMute { index: 1, chain: false }`.
  - `tests/poly_sampler_live.rs`: both mute clicks assert `Request::ClickMute { index: 0, chain: false }` (click
    intent no longer carries the desired boolean; the second click is still a normal click on a muted device).

- [ ] **Step 7: Run the gates and commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "mute and solo chains in the rack and MIDI"`

---

### Task 2: Shift-click on the strip, mixer and card, live tests and tooltips

**Files:**
- Modify: `rust/crates/acid-app/src/ui/strip.rs`
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/device_card.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/devices_live.rs`, `tests/mixer_live.rs`, `tests/device_card_live.rs`,
  `tests/poly_sampler_live.rs` (only if its helper needs a Shift frame)

**Interfaces:**
- Consumes: `Request::ClickSolo { index, chain }`, `Request::ClickMute { index, chain }`, `PanelState::solo:
  Vec<usize>` from Task 1.
- Produces: Shift modifier plumbing on the four face controls, multi-solo key lighting, updated tooltip copy.

- [ ] **Step 1: Add failing live panel tests for Shift-click and multi-solo lighting.**

  In `tests/devices_live.rs`:
  - `shift_click_on_a_cells_solo_or_mute_asks_for_the_chain`: with two cells, `click_in(..., Modifiers::SHIFT)` on
    cell 1's `solo_rect` asks `Request::ClickSolo { index: 1, chain: true }`; on cell 1's `mute_rect` asks
    `Request::ClickMute { index: 1, chain: true }`; a plain click on the same keys still asks `chain: false`.
  - Extend or add a lighting test with `panel.solo = vec![1]` (device numbers of both cells) and assert both
    cells' `S` keys are lit.

  In `tests/mixer_live.rs`:
  - `shift_click_on_the_mix_solo_or_mute_asks_for_the_chain`: with `panel.mixer = true`, a `Modifiers::SHIFT`
    click on `strip.solo` asks `Request::ClickSolo { index: 0, chain: true }`, and on `strip.mute` asks
    `Request::ClickMute { index: 0, chain: true }`; plain clicks stay `chain: false`.
  - Extend the SOLO painting test with two states and `panel.solo = vec![first, second]`; assert both strips show
    `SOLO ON`.

  In `tests/device_card_live.rs`:
  - `shift_click_on_the_card_mute_asks_for_the_chain`: open the card on device 1 and `Modifiers::SHIFT`-click
    `rows.mute`; assert `Request::ClickMute { index: 1, chain: true }`.

  (If the shared `common::click_in` already sends `ModifiersChanged(mods)` and `press(at, mods)` — it does — no
  harness change is needed.)

- [ ] **Step 2: Run the new tests and confirm the Shift cases fail.**

  `cd rust && cargo test -p acid-app --test devices_live --test mixer_live --test device_card_live` — expected
  FAIL: requests currently carry `chain: false` because Task 1 left the modifier unwired.

- [ ] **Step 3: Wire `ui.input(|input| input.modifiers.shift)` into the four face click sites.**

  In `strip.rs`, inside `if solo.clicked()` / `if mute.clicked()`'s non-learn branch, read
  `let chain = ui.input(|input| input.modifiers.shift);` and send `Request::ClickSolo { index, chain }` /
  `Request::ClickMute { index, chain }`. In `mixer_panel.rs`, inside the non-learning `solo_key.clicked()` /
  `key.clicked()` branches, do the same with `Request::ClickSolo` / `Request::ClickMute`. In `device_card.rs`,
  inside `if mute.clicked()` read Shift and send `Request::ClickMute { index, chain }`. Keep the learn-mode paths
  exactly as they are (a click while learning picks the target and ignores Shift). Do not change the
  `egui::Id`s of any key.

- [ ] **Step 4: Update the four tooltips in `ui/tips.rs`.**

  Update `DeviceMute`, `DeviceSolo`, `MixMute`, `MixSolo` to say the normal/Shift-click rule in plain player
  wording: a click isolates that device (or clears it when it is the only one), `Shift`-click adds it to the
  chain or clears the chain when it is already in it; solo still says soloed devices play even when muted by hand
  and clearing solo restores manual mutes. Keep titles unchanged and no non-ASCII characters.

- [ ] **Step 5: Run the gates and commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src/ui rust/crates/acid-app/tests && git commit -m "shift-click builds mute and solo chains"`

---

### Task 3: Guide pages and check pins

**Files:**
- Modify: `docs/guide/src/18-a-rack-of-devices.md`
- Modify: `docs/guide/src/24-the-mixer.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/19-a-devices-card.md`
- Modify: `docs/guide/check.sh`

**Interfaces:**
- Consumes: the final player-facing behaviour from Tasks 1–2.
- Produces: guide prose and pinned facts that match the panel.

- [ ] **Step 1: Update the rack page (`18-a-rack-of-devices.md`).**

  In *Mute, not stop* describe the mute chain: a normal `M` click leaves just that device muted (or unmutes it
  when it is the only muted one); `Shift`-click adds it to the muted chain, or clears the chain if it is already
  in it. In *Solo, not mute* describe multiple soloed devices: a normal `S` click leaves just that device soloed
  (or clears a single solo as before), `Shift`-click adds a device to the solo chain or clears the chain when
  clicked on one already in it; every soloed device is heard even when muted by hand, every other device is
  silent, clearing solo restores every manual mute; remove "Only one device can be soloed at a time." Keep the
  existing statement that `S` is the same switch as the mixer's `SOLO` and solo is not saved.

- [ ] **Step 2: Update the mixer, card and reference pages.**

  - `24-the-mixer.md` *Solo and mute*: describe the same chain rule for the mixer's `SOLO`/`MUTE` keys, multiple
    soloed strips, solo precedence and restored mutes; remove "Only one strip can be soloed."
  - `19-a-devices-card.md`: the `MUTE OFF` / `MUTE ON` bullet notes it is the same mute as the cell's `M`,
    including the click/Shift-click chain rule.
  - `20-reference.md`: update the mixer `MUTE`/`SOLO` rows and the strip cell `S`/`M` rows so a normal click and
    `Shift`-click both state the chain rule; keep the rows' existing wording where check pins rely on it.
  - Check `14-midi.md` and `29-performance-templates.md` for any claim that a MIDI `SOLO`/`MUTE` press does
    something other than a normal click; update only if it contradicts the new rule.

- [ ] **Step 3: Update `docs/guide/check.sh`.**

  Keep existing pins that remain true (`its \`S\` solo, its \`M\` mute`, `every manual mute returns exactly as it
  was`, etc.), adjust any pinned phrase this round reworded (for example the `click \`S\` | solo that device` row),
  add pins for the new claims (normal click isolates / `Shift`-click adds or clears the chain), and add `gone`
  checks for the removed single-solo claims (`Only one device can be soloed at a time`, `Only one strip can be
  soloed`). No screenshot changes: the key layout and captions did not move.

- [ ] **Step 4: Run the guide check and gates, then commit.**

  `./docs/guide/check.sh` — green.
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — green (no Rust change should be needed; still run the gate).
  `git add docs/guide && git commit -m "guide: mute and solo chains"`

---

## Progress

- [x] Task 1 — done (commit `7f30fef`). Chain rule, rack/MIDI model and request plumbing. `device::chain_after_click`
  added with its eight-transition unit test; `GlobalMix` solo field/methods removed, `Rack::soloed`/`click_solo`/
  `click_mute`/`sync_solo` added and `replace_devices_from`/`remove` updated; `Request::ClickSolo`/`ClickMute` replace
  `ToggleSolo`/`SetMute`; `PanelState::solo` is now `Vec<usize>`; MIDI `Solo`/`Mute` handlers apply the normal-click rule
  across `BusState::slots`; strip, mixer and card click sites send `chain: false` (Task 2 wires Shift) and light soloed
  keys via `.contains(&number)`. `state.rs` comments describe the chain. Tests updated/added: `device.rs` unit test,
  `mixer.rs` chain/audio/remove tests, `performance.rs` MIDI chain test, and the `persist`, `rack_recall`, `templates`,
  `devices_live`, `mixer_live`, `device_card_live`, `poly_sampler_live` API updates. Ruling: the multi-solo audio test
  renders 8 blocks after clearing solo so the existing 10 ms mute ramp completes before asserting silence, matching the
  file's other mute-ramp tests. Gates: `cargo test --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.
- [x] Task 2 — done (commit `fc722ea`). Shift-click on the strip `S`/`M`, mixer `SOLO`/`MUTE` and card `MUTE` reads
  `ui.input(|input| input.modifiers.shift)` in the non-learn branch and sends `chain: true`; learn paths and egui `Id`s
  are unchanged. The four tooltips (`DeviceMute`, `DeviceSolo`, `MixMute`, `MixSolo`) state the normal/Shift-click chain
  rule, with titles unchanged and ASCII-only text. Tests added: `shift_click_on_a_cells_solo_or_mute_asks_for_the_chain`
  and multi-solo lighting (both cells lit for `panel.solo = vec![1, 2]`) in `devices_live.rs`;
  `shift_click_on_the_mix_solo_or_mute_asks_for_the_chain` and a two-strip `SOLO ON` check in `mixer_live.rs`;
  `shift_click_on_the_card_mute_asks_for_the_chain` in `device_card_live.rs`. `poly_sampler_live.rs` needed no helper
  change. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`
  all PASS. No blockers.
- [x] Task 3 — done (guide commit `05e0882`). Guide pages updated: `18-a-rack-of-devices.md` describes the silence-on-click chain for `M` and `S` (normal click isolates, `Shift`-click adds or clears the chain; every soloed device heard, clearing solo returns every manual mute); `24-the-mixer.md` gives the same chain rule for `SOLO`/`MUTE`, removes "Only one strip can be soloed" and keeps `every manual mute returns exactly as it was`; `19-a-devices-card.md` notes the card's `MUTE` face follows the same chain rule; `20-reference.md` mixer and strip-cell rows state the normal/Shift-click chain rule; `29-performance-templates.md` replaces the old "toggle the strip" wording with a normal click on the strip's solo or mute chain (MIDI has no Shift). `14-midi.md` had no contradictory claim and was left alone. `docs/guide/check.sh` keeps the true existing pins (`its \`S\` solo, its \`M\` mute`, `click \`S\` | solo that device`, `every manual mute returns exactly as it was`), adds positive pins for the chain prose on all four pages and the templates page, and adds `gone` guards for `Only one device can be soloed at a time` and `Only one strip can be soloed`. No screenshot change. Validation: `./docs/guide/check.sh` PASS; `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. No blockers.
- Branch review (independent subagent, read-only, strong tier): **clean — no findings.** Reviewed the plan's
  Files and Interfaces block and the full branch diff against `main`; confirmed one chain rule, old single-solo
  API gone, solo precedence/device-number/add-remove transitions pinned, MIDI normal-click handlers correct, no
  AGENTS.md convention violations, guide pins true, tests match the plan. Out-of-scope note recorded and left
  unchanged: `Rack::click_mute` does not set `panel.dirty`, exactly as the old `Request::SetMute` path did not
  (pre-existing save-tracking behaviour, not introduced here; revisit only in a later save-tracking round). No
  fix wave was needed.
