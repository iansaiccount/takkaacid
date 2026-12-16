# Phase 24 — MIDI effects

The track slots hold audio effects today: a slot's kind chooses one of seven engines that process the machine's sound after
it has played. The instrument has no way to change the notes a track plays before its voices see them. This phase adds
three MIDI effects — a MIDI delay, a chord generator and an arpeggiator — to the track slots, so a written line or a
held chord can be delayed, harmonised or arpeggiated without leaving the box.

- [`01-midi-effects`](01-midi-effects.md) — the design summary, tests, task list and `## Progress` ledger.
- The full design document is
  [`docs/superpowers/specs/2026-12-15-midi-effects-design.md`](../../docs/superpowers/specs/2026-12-15-midi-effects-design.md).

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moves. Each task ends green, its `## Progress` line current,
and a commit; the branch gets a fresh read-only review at the end.
