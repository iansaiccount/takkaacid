# 34.06 — Clip automation

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "Clip envelopes (round 6)", "Automation (song lanes in round 5, clip envelopes in round 6)", "Tests that make it safe").

## What is wrong today

- 34.05 added song automation lanes (`TrackArrangement.automation`, `Arrangement.rack_automation`) and
  override-on-read playback in song source only. There are no clip envelopes: a pattern or owned clip
  cannot carry a one-bar looping automation lane, and pattern-source playback ignores automation.
- `Device` has no per-slot envelope map; `OwnedClip` has no envelopes; `SavedDevice`/`BankDocument`
  have no clip-automation fields (`SAVE_VERSION` is 35); bank loads have no envelope remap.
- `automation::device_overrides`/`strip_overrides` know only song lanes; renderer/mixer supply no clip
  context. `AUTO` + `CLIP` records nothing (34.05 non-goal).
- The timeline face has song-lane editing but no envelope view for a selected bar's clip.

## Design

### Envelope types, sanitise and precedence — `src/automation.rs`

- `pub struct ClipEnvelope { pub target: AutomationTarget, pub points: Vec<AutomationPoint> }` (no
  `enabled` flag; an envelope with no points is ignored like a lane). Ticks are `0..TICKS_PER_BAR`
  (stored as `tick % TICKS_PER_BAR`, wrapping on sanitise); evaluation reuses `evaluate` on the
  bar-relative clip tick.
- `pub fn sanitize_envelopes(envelopes: &mut Vec<ClipEnvelope>, device: usize, live_numbers: &[usize])`:
  drop envelopes whose target is rack-level (`target.device() != Some(device)`) or names a missing
  device; drop duplicate targets (first wins); sort points by tick, wrap ticks modulo `TICKS_PER_BAR`,
  dedupe equal ticks (last wins), drop non-finite values, clamp values `0.0..=1.0`. Empty-point
  envelopes are preserved for editing but ignored by evaluation.
- `AutomationTarget::with_device(self, device: usize) -> Option<AutomationTarget>` — returns the same
  control re-addressed to `device` for device targets, `None` for rack targets; used for bank-file
  remap and tests.
- `pub struct ClipContext<'a> { pub envelopes: &'a [ClipEnvelope], pub tick: u32 }` (`tick` is the clip-relative `0..96` tick; the resolve functions' own `tick` argument stays the song tick for lanes); change the three
  resolve functions from 34.05 to take it:
  - `pub fn device_overrides(song: Option<&CompiledSong>, clip: &ClipContext<'_>, device: usize, tick: u32) -> DeviceOverrides`
  - `pub fn strip_overrides(song: Option<&CompiledSong>, clip: &ClipContext<'_>, device: usize, tick: u32) -> StripOverrides`
  - `pub fn rack_overrides(song: Option<&CompiledSong>, tick: u32) -> RackOverrides` (no clip context;
    envelopes are device-local).
  Per target: enabled non-empty **song lane** (when `song` is `Some`, i.e. song source) > non-empty
  **clip envelope** in `clip.envelopes` > `None` (atomic base). Song source passes
  `Some(&compiled)`; pattern source passes `None` so no song lanes apply. `clip.tick` is always
  `clip_tick % TICKS_PER_BAR` and `clip.envelopes` is empty when the playing clip has none, so the same
  exhaustive routing applies. Tests: song lane wins over envelope for the same target; envelope applies
  when the lane is absent/disabled/empty; no envelope → base; rack targets ignore envelopes.

### Storage and compile — `src/device.rs`, `src/arrangement.rs`, `src/song.rs`

- `Device` gains `pub clip_automation: BTreeMap<usize, Vec<ClipEnvelope>>` keyed by flat bank slot
  (`PatternBank::index_of`), with accessors `clip_envelopes(&self, slot: usize) -> &[ClipEnvelope]`,
  `set_clip_envelopes(&mut self, slot: usize, envelopes: Vec<ClipEnvelope>)`, `clip_envelopes_mut`.
  - Initialised empty for new/demo devices; populated from `SavedDevice.clip_automation` on song/rack
    load; `load_bank` replaces the map from the bank document (remapped, below) so old slots' envelopes
    do not stay on new patterns; `Device::adopted`/`from_saved` carry it.
- `OwnedClip` (`arrangement.rs`) gains `#[serde(default)] pub envelopes: Vec<ClipEnvelope>`; all
  constructors/tests updated. `Arrangement::sanitize` calls `sanitize_envelopes` for each owned clip
  using its track's device number (dropping envelope targets for missing/mismatched devices).
- `CompiledPlacement` gains `pub envelopes: Arc<Vec<ClipEnvelope>>`: resolved at compile from the
  device's slot map for `ClipRef::Bank(id)` (empty shared `Arc` when none) or the owned clip's
  envelopes; `SongSync` recompiles on arrangement, bank and clip-automation changes (main marks dirty on
  any device clip-automation write, bank load, selection change when compile depends on current slot
  live pattern? compilation copies envelopes from the device map, independent of live pattern content).
- **Pattern-source active envelopes**: `SharedState` gains `pub clip_envelopes: ArcSwap<Vec<ClipEnvelope>>`
  (or `ArcSwap<ClipEnvelopeSet>` holding the slot + list) published by a helper `publish_clip_envelopes`
  whenever the device's current bank slot, its envelope map, or a bank load changes. `SongSync::sync`
  (main) updates it for every device each time the current slot/envelopes change (pointer/equality
  compare) — pattern source never reads the compiled song, so this is its envelope source.
  `SongSync` also marks compiled dirty when envelopes change so song placements see edits.

### Playback in both sources — `src/audio/renderer.rs`, `src/audio/mixer.rs`

- **Renderer** (`render_mono`):
  - Song source: build `ClipContext` from the current bar's compiled placement
    (`envelopes.as_slice()`, `tick = song_tick % TICKS_PER_BAR`); resolve
    `device_overrides(Some(&compiled), &clip, device, song_tick)` as in 34.05.
  - Pattern source: build `ClipContext` from `self.state.clip_envelopes.load()` and
    `tick = arrangement::tick_of_step(self.machine.position(), current pattern grid)`;
    resolve `device_overrides(None, &clip, device, tick)` and apply to `params` when the context is
    non-empty (if empty, skip as today; no behavior change for patterns without envelopes). Move the
    override application after `state.snapshot()` in both branches; the guard/clone rules keep the
    audio path allocation-free and lock-free.
  - `Parameters::apply_overrides` remains the one knob application mapping.
- **Mixer**: supply the clip context per slot — in Song source, the compiled placement at the
  reference/current tick (device's placement at bar `tick / TICKS_PER_BAR`, envelope slice, tick
  `% TICKS_PER_BAR`); in Pattern source, each slot's `state.clip_envelopes` guard and
  `tick_of_step(position, pattern grid)` — to `strip_overrides`/`resolved values` from 34.05. Rack
  overrides stay `rack_overrides(Some(&compiled), tick)` in Song source and `None`/base in Pattern
  source. When the active placement changes to a clip with no envelope for a target, the resolved
  value falls back to the atomic (34.05's `None` path, no restore step). With no envelopes/lane the
  audio is bit-identical to 34.05.
- `tests/no_alloc.rs` adds pattern-source and song-source clip-envelope render cases.

### Recording clip envelopes — `src/record.rs`, `src/automation.rs`

- `automation::Recorder` (34.05) extends to clip targets: when `targets.clip` is armed (and the track's
  `AUTO` arm is on), sample the same `read_base` changes during a recording pass in **either** source
  (Pattern source clip record; Song source both-armed or clip-only) and write them into the armed
  device's **selected bank slot** envelope map (`Device.clip_automation[bank.current()]`), folding the
  tick modulo `TICKS_PER_BAR` and snapping to the pattern's cell grid (`ticks_per_cell(pattern.grid)`)
  when `controls.snap`, else any tick in `0..TICKS_PER_BAR`. Touch/latch rules and
  `TOUCH_HOLD_TICKS` are the same as 34.05, applied against the bar-relative tick; Replace replaces
  points in the touched span, release inserts a point returning to the envelope's prior/carried value
  (or base). Pattern source tick comes from the device's published position; Song source from the
  absolute playhead tick.
- `RecordSnapshot` gains device envelope snapshots (`pub clip_envelopes: Vec<ClipEnvelopeSnapshot { device, slot, envelopes }>`)
  alongside banks/arrangement; `session_base` captures them too. Replace pass reset restores armed
  devices' selected-slot envelope maps alongside patterns/arrangement on the pass's first write;
  `UNDO REC` restores both (owned clip envelopes ride in the arrangement snapshot). A zero-event pass
  changes nothing. Record writes refresh `SharedState.clip_envelopes` (so pattern-source playback hears
  the move) and mark `SongSync` dirty.
- With both `CLIP` and `SONG` targets armed, one control move writes the clip envelope (folded) **and**
  the song lane (absolute) in the same pass and one snapshot/undo entry. `AUTO` + neither target still
  records nothing. Manual envelope edits clear record undo and route through `SongEdit` undo
  (`EditSnapshot` extended to hold device envelope maps so undo restores them).

### Envelope view and persistence — `src/ui/timeline.rs`, `src/persist.rs`

- Timeline face selected-bar band gains `ENV` (opens the envelope view for the selected bar's clip):
  reuses the lane-list/breakpoint-strip components from 34.05 (extract shared helpers in
  `ui/timeline.rs` rather than copy geometry) with a one-bar horizontal axis (`0..TICKS_PER_BAR`) and
  the target picker restricted to the clip device's own controls (excluding rack targets and existing
  envelopes). Editing targets: a linked placement edits the device slot's envelope map
  (`Device.clip_automation[slot]`); an owned placement edits `OwnedClip.envelopes`. Both are reached
  through `SongEdit` with an undo snapshot.
- `timeline::Request` additions (all keyed by the selected bar's clip so `SongEdit` resolves the
  linked/owned store): `AddClipLane { device, bar, target }`, `DeleteClipLane { device, bar, index }`,
  `ToggleClipLane { device, bar, index }`, `AddClipPoint { device, bar, lane, tick, value }`,
  `MoveClipPoint { device, bar, lane, point, tick, value }`,
  `DeleteClipPoint { device, bar, lane, point }`,
  `CycleClipCurve { device, bar, lane, point }`, `SetClipEnvView(bool)`. `main`/`SongEdit` apply via
  `automation::set_point`/`move_point`/`remove_point`, `sanitize_envelopes`, mark dirty, republish
  compiled song + `SharedState.clip_envelopes`, refresh mirror, `note_manual_edit`.
- Face: `ENV` key toggles the view; `CURVE`, `DELETE`, `SNAP` and drag/click behave as in 34.05 with
  tick domain 0..96; own geometry helpers and live tests at 0.65×/1×/1.6×; new tips for `ENV` and
  clip-envelope controls.
- Persistence:
  - `SavedDevice` gains `#[serde(default)] pub clip_automation: Vec<SavedClipEnvelopes>` where
    `SavedClipEnvelopes { slot: u8, envelopes: Vec<ClipEnvelope> }` (slot 0..=63; sorted; duplicates
    repaired). `SavedState`/rack documents carry it on every device; `SavedState::sanitize` validates
    slots/targets against the device number (dropping mismatched targets/envelopes) and `OwnedClip`
    envelopes inline in the arrangement.
  - `BankDocument` gains `#[serde(default)] pub clip_automation: Vec<SavedClipEnvelopes>` (update `BankDocument::of` and its save/load callers to carry it); saving a
    bank writes the device's slot map (with its device numbers); loading a bank into a device remaps
    every envelope target through `AutomationTarget::with_device(destination_device_number)` (any
    rack-level targets are already absent) and installs the map; bank tests cover writing on device 2
    and loading onto device 1.
  - `SAVE_VERSION` becomes **36** with a version note; v35 files/banks load with no clip automation;
    tests pin migration, song/rack/bank round-trips, remap, sanitised malformed documents and old
    bench/song fixtures unchanged otherwise.

## Files and interfaces

- Modify `rust/crates/acid-app/src/automation.rs` (`ClipEnvelope`, `ClipContext`,
  `sanitize_envelopes`, `with_device`, extended resolve functions, `Recorder` clip target,
  `ClipEnvelopeSnapshot`).
- Modify `src/device.rs` (envelope map + accessors, `load_bank`/adopt/from_saved wiring),
  `src/arrangement.rs` (`OwnedClip.envelopes`, sanitize, compile placement envelopes),
  `src/state.rs` (`SharedState.clip_envelopes` + publish helper), `src/song.rs`/`src/main.rs` (publish
  current envelopes, `SongSync` dirty on envelope changes, save/load paths, bank save/load remap),
  `src/audio/renderer.rs` + `src/audio/mixer.rs` (clip contexts in both sources),
  `src/record.rs` (snapshots/Replace/undo, recorder clip writes, publish), `src/song_edit.rs` (edit
  snapshot envelope maps, clip envelope ops/undo), `src/ui/timeline.rs` (`ENV` view/reuse lane widgets,
  requests), `src/ui/tips.rs`, `src/persist.rs` (`SAVE_VERSION = 36`, `SavedClipEnvelopes`, bank
  document field, sanitize/migrations).
- Tests: new `tests/clip_automation.rs` (eval/precedence/persistence-independent units), extend
  `tests/automation_audio.rs` (pattern+ song source envelopes, precedence, fallback),
  `tests/record.rs` / `tests/song_record.rs` (clip-envelope record/touch/latch/replace/both targets/
  undo), `tests/persist.rs` (v36, bank remap, song/rack round-trip, malformed), new
  `tests/clip_automation_live.rs` (`ENV` view/picker/points/undo/geometry/tips), `tests/no_alloc.rs`.
- Guide: page 30 automation section extended with clip envelopes in pattern and song playback,
  precedence and the `ENV` view; `11-the-bank.md` (a saved bank carries clip envelopes and remaps on
  load); `12-songs-and-demos.md`, `20-reference.md`, `check.sh` pins, envelope screenshot per
  `img/README.md`.

## Tests

- `automation.rs` unit tests:
  - `clip_envelope_evaluates_on_the_bar_and_wraps`: points at 0/48/95 evaluate within 0..96 with
    endpoint hold; `tick % 96` wrapping; sanitize wraps ticks, sorts/dedupes/clamps/clamps NaN, drops
    rack/other-device targets; duplicate halves first wins; empty envelope ignored by evaluation.
  - `with_device_remaps_device_targets_and_refuses_rack_targets`.
  - `precedence_is_song_lane_then_clip_envelope_then_base`: same target in lane+envelope → lane value;
    disabled/empty lane → envelope; no envelope → `None` (base); target only in envelope for another
    device → `None`; rack target ignores envelope.
- `tests/clip_automation.rs` / `tests/automation_audio.rs`:
  - `pattern_source_plays_the_current_patterns_clip_envelope`: pattern source (no song) with an
    envelope on cutoff/volume changes output/parameters at the envelope tick while the atomic stays
    manual; switching to a bank slot with no envelope falls back to the atomic; a pattern with no
    envelope renders bit-identically to before.
  - `song_source_plays_placement_envelopes_and_lanes_override_them`: linked placement plays its bank
    slot envelope; owned placement plays its own envelope; different placements with different
    envelopes; a placement with none falls back; a song lane for the same target overrides the
    envelope; paused/stopped uses base; changing bar to a clip without the envelope falls back within
    one block.
  - `mixer_volume_envelope_and_rack_lane_coexist`: envelope on a strip's volume changes resolved gain
    in pattern and song source; rack lane master still applies; atomics unchanged; save during playback
    writes manual values.
  - `no_alloc` includes pattern-source and song-source envelope playback and lane precedence.
- `tests/record.rs` / `tests/song_record.rs`:
  - `clip_target_automation_records_into_the_selected_pattern_envelope`: Pattern source `CLIP` +
    `AUTO` arm, change a knob → device slot envelope map gets snapped points in 0..96; notes and
    automation in one pass; zero moves creates no envelope; Pattern source touch release rejoins
    envelope at the release tick.
  - `song_source_clip_automation_folds_bars_and_both_targets_write_lane_and_envelope`: change a knob
    over two bars → clip envelope folded into one bar; same pass with `SONG` also armed writes the song
    lane; one undo restores device envelopes, arrangement lane, banks and owned clip envelopes.
  - `replace_pass_resets_envelopes_from_session_base_and_latch_holds`: Replace first write restores
    selected-slot envelope map from `session_base`; Overdub accumulates; latch holds last value;
    in-flight cancel/undo restores exact previous map.
  - `manual_clip_envelope_edit_clears_record_undo_and_edit_undo_restores_envelopes`.
- `tests/persist.rs`: `SAVE_VERSION == 36`; v35 song/bank loads without clip automation; song and rack
  round-trip device slot map + owned clip envelopes with pinned JSON; malformed slots (duplicates, out
  of range, wrong device target) repaired; bank document save/load remaps targets from device 2 to 1
  and back; rack document still writes empty arrangement; bank doc fixtures.

- `tests/clip_automation_live.rs`: `ENV` key opens the envelope view on the selected bar; picker lists
  only that device's targets (no rack targets, excludes existing); add lane/edit/delete/toggle; add/
  drag/delete point; curve cycle; `SNAP` snaps to the pattern's cell grid and off leaves any tick;
  linked bar edits the slot map while owned bar edits `OwnedClip.envelopes` (both drawn);
  `Ctrl+Z`/timeline undo restores; geometry at 0.65×/1×/1.6×; tips coverage; `BACK`/timeline controls
  still work; a pattern-mode bank load replaces envelopes and the view reflects it.
- Guide/check.sh as above.

## Tasks

1. **Envelope types, sanitise and precedence.** Add `ClipEnvelope`, `ClipContext`, `with_device`,
   `sanitize_envelopes`, extend resolve functions; unit tests. Commit.
2. **Storage and compile.** Add `Device.clip_automation`/accessors, `OwnedClip.envelopes`, compile
   envelopes, `SharedState.clip_envelopes` + publish, `SongSync` dirty wiring; tests. Commit.
3. **Playback in both sources.** Renderer and mixer clip contexts in song and pattern sources, fallback
   and lane precedence; audio + `no_alloc` tests; pattern renders unchanged without envelopes. Commit.
4. **Recording and undo.** Extend `Recorder`, `RecordSnapshot`, Replace reset, both-target writes and
   `SongEdit` envelope edits/undo/publish; extend `tests/record.rs`/`tests/song_record.rs`. Commit.
5. **Persistence v36 and bank documents.** Add `SavedClipEnvelopes`, `SavedDevice`/`BankDocument`
   fields, remap on bank load, bump `SAVE_VERSION = 36`, sanitize/migrations; extend `tests/persist.rs`.
   Commit.
6. **Envelope view and face.** Add `ENV` view, shared lane widgets, clip-envelope requests, picker,
   geometry/tips, main routing; add `tests/clip_automation_live.rs`. Commit.
7. **Guide and gates.** Update guide page 30/11/12/20, `check.sh`, image README/screenshot; run all
   gates and record Progress. Commit.

## Non-goals

- No multi-bar clip envelopes (one bar loops with the clip); no automation of categorical controls,
  drum kit-voice dials, rack targets in clip envelopes, or tempo.
- No freehand envelope drawing between points; no automation of actions/transport.
- No change to arrangement song lanes' meaning or to the pattern/timeline UI beyond the `ENV` view.
- No saved panel view state (`ENV`/selection/scroll transient); no new Save/Format versions beyond 36
  and the serialized fields described.

## Progress

- [x] Task 1: `ClipEnvelope`/`ClipContext`/`ClipEnvelopeSnapshot`, `AutomationTarget::with_device`,
  `sanitize_envelopes`, exhaustive routing helpers and clip-aware resolver signatures (`Option<&CompiledSong>`
  + `ClipContext`, song lane > clip envelope > base, no allocation in the audio path). Tests in
  `tests/clip_automation.rs` cover wrapping/evaluation, remap, precedence and empty envelopes.
- [x] Task 2: `Device.clip_automation` + accessors/`load_bank_with_envelopes`, `OwnedClip.envelopes`,
  `CompiledPlacement.envelopes` resolved at compile, `SharedState.clip_envelopes` published by
  `SongSync::sync` for every device's current slot, owned-envelope sanitise. Existing tests updated
  for the new fields; bank remap uses the tested `persist::clip_envelopes_for_device` helper.
- [x] Task 3: renderer resolves `device_overrides` from the compiled placement's envelopes in song
  source and from `SharedState.clip_envelopes` at the pattern's grid tick in pattern source; mixer
  resolves `ResolvedStrip`/`ResolvedRack` from the placement/pattern clip context and song lanes.
  Audio tests cover pattern-source cutoff envelope, slot-switch fallback, song lane precedence, and
  mixer volume envelope with unchanged manual atomic; `no_alloc` gained pattern- and song-source
  clip-envelope render cases.
- [x] Task 4: `Recorder::sample_clip` samples armed `CLIP` passes in either source (bar-folded,
  snapped to the pattern grid cell or any tick), touch/latch/switch rules, selected bank slot map;
  `Controller` takes `RecordSnapshot.clip_envelopes`, restores it in `undo_last_record` and Replace
  resets, writes both targets in one pass and publishes `SharedState.clip_envelopes`. `SongEdit`
  snapshots and restores device envelope maps and has `apply_clip_envelope` with undo for linked
  slot maps and owned clips. Tests: clip target record/touch/zero-pass, latch, loop Replace/undo,
  both-target single undo, and live linked/owned edit/undo.
- [x] Task 5: `SavedClipEnvelopes` on `SavedDevice` and `BankDocument`, `SAVE_VERSION = 36`,
  migration note, state sanitise (drops out-of-range/mismatched/duplicate slots, wraps and cleans
  points), song/rack round-trip including `OwnedClip.envelopes`, bank document round-trip and
  device-2-to-1 remap, v35 document opening with no clip automation. `BankDocument::of` callers updated;
  main saves/loads the selected device's map and remaps on bank load.
- [x] Task 6: `ENV` header key, `CLIP ENVELOPE` overlay reusing the automation list/strip geometry,
  device-only target picker (excludes existing), row `X` delete, curve/delete-point keys, click add,
  drag move, snap to the clip pattern's cell grid, switch 0/1 rounding; `Request` clip-envelope
  variants routed through `SongEdit`; dispatch `DELETE` removes a selected envelope point; ENV tip
  added. Ruling: `ClipEnvelope` deliberately has no `enabled` flag (per design), so the request
  catalogue's `ToggleClipLane` is a documented no-op and the face shows delete rather than ON/OFF.
  Tests: `tests/clip_automation_live.rs` geometry/tips, linked+owned picker/point/curve/drag/delete/
  undo, snap-off tick, plus audio/persist/record tests above.
- [x] Task 7: guide page 30 "Clip envelopes", page 11 bank remap, page 12 song persistence,
  page 20 key note and `docs/guide/check.sh` pins (`ENV`, `CLIP ENVELOPE`, `clip envelope`, `remaps`,
  `owned-clip`). Screenshot deferred to the phase docs pass; no page references a missing image.
  Full gates run after this plan's commit.

- Final review mop-up: the earlier partial commit (`175e880`) was reverted in `567a3a1` and the full
  34.06 round then landed in `dedb979` at `SAVE_VERSION = 36`. Review fixes: `Rack::duplicate` remaps
  copied envelopes to the new device; `MakeUnique`/`CapturePattern`/record `owned_bar` carry clip
  envelopes; one `Rack::publish_clip_envelopes`/`compile_song` helper replaces five duplicate publish
  loops; `SongSync` and timeline mirror compare without per-frame allocation; mixer uses the playback
  source rather than `is_playing()` to pick pattern envelopes; renderer `start_song_bar` joins a
  playing song at the reference bar; `DELETE` in ENV view is consumed even with no selected point;
  selection is clamped after undo/delete/mirror; `RecordSnapshot`/Replace first-touch and
  `SongSync` publish preserve envelopes. Tests added for duplicate remap, MakeUnique/Capture envelope
  copy, rack/bank persistence round-trip, song join, paused/pattern mixer base, loop Replace envelope
  reset, linked-clip envelope copy and song-placement audio; `no_alloc` stays allocation-free.
  Screenshot remains deferred per the docs ruling (no page references a missing image).
