# Phase 10 — the track mixer

Phase 9 (the maintainability pause) closed on `main` at `91e6fed`. Phase 10 is the round the player asked for next: the rack
learns to mix.

- [`01-the-track-mixer`](01-the-track-mixer.md) — **the design, approved 2026-12-09.** A `MIX` face with four channel strips and a
  master, the fader being each machine's own `VOLUME`, two sends per strip, a Freeverb per track and one global, a stereo bus with a
  linked limiter, meters, and `SAVE_VERSION` 15. The master fader the wishlist had been holding leaves it; per-voice drum sends and
  teaching the mixer to a controller are recorded as the rounds after this one.
- [`02-the-track-mixer-plan`](02-the-track-mixer-plan.md) — **the plan to take next.** Eleven tasks, bottom up: the fader gain
  moves into the mixer, the limiter learns a linked pair, the bus goes stereo with pan and a fold-down, the meters are published,
  the reverb is built, then wired per strip and globally, then the face, then the sends, then the save file, then the book.

**What phase 10 does not do:** per-voice drum sends (the next round), teaching the mixer to a controller, a second effect, solo,
automation, or the arrangement. Nothing about the audio callback's rules moves: it still allocates nothing, locks nothing and scans
nothing, and `tests/no_alloc.rs` is still the gate.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit; the
branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
