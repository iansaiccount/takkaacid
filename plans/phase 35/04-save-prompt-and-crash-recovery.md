# 35.04 — Save prompt and crash recovery

**Spec:** [`docs/superpowers/specs/2026-12-18-save-prompt-and-crash-recovery-design.md`](../../docs/superpowers/specs/2026-12-18-save-prompt-and-crash-recovery-design.md)

## What is wrong today

`AUTOSAVE` only gates the two-second timer. Even with it off, `main` calls `save()` on exit
and before New/demo/load song/load rack/load bank, overwriting `state.json` and the open
song file. There is no crash snapshot, so a crash loses unsaved work.

## Design

- `persist`: `save_recovery`, `load_recovery`, `clear_recovery` around `<data>/recovery.json`
  using the existing atomic writer and `SavedState` format; recovery loads `sanitize` +
  `upgraded` like `open`.
- `main`: keep `AUTOSAVE` off by default. With it off, a dirty session writes the recovery
  snapshot on the debounce instead of `save()`. Successful complete saves and clean discards
  clear the snapshot. Quit prompts Yes/No when dirty and autosave is off; New/demo/load
  prompts Yes/No/Cancel instead of `self.save()`. Startup checks `load_recovery` and asks
  Yes/No to recover.
- Prompts are `rfd::MessageDialog` in `main` (same boundary as the existing file dialogs).
- Guide pages 13, 17 and the help card note describe the new behaviour; `check.sh` pins the
  new facts and guards old "saved on exit" wording.

## Tests

- `persist`/`restore`: recovery snapshot round-trips without touching `state.json`, clears
  idempotently, and rejects garbage.
- `main` unit tests for the pure settle decision (`dirty` + `autosave` -> nothing/save/ask).
- Existing save/autosave/settings tests stay green; full workspace and guide gates.

## Tasks

1. Add recovery snapshot persistence + tests; add the pure save-decision helper and wire
   prompts, exit, switch actions and startup recovery; update help/guide/check.sh; run gates
   and commit.

## Non-goals

- No save format version bump or new save fields; no new screenshot.
- No change to `AUTOSAVE ON` debounce/save contents.

## Progress

- [x] Task 1: save prompt and crash recovery — done. `persist` has `recovery.json` atomic save/load/clear;
  `main` keeps `AUTOSAVE` off by default, writes only the recovery snapshot on the debounce while off, asks
  Yes/No on quit when dirty, asks Yes/No/Cancel before New/demo/song/rack/bank replacement, and offers
  recovery at startup; clean saves/discards clear the snapshot. Tests: `restore.rs` recovery round-trip,
  no-state-touch, corrupt and idempotent clear; `main` `settle_action` unit test; full workspace, clippy,
  fmt and guide gates green. Guide pages 02, 03, 12, 13, 17 and 20 plus the help card describe the behaviour;
  `check.sh` pins the new facts and guards old exit-save wording.
  - Ruling: prompts use `rfd::MessageDialog` in `main` (same boundary as file dialogs), so no live egui
    panel test drives them; the pure decision helper and recovery file semantics cover the non-dialog logic.
  - Ruling: no save-format change (`SAVE_VERSION` stays 36); `AUTOSAVE ON` keeps the existing debounce and
    silent exit save, while `AUTOSAVE OFF` never writes `state.json` or songs on its own.
- Branch review findings addressed:
  - A refused newer `state.json` now still writes the crash-recovery snapshot from the debounce and on exit
    (only `self.save()` is blocked); `timed_action` extracts and tests that decision.
  - `save()` now reports complete success including an open song's write, and `confirm_replace` aborts a
    replacement when the save fails instead of clearing dirty/recovery; recovery-clear failures on interactive
    paths report through `PanelState::notice` rather than stderr.
  - Recovery tests now also cover sanitize/upgrade parity; the prompt/exit wiring itself remains untested by
    design because `TakkaApp` owns the audio stream/MIDI ports and `rfd` dialogs block, while the pure
    `settle_action`/`timed_action` decisions and recovery file paths are tested.
  - Full gates re-run green after these fixes.
