# Phase 11 — the effects

Phase 10 (the track mixer) merged on `main` at `03467ae`. The console gave the rack a bus, four strips, two reverbs, pan, a
limiter and a saved mix. Phase 11 is the round the player asked for next: **more effects**, so the console becomes something
a record is mixed on rather than one machine with a reverb in front of it.

- [`01-the-effects`](01-the-effects.md) — **the design, approved 2026-12-10.** A three-column effects band — `REVERB` |
  `DELAY` | `EQ`, each with the track row over the global row — a **3-band console EQ** inserted in every strip and on the
  master, and a **dub delay** per strip and one global, both sends like the reverbs. `SAVE_VERSION` 16.
- The plan: `02-the-effects-plan.md`, written after this design is approved (`superpowers:writing-plans`).
- **The round after it**, from the player mixing on the finished console: [`03-the-send-tap`](03-the-send-tap.md) — the
  strip's one `PRE`/`POST` pair governs all four sends, `PRE` is before the fader and **after** the mute, and the previous
  review's deferred items are made provable. It supersedes the design's "the delay sends are always post-fader" and its
  "`PRE` governs the reverb send alone", both marked where they are written.

**Why now.** The player's words: *"I would like us to build more effects in future."* This round is the first proof that an
effect is a slot rather than a one-off: the reverb was the plumbing, this round adds two more through it, and the picker that
chooses which two a track runs is recorded, with what it would cost, for the round after.

**What phase 11 does not do:** choosing effects per track (the wishlist entry this round records), per-voice drum sends,
teaching the console to a controller, solo, automation, sidechain or any LFO modulation. The audio callback still allocates
nothing, locks nothing and scans nothing; `tests/no_alloc.rs` grows to run with both new effects live.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
and `./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a
commit; the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
