# 35.03 — Timeline Delete key

## What is wrong today

`dispatch::handle` resolves the Delete key into the timeline's `Request::Delete` when a clip is
selected, but `is_panel_key` never claims `Key::Delete` for the timeline face. `main`'s
`take_presses` therefore leaves the key event in egui's buffer and `handle` is never called, so
clicking a clip and pressing Delete does nothing. (The bottom `DELETE` button works.)

## Design

- `dispatch::is_panel_key` gains a timeline-aware internal form: with `timeline` true, `Key::Delete`
  is claimed by the panel; without it, the existing face rules (including the roll's Delete) apply
  unchanged. `take_presses` gains a timeline-aware entry point used by `main::drain_keys` with
  `panel.timeline`; the old wrapper keeps the timeline-off behaviour for existing callers/tests.
- The existing `handle` Delete branch already deletes the selected placement (or automation/clip
  point), so no delete logic moves.

## Tests

- `tests/timeline_live.rs`: clicking a clip, taking a Delete key event through the timeline-aware
  `take_presses`, handling it, and applying the request deletes the clip; the event is consumed.
- Existing `poly_sampler_live` claim tests and `keys.rs` take_presses tests stay unchanged and green.

## Tasks

1. Add the timeline parameter to the dispatch press filter and wire `main::drain_keys`; add the
   live regression test; run full gates and commit.

## Non-goals

- No change to the bottom `DELETE` button, clip selection, or roll Delete behaviour.
- No new key bindings beyond making the existing Delete timeline branch reachable.

## Progress

- [x] Task 1: timeline Delete key — done. Added timeline-aware press filtering (`take_presses_at` used by `main::drain_keys` with `panel.timeline`; `is_panel_key_at` claims Delete only when the timeline is open), leaving roll/face Delete claims unchanged. Tests: `delete_key_removes_the_selected_clip_from_the_timeline`, existing `poly_sampler_live` roll claim and `keys` tests; full gates green.
- Branch review finding fixed: the guide omitted the new key. Added it to `15-keyboard`, `20-reference` and `30-song-and-timeline`, pinned `the `Delete` key` in `check.sh`.
