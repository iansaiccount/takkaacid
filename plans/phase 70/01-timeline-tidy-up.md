# Timeline tidy-up Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make timeline mode behave like Ableton's arrangement view where it is rough today: stop keeps the playhead and a second stop rewinds to the loop start (or song start), timeline selection selects the rack device, device-face knobs show the song's automation without touching the manual base, `FOLLOW` (`Ctrl+F`) pages the bar window, the `BAR` readout shows bar/total and time/total, the loop markers are visible draggable handles, and the playhead crosses the automation and clip-envelope strips.

**Architecture:** Transport gains one library helper `ui::transport::stop` used by both the deck request and MIDI `STOP`; timeline selection emits `device::Request::Select`; `automation::shown_automation` mirrors the audio path's overrides into `PanelState::automation` and the face panels render from it; `DeviceKind::has_tone_stage` makes `AutomationTarget::catalogue` kind-aware; `timeline::View` gains `follow` and the header gains a `FOLLOW` key and two-line readout; `timeline` draws loop handles and strip playhead cursors.

**Tech Stack:** Rust, egui/eframe (`acid-app`), cargo nextest, mdBook guide, Xvfb/xdotool/ImageMagick.

**Spec:** [`docs/superpowers/specs/2026-12-31-timeline-tidy-up-design.md`](../../docs/superpowers/specs/2026-12-31-timeline-tidy-up-design.md)

## Global Constraints

- Panel stays **980 × 670 design px**; all geometry scales with the band/area unit at 0.65×, 1.0×, 1.6×.
- No change to the save file / `SAVE_VERSION`, MIDI mappings, learn targets, arrangement model, undo stacks or audio path.
- No new fonts/glyphs (existing ASCII text and shapes only); no `_` arm on catalogue enums; one catalogue per control; no new `pub fn` without a caller (tests count); one test harness in `tests/common/mod.rs`.
- Keep `roll_area`, `draw_bar_strip`, the phase 66 timeline geometry (header, ruler, lanes, rack lane, band, auto panel) and all other faces unchanged except where this plan names them.
- Gates after every code task: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. The docs task also runs `./docs/guide/check.sh` from the repo root.
- Gate commands run sequentially with one writer; never two cargo invocations at once.
- Kill any app/Xvfb you start, by exact PID, and confirm `pgrep -x takka-acid` prints nothing before reporting.

## Review Focus

- **STOP when already stopped and not in SONG** — a second STOP in PATTERN source must not seek the song playhead; and a STOP from Paused must still be the first press (keeps position).
- **Hand on an automated dial vs an unautomated dial** — an unautomated dial must still publish during SONG playback even when another control on the same device has a lane; an automated dial must never write the manual atomic.
- **The face of the device clicked in the timeline** — lane background and clip block clicks must select the rack device, not only `timeline_view.selected_device`.
- **Follow with the playhead on the left edge / loop wrap** — wrapping to bar 0 or a loop start must scroll back so the playhead bar is visible.
- **A loop handle on the top/bottom edge and at `loop_in == loop_out - 1`** — handles stay inside the ruler and dragging either one still yields `end > start`.

---

### Task 1: STOP once keeps the playhead, STOP twice rewinds

**Files:**
- Modify: `rust/crates/acid-app/src/ui/transport.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/transport_live.rs`

**Interfaces:**
- Consumes: `crate::device::Rack`, `Rack::set_transport`, `Rack::song_runtime_arc`, `SongRuntime::{source, compiled_snapshot, request_seek, publish_playhead, set_finished}`, `CompiledSong::start_bar`.
- Produces:
  - `pub fn stop(rack: &mut crate::device::Rack) -> bool` in `ui::transport`. If `rack.transport() != Transport::Stopped`, calls `rack.set_transport(Transport::Stopped)` and returns `false`. Otherwise, when `runtime.source() == PlaybackSource::Song`, computes `tick = u64::from(runtime.compiled_snapshot().start_bar()) * u64::from(TICKS_PER_BAR)`, calls `request_seek(tick)`, `publish_playhead(tick)`, `set_finished(false)`, and returns `true`. Otherwise returns `false` (Pattern source).
  - `Request::Stop` doc: `/// Stop the clock in place; a second press while already stopped rewinds SONG to the loop start when LOOP is on, else bar zero.`

- [ ] **Step 1: Write the failing transport tests**

In `tests/transport_live.rs` add:

```rust
#[test]
fn stop_keeps_the_song_playhead_and_a_second_stop_rewinds_to_the_loop_start() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    arrangement.loop_in = 2;
    arrangement.loop_out = 4;
    arrangement.loop_on = true;
    *rack.arrangement_mut() = arrangement;
    let mut sync = acid_app::song::SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(acid_app::song::PlaybackSource::Song);
    let at_five = 5 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_five);
    rack.set_transport(acid_app::device::Transport::Playing);

    assert!(!transport::stop(&mut rack), "first stop is not a rewind");
    assert_eq!(rack.transport(), acid_app::device::Transport::Stopped);
    assert_eq!(runtime.playhead_tick(), at_five, "first stop keeps the playhead");

    assert!(transport::stop(&mut rack), "second stop rewinds");
    assert_eq!(
        runtime.playhead_tick(),
        2 * u64::from(acid_app::arrangement::TICKS_PER_BAR),
        "second stop returns to loop_in when LOOP is on"
    );
}

#[test]
fn stop_rewinds_to_bar_zero_with_loop_off_and_clears_finished() {
    let mut rack = Rack::from_saved(&SavedState::default());
    rack.arrangement_mut().loop_in = 2;
    rack.arrangement_mut().loop_out = 4;
    rack.arrangement_mut().loop_on = false;
    let mut sync = acid_app::song::SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_source(acid_app::song::PlaybackSource::Song);
    let at_three = 3 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_three);
    runtime.set_finished(true);
    rack.set_transport(acid_app::device::Transport::Playing);
    // One stop keeps the position, and a paused transport is stopped in place too.
    rack.set_transport(acid_app::device::Transport::Paused);
    assert!(!transport::stop(&mut rack));
    assert_eq!(runtime.playhead_tick(), at_three);
    assert!(transport::stop(&mut rack));
    assert_eq!(runtime.playhead_tick(), 0, "loop off rewinds to bar zero");
    assert!(!runtime.finished(), "the rewind clears the finished latch");
}

#[test]
fn stop_twice_in_pattern_source_never_seeks_the_song_playhead() {
    let mut rack = Rack::from_saved(&SavedState::default());
    let runtime = rack.song_runtime_arc();
    let at_four = 4 * u64::from(acid_app::arrangement::TICKS_PER_BAR);
    runtime.publish_playhead(at_four);
    rack.set_transport(acid_app::device::Transport::Playing);
    assert!(!transport::stop(&mut rack));
    assert_eq!(rack.transport(), acid_app::device::Transport::Stopped);
    assert!(
        !transport::stop(&mut rack),
        "pattern source has no song rewind"
    );
    assert_eq!(runtime.playhead_tick(), at_four);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test transport_live`
Expected: FAIL — `transport::stop` does not exist.

- [ ] **Step 3: Implement `stop` and use it in both stop paths**

In `ui/transport.rs` add `pub fn stop(rack: &mut crate::device::Rack) -> bool` as specified in Interfaces. In `main.rs`:
- Replace the `Request::Stop` arm body in `drain_transport` with `panel_ui::transport::stop(&mut self.rack);`.
- Replace `if requests.stop { rack.set_transport(acid_app::device::Transport::Stopped); }` in `apply_performance_requests` with `if requests.stop { panel_ui::transport::stop(rack); }`.
- Update `tips::Control::Stop` text to: `"Stops the transport where it is. Press STOP again while stopped to return to the loop start when LOOP is on, or the song start when it is off."` (ASCII only).

- [ ] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test transport_live`, then `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 5: Update the plan Progress and commit**

Add a Task 1 entry to `## Progress` with the tests/evidence, then commit:

```bash
git add rust/crates/acid-app/src/ui/transport.rs rust/crates/acid-app/src/main.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/tests/transport_live.rs "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "feat(transport): stop keeps the playhead and a second stop rewinds"
```

---

### Task 2: Timeline selection selects the device and the catalogue is kind-aware

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/automation.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/automation.rs`
- Test: `rust/crates/acid-app/tests/automation_live.rs`
- Test: `rust/crates/acid-app/tests/clip_automation_live.rs`

**Interfaces:**
- Consumes: `device::Request::Select(usize)`, `DeviceKind::ALL`, `Knob::ALL`.
- Produces:
  - In `device.rs`, `impl DeviceKind { pub fn has_tone_stage(self) -> bool }` — exhaustive match: `Acid | Sampler | PolySampler | Fm | Texzy | RePlayer | Chopper => true`, `Drums | Junior | Ceazy | Corgy => false`.
  - `AutomationTarget::catalogue(device: Option<(usize, DeviceKind)>) -> Vec<AutomationTarget>`; for `Some((device, kind))` the six `Knob::ALL` dial targets are pushed only when `kind.has_tone_stage()`; the rest of the list is unchanged. `None` (rack) stays unchanged.
  - `timeline::LaneMirror` gains `pub kind: crate::device::DeviceKind`, filled in `timeline::mirror` from `device.kind()`.
  - `timeline::draw` sets both `state.strip.selected = lane_index` and `state.device_request = Some(crate::device::Request::Select(lane_index))` when a lane background or a clip block is clicked/dragged-started.

- [ ] **Step 1: Write the failing selection and catalogue tests**

In `tests/timeline_live.rs` update `clicking_a_second_lane_selects_it_and_the_ruler_keeps_it`: after the lane click add `assert_eq!(panel.device_request.take(), Some(acid_app::device::Request::Select(1)), "clicking a lane asks the rack to select that device");` and keep the `panel.strip.selected == 1` assertion. Add a test that a clip click selects its device too:

```rust
#[test]
fn clicking_a_clip_selects_its_device_too() {
    let mut rack = rack_with_lanes();
    rack.duplicate(0).expect("room for a second device");
    let mut arrangement = rack.arrangement().clone();
    arrangement.place_bank(2, 1, id(0, 0));
    arrangement.tidy();
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let lane2 = timeline::lane_rect(a, scale, 1, false);
    let clip = timeline::clip_rect(
        a,
        scale,
        &rack.arrangement().track(2).unwrap().placements[0],
        0,
    );
    click_in(
        &ctx,
        screen(),
        &mut panel,
        &shared,
        Pos2::new(clip.left() + 10.0 * scale, lane2.center().y),
        Modifiers::default(),
    );
    assert_eq!(panel.timeline_view.selected_device, Some(2));
    assert_eq!(panel.strip.selected, 1);
    assert_eq!(
        panel.device_request.take(),
        Some(acid_app::device::Request::Select(1)),
        "a clip click asks the rack to select the clip's device"
    );
}
```

In `tests/automation.rs` add:

```rust
#[test]
fn catalogue_offers_tone_dials_only_to_kinds_that_have_a_tone_stage() {
    use acid_app::device::DeviceKind;
    for kind in [
        DeviceKind::Drums,
        DeviceKind::Junior,
        DeviceKind::Ceazy,
        DeviceKind::Corgy,
    ] {
        assert!(
            !AutomationTarget::catalogue(Some((1, kind)))
                .iter()
                .any(|target| matches!(target, AutomationTarget::Knob { .. })),
            "{kind:?} has no shared tone stage"
        );
    }
    for kind in [
        DeviceKind::Acid,
        DeviceKind::Sampler,
        DeviceKind::PolySampler,
        DeviceKind::Fm,
        DeviceKind::Texzy,
        DeviceKind::RePlayer,
        DeviceKind::Chopper,
    ] {
        let knobs = AutomationTarget::catalogue(Some((1, kind)))
            .into_iter()
            .filter(|target| matches!(target, AutomationTarget::Knob { .. }))
            .count();
        assert_eq!(knobs, 6, "{kind:?} offers its six dials");
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test automation`
Expected: FAIL — `catalogue` signature mismatch / `has_tone_stage` missing and `device_request` stays `None`.

- [ ] **Step 3: Implement selection and the kind-aware catalogue**

In `ui/timeline.rs`:
- Add `kind` to `LaneMirror` (derive still works because `DeviceKind` is `PartialEq, Eq`), fill it in `mirror`.
- In the lane background click branch add `state.device_request = Some(crate::device::Request::Select(lane_index));` beside the existing `state.strip.selected = lane_index;`.
- In the clip block branch (`resp.clicked() || resp.drag_started() || resp.double_clicked()`) add `state.strip.selected = lane_index;` and `state.device_request = Some(crate::device::Request::Select(lane_index));`.
- In the lane picker, resolve the owner kind from `view.lanes` (`view.lanes.iter().find(|lane| lane.device == number).map(|lane| (number, lane.kind))`) and pass it to `AutomationTarget::catalogue`; in the clip-envelope picker do the same for `(device, lane.kind)`.

In `device.rs` add `has_tone_stage` with the exhaustive match above. In `automation.rs` change `catalogue`'s parameter and gate the `Knob::ALL` loop on `kind.has_tone_stage()`. Update every other caller of `catalogue` in `automation.rs` (`Recorder::begin` and `sample`, and any sanitise callers) to pass `Some((number, kind))` by finding the device kind in `rack.devices()`; rack calls stay `None`. Update test call sites in `tests/automation.rs`, `tests/automation_live.rs` and `tests/clip_automation_live.rs` to `catalogue(Some((1, acid_app::device::DeviceKind::Acid)))` (or the appropriate kind).

- [ ] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test automation --test automation_live --test clip_automation_live`, then the full workspace gates.
Expected: PASS.

- [ ] **Step 5: Update the plan Progress and commit**

```bash
git add rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/src/device.rs rust/crates/acid-app/src/automation.rs rust/crates/acid-app/tests/timeline_live.rs rust/crates/acid-app/tests/automation.rs rust/crates/acid-app/tests/automation_live.rs rust/crates/acid-app/tests/clip_automation_live.rs "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "feat(timeline): select the clicked device and offer only real automation targets"
```

---

### Task 3: Device face shows the song's automation without touching the manual base

**Files:**
- Modify: `rust/crates/acid-app/src/automation.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/face.rs`
- Modify: `rust/crates/acid-app/src/ui/row_knobs.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/fm_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/texzy_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/chopper_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/pattern_box.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/automation.rs`
- Test: `rust/crates/acid-app/tests/knob_live.rs`

**Interfaces:**
- Consumes: `automation::{DeviceOverrides, StripOverrides, RackOverrides, device_overrides, strip_overrides, rack_overrides, ClipContext}`, `PlaybackSource`, `TICKS_PER_BAR`, `tick_of_step`, `SharedState::{clip_envelopes, position, pattern}`.
- Produces:
  - In `automation.rs`:
    ```rust
    #[derive(Copy, Clone, Debug, Default, PartialEq)]
    pub struct ShownAutomation {
        pub device: DeviceOverrides,
        pub strip: StripOverrides,
        pub rack: RackOverrides,
    }
    pub fn shown_automation(rack: &Rack) -> ShownAutomation
    ```
    `shown_automation` returns `Default::default()` when `!rack.transport().is_playing()`. In SONG source it takes `tick = runtime.playhead_tick().min(u64::from(u32::MAX)) as u32`, `bar = tick / TICKS_PER_BAR`, the placement envelopes at `(rack.device().number, bar)` (empty slice if none), and calls `device_overrides(Some(&compiled), &ClipContext { envelopes, tick: tick % TICKS_PER_BAR }, number, tick)`, `strip_overrides` with the same context, and `rack_overrides(Some(&compiled), tick)`. In PATTERN source it takes `clip_tick = tick_of_step(state.position.load(Ordering::Relaxed) as usize, state.pattern().grid)`, the selected device's `state.clip_envelopes()` as the envelopes, and calls `device_overrides(None, &ClipContext { envelopes: &envelopes, tick: clip_tick }, number, clip_tick)` and `strip_overrides` the same way; `rack` is default.
  - `PanelState` field `pub automation: crate::automation::ShownAutomation` (default `ShownAutomation::default()`); `main::fill_mirrors` assigns `self.panel.automation = acid_app::automation::shown_automation(&self.rack);`.
  - In `ui/face.rs`:
    ```rust
    /// The value a shared tone dial shows this frame, and whether the song is driving it.
    pub fn tone_value(state: &PanelState, knob: Knob) -> (f32, bool)
    /// A 1-design-px accent ring around a knob face that the song is driving.
    pub fn paint_automated(painter: &egui::Painter, face: egui::Rect, s: f32, p: &theme::Palette)
    ```
    `tone_value` returns `(value, true)` when `state.automation.device.knob(knob)` is `Some(value)`, else `(state.knobs[knob.index()], false)`. `paint_automated` strokes a circle at `face.center()` with radius `face.width() * 0.5 + 2.0 * s` in `p.led_accent`.

- [ ] **Step 1: Write the failing automation and live face tests**

In `tests/automation.rs` add a test that `shown_automation` mirrors the audio path:

```rust
#[test]
fn shown_automation_is_the_song_value_while_playing_and_empty_when_stopped() {
    use acid_app::automation::shown_automation;
    use acid_app::song::PlaybackSource;
    use acid_app::knobs::Knob;
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    assert_eq!(shown_automation(&rack).device.knob(Knob::Cutoff), None, "stopped shows nothing");
    rack.set_transport(Transport::Playing);
    let shown = shown_automation(&rack);
    assert_eq!(shown.device.knob(Knob::Cutoff), Some(0.2));
    assert_eq!(shown.device.knob(Knob::Decay), None);
}
```

In `tests/knob_live.rs` add:

```rust
#[test]
fn an_automated_dial_ignores_the_hand_while_an_unautomated_dial_still_turns() {
    use acid_app::automation::{shown_automation, AutomationLane, AutomationTarget, Curve};
    use acid_app::arrangement::Arrangement;
    use acid_app::device::{Rack, Transport};
    use acid_app::knobs::Knob;
    use acid_app::persist::SavedState;
    use acid_app::song::{PlaybackSource, SongSync};
    let mut rack = Rack::from_saved(&SavedState::default());
    let mut arrangement = Arrangement::default();
    let mut lane = AutomationLane::new(AutomationTarget::Knob {
        device: 1,
        knob: Knob::Cutoff,
    });
    acid_app::automation::set_point(&mut lane.points, 0, 0.2, Curve::Hold);
    arrangement.track_mut_or_insert(1).automation.push(lane);
    *rack.arrangement_mut() = arrangement;
    let mut sync = SongSync::new();
    sync.mark_dirty();
    sync.sync(&rack);
    rack.song_runtime().set_source(PlaybackSource::Song);
    rack.song_runtime().publish_playhead(0);
    rack.set_transport(Transport::Playing);
    let shared = rack.state_arc();
    let mut panel = PanelState::default();
    panel.automation = shown_automation(&rack);
    let manual_cutoff = shared.cutoff.get();
    let manual_decay = shared.decay.get();
    drag_knob(&shared, &mut panel, Knob::Cutoff, 18.0);
    assert_eq!(shared.cutoff.get(), manual_cutoff, "the song drives CUT OFF");
    drag_knob(&shared, &mut panel, Knob::Decay, 18.0);
    assert!(
        (shared.decay.get() - manual_decay - 0.1).abs() < 0.02,
        "an unautomated dial still moves during SONG playback"
    );
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test automation --test knob_live`
Expected: FAIL — `shown_automation` missing and `PanelState::automation` missing.

- [ ] **Step 3: Implement the automation mirror and the face display**

Implement `ShownAutomation`, `shown_automation`, `PanelState::automation`, `fill_mirrors` assignment and `face::{tone_value, paint_automated}` as specified in Interfaces.

Update the tone dial loops in `row_knobs.rs`, `sampler_panel.rs`, `fm_panel.rs`, `texzy_panel.rs`, `replayer_panel.rs`, `chopper_panel.rs`:
- Replace the `before`/`scratch`/value setup with:
  ```rust
  let (shown, automated) = face::tone_value(state, knob_of);
  let before = state.knobs[slot_index];
  let mut scratch = shown;
  let value = if learning || automated {
      &mut scratch
  } else {
      &mut state.knobs[slot_index]
  };
  ```
- Hover value closure: `|| format!("{}{}", knob_of.value_text(shown), if automated { " (automated)" } else { "" })`.
- After the knob response, if `automated`, call `face::paint_automated(ui.painter(), tone.face, s, p);`.
- Learning block unchanged (continue before publish).
- Publish block: only when `!automated`; publish `state.knobs[slot_index]` and set `state.dirty` on change.
- `row_knobs.rs` uses its `knob` variable and `tone.face` the same way; leave the WAVEFORM selector path untouched (it is a switch, never automated).

Update the `VOLUME` knob in `ui/mod.rs`: read `let auto_volume = state.automation.strip.volume;`, draw `shown_volume = auto_volume.unwrap_or(state.volume)`, pass a scratch value to `knob::knob` when `choosing || auto_volume.is_some()`, paint the accent ring around the knob face when automated, show `shown_volume` in the hover text with `(automated)`, and only write `shared.volume` / set `dirty` when `auto_volume.is_none()` and the hand changed `state.volume`.

Update `draw_shuffle` in `pattern_box.rs`: `let auto_swing = state.automation.device.swing; let shown = auto_swing.unwrap_or(before_swing);` draw a scratch value when `learning || auto_swing.is_some()`, hover shows `shown` with `(automated)`, and only write `shared.swing` / set `dirty` when `auto_swing.is_none()` and `swing != before_swing`.

- [ ] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test automation --test knob_live`, then the full workspace gates.
Expected: PASS.

- [ ] **Step 5: Update the plan Progress and commit**

```bash
git add rust/crates/acid-app/src/automation.rs rust/crates/acid-app/src/ui/mod.rs rust/crates/acid-app/src/ui/face.rs rust/crates/acid-app/src/ui/row_knobs.rs rust/crates/acid-app/src/ui/sampler_panel.rs rust/crates/acid-app/src/ui/fm_panel.rs rust/crates/acid-app/src/ui/texzy_panel.rs rust/crates/acid-app/src/ui/replayer_panel.rs rust/crates/acid-app/src/ui/chopper_panel.rs rust/crates/acid-app/src/ui/pattern_box.rs rust/crates/acid-app/src/main.rs rust/crates/acid-app/tests/automation.rs rust/crates/acid-app/tests/knob_live.rs "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "feat(ui): show song automation on the device face without touching the manual base"
```

---

### Task 4: FOLLOW mode, `Ctrl+F`, and the bar/time readout

**Files:**
- Modify: `rust/crates/acid-app/src/ui/display.rs`
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Modify: `rust/crates/acid-app/src/ui/shortcuts.rs`
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/shortcuts_live.rs`
- Test: `rust/crates/acid-app/src/ui/display.rs` (unit tests)

**Interfaces:**
- Consumes: `crate::arrangement::TICKS_PER_BAR`, `SharedState::tempo_bpm`, `timeline::View`.
- Produces:
  - In `ui/display.rs`:
    ```rust
    /// Seconds at `tick` in 4/4 at `bpm`: 96 ticks per bar, four quarter notes per bar.
    pub fn song_seconds(tick: u64, bpm: f32) -> f32 {
        let bars = tick as f64 / f64::from(crate::arrangement::TICKS_PER_BAR);
        (bars * 240.0 / f64::from(bpm.max(1.0))) as f32
    }
    /// Whole seconds as `M:SS`, truncated.
    pub fn format_clock(seconds: f32) -> String {
        let whole = seconds.max(0.0) as u64;
        format!("{}:{:02}", whole / 60, whole % 60)
    }
    ```
  - In `ui/timeline.rs`: `const FOLLOW_W: f32 = 64.0;`, `pub fn follow_cell(area: Rect, s: f32) -> Rect` (after `edit_cell`: `key_rect(edit_cell(area, s).right() + KEY_GAP * s, header_rect(area, s), s, FOLLOW_W)`).
  - `timeline::View` gains `pub follow: bool`; `View` implements `Default` manually with `follow: true` and every other field at its previous default.
  - `pub(super) fn press_follow(state: &mut PanelState)` toggles `timeline_view.follow`.
  - In `shortcuts.rs`: `Shortcut::TimelineFollow` (doc `/// Toggle the timeline's FOLLOW mode.`), included in `needs_timeline()` and `tape_key()`'s `None` arm; `LETTER_SHORTCUTS` gains `{ modifier: ShortcutModifier::Ctrl, shortcut: Some(Shortcut::TimelineFollow), control: Control::TimelineFollow, key: Key::F, letter: 'F' }` and its type becomes `[LetterShortcut; 33]`.
  - In `tips.rs`: `TimelineFollow => Tip { title: "FOLLOW", what: "Keeps the playing bar in view while the song plays; the view pages when the playhead leaves the window.", shortcut: Some("Ctrl+F: toggle FOLLOW") }`.

- [ ] **Step 1: Write the failing display, shortcut and timeline tests**

In `ui/display.rs` `mod tests` add:

```rust
#[test]
fn song_seconds_uses_the_tempo_and_96_ticks_per_bar() {
    assert!((song_seconds(0, 120.0) - 0.0).abs() < 1e-4);
    assert!((song_seconds(96, 120.0) - 2.0).abs() < 1e-4, "one 120 BPM bar is 2 s");
    assert!((song_seconds(4 * 96, 60.0) - 16.0).abs() < 1e-4);
}

#[test]
fn format_clock_prints_whole_seconds_as_m_ss() {
    assert_eq!(format_clock(0.0), "0:00");
    assert_eq!(format_clock(65.9), "1:05");
    assert_eq!(format_clock(310.0), "5:10");
}
```

In `tests/timeline_live.rs`:
- Add `follow` to `all_header_keys_fit_without_overlap_at_every_scale`'s list: `("follow", timeline::follow_cell(area, scale))`.
- Add the painted readout assertions to the existing paint test (`timeline_paints_its_header_lanes_and_clips`): with the rack's arrangement (`end_bar = 3` at the default tempo), assert the painted texts contain `"BAR 01/3"` and `"0:00 / 0:05"` (3 bars at 130 BPM = 5.53 s, truncated to `0:05`).
- Add:

```rust
#[test]
fn follow_pages_the_bar_window_when_the_playhead_leaves_it() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    panel.timeline_view.source = PlaybackSource::Song;
    panel.timeline_view.playing = true;
    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.playhead_tick = 20 * 96;
    assert!(panel.timeline_view.follow, "FOLLOW defaults on");
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(panel.timeline_view.scroll_bar, 19, "the view pages to put the playhead one bar in");
    panel.timeline_view.follow = false;
    panel.timeline_view.scroll_bar = 0;
    panel.timeline_view.playhead_tick = 20 * 96;
    frame_events(&ctx, &mut panel, &shared, vec![]);
    assert_eq!(panel.timeline_view.scroll_bar, 0, "FOLLOW off does not scroll");
}

#[test]
fn the_follow_key_and_ctrl_f_toggle_follow() {
    let rack = rack_with_lanes();
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let at = timeline::follow_cell(area(), s()).center();
    click_in(&ctx, screen(), &mut panel, &shared, at, Modifiers::default());
    assert!(!panel.timeline_view.follow, "the FOLLOW key toggles it");
    assert_eq!(
        acid_app::ui::shortcuts::shortcut_for(eframe::egui::Key::F, false, true),
        Some(acid_app::ui::shortcuts::Shortcut::TimelineFollow)
    );
    panel.timeline = true;
    let mut bank = acid_core::bank::PatternBank::factory();
    let handled = acid_app::ui::dispatch::handle(
        acid_app::ui::dispatch::KeyPress {
            key: eframe::egui::Key::F,
            shift: false,
            ctrl: true,
        },
        &mut panel,
        &shared,
        &mut bank,
    );
    assert_eq!(
        handled,
        acid_app::ui::dispatch::Handled::Shortcut(
            acid_app::ui::shortcuts::Shortcut::TimelineFollow
        )
    );
    assert!(panel.timeline_view.follow, "Ctrl+F toggles it back");
}
```

In `tests/shortcuts_live.rs`:
- Add `(acid_app::ui::timeline::follow_cell(a, s), "FOLLOW", 'F'),` to the timeline Ctrl cases array (both the first reveal test and `holding_ctrl_reveals_each_timeline_views_shortcut_letter`).
- Update any count assertion if present so 22 Ctrl letters are checked (COPY, PASTE, SAVE plus 19 timeline chords).

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test shortcuts_live --lib display`
Expected: FAIL — missing `follow_cell`, `follow`, `song_seconds`/`format_clock`, `TimelineFollow`.

- [ ] **Step 3: Implement FOLLOW, the key, the shortcut and the two-line readout**

In `timeline.rs`:
- Add `FOLLOW_W`, `follow_cell`, `View::follow` + manual `Default`, `press_follow`.
- In `draw`, rename `_shared` to `shared`. At the start, after the wheel-scroll block and before cloning the view, add the follow paging:
  ```rust
  if state.timeline_view.follow
      && state.timeline_view.source == PlaybackSource::Song
      && state.timeline_view.playing
  {
      let visible = visible_bars(area, s);
      let play_bar = (state.timeline_view.playhead_tick / u64::from(TICKS_PER_BAR)) as u32;
      let view = panel_view_mut(state);
      if play_bar < view.scroll_bar || play_bar >= view.scroll_bar.saturating_add(visible) {
          view.scroll_bar = play_bar.saturating_sub(1);
          view.scroll_accum = 0.0;
      }
  }
  ```
- Draw the `FOLLOW` key beside `EDIT` using `controls::switch_key` with `id: "timeline-follow"`, `label: "FOLLOW"`, `lit: state.timeline_view.follow`, `control: tips::Control::TimelineFollow`, `target: None`; on click call `press_follow(state)`.
- Replace the one-line readout paint with two lines:
  ```rust
  let play_bar = (playhead_tick / u64::from(TICKS_PER_BAR)) as u32;
  let total_bars = arrangement
      .end_bar()
      .max(if arrangement.loop_on { arrangement.loop_out } else { 0 })
      .max(1);
  let bpm = shared.tempo_bpm.get();
  let now = super::display::format_clock(super::display::song_seconds(playhead_tick, bpm));
  let total = super::display::format_clock(super::display::song_seconds(
      u64::from(total_bars) * u64::from(TICKS_PER_BAR),
      bpm,
  ));
  let top_line = format!("BAR {:02}/{total_bars}", play_bar + 1);
  let bottom_line = format!("{now} / {total}");
  ```
  Paint `top_line` at `readout.center().y - 8.0 * s` and `bottom_line` at `readout.center().y + 8.0 * s`, both `Align2::CENTER_CENTER`, fitted with `text::fit` to `readout.width() - 4.0 * s`, `theme::legend(8.5 * s)` and `theme::legend(8.0 * s)`, in `p.silkscreen`.
- Add `Shortcut::TimelineFollow` to `shortcuts.rs` (enum, `tape_key` `None` arm, `needs_timeline` true, `LETTER_SHORTCUTS` entry and array length 33, `apply` panel-owned `false` arm). Update `shortcuts.rs` unit test `the_ctrl_letters_reveal_only_under_ctrl_and_drive_their_shortcuts` expected count from 21 to 22 and its comment.
- In `dispatch.rs`, add `Shortcut::TimelineFollow => super::timeline::press_follow(panel),` beside the other timeline arms and make sure `TimelineFollow` is included in any exhaustive match (e.g. `apply` in shortcuts).

- [ ] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test shortcuts_live --lib display`, then the full workspace gates.
Expected: PASS.

- [ ] **Step 5: Update the plan Progress and commit**

```bash
git add rust/crates/acid-app/src/ui/display.rs rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/src/ui/shortcuts.rs rust/crates/acid-app/src/ui/dispatch.rs rust/crates/acid-app/tests/timeline_live.rs rust/crates/acid-app/tests/shortcuts_live.rs "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "feat(timeline): add FOLLOW mode, Ctrl+F and a bar/time readout"
```

---

### Task 5: Visible loop handles and playhead in the automation strips

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/automation_live.rs`
- Test: `rust/crates/acid-app/tests/clip_automation_live.rs`

**Interfaces:**
- Produces:
  - In `ui/timeline.rs`:
    ```rust
    pub const LOOP_HANDLE_W: f32 = 10.0;
    /// A loop marker's grab handle: `LOOP_HANDLE_W` design px wide, the full height of the ruler, centred on `bar`.
    pub fn loop_handle_rect(area: Rect, s: f32, bar: u32, scroll: u32) -> Rect
    /// The x of `tick` on the shared automation/clip-envelope strip's `0..max_tick` axis.
    pub fn auto_playhead_x(area: Rect, s: f32, tick: u32, max_tick: u32) -> f32
    ```
    `loop_handle_rect` is `Rect::from_center_size(Pos2::new(bar_x(area, s, bar, scroll), ruler.center().y), vec2(LOOP_HANDLE_W * s, ruler.height()))`. `auto_playhead_x` is `strip.left() + (tick / max_tick).clamp(0, 1) * strip.width()`, using `0.0` for `max_tick == 0`.

- [ ] **Step 1: Write the failing marker tests**

In `tests/timeline_live.rs` add a test that handles paint in both states and are grabbable from inside their width:

```rust
#[test]
fn loop_handles_are_visible_and_grabbed_inside_their_width() {
    let mut rack = rack_with_lanes();
    rack.arrangement_mut().loop_in = 0;
    rack.arrangement_mut().loop_out = 4;
    rack.arrangement_mut().loop_on = false;
    let shared = rack.state_arc();
    let ctx = Context::default();
    let mut panel = PanelState::default();
    open_timeline(&rack, &mut panel);
    let a = area();
    let scale = s();
    let handle = timeline::loop_handle_rect(a, scale, 0, 0);
    let out = frame_events(&ctx, &mut panel, &shared, vec![]);
    fn has_handle(shapes: &[eframe::egui::Shape], rect: Rect) -> bool {
        shapes.iter().any(|clipped| match &clipped.shape {
            eframe::egui::Shape::Rect(shape) => {
                (shape.rect.min - rect.min).length() < 0.01
                    && (shape.rect.max - rect.max).length() < 0.01
            }
            eframe::egui::Shape::Vec(inner) => inner.iter().any(|shape| matches!(shape, eframe::egui::Shape::Rect(shape) if (shape.rect.min - rect.min).length() < 0.01 && (shape.rect.max - rect.max).length() < 0.01)),
            _ => false,
        })
    }
    assert!(has_handle(&out.shapes, handle), "the handle is painted even with LOOP off");
    // Grab just inside the handle's right edge (more than the old 6 px bar-line radius is not needed;
    // this proves the handle's full width is a grab zone).
    let ruler = timeline::ruler_rect(a, scale);
    let from = Pos2::new(handle.right() - 1.0 * scale, ruler.center().y);
    let to = Pos2::new(timeline::bar_x(a, scale, 2, 0), ruler.center().y);
    drag_from_to(&ctx, &mut panel, &shared, from, to);
    assert_eq!(
        panel.timeline_request.take(),
        Some(Request::SetLoop { start: 2, end: 4 })
    );
}
```

In `tests/automation_live.rs` add a test that the automation strip paints the song playhead at `auto_playhead_x` (helper: open timeline with a lane, set `source = Song`, `playhead_tick = 48`, draw a frame, find a `Shape::LineSegment` with x equal to `timeline::auto_playhead_x(area, s, 48, max_tick)` within 0.5 px whose y spans `strip.top()..strip.bottom()`, and check its stroke colour is the palette's `led_accent`). Use `AutomationTarget::Knob { device: 1, knob: Knob::Cutoff }` and a point at tick 0; `max_tick` from `timeline::auto_max_tick(&rack.arrangement(), &points)`.

In `tests/clip_automation_live.rs` add the matching test for the clip-envelope strip: source Song, playhead tick = bar 0 * 96 + 24, selected bar 0 with `env_view = true`, envelope on device 1 at tick 0; assert a vertical line at `timeline::auto_playhead_x(area, s, 24, 96)` spans the strip and is accent-coloured.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test automation_live --test clip_automation_live`
Expected: FAIL — `loop_handle_rect` / `auto_playhead_x` missing and no handle/playhead shapes.

- [ ] **Step 3: Implement the handles, tint, grab radius and strip cursors**

In `timeline.rs`:
- Add `LOOP_HANDLE_W`, `loop_handle_rect`, `auto_playhead_x`.
- Loop region shading: tint `ruler.top()..lanes.bottom()` between the two markers in both states — `p.led_accent.gamma_multiply(0.12)` when on, `p.silkscreen_dim.gamma_multiply(0.06)` when off (draw when `loop_out > loop_in` and the visible span is non-empty).
- Replace the thin marker rects with `loop_handle_rect` for each edge, clipped to `ruler.left()..ruler.right()` (skip if the handle's centre is more than the handle width outside the ruler); fill with `p.led_accent` when `loop_on` else `p.silkscreen`; draw a 1-design-px inner vertical line in `p.well` so the handle reads as a grab tab.
- Enlarge the drag-start test to `let grab = 8.0 * s; let near = |bar: u32| (pos.x - bar_x(area, s, bar, scroll)).abs() <= grab;` (keep nearest-first or the existing start-then-end order; both handles are at least one bar apart).
- In the automation strip (the song-lane `else` branch), after the strip background and curve are painted, draw a vertical cursor: if `view.source == PlaybackSource::Song`, `let x = auto_playhead_x(area, s, playhead_tick.min(u64::from(u32::MAX)) as u32, max_tick); painter.line_segment([Pos2::new(x, strip.top()), Pos2::new(x, strip.bottom())], Stroke::new(1.5 * s, p.led_accent));`.
- In the clip-envelope strip, after its curve is painted, if `view.source == PlaybackSource::Song && env_bar == (playhead_tick / u64::from(TICKS_PER_BAR)) as u32`, draw the same vertical cursor at `auto_playhead_x(area, s, (playhead_tick % u64::from(TICKS_PER_BAR)) as u32, TICKS_PER_BAR)`.

In `tips.rs` update:
- `TimelineLoop`: what = `"Loops the loop region while the SONG source plays. Drag the loop handles on the bar ruler to set its start and end."`
- `TimelineSeek`: what = `"Click the bar ruler to move the song playhead to that bar. Drag the two loop handles on the ruler to set the loop region."`

- [ ] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live --test automation_live --test clip_automation_live`, then the full workspace gates.
Expected: PASS.

- [ ] **Step 5: Update the plan Progress and commit**

```bash
git add rust/crates/acid-app/src/ui/timeline.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/tests/timeline_live.rs rust/crates/acid-app/tests/automation_live.rs rust/crates/acid-app/tests/clip_automation_live.rs "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "feat(timeline): visible loop handles and playhead markers in the automation strips"
```

---

### Task 6: Guide, pinned facts and the retaken timeline screenshot

**Files:**
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Modify: `docs/guide/src/15-keyboard.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/09-playing.md`
- Modify: `docs/guide/src/03-first-sound.md`
- Modify: `docs/guide/src/17-trouble.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/song.png`
- Modify: `docs/guide/src/img/README.md`

**Interfaces:** none in code; the guide must describe the phase 70 behaviour in the player's words, with controls in backticks (`FOLLOW`, `Ctrl+F`, `STOP`, `LOOP`, `BAR`, `IN`, `OUT`).

- [ ] **Step 1: Update the guide pages**

- `30-song-and-timeline.md`:
  - Header paragraph: name the `FOLLOW` key and say the `BAR` readout shows the current bar out of the song's total and the elapsed song time out of the total (e.g. `BAR 12/64` and `0:42 / 3:10`).
  - Playing section: replace `STOP` returning to the start with: `STOP` stops in place and a second press while stopped rewinds to the loop start when `LOOP` is on, or to the song start when it is off; `PLAY` starts from wherever the playhead is. Keep the sentence that a source change stops the transport and `PAUSE` keeps the playhead.
  - Ruler/loop paragraph: say the loop region is set by dragging the two visible `IN` and `OUT` loop handles on the ruler; turning `LOOP` on makes the region loop while `SONG` plays.
  - Add a sentence to the playhead paragraph: `FOLLOW` (`Ctrl+F`) pages the bar window to keep the playing bar in view, and the playhead line crosses the lanes and the automation strip (with the clip-envelope strip marking the local bar tick when its bar is playing).
  - Automation paragraph: say that while the song plays the face's tone dials, `VOLUME` and `SHUFFLE` show the value the song is driving, the tone dials marked by an accent ring; a dial the song is driving refuses the hand, and the manual base is kept untouched and returns when the transport stops.
- `15-keyboard.md`: add `| Ctrl+F | toggle FOLLOW |` to the timeline `Ctrl` table; update prose mentioning the timeline chords if it lists them.
- `20-reference.md`: add the `Ctrl+F` row to the shortcut reference; update the transport/STOP description wherever it says `STOP` puts it back at the top (distinguish pattern and song, and the second press).
- `09-playing.md`: fix the opening sentence and "Starting and stopping" paragraph so `STOP` keeps the position and a second press rewinds (loop start when `LOOP` is on, else bar zero); pattern source's next play still starts the bar from the top. Update `17-trouble.md` and `03-first-sound.md` similarly so no page claims one `STOP` rewinds.
- `docs/guide/check.sh`: add phase-70 pins to the existing fact list with exact phrases now in the guide: `` '`FOLLOW`' ``, `` '`Ctrl+F`' ``, `'stops in place'`, `` 'second `STOP`' ``, `` '`IN` and `OUT`' ``, `` '`BAR` readout' ``, `'accent ring'`, `` 'automation strip' ``; and `gone` guards for the old claims (`gone 'returns it to the start bar' "the guide still says one STOP rewinds the song"` and `gone '`STOP` puts it back at the top'` if the line is removed). Keep every existing pin green.

- [ ] **Step 2: Run the guide check before the screenshot**

Run: `./docs/guide/check.sh` from the repo root.
Expected: PASS after the text changes; the existing `song.png` is still the old picture until Step 3.

- [ ] **Step 3: Retake `docs/guide/src/img/song.png`**

Follow `AGENTS.md`'s screenshot recipe exactly: `cd rust && cargo build -p acid-app --bin takka-acid`, pick a free display number (check `pgrep -a Xvfb` and `DISPLAY=:N xdotool getdisplaygeometry` == `2000 1400` before launching), `TAKKA_ACID_DATA_DIR` fresh under `/tmp/takka-guide-70-song`, `WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY= `. Populate the rack with the phase-67 six-device six-theme rack (see the phase-67/69.13 rows in `img/README.md`: `ACID 1` FESTIVAL CITRUS, `DRUMS 2` SYNTH NEON, `SAMPLER 3` JAZZ LOUNGE, `POLYSAMPLER 4` LO FI RAIN, `FM 5` VINYL NOIR, `JUNIOR 6` CHOIR PASTEL), select `ACID 1`, open the timeline view from the bottom action row's view key, park the pointer at `1990,1390`, and `import -window <id>` uncropped to `docs/guide/src/img/song.png`. The picture must show the new `FOLLOW` key, the two-line `BAR 01/…` / `0:00 / …` readout and the visible loop handles at bars 1 and 2. Kill the debug app and the Xvfb you started by exact PID and confirm `pgrep -x takka-acid` prints nothing (do not kill the pre-existing 1280×800 servers or the release app).
Update `docs/guide/src/img/README.md`: update the `img/song.png` row with the new state and command, and add a phase-70 picture-session note dated 2026-12-31 recording the Xvfb display, fresh data dir, rack/theme drive, rect source, pointer park, app/Xvfb kill and `pgrep` result.

- [ ] **Step 4: Run all gates**

Run from the repo root: `./docs/guide/check.sh`. Run from `rust`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: all green.

- [ ] **Step 5: Update the plan Progress and commit**

```bash
git add docs/guide/src/30-song-and-timeline.md docs/guide/src/15-keyboard.md docs/guide/src/20-reference.md docs/guide/src/09-playing.md docs/guide/src/03-first-sound.md docs/guide/src/17-trouble.md docs/guide/check.sh docs/guide/src/img/song.png docs/guide/src/img/README.md "plans/phase 70/01-timeline-tidy-up.md"
git commit -m "docs: document the timeline tidy-up and retake the timeline screenshot"
```

---

## Progress

- Task 1: done — `ui::transport::stop` added; the deck `Request::Stop` arm and MIDI `requests.stop` both call it. Tests: `stop_keeps_the_song_playhead_and_a_second_stop_rewinds_to_the_loop_start`, `stop_rewinds_to_bar_zero_with_loop_off_and_clears_finished`, `stop_twice_in_pattern_source_never_seeks_the_song_playhead` in `tests/transport_live.rs` (18/18 in that binary). Gates: `cargo nextest run --workspace` 3335 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. One deviation from the plan's test snippet: the first arrangement is built with a struct literal to satisfy clippy's `field_reassign_with_default`.
- Task 2: done — `DeviceKind::has_tone_stage` added (exhaustive match), `AutomationTarget::catalogue` now takes `Option<(usize, DeviceKind)>` and offers the six `Knob::ALL` dials only for kinds with a tone stage; `Recorder::begin`, `sample` and `sample_clip` pass the device kind from the rack, and the two timeline pickers resolve the lane's kind. `LaneMirror` gained `kind` (filled in `timeline::mirror`), and lane-background and clip-block clicks now set both `strip.selected` and `device_request = Some(Request::Select(lane_index))`. Tests: `catalogue_offers_tone_dials_only_to_kinds_that_have_a_tone_stage` in `tests/automation.rs`, `clicking_a_clip_selects_its_device_too` plus the new `device_request` assertion in `clicking_a_second_lane_selects_it_and_the_ruler_keeps_it` in `tests/timeline_live.rs`; `tests/automation.rs`, `tests/automation_live.rs` and `tests/clip_automation_live.rs` call sites updated to the new signature. Gates: targeted four binaries 46/46 passed; `cargo nextest run --workspace` 3337 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Deviation: `LaneMirror`'s `Default` derive was dropped because `DeviceKind` has no `Default` and nothing calls `LaneMirror::default()`. The clip-envelope picker falls back to `DeviceKind::Acid` only if the selected device has no mirrored lane (cannot happen after `mirror`, which always mirrors every rack device).
- Task 3: done — `automation::ShownAutomation` and `shown_automation(rack)` resolve `device_overrides`/`strip_overrides`/`rack_overrides` at the playhead while the transport plays (SONG from the compiled snapshot at the playhead bar, PATTERN from the selected device's clip envelopes at `tick_of_step`, empty when stopped); `PanelState::automation` is filled in `main::fill_mirrors`. `face::tone_value` and `face::paint_automated` added; the six tone dials in `row_knobs`, `sampler_panel`, `fm_panel`, `texzy_panel`, `replayer_panel` and `chopper_panel` draw the song value with an accent ring and a `(automated)` hover suffix, refuse the hand via a scratch value, and publish only when unautomated; `VOLUME` (`ui/mod.rs`) and `SHUFFLE` (`pattern_box.rs`) do the same. Tests: `shown_automation_is_the_song_value_while_playing_and_empty_when_stopped` in `tests/automation.rs`; `an_automated_dial_ignores_the_hand_while_an_unautomated_dial_still_turns` in `tests/knob_live.rs` (also asserts the painted accent ring with a `has_ring` shape walker). Gates: targeted `automation` + `knob_live` 16/16; `cargo nextest run --workspace` 3339 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Deviations: `position.load(...) as usize` dropped the redundant cast clippy flagged (`position` is already `usize`), and the live test initialises `PanelState` with a struct update literal for clippy's `field_reassign_with_default`. `VOLUME` and `SHUFFLE` automation display has no live test of its own (the plan listed none); the shared `strip.volume`/`device.swing` overrides are exercised by `shown_automation`'s underlying resolvers and the audio-path tests.
- Task 4: done — `ui::display::song_seconds` and `format_clock` own the 96-ticks-per-bar tempo arithmetic; `timeline::View` gained `follow` (manual `Default` with `follow: true`), the header gained `follow_cell` and a `FOLLOW` key that calls `press_follow`, and `draw` pages `scroll_bar` to `play_bar - 1` when FOLLOW is on, SONG is playing and the playhead bar leaves the visible window. The `BAR` well paints two fitted lines (`BAR 01/3` over `0:00 / 0:05`, total bars = `end_bar()` raised to `loop_out` when LOOP is on, min 1). `Shortcut::TimelineFollow` (`Ctrl+F`) is in `needs_timeline()`, the `LETTER_SHORTCUTS` table (now 33 entries, 22 Ctrl letters), `dispatch::handle` and `tips::Control::TimelineFollow`. Tests: `song_seconds_uses_the_tempo_and_96_ticks_per_bar` and `format_clock_prints_whole_seconds_as_m_ss` in `ui/display.rs`; `follow_pages_the_bar_window_when_the_playhead_leaves_it` and `the_follow_key_and_ctrl_f_toggle_follow` in `tests/timeline_live.rs` plus the FOLLOW key geometry and readout assertions; FOLLOW added to the Ctrl reveal cases in `tests/shortcuts_live.rs`. Gates: targeted `timeline_live` + `shortcuts_live` + `--lib` (nextest's positional `display` is a test-name filter) 766/766 passed; `cargo nextest run --workspace` 3343 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- Task 5: done — `timeline.rs` gained `LOOP_HANDLE_W`, `loop_handle_rect` and `auto_playhead_x`; the loop region is tinted in both states (`led_accent` at 0.12 when on, `silkscreen_dim` at 0.06 when off) and each edge is a full-height ruler handle filled in `led_accent`/`silkscreen` with a `well` centre line, clipped to the ruler; the ruler grab radius widened from 6 to 8 design px, covering the 10 px handle inside its width. The automation strip paints a vertical `led_accent` playhead at the song playhead tick over `auto_max_tick`, and the clip-envelope strip paints the same cursor at the local bar tick (`playhead_tick % TICKS_PER_BAR`) only when the selected bar is the playing bar. `tips.rs` `TimelineLoop` and `TimelineSeek` texts name the draggable loop handles. Tests: `loop_handles_are_visible_and_grabbed_inside_their_width` in `tests/timeline_live.rs` (handle rect painted with LOOP off, drag from `handle.right() - 1` selects Start and requests `SetLoop { start: 2, end: 4 }`); `the_automation_strip_paints_the_song_playhead` in `tests/automation_live.rs` (accent `LineSegment` at `auto_playhead_x(48, auto_max_tick)` spanning the strip); `the_clip_envelope_strip_marks_the_local_bar_playhead` in `tests/clip_automation_live.rs` (accent cursor at `auto_playhead_x(24, 96)` spanning the strip). Targeted three binaries 42/42 passed. Gates: `cargo nextest run --workspace` 3346 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. Deviations: the test shape walkers take `&Shape` and recurse through `Shape::Vec` (egui's `FullOutput.shapes` is `Vec<ClippedShape>`, not `Vec<Shape>` as the plan's snippet assumed); the accent colour is read from `theme::palette(rack.device().scheme)` rather than hard-coding `Scheme::Black`; and the plan's note about a handle's centre being outside the ruler skips at `LOOP_HANDLE_W` on either side while the painted rect is clamped to `ruler.left()..ruler.right()`. The loop-off shading and the clip-envelope cursor's bar-mismatch case have no dedicated assertion (the existing timeline paint test still passes; the clip cursor is guarded by the `env_bar` equality written in `draw`).
- Task 6: done — `30-song-and-timeline.md` documents the `FOLLOW` key, the two-line `BAR`/time readout, `STOP` stopping in place with a second `STOP` rewinding, the visible loop handles, `FOLLOW` (`Ctrl+F`) paging and the playhead crossing the automation strip, and the face showing song automation (accent ring, hand refused, manual base kept); `15-keyboard.md` and `20-reference.md` gain `Ctrl+F` rows and `20-reference.md` states the `STOP` rule; `09-playing.md`, `03-first-sound.md` and `17-trouble.md` no longer claim one `STOP` goes back to the top; `check.sh` has the phase-70 pins (`FOLLOW`, `Ctrl+F`, `stops in place`, `second STOP`, `two visible loop handles`, `BAR readout`, `accent ring`, `automation strip`) and gone guards for the retired one-STOP rewinds. `song.png` was retaken 2026-12-31 on a fresh `Xvfb :706` (2000×1400, window 1960×1340) with fresh `/tmp/takka-guide-70-song`, the phase-67 six-device six-theme rack, `ACID 1` selected and the timeline open; it shows the lit `FOLLOW` key, the two-line `BAR 01/1` / `0:00 / 0:01` readout and the visible loop handles at bars 1 and 2. `img/README.md` has the updated `song.png` row and a phase-70 picture-session note. The throwaway `print_rects` example was deleted; the debug app exited with the X server, `Xvfb :706` (PID 2725141) was killed by exact PID, and `pgrep -x takka-acid` / `pgrep -a Xvfb` printed nothing. Gates: `./docs/guide/check.sh` `guide: ok`; `cargo nextest run --workspace` 3346 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- Branch review (fresh strong-tier reviewer): reviewed sources against the plan/spec (the reviewer had no shell, so gates were re-run by the executor after fixes). Findings acted on: added `shown_automation_follows_pattern_clip_envelopes` to `tests/automation.rs`; extended the FOLLOW live test with wrap-to-bar-0 and loop-return-to-bar-2 paging; dropped the `IN`/`OUT` backticked face-label claim from `30-song-and-timeline.md` and changed the `check.sh` pin to `two visible loop handles` (the face paints handles without text labels); fixed `Request::Pause`'s stale doc; cleared `selected_rack` on clip-block clicks (and asserted it); fixed the lane picker so a missing lane kind cannot fall through to the rack catalogue; exported `LOOP_HANDLE_W` as the plan's Interfaces block specified; added `loop_handle_drags_keep_end_after_start_on_a_short_region`. Re-ran gates: `cargo nextest run --workspace` 3348 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` → `guide: ok`. No app or Xvfb running (`pgrep -x takka-acid` prints nothing).
- Follow-up (player usability tweak): a third `STOP` after the second stop has landed on the loop start returns the song playhead to the timeline start (bar zero); further stops at bar zero do nothing, and the loop-off path still goes straight to bar zero. `transport::stop` derives this from the compiled loop and current playhead bar, so no state is added; `tests/transport_live.rs` asserts third stop and the no-op fourth; tips and guide pages/check pins updated (`third STOP`, `timeline start`). Gates re-run: `cargo nextest run --workspace` 3348 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` → `guide: ok`.
