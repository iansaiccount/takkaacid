# Phase 56 — Pitch-preserving `STRETCH` for the pitched sample players

One round, one branch (`sample-player-stretch`), one PR: add a MIDI-learnable `STRETCH` toggle to `SAMPLER`,
`POLYSAMPLER` and `RE-PLAYER`, so that with `STRETCH` off playback stays as it is (tape-style pitch tracking), and with
`STRETCH` on **keyboard pitch follows the keyboard while duration follows the session tempo** (relative to the
`130` BPM launch tempo, so a 1/16th sample stays a 1/16th at any tempo). The live engine is a pure-Rust, per-voice
WSOLA/granular stretcher behind a drop-in `LiveStretch` seam; the other algorithm options stay recorded for a future
`LIVE-Q`/`HI-Q` split, and replacing the CHOPPER's signal path is the following phase.

- [`01-pitched-sample-stretch.md`](01-pitched-sample-stretch.md) — the `LiveStretch` seam and WSOLA engine, `Voice` and
- [`01-pitched-sample-stretch.md`](01-pitched-sample-stretch.md) — the `LiveStretch` seam and WSOLA engine, `Voice` and
  sample-player wiring, state/save v50/learn/face, renderer and audio-path tests, the book, fact list, screenshots and
  branch review.
- [`02-stretch-cleanup.md`](02-stretch-cleanup.md) — the PR #103 deferred-minor cleanup branch (`stretch-cleanup`):
  `control_id` Option, shared audio-test helpers, `SampleWindow` loop mapping, WSOLA template decimation and exact
  fade tests.
- The binding design is `docs/superpowers/specs/2026-12-27-pitched-sample-stretch-design.md`.

The player checks the sound by ear once the toggle is live; the guide is part of the round and `./docs/guide/check.sh`
must pass before the PR. The CHOPPER is not changed this phase.
