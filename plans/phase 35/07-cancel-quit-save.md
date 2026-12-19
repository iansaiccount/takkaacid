# 35.07 — Cancel on the quit save dialog

## What is wrong today

With `AUTOSAVE` off, closing the window with a dirty session asks **Save changes before closing?** with only
`Yes` and `No`. The prompt runs inside `eframe::App::on_exit`, which eframe calls only once the close has
already been accepted, so there is no way to say "not yet" and return to the song. New/demo/load already
show `YesNoCancel` through `confirm_replace`; closing is the one save prompt without Cancel.

## Design

- `prompt_save_changes` always uses `YesNoCancel`; the `cancellable` parameter goes away. `Some(true)` is
  Yes (save), `Some(false)` is No (discard), `None` is Cancel (stay).
- Move the quit settle out of `on_exit` into `logic`, where the egui context is available: when
  `ctx.input(|i| i.viewport().close_requested())` is true, run the same decision as before (refused file,
  `Settle::Nothing`/`Save`/`Ask`), and on Cancel send `egui::ViewportCommand::CancelClose` so the window stays
  open with the song untouched. On Yes/No set `quit_settled` so the later `on_exit` does not prompt, save or
  clear recovery a second time. `cancel_patch_draft` runs only once a close is accepted, so Cancel keeps an
  open patch draft too. `on_exit` remains as a fallback for an exit that never delivered a close-request frame.
- A pure `close_settle(Option<bool>)` helper names the Cancel-stays behaviour and is unit-tested; the `rfd`
  dialog and the window wiring stay untested by design, as in plan 35.04 (the app owns the audio stream and
  MIDI ports).
- The guide's quit passages (02, 13, 17, 12) say closing with unsaved changes asks Save, Discard or Cancel,
  and Cancel returns to the song; `check.sh` pins that phrase.

## Tests

- `main` unit test: `close_settle(None)` stays, `Some(true)` and `Some(false)` close.
- Existing `settle_action` and recovery tests stay green; full workspace, clippy, fmt and `./docs/guide/check.sh`.

## Tasks

1. Add the Cancel-on-quit behaviour, unit test, guide and `check.sh` updates; run full gates and commit.

## Non-goals

- No change to `New`/demo/load's existing Yes/No/Cancel prompt, autosave, recovery file format or save format.
- No new egui dialog: the prompts stay `rfd::MessageDialog` in `main`.

## Progress

- [x] Task 1: Cancel on the quit save dialog — done. `prompt_save_changes` always uses `YesNoCancel`; `logic` routes `close_requested` through `handle_close_request`/`settle_for_close`, sending `ViewportCommand::CancelClose` on Cancel so the song stays open and untouched (only drafts cancel after Yes/No), with `quit_settled` stopping `on_exit` repeating the settle; unit test `close_settle_keeps_the_song_open_on_cancel_and_closes_on_yes_or_no`; guide pages 02/03/12/13/17 and `check.sh` (`returns to the song` pin, old Yes/No wording guard) updated; full gates green (`/tmp/gates-07.log`, `/tmp/clippy-07.log`, FMT_OK, GUIDE_OK).
- Deferred test by design: the `rfd` dialog and the window-close wiring (`handle_close_request`/`settle_for_close` ordering) are not driven by a live test because `TakkaApp` owns the audio stream and MIDI ports and `rfd` blocks; the `close_settle` unit test pins Cancel-stays / Yes-No-closes, and the full-branch review checked the ordering.
- Full-branch review: updated `docs/guide/src/20-reference.md`'s `AUTOSAVE` row to "save, discard or cancel" and added the `quitting asks to save or discard` guard in `check.sh`; recorded the deferred dialog/wiring test above. Full gates green after fixes.
