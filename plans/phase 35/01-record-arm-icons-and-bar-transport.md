# 35.01 — Record, arm icons, MIDI learning and bar transport

**Spec:** [`docs/superpowers/specs/2026-12-18-record-arm-icons-and-bar-transport-design.md`](../../docs/superpowers/specs/2026-12-18-record-arm-icons-and-bar-transport-design.md)

## What is wrong today

- The timeline lane `NOTE` and `AUTO` arm keys are text keys (`ui/timeline.rs`, `controls::Key`),
  not icons, and they pass `target: None`, so LEARN cannot teach them.
- `PerformanceTarget` has no `Record`, arm or bar-step target; the deck `RECORD` has
  `performance_target() == None` and `BACK`/`FWD` are unwired placeholders (`BACK_NOT_WIRED`/
  `FORWARD_NOT_WIRED`). The shipped templates map `RECORD` to `STEP` instead of record, and
  nanoKONTROL2's transport `REC` (CC 45) and APC40's record-arm row are unmapped.
- Keyboard has `R` for record, but no `F9` / arm shortcuts; `,`/`.` and `BACK`/`FWD` only notice
  "not wired yet" and never move the song playhead.
- The guide still describes the lane arm keys as the words `NOTE`/`AUTO` and the deck keys as
  unwired.

## Design

### 1. Performance targets and request plumbing — `src/midi/performance.rs`, `src/device.rs`, `src/main.rs`

Add five variants to the one `PerformanceTarget` catalogue (exhaustive matches, no `_` arms):

```rust
Record,
ArmNote { device: DeviceScope },
ArmAuto { device: DeviceScope },
BarBack,
BarForward,
```

- `label`: `"RECORD"`, `"ARM NOTE"`, `"ARM AUTO"`, `"BAR BACK"`, `"BAR FORWARD"`; `section` =
  `MappingSection::Transport`; `kind`: `ArmNote`/`ArmAuto` = `Toggle`, the three actions =
  `Trigger`; `device_scope` returns `Some(device)` for the arm variants and `None` for the others;
  `takes_pickup` = false. `action_targets()` adds `Record`, `BarBack`, `BarForward`,
  `ArmNote { device: Focused }`, `ArmAuto { device: Focused }`.
- `place_on_device` in `device.rs` rewrites `ArmNote`/`ArmAuto` to `DeviceScope::Device(number)`.
- `Requests` adds `record: bool`, `bar_back: bool`, `bar_forward: bool`,
  `arm_note: Option<DeviceScope>`, `arm_auto: Option<DeviceScope>`. New `REQ_RECORD`,
  `REQ_BAR_BACK`, `REQ_BAR_FORWARD` bits and `arm_note_request`/`arm_auto_request: AtomicUsize`
  scope cells; `apply_button` sets bits/scope via `request` / `request_scope`; `take_requests`
  swaps/decodes them.
- `main::apply_performance_requests`:
  - `requests.record` → `panel.transport_request = Some(transport::Request::Record)`;
  - `requests.bar_back` / `bar_forward` → `panel.transport_request = Some(transport::Request::StepBar(-1/1))`;
  - `requests.arm_note` / `arm_auto`: resolve `DeviceScope` after the existing `device_slot` switch
    (`Focused` = selected rack device number; `Device(n)` = that number if present), then toggle
    `panel.record.arms_mut(number).note` or `.auto`.

### 2. Bar stepping — `src/song.rs`, `src/ui/transport.rs`, `src/ui/tape.rs`, `src/ui/dispatch.rs`, `src/main.rs`

- Add `song::step_playhead(rack: &mut Rack, direction: i8) -> u64`:
  read `rack.song_runtime().playhead_tick()`, step `TICKS_PER_BAR` down with `saturating_sub` (clamp
  0) or up, clear `finished`, call `request_seek` and `publish_playhead`, return the new tick.
- Add `transport::Request::StepBar(i8)`; `main::drain_transport` handles it by calling
  `song::step_playhead` and syncing the panel timeline view (playhead tick and selected bar) when
  the timeline view exists. Pattern-source playback is untouched.
- `TapeKey::Back`/`Forward`: `request()` returns `Some(transport::Request::StepBar(-1/1))`, so they
  are wired/lit-capable; remove `BACK_NOT_WIRED`/`FORWARD_NOT_WIRED` notices and update
  `TapeKey::wired`, `notice`, `tips::Control::TapeBack`/`TapeForward` text (still shortcut `,`/`.`).
- `Shortcut::SeekBack`/`SeekForward` (`Key::Comma`/`Key::Period`) dispatch to
  `panel.transport_request = Some(transport::Request::StepBar(-1/1))` instead of a notice; remove
  `not_wired` handling for them and the "unwired shortcuts" test claims.

### 3. Icons, learnable controls and keyboard — `src/ui/controls.rs`, `src/ui/timeline.rs`, `src/ui/tape.rs`, `src/ui/tips.rs`, `src/ui/shortcuts.rs`, `src/ui/dispatch.rs`

- In `controls.rs`, add:
  - `pub(super) enum IconGlyph { Note, Automation }`
  - `pub(super) struct IconKey<'a> { id: &'a str, rect: Rect, icon: IconGlyph, lit: bool, control: tips::Control, target: PerformanceTarget }`
  - `pub(super) fn icon_key(ui: &mut Ui, state: &mut PanelState, key: IconKey<'_>, p: &theme::Palette) -> bool`
    draws `theme::key_face` + glyph with painter shapes (note: filled head + stem + flag; automation:
    three-point envelope polyline + dots; no font glyph), hover ring, learn outline
    (`panel::learn_highlight` with `learn::outline`) and hover help; on click while learning calls
    `learn::pick` and returns false, otherwise returns true.
- Timeline lane arm cells call `icon_key` with `ArmNote { device: DeviceScope::Device(lane.device) }`
  and `ArmAuto { ... }`; remove the `"NOTE"`/`"AUTO"` labels. Keep toggling when not learning.
- `TapeKey::performance_target`: `Record => Some(PerformanceTarget::Record)`,
  `Back => Some(PerformanceTarget::BarBack)`, `Forward => Some(PerformanceTarget::BarForward)`;
  tape draw draws learn outline for those keys (already calls `learn::pick` on click when learning).
- Tips: `TapeBack` "Step the song playhead back a bar.", `TapeForward` "Step the song playhead on
  a bar.", `TapeRecord` shortcut `"R / F9"`, `RecordNoteArm` shortcut `"Shift+F9"`,
  `RecordAutoArm` shortcut `"Ctrl+Shift+F9"`.
- Shortcuts: add `Shortcut::ArmNote`, `Shortcut::ArmAuto`; map `Key::F9` plain → `Record`,
  `(Key::F9, true, false)` → `ArmNote`, `(Key::F9, true, true)` → `ArmAuto` in `shortcut_for`.
  Dispatch: `ArmNote`/`ArmAuto` toggle the matching flag on
  `panel.record.arms_mut(panel.face_device_number())`; `Record` remains the existing transport
  request. `tape_key()` returns `None` for the arm variants; `apply()` returns false for them.

### 4. Templates, guide, progress and gates — `src/midi/templates.rs`, `docs/guide/**`

- nanoKONTROL2: map `REW` (CC 43) → `BarBack`, `FF` (CC 44) → `BarForward`, transport `REC`
  (CC 45) → `Record`; `REC 1`–`REC 4` (CC 64–67) → `track(..., focused_arm_note())` (`TrackAt`
  slot 0..3). Keep `REC 5`–`REC 8` unmapped; update counts and tests.
- APC40 Mk1 & Mk2: `RECORD` (note 0x5D) → `Record`; record-arm row (note 0x30, channels 0–3) →
  `track(..., focused_arm_note())` for track slots 0..3 (verify protocol note numbers in the
  template comments; Mk2 protocol v1.2 says RECORD ARM = 0x30 channels 0–7). Update binding counts
  (`58` → `62` for both APC templates) and guide tables/unmapped notes.
- Guide pages: `04-the-face.md` (BACK/FWD/RECORD wired; no dim "not wired" deck keys),
  `15-keyboard.md` (F9 record, Shift+F9 note arm, Ctrl+Shift+F9 auto arm, `,`/`.` bar step),
  `20-reference.md` (shortcut rows replace "drawn, not wired yet"), `29-performance-templates.md`
  (new template mappings and unmapped lists), `30-song-and-timeline.md` (icons not words,
  learnable arms, bar-step keys/shortcuts, record/arm keys). Add/adjust `docs/guide/check.sh`
  positive pins (`ARM NOTE`, `ARM AUTO`, `BAR BACK`, `BAR FORWARD`, `F9`, `Shift+F9`,
  `Ctrl+Shift+F9`) and negative guards (`BACK IS NOT WIRED YET`, `FORWARD IS NOT WIRED YET`,
  old `RECORD` → `STEP` template claims, old `NOTE`/`AUTO` arm wording if removed).

## Tests

- `src/midi/performance.rs` unit tests: new targets' label/section/kind/device_scope; action rows
  include them; `apply` of a binding to each new target yields the expected `Requests` fields;
  `place_on_device` rewrites arm targets; template tests assert new bindings and record-arm notes.
- `tests/timeline_live.rs`: icons click/toggle note and auto arms without painted `"NOTE"`/`"AUTO"`
  labels; in LEARN choosing mode clicking each icon enters
  `Step::Listening(ArmNote/ArmAuto Device(1))` and does not toggle; geometry remains inside lanes.
- `tests/record_live.rs`: update painted-text expectations to icons; deck Record learn enters
  `Listening(Record)` instead of requesting record; shortcuts `F9`, `Shift+F9`, `Ctrl+Shift+F9`
  toggle record/note arm/auto arm; `,`/`.` request `StepBar(-1/1)`; tape Back/Forward request
  `StepBar` and no notice.
- `tests/song_playback.rs` / a new bar-transport test: `song::step_playhead` moves ±`TICKS_PER_BAR`,
  clamps at 0, clears `finished`; main drain/transport request helper updates the playhead view;
  template application resolves `ArmNote` to the device in the slot.
- `tests/performance_live.rs` or `tests/performance_complete_live.rs`: PERFORMANCE rows/tips list
  `RECORD`, `ARM NOTE`, `ARM AUTO`, `BAR BACK`, `BAR FORWARD`; learn target picker can retarget to
  them; MIDI binding press drives the corresponding one-shot requests (record/bar/arm).
- `tests/tape_live.rs` / `tape_symbols_live.rs`: BACK/FWD no longer show notices; tip text updated.
- Guide check passes; full workspace gates (`cargo test --workspace`, clippy, fmt, guide check).

## Tasks

1. **Targets and request plumbing.** Add targets, labels/kinds/sections/scopes, `Requests` fields,
   bits/atomics, `apply_button`, `place_on_device`, `action_targets`; update every exhaustive
   match in `midi/performance.rs`, `ui/performance.rs`, `device.rs`; add unit tests. Commit.
2. **Bar stepping.** Add `song::step_playhead`, `transport::Request::StepBar`, main transport
   handling, wire `TapeKey::Back`/`Forward` requests/notices/tips and `,`/`.` dispatch; add tests
   for stepping, clamping, reset of `finished`, deck clicks and shortcut dispatch. Commit.
3. **Icons, learning and keyboard.** Add `IconGlyph`/`IconKey`/`icon_key`, paint shapes, wire lane
   icons with learn targets and outline; hook tape Record/Back/Forward learn target and outline;
   add F9/Shift+F9/Ctrl+Shift+F9 shortcuts and dispatch; update tips; add live tests. Commit.
4. **Templates, guide, progress and gates.** Update templates and template tests; update guide
   pages/check.sh pins and guards; write Progress; run all gates and commit.

## Non-goals

- No continuous shuttle/scrub, no bar-step MIDI feedback/LED output.
- No new save fields or `SAVE_VERSION` change (stays 36).
- No glyph characters; icons are painter shapes.
- No automated recording semantics changes; no new controller templates.
- No new screenshots (deferred; no page references a missing image).

## Progress

- [x] Task 1: targets and request plumbing — done. Added `Record`/`ArmNote`/`ArmAuto`/`BarBack`/`BarForward` to `PerformanceTarget` (labels/kinds/sections/scopes/action rows, request bits and scope cells, `apply_button`, `place_on_device`, `main::apply_performance_requests`) and `SavedTarget` so new bindings round-trip with no new save fields and `SAVE_VERSION` still 36. Ruling: added `transport::Request::StepBar(i8)` in Task 1 because `bar_back`/`bar_forward` map to it, with a temporary no-op arm in `drain_transport` until Task 2; cost if wrong is a one-line move in Task 2. Tests: `record_arm_and_bar_targets_carry_their_kind_section_and_scope`, `record_arm_and_bar_targets_raise_their_one_shot_requests`, `record_bar_and_arm_requests_reach_the_panel_and_the_selected_device`, `place_on_device_resolves_arm_scopes_and_leaves_transport_targets_alone`; full workspace gates green.
- [x] Task 2: bar stepping — done. Added `song::step_playhead` (song playhead ±`TICKS_PER_BAR`, clamped at 0, clears `finished`, seeks/publishes, leaves Pattern source/transport alone), `transport::step_song_bar` syncing `timeline_view` playhead/selected bar, `drain_transport` handling `StepBar`, `TapeKey::Back`/`Forward` wired to `StepBar(-1/1)` (notices removed, ink no longer dim), and `,`/`.` dispatch to `StepBar`; tips updated. Tests: `stepping_the_song_playhead_moves_by_bars_clamps_and_leaves_pattern_source_playing`, `stepping_a_bar_moves_the_song_playhead_and_the_timeline_view`, `the_deck_answers_where_the_layout_puts_it`, `the_deck_stepping_tips_say_what_they_do`, `the_deck_answers_on_the_keyboard_too`, `seek_back_and_forward_dispatch_bar_steps_without_a_notice`, `every_deck_key_is_wired_and_asks_for_its_request`; full workspace gates green.
- [x] Task 3: icons, learning and keyboard — done. Added `controls::IconGlyph`/`IconKey`/`icon_key` with drawn note and automation shapes, lit ink, hover ring, learn outline and `learn::pick`; timeline lane arms now use them with `ArmNote`/`ArmAuto` device targets and no word labels; deck RECORD/BACK/FORWARD carry `Record`/`BarBack`/`BarForward` learn targets; tips advertise `R / F9`, `Shift+F9`, `Ctrl+Shift+F9`; `Shortcut::ArmNote`/`ArmAuto` and `F9`/`Shift+F9`/`Ctrl+Shift+F9` dispatch toggle the face device's arms (no latch when no device). Tests: `lane_arm_icons_toggle_paint_shapes_and_are_learnable`, `deck_record_and_bar_keys_enter_learn_instead_of_acting`, `f9_chords_toggle_record_note_arm_and_auto_arm_with_no_device_latch`, `performance_rows_show_record_arm_and_bar_targets_and_retarget_a_mapping`, updated `learn_highlight_live` counts and deck/timeline painted-text expectations; full workspace gates green.
- [x] Task 4: templates, guide, progress and gates — done. nanoKONTROL2 now maps `REW`/`FF`/`REC` to `BAR BACK`/`BAR FORWARD`/`RECORD`, `REC 1`–`REC 4` to rack note arms (`TrackAt`, 39 bindings; `REC 5`–`REC 8` unmapped); APC40 Mk1/Mk2 `RECORD` maps to `RECORD` and record-arm note 0x30 channels 0–3 to rack note arms (`62` bindings each). Updated guide pages 04, 15, 20, 29, 30 and `check.sh` positive pins (`ARM NOTE`, `ARM AUTO`, `BAR BACK`, `BAR FORWARD`, `F9`, `Shift+F9`, `Ctrl+Shift+F9`) and negative guards (unwired deck/playhead claims, old `REC 1`→`STEP` and transport `RECORD`→`STEP` mappings, word-based lane arm wording). No new save fields; `SAVE_VERSION` remains 36; no new screenshots. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green. Rulings: added `SavedTarget` variants so the new MIDI targets round-trip without new `SavedState` fields or a version bump; cost if wrong is a schema-compat concern for older builds reading new targets, reversible in persist only.

### Branch review
- Fresh reviewer subagent over `ab9e834..7f95a02` against the design, plan and `AGENTS.md` conventions; no Critical issues. Fixed its Minor findings: stale `key_key`/`TapeRecord` comments, "forward a bar" wording in tips/shortcuts/20-reference, duplicated `shortcuts.rs` module doc line, and added all five new targets to `v29_maps_migrate_and_a_v30_map_round_trips_every_target`.
- **Ruling (Important finding stands):** the reviewer flagged that adding `SavedTarget` variants without bumping `SAVE_VERSION` (still 36) makes an older v36 build fail with `"unknown saved target Record"` rather than a clean newer-version load. The design and the player's approved decision both require `SAVE_VERSION` stays 36 and no new save fields; keeping the five `SavedTarget` variants is the only way new MIDI bindings round-trip. Cost if wrong: older builds cannot cleanly identify a v36 file containing a new transport target; reversible in `persist` only by bumping to 37 if the player changes the ruling.
- Reviewer declined-to-judge items ruled: `Focused` arm resolution uses `rack.device().number` per design's "selected rack device" (and `Rack::select` keeps selection/focus in sync); forward bar stepping has no upper clamp because the design only pins the backward clamp; `selected_bar` is unclamped in `step_song_bar` matching the existing `timeline::apply(Request::Seek)` path; the `record_live` circle walker is pre-existing.

### Manual-testing follow-up
- Player reported `RECORD` did not arm/highlight and played pattern switches did not appear in the timeline. Reproduced in the real app: (1) arming `SONG` target while playback source was `PATTERN` refused recording, but the notice was truncated in the status corridor to `SONG RECORD NE…`; (2) an unlooped empty/short song stopped at the first bar line, ending the song record pass before later pattern switches could be captured.
- Fixed (1) by shortening the refusal notice to `SET SOURCE SONG` so it fits the corridor; updated the two notice assertions.
- Fixed (2) by adding `SongRuntime::record_extend` (set by `record::Controller::pump` while `SONG` target is `Armed`/`Recording`, cleared on reset/end) and using it in `AudioRenderer` to advance a song past `end_bar` while the pass is active; guide page 30 and `check.sh` pin the behaviour. Ruling: outside an active song record pass an unlooped song still stops at its current end, matching the existing guide claim; cost if wrong is that recording must be armed to extend a new song.
- Tests: `a_song_record_pass_keeps_an_empty_unlooped_song_running_past_its_end`, `song_record_keeps_rolling_on_an_empty_song_until_the_pass_ends`, updated refusal tests; full gates green.
