# Global automation: BPM, master and rack effects — design

## Intent

The timeline already has a `RACK` automation row with its own `AUTO` arm. It can automate **Master volume**, **rack
EQ** (`LOW` / `MID` / `HIGH` / `ON`) and **both rack effect slots** (`ON`, switches, all nine knobs). Those lanes live
in `Arrangement::rack_automation`, the audio path applies them through `automation::rack_overrides`, and the recorder
captures rack controls when `record.rack_auto` and `SONG` are lit. What is missing is the one global control that
shapes the whole song in time: **BPM**. Tempo is one rack-wide `tempo_bpm` atomic read by every machine's sequencer,
delay/effect sync, the CHOPPER stretch preparation, the pump clock and the tempo readout, and it has no
`AutomationTarget`. Also, the MIX face's master fader and rack-effect/EQ controls do not yet use the
`ui::face::{hand_begin, hand_finish}` automated-display/takeover rule that the face dials and `VOLUME` use.

This stage extends the existing `RACK` row into the complete global automation lane: it adds **tempo** as a rack
target, makes a tempo lane audible, visible, recordable and reflected in the song clock, and makes the MIX face's
global controls show and obey the global lanes. The `RACK` row stays the one global lane; there is no second `GLOBAL`
row.

## Goals

- Add `AutomationTarget::Tempo` as a rack target, wire name `"tempo"`, lane label `"TEMPO"`, continuous normalised
  value `0..=1` mapped linearly to `acid_core::timing::{MIN_BPM, MAX_BPM}` (40..=300 BPM) through **one** pair of
  helper functions shared with `midi::performance::PerformanceTarget::Tempo`.
- Make a tempo lane drive **song playback**: every machine's sequencer, delay/effect sync, the rack effects' tempo, the
  pump clock and the CHOPPER's HI-Q stretch preparation use the lane's BPM while `PlaybackSource::Song` is playing;
  Pattern playback and stopped/paused states keep the manual tempo. The manual `tempo_bpm` atomic is never overwritten
  by automation, so the saved tempo and manual controls remain the base value, like every other automated control.
- Make tempo automation **recordable and editable** through the existing mechanisms: `RACK` row `AUTO` arm + `SONG`
  record target captures manual tempo moves into a `rack_automation` lane; the timeline lane picker offers `TEMPO`
  on the `RACK` row; the curve editor edits it like any other normalised lane.
- Make tempo automation **visible and obey the takeover rule** at the top strip: the tempo readout shows the driven
  BPM while a Tempo lane drives (with the automated ring), `TEMPO -`/`TEMPO +` and the keyboard/performance tempo
  nudges are refused outside a capturing recording pass and take over during one, and the timeline's elapsed/total
  clock reflects the tempo curve rather than the manual BPM.
- Bring the MIX face's **global** controls into the same automated-value/refusal/takeover rules: the master fader,
  the `Row::Global` rack-effect dials, switches and `ON` keys, and the `Row::Global` rack EQ dials and `ON` key. They
  show the lane's driven value with the automated ring and `(automated)` tooltip suffix, refuse the hand outside a
  capturing pass, and take the hand during one so the recorder writes points into `rack_automation`.
- Keep `demo_render::render_song` correct for a document with a tempo lane, so a future demo or a test can render a
  tempo-automated song and the earcheck/level assertions see the real bar durations.
- Update the book (`30-song-and-timeline.md`, `20-reference.md`, and any bank/tempo references), `README` only where
  it claims something now false, and `docs/guide/check.sh` pins.

## Non-goals

- No separate `GLOBAL` lane; no renaming or moving the existing `RACK` row; no new lane layout, `MAX`/scroll changes.
- No automation of global swing, song key, loop start/end, transport/play/pause, grid or other rack-wide controls.
  `Tempo` is the only new `AutomationTarget`; existing rack targets (Master, rack EQ, rack effect knobs/switches/ON)
  keep their present semantics.
- No per-device clip envelopes for global targets (rack targets remain song-only, as `can_take_over` and
  `sanitize_envelopes` already require).
- No change to track-row MIX controls (strip faders, pans, mutes, sends, track effect rows) or their existing
  automation hand rules; the mixer panel's global controls are the scope of this round. Their targets and audio
  application stay as they are.
- No new MIDI learn target, shipped mapping template, shortcut, device kind, effect kind, face or layout.
- No change to the meaning of a learned MIDI tempo fader: it continues to write the manual base atomic like every
  other learned controller, even while a lane drives the sound; a capturing pass still records those base moves.
- No new screenshots unless the guide's existing pictures become contradictory (none should: no face layout changes;
  the automated ring only appears while playing a song with an active lane).

## Anti-goals

- A tempo lane must never change the saved/manual BPM or make the manual tempo stepper drift after playback stops.
- Tempo must not be computed only on the UI thread or written into the shared `tempo_bpm` atomic from the audio
  thread; both would either jitter or destroy the manual base and conflict with recording.
- The curve/recorder model must stay in normalised `0..=1` units; no raw-BPM special case in `AutomationPoint`,
  `set_point`, `sanitize`, clip envelopes, or the curve editor.
- MIX global controls must not silently write the manual base while a lane drives them outside recording; a driven
  control must look driven and refuse the hand, and during recording must visibly follow the hand.

## Constraints

- No `_` arm on a catalogue enum: every match over `AutomationTarget` (value kind, automatable, device, label,
  catalogue, wire serde, routing, display, takeover, reading, sanitizing) is written out.
- One mapping per question: the BPM `0..=1` conversion is one helper pair in `automation.rs`; the audio path, UI and
  `midi/performance.rs` call it instead of restating `MIN_BPM` / `MAX_BPM` arithmetic.
- No allocation or lock on the audio path. The tempo override travels as a copied `Option<f32>`/`f32` through the
  existing per-block mixer resolve; no new callback state that needs locking, and the mixer still resolves once per
  block from the published bus.
- Save-file contract: `AutomationTarget` gains wire control `"tempo"`. Bump `SAVE_VERSION` 60 -> 61 and document the
  added target in `persist.rs`'s version history, because an older build would silently drop the lane on load; update
  the version pins in `tests/persist.rs` and add a round-trip/old-file test. No other `SavedState` field changes.
- Existing demos and contracts: all 17 demos must keep loading and rendering identically (none has a Tempo lane).
  Existing rack automation tests, recording tests and guide pins stay green; a Tempo lane's saved wire format and
  curve values follow the existing normalised model.
- Tempo automation is song-only, like all rack automation: `rack_overrides` only returns values while
  `PlaybackSource::Song` is playing (`automation::playback_tick`). Pattern playback, `Paused` and `Stopped` use the
  manual tempo. `ShownAutomation` remains empty while stopped.
- UI rule: an automated control displays the lane value and refuses the hand unless `automation::can_take_over` is
  true; during a takeover it displays the manual base while the hand holds it. This must match the existing face
  controls (`face::hand_begin`/`hand_finish`), including the automated ring and `(automated)` hover suffix.
- Gates after code/guide changes: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh`; kill any app/Xvfb started for checks.

## Approaches considered

### Lane shape

1. **Extend the existing `RACK` row into the global automation lane (chosen).** `catalogue(None)` already lists
   Master, rack EQ and rack effect targets; adding `Tempo` and using the existing row/owner/recording plumbing keeps
   one global lane, one target catalogue and one `rack_auto` arm. Cost: the row stays labelled `RACK`.
2. **Add a separate `GLOBAL` row above/below the device lanes.** Splits targets across `RACK` and `GLOBAL` or moves
   them, adds layout and owner-cycle work, and gives the player two global rows to distinguish. Rejected: no gain
   over the row that already exists.

### Tempo value model

1. **Normalised `0..=1` mapped linearly to `MIN_BPM..=MAX_BPM` (chosen).** Matches the existing
   `PerformanceTarget::Tempo` mapping in `midi/performance.rs`, the `AutomationPoint` 0..=1 model, the curve editor,
   recorder and sanitising. Linear over 40..=300 gives a predictable curve and ±1 BPM resolution in the nudge
   controls; the lane's value is not a displayed percentage today, so no readout is lost.
2. **Store raw BPM in the lane.** More intuitive at first glance, but breaks the model's 0..=1 clamping in
   `set_point`/`evaluate`/`sanitize` and needs a special case in the curve editor and recorder. Rejected.
3. **Exponential/logarithmic BPM mapping.** Gives even musical spacing but diverges from the existing MIDI tempo
   target and is not needed for a linear tempo ramp. Rejected.

### Applying tempo in playback

1. **Per-block override through the mixer and renderers (chosen).** `rack_overrides` resolves the lane at the
   block's song tick; `resolve_rack` produces an optional effective BPM and the mixer hands it to every renderer,
   slot effect, rack effect and pump calculation for that block. The manual atomic is untouched, so stopping,
   saving, learned faders and the manual stepper keep their meaning. Cost: extending a few per-block call sites
   (`AudioRenderer::render_mono_at` or equivalent, `render_slot`/`render_rack` tempo arguments) and keeping the
   block's resolved tempo consistent across all machines and sync'd effects.
2. **Write `tempo_bpm` from the mixer/audio callback each block.** Simplest signal path, but mutates the manual base
   the UI and save file treat as the player's tempo, fights recording and learned faders, and makes the value after
   stopping depend on the last block. Rejected.
3. **UI thread writes `tempo_bpm` from `shown_automation` each frame.** Easy to code but frame-rate jitter, misses
   blocks, and races the audio callback's block tempo; not acceptable for a sequencer. Rejected.

### MIX face global controls

1. **Reuse `face::hand_begin` / `hand_finish` in the mixer panel for the master fader and `Row::Global` effect/EQ
   controls (chosen).** One rule and one display lookup already exist; rack targets already map to
   `state.automation.rack`. Cost: thread an optional `AutomationTarget` through the mixer's knob/key helpers and map
   `Row::Global` controls to `RackEffectKnob`/`RackEffectSwitch`/`RackEffectOn`/`RackEqBand`/`RackEqOn`, master to
   `Master`.
2. **Leave the MIX face manual and rely on recorder sampling.** Less UI code, but the player sees the wrong value,
   can drag a control the lane immediately overrides, and contradicts the existing guide rule that a driven control
   shows the lane and refuses the hand. Rejected.

### Time readout under a tempo curve

1. **Integrate the tempo curve for the timeline elapsed/total clock and `demo_render` bar lengths (chosen).** One
   helper converts ticks to seconds under the Tempo lane; the timeline clock and arranged renders agree with playback.
2. **Keep the linear `song_seconds(tick, manual_bpm)` readout.** Simple, but the elapsed/total time would be wrong
   the moment a tempo lane moves. Rejected.

## Decided parts

### Automation target and mapping

- Add `AutomationTarget::Tempo` (no fields) as a rack target beside `Master` in the enum and in
  `AutomationTarget::catalogue(None)`. It is continuous (`ValueKind::Continuous`), automatable, has
  `device() == None`, `with_device(..) == None`, and `param_label() == "TEMPO"`.
- Wire serde: `control = "tempo"` with no `device`; deserialize `"tempo"` (device absent) to `Tempo`; any malformed
  or device-qualified form remains `Unknown` and is dropped by sanitising. No new `SavedTarget` field.
- `SAVE_VERSION = 61`; note in `persist.rs` that 61 added the `Tempo` automation target (`"tempo"`). Update
  `tests/persist.rs` version pins (currently 60 at three sites) and add a saved-state round-trip with a Tempo lane.
- Add one helper pair in `automation.rs`:
  - `pub fn tempo_to_lane(bpm: f32) -> f32`: `clamp_bpm(bpm)` then `(bpm - MIN_BPM) / (MAX_BPM - MIN_BPM)`, clamped
    to `0..=1`;
  - `pub fn tempo_from_lane(value: f32) -> f32`: clamp value to `0..=1`, `clamp_bpm(MIN_BPM + value * (MAX_BPM -
    MIN_BPM))`.
  Use `acid_core::timing::{MIN_BPM, MAX_BPM, clamp_bpm}`. Refactor `midi::performance::PerformanceTarget::Tempo`
  read/write to call these helpers so there is one mapping.
- `RackOverrides` gains `pub tempo: Option<f32>` holding the **normalised** lane value (like `master` and slot
  knobs). `apply_rack_routing(Tempo)` sets it; `read_rack_base(Tempo, rack)` returns
  `Some(tempo_to_lane(rack.tempo_bpm()))`; `ShownAutomation::value_for(Tempo)` returns `self.rack.tempo`.
- `can_take_over` treats `Tempo` with the rack targets: `controls.rack_auto && controls.targets.song`. The recorder
  already iterates `catalogue(None)` when `rack_auto` and reads `read_rack_base`, so manual tempo moves record into
  `rack_automation` with no recorder logic change; `Recorder::begin` seeds the manual tempo through
  `read_rack_base(Tempo)`.
- `AutomationTarget::catalogue(None)` order: keep `Master` first, add `Tempo` next, then the existing rack EQ and
  rack effect targets. The timeline `LANE` picker card must fit the extra row at all scale stops; no separate
  picker/target list is added.

### Applying tempo to playback

- `Mixer` resolves rack overrides per block as today (`resolve_rack` at `auto_tick` from the published song
  playhead). `ResolvedRack` carries `tempo: Option<f32>` (the override) or the already-converted BPM; one effective
  BPM for the block is `rack_overrides.tempo.map(tempo_from_lane).unwrap_or(manual_rack_bpm)`, where
  `manual_rack_bpm` is the existing first-slot `tempo_bpm.get()`/`DEFAULT_BPM` fallback.
- Pass the effective BPM to every machine for the block. Add a renderer entry point that accepts an optional tempo
  override (e.g. `AudioRenderer::render_mono_at(&mut self, out: &mut [f32], tempo_bpm: Option<f32>)`, with the
  existing `render_mono` delegating with `None` so existing callers/tests are unchanged). Inside the renderer, after
  the device-override application and before the machine push, replace `params.tempo_bpm` with the override when
  present; every machine's existing `set_bpm` path then follows the lane.
- Use the same effective BPM for:
  - `render_slot`'s effect engines (`engine.set(&strip.slots[index], tempo)`), instead of
    `slot.state.tempo_bpm.get()`;
  - `render_rack` (it already receives a tempo argument);
  - the pump `Beat` step / `pump_step` and any other `rack_bpm` reader in `Mixer::render`.
- `Mixer::render` resolves the tempo override only when `auto_tick` is `Some` (Song playing), so Pattern playback,
  Paused and Stopped keep the manual atomic. `SharedState::snapshot()` still reads the manual atomic; only the
  renderer's per-block `params` override changes.
- `chopper_stretch::pump` / `prepare`: when the rack is playing a Song with an active Tempo lane, the HI-Q stretch
  preparation must follow the driven BPM without a per-frame re-render storm. Policy: compute the effective BPM from
  `automation::shown_automation(rack).value_for(AutomationTarget::Tempo).map(tempo_from_lane)` or the device's manual
  `tempo_bpm.get()`. When the lane is **flat at the current playhead** (value at the current tick and the next tick
  agree, or no Tempo lane drives), prepare at that BPM so `ChopperStretch::matches` succeeds and notes play the HI-Q
  rendition. While the lane is **moving** (a linear/smooth ramp whose value changes across ticks), do not replace the
  rendition every frame: leave the attached one in place and let the engine's existing tape-speed fallback serve
  mismatched notes until the tempo settles. This is UI-thread-only work, unchanged in kind; the audio path still only
  reads the published `Arc` and the existing fallback. Constant-lane preparation and moving-lane no-thrash are pinned by
  tests, and the guide notes the HI-Q fallback during a moving tempo curve.

### Tempo readout, nudges, recording

- In `ui::draw_panel`, `state.tempo` is set from the shown Tempo lane converted with `tempo_from_lane`, falling back
  to `shared.tempo_bpm.get()`. While a lane drives, the tempo display wears an automated rectangular accent outline
  over `panel::tempo_display_rect` (the existing `face::paint_automated` circle is only for round knob faces; add a
  rectangular sibling using the same accent ink/stroke as `panel::learn_highlight`) and its value is the driven BPM;
  while stopped or without a lane it shows the manual BPM as today.
- The deck's `TEMPO -`/`TEMPO +` arrows, the `shift+up/down` shortcut and the performance tempo up/down requests are
  all gated by one predicate (e.g. a helper in `transport`/`automation` over the rack/panel): when the playing Song's
  Tempo lane drives the tempo and `can_take_over(&record, Tempo)` is false, the nudge is refused (no write, no dirty);
  when a capturing pass has `rack_auto` + `song` (or the control is not automated), the nudge writes the manual BPM
  as before and the recorder captures the move into the Tempo lane. The learned MIDI `TEMPO` fader keeps writing the
  manual base atomic outside the UI gate, as documented for learned controllers.
- The manual `Rack::tempo_bpm()` / `set_tempo_bpm` path is unchanged; `SavedState::bpm` does not change. The
  external 24-ppqn MIDI clock follower (`midi/route.rs`) keeps writing the manual base atomic exactly as it does now,
  for the same reason as a learned MIDI tempo fader; a Tempo lane still overrides Song playback, and a capturing pass
  sees the clock-driven base moves through `read_rack_base(Tempo)` like any other base move. No gate is added on the
  MIDI thread.
- Tempo nudges are discrete click/key presses, not pointer holds: `PanelState::automation_touch` is not used to latch
  the tempo display to the manual base. While a Tempo lane drives, the top-strip readout always shows the lane's
  driven BPM (following the recorded point once the recorder publishes it); the nudge gate is purely a write/refuse
  predicate. The only automated indicators are the outline and the driven value/state.

### Song clock and arranged rendering

- Add one tick-to-seconds helper that takes an optional Tempo lane and the manual BPM, e.g.
  `automation::seconds_at_tick(tick: u64, tempo: Option<&AutomationLane>, manual_bpm: f32) -> f32`:
  with no enabled/non-empty Tempo lane it returns the existing linear `song_seconds(tick, manual_bpm)` formula
  (96 ticks/bar, 240/BPM seconds per bar); with a lane it integrates `2.5 / bpm(t)` seconds per tick (1 tick =
  2.5/BPM seconds) at `SONG_SNAP_TICKS`-sized midpoints, using `tempo_from_lane(lane_value(lane, t))`. It must be
  deterministic, UI-thread-only, and accurate enough that M:SS readouts and bar lengths agree with playback; tests
  pin constant lanes against the exact formula and a ramp within a small tolerance.
- `ui/timeline.rs` readout uses this helper for both the elapsed (`playhead_tick`) and total
  (`total_bars * TICKS_PER_BAR`) clock, finding the Tempo lane in `arrangement.rack_automation` (disabled/empty falls
  back to the manual formula). The top-strip tempo display remains the current BPM, not elapsed time.
- `demo_render::render_song` renders each bar with the duration under the Tempo lane (when present) rather than
  `bar_samples(demo.state.bpm)`; with no Tempo lane it keeps the exact existing `bar_samples` length so all current
  demo renders/tests are byte-for-byte unchanged. A tempo-automated render must stay aligned with the mixer's
  per-block tempo override and still produce one `Bar` per arranged bar.

### MIX face global controls

- Extend the MIX panel's control helpers (`knob_cell`, fader, `bool_key`/ON keys, EQ/delay/reverb/plain/MIDI/
  compressor/vocoder/robot row painters) to accept an optional `AutomationTarget` for the **global** control they
  draw:
  - master fader (`master_fader_rect`) → `AutomationTarget::Master`;
  - `Row::Global` effect-slot dials → `RackEffectKnob { slot, knob }` (the slot knob's own index, 0..=8);
  - `Row::Global` effect two-state/short keys (`ON`, `FREE`/`PING`, `FAST`/`SLOW`, etc. that write a slot switch) →
    `RackEffectSwitch { slot, which }` / `RackEffectOn { slot }`;
  - `Row::Global` EQ dials → `RackEqBand { band }`; EQ `ON` → `RackEqOn`.
  Use the existing `Scope`/`Row` value the band already has, not a second target table.
- Continuous controls use `face::hand_begin(state, target, base, learning)` and `face::hand_finish` in the same
  pattern as `row_knobs`/`ui/mod.rs`'s `VOLUME`: display `hand.value`, paint the automated ring when
  `hand.automated` (circle for round knob faces, rectangular accent outline around fader caps/sliders), show
  `(automated)` in the hover readout, write the manual base only when `hand.editable` / `hand_finish` returns a value,
  and mark dirty only on a real change. Keep existing snap-on-release behaviour.
- Discrete keys use the same `hand_begin` predicate: while automated and not capturing they ignore clicks and draw the
  lane's driven on/off state; during a capturing pass (`rack_auto` && `targets.song` && `Phase::Recording`) a click
  writes the manual base so the recorder records it. An automated key wears the rectangular accent outline; its
  tooltip is the plain key tip (keys have no value readout to suffix). Non-automatable doors/cycling keys (`1/2`,
  `SC`, `MOD`, `SOURCE`, heading doors, page switches) stay ordinary controls.
- `Row::Track` controls and strip faders/pans/sends/mutes are unchanged this round (`None` automation target), as
  are device rows in the mixer; their audio automation and recording remain as they are.

## The tests that make it safe

| Test area | What it pins |
| --- | --- |
| Mapping | `tempo_to_lane`/`tempo_from_lane` endpoints (`40`, `300`), clamping and round-trip; `midi::performance` Tempo read/write agrees with the helpers; catalogue(None) includes `Tempo`; `param_label`/`value_kind`/`is_automatable`/`device`/`with_device` written out; `"tempo"` wire serde round-trip and malformed forms become `Unknown`/dropped; `read_rack_base(Tempo)`, `apply_rack_routing(Tempo)`, `rack_overrides`, `ShownAutomation::value_for(Tempo)` |
| Recording | `can_take_over` for `Tempo`: needs `rack_auto` + `song`, refuses clip-only / armed / idle; a recording pass with `rack_auto` + `song` captures a manual tempo nudge into `rack_automation` as a Tempo lane (normalised points) and `UNDO REC`/replace paths still work |
| Playback | `AudioRenderer::render_mono_at` with an override BPM advances the sequencer at the override while the manual atomic is untouched; `Mixer` with a Tempo lane on a playing Song advances the song playhead/bar at the lane BPM, and Pattern playback/stopped uses the manual BPM; synced effect/rack tempo uses the effective BPM; `chopper_stretch::pump` prepares the HI-Q rendition at the driven BPM when the lane is flat and leaves the rendition alone (existing tape fallback) while the lane is moving, without re-rendering every frame |
| Time | `seconds_at_tick` equals the exact linear formula with no lane/disabled/empty lane and for a constant lane; a tempo ramp matches a numerical reference; timeline readout shows the curved total/elapsed |
| UI live | Timeline RACK `LANE` picker offers `TEMPO` and adds/edits a Tempo lane; a Tempo lane drives the top tempo display and rectangular automated outline while playing; tempo nudge keys refuse outside a capturing pass and record during one (display stays on the driven BPM, no touch latch); MIX master fader and representative `Row::Global` effect knob/switch/ON and rack EQ knob/ON show the driven value, refuse the hand, and take over/record during a capturing pass; circular ring on dials, rectangular outline on the tempo well/fader/keys, `(automated)` value hover on continuous controls |
| Persistence | `SAVE_VERSION == 61` pins updated; state with a Tempo lane round-trips; a version-60 document still loads with default/empty automation |
| Regressions | All 17 existing demo contracts and renders unchanged; existing automation/clip/timeline/mixer unit and live tests green; `./docs/guide/check.sh` green |

## What is left to the builder

- Exact signatures of the per-block renderer tempo path and the timeline/arranged-render tick-to-seconds helper,
  and whether the helper lives in `automation.rs` or `ui::display`.
- The exact internal shape of the optional target parameter in the mixer panel painters (one helper struct or
  additional `Option<AutomationTarget>` parameters), provided there is one mapping from `Row`/control to target and
  no duplication of the target catalogue.
- Scheduling/sampling details for `seconds_at_tick` (step size, caching) and for `demo_render`'s variable bar
  lengths, provided playback, the timeline readout and renders agree within the tests.
- Tests' exact helper construction for live egui frames and synthetic racks, following the existing
  `tests/automation.rs`, `tests/automation_live.rs` and `tests/timeline_live.rs` harnesses.
