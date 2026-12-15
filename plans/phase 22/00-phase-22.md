# Phase 22 — LFO retrigger

Phase 21 left the sampler and PolySampler with two LFOs that run free, never restarting. This phase adds an optional
per-LFO step-count retrigger so an LFO can restart in time with the clock, including when the count is longer than the
pattern and carries over into the next pattern.

- [`01-lfo-retrigger`](01-lfo-retrigger.md) — the design, tests, tasks and `## Progress` ledger.

Next: [phase 23 — LFO destinations](../phase%2023/00-phase-23.md).

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` when the book moves. Each task ends green, its Progress line current, and a commit; the branch
gets a fresh read-only review at the end.
