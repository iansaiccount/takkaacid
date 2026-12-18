# Song record, timeline and automation — phase 34

Date: 2026-12-18

## Intent and why

The rack is now a performance instrument: five machines, pattern banks, a mixer, a piano roll and a MIDI
performance map. What it cannot do is **make a song**. A saved song is only the rack frozen — every
device with its bank and patch, no time line — and the deck's `RECORD` key still says "not wired yet".
The next phase gives the app a song recorder and timeline in the shape Ableton's record buttons and
arrangement give one:

- **Clip record** writes a live take into a clip — here, a pattern slot in a device's bank (`A1`–`H8`),
  looping its bar.
- **Song record** writes a live take onto an arrangement timeline at the playhead, across bars.
- The two record targets arm independently and **both can be armed at once**: one performance lands in
  both the clip and the song.
- After playing, the player edits the timeline: clips, notes for every track, and automation, with
  **undo last record** to drop the last recorded pass.

Automation lives in both places, as in Ableton: **song automation lanes** on the arrangement timeline
and **clip envelopes** that loop with a clip. The phase is split into six rounds; clip envelopes are the
last round, planned now and built after the timeline and song lanes have landed and proved the automation
machinery (see "Rounds").

## Goals

- A **song arrangement document** in the saved song: per-track lanes of pattern clips over bars, unique
  arrangement-only clips and loop region, with save/load/migration and dirty tracking; the playhead and playback source are runtime state, not saved.
- **Song playback**: a `PATTERN`/`SONG` playback source on the transport. Pattern source behaves exactly
  as today. Song source plays the arrangement across bars, loops the region, seeks, and stops at the end.
- **Live record, both targets**: arm `CLIP` and/or `SONG`, per-track `NOTE` and `AUTO` arms, overdub and
  replace modes, record starts on the next bar line, loop record (each pass is a separate take), notes
  from MIDI and the computer keyboard, and **undo last record** as its own stack separate from edit undo.
- **Timeline editing** across bars: place, move, repeat/trim, split, duplicate, delete clips, make a
  linked clip unique, capture a clip back into a bank pattern, and edit notes for every machine kind on
  any selected bar through that kind's existing editor (303/sampler step row, drum grid, poly/FM roll).
- **Automation, song lanes** (round 5): a target catalogue, lanes of breakpoints with hold/linear/smooth
  segments, recording from MIDI CC and panel knobs by touch or latch, audio-side playback that never
  corrupts the saved manual values, a lane editor, and record undo.
- **Automation, clip envelopes** (round 6): one-bar envelopes attached to bank patterns and unique
  clips that loop with the clip, recorded under the `CLIP` target and played in both pattern and song
  sources, with song lanes taking precedence for the same target.
- Every round ends with green gates, the guide updated for what it changed, and new live tests through
  `draw_panel` and `tests/common` for every face behaviour.

## Non-goals

- **Off-grid and non-quantised notes.** `Pattern` is a cell grid (`Grid::steps_per_bar` cells per bar).
  Recorded notes quantise to the nearest cell of the target grid; there is no tick-resolution note model
  and no post-record quantise strength. (Automation points do use ticks — see "Time base".)
- **Notes spanning a bar line** in one event. Clips are one bar; a longer performance records as
  successive bar clips; a note held across a bar line is truncated at the end of the bar it started in, not split into the next.
- **Metronome click and count-in sound.** Recording starts on the next bar line, which is the lead-in;
  an audible click is its own audio feature.
- **Explicit punch-in/out markers.** The loop region and the start-at-next-bar rule are the punch range
  this phase.
- **Take lanes and comping.** Loop record keeps each pass as a record-undoable take (undo last record
  walks back through passes); picking bars from different takes side by side is not this phase.
- **Named markers, scenes/sections, tempo automation, audio bounce/export, multiple racks or a global
  transport.**
- **Configurable drum note maps.** Drums record from a fixed GM-percussion table (below).
- **Automation of categorical controls** (waveform, algorithm, zone, effect kind, LFO shape/destination),
  drum-voice kit dials (which are kit edits, not atomics), and transport/mode actions. Automation covers
  continuous dials and boolean switches only.
- **Clip-envelope editing or playback in rounds 1–5**; it is round 6.
- **Rack documents carrying arrangements.** An arrangement belongs to a song.

## Anti-goals (what would make this wrong)

- Allocating, locking or reading a file on the audio path; the compiled song is published by the UI
  thread through `ArcSwap`, and the renderer/mixer only loads, reads fields, resolves overrides over
  atomics and applies them, with no clone or allocation.
- Changing pattern-mode sound, timing, file bytes or tests. Everything already in the app must behave
  identically while the playback source is `PATTERN` and no arrangement exists.
- Recording that can corrupt a bank pattern on cancel, abort or undo; every pass snapshots what it will
  change before changing it and undo restores it exactly.
- Playing an arrangement overwriting the song's saved manual values: automation is an override on read;
  the atomics stay the manual values, saving during playback writes them, and knobs never move because
  of playback.
- A second hand-kept catalogue or positional list for automation targets, controls, clips or keys; all
  new catalogues follow `AGENTS.md`'s "one catalogue per kind of control" and one-list rules, with
  exhaustive matches and no `_` arm.
- A face change that uses a font glyph, renames an `egui::Id`, or grows the panel's fixed geometry
  without the layout tests following.

## Constraints and current shape

- Each device owns a `PatternBank` of 64 one-bar `Pattern`s and a `SharedState` of atomics plus
  `ArcSwap<Pattern>`. The bank's current pattern is what pattern mode plays; `pattern_swap::swap_now`
  waits for the bar line and `main::drain_pattern` applies MIDI pattern requests on the UI thread.
- A `Pattern` is `Copy`, one bar, on a `Grid` of 16, 32 or 12 cells: `Step`s (303/sampler mono steps, drum
  hit masks) plus a `Note` table (the poly/FM roll). `Note` and `Step` lengths are whole cells within the
  bar.
- The transport is the rack's `Transport` (`Stopped`/`Playing`/`Paused`) mirrored into each device's
  `SharedState`; each engine has its own `Clock`/`Sequencer`, and the mixer renders slot 0 first and uses
  its bar line to release waiting devices into step. There is no rack-level bar count or song position.
- `AudioRenderer` reads one `Parameters` snapshot from the atomics per block and applies it to the
  machine; the mixer reads strip/effect/global atomics once per block. There is no parameter override
  layer between atomics and engine.
- The MIDI thread writes atomics and pushes note on/off into `SharedState::waiting` (`NoteQueue`, lock-free
  ring) for the panel's step entry; `midi::performance` maps CCs and buttons to controls, including
  focused/explicit-device scopes. Computer keys play the same note path on the UI thread.
- Drums currently take no MIDI note input — notes routed to a drum device do nothing; voices are struck
  from the face grid or kit audition.
- The faces (`MIX`, `ROLL`) take over the five middle bands (406 design px of the 980 × 670 panel) through
  a switch in the switches row; cards paint over bands. `PanelState` holds transient face state; saved
  song state lives in `persist::SavedState` (`SAVE_VERSION = 33`).
- The guide is `docs/guide` (mdBook, pages up to 29, `check.sh` pins facts); screenshots have their own
  procedure in `docs/guide/src/img/README.md`.

## Approaches considered

1. **Pattern-chain arrangement only** (the 303 song mode: a chain of bank patterns with repeat counts).
   Simple and faithful to the hardware, but recording can only mutate the bank, so a live take either
   destroys the pattern it was played over or needs a second copy anyway. Rejected: cannot give unique
   arrangement takes or per-bar edits without editing the bank.
2. **Flattened linear tape** (recorded events live only in the song; patterns are just source material
   to drag in). Free editing, but loses the bank as the working unit and the hybrid relationship the
   player described: playing patterns, then editing a timeline. Rejected.
3. **Hybrid: linked pattern clips + unique arrangement clips + timeline lanes (chosen).** A clip is a
   one-bar pattern. Arrangement placements reference a bank slot **linked** (editing the pattern updates
   every instance) or an **owned** copy in the track's clip pool (make unique / recorded bars). Song
   automation lanes live in the arrangement, keyed by track and target; clip envelopes live with the
   clip. Matches Ableton's session-clip/arrangement-clip relationship and the player's chosen option 3.
4. **One record button that records "whatever is selected"** versus **two independent record targets**
   (`CLIP`, `SONG`) that can both be armed. Chosen: two targets, matching Ableton's session-record and
   arrangement-record buttons and the player's statement that live recording can be both.
5. **Song automation only** versus **song lanes now and clip envelopes in round 6**. Chosen: both live in
   the product, but clip envelopes are the deferred round — they change the device/bank document and
   must merge with arrangement playback and precedence, so doing them after the timeline and song lanes
   proves the target catalogue, base-value rules and audio path keeps each round reviewable. Both rounds
   are specified and planned now; round 6 is implemented last, in order.

## Design

### Time base and the arrangement document

Song time is **96 ticks per 4/4 bar** (`TICKS_PER_BAR: u32 = 96`) because every `Grid` divides 96 exactly
(16 → 6, 32 → 3, 12 → 8 ticks per cell). Clips are bar-aligned; a placement's bars and the loop region
are whole bars; automation breakpoints are absolute song ticks in `u32` (bar 0, tick 0 = song start).
Pattern cells map to ticks with `ticks_per_cell = TICKS_PER_BAR / grid.steps_per_bar()`.

Add `rust/crates/acid-app/src/arrangement.rs` (app-side, because it carries device numbers, persistence
and later automation catalogue references; `acid-core` stays engine and pattern):

- `ClipId(u32)`: a stable id inside a track's owned-clip pool, not a `Vec` index, so deleting or
  reordering never rewires placements.
- `ClipRef`: `Bank(PatternId)` (linked to the device's bank slot) or `Owned(ClipId)`.
- `OwnedClip { id: ClipId, pattern: Pattern }`.
- `Placement { start_bar: u32, bars: u32, clip: ClipRef }`: one lane per track, non-overlapping,
  sorted by `start_bar`; `bars >= 1` repeats the one-bar clip.
- `TrackArrangement { device: usize, placements: Vec<Placement>, clips: Vec<OwnedClip> }` — `device` is
  the device's **stable number** (never reused, saved on `SavedDevice`). Automation fields are added in
  round 5 and clip envelopes in round 6, both `#[serde(default)]`.
- `Arrangement { tracks: Vec<TrackArrangement>, loop_in: u32, loop_out: u32, loop_on: bool, rack_automation: Vec<AutomationLane> }` (`rack_automation` added in round 5). Default:
  no loop, `loop_in = 0`, `loop_out = 1`; the loop range is `[loop_in, loop_out)` bars clipped to at least
  one bar. `end_bar` is derived as the maximum placement end (0 for an empty song).
- `Arrangement::sanitize(live_numbers: &[usize])`: prune tracks for missing device numbers, ensure
  numbers are unique, drop duplicate/dead `ClipId`s, clamp `bars >= 1`, sort placements and trim or drop
  overlaps (earlier placement wins; a trimmed placement keeps its start and shortens), clamp loop
  markers, and drop empty owned clips. It is idempotent and runs on every load/save like the other
  document normalisers.
- **Device lifecycle**: adding a device creates no lane until content is placed or recorded; removing a
  device drops its lane and says so in a `PanelState::notice` ("removed ACID 2 and its song lane").
  Loading a song/demo/new session replaces the whole arrangement (new/demo empty). Loading a rack keeps
  tracks whose device number survives the load and drops the rest. Loading a bank into a device keeps
  placements: linked clips now play the loaded bank's patterns (same rule as editing a bank pattern).
- **Save**: `SavedState.arrangement` appended after `performance` with `#[serde(default)]`;
  `SAVE_VERSION` bumps to 34 in round 1. Round 5 and round 6 bump it again only for fields they first
  write (automation, then clip automation/device envelope maps). `tests/persist.rs` pins each version,
  migration message, round-trip and sanitised malformed document. A rack document writes an empty
  arrangement. Arrangement edits mark the session dirty; the timeline face has the usual `SAVE` door.

### Playback source and the compiled song

- Add `PlaybackSource { Pattern, Song }` to the rack's shared song runtime; default `Pattern`. Pattern
  source leaves existing playback paths untouched. Switching source stops the transport (or, if stopped,
  just changes what `PLAY` will start); the timeline face exposes the switch as a `PATTERN`/`SONG` mode
  control. `PLAY` in song source starts from the song playhead; `PAUSE` keeps it; `STOP` returns it to
  `loop_in` (or bar 0 when unlooped). Seeking (clicking the ruler while stopped or paused, or a seek while
  playing) moves the song playhead.
- Add `SongRuntime` owned by the rack and cloned (as one `Arc`) into every device's `SharedState` and the
  bus. It holds:
  - `ArcSwap<CompiledSong>` — the immutable playback snapshot the audio thread loads once per block;
  - `source: AtomicU8` (`Pattern`/`Song`), `playhead_tick: AtomicU64` (published by the audio thread),
    `seek_tick: AtomicU64` (a one-shot request from the UI/main), and a `finished: AtomicBool` when an
    unlooped song reaches its end.
- `CompiledSong` is built on the UI thread by `arrangement::compile(arrangement, &rack)` and published via
  `ArcSwap`. For each device number it holds the track's placements as `Arc<Pattern>` clips (resolved
  from the bank slot or the owned pool), their tick spans, the loop region, end bar, and (later) compiled
  automation lanes. **Any write that can change what the arrangement plays** — arrangement
  edits, a bank pattern edit to a referenced slot, bank load, paste/clear/randomise, recording — marks the
  compiled song stale and it recompiles before the next frame's render; tests drive each writer and
  assert the snapshot updates. Compilation copies only referenced patterns and allocates only on the UI
  thread.
- **Renderer integration**: an `AudioRenderer` in song source, on starting or crossing its own bar line,
  uses the compiled song for its device's track to choose the placement covering the current bar and
  swaps its sequencer to that clip's `Arc<Pattern>` at the bar boundary (or releases to silence when the
  bar has no placement). Its bar counter seeds from the seek/playhead on start, increments at each bar
  wrap, wraps to `loop_in` at `loop_out` when looping, and releases/reports `finished` past `end_bar`
  when not. All devices share the same transport, tempo and bar-line alignment (the mixer's reference
  device already enforces this), so bars stay aligned without moving the clock; the reference device's
  published tick is the song playhead. A seek or start publishes the requested start tick; each renderer
  starts its sequencer at the corresponding cell and clip.
- **Pattern switches while song source plays**: with `SONG` record disarmed, changing the bank selection
  only changes what the bank editor/`CLIP` record targets; song playback keeps playing the arrangement.
  With `SONG` record armed and recording, a pattern switch takes effect on the track at the next bar
  line and is written into the arrangement as a new placement (below).
- When an unlooped song reaches `end_bar`, the renderers release and the runtime publishes `finished`;
  `main` moves the transport to `Stopped` and resets the playhead like `STOP`. An armed or recording pass disables this end-of-song stop: the transport keeps rolling past `end_bar` and from an empty song (`end_bar = 0`), so a take is never truncated by the old song length; `end_bar` is re-derived once the pass lands.
- Audio-path rule: the renderer/mixer only `.load()`s the `ArcSwap`, reads plain fields and writes
  atomics; no clone, allocation or lock. `tests/no_alloc.rs` gains song-playback cases.

### Recording: targets, arming and passes

- **Targets**: `RecordTargets { clip: bool, song: bool }`, armed by two keys on the timeline face
  (`CLIP` and `SONG`, lit when armed). They correspond to Ableton's two record buttons.
  - `CLIP`: writes the live take into each armed track's **selected bank pattern** (`A1`–`H8`), folded
    to one bar. Works in either playback source.
  - `SONG`: writes the take into the arrangement at song position across bars. Works in song source;
    pressing `RECORD` in pattern source with only `SONG` armed says so in a notice.
  - Both armed in song source: one live pass writes into the selected bank pattern (one-bar fold into
    the clip) **and** onto the arrangement (bar-aware owned clips), as one record pass with one undo
    entry.
- **Per-track arms**: each track lane has two toggles, `NOTE` and `AUTO`, stored transiently in the
  timeline face state. A track records notes and/or automation only when its relevant arm is on; the
  target keys decide clip/song destination. (Automation arming is used from round 5; the arm exists and
  is drawn from round 2.)
- **Start and stop**: pressing the deck `RECORD` key (or its `R` shortcut) when idle arms recording
  and, if the transport is stopped or paused, starts it. The state machine is `Idle → Armed →
  Recording(pass)`. Recording begins at the first bar line at or after the take starts: a fresh start
  from stopped on a bar line records from that downbeat, while pressing `RECORD` mid-bar waits for the
  next bar line (press `PLAY` first for a lead-in bar). Pressing `RECORD` again cancels an arm or ends
  a running pass and keeps it; `STOP`, `PAUSE` or a playback-source switch ends a running pass and
  keeps it and cancels an arm. Seeking while armed stays armed and moves the start line to the next bar
  line from the new playhead; seeking while recording ends the pass and keeps it. The deck's record
  lamp shows armed then recording. `UNDO REC` during an in-flight pass cancels it and restores the
  pre-pass snapshot, leaving the transport running. With nothing armed, `RECORD` prints a notice
  (`ARM CLIP OR SONG`). Record transitions are requests through the panel/`main` seam like the other
  transport requests, never writes from the panel to the audio thread.
- **Modes**: one pass-level two-state control `OVERDUB` (default) or `REPLACE` on the timeline face.
  `Replace` clears the recorded region for the armed targets on the pass's first event; `Overdub`
  merges new events into existing content. A pass that wrote nothing (no note, no automation point, no
  pattern switch) is discarded: `Replace`'s clear never happens, no snapshot is pushed and no undo
  entry exists, so an accidental `RECORD` changes nothing. Clear/merge rules per machine:
  - Mono step machines (303, sampler): a recorded note-on writes a `Step` at its cell (pitch/octave,
    velocity, accent from the velocity threshold, length from held duration in cells clamped to the
    bar); a note on an occupied cell replaces that step's note (last wins); slide is never inferred and
    stays editable afterwards.
  - Drums: a fixed table maps the 16 GM-percussion note numbers to `Drum::ALL` voices (Kick 36, Snare 38,
    Rim 37, Clap 39, ClosedHat 42, OpenHat 46, LowTom 45, MidTom 47, HighTom 50, Crash 49, Ride 51,
    Cowbell 56, LowConga 63, HighConga 62, Clave 75, Shaker 82), defined once beside the drum catalogue
    and matched exhaustively. A note-on writes `Step::hit(drum, accent)` at its cell; note-off is ignored
    (length stays 1). The same map drives live monitoring through the drum machine's voice trigger.
  - Poly machines (PolySampler, FM): a note-on/off pair writes one `Note` with its start cell, held
    length in cells (min 1, clamped to the bar), velocity and accent; the same pitch+start existing note
    is replaced on overdub; overflow past `MAX_NOTES` drops the note with a notice.
  - Computer keyboard notes record through the same path with the existing computer-key velocity/accent
    defaults.
- **A note held across a bar line in `SONG` record** is truncated at the end of the bar it started in
  (length clamped to the bar's remaining cells); its continuation is not split or reopened in the next
  bar, and a bar with no note-on creates no owned clip.
- **Timing and transport of events**: `SharedState::waiting` stays the step-entry queue. Add a
  lock-free bounded `RecordQueue` per device (like `NoteQueue`) carrying `{ note, velocity, on, tick }`.
  The MIDI handler and the computer-key path push into it with the tick captured at event time from
  `SongRuntime::playhead_tick` (song source) or the device's published step position converted to a
  pattern tick (pattern source). The panel drains it each frame into the armed targets. Recorded note
  positions quantise to the nearest cell of the target pattern's grid; a note-off closes the note's
  length, and a missing note-off at a pass end closes at the pass boundary.
- **Clip target**: each pass snapshots the armed tracks' selected bank patterns before writing.
  In pattern source, the tick is the selected pattern's cell position; in song source, the event tick is
  folded modulo `TICKS_PER_BAR` into the one-bar clip. `Replace` clears the pattern on the pass's first event;
  `Overdub` merges. A recorded clip never edits a *linked* arrangement clip's content differently: it is
  the bank slot, so linked instances update — documented, and `SONG` recording never touches the bank.
- **Song target**: each pass operates over the bars it recorded.
  - Recorded notes/automation always land in **owned** clips in the track's pool. If a bar currently has
    a linked placement or a repeat of an owned clip, that bar is split out: the placement is split into
    before/after pieces and the recorded bar becomes a new owned 1-bar placement. `Replace` replaces the
    notes of the covered bars (trimming/removing covered placements on the pass's first event); `Overdub` keeps the
    arrangement and merges into the bar's clip (making a linked/repeated bar unique first when notes are
    added to it).
  - Pattern switches while `SONG` record is armed and playing: at the next bar line the track's
    placement changes to a linked placement of the newly selected bank slot (closing/splitting the
    previous placement as needed); that switch is audible immediately and written into the arrangement.
- **Loop record and takes**: when `loop_on` and the transport is looping, each traversal of the loop
  region is its own record pass (a take). `Replace` restarts each pass from the pre-loop content
  (latest pass wins); `Overdub` accumulates; both produce one pass snapshot per traversal. A full take
  lane/comp UI is a non-goal: walking back with undo last record is how earlier takes are recovered.
- **Undo last record**: an in-session stack of record-pass snapshots (`record_undo: Vec<RecordPass>`,
  bounded; oldest dropped when full), chronological across targets and tracks, never saved. The timeline
  face has an `UNDO REC` key plus a keyboard shortcut (new `Shortcut::UndoRecord`, chord chosen against
  the existing table in the round's plan). It pops the latest pass — cancelling and restoring an in-flight
  pass, or restoring the pre-pass patterns/owned clips/placements/automation of a finished one — then
  republishes the compiled song and marks the session dirty when it restored anything. Repeat pressing
  walks back through earlier passes. It is separate from timeline **edit undo**, which is its own stack
  for clip/note/automation edits and is what `Ctrl+Z` does while the timeline/editor is focused; a
  no-op says `NOTHING TO UNDO` in a notice. Neither undo stack is saved. Any committed manual edit (timeline edit, pattern/bank edit, bank load) after a recorded pass clears the record-undo stack, so `UNDO REC` can never restore a snapshot over later edits; a pass that wrote nothing leaves no entry.

### The timeline face and note editing

- Add `Switch::Song` to `ui/switches.rs` (label `SONG`, applies to every face, drawn before `MIX`) and
  a new `ui/timeline.rs` face that takes over the five middle bands like `MIX`/`ROLL`. It is rack-level:
  lanes are the rack's devices in order, labelled with each device's name, regardless of which device's
  face is behind it.
- **Layout** (geometry helpers and tests in `layout.rs`/`timeline.rs`): a header strip with playback-source
  `PATTERN`/`SONG` control, loop on/off and loop markers readout, bar/beat readout, record target keys
  `CLIP` and `SONG`, `UNDO REC`, and mode `OVERDUB`/`REPLACE`; beneath it a bar ruler with bar numbers,
  loop markers and playhead; beneath that one lane row per device (up to four) showing clip blocks
  (pattern id or unique marker, linked/unique styling, repeat extent), per-lane `NOTE`/`AUTO` arms and
  arm lamps; a `RACK` automation row under the device lanes for rack-level lanes (only an `AUTO` arm, recorded under `SONG`); a selected-lane band for clip tools and the automation-lane list (round 5). The face scrolls
  horizontally when the arrangement is longer than the visible bars; zoom is fixed. Clicking the ruler
  seeks; dragging loop markers in the ruler sets the loop.
- **Clip operations**: with a lane and bar selected, placing inserts the device's current bank pattern
  as a linked 1-bar clip at that bar (empty lane only — no overlap); blocks are dragged to move, their
  right edge dragged to repeat/trim bars, deleted, duplicated, and split at a bar. `MAKE UNIQUE` clones
  a linked (or repeated owned) bar/placement into the track's owned pool; `CAPTURE PATTERN` writes the
  selected owned clip into a chosen bank slot (the round-4 editor command). Linked blocks show that they
  are linked (editing their pattern edits every instance). Every clip edit goes through one arrangement
  writer that sanitises and marks the compiled song dirty, and pushes the timeline edit undo snapshot.
- **Note editor for every track**: selecting a timeline bar and pressing `EDIT` (or double-clicking the
  block) opens that bar's note editor in place of the middle bands: the machine's existing editor — the
  303/sampler step row and gridded selection, the drum grid with its voice rows, or the poly/FM piano
  roll — bound to that bar's clip content rather than always the bank's current pattern. Left/right (or
  bar navigation keys) move between bars of the selected clip/placement. Edits go through one clip
  writer: a linked clip edits its bank pattern (and every linked instance follows); an owned clip edits
  only that owned pattern; recording changes when the session is dirty and pushes the timeline edit undo
  stack. The editor is the existing one per machine kind, not a second note editor, so the `AGENTS.md`
  one-harness/one-catalogue rules hold and every machine gets timeline note editing in the same round.
- **Timeline edit undo**: `Ctrl+Z` while the timeline or its bar editor is focused pops the timeline edit
  undo stack (snapshots of the arrangement and affected bank patterns), restoring it and republishing.
  The roll's existing per-device undo remains for edits made on the normal face; timeline-bound editing
  routes to the timeline stack so undo always matches the face in front of the player.

### Automation (song lanes in round 5, clip envelopes in round 6)

**Targets.** Add `rust/crates/acid-app/src/automation.rs` with one `AutomationTarget` catalogue and no
second list. Targets are exhaustive variants carrying `device: usize` (stable device number) and the
control: the seven tone knobs from `knobs::Knob`, `Volume`, `Pan`, `Swing`, `Mute`, the two track `Sends`
and `GlobalSends`, `SendsPre`, the track EQ bands and `EQOn`, the two track slots' three knobs, two
switches and `ON`, rack `Master` and the rack EQ bands, and the rack's two slots' knobs/switches/ON.
Each target has a value kind (`Continuous` in `0.0..=1.0`, or `Switch` as `0.0`/`1.0`), a label, a stable
serialised spelling, and **one** mapping module answering which atomic reads/writes it (derived from the
existing catalogues, exhaustive matches, no `_` arm, no `==` on catalogue enums). Categorical controls,
kit dials and actions are absent. A serialised target naming a missing device or an unknown control is
dropped by `sanitize` (the lane is removed; no panics). A track lane's target must belong to that track's device and a rack-level target lives only in `Arrangement.rack_automation`; mismatches are dropped. Clip envelopes may target only the clip device's own controls, never rack-level ones.

**Song lanes.** `TrackArrangement.automation: Vec<AutomationLane>`; `AutomationLane { target, points:
Vec<Point>, enabled: bool }`; `Point { tick: u32, value: f32, curve: Curve }`, `Curve { Hold, Linear,
Smooth }` where a point's curve shapes the segment from it to the next point. One lane per (track,
target). End values hold before the first and after the last point, so a lane covers the whole song
(disabled lanes and lanes with no points are ignored and cost nothing). `automation::evaluate(points,
tick)` is a pure function: `Hold` steps, `Linear`, and `Smooth` = smoothstep `3t² − 2t³` of the segment's normalised position (zero slope at each point); clamped values; boolean targets
step at 0.5). Lanes are edited in a lane strip on the timeline face: select/add/delete a lane from the
target catalogue, drag points (tick snapped to 1/16 (6 ticks) unless `SNAP` is off; value vertically),
add a point, delete a point, cycle a segment's curve, toggle `ON`/`OFF`; edits push the timeline edit
undo stack.

**Playback as an override on read.** The atomics stay the player's **manual base values** always.
Automation playback never writes them: the compiled song holds the lanes (song lanes per device, rack
lanes, and in round 6 the active clip's envelopes), and each block resolves effective values on the
read path only:
- The renderer builds its `Parameters` snapshot from the atomics as today, then overlays the
  automation-effective values for the device's targets (tone knobs, swing; round 6 clip envelopes too)
  at the current song tick before applying them to the machine.
- The mixer resolves the values it reads directly from atomics into its per-block strip/effect/global
  view — fader, pan, sends, sends-pre, mute, track EQ, track effect knobs/switches/ON, master, rack EQ
  and the rack's two slots — overlaying the automation-effective values for those targets from the
  reference tick. Existing engine/mixer smoothing ramps consume the resolved values unchanged.
- When no enabled lane and no clip envelope covers a target it is not automated: the resolved value is
  the atomic itself, so removing/stopping an automation or changing clips falls back to the manual
  value with no restore step. Resolution scans compiled slices and allocates nothing and takes no lock.
- So the manual base is never overwritten by playback: manual panel/MIDI moves always change the
  atomics, saves and patch loads always write the manual values even mid-playback, stopping leaves the
  knobs and patches where the player put them, and the panel's knobs show the manual base (the lanes
  are the automated value's face). While a lane overrides a target, a manual move is not heard on that
  target (Ableton read mode) unless automation recording captures it (below).
- **Precedence** (round 6 complete rule): song lane (track lane for device targets; `rack_automation`
  for rack targets) > clip envelope of the playing clip (device-local targets only) > atomic base.

**Recording automation.** With a track's `AUTO` arm and `CLIP`/`SONG` target armed and recording, a
per-frame sampler on the UI thread compares every automatable target's atomic against its last sampled
value for armed tracks; when a value changes, it writes a recorded point at the current song tick
(snapped to 1/16 = 6 ticks, or any tick with `SNAP` off; pattern source folds to the clip's one bar and clip envelopes snap to that pattern's cell grid). This catches MIDI-CC moves and
panel/MIDI-performance knob moves through the same atomics, so no write site needs a record hook.
Touch and latch modes are a face control with `TOUCH` as default: touch records only while the value is
moving and returns to the lane's existing value after a short hold; latch holds the last written value
until the next touch or pass end. A recorded move auto-creates the target's lane in `Replace` (first
touch replaces that pass's lane points) or merges in `Overdub`; recording automation snapshots the
affected lanes per pass for `UNDO REC`. While recording, accepted points are written into the working lane/envelopes and the compiled snapshot is republished each frame so the player hears the move; in touch mode the touched span replaces the lane's points and rejoins the lane's existing future at release. Boolean switches record step points when toggled. The `RACK` row's `AUTO` arm records rack-level targets under the `SONG` target only.

**Clip envelopes (round 6).** Store one-bar envelopes beside patterns rather than inside `Pattern` (so
`Pattern` stays `Copy`): each device owns a map `PatternId -> Vec<ClipEnvelope>` for its bank patterns
(in `Device` in memory, `SavedDevice.clip_automation` in the song, and the same map in saved bank
documents), and each `OwnedClip` carries its own `Vec<ClipEnvelope>`. `ClipEnvelope { target, points }`
with `Point` ticks in `0..TICKS_PER_BAR` (snapped to the pattern's cell grid unless `SNAP` is off) and targets limited to the clip device's own controls; the envelope loops once per bar wherever the clip plays
(pattern source current pattern, or a song placement of that clip). Recording with `CLIP` target +
`AUTO` arm writes into the selected pattern's envelope map (folding each bar); editing happens in an
envelope view on the selected clip/bar with the same breakpoint controls as song lanes; `UNDO REC`
includes envelope changes in the pass snapshot. Song lanes override clip envelopes for the same target;
if a clip without an envelope replaces one with an envelope for an automated target, the effective value
falls back to the atomic base value. Bank documents gain a format
version for the envelope map, and `SAVE_VERSION` bumps for `SavedDevice.clip_automation`/owned clips;
tests pin both.

## Rounds

Plans written after this design is approved, all in `plans/phase 34/` as `00-phase-34.md` plus:

1. **34.01 — Arrangement document, song playback and the timeline face.** `arrangement.rs` model,
   sanitise, compile, `SavedState.arrangement` (v34), `SongRuntime`, source switch, song playback/loop/
   seek/end, timeline face with lanes/ruler/loop/playhead and basic clip placement/move/repeat/delete.
   No recording, no note editor, no automation.
2. **34.02 — Clip record, record core and undo last record.** `RecordQueue` + timing, drum note map,
   record controller (arm, bar-line start, modes, passes, snapshots, `UNDO REC`/shortcut), `CLIP` target
   writing selected bank patterns for every machine, live monitoring for drums, notices and dirty.
3. **34.03 — Song record.** `SONG` target into arrangement owned clips, linked/repeat splitting,
   live pattern-switch capture, both-armed simultaneous recording, loop record passes, record undo
   across both targets.
4. **34.04 — Timeline editing and note editing for every track.** Clip split/duplicate/make-unique/
   capture-as-pattern, multi-bar clip operations, bar note editor binding each machine's existing editor
   to the selected bar/clip, timeline edit undo.
5. **34.05 — Song automation.** `automation.rs` target catalogue and evaluator, song lanes on tracks and
   rack lanes in the arrangement (`SAVE_VERSION` bump for the new field), override-on-read playback in
   renderer and mixer (no clip envelopes), sampler recording (touch/latch), lane editor, record undo
   for automation; saving during playback already reads the manual atomics.
6. **34.06 — Clip automation.** Envelopes beside patterns (device map, owned clips), clip-envelope
   recording/editing/playback in pattern and song sources, precedence completion, song/bank document
   and version changes. Planned now; implemented after 1–5 are green.

Each round lands with its own tests, guide page/screenshot updates, and gate run; later plans assume
earlier ones are merged.

## Tests that make it safe

- **Model units**: tick/grid conversions for all three grids; placement sanitise (overlaps, dead clip ids,
  missing devices, loop clamp); compile resolving linked/owned clips and splitting; loop-wrap and end-bar
  arithmetic; automation interpolation (hold/linear/smooth, endpoints, switches) and precedence.
- **Persistence**: v33 → v34 (and later) migration, pinned file bytes, round-trips, malformed
  arrangement/lane/target sanitised without panic; rack document writes empty arrangement; bank envelope
  format in round 6.
- **Audio**: pattern-source regression (existing bit-exact/behaviour tests unchanged); arrangement
  playback chooses the right clip per bar, changes on the bar sample, loops and stops exactly; seek lands
  on the right bar/cell; every device in song stays bar-aligned across grids; automation overrides reach the
  engine/mixer at the right tick and fall back to atomics when a lane/clip ends; a save during playback writes the manual atomic values; `no_alloc` covers song playback + automation
  with no allocations on the render path.
- **Record**: event queue timing and quantisation to the nearest cell per machine; mono/drum/poly write
  rules, lengths, accent and capacity notices; clip fold modulo bar and song bar splitting; replace vs
  overdub; each loop pass is a take and latest wins; undo last record restores exact pre-pass bytes
  (patterns, clips, placements, automation) including cancelling an in-flight pass; both-armed writes
  both targets in one pass with one undo entry; record undo is separate from edit undo; no committed
  state changes on abort.
- An edit after a pass clears record undo, so `UNDO REC` cannot restore over later edits; a zero-event
  pass leaves no undo entry and no change.
- **Live panel tests** (`tests/*_live.rs` through `draw_panel` and `tests/common`): `SONG` switch and face
  layout geometry; mode control, loop markers, playhead, seek; clip place/move/repeat/split/delete/make
  unique/capture; note editor for every `DeviceKind` binding a timeline bar, editing linked vs owned and
  bar navigation; arm keys and lamps, record start at next bar, clip/song/both passes, replace/overdub,
  `UNDO REC` key and shortcut, notices; automation lane editor and recording from simulated MIDI/knob
  changes; tips catalogue coverage for every new control (title/what ASCII, four-word titles where
  applicable); dirty flag and save/load round-trip.
- **Docs gate**: new guide page(s), `SUMMARY.md`, cross-references, `check.sh` pins and negative guards;
  screenshots per `src/img/README.md` with verified display size.

## Docs

- New guide page 30 (`30-song-and-timeline.md` next number) covering the timeline face, playing
  arrangements, clip and song recording, overdub/replace, loop record, undo last record and timeline
  editing; a follow-up page/section for automation when round 5/6 lands.
- Update `12-songs-and-demos.md` (a song now includes its arrangement), `15-keyboard.md` and
  `20-reference.md` (new keys/shortcuts/controls), `11-the-bank.md` (linked clips and save-bank with clip
  envelopes in round 6), `10-performance-row.md` if controller record interactions affect it, and
  `docs/guide/check.sh` pins/negative guards. New screenshots: timeline with clips, record armed/rolling,
  note editor on a timeline bar, automation lane and clip envelope (per `img/README.md` discipline).

## What is left to the builder

- Exact module/function names beyond the named seams above (`SongRuntime` fields, compile function
  signatures, record controller types, snapshot representation, queue capacity), following existing
  patterns; the plans fix the interfaces each round needs.
- Exact face geometry, captions, key shapes and how the timeline scroll/zoom looks at 980 × 670 (and the
  geometry tests); whether `Switch::Song` sits before `MIX` as proposed or the player prefers another
  face entry.
- Exact keyboard chords for `UNDO REC`, timeline clip operations, bar navigation and the mode/loop keys,
  chosen against the existing `shortcuts.rs` table with tips and tests.
- The precise snapshot granularity for record/edit undo (whole arrangement plus affected patterns vs
  per-track diffs) within the memory bound, and how a pass's snapshot is pruned when full.
- Which existing pattern-write call sites must mark the compiled song stale, and whether they are
  funnelled through one helper in `main`/`device` or each publication seam (the tests pin every writer).
- The exact sampled-tick edge behaviour at bar/loop wraps and how the touch-mode hold window is written,
  within the rules above.
