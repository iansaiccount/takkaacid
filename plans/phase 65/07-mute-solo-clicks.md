# Mute and solo click rules — plan 07

> Follow-up to plans [`01`](01-ux-tidy-up.md)–[`06`](06-mixer-send-knobs.md), requested by the player during the layout
> review. Branch `ux-tidy-up`; no push to `main`.

## What is wrong today

`device::chain_after_click` is shared by mute, solo and the two lock chains: a normal click isolates the clicked device
(`[number]`, unmuting/unsoloing the others) and a Shift-click adds it to the chain or removes it. So clicking a second
strip's `MUTE` unmutes every other muted strip. The player wants mute inverted:
- **Click MUTE**: toggle only that device's mute; never unmute other muted tracks.
- **Shift+click MUTE**: isolate that device — unmute all the other muted tracks (or unmute it when it is the only muted
  one).
- **Solo stays the opposite**: a normal click isolates that device (only it soloed), and **Shift+click adds it to / removes
  it from the solo chain** — the player believes this is already true, and the code does behave that way. Keep it and pin it.

The lock chains (`KEY LOCK`/`AUTO LOCK`) are untouched (normal isolates, Shift adds/removes).

## Design

- **Mute click rule** (`src/device.rs`): add `mute_after_click(chain, number, shift) -> Vec<usize>` beside
  `chain_after_click`:
  - `shift == false`: if `chain` contains `number`, remove only `number`; otherwise append `number` — an additive toggle
    that leaves every other muted device in the chain.
  - `shift == true`: isolate — if `chain == [number]` return empty (unmute it when it is the only one muted), else return
    `vec![number]` (mute it and unmute every other muted device).
  - `click_mute` uses `mute_after_click`; `click_solo` and both lock click methods keep `chain_after_click` unchanged.
  - Update the `chain_after_click` / `click_mute` / `click_solo` / `Request::ClickMute` docs to state the two different
    rules.
- **MIDI** (`src/midi/performance.rs`): `PerformanceTarget::Mute` has no Shift, so it uses the normal mute click
  (`mute_after_click(&current, number, false)`): toggles only the target device and leaves the others muted. `Solo` keeps
  `chain_after_click(..., false)` (normal click isolates). Update the module test `midi_solo_and_mute_are_normal_clicks_on_the_chain`.
- **UI / tips**: the strip band's `M`/`S`, mixer `MUTE`/`SOLO`, device card `MUTE OFF`/`ON`, and MIDI learn targets all
  carry `chain: shift` to the same `click_mute`/`click_solo` rules; no id or request shape changes. Update
  `tips::Control::MixMute` and `DeviceMute` wording (click toggles this mute without changing the other muted strips;
  Shift-click isolates/unmutes the others, or clears this one when it is the only muted strip). `MixSolo`/`DeviceSolo`
  keep their current wording (normal isolates, Shift adds/removes).

### Guide and pins

- `docs/guide/src/18-a-rack-of-devices.md` Mute paragraph: `M` silences that device; normal click toggles that device's
  mute without changing any other muted device; Shift-click isolates it (unmutes all other muted devices, or clears it when
  it is the only one muted). Solo paragraph already says normal isolates / Shift adds-or-removes: keep it.
- `docs/guide/src/24-the-mixer.md` "Solo and mute": same distinction for `SOLO`/`MUTE`; solo unchanged.
- `docs/guide/src/19-a-devices-card.md` card mute line; `docs/guide/src/20-reference.md` `click MUTE`/`click M` rows;
  `docs/guide/src/29-performance-templates.md` MIDI strip sentence (normal `SOLO` isolates, normal `MUTE` toggles only that
  device; MIDI has no Shift).
- `docs/guide/check.sh`: update the Phase 49 mute-chain pins to the new wording (keep the solo pins and the lock pins);
  add gone guards for the retired mute-isolates phrasing (`A normal click on \`M\` isolates that device`,
  `A normal click on \`MUTE\` isolates that strip`, `a \`Shift\`-click adds the device to the mute chain`, etc.).
- Screenshots/`img/README.md` remain held until player layout approval.

## Tests

- `tests/mixer.rs`: rewrite the mute half of `solo_and_mute_chains_follow_the_click_rule`:
  normal clicks toggle independently (mute A, mute B keeps A muted; click A again leaves only B); Shift-click on B/C
  isolates (unmutes all other muted devices); Shift-click on the sole muted device clears it; data-path mutes stay as-is.
  Keep the solo half unchanged and add/keep an explicit assertion that a normal solo click isolates and Shift adds/removes.
- `tests/performance.rs`: MIDI mute test expects normal press to toggle the pressed device without clearing others;
  solo test keeps normal-isolate behavior.
- `src/midi/performance.rs` tests: update any mute isolation expectations.
- `src/ui/tips.rs` tests (if any pin the old mute wording) and any other failing tests.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`.

## Task list

- [x] **Task 1:** Add `mute_after_click`, invert mute's click/Shift rule, apply the normal mute rule to MIDI, update tips,
  tests and guide prose/pins/gone guards; run all gates + guide check; update Progress; commit
  `fix(ui): mute toggles one strip and Shift-click isolates it`.

## Non-goals

- No change to solo's rule (already normal-isolates, Shift-adds/removes) or to `KEY LOCK`/`AUTO LOCK`.
- No change to mixer layout, save file, mapping templates, or strip/mixer geometry.
- No screenshots or `img/README.md` row updates until the player approves.

## Progress

- [x] Task 1 — mute toggles one strip; Shift-click isolates it; solo unchanged. Added `device::mute_after_click` and its
  transition table (normal toggles only the clicked device, Shift isolates or clears a single mute); `click_mute` now uses
  it while `click_solo`, `click_keyboard_lock` and `click_automation_lock` stay on `chain_after_click`. `PerformanceTarget::Mute`
  uses `mute_after_click(..., false)` so a MIDI press toggles only the pressed device; `Solo` still isolates. Updated
  `tips::Control::MixMute` and `DeviceMute`, the Phase 49 mixer test (`tests/mixer.rs`), the MIDI test
  (`tests/performance.rs`, renamed `midi_solo_and_mute_follow_their_normal_click_rules`), and the guide prose in pages
  18, 19, 20, 24 and 29 with the Phase 49 pins and Phase 65 gone guards in `docs/guide/check.sh`. Evidence:
  `cargo nextest run --workspace` (3141 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh` (guide: ok). No screenshots per plan.
