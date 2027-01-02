# Phase 78 — Automation recording and the lane editor

Phase 78 fixes recording over automation that a loaded song already drives (the dial refused the hand and snapped
back even during an armed recording pass) and makes the timeline automation/clip-envelope editor usable: the lane
list scrolls to every lane with a scrollbar thumb, and a `MAX` key raises the strip over the device lanes for a tall
curve editor. The guide explains the takeover and separates `KEY LOCK`/`AUTO LOCK` from the lane record arms.

The approved design is in
[`docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`](../../docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md).

Take [`01-automation-recording-and-lanes.md`](01-automation-recording-and-lanes.md) next; its follow-up —
whole-lane/device-chip and top-strip selection plus the `TRACK` owner cycle — is in
[`02-track-selection-and-switching.md`](02-track-selection-and-switching.md).

A second follow-up — turning the strip's round lamp into a per-device external MIDI activity lamp — is in
[`03-midi-activity-lamp.md`](03-midi-activity-lamp.md).

A third follow-up — gating mapped-controller activity lamp marking by the `AUTO LOCK` chain and retaking
`img/running.png` with the player's approval — is in
[`04-midi-lamp-auto-lock-and-running-picture.md`](04-midi-lamp-auto-lock-and-running-picture.md).
