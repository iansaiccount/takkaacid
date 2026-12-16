# Phase 26 — chord progressions, knob values and octave readout

A short phase of three panel improvements: `RANDOM` on the roll machines (PolySampler and FM) should produce playable chord
progressions instead of scattered length-one notes; every knob's tooltip should show its current value; and the octave
keys should have the same non-clickable value well between them that the transpose pair has.

- [`01-chords-values-octave`](01-chords-values-octave.md) — design, tests, tasks and `## Progress`.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moves.
