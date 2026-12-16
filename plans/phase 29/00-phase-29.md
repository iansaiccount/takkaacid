# Phase 29 — Roll instruments follow the rack clock

The sampler, poly sampler and FM machines own the same `Sequencer` as the 303 and drums, but the audio renderer only
pushed the rack's tempo and swing into the 303 and drums. The roll machines stayed on the clock's launch defaults
(130 BPM, no swing), so a session at another tempo or with shuffle turned on drifted immediately from the step
machines even when every note was on the downbeat.

- [`01-roll-tempo-swing`](01-roll-tempo-swing.md) — the fix, its tests and `## Progress`.

**Non-goal for this phase:** changing the shared clock, the swing arithmetic, or the tempo/swing of a machine that
already follows the rack.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
