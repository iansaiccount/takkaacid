# 34.01 — Arrangement document, song playback and the timeline face

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "Time base and the arrangement document", "Playback source and the compiled song", "The timeline face and note editing", "Docs").

## What is wrong today

- A saved song is the rack frozen: `SavedState` has devices/banks/patches/performance, and no time axis.
  `ui::pattern_swap` swaps a device's current bank pattern on the bar line; nothing schedules patterns
  over bars, loops a range, seeks, or remembers an arrangement.
- Each `Sequencer` can only swap its pattern immediately (`set_pattern`), which changes the current
  step's bar; there is no "swap at the next bar line" for the audio thread.
- The faces are the machine face, `MIX` and `ROLL`, all in the switches row of `ui/switches.rs`.
- `SAVE_VERSION` is 33.

## Design

### Time base and model — `src/arrangement.rs`

- `pub const TICKS_PER_BAR: u32 = 96`; all grids divide 96 (16→6, 32→3, 12→8). Helpers:
  - `pub fn ticks_per_cell(grid: Grid) -> u32`
  - `pub fn tick_of_step(step: usize, grid: Grid) -> u32` — `step * ticks_per_cell(grid)`
  - `pub fn cell_of_tick(tick: u32, grid: Grid) -> usize` — nearest cell, wrapping modulo the bar:
    `((tick % TICKS_PER_BAR) * cells + TICKS_PER_BAR / 2) / TICKS_PER_BAR % cells`
- Types (derive `Clone, Debug, PartialEq`, serde `Serialize, Deserialize`; assert the JSON shape in
  tests):
  - `ClipId(pub u32)` (transparent u32) and `ClipRef::{Bank(PatternId), Owned(ClipId)}` serialised as
    `{"kind":"bank","bank":b,"number":n}` / `{"kind":"owned","id":n}` (same shape idiom as `SavedInput`).
  - `OwnedClip { pub id: ClipId, pub pattern: Pattern }`.
  - `Placement { pub start_bar: u32, pub bars: u32, pub clip: ClipRef }` (`bars >= 1`, one lane per
    track, non-overlapping, sorted by `start_bar`).
  - `TrackArrangement { pub device: usize, pub placements: Vec<Placement>, pub clips: Vec<OwnedClip> }`
    (`device` is the stable device number).
  - `Arrangement { pub tracks: Vec<TrackArrangement>, pub loop_in: u32, pub loop_out: u32, pub loop_on: bool }`
    with `Default`: no tracks, `loop_in = 0`, `loop_out = 1`, `loop_on = false`.
- `Arrangement::sanitize(&mut self, live_numbers: &[usize])`: drop tracks whose device number is not in
  `live_numbers`, drop duplicate track entries (first wins), drop dead/duplicate `ClipId`s and placements
  referencing a missing owned clip, clamp `bars >= 1`, sort tracks by `device` and placements by
  `start_bar`, resolve overlaps by keeping the earlier placement and trimming/dropping the later one,
  drop unreferenced owned clips, and ensure `loop_out > loop_in` (if not, `loop_out = loop_in + 1`). It is
  idempotent. `end_bar(&self) -> u32` is the maximum `start_bar + bars` (0 when empty).
- Accessors used by the face and later rounds:
  - `track(&self, device) -> Option<&TrackArrangement>`, `track_mut_or_insert(&mut self, device) -> &mut TrackArrangement`
  - `placement_at(&self, device: usize, bar: u32) -> Option<(usize, &Placement)>`
  - `take_device(&mut self, device: usize) -> bool` (removes a lane; used on device removal)
  - `remove_placement(&mut self, device, index) -> bool` and the basic clip ops for this round:
    `place_bank(&mut self, device, bar, PatternId) -> bool` (only an empty bar; no overlap),
    `move_placement(&mut self, device, index, to_bar) -> bool` (only onto empty bars; no overlap),
    `resize_placement(&mut self, device, index, bars) -> bool` (clamped to next placement/song; `bars >= 1`).
  All ops sanitise the arrangement; a refused op changes nothing.

### Rack ownership and lifecycle

- `Rack` gains `arrangement: Arrangement`, with `pub fn arrangement(&self) -> &Arrangement` and
  `pub fn arrangement_mut(&mut self) -> &mut Arrangement`.
  - `Rack::from_saved` / `replace_from_saved` load `saved.arrangement` (sanitised against the new device
    numbers). `replace_devices_from` (rack load) keeps lanes whose numbers survive and drops the rest.
  - Removing a device (`Rack::remove`) calls `arrangement.take_device(number)`; adding one leaves an
    empty slate. Main prints `PanelState::notice` `"removed <name> and its song lane"` when a lane was
    dropped.
  - `rack_to_saved` (rack documents) writes `Arrangement::default()`; the song snapshot path carries
    `rack.arrangement().clone()`.
- `persist::SavedState` gains `#[serde(default)] pub arrangement: Arrangement` appended after
  `performance`; `SAVE_VERSION` becomes **34** with a version note; `SavedState::sanitize` sanitises the
  arrangement with the document's device numbers. A v33 file opens with an empty arrangement.

### Compiled song and sync — `src/arrangement.rs` + `src/song.rs`

- `CompiledPlacement { pub start_bar: u32, pub end_bar: u32, pub pattern: Arc<Pattern>, pub clip: ClipRef }`,
  `CompiledTrack { pub device: usize, pub placements: Vec<CompiledPlacement> }`,
  `CompiledSong { pub tracks: Vec<CompiledTrack>, pub loop_in: u32, pub loop_out: u32, pub loop_on: bool, pub end_bar: u32 }`.
- `pub fn compile(arrangement: &Arrangement, rack: &Rack) -> CompiledSong` resolves each placement:
  - `ClipRef::Bank(id)`: if the bank's `current()` is that slot, use `device.state.pattern()` (the live
    edit surface — bank's current slot is only stashed when selection moves); otherwise
    `Arc::new(*device.bank.get(PatternBank::index_of(id)))`.
  - `ClipRef::Owned(id)`: `Arc::new(owned.pattern)`.
  - Missing device/clip is skipped. Only referenced patterns are copied; runs on the UI thread only.
- `CompiledSong::track(device)`, `placement_at(device, bar)`, `advance_bar(bar) -> Option<u32>` (wraps
  `loop_out → loop_in` when `loop_on`; `None` past `end_bar` unless looping), `start_bar() -> u32`
  (`loop_in` when looping, else 0).
- `pub struct SongSync { last_patterns: BTreeMap<usize, Arc<Pattern>>, dirty: bool }` in `src/song.rs`:
  `new()`, `mark_dirty()`, `sync(&mut self, rack: &Rack) -> bool` publishes a fresh compiled song into
  `rack.song_runtime()` when `dirty` or any device's current `state.pattern()` pointer changed since the
  last sync, then clears `dirty` and refreshes `last_patterns`. Main owns one and calls it once a frame
  before rendering; any bank load/paste/switch/song load/rack load/new calls `mark_dirty()`. Tests drive
  every writer and assert the compiled snapshot updates.

### `SongRuntime`, `SharedState` and playback

- `src/song.rs`:
  - `#[repr(u8)] pub enum PlaybackSource { Pattern = 0, Song = 1 }` (default `Pattern`) with
    `ALL`, `byte`, `from_byte`, `label` (`"PATTERN"`/`"SONG"`), `toggle`.
  - `pub struct SongRuntime` holding `ArcSwap<CompiledSong>`, `source: AtomicU8`, `playhead_tick: AtomicU64`,
    `seek_tick: AtomicU64`, `seek_gen: AtomicU64`, `finished: AtomicBool`. Methods:
    `new() -> Arc<SongRuntime>`, `publish_compiled(&self, CompiledSong)`,
    `compiled_snapshot(&self) -> Arc<CompiledSong>` (UI), `compiled_guard(&self)` (audio, no alloc),
    `source()`, `set_source(PlaybackSource)`, `playhead_tick()`, `publish_playhead(u64)` (audio/mixer
    writer), `request_seek(u64)` (bumps `seek_gen` and stores tick), `take_seek() -> Option<u64>` (one
    reader: the mixer; returns when the generation changed since the last take),
    `finished()`, `set_finished(bool)`.
- `SharedState` gains `pub song: Arc<SongRuntime>`; constructors: existing `SharedState::new`/
  `with_tempo`/`with_tempo_for` create their own `SongRuntime::new()`, and a new
  `with_tempo_song_for(kind, tempo, song)` is what `Rack::devices_for` calls so every device shares the
  rack's one runtime. `Rack` owns the `Arc<SongRuntime>` (`song_runtime()`, `song_runtime_arc()`).
  `BusState` carries `pub song: Arc<SongRuntime>` for the mixer. `SharedState::snapshot()` keeps its
  current fields; song-time parameters are added in 34.05.
- **Core sequencer**: `Sequencer` gains `pending_pattern: Option<Arc<Pattern>>` and
  `pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>)`: when running, store it pending; when
  stopped, apply immediately through `set_pattern`. At the wrap to `position == 0` inside `render`, apply
  the pending pattern before `deliver` (a grid change rescales at the boundary through the existing
  `set_steps_per_bar` path). `set_pattern` clears pending; `start_at`/`stop` clear pending. Forward
  `set_pattern_at_bar` through `Engine`, `Drums`, `Sampler`/`PolySampler` (shared sampler base), `Fm`
  and the renderer's exhaustive `Machine` match. Core tests pin: swap lands only on the bar line (not
  mid-bar), a grid change takes effect at the bar, stop/restart clears a pending swap.
- **Renderer** (`AudioRenderer`):
  - Field `song: Arc<SongRuntime>` (cloned once at construction — never per block), plus song state
    `song_bar`, `song_armed_bar: Option<u32>`, `song_seek_step: Option<usize>`, and the last scheduled
    `(bar, Arc<Pattern>)`.
  - `pub fn song_seek(&mut self, tick: u64)` (mixer calls on every slot when `take_seek` fires), and
    `pub fn song_tick(&self) -> Option<u64>` / `pub fn song_finished(&self) -> bool` for the mixer to
    publish.
  - In `render_mono`, branch on `self.song.source()`:
    - `Pattern`: exactly today's code path (`state.pattern()` sync, `settle_transport` as now).
    - `Song`: `settle_transport` seeds from the seek/playhead on a start out of Stopped (bar =
      `tick / TICKS_PER_BAR`, step from the cell of `tick % TICKS_PER_BAR` in the bar's clip grid);
      on Paused→Playing keep the bar/step; on stop reset for the next start. Set the machine pattern for
      the current bar's clip (or `Pattern::empty_in(Grid::Sixteenth)` when the bar has no placement)
      before starting. Before each running block schedule the **next** bar's clip with
      `set_pattern_at_bar` when `advance_bar` says so (an empty pattern past `end_bar` with
      `finished = true`). When `machine.bar_line()` reports a wrap, advance `song_bar` per
      `advance_bar`, schedule the following bar, and compute the published tick
      `bar * TICKS_PER_BAR + tick_of_step(position, grid)`. A seek while running re-seats the machine on
      the new bar's clip at the seek's cell on the next block (`set_pattern` + `start_later`), without
      stopping the transport. Never follow `state.pattern()` while source is Song; resync to it when the
      source returns to Pattern.
  - Every device shares the transport, tempo and bar-line alignment, so bars agree; the mixer's
    reference slot (index 0) publishes `SongRuntime::publish_playhead`/`set_finished`.
- **Mixer** (`Mixer::render`): once per block, `let seek = published.song.take_seek();` and for every
  slot call `renderer.song_seek(seek)`; after rendering slot 0, read `song_tick()` and publish the
  playhead, and propagate `song_finished()`. Nothing allocates or locks; `tests/no_alloc.rs` gains a
  song-playback case.
- **Main**: when the playback source switches, stop the transport, `runtime.set_source(next)`, and
  `request_seek` the start bar tick (`loop_in * 96` when looping, else 0). When `runtime.finished()`
  while playing in Song source: stop the transport, clear `finished`, and reset the playhead to the start
  bar tick. On `PLAY` in Song source with no seek, start from the current playhead; `STOP` requests the
  start tick; `PAUSE` leaves it. `SongSync::sync` runs each frame.

### The timeline face — `src/ui/timeline.rs`

- `ui/switches.rs` gains `Switch::Song` (`SONG`), live, applies to every face, in `ALL` between `Roll`
  and `Mix`. Update the switch tests/counts (`ALL` length and `shown` lengths) and any layout tests that
  assume the old key count. `actions` gains a timeline toggle that closes `mixer`/`roll` and ends a roll
  session; `actions::mix`/roll close `panel.timeline`. Opening/closing keeps `panel.timeline` mutually
  exclusive with `panel.mixer`/`panel.roll`.
- `PanelState` gains `pub timeline: bool`, `pub timeline_view: timeline::View`,
  `pub timeline_request: Option<timeline::Request>`.
  - `View { pub arrangement: Arc<Arrangement>, pub source: PlaybackSource, pub playing: bool, pub playhead_tick: u64, pub lanes: Vec<LaneMirror>, pub selected_device: Option<usize>, pub selected_bar: u32, pub scroll_bar: u32 }`,
    `LaneMirror { pub device: usize, pub name: String, pub current: PatternId }`. Main fills
    `arrangement`, `source`, `playing`, `playhead_tick`, `lanes` each frame/on change; the panel owns
    `selected_device`, `selected_bar`, `scroll_bar`.
- `timeline::Request` (this round; later rounds extend it):
  `Seek(u64)`, `SetSource(PlaybackSource)`, `ToggleLoop`, `SetLoop { start: u32, end: u32 }`,
  `Place { device, bar }` (current bank pattern), `Move { device, index, to_bar }`,
  `Resize { device, index, bars }`, `Delete { device, index }`.
  `pub fn apply(rack: &mut Rack, panel: &mut PanelState, request: Request) -> bool` applies it (editing
  `rack.arrangement_mut()`, marking dirty/`song_dirty`, updating the mirror and runtime source/seek,
  stopping the transport on a source change) and is what `main` drains and tests call. A refusal leaves
  state unchanged.
- Face: takes `layout::roll_area(l.roll_area)` (five middle bands). Header strip: source control showing
  `PATTERN`/`SONG`, `LOOP` on/off key, bar readout, plus (later rounds' reserved cells) the timeline
  keys; bar ruler with bar numbers, loop `IN`/`OUT` markers and draggable loop handles, and the playhead
  at `playhead_tick`; one lane row per device in `lanes` showing its placement blocks (pattern id or
  `OWNED` marker, linked vs owned styling, repeat extent), selected lane/bar highlight; a selected-lane
  band listing the bar's placements and basic `DELETE` key. Clicking the ruler seeks to that bar; dragging
  the loop markers sets the loop (snapped to bars); clicking a placement selects it; drag moves a block
  (and bar) to another bar, the right edge resizes repeats, and `DELETE` (face key and keyboard) deletes
  the selected placement. Horizontal wheel scrolls `scroll_bar`; fixed bar width. Geometry helpers with
  tests at 0.65×/1×/1.6×: `timeline_area`, `header_rect`, `source_cell`, `loop_cell`, `bar_readout`,
  `ruler_rect`, `bar_rect(bar)`, `lane_rect(index, count)`, `clip_rect(placement)` — all inside the
  area, non-overlapping, lane count derived from `MAX_DEVICES`.
- Tips: add `Control` entries for new controls this face shows (`SongFace` for the switch, timeline
  source/loop/seek instructions) with ASCII titles and what-text; extend the tips catalogue coverage tests.
- A bar with no placements plays silence when the song source reaches it; an empty song (`end_bar == 0`)
  plays silence and, unlooped, stops immediately on hitting the end.

## Files and interfaces

- Create `rust/crates/acid-app/src/arrangement.rs` (model, sanitise, tick helpers, basic clip ops,
  `compile`, compiled types) and `rust/crates/acid-app/src/song.rs` (`PlaybackSource`, `SongRuntime`,
  `SongSync`); declare both `pub mod` in `src/lib.rs`.
- Create `rust/crates/acid-app/src/ui/timeline.rs` (`View`, `LaneMirror`, `Request`, `apply`, face drawing,
  geometry helpers); declare in `src/ui/mod.rs`; modify `src/ui/switches.rs`, `src/ui/actions.rs`,
  `src/ui/dispatch.rs` (timeline keys), `src/ui/tips.rs`, `src/ui/mod.rs` (face state, draw branch,
  `timeline` toggle), `src/ui/layout.rs` if a shared helper is needed.
- Modify `rust/crates/acid-core/src/sequencer.rs` (`set_pattern_at_bar`, pending apply); forward through
  `engine.rs`, `drums.rs`, `sampler.rs`, `fm/…`; modify `src/audio/renderer.rs` and `src/audio/mixer.rs`.
- Modify `src/device.rs` (`Rack` arrangement + runtime ownership/accessors, lifecycle hooks,
  `GlobalMix`/`BusState` song field), `src/state.rs` (`SharedState::song`, constructors),
  `src/persist.rs` (`SavedState.arrangement`, `SAVE_VERSION = 34`, sanitise, rack doc default),
  `src/main.rs` (drain `timeline_request`, `SongSync`, source/seek/finished handling, refresh mirror,
  notices on removal/lane drop, `rack_to_saved` default arrangement), `src/rack_recall.rs`/`src/demo.rs`
  where documents/racks replace devices.
- Tests: new `tests/arrangement.rs` (model, sanitise, ticks, compile, sync); new
  `tests/song_playback.rs` (renderer/mixer song playback, loop, seek, end, alignment, source switch);
  new `tests/timeline_live.rs` (`draw_panel` face geometry, mouse seek/loop/clip ops, requests, switches,
  tips); extend `tests/persist.rs`, `tests/no_alloc.rs`, core sequencer tests, `tests/device_card_live.rs`
  or other counts broken by `Switch::Song`.

## Tests

- `arrangement.rs` unit tests:
  - `ticks_divide_every_grid_exactly`: 16→6, 32→3, 12→8; `tick_of_step`/`cell_of_tick` round-trip on
    bar boundaries and nearest-cell ties (tick 95 on 16 grid wraps to cell 0); grid-change cells.
  - `sanitize_is_idempotent_and_repairs_a_hand_edited_document`: missing-device tracks dropped, duplicate
    tracks/ClipIds dropped, dead owned refs dropped, unreferenced clips dropped, bars clamped, overlaps
    trimmed earlier-wins, loop_out forced above loop_in; running twice equals once; JSON round-trip and
    wire shape (`ClipRef` tags) pinned.
  - `basic_clip_ops_refuse_overlap_and_trim_at_neighbours`: place on empty bar; place on occupied bar
    refused; move onto occupied refused; resize clamped at next placement; delete; each op sanitised.
  - `compile_resolves_linked_owned_and_the_live_current_pattern`: bank slot not current uses bank copy;
    current slot follows `SharedState::pattern()` after an edit; owned clip uses pool pattern; placement
    spans and `end_bar`; missing device/clip skipped.
  - `sync_republishes_on_arrangement_bank_and_live_pattern_changes`: `SongSync` publishes after
    `mark_dirty` and when a device's current pattern pointer changes; no publication when nothing moved.
- Core tests (`sequencer.rs`): `a_pending_pattern_swap_lands_on_the_bar_line` (delay 1 step vs full bar;
  listener/performer observes old pattern until wrap then new), `a_pending_grid_change_rescales_at_the_bar`,
  `stop_and_start_clear_a_pending_swap`.
- `tests/persist.rs`: `SAVE_VERSION == 34`; v33 document loads with empty arrangement; arrangement
  round-trip with linked and owned placements; malformed arrangement sanitised (missing device, overlap,
  bad loop) on load; rack document writes empty arrangement; migration message notes 34.
- `tests/song_playback.rs` (build a `Rack` with devices and a runtime; render through the mixer/audio
  harness as existing transport tests do): song source plays the linked pattern of bar 0 then the linked
  pattern of bar 1 on the exact bar sample; a bar with no placement is silent; an owned clip plays its
  pattern; loop `[1,3)` wraps at bar 3 to bar 1 and repeats; unlooped song releases and sets `finished`
  at `end_bar`; seek while stopped starts on the requested bar/cell; seek while playing lands on the
  requested bar without stopping; every device stays bar-aligned when grids differ (16 vs 32 vs 12);
  switching source back to `Pattern` plays the bank current pattern and is sample-identical to a
  pattern-source control run; published playhead tick advances per bar/step; pattern-source control run
  unchanged bit-for-bit.
- `tests/no_alloc.rs`: song playback (clip scheduling, bar swap, loop, seek) allocates nothing in the
  render path.
- `tests/timeline_live.rs`: `SONG` switch shown on every face, toggles the timeline face and closes
  mixer/roll; geometry at 0.65/1/1.6× (header/ruler/lanes/clips inside the middle bands, lanes equal
  height, 4·lane height fits); painted text includes bar numbers, `PATTERN`/`SONG`, `LOOP`; click ruler
  seeks (request contains tick); drag loop markers sets loop; click `LOOP` toggles; place a clip via the
  face request applies to the rack arrangement; drag a block moves it, right-edge drag resizes, delete
  removes; a refusal leaves arrangement and dirty unchanged; source key request changes runtime source
  and stops transport; timeline tips present and ASCII; main-filled mirror refresh doesn't clobber local
  selection/scroll.
- Guide: `docs/guide/check.sh` pins new face facts (`SONG` face, `PATTERN`/`SONG`, `LOOP`, seek) and
  guards retired counts ("eight switches" if any); `img/README.md` row and screenshot `timeline.png`
  taken per its procedure (fresh data dir, verified 2000×1400 display and 1960×1340 window, parked
  pointer, killed app/Xvfb).

## Tasks

1. **Arrangement model and helpers.** Add `arrangement.rs` with the tick helpers, types (serde), default,
   sanitise, accessors and basic clip ops; add unit tests. Commit.
2. **Compile and sync.** Add compiled types, `compile`, `SongSync` in `arrangement.rs`/`song.rs`; add
   `Rack` arrangement ownership, lifecycle hooks and accessors; add tests. Commit.
3. **Persistence v34.** Add `SavedState.arrangement`, bump `SAVE_VERSION` to 34, update sanitise/upgraded
   and rack-document default and every `SavedState` build/load path; extend `tests/persist.rs`; run
   `cargo test -p acid-app --test persist`. Commit.
4. **Bar-line pattern swaps in core.** Add `Sequencer::set_pattern_at_bar` and forwarding through every
   machine; add core tests. Commit.
5. **Runtime and playback.** Add `PlaybackSource`, `SongRuntime`, `SharedState`/`BusState`/`Rack`
   plumbing; implement renderer song play (start/seek/loop/end/source switch), mixer seek/playhead/
   finished wiring and main's source/seek/finished drains; add `tests/song_playback.rs` and a
   `no_alloc` case. Commit.
6. **Timeline face and wiring.** Add `ui/timeline.rs`, `Switch::Song`, face toggle/actions, requests and
   `apply`, geometry/painting/tips; wire `main`'s drain, `SongSync` and mirror fill; add
   `tests/timeline_live.rs` and update switch/action tests. Commit.
7. **Guide and gates.** Add guide page 30 and `SUMMARY.md` entry, update `12-songs-and-demos.md`,
   `15-keyboard.md`, `20-reference.md`, `check.sh` pins/guards, `img/README.md` and the timeline
   screenshot; run all gates and record Progress. Commit.

## Non-goals

- No recording, undo-record, note editor or automation (34.02–34.06).
- No clip-envelope or tempo automation; no arrangement markers/sections; no audio export.
- No zoom control; no drag-to-create non-bank clips yet (owned clips exist for later rounds and loaded
  documents).
- No change to pattern-source playback, pattern-swap UI timing or existing device sound.

## Progress

- [x] Task 1: arrangement model and helpers — `arrangement.rs` ticks, model, serde, sanitise, basic ops; tests 5/5.
- [x] Task 2: compile and sync — compiled song, `SongSync`, Rack arrangement ownership/lifecycle; tests.
- [x] Task 3: persistence v34 — `SavedState.arrangement`, migration/sanitise, rack docs empty; persist 129/129.
- [x] Task 4: bar-line pattern swaps in core — `Sequencer::set_pattern_at_bar` forwarded through every machine; core tests 3/3.
- [x] Task 5: runtime and playback — `SongRuntime`, SharedState/BusState/Rack plumbing, renderer/mixer song play/seek/loop/end, main finished/stop handling; song_playback 8/8, no_alloc 6/6.
- [x] Task 6: timeline face and wiring — `Switch::Song`, `ui/timeline.rs` face/geometry/requests/apply, main drain/mirror, dispatch Delete; timeline_live 10/10, guide check ok.
- [x] Task 7: guide and gates — page 30, SUMMARY, check.sh pins; screenshot deferred to phase-34 docs pass (no image reference added). `cargo check --all-targets` and targeted suites green; full workspace gates run at phase close.

- Branch review (fresh subagent, `.superpowers/review-34.md`, 2026-12-18): fixed the failing
  `tests/learn_live.rs` switch count (10), kept automation-only tracks in `Arrangement::tidy`, fixed
  `04-the-face.md`/`22-the-drum-machine.md` switch-row prose, added the v35 migration note in
  `persist.rs`, and recorded the remaining finding: the device-removal "and its song lane" notice
  (`Rack::remove` currently does not report whether a lane was dropped) is still open. Screenshots
  (`switches.png`/timeline) remain deferred to the docs pass and the stale image row is still open.

- Final review mop-up (fresh subagent, `.superpowers/review-34-final.md`):
  device removal now cancels an open bar edit, resets record state, marks SongSync dirty, and prints
  `removed <name> and its song lane` when the lane existed (`main::ConfirmRemove`); timeline lane rows
  are click-selectable and ruler clicks no longer reset the selected device; all header cells share a
  derived offset chain with an all-keys non-overlap test at 0.65/1/1.6; clip blocks label owned clips
  `OWNED` with a distinct fill; `DUP` docs/tip now state immediate-end/refuse; guide 15-keyboard was
  repaired and `check.sh` gained negative guards for the old record/switch claims plus `Ctrl+Backspace`.
  Screenshots remain deferred to the docs pass (no page references a missing image).
