# Phase 17 — compressed imports

Phase 16 gave the sampler a way to bring a WAV in. This phase lets the file be an **MP3** or a **FLAC** as well, and the round
is small for one reason: the format is **input only**. `patch_library::land_one` decodes the chosen file, measures it, shapes
it and writes a **WAV** into the patch's folder — so the zones, the audio path, the document and the save file never see a
compressed file and nothing downstream changes.

- [`01-compressed-imports`](01-compressed-imports.md) — **the design.** The player's call on formats, the four approaches
  (where the sniff lives, which codec features, what a long file does, where the fold and the resample live), and the one
  sentence in the book that has to move.
- [`02-compressed-imports-plan`](02-compressed-imports-plan.md) — the plan, with a `## Progress` ledger a later session
  resumes from.

**Why now.** It is the smallest round in `plans/future/` and it removes the one place the sampler says no to a file the
player actually has: a page 26 import that refuses `track.mp3` is the first thing a player will hit, and the wishlist put it
above the trim editor for exactly that reason.

**Why it does not touch what ships.** `wav::decode` stays the decoder for the drum kits and the sampler pool — the 29 measured
roots are pinned against the samples *it* produces, and phase 16 measured them. The compressed path is a second entry beside
it, used by the patch import and the patch load only, and a WAV goes through the old code exactly as it does today.

**What this phase is not.** It is not a playback change: nothing streams, nothing decodes on the audio path, and a patch
folder still holds only WAVs. It is not a format *hub*: OGG/Vorbis and M4A/AAC are left out on purpose (the design's
`## The player's call` says why). It is not a lossless-output promise: the import writes a WAV, which is lossless *from what
the decoder gave it*, and no round here claims an MP3 becomes a better recording.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
and `./docs/guide/check.sh`. A task ends with the gates green, its `## Progress` line current, and a commit; the branch is
reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
