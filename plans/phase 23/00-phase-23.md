# Phase 23 — LFO destinations

Phase 22 gave each sampler LFO a detent step retrigger and put the row in its final order (`SHAPE`, `DEST`, `RATE`, `DEPTH`,
`RETRIG`). The `DEST` key still reaches only four places: `PITCH`, `CUTOFF`, `AMP` and `PAN`. This phase opens the rest of the
voice to modulation — `RESONANCE`, `ENV MOD` and `DECAY` — and lets LFO 1 modulate the rate of LFO 2, so two LFOs can finally
cross-modulate one another.

- [`01-lfo-destinations`](01-lfo-destinations.md) — the design, tests, tasks and `## Progress` ledger.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` when the book moves. Each task ends green, its Progress line current, and a commit; the branch gets
a fresh read-only review at the end.
