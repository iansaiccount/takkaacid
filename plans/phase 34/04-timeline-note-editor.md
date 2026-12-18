# 34.04 — Timeline editing and note editing for every track

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "The timeline face and note editing", "Tests that make it safe").

## What is wrong today

- 34.01 placed/moved/repeated/deleted linked clips only. There is no split, duplicate, make-unique or
  capture-to-bank, and no arrangement edit undo stack (only the per-roll undo).
- Editing notes is one bar wide and always edits the device's current bank pattern through whichever
  face is up: there is no way to open a timeline bar's clip (a linked bank pattern or an owned
  arrangement clip) in the machine's editor or navigate bars inside a placement.
- `timeline::apply` edits the arrangement directly with no history, and `Ctrl+Z` belongs to the roll or
  the face's own editor.

## Design

### Clip operations and history — `src/arrangement.rs`, `src/song_edit.rs`

- Arrangement ops added beside 34.01's basic ones (all sanitise; refusals change nothing):
  - `pub fn split_placement(&mut self, device: usize, bar: u32) -> bool` — a placement spanning `bar`
    (`start < bar < end`) becomes two placements sharing its `ClipRef`, with `bars` split at `bar`.
  - `pub fn duplicate_placement(&mut self, device: usize, index: usize) -> Option<u32>` — copies the
    placement with the same `ClipRef` and `bars` at the first free bar at or after its end (refuses with
    `None` when that space is occupied); returns the new `start_bar`.
  - `pub fn clip_ref_at(&self, device: usize, bar: u32) -> Option<ClipRef>` and
    `pub fn owned_pattern(&self, device: usize, id: ClipId) -> Option<&Pattern>` — the selected bar's
    clip source and owned pattern lookup; callers resolve `ClipRef::Bank(id)` against the device's live
    `state.pattern()` when that slot is current, else `bank.get`.
  - `MAKE UNIQUE` reuses 34.03's `owned_bar` with a freshly resolved seed: an already unique owned
    1-bar bar is a no-op; a linked or repeated owned bar is isolated and receives a new owned id.
- `src/song_edit.rs`:
  - `pub struct EditSnapshot { pub arrangement: Arrangement, pub banks: Vec<record::BankSnapshot> }`
    where `banks` captures each device's authoritative current pattern (the live `state.pattern()` for
    the bank-current slot, or the bank's stashed pattern for an actively edited owned-clip device).
  - `pub struct SongEdit { undo: Vec<EditSnapshot>, session: Option<BarEdit> }` (limit 32, oldest
    dropped):
    - `pub fn new() -> Self`
    - `pub fn remember(&mut self, rack: &Rack)` — push a pre-edit snapshot (used by main before manual
      timeline requests that are not clip ops, e.g. automation edits in 34.05).
    - `pub fn apply_clip(&mut self, rack: &mut Rack, panel: &mut PanelState, request: &timeline::Request) -> bool`
      — handles `Place`, `Move`, `Resize`, `Delete`, `Split`, `Duplicate`, `MakeUnique`,
      `CapturePattern`; remembers a snapshot before a successful edit, applies it through the
      arrangement/Rack helpers, publishes/refreshes the panel mirror, marks dirty and marks the compiled
      song stale. A refusal leaves history and state unchanged.
    - `pub fn undo(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool` — pops the last snapshot,
      restores the arrangement and every bank snapshot (publishing patterns to `SharedState` and
      `panel.pattern` when current/selected), refreshes mirrors and compiled song; returns false with
      `NOTHING TO UNDO` notice when empty.
    - Bar edit: `pub fn open_bar(&mut self, rack: &mut Rack, panel: &mut PanelState, device: usize, bar: u32) -> bool`,
      `pub fn close(&mut self, rack: &mut Rack, panel: &mut PanelState)`,
      `pub fn navigate(&mut self, rack: &mut Rack, panel: &mut PanelState, delta: i8) -> bool`,
      `pub fn sync(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool`,
      `pub fn active(&self) -> Option<&BarEdit>`, `pub fn bar(&self) -> Option<(usize, u32)>`.
  - `BarEdit { pub device: usize, pub bar: u32, pub source: EditSource, previous_device: usize, previous_bank_slot: usize, previous_roll: bool, previous_timeline: bool, last_pattern: Arc<Pattern> }`,
    `pub enum EditSource { Bank(PatternId), Owned(ClipId) }`.
  - **Opening a bar**:
    - `Bank(id)`: ensure the device's bank slot is selected and the live pattern is that slot's
      pattern — if `bank.current() != index`, call `shortcuts::select_pattern` (the one stash-current
      path) to switch; select the device in the rack.
    - `Owned(id)`: stash the device's current bank pattern into its bank slot
      (`bank.replace(bank.current(), *state.pattern())`), then set `SharedState::pattern` to
      `Arc::new(owned.pattern)`. The bank's current slot remains selected so a move back to the bank
      face is clean.
    - Record `previous_device`, `previous_bank_slot`, `previous_roll`, `previous_timeline`; set the
      panel so the machine's existing editor is in front: `panel.timeline = false`, `panel.mixer =
      false`, `panel.roll = kind.has_roll()` (ending a stale roll session/clear state for the switch),
      refresh `panel.pattern` from `SharedState`, clamp `panel.selected` into the bar, and ensure the
      selected device's edit slot is loaded. The machine's normal editor (step row, drum grid or roll)
      is what draws and edits — no second note editor.
  - **Sync**: once a frame while a session is open, compare `SharedState::pattern()` against
    `BarEdit.last_pattern` by `Arc::ptr_eq`: on change (a note/step edit from the editor), push an
    undo snapshot that holds the pre-change pattern for the edited device (for linked: `last_pattern`
    as the bank current pattern; for owned: arrangement with the old owned pattern), then for `Owned`
    write the new pattern back into its `OwnedClip` in `rack.arrangement_mut()`; for linked the live
    shared pattern is the bank current slot's edit surface and is stashed to the bank on close. Mark
    dirty; refresh `last_pattern` and the timeline mirror.
  - **Closing**: `sync` first; for linked stash the live pattern into the bank's current slot; restore
    the previous device and bank slot (`select_pattern`/publish) so the face returns where it was; set
    `panel.timeline = true`, `panel.mixer = false`, `panel.roll = false`; clear the session. Owned
    edits are already in the arrangement; the shared pattern returns to the bank slot's pattern.
  - **Navigating**: `navigate(delta)` closes/opens the bar at `bar ± 1` on the same device when a
    placement covers it (clamping at the ends; returns false when no placement), keeping the undo stack.
- `CAPTURE PATTERN` writes the selected bar's clip pattern into the device's **currently selected bank
  slot** (`bank.current()`), replacing it, with an undo snapshot, updating the shared pattern when that
  slot is current, marking dirty and refreshing the panel; the notice names the bar and slot (`captured
  bar 2 into B3`). The destination is chosen by the existing bank/pattern selection controls.

### Face operations and keys — `src/ui/timeline.rs`, `src/ui/dispatch.rs`

- Extend `timeline::Request` with `UndoEdit`, `OpenBar { device, bar }`, `CloseBar`, `NavigateBar(i8)`,
  `Split { device, bar }`, `Duplicate { device, index }`, `MakeUnique { device, bar }`,
  `CapturePattern { device, bar }`. `main` routes clip/bar requests to `SongEdit::apply_clip`/methods,
  `timeline::apply` for seek/source/loop, `UndoEdit` to `SongEdit::undo`, and notifies
  `record::Controller::note_manual_edit` on any successful manual edit.
- Timeline face:
  - Double-click (or the `EDIT` face key) on a placement opens its bar; while a bar edit is active the
    timeline face is replaced by the machine's editor face with a slim `BAR n` / `BACK` strip/overlay
    (the `BACK`/Escape key closes). Left/Right move to the neighbouring bar of the same device when the
    next bar is inside a placement; pressing `EDIT`/double-clicking another block closes and opens the
    new one.
  - Selected-lane band keys: `SPLIT` (at the selected bar), `DUP` (duplicate selected placement),
    `MAKE UNIQUE`, `CAPTURE` (to the selected bank slot), `DELETE`; all tips ASCII and geometry-tested.
  - `Ctrl+Z` while the timeline or its bar editor is focused — and `Escape`/`BACK`/`UNDO` face key —
    emits `UndoEdit`; dispatch routes `Ctrl+Z` to the timeline undo while a bar edit session is active
    (the roll's own undo stays for normal roll-face editing). Tooltip/tip `UndoEdit` says it undoes the
    last timeline edit; the record undo stays separate (34.02/34.03).

## Files and interfaces

- Modify `rust/crates/acid-app/src/arrangement.rs` (split/duplicate/make-unique/pattern_at helpers +
  tests); create `rust/crates/acid-app/src/song_edit.rs` (`EditSnapshot`, `SongEdit`, `BarEdit`,
  `EditSource`; declare in `lib.rs`).
- Modify `rust/crates/acid-app/src/ui/timeline.rs` (bar edit strip/keys, new requests, painted
  selection/history state), `src/ui/dispatch.rs` (`DELETE`, `EDIT`, `Ctrl+Z` routing, escape/back while
  bar edit), `src/ui/shortcuts.rs` if a chord is added, `src/ui/tips.rs`, `src/ui/mod.rs` (face draw
  branch when a bar edit session is active), `src/ui/actions.rs` (closing a bar edit on session/device
  changes), `src/main.rs` (own `SongEdit`, call `sync` per frame, route timeline requests, close on
  song/rack/new load).
- Tests: extend `tests/arrangement.rs`, new `tests/song_edit.rs` (clip ops, undo, bar edit open/sync/
  close for each machine kind), extend `tests/timeline_live.rs` (face keys, edit mode, undo routing),
  add `tests/bar_edit_live.rs` if a separate live suite is cleaner.

## Tests

- `arrangement.rs` unit tests:
  - `split_duplicate_and_make_unique_follow_their_bar_rules`: split at interior bar shares ClipRef;
    duplicate lands after the placement and refuses an occupied slot; make-unique on a linked bar clones
    the seed into a fresh owned id, on a repeated owned clip clones only that bar, on an already unique
    owned bar is a no-op; sanitise after each op.
  - `pattern_at_reads_owned_and_bank_slots`.
- `tests/song_edit.rs` (Rack + PanelState + SongEdit):
  - `clip_ops_push_undo_and_undo_restores_exactly`: each of place/move/resize/delete/split/duplicate/
    make-unique/capture pushes one snapshot; undo restores arrangement and affected bank/pattern bytes;
    repeated undo walks back; refusal pushes nothing; `NOTHING TO UNDO` when empty; limit drops oldest.
  - `capture_writes_the_selected_slot_and_updates_the_live_pattern`: capture bar pattern into selected
    slot; bank slot, shared pattern when current, dirty and notice; linked placements referencing that
    slot now play the captured pattern.
  - `open_bar_on_owned_clip_edits_only_that_clip_and_closing_restores_the_bank` (Acid step toggle
    through the shared pattern): sync writes the owned clip; bank pattern, other bars and other
    devices untouched; close restores previous selection/face/pattern; dirty true after edit.
  - `open_bar_on_linked_clip_edits_the_bank_slot_and_all_linked_bars_follow`: editing the bar updates
    the shared/bank pattern; closing stashes it; every linked placement plays the edit; undo restores
    the previous bank pattern and shared pattern.
  - `navigate_walks_bars_inside_a_placement_and_stops_at_gaps`: owned bars across a placement navigate
    with left/right; gap/none returns false; undo stack survives navigation.
  - `bar_edit_works_for_every_device_kind`: Acid/Sampler step edit, Drums hit edit, PolySampler/FM roll
    note add — each via the existing editor path into an owned clip, then undo restores.
  - `a_manual_edit_after_a_record_pass_clears_record_undo`: share the controller check from 34.02:
    SongEdit apply/undo does not restore record undo; main-level helper calls note_manual_edit.
- `tests/timeline_live.rs`:
  - selected block/bar; `SPLIT`/`DUP`/`MAKE UNIQUE`/`CAPTURE`/`DELETE` cells inside the selected-lane
    band, click emits the right request and applies through `SongEdit`; geometry and ASCII labels.
  - double-click / `EDIT` enters the machine editor for Acid, Drums, Sampler, PolySampler and FM (painted
    face changes, roll open for the roll kinds, a `BAR n`/`BACK` overlay present, tips ASCII); `BACK`/
    Escape returns to the timeline face with selection/scroll preserved.
  - `Ctrl+Z` in bar edit emits UndoEdit and restores the note edit; normal roll-face `Ctrl+Z` still uses
    roll undo; timeline `UNDO REC` remains the record stack.
  - session/device/song load closes an open bar edit cleanly (no stale face or shared owned pattern).
- Guide: page 30 timeline editing section (split/duplicate/make unique/capture, bar editor for each
  machine, bar navigation, `Ctrl+Z` vs `UNDO REC`), `21-copy-and-paste.md` if pattern copy/clipboard
  mentions timeline capture, `15-keyboard.md`, `20-reference.md`, `check.sh`, screenshot bar editor
  per `img/README.md`.

## Tasks

1. **Arrangement clip ops.** Add split/duplicate/clip_ref_at/owned_pattern helpers (make unique reuses `owned_bar`) with unit tests.
   Commit.
2. **SongEdit history and clip operations.** Add `song_edit.rs` with `EditSnapshot`, `SongEdit`,
   `apply_clip`, `remember`, `undo` and snapshot/restore helpers; add `tests/song_edit.rs` clip tests.
   Commit.
3. **Bar editor sessions.** Add `open_bar`/`sync`/`close`/`navigate` with linked vs owned semantics and
   face state switching; add kind-by-kind tests. Commit.
4. **Timeline face keys and undo routing.** Add new requests, face controls, `BAR`/`BACK` overlay,
   dispatch keys (`EDIT`, `DELETE`, `Ctrl+Z`, Escape), tips, main wiring and closing on loads; add live
   tests. Commit.
5. **Guide and gates.** Update guide page 30/21/15/20, `check.sh`, image README/screenshot; run gates
   and record Progress. Commit.

## Non-goals

- No second note editor or multi-bar piano-roll; edits happen in the machine's existing editor on the
  selected bar, moving bar to bar.
- No drag-select of multiple bars, copy/paste between bars beyond the existing pattern clipboard, or
  quantise/strength commands.
- No automation editing (34.05) or clip envelopes (34.06).
- No new saved document fields; `OwnedClip`/`Arrangement` from 34.01 already carry everything.

## Progress

- [x] Task 1: arrangement clip ops — `split_placement`, `duplicate_placement`, `clip_ref_at` beside the
  existing `owned_pattern`/`owned_bar`, with `split_duplicate_and_make_unique_follow_their_bar_rules`
  and `pattern_at_reads_owned_and_bank_slots` in `tests/arrangement.rs` (14 total). Ruling:
  `duplicate_placement` places at the placement's immediate end and refuses an occupied slot rather
  than scanning past it; make-unique remains `owned_bar` with a resolved seed and refuses an already
  unique one-bar owned bar with no history entry.
- [x] Task 2: SongEdit history and clip operations — `src/song_edit.rs` with `EditSnapshot`, `SongEdit`,
  `BarEdit`, `EditSource`; `apply_clip` covers Place/Move/Resize/Delete/Split/Duplicate/MakeUnique/
  CapturePattern; `remember`/`undo`/`restore` snapshot arrangement plus per-device authoritative bank
  patterns; refusals push nothing; limit 32; `NOTHING TO UNDO`. `tests/song_edit.rs` covers the full
  operation set, exact undo, capture/notice/live pattern/linked slot following, and record-undo
  separation (`tests/record.rs::a_manual_edit_after_a_record_pass_clears_record_undo`).
- [x] Task 3: bar editor sessions — `open_bar`/`sync`/`close`/`navigate`/`cancel` implemented for linked
  and owned clips with `PanelEdit` slot switching, `panel.bar_edit` mirror, roll face opening for roll
  kinds, undo while a bar is open, and kind-by-kind edits for Acid/Sampler/Drums/PolySampler/FM in
  `tests/song_edit.rs`.
- [x] Task 4: timeline face keys and undo routing — timeline header `EDIT` cell, band keys `UNDO`,
  `SPLIT`, `DUP`, `MAKE UNIQUE`, `CAPTURE`, `PLACE`, `DELETE`, `BAR nn`/`BACK` overlay, double-click
  clip open, and new tips; dispatch routes `Ctrl+Z`, `Enter`, `Escape`, Left/Right navigation; actions
  closes a bar edit when `SONG` is pressed; main owns `SongEdit`, syncs after pattern drains, routes
  requests, clears record undo on manual edits, and cancels an open bar on song/rack/bank/demo/device
  changes. `tests/bar_edit_live.rs` (7 tests) covers geometry, requests, every machine kind, undo
  routing, double-click, tips and cancel; `tests/timeline_live.rs` 10 still green.
- [x] Task 5: guide and gates — page 30 gained "Editing a clip", keyboard page 15 and reference page 20
  document bar-editor keys and `Ctrl+Z`/`Escape`, and `docs/guide/check.sh` pins the new face words and
  claims. `21-copy-and-paste.md` needed no change (pattern clipboard semantics unchanged). Screenshot
  deferred to the phase docs pass, consistent with 34.01/34.03; page 30 has no image reference.
  Targeted tests green: `arrangement` 14, `record` 15, `song_edit` 7, `bar_edit_live` 7,
  `timeline_live` 10, `record_live` 6, guide check ok. Full workspace gates at phase end.

- Branch review (fresh subagent): fixed `main::drain_timeline` so `Seek`/`SetSource` no longer clear
  the record-undo stack (only edits that remember a `SongEdit` snapshot do).
- Final review mop-up: `timeline::apply` no longer duplicates clip arms (they refuse; production and
  tests use `SongEdit::apply_clip`); dead `open_kind`, `previous_roll`/`previous_timeline`,
  `_transport_request_type`, `auto_drag`, `wrote_recently`, `record_tick_for` and padded `let _`
  code are removed; `SongEdit` open/close device switches go through main's draft/pending/bank-file
  cleanup and `ConfirmRemove` cancels a bar edit; `CapturePattern`/`MakeUnique`/record `owned_bar`
  copy clip envelopes; manually added/moved switch points use Hold; lane selection/ruler clicks and
  selection clamping after delete/undo/mirror are fixed and tested; `mirror` and `SongSync` avoid
  per-frame allocations; tests/song_edit now has 9 tests and timeline_live 14.

