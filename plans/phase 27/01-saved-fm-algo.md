# Phase 27 — keep a saved FM ALGO override across load

## What is wrong

`persist::apply_fm` restores `SavedFm { patch, algo }` by setting `want_fm_patch` and `fm_algo`, but `main`'s fill loop
then calls `fm_patches::fill_if_silent_with`. That resolves the named voice and calls `state.set_fm_algo(patch.algorithm)`
when the voice is known, overwriting the saved override. Selecting a voice from the card should still reset `ALGO` to that
voice's stored algorithm; loading a saved session should not.

## Design

- Add a `SharedState` atomic flag (`fm_algo_saved`) with `mark_fm_algo_saved` / `take_fm_algo_saved`.
- `persist::apply_fm` sets the saved algo and marks the flag after setting it.
- `fm_patches::fill_if_silent_with` consumes the flag once (including on early returns) and skips overwriting `ALGO` when it
  was set by a load; a fresh device or a requested voice with no saved marker still gets the patch's stored algorithm.
- No save-file change, no UI change: selecting a patch from the card goes through `Request::SetFmPatch`, which publishes
  both the patch and its stored algorithm explicitly.

## Tests

- Update `persist::an_fm_device_round_trips_kind_patch_and_algo` to assert `fm_algo == 23` after the fill resolves the patch.
- Add a test for a saved default voice (`patch: None`, `algo: 23`) surviving resolution to `FM INIT`.
- Keep `fm_wiring::state_fm_algo_clamps_and_publishes_patches` proving a fresh resolution without a saved marker resets
  `ALGO` to the voice's stored algorithm.

## Progress

- **Complete.** Added `SharedState::fm_algo_saved` (`mark_fm_algo_saved`/`take_fm_algo_saved`), marked by
  `persist::apply_fm` after restoring the saved algo, and consumed once by `fill_if_silent_with`; when marked, resolving the
  saved voice keeps the saved `ALGO` instead of resetting it to the voice's stored algorithm. Fresh devices and explicit
  card selections still take the voice's stored algorithm. Updated the FM round-trip test and added a default-voice saved
  override test. All gates green; branch `fm-saved-algo-and-worksheet`, not pushed.
