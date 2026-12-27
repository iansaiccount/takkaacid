# Phase 55 — CHOPPER pitch-preserving `STRETCH`

One round, one branch (`add-timestretch`), one PR: add a MIDI-learnable `STRETCH` toggle to the CHOPPER so `SPEED`'s
`HALF`/`NORM`/`DOUBLE` detents can change a slice's duration while preserving its pitch, using Signalsmith Stretch
(MIT) prepared on the UI thread. The pitched sample players (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`) are deferred to the
wishlist and keep their current tape-style pitch tracking.

- [`01-chopper-stretch.md`](01-chopper-stretch.md) — library pin, engine playback, the `STRETCH` control/state/save
  contract, the UI-thread rendition preparation and renderer wiring, plus the guide and screenshot.
- The binding design is `docs/superpowers/specs/2026-12-27-chopper-stretch-design.md`.

The player checks the sound by ear once the toggle is live; the guide is part of the round and `./docs/guide/check.sh`
must pass before the PR.
