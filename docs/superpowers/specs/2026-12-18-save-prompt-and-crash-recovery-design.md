# Save prompt and crash recovery — design

Date: 2026-12-18

## Intent

`AUTOSAVE` is opt-in and off by default. When it is off, the app must not automatically
overwrite `state.json` or the open `songs/<name>.json` while working, on exit, or before a
New/demo/load action. Instead, an unsaved dirty session keeps a separate crash-recovery
snapshot; a clean exit prompts whether to save or discard, while a crash leaves the snapshot
for the next launch to offer **RECOVER** or **DISCARD**.

## Behaviour

- **`AUTOSAVE ON`** (explicit opt-in): the existing two-second debounce writes `state.json`
  and the open song; a dirty session is saved on exit without prompting.
- **`AUTOSAVE OFF`** (default):
  - No automatic writes to `state.json` or `songs/<name>.json` while editing, on exit, or
    before New / Load Demo / Load Song / Load Rack / Load Bank. Only `SAVE` and `SAVE COPY`
    write those files.
  - While dirty, a separate `<data>/recovery.json` snapshot is written on the same debounce
    and removed after any successful complete save or a clean discard.
  - Closing with unsaved changes shows a Yes/No prompt: **Yes** saves the session and open
    song; **No** discards the changes and removes the recovery snapshot.
  - New / demo / load actions with unsaved changes show a Yes/No/Cancel prompt: **Yes**
    saves then proceeds, **No** discards then proceeds, **Cancel** aborts the action.
- **Startup recovery**: if `recovery.json` exists (the previous run did not exit cleanly),
  prompt **Recover unsaved work?** before opening the window. Yes loads the snapshot as the
  session with `dirty = true` (it never writes the saved song until `SAVE`); No deletes the
  snapshot and opens the normal saved state. An unreadable snapshot is reported on stderr
  and cleared.
- The recovery file is the same `SavedState` JSON, written atomically; no save fields or
  `SAVE_VERSION` change.

## Non-goals

- No change to in-place `AUTOSAVE ON` debounce or save contents.
- No new dialog card on the panel; quit/recovery/switch prompts are native dialogs in `main`
  (rfd, like the existing file dialogs).
