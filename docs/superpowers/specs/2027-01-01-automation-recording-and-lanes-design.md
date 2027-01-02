# Automation recording and the lane editor — design

## Intent

Automation recording works in the simple case but breaks the moment the loaded song already owns the control you
want to change. When a lane drives a dial, that dial refuses the hand on the face; the face redraws the lane's value
every frame, so a drag looks like it snaps straight back and the recorder never sees the manual base move. With an
automation arm lit and `RECORD` in its recording phase, the hand should take the control over (the way an arrangement
view lets you overwrite automation) and the move should land as new points in the same pass.

The automation editor has its own wall: the lane list under the device lanes is only three rows tall and has no
scroll of its own. It windows around the selected lane, and the only way to change the selected lane is to click a row
already in that window (or add a lane, which selects the new one). A track with more lanes than three can have lanes
that cannot be reached or selected at all. The strip is also always the same 88-px band, so editing a curve is
cramped with no way to give it more room.

Success is: load a song, arm automation on a device, press `RECORD`, drag a dial the song is driving, and the drag
follows the hand and records new points in `OVERDUB` or replaces the lane in `REPLACE`; outside recording the dial still
refuses the hand and returns to the lane. In the timeline, every lane of the selected device (or the `RACK` row) can
be scrolled to and selected from the list, and a `MAX` key raises the automation strip over the device lanes for a
tall curve editor and a longer list, with a second press restoring the normal layout.

## Goals

- **Automation takeover while recording.** While `record.phase == Recording` and the control's owner is armed for the
  target the pass captures, an automated control accepts the hand:
  - a device target (`Knob`, `Volume`, `Pan`, `Mute`, `Swing`, sends, EQ, effects) accepts when
    `record.arms_for(device).auto` and either `record.targets.song` or `record.targets.clip` is lit;
  - a rack target (`Master`, rack EQ/effects) accepts when `record.rack_auto` and `record.targets.song` is lit;
  - `Armed` and `Idle` phases do not take over, and neither does a recording pass whose target is not lit or whose arm
    is off. Outside takeover the existing rule stands: an automated control paints the driven value and refuses the
    hand.
  - The control follows the hand for the duration of the touch: the first drag/scroll/double-click frame writes the
    manual base and publishes it, the face reads the hand meanwhile, and a release clears the touch so the face
    returns to the lane (`TOUCH`) or stays at the written value (`LATCH`). The recorder's existing sampling turns
    those base moves into lane/clip points; `OVERDUB` keeps existing points and `REPLACE` clears the lane on its first
    touch in the pass, as it already does for a previously unautomated control.
  - Apply this through one shared helper to every automatable face control the UI currently shows and refuses:
    the six tone-dial panels (`row_knobs`, `sampler_panel`, `fm_panel`, `texzy_panel`, `replayer_panel`,
    `chopper_panel`), `VOLUME`, and `SHUFFLE`. MIDI controller moves already write the base atomics and keep
    working; their recording is verified rather than changed.
  - Applies to both song lanes and clip envelopes (a clip envelope driving the face during `Pattern` playback is
    taken over the same way when `CLIP` is lit and the track's automation arm is on).
- **Scrollable lane list.** The left-hand list in both the automation strip and the clip-envelope strip scrolls with
  the wheel over the list, accumulating small deltas like the timeline bar window. The visible window is
  `lane_scroll..lane_scroll + visible_rows`, clamped to the list length; the selected lane is kept inside it when the
  selection changes by click, add, delete, or an undo. A slim scrollbar thumb is painted on the list's right edge
  when there are more lanes than rows so the window is visible. Row clicks still select the absolute lane index;
  `ON`/`OFF` and `X` still act on it; the wheel over the list never scrolls the bar window.
- **Maximise the automation strip.** Both the automation strip and the clip-envelope strip get a `MAX` toggle key in
  the panel header beside `DEL PT` and `CURVE`. While lit (maximised), the panel grows upward to cover the device
  lanes: its top is the top of `lanes_rect`, its bottom stays above the `RACK` row, the curve strip gets the full
  height and the lane list shows every row that fits (more than three). The ruler, timeline header, `RACK` row and
  clip band stay painted, and device lanes/clip blocks behind the panel are not drawn or clickable while it is
  maximised. A second press restores the 88-px strip and the device lanes. The toggle lives in the panel view state
  (not a `Request`), resets when the annotation editor closes, and has no MIDI-learn target or shortcut.
- **Guide and pinned facts.** `30-song-and-timeline.md` and `20-reference.md` describe the scrolling list, `MAX`, and
  takeover-on-record; the guide explicitly separates `KEY LOCK`/`AUTO LOCK` (performance routing chains) from the
  lane note/automation record arms so the two controls cannot be confused. `check.sh` pins the new facts and drops
  the unqualified "a dial the song is driving refuses the hand" claim.
- **Tests** for the takeover predicate, the face takeover on an already-automated dial, recording points over an
  existing lane in both modes, clip-envelope takeover, lane-list scrolling and selection, `MAX` geometry and
  hit-testing, and header/list fit at 0.65x/1x/1.6x.

## Non-goals

- No new automation targets, no change to `AutomationTarget`, `AutomationLane`, `ClipEnvelope`, arrangement or
  `SAVE_VERSION`, and no change to the audio path: the recorder samples the same base atomics and publishes through
  the same `publish_song`/`publish_clip_envelopes` paths.
- No MIDI pickup/pickup-mode change, no new learn target, no new keyboard shortcut, no new template binding.
- No multi-lane overlaid curve view, no resizable splitter, no vertical-lane drag handle, and no full-screen
  automation face: `MAX` is a toggle inside the timeline face.
- No change to the clip-envelope list's rows, labels, or `ENV` picker beyond the shared scrolling and `MAX` layout.
- No automatic switching of `LEARN` or record arm when a lock is clicked; the locks keep their routing meaning and
  the guide explains the distinction.
- No screenshot retake without asking the player first.

## Constraints

- No `_` arm on any catalogue enum; the takeover rule is one function over `Controls` and `AutomationTarget`, and the
  face hand state has one owner (`PanelState::automation_touch`), not a per-panel copy.
- No allocation or lock on the audio path; everything here is UI-thread state plus the existing recorder sampling.
- Existing geometry invariants stay: the eight device lane slots keep their equal height when the strip is not
  maximised, and the automation strip never hides the track list in its unmaximised form. All keys, labels and rows
  fit inside their rects at 0.65x, 1x and 1.6x.
- Gates after every code task: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` (and `./docs/guide/check.sh` when the
  guide moves). Kill any app/Xvfb started during verification by exact PID; `pgrep -x takka-acid` prints nothing
  before reporting complete.

## Approaches

### Takeover

1. **Allow the hand whenever the song is playing and an arm is lit (rejected).** This removes the refusal in `Armed`
   and for unarmed targets, so a stray drag while merely armed would move the base and show a value the lane
   immediately overwrites on the next frame. It also has no notion of the control currently being held, so untouched
   automated controls would either jump to the stale manual base or keep the lane value while the hand drags.
2. **Per-target touch state with a shared hand helper (chosen).** `automation::can_take_over(controls, target)` is
   the one predicate; `PanelState::automation_touch` stores the one target the hand holds (one pointer, so one
   target); `ui::face::hand_begin`/`hand_finish` decide the shown value, whether the widget edits the base, and when
   to set/clear the touch. Every panel calls the same helper. The refusal outside recording is unchanged and the
   phase 70 live test stays meaningful.
3. **Route takeover through the recorder (rejected).** Making `Recorder` own UI touching would couple the UI to the
   audio-side sampler and split control display across two modules; the record controls already live on
   `PanelState`, so the predicate belongs beside `Controls`.

### Lane list

1. **A one-lane selector with prev/next keys (rejected as the default).** It reaches every lane and saves space, but
   hides the list the player already uses to toggle and delete lanes, and adds clicks; the existing rows are the
   natural target selector once they can scroll.
2. **Wheel-scrollable row list with a scrollbar thumb, selection kept visible (chosen).** Reuses the existing row
   geometry and interactions, works for song lanes and clip envelopes through the same code path, and keeps the
   list visible beside the curve. A short list scrolls by wheel and shows the scrollbar only when the rows overflow.
3. **A permanently taller default strip (rejected).** Raising the fixed 88-px panel shrinks all eight device lanes
   all the time, which is what the `MAX` toggle is for when the player wants the room.

### Maximise

1. **Separate full-screen automation face (rejected).** More context switches and a new face to maintain; the
   player wants to zoom the strip while keeping the timeline context.
2. **`MAX` toggle inside the timeline face that covers the device lanes (chosen).** One boolean in `View`, one key
   in the panel header, same geometry functions with a `max` parameter. The ruler, header, `RACK` row and band stay,
   and the strip's full height is used by the curve and list. Suppressing the covered lane/clip interactions avoids
   invisible hit targets behind the panel.

## Decided parts

- **Takeover predicate:** `automation::can_take_over(&Controls, AutomationTarget) -> bool`:
  - `controls.phase == Phase::Recording`; otherwise `false`.
  - `target.device()` is `Some(device)`: `controls.arms_for(device).auto && (controls.targets.song || controls.targets.clip)`.
  - `target.device()` is `None` and the target is a rack target (`Master`, `RackEqBand`, `RackEqOn`,
    `RackEffectKnob`, `RackEffectSwitch`, `RackEffectOn`): `controls.rack_auto && controls.targets.song`.
  - `AutomationTarget::Unknown` and any non-automatable target: `false` (written out in a full `match`).
- **Shown value lookup:** `ShownAutomation::value_for(target) -> Option<f32>` is a full `match` mirroring
  `apply_device_routing`/`apply_strip_routing`/`apply_rack_routing`: `Knob` -> `device.knob(knob)`, `Volume`/`Pan`/
  `Mute`/`SendsPre`/`EqOn`/effect fields -> `strip`, `Swing` -> `device.swing`, `Master`/rack EQ/rack effects ->
  `rack`; `Unknown` and out-of-range slots -> `None`. This is the one display mapping so no panel can disagree with
  the audio path.
- **Touch state:** `PanelState::automation_touch: Option<AutomationTarget>` (default `None`). `face::hand_begin`
  returns the shown value, whether it is automated, and whether it is editable:
  - not automated -> value = base, editable = `!learning`;
  - automated and `can_take_over` and `automation_touch == Some(target)` -> value = base, automated = true, editable =
    `!learning`;
  - automated otherwise -> value = override, automated = true, editable = false.
  If `can_take_over` is false and `automation_touch == Some(target)`, `hand_begin` clears the touch.
- **Hand finish:** `face::hand_finish(state, target, hand, response, moved) -> Option<f32>` returns `Some(moved)`
  when the base should be written and published (always for a non-automated editable control, and for an automated
  control that is being taken over), sets `automation_touch = Some(target)` when a takeover control moves, and
  clears `automation_touch` when the response is no longer held (`response.drag_stopped()` or the primary pointer is
  up; wheel and double-click takeovers clear on the next frame). Callers publish and mark dirty as they do today.
  In the hover readout, use the current hand value while taken over; the `(automated)` suffix and accent ring stay
  when the control is automated.
- **Scrolling:** `View` gains `lane_scroll: usize`, `env_scroll: usize`, `lane_scroll_accum: f32`,
  `env_scroll_accum: f32`. The wheel over `auto_list_rect` changes only the active strip's scroll (song automation
  when `env_view` is false, clip envelopes when true), accumulating pixels into rows against the 20*s row stride;
  the start index clamps to `lanes.len().saturating_sub(visible_rows)`. The selected lane is forced into view after
  a click/add/delete/undo (`selected_lane` changes) rather than being used as the window origin, so scrolling away
  from the selection is allowed and clicking any visible row selects its absolute index. A 3*s scrollbar thumb is
  painted inside the list's right edge when `lanes.len() > visible_rows`. The wheel over the list does not move
  `view.scroll_bar`.
- **Maximise geometry:** `View::auto_max: bool` (default false). Geometry helpers that measure the automation strip
  take a `max: bool` (`auto_panel_rect`, `tracks_rect`, `auto_visible_rows`, `auto_list_rect`, row/cell helpers that
  derive from the panel, and `auto_strip_rect`): when `max` is true and the panel is open, `auto_panel_rect` spans
  `lanes_rect` top to bottom, `tracks_rect` has the lanes' top with zero height (device lanes and clip blocks are
  skipped in both painting and interaction), and `auto_visible_rows` is
  `floor((lanes.height() - AUTO_LIST_HEAD_H * s) / (AUTO_ROW_STRIDE * s))` (about 15 rows at 1x design size).
  `MAX` sits in the panel header inside the existing header row, left of `DEL PT` with the same gap as the other
  keys, labelled `MAX` and lit while maximised; it is in both the song automation and clip-envelope headers, wired
  through `tips::Control::TimelineAutoMax`. `auto_max` resets to false when the automation/clip-envelope editor is
  no longer open.
- **Guide wording:** the recording paragraph says a driven dial takes the hand only while a recording pass is
  capturing it, and outside recording still refuses and returns to the lane; the automation paragraph names the
  wheel-scrolled lane list and `MAX`; a short sentence distinguishes `KEY LOCK`/`AUTO LOCK` (routing chains on the
  strip) from the timeline lane's note/automation record arms.
