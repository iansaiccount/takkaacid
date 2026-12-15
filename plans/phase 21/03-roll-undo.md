# Roll undo — Ctrl+Z for the current roll session

## What is wrong today

The roll edits the live pattern directly with no way back: a mis-dragged note, a deleted note or a wrong step entry is
gone at once. Double-click to delete a note already works in the roll and is covered by
`double_click_deletes_and_clears_selection`; it stays as it is. The missing thing is undo for edits made while the roll
is open, and the players' boundary is **closing the roll**: the history starts empty when the roll opens and is cleared
when the roll closes.

## Design

- **Per-session history on `PanelState`.**
  - `pub roll_undo: Vec<Pattern>` — oldest first, **no cap** for the session; each entry is the whole `Pattern` before one
    completed edit (a `Pattern` is `Copy`). Not in `PanelEdit`, not saved.
  - `pub roll_drag_before: Option<Pattern>` — the snapshot captured when a move/resize drag starts, so a drag is one undo
    entry rather than one per frame; committed on release only if the pattern actually changed.
- **One writer for undo.** `ui::roll::undo(panel, shared) -> bool` pops the last snapshot, publishes it through
  `SharedState::set_pattern`, refreshes `panel.pattern`, keeps `roll_selected` only while that slot still holds a note,
  clamps `selected` into the restored bar, sets `dirty` and disarms `CLEAR`. `ui::roll::remember_edit(panel, before, shared)`
  pushes `before` only when it differs from the published pattern; to be called after a successful mutation.
- **Which edits record:** click-add, double-click delete, Shift+click accent, arrow/Enter/Delete through `apply_key`, MIDI and
  computer-key step entry through `place_step_note`, and move/resize drags (one entry per drag). While the roll is open,
  `GRID` and clipboard paste also record because they change the same pattern; paste also leaves the bank in step with the
  undone pattern after Ctrl+Z.
- **Ctrl+Z:** claimed by `dispatch::is_panel_key` only on a `PolySampler` with `roll` open (`ctrl` + `Key::Z`), so plain Z
  remains the keyboard octave key and Ctrl+Z elsewhere is untouched. `dispatch::handle` refuses it behind a card (the
  existing face-key rule), answers with the top snapshot and `Handled::Selection`; an empty stack is a no-op.
- **Session boundary:** opening the roll starts empty; closing it (the `ROLL` key, opening `MIX`, `Tab`/face swap, device,
  pattern or song change) clears `roll_undo` and `roll_drag_before`. Saving with the roll still open does **not** clear the
  history — closing the roll is the acceptance. `pattern_swap::follow` and the panel's edit-slot load clear the session so a
  stale device/pattern can never undo into the new one.
- **Book and help:** page 27 gets the undo rule and gesture/keyboard row; page 20 gains `Ctrl+Z` in the keyboard table and
  the roll face words; page 21 says a paste while the roll is open is undoable until the roll closes; help card gains
  `Ctrl+Z: undo the last roll edit while ROLL is open` and `help-card.png` is retaken (`img/README.md` updated);
  `check.sh` pins `Ctrl+Z` and the close-clears-history rule.

## Tests that make it safe

- `tests/poly_sampler_live.rs`:
  - `ctrl_z_undoes_roll_edits_in_order_and_stops_at_the_start` — add notes, delete one (double-click), accent another,
    Ctrl+Z walks back each state; another Ctrl+Z on the empty stack changes nothing.
  - `a_roll_drag_is_one_undo_entry` — move and resize drags each restore to the pre-drag note in one Ctrl+Z.
  - `step_entry_is_one_undo_entry` — MIDI and computer-key step entry each undo in one press.
  - `arrow_keys_toggle_and_delete_are_undoable` — arrow transpose, Enter add/delete, Delete remove each undo.
  - `grid_and_paste_while_the_roll_is_open_are_undoable` — GRID narrows/widens and paste; Ctrl+Z restores the previous
    pattern and `shared.pattern()`; the bank follows an undone paste.
  - `closing_the_roll_clears_its_undo_history` — ROLL off, MIX, and a device/pattern switch leave the next roll session with
    an empty stack; a save request with the roll still open does not clear it.
  - `a_rejected_roll_key_is_not_undoable` — a card refusal / no-op edit adds no history; undo keeps `roll_selected` only
    while its slot has a note and clamps `selected` after a GRID undo.
- `tests/poly_sampler_live.rs`: `ctrl_z_is_claimed_only_on_a_poly_sampler_roll`; `ui::roll` unit test:
  `remember_edit_skips_no_ops`.
- Existing `double_click_deletes_and_clears_selection` stays green; `help_live`/help line-length tests stay green with the
  new line.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Tasks

1. **Undo stack, roll edit recording and Ctrl+Z dispatch** — `PanelState` fields, `roll::{undo, remember_edit}`, capture
   before/after every roll edit, drag grouping, Ctrl+Z claim + dispatch, selection/bar validation, clear on roll close and
   device/pattern change; tests above for edits, drags, step entry, keyboard, close and rejection.
2. **GRID and paste inside the roll session** — record `row_transport::draw` grid changes while roll open and
   `dispatch::clipboard` paste on a roll face; bank sync after undo; tests for both and a clean pattern-switch clear.
3. **Book, help card and picture** — page 27/20/21 and `check.sh` pins; help card line, retake `help-card.png` on a verified
   2000×1400 display (window 1960×1340, fresh data dir, pointer parked, uncropped) and update `img/README.md`; run
   `./docs/guide/check.sh`.
4. **Round review** — fresh read-only subagent over the round's diff against `8ab143c`; apply findings with tests, record
   every finding/ruling in `## Progress`, re-run gates, commit.

## Non-goals

- No redo, no undo history for other faces/cards/clips, no cross-session or saved undo, no change to the save format.
- No change to double-click delete (already in the roll), and no new visible control/button.
- No history cap beyond the session (the player asked for infinite undo within it).

## Progress

- **Plan written**.
- **Task 1 complete** — `PanelState::{roll_undo, roll_drag_before}` and `end_roll_session`, `roll::{undo, remember_edit}`;
  click-add, double-click delete, Shift+click accent, arrow/Enter/Delete, MIDI and computer-key step entry record one entry
  per edit, move/resize drags record one entry on release; Ctrl+Z claimed only on a PolySampler roll and refused behind a
  card; history clears on ROLL off, MIX, device switch, pattern change and face swap, while a save request with the roll
  open leaves it. Tests: 7 new `poly_sampler_live` tests (undo chain, drag grouping, step entry, arrow/Enter/Delete,
  rejected/no-op, Ctrl+Z claim, closing clears) + `remember_edit_skips_no_ops`; workspace test/clippy/fmt green. Ruling:
  the session starts at the pattern the roll opened on, so undoing past the opening pattern is a no-op — cost if wrong:
  an edit made before opening the roll cannot be undone from inside it.
- **Task 2 complete** — `row_transport::draw` records a `GRID` change while the roll face is up, and `dispatch::clipboard`
  records a paste on the roll face; `dispatch::handle` writes the restored pattern back into the current bank slot after a
  successful undo so a pasted pattern cannot leave the bank disagreeing with the panel. Test
  `grid_and_paste_while_the_roll_is_open_are_undoable` (GRID undo restores the 16-step bar and clamps `selected`, paste
  undo restores the pattern and the bank); workspace test/clippy/fmt green. Ruling: the bank is synced on every Ctrl+Z
  (not only after a paste) because the bank's current slot is the saved copy of the panel pattern — cost if wrong: none,
  the bank copy matches what the panel shows.
- **Task 3 complete** — page 27 has the undo gestures/rule and the exact close-clears sentence; page 20 adds `Ctrl+Z` to the
  roll and computer-keyboard tables and the PolySampler face; page 21 scopes "no undo" to outside the roll and documents
  paste-undo until close; `check.sh` pins `Ctrl+Z` and the close-clears sentence; help card gains
  `Ctrl+Z: undo the last roll edit while ROLL is open` and the top-strip/settings `NOTES` line is merged to keep the card
  inside its 0.65× height. `help-card.png` retaken on `Xvfb :97` (`2000 1400`, window `1960x1340`, fresh
  `/tmp/takka-guide-21-undo`, focused F1, pointer parked, uncropped), `img/README.md` session and row updated. `help_live`/
  `ui::help` tests, `./docs/guide/check.sh`, workspace test/clippy/fmt green. Ruling: the help card's two NOTES lines about
  the top strip and settings became one 62-character line so the new `Ctrl+Z` line fits at 0.65× — cost if wrong: the card
  says `F2: tooltips, autosave, eco, MIDI in/out` rather than spelling out the settings card / sound out wording separately.
- **Task 4 (round review) complete** — fresh read-only reviewer over `/tmp/roll-undo-review.diff` (1,150 lines, base
  `8ab143c`, head `875815c`), the plan and AGENTS.md: **no blockers**; double-click delete confirmed unchanged and covered;
  scope/ordering/drag grouping/Ctrl+Z claim/session clearing/docs/help fit all verified. Nits settled:
  1. **Fixed** — `PanelState::end_roll_session` now also clears `roll_drag` so a drag held across a face swap cannot resume
     unrecorded; new test `end_roll_session_abandons_an_in_progress_drag` RED→GREEN, and the closing test pins it too.
     Cost if wrong: closing the roll while holding a note abandons the gesture, which is what closing accepts.
  2. **Ruling** — `Ctrl+Shift+Z` is treated as undo too: redo is a non-goal and leaving the chord unclaimed would let it
     reach the keyboard's plain-Z octave key; cost if wrong: a player expecting redo gets one more undo.
  3. **Ruling** — Ctrl+Z on an empty history stays silent (the plan's existing ruling): it is a no-op; cost if wrong: no
     feedback when there is nothing to undo.
  4. **Fixed** — the plan's test-location wording now places `ctrl_z_is_claimed_only_on_a_poly_sampler_roll` in
     `tests/poly_sampler_live.rs` and `remember_edit_skips_no_ops` in `ui::roll` tests.
  Final gates after the fix: workspace test/clippy/fmt green, `./docs/guide/check.sh` → `guide: ok`.
