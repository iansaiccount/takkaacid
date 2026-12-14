# Phase 16 — bring your own samples

Phase 15 gave the rack a sampler and sixteen patches that ship with the app. This phase gives it the player's own: a WAV
you choose, imported into a patch, mapped across the keys by the notes its roots declare — with the ranges laid out from
those roots rather than set by hand.

- [`01-bring-your-own-samples`](01-bring-your-own-samples.md) — **the design.** Read it first: its approach tables are the
  player's calls, and `## What the next phase inherits` is what this round deliberately leaves.
- [`02-bring-your-own-samples-plan`](02-bring-your-own-samples-plan.md) — the plan, in the shape phase 15's is, with a
  `## Progress` ledger that a later session resumes from.
- [`03-handoff`](03-handoff.md) — where the phase stands and the prompt a fresh builder session starts from.

**Why now.** Phase 15 built for it on purpose: a sample is a `SampleSource` rather than a name, `SavedSampler.zones`
exists and is written empty, a missing sample is silent and says so, and resolution already happens off the audio path.
Its `## The seam phase two uses` is this round's brief, and its `## Non-goals` names exactly what is now in scope.

**Why it is cheap in the code and expensive on the face.** The app has never loaded a sound the player chose for the
sampler, but it has loaded *kits* the player chose since phase 4: `<data>/kits/<NAME>/` holds a document and its WAVs,
`persist::import_kit` copies a folder in (re-decoding rather than byte-copying), lands a broken kit anyway with the voice
named, and never overwrites. The sampler's patch library is that shape once more, and the `KitError` vocabulary is the
wording a zone's problem already needs. What is genuinely new is the face's small addition, a pitch measurement, and a
loop cut — not a file library.

**What this phase is not.** It is not a zone editor: ranges come from roots, and nothing on the face sets a low key, a
high key or a level. It is not a sample editor: no trim, no normalise, no loop points you can move, no velocity layers,
no slicing. It is not a shared sample pool: a file belongs to the patch whose folder it sits in. And it is not a rename:
a patch is named by the file it came from.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt
--check`, and `./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line
current, and a commit; the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
