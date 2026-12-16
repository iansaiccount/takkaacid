# Phase 32 — Piano-roll step chords and note length

The roll's `STEP` entry currently places every incoming MIDI note immediately and walks the selection after each one, so a
held chord becomes one note per step. The computer keyboard writes each key press at the same step but walks on every key
release, so a chord can walk several steps. Every newly entered note is length one. This phase collects the notes of one
held chord, waits for the last release, writes the whole chord into the current step once with one undo and one walk, and
adds a `LEN` selector for the length in grid cells that step-entered notes receive.

- [`01-roll-step-chords`](01-roll-step-chords.md) — design, interfaces, tests and `## Progress`.

**Non-goal for this phase:** changing the mono 303/sampler step entry, changing mouse click/`enter` note creation (they
stay length one; drag the right edge to resize), or changing playback of overlapping notes (already supported).

**Gate.** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` when the book moves.
