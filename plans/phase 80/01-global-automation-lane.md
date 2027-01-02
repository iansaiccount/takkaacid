# Global automation lane: tempo and rack controls Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Make the timeline's `RACK` row automate tempo as well as master/rack effects/EQ, make a tempo lane drive
playback, the clock, recording and CHOPPER preparation, and make the MIX face's global controls show and obey their
lanes.

**Architecture:** `AutomationTarget::Tempo` joins the rack target catalogue with a normalised `0..=1` ↔ `40..=300 BPM`
mapping shared with the MIDI tempo target. `RackOverrides.tempo` is resolved per block in `Mixer` and passed as an
override BPM into the renderers and effect engines without touching the manual `tempo_bpm` atomic. The timeline
clock integrates the tempo curve through one `seconds_at_tick` helper. MIX global controls use the existing
`ui::face::{hand_begin, hand_finish}` rule with a rectangular automated-outline helper for non-round controls.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** [`docs/superpowers/specs/2027-01-02-global-automation-design.md`](../../docs/superpowers/specs/2027-01-02-global-automation-design.md)

## Global Constraints

- No `_` arm on any catalogue enum (`AutomationTarget` matches are written out everywhere).
- One mapping per question: `automation::tempo_to_lane` / `tempo_from_lane` are the only BPM ↔ `0..=1` arithmetic;
  `midi::performance::PerformanceTarget::Tempo`, the mixer, UI and recorder call them.
- Audio path allocates nothing and takes no lock; the tempo override is a copied `Option<f32>`/`f32` through the
  existing per-block resolve. `SharedState::tempo_bpm`/`Rack::tempo_bpm()` is the manual base and is never written by
  playback automation.
- `SAVE_VERSION` bumps 60 → 61 because `AutomationTarget` gains wire control `"tempo"`; no other saved field
  changes. Update the three version pins in `tests/persist.rs` and add round-trip/old-version tests.
- Tempo automation is Song-only (`automation::playback_tick`); Pattern playback, Paused and Stopped keep the manual
  tempo, and `ShownAutomation` is empty while stopped.
- Existing 17 demos and their renders/contracts stay identical; no demo gains a tempo lane in this round.
- UI automation rule: automated control shows the lane value and refuses the hand unless `can_take_over` is true;
  during takeover it shows the manual base while the hand holds it. Round dial faces keep `face::paint_automated`'s
  circle; rectangular controls/keys/faders get a rectangular accent outline (same accent ink/stroke as
  `panel::learn_highlight`). Continuous controls show `(automated)` in their value tooltip; discrete keys show the
  driven lit state and outline only.
- `chopper_stretch::pump` prepares at the driven BPM only while the lane is flat at the current playhead; while a
  tempo curve is moving it leaves the attached rendition in place (existing tape-speed fallback, no per-frame
  re-render storm).
- Gates after code/guide tasks (one cargo writer at a time): `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` when the
  guide moves. Kill any app/Xvfb started for checks by exact PID.

## Review Focus

Five inputs/failure modes the spec implies and the tests must cover:

1. **Empty, disabled or absent Tempo lane / zero-BPM edge** — playback, readout, `seconds_at_tick` and CHOPPER prep
   fall back to the manual BPM; `tempo_from_lane(0.0)` is `MIN_BPM` (40), never a division by zero.
2. **Transport edges under tempo automation** — stopping, pausing, seeking/bar-stepping, looping or song end clears
   or re-applies the override cleanly; manual BPM returns when stopped/paused; no stale tempo sticks.
3. **Per-block consistency across the rack** — every renderer, both strip effect slots, rack effects and the pump get
   the same block BPM; no allocation/lock on the audio path; multiple devices stay aligned at bar lines.
4. **Recording and external tempo sources** — capture with `rack_auto` + `SONG` writes Tempo points at the right
   tick (overdub/replace/undo); outside capture nudges refuse without dirtying; a learned MIDI tempo fader / MIDI
   clock follower still writes the manual base without corrupting the lane or saved BPM.
5. **MIX global controls under automation** — master fader, rack effect dials/switches/ON and rack EQ dials/ON show
   the driven value, refuse drags/clicks outside capture, take over and record during capture, keep snap-on-release
   and layout fit at 0.65×/1×/1.6×; a missing strip/first-frame rack mirror does not panic.

## File Structure

- `rust/crates/acid-app/src/automation.rs` — `Tempo` target, mapping helpers, `RackOverrides.tempo`,
  `read_rack_base`/`apply_rack_routing`/`ShownAutomation`/`can_take_over`, `seconds_at_tick`, tempo-at-playhead
  helper for CHOPPER prep if placed here.
- `rust/crates/acid-app/src/midi/performance.rs` — use the shared tempo helpers for `PerformanceTarget::Tempo`.
- `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 61` and version-history note.
- `rust/crates/acid-app/src/audio/renderer.rs` — tempo-override renderer entry point.
- `rust/crates/acid-app/src/audio/mixer.rs` — resolve effective block BPM and pass it to renderers/effects/pump.
- `rust/crates/acid-app/src/chopper_stretch.rs` — flat/moving tempo policy for HI-Q preparation.
- `rust/crates/acid-app/src/ui/face.rs` — `paint_automated_rect` rectangular outline helper.
- `rust/crates/acid-app/src/ui/mod.rs` — driven tempo readout + outline.
- `rust/crates/acid-app/src/ui/tape.rs` — nudge arrow gate via the takeover predicate.
- `rust/crates/acid-app/src/ui/transport.rs` — `tempo_nudge_editable(rack, panel)` predicate.
- `rust/crates/acid-app/src/main.rs` — gate tempo requests/performance nudges with that predicate.
- `rust/crates/acid-app/src/ui/timeline.rs` — curved elapsed/total clock readout.
- `rust/crates/acid-app/src/ui/mixer_panel.rs` — optional `AutomationTarget` on global master/effect/EQ controls.
- `rust/crates/acid-app/src/demo_render.rs` — curved bar lengths for a Tempo lane.
- Tests: `tests/automation.rs`, `tests/clip_automation.rs`, `tests/persist.rs`, `tests/automation_live.rs`,
  `tests/transport_live.rs`, `tests/timeline_live.rs`, `tests/mixer_live.rs`, `tests/chopper_live.rs`,
  `tests/demo_levels.rs`, plus the relevant module unit tests.
- Guide: `docs/guide/src/30-song-and-timeline.md`, `20-reference.md`, `docs/guide/check.sh` (and README only if a
  claim becomes false).

---

### Task 1: Tempo automation target, mapping, wire and save version

**Files:**
- Modify: `rust/crates/acid-app/src/automation.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/automation.rs`, `tests/clip_automation.rs`, `tests/persist.rs`

**Interfaces:**
- Consumes: existing `AutomationTarget`, `Rack`, `CompiledSong`, `MIN_BPM`/`MAX_BPM`/`clamp_bpm`.
- Produces: `AutomationTarget::Tempo`; `pub fn tempo_to_lane(bpm: f32) -> f32`;
  `pub fn tempo_from_lane(value: f32) -> f32`; `RackOverrides { pub tempo: Option<f32>, .. }`
  (normalised lane value); `SAVE_VERSION: u32 = 61`.

- [ ] **Step 1: Write failing tests** in `tests/automation.rs`:
  - `tempo_target_maps_bpm_and_round_trips`: `tempo_from_lane(0.0) == 40.0`, `tempo_from_lane(1.0) == 300.0`,
    `tempo_from_lane(tempo_to_lane(92.0)) ≈ 92.0`, clamps at both ends;
    `AutomationTarget::catalogue(None)` contains `Tempo` immediately after `Master`;
    `Tempo.param_label() == "TEMPO"`, `value_kind() == Continuous`, `is_automatable()`,
    `device() == None`, `with_device(1) == None`.
  - Serde: `serde_json::to_value(Tempo)["control"] == "tempo"`, round-trips back to `Tempo`; a malformed
    device-qualified `{"control":"tempo","device":1}` and unknown control become `Unknown` and are dropped by
    `sanitize_lanes(None, ...)`.
  - `read_rack_base(Tempo, &rack) == Some(tempo_to_lane(rack.tempo_bpm()))`;
    `rack_overrides(Some(&song), 0).tempo == Some(lane_value)` and `ShownAutomation::value_for(Tempo)` returns it.
  - Extend `can_take_over_requires_a_capturing_recording_pass` with `Tempo`: false for armed/idle/no arm; true only
    with `rack_auto && targets.song`; false with `clip` only.
  - Extend `tests/automation.rs` recorder test (or add `a_recording_pass_captures_a_tempo_move`) to change manual
    tempo during a `rack_auto` + `Song` recording pass and assert a `rack_automation` `Tempo` lane gets normalised
    points.
  - Extend `tests/clip_automation.rs` with `AutomationTarget::Tempo.with_device(1) == None` and a clip envelope
    targeting `Tempo` being rejected by `sanitize_envelopes`.
  - `tests/persist.rs`: update the three `SAVE_VERSION` pins from 60 to 61; add
    `a_tempo_lane_survives_save_and_load` constructing a `SavedState` with a `rack_automation` Tempo lane, writing
    and reading it back, and asserting the lane/target/points survive version 61; keep/verify an old version-60
    document loads with no/empty automation.
  - Add `a_manual_tempo_move_leaves_an_existing_tempo_lane_unchanged` (or equivalent): changing the manual
    `Rack::tempo_bpm()` changes `read_rack_base(Tempo)` but does not mutate an existing `rack_automation` Tempo
    lane's points, pinning the base-vs-lane separation MIDI clock/learned-tempo moves rely on.
- [ ] **Step 2: Run failing tests** with `cargo nextest run --workspace` or targeted tests; expect compile failures
  for the missing `Tempo` variant/helpers.
- [ ] **Step 3: Implement**:
  - Add `Tempo` to `AutomationTarget` and every exhaustive match in `automation.rs` (enum value kind, automatable,
    device, label `"TEMPO"`, catalogue(None) after `Master`, `with_device` -> None, serialize `"tempo"`, deserialize
    no-device `"tempo"`, `read_base` unreachable rack arm, `read_rack_base`, device/strip no-op arms,
    `apply_rack_routing` setting `out.tempo = Some(value)`, `ShownAutomation::value_for`, `can_take_over` rack arm).
  - Add the two helper functions in `automation.rs` importing `acid_core::timing::{MIN_BPM, MAX_BPM, clamp_bpm}`;
    use `clamp_bpm` and clamp the lane value to `0..=1`.
  - In `midi/performance.rs`, replace the inline `Tempo` read/write arithmetic with `tempo_to_lane` /
    `tempo_from_lane` (remove now-unused `MIN_BPM`/`MAX_BPM` imports if applicable); add/adjust a focused tempo
    read/write test if the module has one.
  - `persist.rs`: `SAVE_VERSION = 61`; append to the version-history doc comment that 61 added the `AutomationTarget::Tempo`
    rack target (`"tempo"`). No other serialized shape changes.
- [ ] **Step 4: Run targeted tests then gates** (`cargo nextest run --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`); update `## Progress`; commit.

---

### Task 2: Tempo playback path (mixer, renderers, synced effects, CHOPPER stretch)

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs`
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`
- Modify: `rust/crates/acid-app/src/chopper_stretch.rs`
- Test: `rust/crates/acid-app/tests/automation.rs`, `tests/renderer.rs`, `tests/chopper_live.rs`

**Interfaces:**
- Consumes: `RackOverrides.tempo`, `tempo_from_lane`, `shown_automation`, `Rack::tempo_bpm()`,
  CHOPPER `ChopperStretch::matches`/`attach_chopper_stretch`.
- Produces: `AudioRenderer::render_mono_at(&mut self, out: &mut [f32], tempo_bpm: Option<f32>)` (existing
  `render_mono` calls it with `None`); `Mixer` resolves `ResolvedRack.tempo_bpm: Option<f32>` (BPM) and an effective
  block BPM used by renderers, slot/rack effects and the pump; `chopper_stretch::pump` flat-vs-moving policy with
  `prepare` keeping its existing signature.

- [ ] **Step 1: Write failing tests**:
  - In `tests/automation.rs` (or `tests/renderer.rs`): `a_renderer_takes_the_block_tempo_override_without_changing_the_manual_tempo`
    — an Acid renderer with a pattern, manual `tempo_bpm = 120`, render the same span with `render_mono` and
    `render_mono_at(Some(240.0))`; the override advances the sequencer/position further and leaves
    `shared.tempo_bpm.get() == 120.0`.
  - In `tests/automation.rs`: `a_tempo_lane_drives_song_playback_and_not_pattern_or_stopped` — build a one-device
    saved song with a `Tempo` lane (e.g. 240 BPM normalised value at tick 0) and manual 120 BPM, play Song through
    `Mixer` for `bar_samples(120)` samples; assert `song_runtime().playhead_tick()` (or bar/step progress) advances
    faster than the same song without the lane (about two bars' worth) and manual `rack.tempo_bpm()` stays 120;
    playing the same arrangement in Pattern source, Paused or Stopped follows manual 120; a disabled/point-less Tempo
    lane falls back to manual 120. Also cover pause/resume, seek/bar-step and loop wrap with a Tempo lane: the override
    follows the new playhead tick and no stale tempo sticks after stop/pause.
  - In `tests/automation.rs`: `all_devices_and_synced_effects_use_the_effective_block_tempo` — with two devices and a
    synced slot `Delay`/rack effect, a Tempo lane moves both devices' bar lines in step and the synced echo lands at
    the lane's BPM interval rather than the manual atomic's; alternatively a `resolve_rack` unit test in
    `audio/mixer.rs` pins `ResolvedRack.tempo_bpm` and the argument passed to `engine.set` alongside a Mixer echo
    check.
  - In `tests/chopper_live.rs`: `the_chopper_prepares_at_a_flat_tempo_lane_and_not_thrash_on_a_moving_one` — Song
    playing with CHOPPER `STRETCH on / LIVE off` and a flat Tempo lane at 180 BPM against manual 120: `pump`
    publishes a rendition matching 180; with a linear/moving Tempo lane, repeated `pump` calls do not replace the
    attached `Arc` every frame (pointer equality / returns false after the first) and leave the engine fallback
    path intact.
- [ ] **Step 2: Run failing tests** (compile error for `render_mono_at`, wrong playback advance).
- [ ] **Step 3: Implement**:
  - `renderer.rs`: add `pub fn render_mono_at(&mut self, out: &mut [f32], tempo_bpm: Option<f32>)` with the body
    of `render_mono`; make `render_mono` delegate `render_mono_at(out, None)`. After device overrides are applied
    and before `self.push(&params)`, set `params.tempo_bpm = bpm` when `Some`.
  - `mixer.rs`: `ResolvedRack` gains `tempo_bpm: Option<f32>` = `rack_overrides.tempo.map(tempo_from_lane)`;
    in `Mixer::render` compute `effective_bpm = rack_resolved.tempo_bpm.unwrap_or(manual_rack_bpm)` once per block
    and use it for `pump_step`, `render_slot` (add an effective BPM argument and use it for
    `engine.set(&strip.slots[index], tempo)` instead of `slot.state.tempo_bpm.get()`), `render_rack`, and the
    renderer call `render_mono_at(frame, rack_resolved.tempo_bpm)`. No allocation/lock introduced.
  - `chopper_stretch.rs`: keep `prepare` signature and manual behavior; extract `fn prepare_with_bpm(shared,
    sample_rate, bpm) -> bool` (or equivalent) and in `pump` compute the shown Tempo lane value/BPM at the current
    playhead via `shown_automation(rack)` + `rack.arrangement().rack_automation`/`playhead_tick`; detect flat by
    comparing `lane_value` at the current and next tick. If flat, call `prepare_with_bpm(..., bpm)`; if moving, skip
    preparing for that device (leave the attached rendition). Existing tests calling `prepare`/`pump` stay green.
- [ ] **Step 4: Run targeted tests then all three cargo gates**; update `## Progress`; commit.

---

### Task 3: Tick-to-seconds helper, timeline clock and `demo_render`

**Files:**
- Modify: `rust/crates/acid-app/src/automation.rs`
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/demo_render.rs`
- Test: `rust/crates/acid-app/tests/automation.rs`, `tests/timeline_live.rs`, `tests/demo_levels.rs`

**Interfaces:**
- Consumes: `AutomationLane`, `lane_value`, `tempo_from_lane`, `display::song_seconds`, `Rendered`/`Bar`.
- Produces: `pub fn seconds_at_tick(tick: u64, tempo: Option<&AutomationLane>, manual_bpm: f32) -> f32` in
  `automation.rs`; timeline readout and `demo_render::render_song` use it.

- [ ] **Step 1: Write failing tests**:
  - `tests/automation.rs`: `seconds_at_tick_follows_the_tempo_curve` — no lane, disabled lane and empty lane equal
    `song_seconds` exactly (e.g. tick 96 at 120 BPM = 2.0 s; tick 0 = 0); a constant lane at 240 BPM equals the
    linear formula at 240; a ramp (e.g. 120→240 across two bars) matches a 1-tick numerical reference within a
    small tolerance (e.g. ±0.02 s at tick 192).
  - `tests/timeline_live.rs`: a song with a Tempo lane and a known playhead paints the curved elapsed/total clock
    text (differs from the manual-BPM linear `song_seconds` result; no-lane songs keep the existing text).
  - `tests/demo_levels.rs`: `a_demo_with_a_tempo_lane_renders_its_curved_length` — a synthetic full-rack Demo with a
    Tempo lane renders `end_bar()` bars, `per_pattern.len() == end_bar()`, every bar audible, and total sample count
    matching `seconds_at_tick(end_tick, Some(&lane), manual_bpm) * SAMPLE_RATE` within block rounding; the existing
    seventeen demo render tests remain byte-for-byte length-equal.
- [ ] **Step 2: Run failing tests**.
- [ ] **Step 3: Implement**:
  - `automation.rs`: add `seconds_at_tick` using 1-tick = `2.5 / bpm` seconds; without an enabled non-empty lane call
    `crate::ui::display::song_seconds(tick, manual_bpm)` (or the same formula); with a lane integrate at
    `SONG_SNAP_TICKS` midpoints, clamping tick to evaluable `u32` range safely (no panic for large ticks).
  - `ui/timeline.rs`: find the `Tempo` lane in `arrangement.rack_automation` and use `seconds_at_tick` for both
    elapsed (`playhead_tick`) and total (`total_bars * TICKS_PER_BAR`) text; manual `shared.tempo_bpm.get()` stays
    the fallback.
  - `demo_render.rs`: keep the exact existing `bar_samples(demo.state.bpm)` path when there is no enabled Tempo lane;
    when one exists, compute each bar's sample span from cumulative `seconds_at_tick` differences (rounded to whole
    `BLOCK`s so rounding does not accumulate across bars) via a generalized `render_samples(n, fill)` helper, and
    call the mixer for that span; keep one `Bar` per arrangement bar.
- [ ] **Step 4: Run targeted tests then all three cargo gates**; update `## Progress`; commit.

---

### Task 4: Tempo UI — driven readout, automated outline, nudge gate and RACK lane picker

**Files:**
- Modify: `rust/crates/acid-app/src/ui/face.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/tape.rs`
- Modify: `rust/crates/acid-app/src/ui/transport.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/automation_live.rs`, `tests/transport_live.rs`, `tests/timeline_live.rs`

**Interfaces:**
- Consumes: `AutomationTarget::Tempo`, `tempo_from_lane`/`tempo_to_lane`, `face::hand_begin`,
  `automation::can_take_over`, `shown_automation`, `panel::tempo_display_rect`.
- Produces: `face::paint_automated_rect(painter, rect, scale, palette)` (rectangular accent outline);
  `transport::tempo_nudge_editable(rack: &Rack, panel: &PanelState) -> bool` (true when no Tempo lane drives or
  `can_take_over(&panel.record, AutomationTarget::Tempo)`); tempo display/readout and `tempo_stepper` arrows gated.

- [ ] **Step 1: Write failing tests**:
  - `tests/automation_live.rs`:
    - `rack_lane_picker_offers_tempo_and_adds_its_lane`: with the timeline open and no rack lanes, open the RACK
      lane picker and assert the painted picker includes `TEMPO`; apply `Request::AddLane { device: None, target:
      AutomationTarget::Tempo }` (through the same edit path as the existing rack-picker test) and assert a
      `Tempo` lane exists and the lane row paints `RACK TEMPO`.
    - `a_tempo_lane_drives_the_readout_and_the_nudge_keys_refuse_outside_capture`: with the rack playing a Song and
      a Tempo lane at a known BPM (and `panel.automation = shown_automation(&rack)`), painted tempo text is the lane
      BPM and an automated rectangular outline is painted at `panel::tempo_display_rect`; clicking `TEMPO +`/`-`
      raises no nudge request (or `transport::Request::NudgeTempo` is gated off by `tempo_nudge_editable`) and
      applying the request path leaves `rack.tempo_bpm()` and `panel.dirty` unchanged; during a capturing pass
      (`record.phase = Recording`, `record.targets.song = true`, `record.rack_auto = true`), the nudge is allowed and
      writes the manual BPM while the display stays on the driven lane BPM (no `automation_touch` latch).
  - `tests/transport_live.rs` (or `main.rs` unit test): `tempo_nudge_editable` refuses with an active playing Tempo
    lane outside recording, allows recording capture, and allows when no lane is active/stopped; coordinate with the
    main request path (`Request::NudgeTempo` and performance `tempo_up/down`) so refused requests do not dirty the
    session.
  - Existing `tests/transport_live.rs::tempo_nudges_land_on_whole_bpm_within_range` and tempo-learn tests stay green.
- [ ] **Step 2: Run failing tests**.
- [ ] **Step 3: Implement**:
  - `face.rs`: add `paint_automated_rect` using `rect_stroke` with `p.led_accent` and the same stroke style as the
    circle ring; leave `paint_automated` for round faces.
  - `ui/mod.rs`: set `state.tempo` from `state.automation.value_for(Tempo).map(tempo_from_lane)` fallback
    `shared.tempo_bpm.get()`; when automated paint `paint_automated_rect` around `panel::tempo_display_rect`.
  - `ui/tape.rs`: gate the two tempo arrow clicks with `face::hand_begin(state, AutomationTarget::Tempo,
    tempo_to_lane(shared.tempo_bpm.get()), learning).editable` (no `automation_touch` latch); refused clicks do not
    set `asked`.
  - `ui/transport.rs`: add `tempo_nudge_editable(rack, panel)`; `main.rs` checks it before `apply_nudge` for
    `Request::NudgeTempo` and for `apply_performance_requests`' `tempo_up`/`tempo_down`; a refused nudge leaves the
    manual BPM and `panel.dirty` unchanged. `apply_nudge` itself stays the low-level manual writer.
  - Keep the lane picker/card geometry fitting with the extra target (run the existing scale-fit and picker tests).
- [ ] **Step 4: Run targeted tests then all three cargo gates**; update `## Progress`; commit.

---

### Task 5: MIX face global controls obey the automation lanes

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/face.rs` (only reuse `paint_automated_rect`; no new helper unless needed)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`

**Interfaces:**
- Consumes: `AutomationTarget` rack variants (`Master`, `RackEffectKnob`, `RackEffectSwitch`, `RackEffectOn`,
  `RackEqBand`, `RackEqOn`), `face::{hand_begin, hand_finish, paint_automated, paint_automated_rect}`,
  `can_take_over`, `PanelState::automation`.
- Produces: optional `AutomationTarget` plumbing in `mixer_panel` helpers:
  `knob_cell(..., auto_target: Option<AutomationTarget>)`, `bool_key(..., auto_target: Option<AutomationTarget>)`
  (taking `&mut PanelState`), and master-fader hand handling; one mapping from `Row::Global` / column / slot /
  control index to those rack targets, with `None` passed for `Row::Track` and strip controls.

- [ ] **Step 1: Write failing tests** in `tests/mixer_live.rs` using its `drag_knob`/`click_in`/`design_screen`
  harness:
  - `the_automated_master_fader_shows_and_refuses_outside_capture`: set `panel.automation` with
    `AutomationTarget::Master` overridden to a value different from `global.master`; assert the fader/readout shows
    the driven value (and rectangular outline/hover `(automated)`), a drag leaves `global.master` unchanged and does
    not dirty; set `panel.record` to a recording capture (`rack_auto`, `targets.song`, `Phase::Recording`) and drag:
    the fader moves the manual base, records/hand state follows.
  - `an_automated_global_effect_knob_and_key_obey_the_lane`: automate a `Row::Global` reverb `RackEffectKnob`
    (e.g. slot 0 knob 0 `SIZE`), its `RackEffectOn` key and a switch (e.g. delay `PING`/`FREE` or compressor
    `FAST`): driven display/lit state and ring/outline; clicks/drags refused outside capture; during capture a drag
    writes the manual global knob and a click toggles the manual base, recording into the lane state.
  - `an_automated_rack_eq_knob_and_on_key_obey_the_lane`: same for `RackEqBand`/`RackEqOn`.
  - Existing `mixer_live` tests (master fader manual drag, rack/track distance tests, learn highlighting, fits at
    scales) remain green; add a scale-fit check for any new outline at 0.65/1/1.6 if needed.
- [ ] **Step 2: Run failing tests**.
- [ ] **Step 3: Implement**:
  - In `mixer_panel.rs`, map the global row (`Row::Global`) controls to rack targets: slot knobs
    `RackEffectKnob { slot, knob: index as u8 }`, slot switches/keys `RackEffectSwitch { slot, which }`, ON keys
    `RackEffectOn { slot }`, EQ bands `RackEqBand { band }`, EQ ON `RackEqOn`; master fader `Master`.
    `Row::Track` and strip faders/pans/sends/effects pass `None` (unchanged this round). Do not add a second target
    list — derive from the existing `Row`/`Column`/slot/knob index and `EqBand`.
  - `knob_cell`: call `face::hand_begin` with the optional target and current `source.get()`; show `hand.value`;
    paint circular ring for automated dials and include `(automated)` in the value hover; write `source.set` only
    when `hand_finish` returns a published value and the value changed; preserve snap-on-release and dirty rules.
  - `bool_key`: take `&mut PanelState`, use `hand_begin`/`hand.value` for the lit state; if automated and not
    editable, ignore the click; during editable capture click writes the base and dirties; paint rectangular outline
    when automated. Keep learn picks/pages/doors unchanged.
  - `draw_master`: same hand rule for `AutomationTarget::Master`; fader cap uses `hand.value`; paint rectangular
    outline around the fader/cap when automated; hover shows `(automated)`; drag writes `global.master` only when
    editable/hand_finish permits; no dirty on refused drags.
  - Ensure existing track-row and strip interactions and learn targeting are untouched.
- [ ] **Step 4: Run targeted tests then all three cargo gates**; update `## Progress`; commit.

---

### Task 6: Guide, README and check pins

**Files:**
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Modify: `docs/guide/src/20-reference.md` (and any other page naming rack automation targets/tempo controls)
- Modify: `docs/guide/check.sh`
- Modify: `README.md` only where a claim is now false
- Modify: `plans/phase 80/01-global-automation-lane.md` Progress

**Interfaces:**
- Consumes: the behaviour and names from Tasks 1–5.
- Produces: a consistent book and guide check; no screenshots unless a picture becomes contradictory (record why).

- [ ] **Step 1:** Update `30-song-and-timeline.md`: the `RACK` row is the global automation lane; its targets include
  `TEMPO` (0..=100% ↔ 40..=300 BPM); a tempo lane drives Song playback/readout/clock; tempo nudge controls follow
  the takeover rule; MIX master fader and global rack effect/EQ rows show/refuse/take over; timeline clock follows
  the curve; HI-Q CHOPPER prepares at flat lane tempo and uses its existing tape fallback during a moving ramp.
  Update `20-reference.md` target/tempo/MIX references and any "fifteen rows"/tempo target list counts.
- [ ] **Step 2:** Add/update `docs/guide/check.sh` positive pins and `gone` guards for the new facts (TEMPO target,
  BPM range/readout, global MIX takeover, curved clock, CHOPPER fallback wording); keep existing pins true. Check
  whether any screenshot needs a retake (expected no layout change; record "no screenshot needed" in Progress with
  the reason).
- [ ] **Step 3:** Run `./docs/guide/check.sh`; fix pins; commit.

---

### Task 7: Independent review, fixes and PR

**Files:** all branch changes and this plan's Progress.
- [ ] **Step 1:** Dispatch a fresh read-only reviewer subagent (not the session/writers) with this plan's
  Files/Interfaces and the branch diff against `main`; ask the AGENTS.md review questions (plan scope, conventions,
  untested/deferred work).
- [ ] **Step 2:** Fix all findings on the branch; record findings and resolutions in Progress (ask the player only
  for player decisions).
- [ ] **Step 3:** Run all four gates, check no app/Xvfb from this work remains, push branch `phase-80-global-automation`
  and open the PR against `main` (never push directly to `main`).

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `tests/automation.rs` mapping/serde/catalogue/recorder tests | `TEMPO` target endpoints 40/300 BPM, round-trip, wire `"tempo"`, malformed/unknown drops, catalogue order, `read_rack_base`/`rack_overrides`/`ShownAutomation`, `can_take_over` rack arm, recording captures tempo moves |
| `tests/clip_automation.rs` | `Tempo` has no device and cannot be a clip envelope |
| `tests/persist.rs` | `SAVE_VERSION == 61`, Tempo lane save/load round-trip, old version-60 loads |
| `tests/automation.rs` / `tests/renderer.rs` playback tests | `render_mono_at` override advances sequencer and leaves manual tempo untouched; Mixer Song playhead advances at lane BPM; Pattern/stopped manual; synced effect/rack tempo effective |
| `tests/chopper_live.rs` | HI-Q prep at flat tempo lane; moving lane does not re-render every frame and leaves fallback |
| `tests/automation.rs` `seconds_at_tick` + `tests/timeline_live.rs` + `tests/demo_levels.rs` | exact no-lane/constant formula, ramp tolerance, curved timeline clock, curved `render_song` length, existing demo lengths unchanged |
| `tests/automation_live.rs` / `tests/transport_live.rs` | RACK picker offers/adds `TEMPO`, driven readout/outline, nudge refusal and capture takeover, no touch latch |
| `tests/mixer_live.rs` | automated master/global effect knob+key+ON/rack EQ knob+ON display, refusal outside capture, takeover/record during capture, manual behavior unchanged |
| `docs/guide/check.sh` | new guide facts and pins green; all existing pins/gone guards retained |
| Existing suites | all 17 demos, contracts, automation/clip/mixer/timeline/renderer tests green |

## Non-goals

- No separate `GLOBAL` lane; no rename/move of the `RACK` row; no new lane layout/scroll/MAX.
- No automation of global swing, song key, loop, transport, grid; `Tempo` is the only new `AutomationTarget`.
- No track-row MIX or strip-fader/pan/send/mute automation hand work this round; no clip-envelope rack targets.
- No new MIDI learn target, template, shortcut, device/effect kind, face or layout; learned MIDI tempo and the
  external MIDI clock follower keep writing the manual base as before.
- No new screenshots unless a guide picture contradicts the new behaviour.

## Progress

- Design — approved: `docs/superpowers/specs/2027-01-02-global-automation-design.md` on branch
  `phase-80-global-automation`; builder-check completed with four settled calls recorded in the spec.
- Task 1 — done: added `AutomationTarget::Tempo` (continuous, `TEMPO`, wire `"tempo"`, `catalogue(None)` after
  `Master`, no device), one `automation::tempo_to_lane`/`tempo_from_lane` pair over `MIN_BPM..=MAX_BPM` used by
  `midi::performance::PerformanceTarget::Tempo`, `RackOverrides.tempo`, `read_rack_base`, `apply_rack_routing`,
  `ShownAutomation::value_for` and `can_take_over`; `SAVE_VERSION` 60 -> 61 with version-history note. Tests:
  `tests/automation.rs` `tempo_target_maps_bpm_and_round_trips`,
  `a_recording_pass_captures_a_tempo_move`, `a_manual_tempo_move_leaves_an_existing_tempo_lane_unchanged`, and
  extended `can_take_over_requires_a_capturing_recording_pass`; `tests/clip_automation.rs`
  `a_clip_envelope_targeting_tempo_is_rejected` and `Tempo.with_device`; `tests/persist.rs` version-61 pins,
  `a_tempo_lane_survives_save_and_load`, `a_version_60_document_loads_with_empty_automation`; unit test
  `midi::performance::tests::tempo_dial_agrees_with_the_shared_lane_mapping`. Gates: nextest workspace 3672 passed
  (1 skipped), clippy clean, fmt clean.
- Task 2 — done: `AudioRenderer::render_mono_at(out, tempo_bpm)` applies the override after device overrides and
  before `push`, with `render_mono` delegating `None`; `ResolvedRack.tempo_bpm` carries
  `rack_overrides.tempo.map(tempo_from_lane)` and one `effective_bpm` is used per block for every renderer, both strip
  effect slots, rack effects and the pump beat; manual `tempo_bpm` atomic untouched. `chopper_stretch::pump` computes
  the shown Tempo lane BPM and flatness at the playhead and tick+1, preparing at the lane BPM only when flat and
  leaving the attached rendition when moving; `prepare` keeps its signature via `prepare_with_bpm`. Tests:
  `tests/automation.rs` `a_renderer_takes_the_block_tempo_override_without_changing_the_manual_tempo`,
  `a_tempo_lane_drives_song_playback_and_not_pattern_or_stopped`,
  `a_tempo_lane_follows_seek_bar_step_and_loop_wrap`,
  `all_devices_and_synced_effects_use_the_effective_block_tempo`; `audio/mixer.rs` unit test of the same name pins
  `resolve_rack` tempo BPM (None outside Song tick) and the synced quarter-note echo interval passed to
  `Engine::set` at 240 vs 120 BPM; `tests/chopper_live.rs`
  `the_chopper_prepares_at_a_flat_tempo_lane_and_not_thrash_on_a_moving_one`. Gates: nextest workspace 3679 passed
  (1 skipped), clippy clean, fmt clean. Ruling: the synced-echo interval is pinned at the `Engine::set` seam in
  `audio/mixer.rs` rather than through a single-note Mixer render, where the existing delay silent-run skip would
  drop a lone long echo; the Mixer integration test pins both devices' aligned stepping at the lane BPM.
- Task 3 — done: `automation::seconds_at_tick` returns `ui::display::song_seconds` exactly for no/disabled/empty
  lanes and otherwise integrates `2.5 / bpm` at `SONG_SNAP_TICKS` midpoints over the lane, extrapolating past the
  last point at its BPM so large ticks are finite and fast. `ui/timeline.rs` passes the arrangement's Tempo lane to
  it for both elapsed and total clock text (manual `tempo_bpm` fallback). `demo_render::render_song` keeps the exact
  `bar_samples` path when no enabled Tempo lane exists; with one, each bar spans the difference of cumulative
  `seconds_at_tick` sample positions rounded up to whole `BLOCK`s (no accumulated drift) through a shared
  `render_samples` helper. Tests: `tests/automation.rs` `seconds_at_tick_follows_the_tempo_curve` (linear exactness,
  constant lane, 120->240 ramp vs 1-tick reference, large tick finite); `tests/timeline_live.rs`
  `a_tempo_lane_curves_the_elapsed_and_total_clock`; `tests/demo_levels.rs`
  `a_demo_with_a_tempo_lane_renders_its_curved_length`; the existing seventeen demo renders keep their
  `bar_samples * bars` lengths. Gates: nextest workspace 3682 passed (1 skipped), clippy clean, fmt clean.
- Task 4 — done: `ui::face::paint_automated_rect` draws the 1 px `p.led_accent` outline over
  `panel::learn_highlight_bounds` with `rect_stroke` and the round ring's stroke, while `paint_automated` stays for
  round dials. `ui::draw_panel` sets `state.tempo` from the shown Tempo lane via `tempo_from_lane` and paints the
  outline over `panel::tempo_display_rect` while automated; without a lane it keeps `shared.tempo_bpm`. `ui::tape`
  gates both tempo arrow clicks with `face::hand_begin(Tempo, ...).editable` (a refused click emits no request; no
  `automation_touch` latch). `ui::transport::tempo_nudge_editable(rack, panel)` is true when the playing Song's shown
  automation has no Tempo override or `can_take_over(&panel.record, Tempo)`; `main.rs`'s shared `apply_tempo_nudge`
  gates both `Request::NudgeTempo` and performance `tempo_up`/`tempo_down` before `apply_nudge`, keeping the manual
  writer low-level and leaving manual BPM and `panel.dirty` untouched on refusal. The RACK picker already derives from
  `AutomationTarget::catalogue(None)`, so it offers `TEMPO` and adds its lane with no geometry change; the geometry
  test now also checks the rack catalogue's 30 keys at 0.65/1/1.6×. Tests: `tests/automation_live.rs`
  `rack_lane_picker_offers_tempo_and_adds_its_lane`,
  `a_tempo_lane_drives_the_readout_and_the_nudge_keys_refuse_outside_capture` (driven readout/outline, refused keys,
  capture takeover writing manual BPM while the readout stays driven and no touch latch); `tests/transport_live.rs`
  `tempo_nudge_editable_follows_the_tempo_lane_and_capture`; `main.rs` unit test
  `a_refused_performance_tempo_nudge_leaves_tempo_and_dirty_alone`. Gates: nextest workspace 3686 passed (1 skipped),
  clippy clean, fmt clean. Ruling: the gate is shared by the two main request paths through one `apply_tempo_nudge`
  helper so `Request::NudgeTempo` and performance nudges cannot answer differently.
- Task 5 — done: `ui/mixer_panel.rs` maps the global row to rack automation targets from `Row`/column/slot/index/
  `EqBand` (`RackEffectKnob`, `RackEffectSwitch`, `RackEffectOn`, `RackEqBand`, `RackEqOn`) and the master fader to
  `Master`, passing `None` for the track row and strip controls. `knob_cell` and `draw_master` use
  `face::{hand_begin, hand_finish}`, show `hand.value`, paint the circular automated ring / rectangular
  `face::paint_automated_rect` outline, add `(automated)` to the value hover, publish only on a real manual change and
  keep snap-on-release; `bool_key` takes `&mut PanelState`, uses `hand_begin` for driven captions/lit state, refuses
  clicks outside capture and writes the manual base only during capture, with rectangular outlines and plain key
  tips. Non-automatable doors/cycling keys, track-row controls and strip faders/pans/sends stay ordinary. Added
  `boxed::dial_face` so the automated ring uses the dial's own geometry rather than a second copy. Tests:
  `tests/mixer_live.rs` `the_automated_master_fader_shows_and_refuses_outside_capture`,
  `an_automated_global_effect_knob_and_key_obey_the_lane`,
  `an_automated_rack_eq_knob_and_on_key_obey_the_lane`; `ui/mixer_panel.rs` unit test
  `the_automated_ring_and_outline_fit_their_cells_at_every_scale`; added `common::painted_circles` so the ring walker
  lives in the shared harness. Gates: nextest workspace 3690 passed (1 skipped), clippy clean, fmt clean. Ruling:
  `boxed::dial_face` and `common::painted_circles` are small shared helpers needed to paint/assert the ring without a
  duplicated geometry or a second shape walker.
- Task 6 — done: the book now describes the `RACK` row as the rack's one global automation lane with `MASTER`, `TEMPO`
  (`0..=100%` mapped linearly to `40..=300 BPM`, lane row `RACK TEMPO`), the rack EQ and both rack effect slots;
  `30-song-and-timeline.md` gains "The tempo lane and the global controls" covering the driven `SONG` playback/readout/curved
  clock, the nudge refusal and capture takeover with no touch latch, the manual tempo/learned MIDI/external clock base,
  MIX master and `GLOBAL` rack effect/EQ driven display/refusal/takeover, and the HI-Q CHOPPER flat/moving lane policy.
  The same facts were aligned in `04-the-face.md` (driven tempo well outline), `09-playing.md`, `14-midi.md` (lane over
  clock follower), `20-reference.md` (mixer global gestures, tempo nudge row, timeline target list, tempo well,
  CHOPPER flat/moving fallback), `24-the-mixer.md`, `29-performance-templates.md`, `36-the-chopper.md` and
  `40-glossary.md`. `docs/guide/check.sh` gains a Phase 80 block of 19 positive pins and two `gone` guards (old incomplete
  target list, manual-BPM tempo-well claim) while keeping every existing pin and guard true. README checked: no claim is
  now false, so it is unchanged. Screenshots: none needed — no face or layout changed, and the automated outlines appear
  only while a song with an active lane is playing, so no existing guide picture is contradictory. Gates:
  `./docs/guide/check.sh` ok; `cargo nextest run --workspace` 3690 passed (1 skipped); `cargo clippy --workspace
  --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- Task 7 (review fixes) — done: both independent reviews (`.superpowers/review2.md` and
  `.superpowers/review1-partial.md`) found no production defect; every actionable finding was fixed on the branch and
  the report-only nits were either fixed or recorded below.
  - Review2 #1 / Review1 #6 — removed the duplicate local `accent_rect_strokes`/`walk` shape walker in
    `tests/automation_live.rs`; the automated tempo-well assertion now filters `common::painted_strokes` by accent.
  - Review2 #2 / Review1 #6 — `tests/automation.rs::tempo_target_maps_bpm_and_round_trips` no longer pins
    `catalogue[0]`/`[1]`; it asserts `position(Tempo) == position(Master) + 1`.
  - Review1 #1 / Review2 #4b — `a_tempo_lane_follows_seek_bar_step_and_loop_wrap` now publishes the playhead on seek
    and checks the seek block itself over one 24k-sample block, exercises `step_playhead` bar-step into the slower
    bar and checks the step block, and keeps the loop-wrap case. Added
    `an_unlooped_tempo_lane_reaches_its_song_end_without_a_stale_tempo` asserting the finished unlooped song stays
    playing without passing the two-bar end, the lane at the post-end live tick equals the manual 120 BPM (not the
    stale 240 from bar 0), post-end blocks advance at the manual rate, and the manual base stays put.
  - Review2 #3 (Review Focus 3) — added `tests/mixer.rs`
    `a_tempo_lane_reaches_slot_effects_rack_effects_and_the_pump_through_the_mixer`: a lane-driven Song render at
    manual 120 is compared against the same rack rendered manually at the lane's 240 BPM (with a strip delay, a rack
    delay and the pump active). Verified by temporary mutation that reverting `render_slot`'s
    `engine.set(..., bpm)`, `pump_step`'s `effective_bpm`, or `render_rack(..., effective_bpm, ...)` to the manual
    `rack_bpm`/slot cell each fails the test.
  - Review1 #2 — added `a_midi_tempo_fader_leaves_a_tempo_lane_and_saved_bpm_alone_while_a_song_plays`: a learned
    `PerformanceTarget::Tempo` CC arrives through a `Router` while a Song plays under a 240 BPM lane; it writes the
    manual base, leaves the lane points untouched, `rack_to_saved(&rack).bpm` reflects the manual base only, and
    playback stays on the lane's 240 BPM.
  - Review1 #3 — extended `a_recording_pass_captures_a_tempo_move` with a held second sample moving the touch point,
    touch release writing the pre-touch base at the release tick, and `RecordMode::Replace` clearing a pre-existing
    Tempo lane on first touch; added `undo_rec_restores_a_pre_existing_tempo_lane` driving the record `Controller`
    through a `RACK` `AUTO` + `SONG` pass and `UNDO REC`.
  - Review1 #4 / Review2 #4c — added `tests/mixer_live.rs`
    `an_automated_synced_delay_time_snaps_on_release_during_capture`, using the same automated capture drag in `FREE`
    and `SYNC` on a `Row::Global` delay `TIME` to prove the synced release still lands on the catalogue detent.
  - Review2 #4a — added `tests/mixer_live.rs`
    `a_mix_frame_without_strips_paints_automated_rack_controls_without_panicking`: a MIX frame with empty `states`,
    an out-of-range selection and every rack override set draws without panic and paints the master outline.
  - Review1 #5 — added `tests/persist.rs`
    `a_version_60_document_with_an_existing_rack_lane_loads_it_unchanged`, keeping a `Master` lane in the v60
    document and asserting it loads unchanged beside the existing empty-automation v60 case.
  - Review1 #6 / Review2 #6 — the three new Tempo lane lookups (`chopper_stretch.rs`, `demo_render.rs`,
    `ui/timeline.rs`) now call a new written-out `AutomationTarget::is_tempo` match instead of `==`; the
    `catalogue` loops that restated `0..2` now use `state::FX_SLOTS`/`FX_SWITCHES`.
  - Review1 #7 — removed the duplicate `audio/mixer.rs` unit test `resolve_rack_carries_the_tempo_lane_as_bpm`
    (its assertions already live in `all_devices_and_synced_effects_use_the_effective_block_tempo`).
  - Review1 #8 / Review2 nit — reworded `docs/guide/src/29-performance-templates.md` and
    `docs/guide/src/30-song-and-timeline.md` so the readout shows the driven BPM and the nudges refuse; moved the
    general takeover paragraph above the tempo/MIX subsection so it reads with the general automation rules; all
    existing `check.sh` pins remain true. Fixed the stale “29 keys” Progress count to 30.
  - Report-only nits that stand: `ui::boxed::dial_face` was already recorded as a Task 5 ruling; `bool_key` showing
    the lane value during capture is Plan Task 5 Step 3 and refreshes from the recorder within a frame; the nudge
    gate answered in both `ui/tape.rs` and `main.rs` is Plan Task 4 Step 3, sharing `apply_tempo_nudge` in `main`.
  - Gates after the fixes: `cargo nextest run --workspace` 3696 passed (1 skipped);
    `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean;
    `./docs/guide/check.sh` ok.
