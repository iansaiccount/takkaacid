# 35.05 — Timeline scroll

## What is wrong today

The timeline face's wheel handler asks a whole-area `Sense::hover()` interaction whether it is
hovered, but the lane, clip, ruler and control widgets registered later cover that response, so
the pointer over the lanes does not count as hovering the face. It also reads only
`smooth_scroll_delta.y` (horizontal wheel/trackpad deltas are ignored) and rounds each frame's
pixel delta to whole bars, so small smooth deltas round to zero. The timeline therefore appears
not to scroll vertically (wheel) or horizontally (trackpad/horizontal wheel).

## Design

- Read the pointer position directly from `ui.input` and require it inside the timeline face and
  no card open, rather than relying on a hover response under child widgets.
- Combine vertical and horizontal smooth scroll pixels and accumulate them in
  `View::scroll_accum`; move `scroll_bar` by whole fixed-width bars using rounded accumulated
  steps, clamp at zero, and reset the remainder at the floor. Both a vertical wheel and a
  horizontal wheel/trackpad scroll the bar window.
- Keep fixed bar width and all existing timeline interactions unchanged. `timeline::mirror` must not snap
  `scroll_bar` back to `selected_bar` on every frame, or the wheel's scroll is immediately undone.

## Tests

- `tests/timeline_live.rs`: wheel over a lane/clip scrolls `scroll_bar`; a horizontal wheel scrolls
  it; sub-half-bar deltas accumulate across frames instead of rounding away; scrolling back clamps
  at bar zero; an open card does not scroll the timeline.

## Tasks

1. Fix timeline wheel hover/axis/accumulation handling; add the live regression test; update guide
   page 30 and `check.sh`; run gates and commit.

## Progress

- [x] Task 1: timeline scroll — done. `timeline::draw` now checks `input.pointer.hover_pos()` inside the
  timeline area (and no open card), combines `smooth_scroll_delta.x + .y`, and accumulates pixels in
  `View::scroll_accum` before stepping `scroll_bar`, resetting the remainder at bar zero. Test:
  `timeline_wheel_scrolls_bars_on_both_axes_and_accumulates_small_steps` covers vertical wheel over a
  clip, horizontal wheel, small smooth-delta accumulation, the zero clamp and an open card blocking
  scroll. Guide page 30 and `check.sh` pin the both-axes wheel behaviour; full workspace, clippy, fmt
  and guide gates green.
  - Ruling: the timeline's device lanes all fit the face (at most four devices), so the vertical wheel
    pans the fixed-width bar window horizontally, matching the existing guide promise; vertical lane
    list scrolling is not added.
  - Real-app verification found the remaining cause: `timeline::mirror` ran every frame and clamped
    `scroll_bar` back to `selected_bar` whenever the player scrolled past the selected bar, undoing
    the wheel immediately. Removed that clamp (`scroll_bar` is the player's view position), added a
    mirror assertion to the live test, and verified the real debug app under Xvfb scrolls from bars
    1–14 to 10–23 with wheel clicks.

## Non-goals

- No zoom, no bar-width change, no new saved state, no change to automation lane selection.
