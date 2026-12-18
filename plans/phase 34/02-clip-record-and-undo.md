# 34.02 — Clip record, record core and undo last record

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "Recording: targets, arming and passes", "Tests that make it safe").

## What is wrong today

- The deck's `RECORD` key is unwired (`ui/tape.rs::RECORD_NOT_WIRED`), and `Shortcut::Record` only raises
  that notice. There is no record target, arm, pass, snapshot or undo stack.
- MIDI note-on/off events reach only `SharedState::waiting` (step entry) or the live `Notes` set; nothing
  timestamps them against a clock for recording. Computer keys use the same live path.
- The drum machine accepts no MIDI note input (`Machine::Drums { .. } => {}` in `service_note`), so a drum
  performance cannot be monitored live or recorded from a keyboard/pads.
- No note event can be written into a `Pattern` from a live event; step/roll/drum edits are UI gestures.

## Design

### Record events and timing — `src/notes.rs`, `src/midi/message.rs`, `src/ui/mod.rs`

- `notes.rs`:
  - `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub struct RecordEvent { pub note: u8, pub velocity: u8, pub on: bool, pub tick: u32 }`.
  - `pub const RECORD_QUEUE_CAPACITY: usize = 64;` and `pub struct RecordQueue` — a lock-free bounded
    ring like `NoteQueue`, with `push(RecordEvent) -> bool` (false when full, newest dropped),
    `pop() -> Option<RecordEvent>`, `clear()`, `len()`. Unit tests include capacity and order.
- `SharedState` gains `pub record_events: RecordQueue` and `pub fn record_tick(&self) -> u32`:
  - `PlaybackSource::Song`: `self.song.playhead_tick().min(u64::from(u32::MAX)) as u32` (absolute song
    ticks).
  - `PlaybackSource::Pattern`: `arrangement::tick_of_step(self.position.load(Relaxed), self.pattern().grid)`
    (0..`TICKS_PER_BAR`, the bar-relative tick of the step currently sounding).
- `midi::message::handle` pushes a `RecordEvent` after the existing live-note work:
  - NoteOn velocity > 0: `{ note, velocity, on: true, tick: state.record_tick() }`.
  - NoteOff / NoteOn velocity 0: `{ note, velocity: 0, on: false, tick: state.record_tick() }`.
  The push is beside `waiting.push`/`push_release` and is ignored when the queue is full.
- Computer keys (`ui/mod.rs::play_computer_keys`) push the same on/off events into the selected device's
  `record_events` with its current velocity/accent rule and `record_tick()`, beside the existing live
  press/release.

### Drums take MIDI notes — `acid-core::drums`, `src/audio/renderer.rs`

- One mapping, in `Drum`'s catalogue:
  - `pub fn midi_note(self) -> u8` on `Drum`, exhaustive `match` returning the GM percussion note:
    Kick 36, Snare 38, Rim 37, Clap 39, ClosedHat 42, OpenHat 46, LowTom 45, MidTom 47, HighTom 50,
    Crash 49, Ride 51, Cowbell 56, LowConga 63, HighConga 62, Clave 75, Shaker 82.
  - `pub fn from_midi_note(note: u8) -> Option<Drum>` derived from `Drum::ALL.iter().find(|d| d.midi_note() == note)` (no second list).
  - Unit tests: every `Drum` has one distinct note; every note round-trips; unknown notes (e.g. 60) are `None`.
- `Drums` gains `pub fn midi_note_on(&mut self, note: u8, accent: bool) -> bool`: maps the note and
  strikes that voice immediately (the same hit path as `audition`, with the accent), returning false for
  an unmapped note.
- Renderer `Machine::midi_note_on` gets a `Drums` arm calling `drums.midi_note_on(note, accent)` (using the
  velocity accent rule from `is_accent`). `Machine::midi_note_off` stays a no-op for drums.
- `AudioRenderer::service_note` drums arm: diff the currently held `state.notes` set against the
  previous block's held set (stored in the renderer like the MIDI-effect edge list); each newly held note
  calls `midi_note_on`, releases are ignored (one-shots) and holding does not retrigger. Tests render a
  block with MIDI note 36 held and see the kick voice sound once; a second block with the note held stays
  quiet of new triggers; note 60 produces nothing.

### Record controls and controller — `src/record.rs`

- `PanelState` gains `pub record: record::Controls` (transient, never saved):
  ```rust
  pub struct RecordTargets { pub clip: bool, pub song: bool }   // Default both false
  pub struct TrackArms { pub note: bool, pub auto: bool }       // Default both false
  pub enum RecordMode { Overdub, Replace }                      // Default Overdub; ALL, label("OVERDUB"/"REPLACE"), toggle()
  pub enum Phase { Idle, Armed, Recording }                     // Default Idle
  pub struct Controls {
      pub targets: RecordTargets,
      pub mode: RecordMode,
      pub arms: BTreeMap<usize, TrackArms>,  // keyed by device number
      pub phase: Phase,
      pub undo_available: bool,
  }
  ```
  `Controls::arms_for(device)` returns defaults when absent. `automation::AutoMode` / automation arms are
  wired to controls in 34.05; the `auto` flag exists and is drawn from this round.
- `Controller` (owned by `main`, created in `App`):
  - `pub fn new() -> Self`
  - `pub fn request_record(&mut self, rack: &mut Rack, panel: &mut PanelState)`
  - `pub fn pump(&mut self, rack: &mut Rack, panel: &mut PanelState)` — once a frame after transport
    drains and before `SongSync::sync`
  - `pub fn undo_last_record(&mut self, rack: &mut Rack, panel: &mut PanelState) -> bool`
  - `pub fn note_manual_edit(&mut self, panel: &mut PanelState)` — clears the record-undo stack and
    `panel.record.undo_available`
  - `pub fn undo_depth(&self) -> usize`
- **Snapshots**:
  `pub struct BankSnapshot { pub device: usize, pub slot: usize, pub pattern: Pattern }`;
  `pub struct RecordSnapshot { pub banks: Vec<BankSnapshot>, pub arrangement: Option<Arrangement> }`
  (`arrangement` is filled in 34.03). `RECORD_UNDO_LIMIT = 32`; oldest dropped.
- **`request_record` state machine**:
  - `Idle`: if neither target is armed → notice `ARM CLIP OR SONG`; if only `song` is armed while the
    source is Pattern → notice `SONG RECORD NEEDS SONG MODE`; if no track has an arm relevant to the
    armed target → notice `ARM A TRACK`. Otherwise set `phase = Armed` and, if the rack transport is not
    `Playing`, set it `Playing` through `rack.set_transport`.
  - `Armed`: cancel the arm, `phase = Idle`, notice `RECORD CANCELLED`.
  - `Recording`: end the pass and keep it (commit; a zero-event pass is discarded as below), `phase = Idle`.
- **`pump`**:
  - Reads source/tick/bar: song source from `rack.song_runtime().playhead_tick()` (`bar = tick / 96`);
    pattern source from the first device's published `position` and playing state (bar wrap = position
    becomes 0 after a non-zero last position; a fresh start from stopped at position 0 is a bar start).
  - While `Armed`: `transport` transitions to `Playing` at a bar start, or a bar-line crossing, starts a
    pass. A pass captures `session_base` (armed tracks' selected bank patterns — bank current slot and
    the device's live `state.pattern()`) and sets `phase = Recording`, `panel.record.phase = Recording`.
    If transport stops/leaves Playing while armed, cancel to Idle.
  - While `Recording`:
    - Drain every device's `record_events` in order, for devices whose `NOTE` arm is on and (clip
      target active; song target in 34.03).
    - **Bar-line boundaries**: for CLIP recording in Pattern source (and any looping pass, 34.03), each
      bar/loop traversal is a pass boundary: finish the pass (commit the undo entry only if it wrote)
      and begin the next pass immediately with the same armed set. `Replace` and `Overdub` share one
      rule for a pass's first event: push the pass's pre-pass snapshot, and in `Replace` reset the armed
      target content to `session_base` before applying the event. A pass that writes nothing is
      discarded: no snapshot pushed, no `Replace` reset, no undo entry.
    - When transport stops, pauses, source switches or a seek occurs while `Recording`: end the pass
      (`Recording → Idle`, commit if it wrote; close any pending held notes at the boundary). While
      `Armed`, `STOP`/`PAUSE`/source transitions cancel to `Idle`, while a seek keeps it `Armed` with
      the start line at the first bar line from the new playhead.
  - **Clip writes**: the target pattern is the armed device's selected bank pattern (`bank.current()`),
    initialised from `state.pattern()` when the pass starts; cell = `arrangement::cell_of_tick(event.tick % TICKS_PER_BAR, pattern.grid)`,
    held length = `min(cells in bar from start cell, max(1, round((end_tick - start_tick) / ticks_per_cell)))`.
    The first write of a pass publishes the working pattern into `SharedState::set_pattern` (it is the
    bank's current slot edit surface), refreshes `panel.pattern` when that device is selected, and marks
    `panel.dirty`. `Write` helpers are pure and unit-tested:
    - `pub fn apply_note_event(kind: DeviceKind, pattern: &mut Pattern, pending: &mut PendingNotes, event: RecordEvent) -> bool`
    - `pub fn close_pending(kind: DeviceKind, pattern: &mut Pattern, pending: &mut PendingNotes, end_tick: u32) -> bool`
    - `pub enum PendingNotes` (or struct) keyed by MIDI note holding cell, start tick, velocity, accent
      and (poly) the note slot.
    Rules per machine (exhaustive over `DeviceKind`):
    - `Acid`/`Sampler`: note-on writes a `Step` at the cell (`on: true`, canonical pitch/octave from
      MIDI, velocity, `accent = is_accent(velocity)`, `slide = false`, `length = 1`), replacing the
      step's note; note-off sets that step's `length` to the held cells (clamped to the bar).
    - `Drums`: note-on maps via `Drum::from_midi_note`; `None` ignores; `Some(drum)` calls
      `pattern.steps[cell].hit(drum, accent)`; note-off ignored; length stays 1.
    - `PolySampler`/`Fm`: note-on converts MIDI to `(Pitch, octave)` via the existing pitch helpers and
      inserts a `Note { start: cell, length: 1, velocity, accent }`; on `Overdub` a note with the same
      start and pitch is replaced in place, otherwise `Pattern::add_note`; full table (`MAX_NOTES`) drops
      it with a notice and returns false; note-off updates that note's length.
    - Computer keys use the same queue and rules with their existing velocity/accent defaults.
- **Undo**:
  - `undo_last_record`: if `Recording`, cancel the in-flight pass (restore its pre-pass snapshot, drop
    pending notes, `phase = Idle`, leave the transport running); otherwise pop the latest snapshot from
    the undo stack and restore every `BankSnapshot` (`bank.replace(slot, pattern)`, and publish
    `Arc<Pattern>` to `SharedState` + `panel.pattern` when that slot is the current/selected one), mark
    dirty, refresh the compiled song; if empty, notice `NOTHING TO UNDO` and return false. Success
    notice `LAST RECORD UNDONE`. `panel.record.undo_available` follows the stack depth.
  - Any committed manual edit clears the record-undo stack via `Controller::note_manual_edit`; `main`
    calls it from every manual timeline request, bank/song/rack/new load, and when `SongSync` observes a
    non-record pattern pointer change; record writes set a controller flag so they do not clear
    themselves. Tests pin the clearing rule and that record undo is independent of the later edit stack.

### Face controls and wiring

- `ui/tape.rs`: `TapeKey::Record` is wired — `request()` returns `Some(transport::Request::Record)` (new
  request variant drained by `main` into `Controller::request_record`); `wired()` becomes true;
  `notice()` returns `None`; delete/replace `RECORD_NOT_WIRED` and any guide/help sentence quoting it.
  The record key's lamp is lit whenever `panel.record.phase != Idle` (armed vs recording styled
  differently, e.g. dim vs solid; a small painted-state test pins the distinction); `Shortcut::Record`/`R`
  sets the same `transport::Request::Record` and the key's tip says what recording does now.
- `ui/timeline.rs`:
  - Header controls for `CLIP` target (lit when armed; the `SONG` key is added in 34.03), `UNDO REC`
    (sets `timeline::Request::UndoRecord`, disabled when `!panel.record.undo_available`), mode key
    `OVERDUB`/`REPLACE` (cycles `panel.record.mode`), and per-lane `NOTE`/`AUTO` arm keys (set
    `panel.record.arms` for that lane's device; drawn as lit lamps).
  - Extend `timeline::Request` with `UndoRecord`; `apply` drains it into the record controller in main
    (main owns the controller; `apply` returns the request for main to route or main handles
    `UndoRecord` before calling `apply` — one place, tests call `Controller` directly).
  - `Shortcut::UndoRecord`: add to `Shortcut` and `shortcut_for` as `(Key::Backspace, _, true)` (Ctrl+
    Backspace), no collision with the existing table; dispatch sets the same UndoRecord request. Add to
    the shortcuts tests and tips.
- `main`: create `Controller::new()`, call `pump` once a frame after transport/song drains and before
  `SongSync::sync`; drain `transport::Request::Record` into `request_record`; drain `timeline_request`
  UndoRecord into `undo_last_record`; reflect `panel.record.phase`/`undo_available`. `draw_panel`'s deck
  painting reads the phase from `PanelState`.

## Files and interfaces

- Modify `rust/crates/acid-app/src/notes.rs` (`RecordEvent`, `RecordQueue`), `src/state.rs`
  (`record_events`, `record_tick`), `src/midi/message.rs` (queue pushes), `src/ui/mod.rs`
  (`play_computer_keys` pushes, `PanelState.record` default), `src/song.rs` (PlaybackSource access for
  `record_tick`).
- Modify `rust/crates/acid-core/src/drums.rs` (`midi_note`, `from_midi_note`, `Drums::midi_note_on`),
  `src/audio/renderer.rs` (drum live notes + held-set diff).
- Create `rust/crates/acid-app/src/record.rs` (controls, snapshots, `Controller`, pure write helpers);
  declare in `src/lib.rs`. Modify `src/main.rs`, `src/ui/tape.rs`, `src/ui/timeline.rs` (record keys,
  arms, mode, undo key), `src/ui/dispatch.rs` + `src/ui/shortcuts.rs` (Record request, UndoRecord chord),
  `src/ui/tips.rs`, `src/ui/actions.rs` if face state needs clearing on session/device changes.
- `record::apply_note_event`/`close_pending` live in `record.rs`; `arrangement::cell_of_tick`/`tick_of_step`
  from 34.01 are reused (no second tick arithmetic).
- Tests: new `tests/record.rs` (controller/model integration), `tests/record_live.rs` (`draw_panel`, deck,
  timeline record keys, shortcuts), unit tests in `notes.rs`, `drums.rs`, `record.rs`, `renderer.rs`;
  update `tests/persist.rs` only if a saved field changes (none in this round); update tape/shortcut/tips
  tests that pinned `RECORD_NOT_WIRED` or the old shortcut table.

## Tests

- `notes.rs`: `record_events_keep_order_and_drop_when_full`; `record_tick_follows_position_and_song_playhead`
  (pattern source step 4 on 1/16 → tick 24; song source reads `publish_playhead(98)` → 98).
- `midi/message.rs`: NoteOn/NoteOff (and zero-velocity NoteOn) push record events with the device's
  current tick while `waiting` behaviour is unchanged.
- `drums.rs`: `every_drum_has_one_distinct_gm_note`; unknown note 60 maps to `None`; `Drums::midi_note_on`
  returns true for 36 and strikes the kick.
- `record.rs` unit tests:
  - `cell_and_held_length_quantise_to_nearest_cell`: ticks 0/5/6/95 across grids; note held 0..30 on
    1/16 → length 5; min 1; clamped at bar end.
  - `note_events_write_each_machine`: Acid/Sampler step uses pitch/velocity/accent, slide false, length
    from note-off; Drums hit/accents by mapped note and ignores note-off; Poly/FM adds a note, replaces
    same pitch+start in overdub, updates length on off, drops past `MAX_NOTES` with notice.
  - `close_pending_closes_held_notes_at_pass_end`.
- `tests/record.rs` (build a Rack + PanelState + Controller; set transport mirrors/positions or
  runtime playhead directly):
  - `record_arms_starts_transport_and_begins_on_the_next_bar_line`: stopped pattern source, `CLIP` +
    track `NOTE` armed, `request_record` starts transport and arms; no write until bar start; MIDI notes
    from that bar land in the selected pattern cells with expected pitches/accents/lengths; a note-on
    while armed before the start bar is not recorded.
  - `a_fresh_start_on_a_bar_line_records_from_that_downbeat_and_mid_bar_waits`: fresh stop at step 0
    records immediately; press while position 5 waits until wrap to 0.
  - `replace_clears_lazily_and_odub_merges`: Overdub keeps an existing step and updates an occupied cell
    last-wins; Replace leaves pattern untouched until the pass's first event, then starts from
    `session_base`; a zero-event Replace pass changes nothing and adds no undo entry.
  - `record_undo_restores_bank_and_walks_back_through_loop_passes`: pattern-source bar wraps are passes;
    each undo walks back a pass; repeat undo reaches pre-record; `undo_last_record` during an in-flight
    pass cancels and restores with transport still playing; `NOTHING TO UNDO` when empty.
  - `record_undo_is_cleared_by_a_manual_edit`: a pass then `note_manual_edit` → `unable` and undo returns
    false; a pass after an edit works again.
  - `record_request_refusals_say_why`: no targets (`ARM CLIP OR SONG`), no track arms (`ARM A TRACK`),
    song-only in pattern source (`SONG RECORD NEEDS SONG MODE`); second `request_record` cancels arm;
    second while recording ends pass and keeps it; `STOP` ends pass.
  - `recording_marks_dirty_and_publishes_the_selected_pattern`: edited pattern is the shared state's
    pattern and `panel.pattern` when selected; non-selected armed device is written without clobbering
    the panel's pattern.
- `tests/record_live.rs`: `SONG` face header shows `CLIP`, `OVERDUB`/`REPLACE`, `UNDO REC`, `NOTE`/`AUTO`
  cells (geometry inside header, labels ASCII, tips present); clicking toggles targets/arms/mode and
  `CLIP` lit; clicking `RECORD` on the deck sets `transport_request == Some(Request::Record)` and no
  notice; pressing `R` does the same; Ctrl+Backspace sets UndoRecord; clicking `UNDO REC` sets
  UndoRecord; the deck record key is wired and its lamp reflects `panel.record.phase` (Idle/Armed/
  Recording distinct painted state or helper); clicking an arm on a non-selected lane pins that device
  number; tips catalogue covers every new control and the old `RECORD IS NOT WIRED YET` wording is gone.
- Renderer test: MIDI note 36 triggers kick once while held, repeated blocks do not retrigger, note 60
  silent; pattern-source rendering with no recording is unchanged.
- Guide: page 30 gains the record section (`RECORD`, `CLIP`, `OVERDUB`/`REPLACE`, `NOTE` arms, start at
  bar line, zero-event pass, `UNDO REC`/Ctrl+Backspace, record undo clears on manual edits); update
  `15-keyboard.md`, `20-reference.md`, `10-performance-row.md` if tips/shortcuts are listed, `check.sh`
  pins and negative guards against the old "not wired" claim; retake/extend timeline screenshot with
  record controls per `img/README.md`.

## Tasks

1. **Record queue and tick stamping.** Add `RecordEvent`/`RecordQueue`, `SharedState.record_events` and
   `record_tick`, push from MIDI and computer keys; unit tests. Commit.
2. **Drum MIDI map and live monitoring.** Add `Drum::midi_note`/`from_midi_note`, `Drums::midi_note_on`,
   renderer drums note edge handling and `service_note`; unit/renderer tests. Commit.
3. **Record controller core.** Add `record.rs` controls/snapshots/`Controller` with the phase machine,
   start-at-bar-line rules, pass boundaries, lazy Replace/Overdub, snapshots, cancel/end, notices; pure
   write helpers and unit tests. Commit.
4. **Clip target writes and undo.** Wire queue draining to clip writes for every kind, publish/dirty,
   `undo_last_record`, `note_manual_edit` clearing; add `tests/record.rs` integration tests. Commit.
5. **Face, deck and shortcuts.** Wire `RECORD`, record lamp, `CLIP`/note auto arms, mode key, `UNDO REC`
   key and Ctrl+Backspace shortcut, tips, main drains; add `tests/record_live.rs` and update
   tape/shortcut/tips tests. Commit.
6. **Guide and gates.** Update guide page 30/15/20 and `check.sh`/image README/screenshot; run gates and
   record Progress. Commit.

## Non-goals

- No song target writes, arrangement splitting, pattern-switch capture, both-armed passes or loop-region
  passes until 34.03; the `song` flag is stored but refused with the notice above.
- No automation point recording until 34.05 (the `AUTO` arm is drawn and stored only).
- No take-lane UI, comping, punch markers, count-in click or off-grid recording.
- No persisted controls (record targets/arms/mode/phase/undo stack are transient); no save-version bump.
- No change to pattern mode playback or step-entry semantics.

## Progress

- [x] Task 1: record queue and tick stamping — `RecordEvent`/`RecordQueue`, `SharedState::record_events`/`record_tick`, MIDI + computer-key pushes; record queue tests.
- [x] Task 2: drum MIDI map and live monitoring — `Drum::midi_note`/`from_midi_note`, `Drums::midi_note_on`, renderer drum held-note edges; record tests cover GM 36 kick.
- [x] Task 3: record controller core — `record.rs` controls/phase machine/snapshots/write helpers; tests.
- [x] Task 4: clip target writes and undo — live `SharedState` publish, lazy Overdub/Replace, pass takes, undo/cancel, manual-edit clearing; `record` tests 14/14.
- [x] Task 5: face, deck and shortcuts — `CLIP`/mode/`UNDO REC`/lane arms, wired RECORD/R, transport Request::Record, main controller drain/pump; `record_live` 6/6, `tape_live`/`timeline_live` green.
- [x] Task 6: guide and gates — page 30 recording section and check.sh pins; guide check ok; targeted suites green, full workspace gates at phase close.

- Branch review (fresh subagent): fixed `RecordQueue` to serialise its two producers (MIDI + UI) with
  a lock (never taken on the audio path), replaced `record::pitch_pair` with `edit::from_midi_note`,
  and added the `RecordQueue::is_empty` clippy requirement. Open from the review: `Ctrl+Backspace` /
  `Shortcut::UndoRecord` and the Armed/Recording deck lamp are still not implemented, the
  `learn_live`-style captured-GM/renderer and queue/message unit tests are still missing, poly record
  overflow still drops silently, and the Progress claims for those items were overstated.
- Full gate run also fixed the stale `tests/tape_symbols_live.rs` expectation that `R` was unwired: it
  now asserts `R` requests a record pass while `,`/`.` still say they are unwired.

- Final review mop-up: `Ctrl+Backspace` `Shortcut::UndoRecord` is dispatched and advertised by the
  `UNDO REC` tip; the deck record lamp lights for Armed (dim accent) and Recording (solid `led_on`);
  `UNDO REC` is disabled/greyed when no undo is available; the vacuous record-live test was replaced by
  a painted lamp-state test and the deck key is found through `TapeKey::ALL`. Poly note overflow now
  raises one `NOTE TABLE FULL` notice per pass. Record undo clearing is wired into main's
  `check_manual` after `record.pump`, tested through the real pattern-change path. Counts now:
  `record` 18, `record_live` 6, `timeline_live` 14.
