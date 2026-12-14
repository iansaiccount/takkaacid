# Phase 18 — the trim

Phase 16 decided a zone's region **for** the player, once, at import: `patch_library::shape` trims the attack, cuts a loop at
a zero crossing, blends the seam, fades the tail, peak-normalises, and writes the result as the file. The player asked for the
thing every sampler has instead — "in a future phase I will have to be able to pick the start, length and loop sections like
any other sampler." This is that phase.

- [`01-the-trim`](01-the-trim.md) — **the design.** The region in the core, the seam moving from the import to playback, the
  document's one new optional field, the trim card and its one wave, and the seven tests phase 16 wrote that move.
- [`02-the-trim-plan`](02-the-trim-plan.md) — the plan, with a `## Progress` ledger a later session resumes from.

**Why now.** The wishlist put it second only because it is large, and it is the one request the player has made twice: phase
16 made three decisions on their behalf and said so in its non-goals ("no trim, no loop points you can move"). Every round
since has narrowed the gap — the map is derived, the root is measured, the card knows which patches are the player's — and
what is left is the region and the card that edits it.

**The shape of the round, in one paragraph.** A zone stops meaning "a whole file" and starts meaning "a region of a file,
with an optional loop inside it". The file on disk becomes the whole recording rather than the shaped remains of one, the
import records the region it used to bake, and the voice honours it — including the 10 ms seam blend, which moves from the
import to playback because a seam a player can move has no author at import time. The v1 document needs no migration: a zone
with no region is the whole file, and a looped one loops the whole file, which is exactly what a phase-16 folder already
contains.

**What this phase is not.** It is not a slicing engine, a velocity-layer editor, or a sample *processor*: no normalise, no
reverse, no time-stretch, no destructively-written edit. It is not factory-patch editing — a factory zone is compiled-in code
with no document to write to, and giving a player an editable copy of one is a `SAVE AS MY PATCH` round that does not exist
yet. And it is not a picture: the waveform is drawn as egui shapes, never a screenshot.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
and `./docs/guide/check.sh` when the book moves. A task ends with the gates green, its `## Progress` line current, and a
commit; the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
