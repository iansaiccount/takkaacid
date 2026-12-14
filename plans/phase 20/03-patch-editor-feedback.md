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
- **Task 5 (review): complete.** Fresh read-only reviewer subagent over the branch diff against `main` (no shell/diff
  access; reviewed head files vs plans and AGENTS.md): no Critical, 3 Important, 5 Minor.
  - **Important #1 fixed:** preview start/release moved out of the shared `EditAnswer` slot: `edit_card` calls
    `state.play_preview` / `state.release_preview` directly after the card borrow, so a same-frame TIME commit cannot
    drop a release or leave a note stuck. `EditAnswer::PreviewNote`/`PreviewRelease` removed. TIME handling now commits
    before later controls read `display`, no longer clears `trim_editing` on handle selection, updates `display` so a
    trim-key click chains after the commit, and stores any earlier clicked card answer in `EditState.deferred` for the
    next frame (Trim then Save/etc). Tests: `typing_time_then_clicking_a_trim_key_applies_both`,
    `typing_time_then_clicking_save_commits_and_saves`, `typing_time_then_holding_preview_does_not_leave_the_note_stuck`,
    `clicking_a_handle_key_keeps_the_typed_time` RED→GREEN.
  - **Important #2 fixed:** `PanelState::put_cards_away` now closes cards through `dismiss_cards()` and sets
    `Request::CancelPatch` when an open edit card was closed; `open_edit_card` calls `dismiss_cards()` directly so it
    does not cancel the new draft. Test `keyboard_card_doors_cancel_an_open_edit_draft` (F1/F2/F3) RED→GREEN.
  - **Important #3 fixed:** `EditState.trim_baseline` records the displayed TIME text on focus; leaving it unchanged
    commits nothing, so visiting TIME after a drag/SNAP does not move the handle or dirty the draft. Test
    `visiting_time_without_editing_does_not_trim_or_dirty` RED→GREEN.
  - **Minor #5/#6 (player-facing) fixed:** page 26 now says no text field (including TIME) blocks the keyboard audition,
    and page 26/20 plus the `SamplerRename` tip say clicking elsewhere in the card folds the rename (outside click discards).
  - **Final: minor (deferred):** stale layout/state comments in `sampler_panel.rs` (readout wording, measured wave height,
    EditState summary, preview/time state); two near-duplicate `main.rs` comments and the draft-skip comment placement;
    missing pins for `Handle::tip()` and TIME clamp/restore, plus earlier preview gaps (second PREVIEW inside hold,
    RENAME-field focus gate).
  - **Final review rulings (Declined-to-judge lines, each ruled to stand):** typed TIME past a sibling edge keeps
    `Region::clamped`'s swap/collapse rule used by drag and steppers — cost: a cross-over edit moves the sibling edge;
    `TIME` display precision stays 3 decimals, with the baseline skip so an untouched visit commits nothing and more
    digits may be typed for exact samples — cost: the 3-decimal readout cannot itself address sub-ms samples; opening the
    card re-seeds the six launch tone knobs and marks the session dirty — approved in the design; `service_kits` skipping
    `fill_if_silent` for the draft device and rate-change `republish_samplers` losing the draft preview — recorded
    rulings; holding Enter and PREVIEW together shares one preview state, so releasing either stops the note — cost: the
    other still-held source does not resume; the one-frame gap after Enter before `note_focus` re-requests focus —
    cost: a character typed in that exact frame can be dropped; a window losing focus while Enter is held releases via
    egui's clearing of `key_down` — cost if wrong: note holds until card close; inert sustain keys on a one-shot region
    look like active keys — tooltip says turn `LOOP` on first; Ctrl+1..4 cancels via `switched_device` — no action;
    TIME commit on an outside click is discarded with the draft — harmless; duplicate test helpers and one-shot
    click-cycling remains — no churn.
  - New full-branch gates after fixes: `cargo test --workspace` exit 0, `cargo clippy --workspace --all-targets -- -D
    warnings` exit 0, `cargo fmt --check` exit 0, `./docs/guide/check.sh` → `guide: ok`.
