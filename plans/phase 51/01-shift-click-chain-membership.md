# Shift-Click Chain Membership Fix

**Goal:** A `Shift`-click on a mute, solo, keyboard-lock or automation-lock key adds the clicked device to that chain if
it is absent, or removes only that device if it is already in the chain. It never clears the rest of the chain. A normal
click keeps the existing rule: isolate the clicked device, or toggle it off when it is the sole chain member.

**Architecture:** `device::chain_after_click` is the one rule shared by the rack, the strip/mixer/card request handlers
and the MIDI performance buttons. Changing its Shift branch fixes all four chains.

**Tests:** Update the `chain_after_click` unit transitions, the rack lock-chain tests, the mixer chain test (solo and
mute, including the audio check restoring manual mutes) and keep the live-widget request tests. Run the full gates and
the guide check.

**Docs:** Update the live guide pages, tooltips and `docs/guide/check.sh` pins so the book says Shift adds or removes
that device rather than clearing the chain.

## Tasks

- [x] **Task 1:** Change `chain_after_click` so a Shift-click on a chain member retains every other member, and update
  its comments and the `Request`/rack doc comments.
- [x] **Task 2:** Update the unit and integration tests for the new Shift transitions.
- [x] **Task 3:** Update the guide pages, tooltips and pinned facts; run `./docs/guide/check.sh`.

## Non-goals

- No change to normal-click behaviour.
- No `SAVE_VERSION` or persistence change.
- No audio-path change.

## Progress

- Tasks 1–3 done and committed on `fix/shift-click-chain-membership` (`5aca2ab`). `chain_after_click`'s Shift branch now
  filters only the clicked device out of the chain instead of returning empty; normal clicks are unchanged. Unit
  transitions and rack lock/solo/mute model tests updated; tooltips, guide pages (`18`, `19`, `20`, `24`) and pinned
  facts updated. Gates green: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `./docs/guide/check.sh`.
- Branch review dispatched (read-only subagent on the full `main...HEAD` diff): no issues found, no AGENTS.md
  convention violations. Its two P2 notes: plan checkboxes/progress were stale (fixed here), and the dated design specs
  under `docs/superpowers/specs/` still describe the old clears-the-chain rule. Left as historical records because
  AGENTS.md says the book (`docs/guide`) is the only documentation and this plan records the correction.
- Ruling: normal-click semantics were left unchanged deliberately; they already isolate the clicked device and toggle
  off a sole member, matching the requested behaviour.
