## Progress

- **The design is approved** (`01-the-picker.md`, 2026-12-10). Branch `phase-12-picker`, cut from `phase-11-effects@917f01c`
  (which carries the send-tap round, not yet on main — the picker's PR is stacked on it).
- **Task 1 complete** (`e8db09c`). `effects::EffectKind` (two kinds, the other four arrive with their tasks), `state::EffectSlot`,
  `EffectSlot`-backed `SharedState` and `DeviceMix`, the mixer's `Engine`/`StripEffect`/`RackEffect`, the band's `Column`, and
  `SAVE_VERSION` 17 with the fourteen-and-ten legacy fields folded on load. **`the_console_still_writes_these_bytes` passed
  untouched** — the refactor moved no sample. The migration is tested against `tests/fixtures/session_v16.json`, which the
  pre-refactor build wrote itself. Two bugs were found by the task's own tests and fixed: a v14 document's fold landed on zeros
  (the legacy fields needed the version-16 launch values as their serde defaults), and the rack's returns ran on a shut send and
  left a 1e-19 denormal on the bus (the gate is now the strip's). Rulings are in `.superpowers/sdd/02-the-picker-plan/task1-rulings.md`
  and in the ledger's `Ruling:` lines.
- **Task 2 complete** (`8f423e8`). The pool is `4 * MAX_DEVICES + 2` — eighteen at four devices — with `every_slot_can_be_a_delay_at_once`
  proving ten live lines (both slots of four strips and both of the rack's) and `delay_passes` counting the rack's as well as the
  strips'.
- **Where the next session picks up: Task 3, the picker.** It is the first task that touches `ui/mod.rs`'s card order; read
  `device_card::Picker` and the frame's draw order first, then the task's Interfaces block (`SlotTarget`, `picker_rect`,
  `picker_rows`, `draw`). Nothing is half-built: every gate is green at `8f423e8`.
- **Not yet in this plan, deliberately:** the branch review at the pull request (`AGENTS.md`).
