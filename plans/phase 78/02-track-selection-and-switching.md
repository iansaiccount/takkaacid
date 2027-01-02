# Track selection and switching Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Make track selection in the timeline reliable — clicking anywhere on a lane row (including its device name
chip), or picking a device in the top strip, selects that track — and add a `TRACK` key to the automation strip
header that cycles through every track with automation and the `RACK` row, in both normal and `MAX` view.

**Architecture:** `timeline::View` gains a single `select_device(number)` rule used by lane clicks, the top-strip
selection drain in `main`, and a new `show_owner`/owner-cycling rule; the lane row interaction covers the name chip
and bar area while excluding the record-arm cells; the automation strip header gains an `auto_track_cell` key with
`tips::Control::TimelineTrack`. Owners are derived from the arrangement's non-empty automation lanes and the
`view.lanes` rack order, never a hand-kept list.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** follow-up to
[`docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`](../../docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md);
this plan records the follow-up decisions.

## Global Constraints

- **Whole-lane selection:** clicking the device name chip (left of the arm icons) or the lane's bar area selects that
  device: `selected_device = Some(number)`, `selected_rack = false`, `selected_placement = None`, `strip.selected =
  lane_index`, `device_request = Some(Request::Select(lane_index))`. A name-chip click leaves `selected_bar` alone; a
  bar-area click still sets the bar. The note/auto arm cells remain arm toggles and do not select the lane; clip
  clicks keep selecting their placement and bar. While `auto_max` is true the lanes stay covered and skipped.
- **Top-strip selection follows:** whenever the selected device changes through `main` (`switched_device`, including
  `Request::Select` from a strip cell, keyboard/MIDI selection, add/duplicate), and the timeline face is open, the
  timeline's `selected_device` follows that device's number, `selected_rack` clears, and a changed device clears
  `selected_placement`; selecting the already-selected device from the header while on the `RACK` row clears
  `selected_rack` without losing the current clip placement. `View::select_device(number)` is the one rule; the
  `timeline::mirror` clamp still handles a removed device.
- **`TRACK` selector:** the song automation panel header gets one `TRACK` key (label exactly `TRACK`, no shortcut,
  not learnable, tip `AUTOMATION TRACK`) left of `MAX`, present in normal and `MAX` view, in the song automation
  panel only (not the clip-envelope header). It cycles the editor owner through the ordered owners that actually have
  automation: each rack device with at least one lane, in rack order, then `RACK` (`None`) when
  `arrangement.rack_automation` is non-empty; tracks with no lanes are skipped. With fewer than two owners a click is
  a no-op. Cycling changes the owner with one rule: a device owner sets `selected_rack = false`, `selected_device =
  Some(number)`, clears `selected_placement`, `selected_point`, resets `selected_lane`/`lane_scroll` and its
  accumulator, sets `strip.selected` to its lane index and emits `device_request = Some(Request::Select(lane_index))`
  so the face and top strip follow; `RACK` sets `selected_rack = true` and resets lane selection/scroll without
  changing the selected device or emitting a Select. Switching owner never changes `selected_bar` or `scroll_bar`,
  and `auto_max` stays as it is.
- **No `_` arm** on catalogue enums; the owner list and the cycle selection are derived from the arrangement and
  `view.lanes`, not a second table. No new fonts/glyphs; no new save-format, audio-path, MIDI-learn or shortcut
  change.
- **Fit:** `TRACK`, `MAX`, `DEL PT`, `CURVE`, lane rows and labels stay inside the header/panel with no overlap at
  0.65x, 1x and 1.6x; the existing scroll/MAX/lane-list tests stay green.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete (leave any pre-existing player-owned release instance untouched). One cargo writer at a time.
- **Screenshots:** do not retake any guide picture without the player's approval; record the answer in `## Progress`.
- **Branch:** extend `phase-78-automation-recording-and-lanes` (PR #127) from its current tip; every task commits
  there and the existing PR is updated.

## Review Focus

- **Lane row click:** clicking the device name chip selects that track (device mirror, strip selection, `Select`
  request, `selected_rack` false, `selected_bar` unchanged); clicking the bar area still sets the bar; clicking the
  note/auto arm cells still toggles only the arm; clicking a clip keeps its placement and bar; nothing is clickable
  behind the maximised strip.
- **Top-strip sync:** selecting a device through `main` while the timeline is open moves the timeline's
  `selected_device`, clears `RACK`, clears `selected_placement` only when the device changes, and selecting the
  current device while `RACK` is selected returns to that device's lanes; clicking a clip in the timeline is not
  clobbered by the following `Select` drain.
- **`TRACK` cycle:** owners include only devices with at least one automation lane plus `RACK` when it has lanes, in
  rack order with wrap; tracks without lanes are skipped; one owner no-ops; the key works while `MAX` is lit and
  keeps `MAX`; cycling to a device emits `Select` and selects its track, cycling to `RACK` sets `selected_rack` and
  leaves the device selection; lane selection/scroll resets on an owner change and `selected_bar`/`scroll_bar` stay;
  the clip-envelope header is unchanged.
- **Fit and regressions:** header keys do not overlap at 0.65x/1x/1.6x, row labels still fit, and all existing
  scroll/MAX/automation tests stay green.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/ui/timeline.rs`:
  - Lane interaction covers the name chip and bar area (excluding `lane_note_cell`/`lane_auto_cell`), keeping clip
    and arm interactions intact.
  - `impl View`: `pub fn select_device(&mut self, number: usize)` and `pub fn show_owner(&mut self, owner:
    Option<usize>)` (or equivalent single rule) so lane/header/`TRACK` selection share one owner-change path;
    `select_device` clears `selected_rack`, resets lane selection/scroll and clears `selected_placement` when the
    device changes while preserving placement for the same device.
  - `pub fn automation_owners(lanes: &[LaneMirror], arrangement: &Arrangement) -> Vec<Option<usize>>` (or an
    internal equivalent) returning devices with non-empty `track.automation` in lane order plus `None` when
    `rack_automation` is non-empty.
  - `pub fn auto_track_cell(area: Rect, s: f32, max: bool) -> Rect` placed left of `auto_max_cell` with the same
    key gap; paint and interact the `TRACK` key in the song automation header only, cycling owners on click.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — add `Control::TimelineTrack` (`AUTOMATION TRACK`, no shortcut).
- Modify `rust/crates/acid-app/src/main.rs` — a small helper (e.g. `sync_timeline_device(panel: &mut PanelState,
  number: usize)`) that calls `timeline_view.select_device(number)` when `panel.timeline` is open, called from
  `switched_device`; add a unit test for the helper.
- Modify `rust/crates/acid-app/tests/timeline_live.rs` — name-chip click selects the lane with the right fields;
  arm clicks do not select; bar-area/clip click tests still pass; `View::select_device` same/different device and
  RACK-clearing cases.
- Modify `rust/crates/acid-app/tests/automation_live.rs` — owner list excludes empty tracks and includes `RACK`;
  `TRACK` cycles device → device → RACK → device, emits `Select`, resets lane/scroll, preserves bar and `MAX`;
  one owner no-ops; header/list/row fit at 0.65x/1x/1.6x with `TRACK`; existing scroll/MAX tests stay green.
- Modify `docs/guide/src/30-song-and-timeline.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh` — document
  whole-lane/device-chip selection, top-strip sync, and the `TRACK` cycle (normal and `MAX`); pin the facts and
  guard retired wording; picture rows only if retaken with approval.

Interfaces later tasks rely on:

```rust
// acid-app/src/ui/timeline.rs
impl View {
    /// Follow a device selected outside the lane grid: clear RACK and reset the lane selection/scroll when the
    /// device changes, keeping the clip placement when the device is already the selected track.
    pub fn select_device(&mut self, number: usize);
    /// Make `owner` the automation editor's owner (`None` = RACK) with the shared lane/point/scroll reset.
    pub fn show_owner(&mut self, owner: Option<usize>);
}
pub fn automation_owners(
    lanes: &[LaneMirror],
    arrangement: &Arrangement,
) -> Vec<Option<usize>>;
pub fn auto_track_cell(area: Rect, s: f32, max: bool) -> Rect;

// acid-app/src/ui/tips.rs
pub enum Control { /* existing ... */ TimelineTrack }
```

## What is wrong today

- Clicking a lane's device name chip does nothing: the lane selection interaction starts at `run_left` (after the
  label column), so only the bar area and clip blocks select a track. Clicking the name of a track — the obvious
  target — leaves the automation strip on the old track.
- Selecting a device in the top strip changes `rack.selected` and `strip.selected`, but `timeline::mirror` never
  updates `timeline_view.selected_device` (it only clamps an invalid one). So the timeline lane highlight and the
  automation strip stay on the old device.
- The automation strip lists only its current owner's lanes; `MAX` covers the device lanes, so there is no way to
  switch to another modified track at all while maximised and no owner selector in the strip header.

## The design

- **One device-selection rule:** `View::select_device(number)` sets `selected_device = Some(number)`,
  `selected_rack = false`, and when the number differs from the previous selected device clears
  `selected_placement` and resets `selected_lane`/`selected_point`/`lane_scroll`/accumulators; when the number is the
  same it still clears `selected_rack` but keeps a clip placement. Lane name-chip clicks call it plus
  `strip.selected`/`device_request`; bar/clip clicks keep their existing writes (they already set those fields);
  `main::switched_device` calls the helper when the timeline face is open so header/ keyboard/ MIDI device selection
  follows through.
- **`TRACK` header selector:** `automation_owners` walks `view.lanes` in rack order and keeps each device whose
  arrangement track has a non-empty automation list, appending `None` if `rack_automation` is non-empty. `TRACK`
  sits left of `MAX` in the song automation header (not the clip-envelope header). A click picks the owner after the
  current owner in this list, wrapping (current owner not in list -> first owner). Owner changes go through
  `View::show_owner`; device owners additionally set `strip.selected` to the lane index and emit
  `device_request = Some(Request::Select(lane_index))` so the face and top strip follow; `RACK` clears nothing
  else. `selected_bar`/`scroll_bar` and `auto_max` are untouched; lane selection and scroll reset. With fewer than
  two owners the click does nothing.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `timeline_live` name-chip click | Clicking the device name area selects that lane (`selected_device`, `strip.selected`, `device_request Select`, `selected_rack` false, `selected_bar` unchanged); clicking a note/auto arm cell toggles only the arm; bar/clip click tests stay green |
| `timeline_live` `View::select_device` | Following a new device clears RACK and placement, resets lane/scroll; following the same device clears RACK but keeps a clip placement; RACK selection is never created by a device select |
| `main` sync test | `sync_timeline_device` updates the timeline only while `panel.timeline` is open and leaves it untouched when closed |
| `automation_live` owners list | `automation_owners` returns only devices with lanes in lane order plus `RACK` when rack lanes exist; no lanes yields empty; tracks with empty tracks skipped |
| `automation_live` `TRACK` cycle | Device → next modified device → RACK → first device with wrap; empty tracks skipped; owner change updates `selected_device`/`selected_rack`, list labels, resets lane/scroll, emits `Select` for devices, does not emit for RACK, leaves `selected_bar`/`scroll_bar`/`auto_max` alone; one owner no-ops; works with `MAX` lit and keeps `MAX` |
| `automation_live` fit | `TRACK`, `MAX`, `DEL PT`, `CURVE`, rows and labels fit with no overlap at 0.65x/1x/1.6x; clip-envelope header has no `TRACK` key |
| Guide `./docs/guide/check.sh` | Page 30/20 document name-chip/device selection, top-strip follow-through and `TRACK` (normal and `MAX`); pins green, retired wording guarded, picture rows only with approval |

## Task list

1. **Lane row selection and top-strip follow-through.** Make the device name chip select the lane (arm cells excluded,
   bar/clip behaviour preserved), add `View::select_device`, call the `main` sync helper from `switched_device`, add
   the `timeline_live` click/select tests and the `main` helper test. Run the three cargo gates and commit. **Green
   commit.**
2. **`TRACK` owner selector in the song automation header.** Add `automation_owners`, `auto_track_cell`,
   `Control::TimelineTrack`, `View::show_owner`, paint/interact the `TRACK` key left of `MAX` in the song automation
   header only, cycle owners on click with device `Select` emission, and add the `automation_live` owners/cycle/fit
   tests. Run the three cargo gates and commit. **Green commit.**
3. **Guide wording and pinned facts.** Update `docs/guide/src/30-song-and-timeline.md` and
   `docs/guide/src/20-reference.md` for whole-lane selection, top-strip follow-through and `TRACK`, and update
   `docs/guide/check.sh` pins/gone guards. Retake a picture only with the player's approval (record it); run
   `./docs/guide/check.sh` and the three cargo gates and commit. **Green commit.**
4. **Branch review and PR update.** Dispatch a fresh read-only strong-tier reviewer over the new diff on
   `phase-78-automation-recording-and-lanes`, apply findings, update `## Progress`, re-run gates, push the branch
   (PR #127 updates; never push directly to `main`).

## Non-goals

- No stacked all-tracks automation overview (`ALL` mode) this round: the `TRACK` cycle covers switching tracks, and
  an all-tracks list stays a later option.
- No `TRACK` selector in the clip-envelope header, no change to the clip-envelope picker/rows.
- No new automation targets, arrangement/save-format change, audio-path change, learn target, template binding or
  keyboard shortcut; no change to `KEY LOCK`/`AUTO LOCK`.
- No screenshot retake without the player's approval.

## Progress

- [x] **Task 1 — lane row selection and top-strip follow-through.** Done and committed on
  `phase-78-automation-recording-and-lanes`.
  - `ui::timeline::View` gained `pub fn select_device(&mut self, number: usize)`: always sets
    `selected_device = Some(number)` and `selected_rack = false`; on a device change clears
    `selected_placement`, resets `selected_lane`/`selected_point`/`lane_scroll`/`lane_scroll_accum` and the
    clip-envelope `env_lane`/`env_point`/`env_scroll`/`env_scroll_accum` (plus the private scroll-seen twins); on
    the same device preserves placement and lane selection.
  - The lane interaction in `timeline::draw` covers the full lane row (`rect`) and guards against
    `lane_note_cell`/`lane_auto_cell`: a click left of `run_left` is a name-chip click (selects the track, clears
    placement, leaves `selected_bar`), a click in the bar area also sets `selected_bar`, both call `select_device`
    and then clear `selected_placement` plus `strip.selected`/`device_request = Select(lane_index)`. A same-device
    click keeps lane selection/point/scroll; a new-device click resets lane and envelope fields via `select_device`.
    Arm cells and clips keep their own later interactions (and arm clicks do not select the lane).
  - `main.rs` gained `sync_timeline_device(panel, number)` (calls `select_device` only while `panel.timeline` is
    open) and `switched_device` calls it with `self.rack.device().number` after the focus update; `timeline::mirror`'s
    invalid-device clamp is untouched. `show_owner` left for Task 2.
  - Tests: `tests/timeline_live.rs`
    (`clicking_a_lane_name_chip_selects_that_lane_without_moving_the_bar`,
    `clicking_a_lane_arm_cell_toggles_only_its_arm`, `select_device_clears_rack_and_only_resets_on_a_new_device`) and
    `main.rs` unit test `sync_timeline_device_follows_the_open_face_and_leaves_it_alone_when_closed`. Existing
    bar-area, clip-click and arm tests stay green.
  - Gates: `cargo nextest run --workspace` (3610 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` — all green. No app/Xvfb launched. Tasks 2–4 remain.
- [x] **Task 2 — `TRACK` owner selector.** Done and committed on `phase-78-automation-recording-and-lanes`.
  - `ui::timeline` gained `automation_owners(&[LaneMirror], &Arrangement) -> Vec<Option<usize>>` (devices with
    non-empty `track.automation` in `view.lanes` order, then `None` only when `rack_automation` is non-empty;
    empty/absent tracks and absent devices are skipped) and `View::show_owner(Option<usize>)` (device owner sets
    `selected_device` and clears `selected_rack`; both clear `selected_placement`/`selected_point` and reset
    `selected_lane`/`lane_scroll`/`lane_scroll_accum`; `None` leaves `selected_device` alone; neither touches
    `selected_bar`, `scroll_bar`, `auto_max` or the clip-envelope fields).
  - `auto_track_cell(area, s, max)` sits `KEY_GAP` left of `auto_max_cell` with `AUTO_TRACK_W = 52.0`; the
    `TRACK` key is painted/interacted in the SONG automation header only (normal and `MAX`), unlit, with
    `tips::Control::TimelineTrack` (`AUTOMATION TRACK`, no shortcut, target `None`). A click cycles owners with wrap
    (current owner not in the list picks the first; fewer than two owners is a no-op), applies `show_owner`, and for
    device owners also sets `strip.selected` and `device_request = Some(Request::Select(lane_index))`; RACK emits no
    request.
  - Consistency: the Task 1 lane-click path calls `select_device` then clears `selected_placement` (as the review
    fix restored), so same-device bar clicks keep lane selection/scroll; the RACK row and RACK `AUTO` header clicks
    keep their baseline reset (`selected_rack = true`, `selected_lane = 0`, `selected_point = None`) without touching
    `selected_placement` or `lane_scroll`. `show_owner` is used by the `TRACK` cycle only; clip clicks and
    `select_device` keep their existing placement rules.
  - Tests in `tests/automation_live.rs`: `automation_owners_lists_only_tracks_with_lanes_in_rack_order`,
    `show_owner_resets_lane_selection_and_keeps_unrelated_state`,
    `track_key_cycles_owners_with_wrap_and_keeps_bar_scroll_and_max`,
    `track_key_cycles_while_max_is_lit_and_keeps_max`, `track_key_is_a_no_op_with_fewer_than_two_owners`,
    `track_key_picks_the_first_owner_when_the_current_one_is_not_in_the_list`, and
    `clip_envelope_header_has_no_track_key`; `automation_geometry_and_header_keys` and
    `automation_panel_header_list_and_rows_fit_at_every_scale` now include the `TRACK` key/tip and check no key or
    label overlap at 0.65x/1x/1.6x. Existing scroll/MAX/lane-list tests stay green.
  - Gates: `cargo nextest run --workspace` (3617 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` — all green. No guide or screenshot change in this task; no app or Xvfb launched.
- [x] **Task 3 — guide wording and pinned facts.** Done and committed on
  `phase-78-automation-recording-and-lanes`.
  - `docs/guide/src/30-song-and-timeline.md`: the Placing clips section now says clicking anywhere on a device
    lane row — including the device name chip — selects that track (moving the top strip and automation editor,
    leaving `RACK`), a bar-area click also moves the selected bar while a name-chip click leaves it, clip clicks
    keep selecting placement/bar, the note/auto arm icons only toggle their arms, and selecting a device in the
    top strip or by keyboard/MIDI also selects that track in the timeline and leaves `RACK` (placement clears on
    a device change, stays for the same device from the header). The Automation section documents the `TRACK` key
    left of `MAX`: cycles every track with automation lanes in rack order (skipping empty ones) then the `RACK`
    row when it has lanes, wrapping, no-op under two owners, normal and `MAX` views, keeps `MAX` lit and the bar
    scroll, selects devices as a lane click does and leaves the selected bar put, and `RACK` leaves the device
    alone. The Clip envelopes section says the strip shares the lane list, scrollbar and `MAX` key but its header
    has no `TRACK` key.
  - `docs/guide/src/20-reference.md`: the timeline gesture table gained `click a device lane row` and
    `click `TRACK`` rows (the latter spells out the song-automation-header-only placement, owner order, no-op under
    two owners, `MAX`/scroll preservation and device `Select` emission); the top-strip row notes timeline selection
    and leaving `RACK`, and the bottom-row paragraph names the `TRACK` owner cycle. Table heading widened to
    cover the device lanes.
  - `docs/guide/check.sh`: Phase 78 task 3 positive pins for both pages' new facts (whole-lane/name-chip/bar-area
    selection, arm-only icons, top-strip/keyboard/MIDI follow-through, placement rule, `TRACK` cycle and
    normal/`MAX`/bar-scroll preservation, clip-envelope header exclusion), plus gone guards for the retired
    `clicking a lane's empty row selects that device and bar` and `shares the automation strip's lane list and
    header` wording.
  - Pictures: `docs/guide/src/img/README.md` checked and `img/song.png` (the only timeline picture, referenced by
    page 30) inspected; it shows the lane grid with no automation strip open, so the new `TRACK` key is not in it
    and the lane/top-strip selection changes are interaction-only. No picture visibly contradicts the new
    behaviour and none was retaken; no player approval is needed for a retake.
  - Gates: `./docs/guide/check.sh` green (`guide: ok`). No code changed in this task, so the cargo gates were not
    run then; after the branch-review fixes the three cargo gates were run and are green (see the Task 4 note
    below). No app or Xvfb launched.
- [x] Task 4 — branch review and PR update. Branch-review findings applied and committed; branch pushed to PR #127.
  - **Finding 1 (lane-click regression):** lane clicks now call `select_device` then set `selected_placement =
    None`; same-device bar clicks preserve `selected_lane`/`selected_point`/`lane_scroll` (and envelope state) while
    clearing placement, and new-device clicks reset lane and envelope selection/scroll via `select_device`. RACK row
    and RACK `AUTO` clicks restored to baseline (`selected_rack = true`, `selected_lane = 0`, `selected_point =
    None`, leaving `selected_placement` and `lane_scroll` alone). Added `timeline_live` tests:
    `clicking_a_lane_bar_area_on_the_same_device_keeps_lane_selection_and_clears_placement`,
    `clicking_a_lane_on_a_new_device_resets_the_envelope_selection_and_scroll`, and
    `rack_row_and_rack_auto_clicks_keep_the_clip_placement_and_lane_scroll`.
  - **Finding 2 (`switched_device` wiring not covered main-level):** deferred — no seam without constructing the
    full `TakkaApp` (which needs an audio device/window); `sync_timeline_device` is unit-tested and the call in
    `switched_device` is one line. Recorded here as a deferred integration test.
  - **Finding 3 (MIDI focus on the already-selected device):** `apply_performance_requests` now calls
    `sync_timeline_device(panel, rack.device().number)` for a valid `device_slot` naming the current device (no
    switch, so draft-edit cancelling semantics are unchanged); an actual switch still flows through
    `switched_device`. Added main test `midi_focus_on_the_current_device_clears_rack_without_reporting_a_switch`
    (also checks an out-of-range slot leaves RACK alone).
  - **Finding 4 (unreachable owner test):** renamed/commented the test as
    `track_key_falls_back_to_the_first_owner_defensively`, noting the fallback is defensive-only: `TRACK` is
    intentionally absent when the current owner has no automation lanes because `auto_editor_open` is false so the
    strip (and header) is not drawn; switching then is by a lane row or the top strip, and in `MAX` the lanes are
    visible because the strip is closed.
  - **Finding 5:** this Progress section refreshed (Task 1 lane-click wording, Task 2 consistency wording, Task 3
    gate note, duplicate Task 4 line removed).
  - **Open risk `ConfirmRemove`:** handled — after a successful `rack.remove` in `apply_device_request`,
    `sync_timeline_device` follows `rack.device().number` so an implicit selection shift updates the timeline. No
    direct `TakkaApp` integration test (same construction limit as Finding 2); the helper is unit-tested.
  - Gates after review fixes: `cargo nextest run --workspace` (3621 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` — all green. Guide unchanged; no
    app or Xvfb launched.
  - Final parent verification on `8c33813b`: `cargo nextest run --workspace` (3621 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh`
    `guide: ok`. Branch pushed to `origin/phase-78-automation-recording-and-lanes`; PR #127 updated (open, no merge).
    No app or Xvfb launched; pre-existing release `takka-acid` left untouched.
