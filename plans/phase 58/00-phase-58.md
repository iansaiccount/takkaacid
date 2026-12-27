# Phase 58 — The CHOPPER's `HI-Q` and `LIVE` stretch quality

One round, one branch (`phase-58-chopper-stretch-quality`), one PR: give the CHOPPER's `STRETCH` mode two quality
options — `HI-Q` (the existing Signalsmith Stretch pre-rendering prepared on the UI thread) and `LIVE` (the phase-56
WSOLA engine running per voice in the audio callback) — with a new `QUALITY` face key beside the `SPEED`/`STRETCH` mode
key, a save-version bump, and the guide explaining the differences. `STRETCH` off stays tape-style `SPEED`; the quality
choice is not MIDI-learnable.

The player's ruling: add this to the CHOPPER for now; a later phase may extend the quality choice to all the pitched
sample players. The follow-up is recorded in `plans/future/wishlist.md` and in the design's "Follow-up (not this round)".

- [`01-chopper-stretch-quality.md`](01-chopper-stretch-quality.md) — the core `LIVE` path in `ChopperMachine`, the
  state/save v51 and renderer/pump wiring, the face `QUALITY` key and tips, the guide/pins/screenshots, and the branch
  review.
- The binding design is `docs/superpowers/specs/2026-12-27-chopper-stretch-quality-design.md`.

The player checks `LIVE` and `HI-Q` by ear once the key is live; the guide is part of the round and
`./docs/guide/check.sh` must pass before the PR.
