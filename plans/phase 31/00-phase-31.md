# Phase 31 — Performance MIDI learn and shipped templates

The current MIDI learn map is a per-device list of eleven CCs (`Waveform`…`Accent`, `Volume`, `Tempo`, `Pattern`, `Swing`).
It cannot teach a button, an effect, a mixer strip or a selection, and it has no notion of a focused machine or effect. This
phase makes the rack's performance surface one rack-level map, teaches every control a live player reaches for (including
CCs and note/button inputs), and lets shipped controller templates fill that map.

- [`01-performance-map`](01-performance-map.md) — the rack-level map, focus, learn, persistence and map UI.
- [`02-shipped-templates`](02-shipped-templates.md) — the template catalogue, applying a template, first shipped controllers
  and the player-facing documentation.

**Non-goal for this phase:** per-voice drum kit editing, sampler/FM patch editing, pattern editing gestures (`GRID`, `CLEAR`,
`RANDOM`, `COPY`/`PASTE`) and cards. The performance map covers playing, selecting, mixing, effects and transport.

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh`.
