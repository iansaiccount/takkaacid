# Automation recording and lanes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Let an automation-armed recording pass take over a control the loaded song already drives (the face
follows the hand and the recorder writes points instead of the dial refusing and snapping back), make the timeline
automation and clip-envelope lane lists scroll to every lane with a visible scrollbar, and add a `MAX` key that
raises the strip over the device lanes for a tall curve editor.

**Architecture:** `automation::can_take_over` is the one predicate over `record::Controls` and `AutomationTarget`;
`ShownAutomation::value_for` becomes the one display lookup; `PanelState::automation_touch` tracks the single control
the hand holds while recording, and `ui::face::{hand_begin, hand_finish}` centralise the shown/editable/touch rule
for the six tone-dial panels, `VOLUME` and `SHUFFLE`. The timeline `View` gains per-list scroll offsets and one
`auto_max` flag; the automation/clip-envelope strip geometry takes a `max` argument and the strip skips the covered
lane/clip interactions while maximised.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** [`docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`](../../docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md)

## Global Constraints

- **Takeover rule:** only `record.phase == Phase::Recording`. Device target: `arms_for(device).auto` and
  (`targets.song || targets.clip`). Rack target: `rack_auto` and `targets.song`. `AutomationTarget::Unknown` and
  non-automatable targets never take over. Write the match out in full; no `_` arm on a catalogue enum.
- **Refusal outside recording:** `Armed`, `Idle`, an unarmed track, a dim target, or a non-recording listening pass
  keep today's behaviour — an automated control paints the driven value, wears the accent ring and refuses the hand.
- **Touch lifecycle:** the first drag/wheel/double-click frame of a takeover writes and publishes the manual base,
  the face follows the hand while held, and release clears the touch so the face returns to the lane (`TOUCH`) or
  holds the written value (`LATCH`). Recording modes/undo/lane semantics are unchanged; `Recorder` sampling is not
  duplicated in the UI.
- **Applies to:** `row_knobs`, `sampler_panel`, `fm_panel`, `texzy_panel`, `replayer_panel`, `chopper_panel`,
  `VOLUME` (top strip) and `SHUFFLE` (`pattern_box`); both song lanes and clip envelopes. MIDI CC recording needs
  verification only (it already writes the base atomics).
- **Lane list:** wheel over the list scrolls only the active list's rows; clamps to
  `0..=lanes.len()-visible_rows`; the selected lane is forced into view on selection changes but scrolling away
  from it is allowed; a row click selects its absolute index; a 3*s scrollbar thumb appears only when the list
  overflows; the wheel over the list never changes the bar scroll.
- **`MAX`:** one key in the automation and clip-envelope header, left of `DEL PT`, labelled `MAX` and lit while
  maximised, through the `catalogue!` list in `tips.rs` (`TimelineAutoMax`, no shortcut, not learnable). While
  maximised, `auto_panel_rect` spans `lanes_rect`, `tracks_rect` has zero height and device lane/clip painting and
  interaction are skipped, `auto_visible_rows` is roughly 15 at design size. `auto_max` resets when the editor
  closes. Toggle lives in `timeline::View`, not a `Request`.
- **Fit:** header keys, lane rows, labels, confirmation/picker cards and curve strip stay inside their rects with no
  overlap at 0.65x, 1x and 1.6x.
- **No save-format or audio-path change:** no `SAVE_VERSION` bump, no new `AutomationTarget`, no change to
  `AutomationLane`/`ClipEnvelope`/arrangement serialization, no allocation or lock on the audio path, no new learn
  target or shipped template edit, no new keyboard shortcut.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete. Finish the cycle with one cargo writer.
- **Screenshots:** do not retake any guide picture without the player's approval; record the answer in `## Progress`.
- **Branch:** `phase-78-automation-recording-and-lanes` from `main`. Every task commits on the branch.

## Review Focus

- **Takeover only when a pass captures the target:** Recording + matching arm/target lights accept the hand; Armed,
  Idle, arm off, target dim, wrong target family (e.g. `CLIP` only with a song-only rack target) do not.
- **Snap-back is gone, and only where it should be:** dragging an automated dial during an armed recording pass moves
  the base and publishes each frame, the face shows the hand, and the next `Recorder` sample writes points in
  `OVERDUB` without dropping existing points (and `REPLACE` clears the lane on first touch). Stopping/cancelling the
  pass or releasing the pointer restores the refusal/return-to-lane rule.
- **Clip envelopes:** a clip envelope driving a dial in `Pattern` source is taken over only with `CLIP` lit and the
  track auto-armed; song-lane takeover does not depend on `CLIP`.
- **Every automatable face control follows the same rule:** Cutoff, another tone dial, `VOLUME` and `SHUFFLE` all use
  `hand_begin`/`hand_finish`; no panel keeps a second copy of the automated-refusal check.
- **Lanes beyond the window are reachable:** with more lanes than rows, wheel scrolling moves the window, a click on
  a scrolled-to row selects that absolute lane, add/delete/undo keep the selected row visible, and the wheel does not
  move the timeline bars. Applies equally to the clip-envelope list.
- **Maximise geometry and hit testing:** while maximised, panel top == lanes top, all visible rows fit the panel,
  curve strip height reaches the full panel, `tracks_rect` is empty, clicks over the old lane/clip area do not
  change selection, and `MAX` restores the 88-px strip; header/list fit at 0.65x/1x/1.6x.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/automation.rs` — add `can_take_over(controls: &record::Controls, target:
  AutomationTarget) -> bool` with the full `match`; add `impl ShownAutomation { pub fn value_for(&self, target:
  AutomationTarget) -> Option<f32> }` covering every target (device knob, strip fields, swing, rack fields, slots,
  `Unknown` -> `None`); unit tests for both.
- Modify `rust/crates/acid-app/src/ui/mod.rs` — add `PanelState::automation_touch: Option<AutomationTarget>` (default
  `None`) and thread `hand_begin`/`hand_finish` through the top-strip `VOLUME` knob.
- Modify `rust/crates/acid-app/src/ui/face.rs` — add `AutoHand { value, automated, editable }`, `hand_begin(state:
  &mut PanelState, target: AutomationTarget, base: f32, learning: bool) -> AutoHand`, `hand_finish(state: &mut
  PanelState, target: AutomationTarget, hand: &AutoHand, response: &egui::Response, moved: f32) -> Option<f32>`;
  use `ShownAutomation::value_for`; keep `tone_value`/`paint_automated` or fold `tone_value` into the new helper.
- Modify `rust/crates/acid-app/src/ui/row_knobs.rs`, `sampler_panel.rs`, `fm_panel.rs`, `texzy_panel.rs`,
  `replayer_panel.rs`, `chopper_panel.rs`, `pattern_box.rs` — replace the per-panel `automated` scratch guard with
  `hand_begin`/`hand_finish` so the base writes/publishes and marks dirty when the helper returns `Some(value)`;
  `SHUFFLE` writes `shared.swing` and marks dirty; hover readout uses the live hand value and keeps `(automated)`.
- Modify `rust/crates/acid-app/tests/automation.rs` — `can_take_over` matrix and `ShownAutomation::value_for` match-
  arm tests.
- Modify `rust/crates/acid-app/tests/knob_live.rs` — keep
  `an_automated_dial_ignores_the_hand_while_an_unautomated_dial_still_turns` green and add takeover live tests:
  existing Cutoff lane + Recording + SONG target + auto arm drag moves base and paints the hand; Armed/arm-off/target-
  dim cases stay refused; release returns to the lane; `VOLUME` takeover. Add `SHUFFLE` takeover to
  `tests/pattern_box_live.rs` and clip-envelope takeover to `tests/clip_automation_live.rs`.
- Modify `rust/crates/acid-app/tests/record.rs` (or add `tests/automation_record.rs`) — Controller/Recorder tests:
  `OVERDUB` writes new points over an existing lane from a base move without dropping old points, `REPLACE` clears the
  lane on first touch, touch release writes the return point, and MIDI-note/CC path still records.
- Modify `rust/crates/acid-app/src/ui/timeline.rs` — `View` gains `lane_scroll: usize`, `env_scroll: usize`,
  `lane_scroll_accum: f32`, `env_scroll_accum: f32`, `auto_max: bool`; geometry helpers measuring the strip take
  `max: bool` (`auto_panel_rect`, `tracks_rect`, `auto_list_rect`, row/cell helpers, `auto_visible_rows`,
  `auto_strip_rect`, `auto_curve_cell`, `auto_delete_point_cell`, `auto_max_cell`); `draw` handles wheel scrolling on
  the active lane list, clamps and keeps the selected lane visible, paints the scrollbar thumb, paints/interacts
  `MAX` in both headers, skips covered lane/clip painting + interaction when maximised, and resets `auto_max` when
  the editor closes; update `mirror` clamps; `tips::Control::TimelineAutoMax`.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — add `TimelineAutoMax` (`TIMELINE AUTOMATION MAX`, `MAX`).
- Modify `rust/crates/acid-app/tests/automation_live.rs`, `tests/clip_automation_live.rs` — update geometry calls for
  the `max` argument; add lane-list scroll/selection/scrollbar tests, `MAX` geometry and hit-test tests, wheel-does-
  not-scroll-bars test, header/row fit tests; keep the existing eight-lane and picker tests green.
- Modify `docs/guide/src/30-song-and-timeline.md`, `docs/guide/src/20-reference.md`,
  `docs/guide/src/15-keyboard.md` (only if the record-arm/lock distinction changes wording there),
  `docs/guide/check.sh`, and `docs/guide/src/img/README.md` only if a picture is retaken with approval.

Interfaces later tasks rely on:

```rust
// acid-app/src/automation.rs
impl ShownAutomation {
    /// The value the song is driving `target` to at this playhead, if any.
    pub fn value_for(&self, target: AutomationTarget) -> Option<f32>;
}
/// Whether a live recording pass captures `target`, so an automated control takes the hand.
pub fn can_take_over(controls: &crate::record::Controls, target: AutomationTarget) -> bool;

// acid-app/src/ui/mod.rs
pub struct PanelState {
    // ...
    pub automation_touch: Option<crate::automation::AutomationTarget>,
}

// acid-app/src/ui/face.rs
pub struct AutoHand {
    pub value: f32,
    pub automated: bool,
    pub editable: bool,
}
pub fn hand_begin(
    state: &mut PanelState,
    target: AutomationTarget,
    base: f32,
    learning: bool,
) -> AutoHand;
/// After the widget moved `moved`: returns Some(base) when the caller should publish it.
pub fn hand_finish(
    state: &mut PanelState,
    target: AutomationTarget,
    hand: &AutoHand,
    response: &egui::Response,
    moved: f32,
) -> Option<f32>;

// acid-app/src/ui/timeline.rs
pub struct View {
    // ...
    pub lane_scroll: usize,
    pub env_scroll: usize,
    pub lane_scroll_accum: f32,
    pub env_scroll_accum: f32,
    pub auto_max: bool,
}
pub fn auto_panel_rect(area: Rect, s: f32, max: bool) -> Rect;
pub fn tracks_rect(area: Rect, s: f32, auto_open: bool, max: bool) -> Rect;
pub fn auto_list_rect(area: Rect, s: f32, max: bool) -> Rect;
pub fn auto_lane_row_rect(area: Rect, s: f32, index: usize, max: bool) -> Rect;
pub fn auto_lane_on_cell(area: Rect, s: f32, index: usize, max: bool) -> Rect;
pub fn auto_lane_delete_cell(area: Rect, s: f32, index: usize, max: bool) -> Rect;
pub fn auto_visible_rows(area: Rect, s: f32, max: bool) -> usize;
pub fn auto_strip_rect(area: Rect, s: f32, max: bool) -> Rect;
pub fn auto_curve_cell(area: Rect, s: f32, max: bool) -> Rect;
pub fn auto_delete_point_cell(area: Rect, s: f32, max: bool) -> Rect;
pub fn auto_max_cell(area: Rect, s: f32, max: bool) -> Rect;

// acid-app/src/ui/tips.rs
pub enum Control { /* existing ... */ TimelineAutoMax }
```

Also update the public geometry helpers that call those (`auto_strip_pos`, `auto_playhead_x`, `auto_tick_from_x`,
`auto_value_from_y`, `picker_card_rect`/`auto_picker_key` only if their call into the panel changes) and every call
site and test that passes the old signatures.

## What is wrong today

- **Recording over automation is refused.** `shown_automation` is filled whenever the transport plays, and every
  automated face control (`row_knobs`, `sampler_panel`, `fm_panel`, `texzy_panel`, `replayer_panel`,
  `chopper_panel`, `VOLUME`, `SHUFFLE`) checks `automated` and routes the widget into a scratch value; the base is
  never published, and the painted value comes from the lane every frame, so a drag looks like it snaps back.
  `Recorder::sample`/`sample_clip` only see base atomics change, so an existing lane blocks mouse/face recording even
  when the automation arm is lit and `RECORD` is recording. MIDI CC writes the base directly and can record, but the
  face does not show the hand.
- **Only three lanes are visible and hidden ones are unreachable.** `AUTO_PANEL_H` is 88 with a 24 px list header
  and 20 px row stride, so `auto_visible_rows` is `floor((88 - 24) / 20) = 3`. The list has no wheel scroll and
  `selected_lane` only changes by clicking a visible row or `AddLane`, so a track with more than three lanes can
  have rows the player cannot see or select. The clip-envelope list uses the same geometry and has the same hole.
- **No way to enlarge the strip.** The curve editor is always the remaining ~58 px between the panel header and the
  bottom edge; there is no maximise toggle.
- **The guide blurs the two lock/arm concepts.** `KEY LOCK`/`AUTO LOCK` on the strip are routing chains, while the
  timeline lane's note/envelope icons are the record arms; the current pages do not contrast them clearly enough to
  stop that mistake, and `check.sh` pins the unqualified "a dial the song is driving refuses the hand" sentence.

## The design

- **Takeover core:** `automation::can_take_over(controls, target)` is the one recording predicate (Recording phase;
  device arm + any target lit, or rack auto + SONG lit); `ShownAutomation::value_for(target)` is the one display
  lookup mirroring the audio routing match. `PanelState::automation_touch` holds the single target the hand has
  taken over.
- **Face hand:** `face::hand_begin`/`hand_finish` sit between the lookup and the widgets in every automatable panel.
  They return the shown value (`override` when automated and untouched, `base` when touched or unautomated), whether
  it is automated, and whether it is editable (`!learning && (!automated || can_take_over)`). When a takeover control
  moves, the helper sets `automation_touch` and returns `Some(moved)` so the caller writes/publishes the base and
  marks dirty; a release (`drag_stopped()`/pointer up) or loss of recording eligibility clears the touch. Outside
  takeover the scratch guard remains, and the existing phase 70 live test stays green.
- **Lane list:** `View` gains per-list scroll start + pixel accumulator. The wheel over `auto_list_rect` scrolls the
  active list by row stride; the visible window is stored as a start index clamped to the list length, the selected
  lane is forced into view whenever selection changes (click/add/delete/undo), and a 3*s scrollbar thumb is painted
  when the list overflows. Clicking a row selects its absolute index; the ON/OFF and X keys still target it. The
  wheel over the list does not touch `view.scroll_bar`. The clip-envelope list shares the same rule.
- **`MAX`:** `View::auto_max` toggles from a `MAX` key in both panel headers (left of `DEL PT`, `tips::Control::
  TimelineAutoMax`, lit while maximised). Geometry helpers take `max: bool`: the panel spans `lanes_rect`, `tracks_rect`
  has zero height, the uncovered lane/clip painting and interaction are skipped, and `auto_visible_rows` grows to
  about 15 rows. `MAX` again, or the editor closing, restores the normal 88-px strip and the device lanes.
- **Guide:** page 30 describes takeover while recording (refusal outside), the scrollable lane list, `MAX`, and the
  lock-versus-arm distinction; page 20 carries the same facts in its reference tables; `check.sh` pins the new
  facts and guards the retired unqualified sentence.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `automation.rs` `can_take_over_*` and `shown_automation_value_for_matches_the_audio_routing` | Recording-only takeover; device arm + SONG/CLIP; rack arm + SONG; Armed/Idle/off-arm/dim-target/Unknown false; `value_for` covers every target family |
| `knob_live` takeover tests | Existing Cutoff lane: Armed stays refused; Recording + SONG + auto arm drag moves `shared.cutoff` and publishes; release returns to lane value; `VOLUME` takeover; existing phase 70 refusal test still green |
| `pattern_box_live` / `clip_automation_live` takeover tests | `SHUFFLE` takeover with auto arm and SONG; clip-envelope-driven dial takeover only with CLIP + auto arm in Pattern source |
| `record`/`automation_record` tests | `Controller` over an existing lane: `OVERDUB` adds points from a base move while keeping old points; `REPLACE` clears the lane on first touch; touch release return point; MIDI CC base write records |
| `automation_live` scroll tests | 6 lanes: wheel over list moves window rows, does not move bars; click on a scrolled row selects its absolute index; add/delete keeps selected visible; scrollbar painted only when overflowing |
| `automation_live` `MAX` tests | `MAX` click sets `auto_max`; panel top == lanes top, `tracks_rect` zero height, curve strip taller, >3 rows visible; click over covered lane/clip does not change selection; second click restores 88-px panel and lanes; resets when editor closes |
| `clip_automation_live` scroll/MAX tests | Clip-envelope lane list scrolls and maximises with the same geometry |
| `automation_live` + `clip_automation_live` fit tests | `MAX`/`DEL PT`/`CURVE` keys, lane rows, labels and list stay inside the panel with no overlap at 0.65x/1x/1.6x; existing eight-lane and picker tests updated to the `max: false` signatures stay green |
| Guide `./docs/guide/check.sh` | Page 30/20 describe takeover, scroll, `MAX`; locks vs record arms stated; unqualified refusal sentence guarded gone; photo rows only change with player approval |

## Task list

1. **Automation takeover core and all automatable face controls.** Add `can_take_over` and
   `ShownAutomation::value_for` in `automation.rs`; add `PanelState::automation_touch`; add
   `face::{AutoHand, hand_begin, hand_finish}` and switch the six tone-dial panels, `VOLUME` and `SHUFFLE` to them;
   add unit tests in `automation.rs`, live takeover/refusal/release tests in `knob_live.rs`, `pattern_box_live.rs`
   and `clip_automation_live.rs`, and Controller/Recorder tests for overdub/replace/return point over an existing
   lane in `tests/record.rs` (or a new `tests/automation_record.rs`). Run the three cargo gates and commit.
   **Green commit.**
2. **Scrollable lane lists and `MAX` in the automation/clip-envelope strip.** Add the scroll fields, accumulators,
   `auto_max` and `TimelineAutoMax` tip to `timeline.rs`/`tips.rs`; thread the `max` argument through the strip
   geometry helpers and update every caller/test; implement wheel scrolling, selected-lane visibility, scrollbar
   thumb, `MAX` painting/interaction, covered lane/clip suppression and editor-close reset; add the `automation_live`
   and `clip_automation_live` scroll, `MAX`, hit-test and fit tests; update existing geometry tests. Run the three
   cargo gates and commit. **Green commit.**
3. **Guide wording, pinned facts and pictures.** Update `docs/guide/src/30-song-and-timeline.md`,
   `docs/guide/src/20-reference.md` and `docs/guide/src/15-keyboard.md` (if needed) with the takeover, scrolling,
   `MAX` and lock-vs-record-arm wording; update `docs/guide/check.sh` pins and gone guards; retake a picture only if
   the player approves it (record the answer in `## Progress`, update `docs/guide/src/img/README.md` with the row if
   so). Run `./docs/guide/check.sh`, the three cargo gates, and commit. **Green commit.**
4. **Branch review and PR.** Dispatch a fresh read-only strong-tier reviewer over the branch diff against `main`
   with this plan's Files/Interfaces blocks; apply findings on the branch, record them in `## Progress`, re-run all
   gates, open the PR against `main` (never push directly to `main`).

## Non-goals

- No new automation targets, arrangement/save-format change, `SAVE_VERSION` bump, audio-path change, MIDI pickup rule
  change, new learn target, new template binding or new keyboard shortcut.
- No multi-lane curve overlay, resizable splitter or separate automation face; `MAX` is an in-face toggle.
- No change to the clip-envelope `ENV` picker beyond sharing the scrolling/`MAX` strip layout.
- No automatic change to `KEY LOCK`/`AUTO LOCK` behaviour or auto-arming from a lock click.
- No screenshot retake without the player's approval.

## Progress

- [x] Design written and committed at `docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`;
  plan written in `plans/phase 78/`. Root cause checked against the code: the automated-control guard in the six
  tone-dial panels, `VOLUME` and `SHUFFLE` writes into a scratch value whenever a lane drives the control, so the
  base never changes and `Recorder::sample` records nothing; and `auto_visible_rows` is 3 with no list scroll.
  Tasks 1–4 remain.
- [x] **Task 1 — Automation takeover core and all automatable face controls.** Done and committed on
  `phase-78-automation-recording-and-lanes`.
  - Added `automation::can_take_over` and `ShownAutomation::value_for` in `src/automation.rs` (both full `match`es,
    no `_` arms). `value_for` reads the resolved override fields directly, so `Pan` is the strip's `-1..=1` domain
    and switches are `0`/`1`; out-of-range slots, `Unknown` and non-automatable knobs are `None`.
  - Added `PanelState::automation_touch: Option<AutomationTarget>` (default `None`) and
    `face::{AutoHand, hand_begin, hand_finish}` in `src/ui/face.rs`; removed `face::tone_value` (folded into
    `hand_begin`, no callers left).
  - Switched `row_knobs`, `sampler_panel`, `fm_panel`, `texzy_panel`, `replayer_panel`, `chopper_panel`,
    top-strip `VOLUME` (`src/ui/mod.rs`) and `SHUFFLE` (`src/ui/pattern_box.rs`) to `hand_begin`/`hand_finish`.
    A takeover latches on the first moved frame, clears on release/pointer-up (wheel/double-click clear in that
    same frame), and the phase-70 refusal test stays green.
  - Tests: `tests/automation.rs` (`can_take_over_requires_a_capturing_recording_pass`,
    `shown_automation_value_for_matches_the_audio_routing`), `tests/knob_live.rs` (Cutoff takeover/refusal/release
    and VOLUME takeover), `tests/pattern_box_live.rs` (SHUFFLE takeover + Armed refusal), `tests/clip_automation_live.rs`
    (clip-envelope takeover only with CLIP + auto arm), and new `tests/automation_record.rs` (OVERDUB keeps old
    points, REPLACE clears on first touch, touch-release return point, MIDI CC base write records).
  - Gates: `cargo nextest run --workspace` (3594 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
    `cargo fmt --check` — all green. No guide or screenshot change in this task.
  - Decision: `tests/automation_record.rs` is a new file rather than extending the already-large `tests/record.rs`.
    No app/Xvfb was launched (a pre-existing `target/release/takka-acid`, PID 1668909, from an unrelated VS Code
    terminal was left untouched).
  - Tasks 2–4 remain.
- [x] **Task 2 — Scrollable lane lists and `MAX` in the automation/clip-envelope strip.** Done and committed on
  `phase-78-automation-recording-and-lanes`.
  - `ui::timeline::View` gained `lane_scroll`, `lane_scroll_accum`, `env_scroll`, `env_scroll_accum` and `auto_max`
    (plus two private seen-selection fields, see decisions). `mirror` clamps the new scroll offsets when the lists
    shrink and resets `auto_max` when the automation/clip-envelope editor is no longer open; `draw` also resets it and
    clamps every frame.
  - Threaded `max: bool` through `tracks_rect`, `auto_panel_rect`, `auto_list_rect`, `auto_lane_row_rect`,
    `auto_lane_on_cell`, `auto_lane_delete_cell`, `auto_visible_rows`, `auto_strip_rect`, `auto_curve_cell`,
    `auto_delete_point_cell`, the new `auto_max_cell`, and their callers `auto_strip_pos`, `auto_playhead_x`,
    `auto_tick_from_x`, `auto_value_from_y`; updated all existing tests and call sites. While maximised the panel spans
    `lanes_rect`, `tracks_rect` has zero height, the lane/clip painting and interactions are skipped, the strip takes
    the full height and `auto_visible_rows` is 15 at design size.
  - Added wheel scrolling of the active lane list (song lanes or clip envelopes) with the same pixel-accumulator rule
    as the bar window, clamped to `len - visible_rows`; a wheel over the list never moves `view.scroll_bar`. Added the
    3*s right-edge scrollbar thumb painted only when the list overflows, and selected-row visibility on selection
    changes (click/add/delete/undo) while allowing the player to scroll away.
  - Added `tips::Control::TimelineAutoMax` (`TIMELINE AUTOMATION MAX`, no shortcut/learn target) and the `MAX` key in
    both panel headers, left of `DEL PT`, lit while maximised and toggling `view.auto_max` directly with no `Request`.
  - Tests added: `automation_live::{the_lane_list_scrolls_selection_and_scrollbar,
    max_geometry_hit_test_restore_and_editor_close_reset, automation_panel_header_list_and_rows_fit_at_every_scale}`
    and `clip_automation_live::{the_clip_envelope_list_scrolls_selection_and_scrollbar,
    clip_envelope_max_geometry_hit_test_restore_and_editor_close_reset,
    clip_envelope_panel_header_list_and_rows_fit_at_every_scale}`; existing eight-lane/picker tests updated to the
    `max: false` signatures and stay green.
  - Gates: `cargo nextest run --workspace` (3600 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` — all green. No guide or screenshot change in this task; no app or Xvfb launched.
  - Decision: `View` carries two private fields (`lane_scroll_seen`, `env_scroll_seen`) so `draw` can tell a
    selection change from a wheel-scrolled window: the selected lane is forced into view only when its index changes,
    instead of every frame, which is what lets the player scroll away from it.
  - Decision: `lane_rect` keeps its existing signature (`tracks_rect(..., max: false)`) and the lane/clip loop is
    skipped entirely while maximised, so no covered lane/clip is painted or interactive.
  - Tasks 3–4 remained.
- [x] **Task 3 — Guide wording, pinned facts and pictures.** Done and committed on
  `phase-78-automation-recording-and-lanes`.
  - `docs/guide/src/30-song-and-timeline.md`: separated the strip's `KEY LOCK` / `AUTO LOCK` performance routing chains
    from the timeline lane's note/automation record arms; described the record-arm and `RACK` `AUTO` takeover rule while
    a recording pass is recording the target, the refusal outside recording, and that it applies to song lanes and clip
    envelopes alike; described the wheel-scrolled automation and clip-envelope lane lists with the overflow-only
    scrollbar thumb, selected-lane visibility, absolute-index row clicks and that the wheel never moves the bar window;
    described `MAX` (left of `DEL PT`, lit while maximised, raising the strip over the device lanes to about fifteen rows
    and a full-height curve editor, restoring on a second press or editor close).
  - `docs/guide/src/20-reference.md`: added the `On the timeline's automation and clip-envelope strip` gesture table
    carrying the same facts, the lock-vs-record-arm distinction and the takeover rule, and named `MAX` with the
    timeline's strip keys.
  - `docs/guide/src/15-keyboard.md`: unchanged — no shortcut or key wording changed in this task.
  - `docs/guide/check.sh`: added phase 78 positive pins for the takeover, scroll, scrollbar thumb, `MAX` and lock-vs-arm
    wording, and gone guards for the unqualified `a dial the song is driving refuses the hand` sentence and the retired
    `windows around the selected lane` claim.
  - Pictures: inspected `docs/guide/src/img/README.md` and `song.png` (the only picture the changed pages reference).
    `song.png` shows the timeline view with the automation/clip-envelope strip closed, so the new `MAX` header key is not
    visible, and its lane arm icons and layout are unchanged; no existing picture visibly contradicts the new behaviour,
    so nothing was retaken and no app or Xvfb was launched.
  - Gate: `./docs/guide/check.sh` — green (`guide: ok`). No code files changed, so the cargo gates were not rerun (per the
    task brief and AGENTS.md's documentation-only rule).
  - Task 4 remained.
- [x] **Task 4 — Branch review and PR.** Branch review findings applied on `phase-78-automation-recording-and-lanes`;
  PR open against `main`: https://github.com/iansaiccount/takkaacid/pull/127 (no merge).
  - Finding 1 (Important) — toggling `MAX` lost the selected lane with 6+ lanes because `lane_scroll_seen` /
    `env_scroll_seen` matched the selected index while the visible-row count changed. `ui::timeline::View` gained a
    private `refit_rows` flag set by `set_auto_max` on every `MAX` toggle and editor-close reset; `draw` snapshots the
    flag at frame start so the toggle frame does not consume it against the old row count, and the next draw's
    `keep_row_visible` refits the selected row into the new window. Regression tests added:
    `automation_live::toggling_max_refits_the_selected_lane_into_view` and
    `clip_automation_live::toggling_clip_max_refits_the_selected_envelope_into_view` (both fail without the refit).
  - Finding 2 (Important) — added `knob_live` lifecycle cases: `wheel_and_double_click_take_over_an_automated_dial_during_a_capturing_pass`
    (wheel writes the base from the lane value, double-click writes 0.5, both clear the touch),
    `wheel_and_double_click_stay_refused_on_an_automated_dial_outside_recording` (Armed/Idle leave the base and
    `automation_touch` untouched), and `losing_recording_eligibility_mid_touch_stops_the_takeover` (phase -> Armed,
    arm off, or target off during a held drag clears `automation_touch` and stops further base writes). No `face.rs`
    change was needed; existing `hand_begin`/`hand_finish` already passed the new cases. Nothing deferred.
  - Finding 3 (Minor) — moved the smooth-scroll-by-delta helper to `tests/common/mod.rs` as `wheel_delta_in` and the
    3-px scrollbar-thumb filter as `scrollbar_thumbs`; removed the duplicate local helpers from
    `tests/automation_live.rs` and `tests/clip_automation_live.rs` and pointed both at the shared harness.
  - Finding 4 (Minor) — extracted `main::mirror_timeline_face` from `fill_mirrors`: when neither `panel.timeline` nor
    `bar_edit` is up it calls `timeline_view.set_auto_max(false)`, clearing `auto_max` (and arming the row refit) so
    reopening the timeline face starts unmaximised. Added
    `main.rs` unit test `closing_the_timeline_face_clears_max_so_reopening_starts_unmaximised`.
  - Reviewer limitation: the read-only reviewer session had no shell/tool access, so it judged the checked-out branch
    tree rather than `git diff`; the parent verified the commit range (`main..HEAD`), ran all gates and opened the PR.
  - Final verification on `6c0803cf`: `cargo nextest run --workspace` (3606 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean,
    `./docs/guide/check.sh` `guide: ok`. No app or Xvfb launched (pre-existing `target/release/takka-acid` left
    untouched). PR #127 opened against `main`.
