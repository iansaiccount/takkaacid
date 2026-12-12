# Phase 15 — the sampler

The rack has two machines: a 303 that makes a line, and a drum machine that plays sixteen samples on a bar. Neither plays a *sampled
instrument* — a choir, a string section, a bass guitar — pitched from the keys the way the bass line is pitched. That is what this phase
gives it: a third device kind that is a sampler, with the 303's tone section in front of it, two LFOs it can route, and sixteen patches
somebody can play the moment it is added.

- [`01-the-sampler`](01-the-sampler.md) — **the design.** Read it first: its approach table records the player's calls, and `## The seam
  phase two uses` is why this round's data model is worth more than this round.
- The plan is written after the design is approved, in this directory, in the shape phase 14's plan takes, and its `## Progress` is the
  ledger a later session resumes from.

**The player's calls, in the conversation that produced it (2026-12-12):** the 303's envelope, cutoff and resonance shape the sample;
"some LFOs with routing"; keyboard mapping of **multiple** samples; **a patch box first** — the sixteen patches ship with the app and are
the first journey — with **bring-your-own-samples designed for now and built next phase**, so nothing here may paint that into a corner.

**What phase 15 does not do:** load a WAV the player chooses (next phase, and the design names the seam), edit or trim a sample, set loop
points from the face, velocity layers, slicing, time-stretch, per-voice sends, or teaching the sampler's tone knobs to a controller. A
sample the player brings in is phase two's; a sample's *identity* is phase one's, and that is the whole reason this document exists.

**Why now.** The player asked for it after the compressor round, and the engine is already most of the way there: `acid-core` has a
16-voice sample player with a per-voice ADSR and multimode filter (`drums.rs`), `wav::decode` resamples to the engine's rate off the audio
path, and factory sounds are `include_bytes!` so a bundled patch costs no file handling. What is missing is the keyboard, polyphony and
the LFOs.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit; the
branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
