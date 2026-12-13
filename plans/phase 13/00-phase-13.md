# Phase 13 — the inserts

Phase 12 made an effect a **slot**, chosen from six, but a slot is always a **send**: fed by a send knob, returned 100 % wet at the
master, never touching the dry. That is right for rooms and echoes and wrong for dirt — a sent `DRIVE` sits *under* the dry however
high the send. This phase gives a slot a **routing**: `SEND` as today, or `INSERT`, which puts it in the channel after the strip's EQ
and before its mute. In `INSERT` the send knob becomes that slot's wet/dry mix, so the face gains no control.

- [`01-inserts-and-the-mix`](01-inserts-and-the-mix.md) — **the design.** The player asked for "the round for send/insert routing"
  on 2026-12-11, picked **the mono fold** over a stereo strip, and accepted **the send knob re-read as the mix**. Read it first: the
  approach table is the record of that decision, and its costs are stated there.
- [`02-inserts-and-the-mix-plan`](02-inserts-and-the-mix-plan.md) — **the plan**, five tasks from the routing catalogue and the file at
  `SAVE_VERSION` 18, through the mixer's channel path and a flip that neither clicks nor ghosts, to the card, the heading and the book.
  **Start here.** Its `## Progress` is the ledger a later session resumes from.

**Why now.** The player's own report, straight after the picker landed: with `PRE`, a slot on `DRIVE` and the send at maximum, the dry
is still the loudest thing in the mix — because a send is parallel. The measurement agreed (the dry is at unity and the return is added
on top), and the fix is not a bug fix: it is the routing the picker's design named as this round's — *"the round that gives a slot a
routing switch is where inserts belong"*.

**What phase 13 does not do:** a stereo strip (the insert's return is folded to mono, and the player has since dropped the stereo strip), inserts
on the rack's two slots (they have no channel), a mix knob separate from the send, per-drum-voice inserts, teaching routing to a
controller, or anything sequenced.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit; the
branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
