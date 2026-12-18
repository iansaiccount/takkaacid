# Phase 34 — Song record, timeline and automation

A saved song is only the rack frozen — devices, banks, patches, no time line — and the deck's `RECORD`
key still says "not wired yet". This phase gives the app Ableton's two record buttons and an
arrangement timeline: **clip record** into a one-bar pattern slot, **song record** onto a timeline of
linked and owned pattern clips across bars, both armable and recordable at once; timeline clip and note
editing for every track; **undo last record** separate from edit undo; and automation in both worlds —
song lanes and clip envelopes.

The design is [`docs/superpowers/specs/2026-12-18-song-record-design.md`](../../docs/superpowers/specs/2026-12-18-song-record-design.md).
Read it before starting any plan.

- [`01-arrangement-and-timeline`](01-arrangement-and-timeline.md) — arrangement document, compile and
  persistence v34; `SongRuntime`; song playback, loop, seek, end; the `SONG` face with lanes, ruler,
  loop markers, playhead and basic clip placement/move/repeat/delete.
- [`02-clip-record-and-undo`](02-clip-record-and-undo.md) — record queue/timing, drum note map, record
  controller (targets, arms, start at the bar line, overdub/replace, zero-event discard, snapshots,
  `UNDO REC` and shortcut), `CLIP` record into the selected bank pattern for every machine, drum live
  monitoring, record undo stack and its manual-edit clearing rule.
- [`03-song-record`](03-song-record.md) — `SONG` target into owned arrangement clips, linked/repeat
  splitting, loop record passes and takes, live pattern-switch capture, both targets armed at once,
  record undo across both targets.
- [`04-timeline-note-editor`](04-timeline-note-editor.md) — split/duplicate/make-unique/capture-as-pattern,
  timeline edit undo, and the per-bar note editor binding each machine's existing editor to the selected
  bar/clip for every `DeviceKind`.
- [`05-song-automation`](05-song-automation.md) — `AutomationTarget` catalogue and evaluator, song lanes
  on tracks and rack lanes, override-on-read playback in renderer and mixer, sampler recording
  (touch/latch), lane editor, record undo for automation, save v35.
- [`06-clip-automation`](06-clip-automation.md) — one-bar clip envelopes beside patterns and owned clips,
  recording/editing/playback in pattern and song sources, precedence completion, save v36 and bank documents.

**Non-goals for this phase:** off-grid/non-quantised notes, notes spanning a bar line, metronome click or
count-in sound, explicit punch markers, take-lane comping, named markers/scenes/sections, tempo
automation, audio bounce/export, multiple racks/global transport, configurable drum note maps,
automation of categorical controls or drum-voice kit dials, rack documents carrying arrangements.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moves.
