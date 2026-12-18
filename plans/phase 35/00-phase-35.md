# Phase 35 — hands-on record, arm and bar transport

Phase 35 is the short round after phase 34's song timeline: make recording from a controller feel
like Ableton without leaving the hardware, turn the timeline lane arm keys into pictorial controls,
and wire the deck's long-placeholder BACK/FWD keys to bar stepping.

Implements the design [`docs/superpowers/specs/2026-12-18-record-arm-icons-and-bar-transport-design.md`](../../docs/superpowers/specs/2026-12-18-record-arm-icons-and-bar-transport-design.md).

- [`01-record-arm-icons-and-bar-transport`](01-record-arm-icons-and-bar-transport.md) — **the round
  in flight.** Performance targets and requests for record/arm/bar step, learnable icons on the
  timeline and deck, keyboard shortcuts, corrected MIDI templates, and guide/gate updates.

- [`02-pattern-performance-capture`](02-pattern-performance-capture.md) — **the current follow-up.**
  Ableton-style pattern performance capture: no track arm needed for a `SONG` pass and the active
  pattern of every unmuted device becomes a linked clip from the record-start bar, switching and
  honouring mute/unmute during the pass.

- [`03-timeline-delete-key`](03-timeline-delete-key.md) — **the current follow-up.** Make the Delete key
  delete the selected timeline clip (or automation point), as the bottom `DELETE` button already does.

**State:** 01 implemented and merged; 02 and 03 implemented on the follow-up branch.
