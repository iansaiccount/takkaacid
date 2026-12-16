# Phase 25 — DX7-style FM machine (phase 1)

The rack has four machines (acid, drums, mono sampler, poly sampler) and no frequency-modulation synthesizer. This phase
adds a fifth: a DX7-voice-compatible six-operator FM machine based on the sampler's pitched voice path, with the existing
piano roll, mixer, tone strip and two rack LFOs. `ZONE` becomes `ALGO`; the factory bank is 32 original voices (no FM1 or
Yamaha patch data), and players can import their own DX7 `.syx` banks.

- [`01-dx7-fm-machine`](01-dx7-fm-machine.md) — the design summary, tests, 12-task list and `## Progress` ledger.
- [`03-fm-level-and-paging`](03-fm-level-and-paging.md) — follow-up: FM loudness staging and patch-card paging.
- [`05-panic-button`](05-panic-button.md) — follow-up: compact transport deck and panic key.
- The full design document is
  [`docs/superpowers/specs/2026-12-16-dx7-fm-machine-design.md`](../../docs/superpowers/specs/2026-12-16-dx7-fm-machine-design.md).

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moves. Each task ends green, its `## Progress` line current,
and a commit; the branch gets a fresh read-only review at the end.
