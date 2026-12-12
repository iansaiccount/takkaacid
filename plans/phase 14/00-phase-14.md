# Phase 14 — the compressor and its key

The console has six effects and none of them controls **level**. A room, an echo, a shimmer, a drive, a sweep and a crusher all change
what a sound *is*; none of them makes a bass sit, holds a drum bus together, or lets one track duck another. That is what a compressor
is for, and the player asked for it with a **sidechain**: not only "compress this strip" but "compress this strip against *that* strip",
which is the sound the request is about — a kick that pulls the bass down and lets go.

Phase 13 gave a slot a **routing**: `SEND` beside the channel, or `INSERT` in it. A compressor is the first effect that wants to be an
insert and to listen somewhere else, so this round is where the console learns its first **cross-strip** signal.

- [`01-the-compressor-and-its-key`](01-the-compressor-and-its-key.md) — **the design.** The player's calls, in the conversation that
  produced it (2026-12-12): a compressor with a sidechain "currently just cross strip"; the `SC` key opens **its own card** listing the
  tracks; `SELF` is the same state as `SC` off, and a picked compressor starts there; the effects picker stays **kinds only** (the
  `ROUTING` key stays where phase 13 put it); `THRESH`/`RATIO`/`RELEASE` on the three knobs with `FAST`/`SLOW` and `SC` on the keys.
  **Read it first** — the approach table is the record of those calls and states each cost.
- The plan is written after the design is approved, in this directory, in the shape phase 13's plan takes.
- [`03-the-keys-tap`](03-the-keys-tap.md) and [`04-the-keys-tap-plan`](04-the-keys-tap-plan.md) — **the follow-up round**, asked for by the
  player after playing 02: the key was taken after the source's fader, so pulling that fader down took the duck with it. The same
  compressor, with a tap the **listener** chooses — `PRE` or `POST` in the `SIDECHAIN` card — at `SAVE_VERSION` 20.

**What phase 14 does not do:** the output clip light and the master-volume question (they were asked for in the same breath and are the
next round); a makeup knob, a knee, RMS detection, a lookahead, a filtered key; a stereo key; keying from the master bus; an order swap
for two inserts; teaching `SC` to a controller.

**Why now.** The player asked for it directly, after the inserts round made a slot able to sit in the channel. The mixer already holds
everything the key needs — each strip's post-mute, post-fader, pre-pan signal is computed every block and thrown away — so the cost is
a tap and a buffer, not a re-architecture.

**A thing that is already true, and is not this round:** two **inserted** slots already chain in the band's column order (slot 1, then
slot 2), because the mixer's insert pass walks the slots left to right and each one's engine is fed what the one before it left
(`two_inserts_chain_in_column_order`, and `25-the-effects.md`'s "Two inserts are a chain"). A **send** is not part of that chain: it is
tapped after the inserts, so a sent effect hears the chain but does not feed it. Nothing in this round changes that; the design records
it so the question is answered on the page.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit; the
branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
