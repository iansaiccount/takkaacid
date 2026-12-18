# Record, arm and bar transport — design

Date: 2026-12-18
Status: approved by the player; implementation plan in `plans/phase 35/01-record-arm-icons-and-bar-transport.md`

## Intent

Make recording from a controller feel like Ableton: hit record, arm the selected track, and step the
song playhead by bars without reaching for the timeline face. The lane arm buttons also become
pictorial (a musical note and an automation curve) instead of two-word text keys.

## Goals

- The timeline's lane note-arm key draws a musical note icon and its automation-arm key draws an
  automation/envelope icon. Both are drawn from shapes (no font glyphs), keep their lit state when
  armed, keep their existing tooltips, and are learnable in LEARN mode.
- Add performance targets `Record`, `ArmNote { device: DeviceScope }`,
  `ArmAuto { device: DeviceScope }`, `BarBack`, and `BarForward`:
  - `Record` does the same thing as the deck `RECORD` key and `R`.
  - `ArmNote` / `ArmAuto` toggle one lane's note or automation arm (separate controls, matching
    Ableton's track Arm versus Automation Arm); `DeviceScope::Focused` acts on the selected device,
    `DeviceScope::Device(n)` on a specific rack device.
  - `BarBack` / `BarForward` step the song playhead back/forward one bar.
- Learn works on the deck `RECORD`, `BACK` and `FWD` keys and on the timeline lane arm icons. In a
  learn session, clicking one starts listening instead of performing its normal action, with the
  existing learn outline and mapped-detail tooltip. The PERFORMANCE card and mapping picker show
  `RECORD`, `ARM NOTE`, `ARM AUTO`, `BAR BACK` and `BAR FORWARD` rows for learning/target changes.
- MIDI templates fix the current wrong `RECORD → STEP` mappings:
  - nanoKONTROL2: transport `REC` (CC 45) → `Record`; `REC 1`–`REC 4` (CC 64–67) → `ArmNote` on
    rack slots 1–4 (`TrackAt`); `REW` (CC 43) → `BarBack`; `FF` (CC 44) → `BarForward`.
  - APC40 Mk1 and Mk2: transport `RECORD` (note 0x5D) → `Record`; record-arm row
    (note 0x30, channels 1–4 → rack slots 1–4) → `ArmNote` (`TrackAt`); the guide table and
    unmapped notes are updated.
- Keyboard follows Ableton's transport/addressing shape while keeping existing bindings:
  - `F9` toggles record (same as `R`).
  - `Shift+F9` toggles the selected device's note arm.
  - `Ctrl+Shift+F9` toggles the selected device's automation arm.
  - `,` / `.` step the song playhead back/forward one bar, as do the deck `BACK`/`FWD` buttons.
- The deck `BACK`/`FWD` keys become wired lit keys, no longer `NOT WIRED YET` notices.

## Non-goals

- No continuous scrub/shuttle or fast-forward playback rate; each press is one bar.
- No new save fields; `SAVE_VERSION` stays 36. Panel arms/targets remain transient as before.
- No font glyphs: the note and automation icons are painted shapes, per `AGENTS.md`.
- No LED feedback protocol/output work.
- No new controller templates; only the existing ones are corrected/extended.
- No change to record target semantics, undo rules, or automation recording.
- No change to pattern-source playback when stepping the song playhead.

## Constraints

- One catalogue per control: `PerformanceTarget` remains the one table for MIDI targets; labels,
  kinds, sections, device scopes and action rows are exhaustive matches there. No `_` arms on
  catalogue enums.
- The MIDI thread may only write atomics/ArcSwap; it cannot touch `PanelState` or the record
  controller. New one-shot actions go through `PerformanceState` request cells drained by `main`.
- The audio path stays lock-free and allocation-free; none of this work runs in the callback.
- Tests use `tests/common` and drive `draw_panel` through real frames for panel behaviour; template
  and target tests live beside their modules.
- The guide (`docs/guide/src/*.md`) and `docs/guide/check.sh` pins/negative guards travel with the
  change; screenshots are deferred (no new image references).

## Design

### Performance targets and requests — `src/midi/performance.rs`, `src/ui/performance.rs`

Add to `PerformanceTarget`:

```rust
Record,
ArmNote { device: DeviceScope },
ArmAuto { device: DeviceScope },
BarBack,
BarForward,
```

- `Record`, `BarBack`, `BarForward`: `TargetKind::Trigger`, transport section, labels `RECORD`,
  `BAR BACK`, `BAR FORWARD`.
- `ArmNote`/`ArmAuto`: `TargetKind::Toggle`, transport section, labels `ARM NOTE` / `ARM AUTO`;
  their `device_scope` returns `Some(device)`.
- `action_targets()` adds all five (focused arm targets only) so they appear in PERFORMANCE and the
  mapping-card target picker. `place_on_device` resolves `ArmNote`/`ArmAuto` for `TrackAt`
  templates. Every exhaustive match (`section`, `kind`, `takes_pickup`, `device_scope`, `label`,
  `apply_button`, action/request conversions, boot/test tables) is extended; no `_` arm.
- `Requests` gains `record: bool`, `bar_back: bool`, `bar_forward: bool`,
  `arm_note: Option<DeviceScope>`, `arm_auto: Option<DeviceScope>`. New bits (`REQ_RECORD`,
  `REQ_BAR_BACK`, `REQ_BAR_FORWARD`) and two scope atomics (`arm_note_request`,
  `arm_auto_request`) are packed/swapped in `take_requests` like the existing scope requests.
- `apply_button`: `Record`/`BarBack`/`BarForward` set their request bits; `ArmNote`/`ArmAuto`
  store `DeviceScope` via `request_scope`.
- `main::apply_performance_requests`:
  - `record` sets `panel.transport_request = Some(transport::Request::Record)`;
  - `bar_back` / `bar_forward` set `panel.transport_request = Some(transport::Request::StepBar(-1/1))`;
  - `arm_note` / `arm_auto` resolve the scope after `device_slot` selection (`Focused` = selected
    rack device number; `Device(n)` = that number if present) and toggle the matching
    `panel.record.arms_mut(number).note` / `.auto`.

### Icons and learnable face controls — `src/ui/controls.rs`, `src/ui/timeline.rs`, `src/ui/tape.rs`

- Add `controls::IconGlyph { Note, Automation }` and `controls::icon_key(ui, state, IconKey, p) -> bool`
  (or equivalent) that paints a key face with `theme::key_face`, draws the glyph with painter shapes,
  draws the hover ring, attaches the hover tip/learn mapped detail, and in a learn session calls
  `learn::pick` instead of returning a click. `IconKey` carries `id`, `rect`, `icon`, `lit`,
  `control: tips::Control`, and `target: PerformanceTarget`.
- Note glyph: drawn note head (filled ellipse/circle) + stem + flag. Automation glyph: a three-point
  envelope/ramp polyline with point dots. Both use the key's ink colour (lit or normal); no text glyph.
- Timeline lane arm cells use `icon_key` with targets
  `ArmNote { device: DeviceScope::Device(lane.device) }` and `ArmAuto { ... }`. Existing click
  toggles remain when not learning; learn outline uses `panel::learn_highlight` with
  `learn::outline`.
- `TapeKey::performance_target` returns `Some(Record)`, `Some(BarBack)`, `Some(BarForward)` for the
  deck keys; `Key`/tape painting draws the learn outline for them and their click path already calls
  `learn::pick` when learning. Remove `BACK_NOT_WIRED` / `FORWARD_NOT_WIRED` and notices; update
  `tip()`/tests.

### Bar stepping — `src/song.rs`, `src/ui/transport.rs`, `src/ui/tape.rs`, dispatch

- Add `transport::Request::StepBar(i8)` and a lib helper
  `song::step_playhead(rack: &mut Rack, direction: i8) -> u64`: reads the song runtime playhead,
  clamps at 0 on backward (`saturating_sub(TICKS_PER_BAR)`), adds one bar forward, clears
  `finished`, requests and publishes the seek, and returns the new tick. Works stopped or playing;
  Pattern-source playback is not interrupted.
- `main::drain_transport` handles `StepBar(direction)` by calling the helper and syncing the
  timeline view's playhead/selected bar; `timeline::apply(Request::Seek)` remains the existing path
  for direct seeks. `Shortcut::SeekBack`/`SeekForward` (`,`/`.`) and `TapeKey::Back`/`Forward`
  both produce `transport::Request::StepBar(-1/1)`.
- New `Shortcut` variants (or reuse where appropriate) for `F9` record, `Shift+F9` arm-note and
  `Ctrl+Shift+F9` arm-auto; dispatch toggles arms on `panel.face_device_number()` with no latch when
  no rack device is present, and sets `panel.transport_request = Record` for F9. Tips advertise the
  shortcuts.

### Templates, guide and tests

- `tests/midi/templates` unit assertions and guide page 29 tables match the new mappings (nanoKONTROL2
  `REW/FF/REC/REC 1–4`; APC40 Mk1/Mk2 `RECORD` and record-arm notes 0x30 channels 1–4), including
  pinning the protocol-derived note numbers and updating the unmapped lists.
- Live tests: timeline arm icons click/toggle and are learnable with correct `PerformanceTarget`s;
  painted shapes/text assertions reflect icons; learn mode deck Record/Back/Forward starts listening;
  performance rows/tips include new names; F9/Shift+F9/Ctrl+Shift+F9/`,`/`.` dispatch and bar seek
  helper clamps at bar 0 and steps by `TICKS_PER_BAR`; MIDI requests toggle arms/record/bar step
  through the production request handling helper where testable; no allocation regressions.
- Guide updates: 04-the-face (deck keys wired), 15-keyboard (F9/Shift+F9/Ctrl+Shift+F9/`,`/`.` and
  recording/track arm), 20-reference (shortcut rows and learn/target rows), 29-performance-templates
  (new mappings), 30-song-and-timeline (icons, learn, shortcuts, bar step); `check.sh` keeps old
  “not wired” phrases gone and pins the new claims.
