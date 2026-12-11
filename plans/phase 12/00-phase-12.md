# Phase 12 — the picker

Phase 11 gave the console a fixed set of effects: every strip has a reverb and a delay, the rack has one of each, and the three
columns of the band are the effects themselves. This phase makes an effect a **slot** — two per strip, two for the rack — chosen
from a catalogue that is worth choosing from, and adds the four characters the catalogue was missing. It also gives the console a
key: `Tab` swaps the mixer and device views.

- [`01-the-picker`](01-the-picker.md) — **the design.** The player picked **sends** over inserts in conversation on 2026-12-10,
  which is what decides the shape of everything below it.
- [`02-the-picker-plan`](02-the-picker-plan.md) — **the plan**, nine tasks from the slot refactor and the save file through the
  picker and the four new characters to the book. **Start here.** Its `## Progress` is the ledger a later session resumes from.

**Why now.** The player's words: *"an effects dropdown selector for our 2 track and 2 global effects … delay / reverb and perhaps
3 or 4 other effects types … a standard DAW. Distortion and Chorus are 2 obvious ones."* Phase 11 proved that an effect is a module
with `set`/`process`/`is_silent`/`clear`; this phase proves it is a *slot*, which is the thing the wishlist has been holding a
place for since phase 10.

**What phase 12 does not do:** inserts (the player chose sends), more than two slots per strip, the EQ as a slot, per-send
pre/post switches, teaching the console or the picker to a controller, self-oscillation, or anything sequenced. The audio callback
still allocates nothing in the render loop; a kind change allocates once, in `reconcile`, and that exception is named.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit;
the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
