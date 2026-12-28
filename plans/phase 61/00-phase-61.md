# Phase 61 — Random roll modes, per-device RANDOM settings and save-format cleanup

One branch (`phase-61-random-modes-and-save-cleanup`), one PR, two separate plans/tasks:

- [`01-random-mono-poly-and-per-device-random.md`](01-random-mono-poly-and-per-device-random.md) — per-device
  `DENSITY`/`SCALE`/mode, the `MONO`/`POLY` selector in the `RANDOM` box on the five chord-generating devices,
  the single-note lead-line randomiser, chord density up to grid size, device/mode tooltips, guide/pins/screenshots
  and the branch review.
- [`02-save-format-cleanup.md`](02-save-format-cleanup.md) — the separate save-format cleanup task: remove the
  historical `SAVE_VERSION` migration/legacy-compatibility machinery from `persist.rs`, keep one current format with
  serde defaults, and ensure old song files still load without crashing.
- [`03-random-box-learnability.md`](03-random-box-learnability.md) — add MIDI-learnable targets for every `RANDOM`
  box control (`REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE`, `POLY`/`MONO`; save v55).

Order: plan 01 Tasks 1–3 → plan 02 Task 1 (done) → plan 03 Task 1 → plan 01 Tasks 4–5. The binding design is
`docs/superpowers/specs/2026-12-29-random-roll-modes-and-save-cleanup-design.md`.

`./docs/guide/check.sh` must pass and affected screenshots retaken after the player checks the new face control
before the PR.
