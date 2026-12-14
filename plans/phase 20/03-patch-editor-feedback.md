# Patch editor feedback — click safety, explicit sustain editing, and held preview

## What is wrong today

- **Clicking inside the edit card closes it.** The card's `modal::shield` covers the whole window and is the only click
  target wherever the card has no interactive widget — the title text, the zone window background, the wave background
  and the readout row all fall through to it, so `shield.clicked()` closes and discards the draft.
- **Sustain handles are hard to select.** The two sustain handles can sit on top of the region's start and end (a fresh
  loop is `start..end`), and selecting one is only a click-cycling guess or a drag. There is also no way to type an exact
  time for any handle.
- **The NOTE field is too wide.** `note_field` stretches from the `NOTE` caption to the right-hand `PREVIEW` key, so a
  two-character note gets a full-width box.
- **Enter in NOTE loses focus, and preview is a fixed-length mouse-up.** `PREVIEW` fires on `clicked()` (mouse-up) and
  the note timers out after 600 ms, so holding the key or mouse does not hold the note; Enter in the NOTE field surrenders
  focus and a second preview needs another click.

## The design

### Clicking the card

- After `modal::shield` and before any control, register a click-only card-surface interaction over `layout.area`
  (`egui::Sense::click()`). Later card controls still win their own clicks; a click on a non-control part of the card is
  absorbed there; only a click on the shield **outside** the card dismisses. `CANCEL`, `CLOSE`, Escape and the guard
  mismatch keep their `CancelPatch` path; outside click still asks `CancelPatch`.
- Probe: click the title text and the wave background inside the card — the card stays up and no request is emitted; click
  outside (4,4) — the card closes and asks `CancelPatch`.

### Explicit handle selection and typed trim values

- Add `Handle::label()` and `Handle::tip()` (catalogued, full `match`es, new tips with distinct ASCII titles): `START`,
  `END`, `SUS START`, `SUS END`. The passive readout row below the wave becomes a control row:
  - four handle-selection keys in `Handle::ALL` order, the selected handle lit; sustain keys are inert while the region is
    one-shot (`LOOP` turns the sustain loop on);
  - a `TIME` field to the right showing the selected handle's current time in seconds (`0.400`), editable. While the field
    is focused its text is the player's; Enter or losing focus parses finite non-negative seconds, moves the stored
    selected handle to `seconds * rate` (clamped through `Region::clamped`), and emits one `EditAnswer::Trim` when the
    region changed. Invalid text is a notice `that is not a time in seconds` and restores the selected handle's time.
- `EditState` holds the time field text and editing target (`trim_time`, `trim_editing`, `trim_handle`); `EditLayout`
  exposes `handle_key(handle)`, `handle_key_rects()` and `time_field`. The row stays the same height, so the wave keeps its
  158 design px at 0.65×.

### NOTE field and held preview

- `NOTE_FIELD` is a fixed 140 design px, and `PREVIEW` sits immediately to its right; the rest of the row is empty.
- Enter in the NOTE field keeps focus (`EditState.note_focus` re-requests it next frame), and previews while the key is
  held: Enter down starts the note, Enter release stops it. `PREVIEW` previews while the pointer is held down on it
  (`Response::is_pointer_button_down_on`) and releases on pointer-up; edge-based so a held control sends one start and one
  release.
- `EditAnswer` gains `PreviewRelease`; `PanelState::preview_note` is `Option<(u8, usize)>` with no deadline or 600 ms
  timer. `play_preview` starts only when the pitch/device is not already held, releases any previous preview first;
  `release_preview` releases on the starting device or queues the release for `main` across a device switch; `tick_preview`
  only releases when the card closes. The published draft remains the note source.

## Tests that make it safe

- `plans/phase 20/03` in `tests/sampler_live.rs`:
  - `clicking_inside_the_edit_card_does_not_close_it` (title/wave clicks stay open; outside click still closes with
    `CancelPatch`);
  - `handle_keys_select_the_sustain_loop_and_typed_time_moves_it` (selecting `SUS START` sets the handle; typed `0.700`
    + Enter asks one `TrimZone` moving only sustain start; invalid text notices and asks nothing);
  - `previewing_a_typed_note_holds_while_preview_or_enter_is_held` (pointer-down holds until pointer-up; Enter-down holds
    until Enter-up; the NOTE field keeps focus after Enter so typing continues; invalid text notices and plays nothing;
    closing the card releases a held note);
  - existing `keyboard_keys_preview_while_the_edit_card_is_open` stays green;
  - `a_preview_is_released_on_the_device_it_started_on_after_a_device_switch` updated for press-hold rather than click;
  - `the_edit_card_fits_the_smallest_window` leaves: handle keys + time field replace `readout`, there is no overlap, wave
    stays >= 120 design px, NOTE field is <= 160 design px.
- `tests/tips.rs`/`ui::tips` catalogue checks stay green with the four handle tips (distinct ASCII titles).
- `./docs/guide/check.sh` plus the workspace gates.

## Tasks

1. **Click inside the card does not dismiss** — card-surface blocker after shield; test above.
2. **Handle keys, tips and typed time field** — `Handle::label/tip`, layout row replacement, trim editing and notice;
   tests above; fit test updated.
3. **Compact NOTE row, focus retention and held preview** — `NOTE_FIELD` layout, `EditState` focus/hold flags,
   `PreviewRelease`, deadline-free preview; update preview/device-switch tests.
4. **Book, ear checks and picture** — page 26/20 prose for click/trim/preview changes, EAR_TESTING check, check.sh pins,
   retake `sampler-edit.png` with a fresh data dir and verified display/window geometry, update `img/README.md`.
5. **Review** — fresh read-only subagent over the branch diff; fix Critical/Important with RED→GREEN tests, ledger rulings.

## Non-goals

- No new filter/audio work; no change to the 303 side, other cards' click model, or the save-file format.
- No multi-select trim or free-form text for sustain times other than seconds; no new drag gesture.
- `DELETE PATCH` stays immediate; the draft model and `SAVE`/`CANCEL` rules are unchanged.

## Progress

- **Task 1: complete.** A click-only card-surface interaction over `layout.area` after the shield absorbs clicks on
  non-control parts of the card; outside clicks still close with `CancelPatch`. Test:
  `clicking_inside_the_edit_card_does_not_close_it` (title/wave clicks leave the card up, outside closes).
- **Task 2: complete.** `Handle::label`/`tip`, four handle keys `START`/`END`/`SUS START`/`SUS END`, the `TIME` seconds
  field replacing the passive readout, and four new tips. `EditLayout` exposes `handle_key`/`handle_key_rects` and
  `time_field`; `EditState` holds `trim_time`/`trim_editing`/`trim_handle`; invalid text notices and asks nothing.
  Tests: `handle_keys_select_the_sustain_loop_and_typed_time_moves_it`, fit test updated (wave 158.0 design px, handle
  keys + time field as leaves, no overlap).
- **Task 3: complete.** `NOTE_FIELD` is 140 design px with `PREVIEW` beside it; Enter keeps focus (`note_focus`), and
  preview is held while `PREVIEW` is pointer-down or Enter is down, released on release (`PreviewRelease`), with no 600 ms
  timer. `PanelState::preview_note` is `Option<(u8, usize)>`; `play_preview` is idempotent per pitch/device and
  `tick_preview` releases only on card close. Tests: `previewing_a_typed_note_holds_while_preview_or_enter_is_held`
  (pointer hold/release, Enter hold/release, focus retention via typing `4`, close release, invalid notice),
  device-switch test updated, fit test asserts compact NOTE width; sampler_live 51 passed.
- **Task 4: complete.** Page 26/20 describe click-safe card, explicit handle keys + `TIME`, held preview/Enter focus;
  `EAR_TESTING.md` check 20 updated and check 22 added; `check.sh` pins `SUS START`/`SUS END`/`TIME`; `sampler-edit.png`
  retaken (fresh `/tmp/takka-guide-20c`, `Xvfb :106` verified `2000 1400` / `1960x1340`, pointer parked, grab read back)
  and its `img/README.md` row updated; `sampler-card.png` unchanged. `./docs/guide/check.sh` → `guide: ok`; workspace gates
  green.
- **Task 5: pending** — fresh read-only review of the branch diff against `main`, then rulings/fixes and ask the player.
