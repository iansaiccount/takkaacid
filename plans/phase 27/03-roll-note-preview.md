# Phase 27 — preview a note from the piano roll's pitch labels

## What is wanted

While choosing the best `ALGO` for an FM factory voice, or editing a PolySampler roll, clicking a pitch label in the
roll's gutter should sound that note without editing the pattern. Hold the pointer down on a label to hear it (like a
keyboard key), move to another label to hear that one, and release to let it go.

## Design

- In `ui::roll::draw`, make the gutter (`r.gutter`) a clickable/held interaction surface. While the pointer is held over
  a gutter row, preview that row's MIDI note through the selected device's existing `SharedState::notes` path; release
  when the pointer leaves/comes up. The gutter is separate from the grid, so this never adds/moves/deletes a note.
- Add `PanelState::roll_preview: Option<u8>` to remember the currently held gutter pitch and extend
  `play_preview_midi`/`release_preview`/`tick_preview` so the roll preview lives while held and is released when the roll
  closes, another preview starts, or the pointer lifts. Keep the edit card's typed-note preview working as before.
- Pointing cursor over the gutter; dim/active styling is unchanged (the existing row shading stays).
- Update the roll guide page and reference row.

## Tests

- `tests/poly_sampler_live.rs`: press-and-hold a gutter label plays its MIDI note and release stops it, without changing
  the pattern; moving between labels changes the held note; releasing/leaving the gutter clears the preview.
- `tests/fm_live.rs`: the same preview works on the FM roll.
- Existing roll/step/edit tests stay green.

## Progress

- **Complete.** Added `PanelState::roll_preview` and `play_preview_midi`; the roll gutter is an interaction surface:
  holding a pitch label previews that row's MIDI note through `SharedState::notes`, moving changes it, and leaving or
  releasing clears it. The grid and pattern are untouched; the roll close path releases via `tick_preview`. Tests added to
  `poly_sampler_live` and `fm_live`; guide pages 20/27/28 and `check.sh` pin updated. All gates green; branch
  `fm-saved-algo-and-worksheet`, not pushed.
- **Review fix:** `poly_sampler_live` now also pins leaving the gutter while held and closing the roll mid-preview;
  `roll::row_at` is the single row-from-y helper shared by `hit` and the gutter preview.
