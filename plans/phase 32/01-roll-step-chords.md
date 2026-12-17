# 32.01 — Roll step entry: chords wait for release, and a step length

## What is wrong today

- `midi::message::handle` pushes only a NoteOn into `SharedState::waiting`; NoteOff only releases the live key. In
  `draw_panel` every queued note calls `roll::place_step_note` immediately, then `selection::walk` when `STEP` is on: a
  three-note MIDI chord lands as three consecutive steps, and stepping away can happen before the player releases the
  keys.
- The computer keyboard path in `play_computer_keys` calls `roll::place_step_note` on each key press; the note lands at
  the selected column only because the walk happens on release, but each release of a chord key calls
  `selection::walk`, so a chord advances several steps.
- `place_step_note` hard-codes a new note's `length` to `1`; the roll has no control for the number of cells a
  step-entered note should last. A player must resize every note after entry.

## Design

### A pending chord per roll step

Add a transient `roll::StepEntry` to `PanelState` (`pub roll_entry: Option<roll::StepEntry>`; never saved):

```rust
pub struct PendingNote { pub midi: u8, pub velocity: Option<u8> }
pub enum StepSource { Midi(u8), Key(egui::Key) }
pub struct StepEntryNote {
    pub note: PendingNote,
    pub held: bool,
    pub source: StepSource, // which input releases it
}
pub struct StepEntry {
    pub at: usize,                  // the column on the first note
    pub notes: Vec<StepEntryNote>,  // one per pitch, in press order
}
```

- A press in roll step editing (`PolySampler`/`Fm`, roll open, `STEP` on or Shift held, no card) adds or re-arms a note in
  `StepEntry` at `panel.selected` if the entry is empty; otherwise it adds to the captured `at`. MIDI NoteOn carries its
  velocity; computer key press carries `None` and its key for release matching. A repeated key (auto-repeat or duplicate
  NoteOn) updates nothing; the existing gate/repeat guards still apply.
- A release only marks the matching note `held = false`. A missing release (focus lost, card opened, roll closed, device
  changed, pattern/session replaced) cancels the pending entry without writing anything, so a stuck key cannot write a
  note into another pattern or after the face is covered.
- After the frame's computer key events and MIDI events are processed, if `StepEntry` is present and every note in it has
  `held == false`, call `place_step_chord` once. It writes all notes to the captured column, clears the entry, and (if
  `STEP` is on) calls `selection::walk` **once**. With Shift and no `STEP` it writes at the captured column and does not
  walk. When the selected column is scrolled or the grid changes while notes are held, the captured column clamps to the
  current bar on commit; if it is outside the bar, cancel instead of writing a hidden note.
- **Merging and shaping:** for each pending pitch, a note already at `(at, midi)` is updated keeping its existing
  `length` for both sources, updating velocity/accent only for MIDI (`Some`), and keeping velocity/accent for computer
  keys (`None`), matching today's `place_step_note` rule. A new note takes the selected length (below), the MIDI velocity
  and accent, or default velocity/unaccented for the computer keyboard. Other notes already on the column stay untouched.
  Notes are added in press order into the first free slots; if the note table is full the chord stops at the capacity
  and says so in a notice rather than panicking.
- **One undo entry:** `place_step_chord` clones the pattern once, writes all notes into that clone, publishes one
  `Arc<Pattern>`, and calls `roll::remember_edit` once with the pre-chord pattern. `Ctrl+Z` restores the previous
  pattern in one step. `panel.roll_selected` becomes the last written/updated slot, `last_pitch`/`last_octave` follow the
  last note, `panel.pattern` is refreshed, `clear::disarm` runs, and `state.dirty` becomes true.

### MIDI release events reach the panel

`WaitingNote` in `notes.rs` gains `on: bool` and the queue gains a release push:

```rust
pub struct WaitingNote { pub note: u8, pub velocity: u8, pub on: bool }
impl NoteQueue {
    pub fn push(&self, note: u8, velocity: u8) -> bool;        // note-on, on: true
    pub fn push_release(&self, note: u8) -> bool;              // note-off, velocity: 0, on: false
}
```

`midi::message::handle` pushes `push_release(note)` for NoteOff and NoteOn-velocity-0, in addition to releasing
`state.notes`. The panel drains `waiting` in order: `on` events enter `StepEntry` in roll editing; `off` events mark
release there; for Acid/Sampler step entry (unchanged) an `on` places immediately as before and an `off` is ignored; a
queue full drops the new event as today. MIDI chord tests and `step_mode_live` update their helper to send both events.

### The roll `LEN` selector

`PanelState` gains `pub roll_step_length: u8` (default `1`, not saved, reset to 1 on a fresh session). The allowed
values are powers of two up to the bar plus the bar length itself when it is not a power of two:

- `roll::step_length_choices(columns: usize) -> ([u8; 7], usize)` returns the sorted distinct values from
  `[1, 2, 4, 8, 16, 32]` that are `<= columns`, appending `columns` if absent (so `1/16` gives `1,2,4,8,16`; `1/8T` gives
  `1,2,4,8,12`; `1/32` gives `1,2,4,8,16,32`). `roll::clamp_step_length(current, columns) -> u8` lands on an allowed
  value on grid changes; a new note's length is `selected.min(columns.saturating_sub(at)).max(1)` so a bar-end note never
  overruns the pattern.

The roll layout reserves a compact **header row** above the grid (about 28 design px at 1×, part of the roll's existing
area; the 24 pitch rows share the remaining height). The header carries a small `LEN` selector at its right: two
shape-drawn up/down keys and a seven-segment well showing the number (the same display language as `ALGO`/`ZONE`),
using `stepper::stepped` for wrapping and `display::paint_display` for the well. Clicking an arrow steps the choices and
clamps to the pattern; the caption is `LEN`; the tooltip (`Control::RollLength`) explains it applies to the next
step-entered chord and that mouse-added notes stay length one. Geometry helpers `roll::header_rect(area, s)` and
`roll::length_rects(area, s)` are public for tests and the painter, alongside the existing `roll::layout`.

`place_step_note` is replaced by `place_step_chord`; single-note paths (mouse click, `enter`, arrow toggles) keep their
existing length-1 behaviour and use the same chord writer with a one-note slice and length 1.

## Files and interfaces

- Modify `rust/crates/acid-app/src/notes.rs`: `WaitingNote.on`, `push_release`, `pop` carries the flag; update capacity
  tests for both kinds of event.
- Modify `rust/crates/acid-app/src/midi/message.rs` (and its `#[cfg(test)]`): push releases from NoteOff/zero-velocity.
- Modify `rust/crates/acid-app/src/ui/roll.rs`:
  - `StepEntry`, `StepEntryNote`, `PendingNote`, `StepSource`,
    `step_press(panel: &mut PanelState, source: StepSource, midi: u8, velocity: Option<u8>)`,
    `step_release(panel: &mut PanelState, source: StepSource)`, `commit_step_entry(panel, shared)`,
    `cancel_step_entry(panel)`;
  - `place_step_chord(panel, shared, at, notes: &[PendingNote], length: u8) -> Option<usize>`;
  - `step_length_choices`, `clamp_step_length`, `header_rect`, `length_rects`, header drawing;
  - update existing `place_step_note` callers/tests to `place_step_chord`.
- Modify `rust/crates/acid-app/src/ui/mod.rs`: `PanelState { roll_entry: Option<roll::StepEntry>, roll_step_length: u8,
  .. }`; drain `waiting` note events (handle `on`/`off`); process computer key roll presses/releases into the same entry;
  call `commit_step_entry` after both inputs and before drawing; cancel on device edit-slot change, roll close, card
  open, lost focus, device/pattern/grid replacement; route old `place_step_note` paths to one-note `place_step_chord`.
- Modify `rust/crates/acid-app/src/ui/tips.rs`: `Control::RollLength` and its tip; update `Roll` tip wording if needed.
  `ui/mod.rs`'s `step_mode` cancellation and `play_computer_keys` need no new key map beyond release handling.
- Modify `rust/crates/acid-app/tests/poly_sampler_live.rs` and `tests/fm_live.rs` step-entry tests; add
  `rust/crates/acid-app/tests/roll_step_live.rs` (or extend `poly_sampler_live.rs` with the new cases) driving
  `draw_panel`.
- Docs: `docs/guide/src/27-the-poly-sampler.md` (step entry waits for last release, chords, `LEN`), `15-keyboard.md`
  (computer-key chord/step entry), `28-the-fm-machine.md` (shares roll), `20-reference.md` (roll table/keys), and
  `docs/guide/src/img/README.md` + `check.sh`; retake `img/poly-roll.png` with the new header.

## Tests

- `notes.rs` / `midi::message` unit tests:
  - `a_note_on_and_note_off_both_reach_the_panel_in_order_with_their_kind`: `message::handle` with NoteOn then NoteOff
    (and NoteOn velocity 0) queues an on then an off; `WaitingNote` equality includes `on`; queue full drops newest.
  - `step_mode_live`'s Acid tests still place on the note-on immediately; release events are drained and place nothing.
- `ui::roll` unit tests:
  - `length_choices_cover_powers_of_two_and_the_bar`: 16→`[1,2,4,8,16]`, 12→`[1,2,4,8,12]`, 32→`[1,2,4,8,16,32]`;
    `clamp_step_length` picks the nearest allowed value; omitted/zero clamps to 1.
  - `placing_a_chord_merges_existing_pitches_and_keeps_their_shaping`: new notes get the selected length; existing same
    pitch keeps length (and velocity/accent for a computer entry; MIDI replaces velocity/accent); other notes on the
    column stay; bar-end length clamps.
  - `a_chord_is_one_pattern_publish_and_one_undo_entry`: before/after pattern and one copied undo history entry.
- `tests/poly_sampler_live.rs`:
  - `a_midi_chord_waits_for_the_last_release_and_lands_on_one_step`: press MIDI 36, 40, 43 over frames (even releasing
    36 then 40 before 43): pattern stays empty and selection stays 1 until 43 is released; then three notes at the
    captured column, the selection walks once to column +1, velocities/accents are kept, and a second frame writes
    nothing.
  - `a_computer_key_chord_waits_for_the_last_release_and_walks_once`: hold A+D, release A then D; both notes land at
    the selected column on D's release, one walk; Shift-only chord writes at the column and stays; release order irrelevant.
  - `a_cancelled_card_roll_or_device_change_writes_no_partial_chord`: open a card/close roll/switch device while notes are
    held, release all, then return; no note appears and no walk happened.
  - `the_len_selector_cycles_the_length_and_new_chord_notes_use_it`: click `LEN` up to 4, enter a MIDI chord (and a
    computer chord), assert length 4; a same-pitch existing length-2 note keeps length 2; moving to a 12-step pattern
    clamps the choice/list; resetting the session gives length 1; undo restores the pre-chord pattern.
  - update existing `step_entry_writes_a_note_only_while_the_roll_is_open_and_walks`,
    `typing_the_same_pitch_keeps_the_notes_velocity_accent_and_length`, `step_entry_is_one_undo_entry` to send
    note-on and note-off and expect the commit on release; update `fm_step_entry_records...`.
- Geometry/UI tests: `header_rect`/`length_rects` stay inside the roll and above the grid at 0.65×/1×/1.6×; the 24 rows
  partition the remaining grid height; painted text includes `LEN` and the selected value; `a_card_or_device_change`
  cancels a listening entry; `roll_step_live` uses `tests/common/mod.rs` harness, no new `screen()` copy.
- `docs/guide/check.sh`: pins e.g. `the last note is released`, `LEN`, and the updated roll step table; image README
  row and retaken screenshot exist.

## Tasks

1. **Event queue and release delivery.** Extend `WaitingNote`/`NoteQueue` with `on` and `push_release`; make
   `midi::message::handle` push releases; update unit tests and the `midi_note` helpers in tests. Commit.
2. **Pending chord state and chord writer.** Add `StepEntry`, `step_press`/`step_release`/`cancel_step_entry`,
   `place_step_chord` with merge/shape/length/clamp rules, one publish/undo, selection state; add pure tests. Commit.
3. **Wire the frame flow.** Update `draw_panel` to process note events in order, feed computer key presses/releases,
   commit after the last release once and walk once, cancel on structural exits, and keep Acid/Sampler paths unchanged;
   add/update live tests for MIDI and computer chords, cancellation, shift and step mode. Commit.
4. **LEN selector and roll header.** Add `roll_step_length`, choice/clamp helpers, header geometry and compact selector
   painting, tooltip and tip catalogue; add unit/layout/live tests and update `place_step_note` callers. Commit.
5. **Docs and screenshots.** Update guide pages 15, 27, 28, 20, `img/README.md` and `check.sh` pins; retake `poly-roll.png`
   with the header and record the fresh state/command; run `./docs/guide/check.sh`. Commit.
6. **Gates.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
   `./docs/guide/check.sh`; commit.

## Non-goals

- No mouse-click or `enter` note creation change (both stay length one; resize with the existing roll handle).
- No change to mono 303/sampler step entry on note-on; no chord collection there (their patterns hold one note per step).
- No new playback timing or voice logic; roll playback already starts every note at its start cell and plays chords.
- No saved document field for `roll_step_length`; it is an editing preference like `step_mode`.

## Progress

- [x] Task 1: note-off events in the queue and message handler.
  - `WaitingNote.on`, `NoteQueue::push_release`, and `midi::message::handle` release pushes are in place; unit tests cover
    on/off order, zero-velocity NoteOn, capacity for both event kinds, and pack round-trips. `draw_panel` drains and
    ignores off events until Task 3 gives the roll chord state; the mono step editors keep placing on note-on. Existing
    MIDI test helpers now publish both the on and off events. `cargo test -p acid-app --lib` and the targeted step-entry
    live tests pass.
- [x] Task 2: pending chord and `place_step_chord`.
  - `roll::PendingNote`/`StepSource`/`StepEntryNote`/`StepEntry`, `step_press`/`step_release`/`cancel_step_entry`,
    `commit_step_entry` and `place_step_chord` are in place, with `PanelState::roll_entry` and the default-1
    `roll_step_length` (the writer needs the selected length; Task 4 owns its selector and helpers). `place_step_chord`
    merges existing pitches, preserves their shape (MIDI replaces velocity/accent, key keeps both), clamps new-note length
    to the bar end, consumes at most one publish and one undo entry, stops at note capacity with a notice, and updates
    `roll_selected`/`last_pitch`/`last_octave`/dirty/CLEAR. Pure tests cover merging/shaping/bar-end clamping, one
    publish/undo, capacity notice and pending capture/release; `place_step_note` delegates to the chord writer until
    Task 4 removes the old callers. `cargo test -p acid-app --lib ui::roll::tests` passes.
- [x] Task 3: frame flow, commit-once walk and cancellation.
  - `draw_panel` drains MIDI note events in order: PolySampler/Fm roll step editing feeds `step_press`/`step_release` and
    commits after both keyboard and MIDI input, walking once; Acid/Sampler keep placing on note-on and ignoring release;
    Drums drain. `play_computer_keys` feeds `StepSource::Key` presses/releases into the same pending chord, follows the
    focus flag, and leaves mono 303/sampler release walks unchanged. `end_roll_session` cancels pending entries on roll
    close, device/pattern/session replacement, `actions::clear` and `actions::randomise` cancel them, and a pure grid
    change survives to commit where `place_step_chord` clamps or cancels an out-of-bar captured column. Added live tests
    for MIDI and computer chords waiting for the last release, shift-only no-walk, release-order independence and
    card/roll/device cancellation; updated the step-entry and FM tests to commit on release. Targeted live suites pass.
- [x] Task 4: `LEN` selector and roll header.
  - Added `roll::step_length_choices`/`clamp_step_length`, `header_rect`, `LengthRects`/`length_rects` and the compact
    `LEN` header (caption, shape-drawn up/down keys, seven-segment well) with `Control::RollLength` tooltip; the header
    reserves 28 design px and the 24 pitch rows partition the remaining grid. Clicking arrows wraps through the bar's
    allowed choices via `stepper::stepped`, and grid changes clamp the stored length. `place_step_note`, `add_note` and
    `note_for_cell` are gone: mouse clicks and Enter/arrow toggles write through one-note `place_step_chord`. Unit tests
    cover choices/clamping, header/selector geometry at 0.65x/1x/1.6x and row partitioning; a live test covers caption and
    tooltip value, arrow cycling, chord lengths (existing same-pitch length kept), undo, the 12-step clamp and fresh
    session default. Roll unit tests and the poly/FM live suites pass.
- [x] Task 5: guide, README and screenshot.
  - Updated `docs/guide/src/27-the-poly-sampler.md` (roll header, `LEN` values and tooltip, chord step entry waiting for
    the last release, merge/undo/cancel rules, grid clamp), `15-keyboard.md` (roll chord editing keys), `28-the-fm-machine.md`
    (shared roll chord entry and `LEN`), `20-reference.md` (roll/keyboard tables, `LEN` tooltip, PolySampler/FM face notes),
    `check.sh` pins (`the last note is released`, `LEN`, chord-row wording) and `img/README.md` (phase-32 session plus the
    retaken `poly-roll.png` state/command). The well prints two digits like `ALGO`/`ZONE` (`01`) so a fresh value is
    legible. Retook `poly-roll.png` on a fresh `Xvfb :104` (`getdisplaygeometry` `2000 1400`, `getwindowgeometry`
    `1960x1340`) with `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-32` and the documented click/drag path; pointer parked at
    1990,1390, uncropped `import -window`. `./docs/guide/check.sh` passes; the app and Xvfb were killed and verified gone.
- [x] Task 6: gates green.
  - `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (all green),
    and `./docs/guide/check.sh` pass. `cargo fmt` reflowed the new code and clippy's `collapsible_if` was fixed in
    `step_length_choices`; no behaviour changed in this task.

### Branch review (fresh reviewer, `git diff main...HEAD`)

- No Critical findings. Findings and actions:
  - **Important — `roll_step_length` omitted from `PanelEdit`.** The editor contract in `ui/mod.rs` says every non-mirror
    field is saved/restored per device, and `roll_step_length` is an editing preference like `step_mode`. Added
    `roll_step_length` to `PanelEdit`, `save_edit` and `load_edit`; live test
    `a_device_switch_keeps_each_devices_len_choice` proves a fresh device starts at 1 and the first device keeps its
    choice on return.
  - **Important — grid-change and lost-focus cancellation paths untested, plus the painted well value.** Added live tests
    `a_grid_change_keeps_an_in_bar_pending_chord_and_cancels_an_out_of_bar_one` (both an in-bar surviving chord and an
    out-of-bar captured column cancelling without a walk) and `a_lost_focus_cancels_a_pending_roll_chord`, using the
    single harness's new `common::run_unfocused`; extended `the_len_selector_cycles_the_length_and_new_chord_notes_use_it`
    to compare the seven-segment well's painted bars after cycling (`01` to `02`). `run_frame_at` now sets `focused:
    true` explicitly so the harness is deterministic.
  - **Minor — in-app `STEP` wording and a frame comment.** Updated `Control::Step`'s tip, the help card's `STEP` line to
    `STEP: key down writes, key up walks; roll waits for last release` (64 characters, inside the line budget) and the
    MIDI-drain comment's mono/roll distinction. Retook `help-card.png` on a fresh `Xvfb :105` (`2000 1400`, window
    `1960x1340`) with `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-32-help`, focused window, `F1`, pointer parked at
    1990,1390, uncropped `import -window`, and updated the image README session/row.
- After the fixes, all gates were re-run green: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace`, and `./docs/guide/check.sh`. The app and Xvfb processes were killed and verified
  absent with `pgrep -x takka-acid` and `pgrep -a Xvfb`.
