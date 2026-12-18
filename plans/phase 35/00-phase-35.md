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

- [`04-save-prompt-and-crash-recovery`](04-save-prompt-and-crash-recovery.md) — **the current follow-up.**
  Keep `AUTOSAVE` off by default; with it off, stop automatic state/song writes, ask before quitting with
  unsaved changes, and offer a separate crash-recovery snapshot on the next launch.

- [`05-timeline-scroll.md`](05-timeline-scroll.md) — **the current follow-up.** Make the timeline
  view respond to vertical and horizontal wheel/trackpad scrolling over the lanes and clips.

- [`06-ableton-song-recording.md`](06-ableton-song-recording.md) — **the current follow-up.**
  Ableton-style recording: patterns keep playing while you record, the timeline takes over
  seamlessly, and only manual changes overwrite recorded material.

- [`07-cancel-quit-save.md`](07-cancel-quit-save.md) — **the current follow-up.** Give the quit save
  dialog a Cancel button that returns to the song.
- [`08-midi-routing-defaults.md`](08-midi-routing-defaults.md) — **the current follow-up.** Every
  machine hears every open input by default, the selected machine accepts learned/template mappings
  without its port filter, and unselected machines keep their explicit `PORTS`/`CHANNEL` filter.

**State:** 01 implemented and merged; 02, 03, 04 and 05 implemented on the follow-up branch;
06, 07 and 08 implemented on `phase-35-ableton-song-record`.
