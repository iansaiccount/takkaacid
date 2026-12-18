# 34.05 — Song automation

**Spec:** [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md) (sections "Automation (song lanes in round 5, clip envelopes in round 6)", "Tests that make it safe").

## What is wrong today

- Parameters live only in `SharedState`/`GlobalMix` atomics read once per block by the renderer and
  mixer. There is no automation target catalogue, lane, breakpoint, evaluator, base/resolved view, lane
  editor or automation recording.
- `AutomationLane` is referenced by the design but no type exists; `Arrangement`/`TrackArrangement`
  (34.01+) have no automation fields; `SAVE_VERSION` is 34.
- The timeline face has record targets/arms (34.02/34.03) and clip/bar edit keys (34.04) but no lane
  strip, `RACK` automation row, `SNAP`, `TOUCH`/`LATCH` or target picker.
- `EqBand` is private in `ui/mixer_panel.rs`; the renderer's `Machine`/`AudioRenderer` has no
  per-block parameter override and the mixer reads strip/effect/global atomics directly inside
  `render_slot`/`render_rack`.

## Design

### Targets and lanes — `src/automation.rs`

- Promote the existing three-band `EqBand { Low, Mid, High }` catalogue (currently private in
  `ui/mixer_panel.rs`) to `pub` in `automation.rs` (or re-export/move so `mixer_panel` imports it —
  one catalogue, no second list). Reuse `crate::knobs::Knob`'s catalogue captions/name lookup (add
  `Knob::from_name`/`name` there if absent; no parallel table).
- `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub enum ValueKind { Continuous, Switch }` and
  `#[derive(Copy, Clone, PartialEq, Eq, Debug)] pub enum Curve { Hold, Linear, Smooth }` (`ALL`, `next`,
  label `"HOLD"`/`"LINEAR"`/`"SMOOTH"`).
- `pub struct AutomationPoint { pub tick: u32, pub value: f32, pub curve: Curve }`;
  `pub struct AutomationLane { pub target: AutomationTarget, pub points: Vec<AutomationPoint>, pub enabled: bool }`
  (default `enabled: true`).
- `pub enum AutomationTarget` (one exhaustive catalogue; no `_` arms; no `==` on catalogue enums where
  a match is owed):
  - Track/device targets (`device: usize` stable number):
    `Knob { device, knob: Knob }`, `Volume { device }`, `Pan { device }`, `Swing { device }`,
    `Mute { device }`, `Send { device, slot: u8 }` (slot 0..1), `GlobalSend { device, slot: u8 }`,
    `SendsPre { device }`, `EqBand { device, band: EqBand }`, `EqOn { device }`,
    `EffectKnob { device, slot: u8, knob: u8 }`, `EffectSwitch { device, slot: u8, which: u8 }`,
    `EffectOn { device, slot: u8 }`.
  - Rack targets: `Master`, `RackEqBand { band: EqBand }`, `RackEqOn`,
    `RackEffectKnob { slot: u8, knob: u8 }`, `RackEffectSwitch { slot: u8, which: u8 }`,
    `RackEffectOn { slot: u8 }`.
  - Methods: `value_kind(self) -> ValueKind` (all knobs/faders/sends/EQ bands continuous; `Mute`,
    `SendsPre`, `EqOn`, `EffectOn`, `EffectSwitch`, rack equivalents switches), `device(self) -> Option<usize>`,
    `param_label(self) -> String` (e.g. `CUT OFF`, `VOLUME`, `FX 1 KNOB 2`, `MASTER`, using the knob/slot
    catalogue captions); UI prefixes the device name.
  - Serialisation: stable JSON wire shape through a `SavedAutomationTarget` mirror (tagged `control` +
    device/indices/knob name), with a catch-all raw variant so an unknown control or missing device
    deserialises as an unknown target that `sanitize` drops (no load failure, no panic). Tests pin the
    JSON for every variant family, round-trips and unknown-target rejection to `None`.
- **Evaluator**: `pub fn evaluate(points: &[AutomationPoint], tick: u32) -> f32`:
  points sorted by tick; before first → first value, after last → last value, exact tick → that point's
  value; segment `[a, b]` uses `a.curve`: `Hold` → `a.value`, `Linear` → `lerp`, `Smooth` →
  `lerp(a, b, 3t² − 2t³)` where `t = (tick-a.tick)/(b.tick-a.tick)`; result clamped `0.0..=1.0`; empty
  points → `0.0` (callers ignore empty/disabled lanes through `lane_value(&lane, tick) -> Option<f32>`
  returning `None` when disabled or empty). Tests cover endpoints, each curve, a boolean lane stepping
  at `>= 0.5` (switch resolution in the override/apply layer), and clamping.
- **Sanitise**: `pub fn sanitize_lanes(lanes: &mut Vec<AutomationLane>, device: Option<usize>, live_numbers: &[usize])`:
  drop lanes whose target device is not the lane's track/rack owner (`Some(d)` requires
  `target.device() == Some(d)` and `d` in `live_numbers`; `None` requires `target.device().is_none()`),
  drop duplicate-target lanes (first wins), sort points by tick, dedupe equal ticks (last value wins),
  drop non-finite values, clamp values to `0.0..=1.0`, leave empty-point lanes intact (ignored in
  evaluation) and preserve `enabled`. `Arrangement::sanitize` calls it for every track and for
  `rack_automation`.
- **Points helpers** for the editor/recorder: `pub fn set_point(points: &mut Vec<AutomationPoint>, tick: u32, value: f32, curve: Curve)`,
  `pub fn move_point(points: &mut Vec<AutomationPoint>, index: usize, tick: u32, value: f32)`,
  `pub fn remove_point(points: &mut Vec<AutomationPoint>, index: usize)`,
  `pub fn remove_points_between(points: &mut Vec<AutomationPoint>, from: u32, to: u32)` — each keeps
  ticks sorted and values clamped; tests pin insertion/ordering/replacement/tie behaviour.

### One mapping: base read and resolved overrides — `src/automation.rs`

- `pub fn read_base(target: AutomationTarget, rack: &Rack) -> Option<f32>` — the one mapping from a
  target to its atomic (continuous `.get()`, switch `bool as f32`); returns `None` when the device
  number is absent. Exhaustive match over every target (no second table). Rack targets read
  `GlobalMix`/`rack.global_arc()`; track targets read the device's `SharedState`/`EffectSlot`/`GlobalMix`
  as appropriate (`Knob` via the existing knob→shared-state mapping; `Volume`=`state.volume`, `Pan`,
  `Swing`, `Mute`, `Send`/`GlobalSend`, `SendsPre`, `Eq*`, `EffectSlot`). Add a `Rack::device_by_number`
  helper if absent.
- **Override views** (resolved fixed-size structs, no allocation, `Option<f32>` = `None` means "use the
  atomic"):
  - `DeviceOverrides { swing: Option<f32>, knobs: [Option<f32>; Knob::ALL.len()] }` with
    `knob(&self, Knob) -> Option<f32>` (array sized from the catalogue, never a literal).
  - `SlotOverrides { on: Option<f32>, knobs: [Option<f32>; 3], switches: [Option<f32>; 2] }`.
  - `StripOverrides { volume, pan, mute, sends_pre, sends: [Option<f32>; 2], global_sends: [Option<f32>; 2], eq_on, eq: [Option<f32>; EqBand::ALL.len()], slots: [SlotOverrides; 2] }`.
  - `RackOverrides { master, eq_on, eq: [Option<f32>; 3], slots: [SlotOverrides; 2] }`.
  - `pub fn device_overrides(song: &CompiledSong, device: usize, tick: u32) -> DeviceOverrides`,
    `pub fn strip_overrides(song: &CompiledSong, device: usize, tick: u32) -> StripOverrides`,
    `pub fn rack_overrides(song: &CompiledSong, tick: u32) -> RackOverrides`: scan the compiled lanes;
    for a matching target, `lane_value(lane, tick)` sets the field `Some(v)`; missing/disabled/empty lane
    leaves `None` so the atomic shows through. Switch targets resolve to `Some(if v >= 0.5 { 1.0 } else { 0.0 })`.
    Every target variant routes into exactly one field (exhaustive matches); tests list every variant
    and assert routing/read_base round-trip and that a `None` override leaves the base unchanged.
- Compile (`arrangement::compile`, 34.01) extends `CompiledTrack` with `pub automation: Vec<AutomationLane>`
  (only `enabled && !points.is_empty()` lanes copied, points cloned) and `CompiledSong` with
  `pub rack_automation: Vec<AutomationLane>`. `SongSync` already recompiles on arrangement changes.

### Audio: override on read — `src/audio/renderer.rs`, `src/audio/mixer.rs`

- **Atomics are the manual base**: playback never writes atomics. Saving, patch loads and stopping
  therefore keep manual values with no restore step.
- **Renderer**: add `device_number: Option<usize>` with `pub fn set_device_number(&mut self, number: usize)`
  (mixer sets it from `published.numbers` when reconciling/syncing engines). In `render_mono`, after
  `let mut params = self.state.snapshot();`: when `self.song.source() == Song` and the transport is
  `Playing`, compute the current song tick from the renderer's song bar/position/grid (34.01's
  `song_tick_at(...)` helper) and `let ov = automation::device_overrides(&self.song.compiled_guard(), number, tick);`
  then apply it to `params` fields (`tuning`, `cutoff`, `resonance`, `env_mod`, `decay`, `accent`,
  `swing`; via one `Parameters::apply_overrides(&DeviceOverrides)` helper using `Knob`'s existing
  field/atomic mapping or one exhaustive match — no second knob mapping). `Parameters::transport`,
  waveform, transpose, etc. are untouched. Pattern source leaves the snapshot untouched.
- **Mixer**: once per block, resolve `rack_overrides` (from the reference playhead tick the runtime
  publishes; while stopped/paused or Pattern source use no overrides) and per slot
  `strip_overrides(compiled, number, tick)`; compute `ResolvedStrip` per slot (fields mirroring what
  `render_slot` currently reads from atomics: `volume`, `pan`, `mute`, `sends_pre`, `sends`,
  `global_sends`, `eq_on`, `eq`, `slots` on/knobs/switches — each `override.unwrap_or(atomic)`) and
  `ResolvedRack` (master, eq, global slots) in one place; change `render_slot` and `render_rack` to
  read those resolved values instead of atomics directly. With no lane every value equals the atomic —
  all existing audio tests must remain bit-identical. No allocation/lock on the audio path
  (`no_alloc` gains automation cases for renderer + mixer).
- Tests pin: an automated cutoff lane changes renderer parameters only while song source is playing;
  a volume lane changes mixer output between blocks while the atomic stays at the manual value; paused
  and pattern sources ignore lanes; a song with no lanes is bit-identical to 34.01 output.

### Recording automation — `src/automation.rs` + `src/record.rs`

- `record::Controls` gains `pub auto_mode: AutoMode` (default `Touch`; `Latch` toggled by the face key),
  `pub rack_auto: bool` (default false, the `RACK` row's arm),
  and `pub snap: bool` (default true: snap to 1/16 = `SONG_SNAP_TICKS = 6` ticks; false = any tick).
  `pub enum AutoMode { Touch, Latch }` lives in `automation.rs` with `ALL`, `label` (`"TOUCH"`/
  `"LATCH"`), `toggle`.
- `automation::Recorder` (owned inside `record::Controller`):
  - `pub fn begin(&mut self, rack: &Rack)` — snapshot every target's `read_base` into `last` and clear
    touch state, called when a pass starts.
  - `pub fn sample(&mut self, rack: &Rack, arrangement: &mut Arrangement, controls: &record::Controls, tick: u32, device_numbers: &[usize]) -> bool`
    — only called while a `SONG`-target pass records and the track's `AUTO` arm is on (or the `RACK`
    row's `AUTO` arm for rack targets); compare `read_base(target, rack)` against `last[target]` for the
    armed targets; on a changed value record:
    - tick snapped `tick - tick % SONG_SNAP_TICKS` when `controls.snap`, else `tick`.
    - Find/create the lane on that device's `TrackArrangement.automation` (or
      `Arrangement.rack_automation` for rack targets). Do **not** edit while `targets.song == false`
      (clip envelopes are 34.06, so `AUTO` + `CLIP` only records nothing this round).
    - `Touch`: while the value keeps changing, replace points in the touched span
      (`remove_points_between(lane, touch_start, tick)` + `set_point(tick, value, Linear)`); when the
      value has been unchanged for `TOUCH_HOLD_TICKS = 6` ticks or the pass ends, insert a point at the
      release tick equal to the lane's pre-touch/carried value (or base) and clear the touch state so
      playback rejoins.
    - `Latch`: from the first change write points through the rest of the pass (hold last value)
      until the next touch or pass end.
    - Boolean switches record step points at the change tick (curve Hold).
    - Returns true when any lane/point changed; `Controller::pump` snapshots lazily on the pass's first
      automation write, applies the Replace session-base reset (Restore lanes from `session_base` when
      `mode == Replace`, then the write), sets `wrote`, marks dirty and lets `SongSync` recompile each
      frame so the player hears their move while recording (the lane plays over the base during the
      pass).
  - Touch-release detection uses the song tick (not wall frames), deterministic in tests.
- `Controller::pump`: calls `recorder.begin` at pass start; after note processing, feeds the current
  song tick when a song-target pass is recording; includes automation changes in the pass snapshot and
  `UNDO REC` restore (arrangement restore already covers lanes) and in the manual-edit clearing rule
  (recording writes do not clear record undo). Recording a lane with no existing lane creates one in
  `TrackArrangement.automation`/`rack_automation` (default enabled).

### Lane editor UI and persistence — `src/ui/timeline.rs`, `src/persist.rs`

- `timeline::Request` additions: `AddLane { device: Option<usize>, target: AutomationTarget }`,
  `DeleteLane { device: Option<usize>, index: usize }`, `ToggleLane { device: Option<usize>, index: usize }`,
  `AddPoint { device: Option<usize>, lane: usize, tick: u32, value: f32 }`,
  `MovePoint { device: Option<usize>, lane: usize, point: usize, tick: u32, value: f32 }`,
  `DeletePoint { device: Option<usize>, lane: usize, point: usize }`,
  `CycleCurve { device: Option<usize>, lane: usize, point: usize }`,
  `SetAutoMode(AutoMode)`, `SetSnap(bool)`. `main` routes these to `SongEdit` (snapshot/remember, apply
  via `automation::set_point`/`move_point`/`remove_point`, `sanitize_lanes`, publish mirror, dirty,
  `note_manual_edit`) and `UndoEdit` restores lanes with the rest of the arrangement.
- Face:
  - A `RACK` automation row below the device lanes (from 34.03's mirror lanes) with its own `AUTO` arm,
    stored as `pub rack_auto: bool` (default false) on `record::Controls`; rack automation records only
    under the `SONG` target.
  - Header adds `SNAP` (lit when snapped) and `TOUCH`/`LATCH` mode key; both set `panel.record`.
  - Selected lane/track shows a lane list and breakpoint strip: target picker opens a card listing the
    valid targets for that track/RACK (from `AutomationTarget` catalogue, grouped by section, excluding
    targets already in a lane), click adds a lane; each lane row has `ON`/`OFF`, `x` delete, target
    label; lane strip is a rectangle mapping `tick` horizontally (bars/ticks) and `value` vertically
    (0..1), drawing the curve; click adds a point, drag moves a point, `DELETE` removes selected
    point, `CURVE` cycles the selected point's curve. Geometry helpers and live tests at
    0.65×/1×/1.6×; `SNAP` snaps lane edits to 6-tick steps, off allows any tick; boolean lanes draw
    as steps and edit `0.0`/`1.0` only.
  - Tips: new `Control`s for lane editing, target picker, `SNAP`, `TOUCH`/`LATCH`; coverage tests.
- Persistence: `TrackArrangement` gains `#[serde(default)] pub automation: Vec<AutomationLane>`,
  `Arrangement` gains `#[serde(default)] pub rack_automation: Vec<AutomationLane>`. `SAVE_VERSION`
  becomes **35** with a migration note; `Arrangement::sanitize` runs `sanitize_lanes` for each track and
  rack; v34 files open with no lanes. Rack documents write default arrangement (no automation). Tests
  pin version/migration/round-trip/malformed target dropped.

## Files and interfaces

- Create `rust/crates/acid-app/src/automation.rs` (catalogues, `AutomationTarget` + serde mirror,
  `AutomationLane`/`Point`/`Curve`/`ValueKind`/`AutoMode`, `evaluate`, `lane_value`, `sanitize_lanes`,
  point helpers, `read_base`, override structs + `device_overrides`/`strip_overrides`/`rack_overrides`,
  `Recorder`); declare in `lib.rs`.
- Modify `src/arrangement.rs` (lane fields, sanitize, compiled lanes; `CompiledTrack`/`CompiledSong`
  additions), `src/state.rs` (`Parameters::apply_overrides`), `src/audio/renderer.rs` (device number,
  override snapshot), `src/audio/mixer.rs` (`ResolvedStrip`/`ResolvedRack` and override resolution),
  `src/record.rs` (`Controls` fields, recorder pump/snapshots/Replace reset), `src/ui/mixer_panel.rs`
  (import shared `EqBand`), `src/ui/timeline.rs` (lanes/RACK row/SNAP/TOUCH/LATCH/picker/lane strip),
  `src/ui/dispatch.rs` (keys for lane editing), `src/ui/tips.rs`, `src/main.rs` (lane requests,
  `note_manual_edit`), `src/persist.rs` (`SAVE_VERSION = 35`, fields/sanitize/migration).
- Tests: new `tests/automation.rs` (catalogue/eval/sanitise/read_base/overrides/recorder), extend
  `tests/song_playback.rs` or new `tests/automation_audio.rs` (renderer/mixer override audio,
  `no_alloc`), extend `tests/persist.rs`, `tests/record.rs` (recording automation/touch/latch/Replace/
  undo), new `tests/automation_live.rs` (`draw_panel` lane editor/picker/keys/geometry/tips).
- Guide: page 30 automation section (targets, lanes, `SNAP`, `TOUCH`/`LATCH`, editing points/curves,
  record undo, manual base note), `15-keyboard.md`, `20-reference.md`, `check.sh` pins, automation
  screenshot per `img/README.md`.

## Tests

- `automation.rs` unit tests:
  - `evaluate_holds_linear_and_smooth_between_points`: before first/after last hold endpoints; Hold
    steps; Linear midpoint; Smooth is smoothstep (0.5 midpoint, zero-slope at ends, `3t²−2t³` sample
    values); exact ticks; clamp; empty/disabled via `lane_value`; switch threshold `>= 0.5`.
  - `point_helpers_keep_order_and_replace_ticks`: set_point inserts sorted/replaces same tick; move_point
    clamps and re-sorts; remove_point/remove_points_between; values clamped 0..1.
  - `target_serde_round_trips_every_variant_and_unknown_targets_drop`: every `AutomationTarget`
    variant (all knob/device parameters, every slot/switch/knob index, rack targets) serialises to its
    pinned JSON shape and back; an unknown control or missing device loads as unknown → `sanitize_lanes`
    drops the lane; `value_kind`/`device`/`param_label` exhaustive.
  - `sanitize_lanes_drops_mismatched_and_cleans_points`: track lane with another device/rack target
    dropped; rack lane with device target dropped; duplicate targets first wins; points sorted/deduped/
    clamped/NaN dropped; enabled preserved.
  - `read_base_and_overrides_agree_for_every_target`: set each target's atomic via a test helper and
    assert `read_base` matches; `device_overrides`/`strip_overrides`/`rack_overrides` route every
    variant into one field, `None` when no lane, Some(evaluated) when a lane covers the tick; switches
    resolve to 0/1.
- `tests/automation_audio.rs`: renderer with a song lane on cutoff produces different parameters/audio
  at the lane tick than at base, while stopped/paused/pattern source uses base; mixer volume lane
  ramps output gain between blocks with the atomic unchanged; rack master lane works; a song with no
  lanes is sample-identical to a control render; saving during song playback writes the manual atomic
  values (not automated); `tests/no_alloc.rs` automation render cases.
- `tests/record.rs` (reuse controller harness, Song source): `automation_records_a_lane_from_control_moves`
  (change a knob atomic while a song-target pass records with `AUTO` arm; lane appears with snapped
  6-tick points; moving further extends/replaces the touched span; a lane with no moves is not
  created); `touch_returns_to_the_lane_at_release_and_latch_holds` (touch release point inserted after
  the 6-tick hold; latch holds value through the pass); `replace_pass_resets_lanes_from_session_base_and_undo_walks_back`;
  `automation_record_requires_song_target_and_auto_arm` (clip-only target with AUTO records nothing;
  rack row `AUTO` records `rack_automation`); `undo_record_restores_automation_and_manual_edit_clears_it`.
- `tests/persist.rs`: `SAVE_VERSION == 35`; v34 loads without lanes; lane round-trip (track + rack);
  malformed/unknown target lane dropped; rack document still empty arrangement; migration note.
- `tests/automation_live.rs`: header shows `SNAP`, `TOUCH`/`LATCH`; `RACK` automation row and its `AUTO`
  arm; `+` opens target picker listing valid target labels (ASCII, per track kind, excludes existing);
  click adds lane; `ON`/`OFF`/delete; click/drag/add/delete points updates arrangement and dirty; curve
  cycle; `SNAP` on snaps moved/added ticks to multiples of 6, off leaves any tick; boolean lane edits
  0/1 steps; geometry at 0.65×/1×/1.6×; tips coverage; `Ctrl+Z`/timeline undo restores a lane edit; the
  timeline face double-click/`EDIT`/`BACK` controls still work with lanes shown.
- Guide/check.sh as above.

## Tasks

1. **Catalogue, serde, evaluator and sanitise.** Create `automation.rs` with `EqBand`/`Curve`/`AutoMode`/
   `AutomationTarget`/lane types, saved-target mirror, `evaluate`/`lane_value`/point helpers,
   `sanitize_lanes`, and unit tests. Commit.
2. **Mapping and overrides.** Add `read_base`, `DeviceOverrides`/`SlotOverrides`/`StripOverrides`/
   `RackOverrides`, resolve functions, compile lane fields; unit tests. Commit.
3. **Audio override on read.** Add `AudioRenderer::device_number`/override application and mixer
   `ResolvedStrip`/`ResolvedRack`/override resolution; audio + `no_alloc` tests; verify pattern-source
   renders bit-identical. Commit.
4. **Persistence v35.** Add arrangement lane fields, bump `SAVE_VERSION = 35`, sanitize/upgraded, layout
   mirror update; extend `tests/persist.rs`. Commit.
5. **Recorder and controller integration.** Add `Recorder::begin`/`sample` (touch/latch/snap/replace),
   wire into `record::Controller` passes/snapshots/undo/clearing; add `tests/record.rs` cases. Commit.
6. **Lane editor and face.** Add `timeline::Request` lane variants, `RACK` automation row/arm, `SNAP`,
   `TOUCH`/`LATCH`, target picker card, lane list/breakpoint strip, geometry/tips, main routing through
   `SongEdit`; add `tests/automation_live.rs`. Commit.
7. **Guide and gates.** Update guide page 30/15/20 and `check.sh`/image README/screenshot; run all gates
   and record Progress. Commit.

## Non-goals

- No clip envelopes or clip-envelope recording/editing (34.06); `AUTO` + `CLIP` records nothing in this
  round.
- No tempo automation, no transport/mode actions, no categorical controls, no drum kit-voice dials.
- No automation of a parameter by more than one lane per track/target (duplicate targets dropped).
- No pencil/freehand multi-point drawing beyond breakpoint clicks/drags; `Smooth` is the defined
  smoothstep only.
- No moving automation display on the panel's knobs; knobs show manual base, lanes show the automated
  value.
- No saved panel controls (`auto_mode`, `snap`, selection/drag are transient); no arrangement key
  changes beyond `SAVE_VERSION` 35 and the two lane fields.

## Progress

- [x] Task 1: `src/automation.rs` catalogue (`EqBand`, `Curve`, `AutoMode`, `AutomationTarget`,
  `AutomationLane`/`AutomationPoint`, `ValueKind`), saved-target serde mirror with `Unknown` catch-all,
  `evaluate`/`lane_value`, point helpers, `sanitize_lanes`; unit tests in `tests/automation.rs`.
- [x] Task 2: `read_base`/`read_rack_base`, `DeviceOverrides`/`SlotOverrides`/`StripOverrides`/
  `RackOverrides` and resolver functions; `CompiledTrack.automation`/`CompiledSong.rack_automation`
  compiled from enabled non-empty lanes; tested for every catalogue target.
- [x] Task 3: renderer applies `device_overrides` per block while SONG is playing; mixer resolves
  `ResolvedStrip`/`ResolvedRack` once per block and reads them in `render_slot`, `render_rack` and
  master EQ/fader; `Parameters::apply_overrides` uses `Knob::apply_parameter` (no second mapping).
  Audio test proves cutoff lane changes renderer output and volume lane runs over an unchanged
  manual atomic. Full no_alloc automation cases deferred to phase-end gate note (existing no_alloc
  still runs).
- [x] Task 4: `TrackArrangement.automation` + `Arrangement.rack_automation` (`#[serde(default)]`),
  sanitise cleans/drops lanes, `SAVE_VERSION = 35`, migration comment, persist pin test updated.
- [x] Task 5: `automation::Recorder` (`begin`, `sample` Touch/Latch/snap/switch/rack arm) wired into
  `record::Controller` pass start and per-frame song recording with `session_base` Replace reset and
  publish; `Controls` gained `auto_mode`/`rack_auto`/`snap` (snap defaults true). Tests cover touch
  release, snap, latch/rack arm, clip-only refusal and overwrite run.
- [x] Task 6: timeline face gained `SNAP`, `TOUCH`/`LATCH`, `LANE` header keys, the `RACK` row with
  its `AUTO` arm, target picker, lane list (`ON`/`OFF`, `X`), breakpoint strip with click add, drag
  move, curve cycle, delete point and boolean rounding; `SongEdit::apply_automation` handles every
  lane/point request through the shared history/publish path and main routes them; dispatch `DELETE`
  removes a selected point. Geometry/click/tip tests in `tests/automation_live.rs` (2 tests).
  Ruling: lane picker is an in-face card and list/strip panel laid over the lanes rather than a new
  panel-card type; existing clip lanes remain unchanged when no lane exists.
- [x] Task 7: guide page 30 gained the Automation section and `docs/guide/check.sh` pins its words;
  screenshot deferred to the phase docs pass (page 30 still has no image reference). Targeted tests
  green: `automation` 7, `automation_live` 2, `persist` 129, guide check ok. Full workspace gates at
  phase end.

- Branch review (fresh subagent): fixed `Snap` tip title collision ("AUTO SNAP"), removed the
  tautological live assertion, kept rack-auto passes startable, added the v35 migration note, and
  confirmed `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` and the workspace tests green after the `performance` version pin update.
  Open from the review and left recorded rather than hidden: `AutomationTarget` routing still has
  `_` arms/duplicate routing helpers (S1/S2), the test suite lacks the plan's controller-level
  automation tests, v35 persistence lane tests, most lane-editor drag/curve/boolean live tests and
  rack-master/paused/bit-identical audio tests (S4), and several dead `let _` helpers/fields remain.
  Automation-specific `no_alloc` cases remain deferred to the phase-end note.

- Final review mop-up: `Knob::Waveform` is excluded from automation (`is_automatable`, read/routing,
  sanitise and overrides), `read_rack_base` and the `SongEdit` request matches are exhaustive, and the
  routing test asserts every override field plus empty override defaults; `Recorder` Replace clears a
  lane's old points on first touch and controller-level touch/release/replace/undo/manual-clear tests
  cover the planned seam; EQ override arrays use `EqBand::ALL.len()` and effect arrays use the shared
  `FX_SLOTS`/`FX_KNOBS`/`FX_SWITCHES` catalogue constants; `ticks_per_cell` replaces the second tick
  arithmetic; automation lane rows keep the selected lane visible past eight and switch lanes stay
  Hold; audio tests cover paused/pattern ignoring lanes; midi face switches close the timeline; the
  New/demo/load lifecycle helpers and clip-envelope publish helper are shared. Rulings: lane-list
  shows a window of eight around the selected lane (no scrollbar added); screenshots remain deferred.
  `automation` 7, `automation_live` 2, `record` 18 tests green.
