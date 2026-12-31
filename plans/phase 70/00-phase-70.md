# Phase 70 — Timeline mode tidy-up

Phase 70 tidies the timeline view and the automation it shows:

- `STOP` once stops in place; a second `STOP` rewinds the song to the loop start (`loop_in`) when `LOOP` is on, else bar
  zero. `PLAY` resumes from the kept position. Mid-playback up to Ableton's Arrangement transport.
- Selecting a timeline lane or clip selects that device on the panel, so the face belongs to the track you clicked.
- The device face's tone dials, `VOLUME` and `SHUFFLE` show the value the song's automation is driving (with an accent
  ring on tone dials) while the manual base stays untouched; unautomated dials keep turning by hand. The automation
  catalogue stops offering the shared-tone targets to device kinds that have no tone stage.
- The timeline gets a `FOLLOW` key (`Ctrl+F`) that pages the bar window with the playhead.
- The `BAR` readout shows bar/total and elapsed/total song time.
- The loop markers become visible `IN`/`OUT`-sized draggable handles and the playhead crosses the automation and
  clip-envelope strips.

The approved design is in
[`docs/superpowers/specs/2026-12-31-timeline-tidy-up-design.md`](../../docs/superpowers/specs/2026-12-31-timeline-tidy-up-design.md).

Take [`01-timeline-tidy-up.md`](01-timeline-tidy-up.md) next.
