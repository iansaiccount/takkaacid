# Phase 30 — Drum banks keep the session tempo

Loading a demo drum bank into a drum machine currently changes the rack's global tempo to the demo's authored tempo,
which retunes every other machine beside it. A bank is patterns for one machine; loading one should leave the session's
tempo alone and let the grooves play at whatever tempo the session already has.

- [`01-drum-bank-keeps-tempo`](01-drum-bank-keeps-tempo.md) — design, tests, docs, tasks and `## Progress`.

**Non-goal for this phase:** changing what loading a full demo song does on the 303/sampler/roll faces. A demo row there
is a whole song and still brings its tempo.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh`.
