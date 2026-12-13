# Phase 15 — the sampler

The rack has two machines: a 303 that makes a line, and a drum machine that plays sixteen samples on a bar. Neither plays a *sampled
instrument* — a choir, a string section, a bass guitar — pitched from the keys the way the bass line is pitched. That is what this phase
gives it: a third device kind that is a sampler, with the 303's tone section in front of it, two LFOs it can route, and sixteen patches
somebody can play the moment it is added.

- [`01-the-sampler`](01-the-sampler.md) — **the design.** Read it first: its approach table records the player's calls, and `## The seam
  phase two uses` is why this round's data model is worth more than this round.
- The plan is written after the design is approved, in this directory, in the shape phase 14's plan takes, and its `## Progress` is the
  ledger a later session resumes from.
- [`03-handoff`](03-handoff.md) — where the phase stands now, and the prompt a fresh session starts from.
- [`04-the-sampler-gets-a-performance-row`](04-the-sampler-gets-a-performance-row.md) — **open**: the 303's `OCT -` `OCT +` `CLEAR` `RANDOM`
  `SHUFFLE` `DENSITY` `SCALE` on the sampler too, with two designs and their mockups. The geometry is the player's to pick; nothing is built.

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

## What shipped

The nine tasks of [`02-the-sampler-plan`](02-the-sampler-plan.md), each with its own tests and its rulings in that plan's `## Progress`:
the `Source` seam inside `Voice` (the 303 bit-exact and pinned), a general LFO with four shapes and four destinations, a ten-voice
`SamplerMachine` fed by the 303's `Sequencer`, an eight-slot note set so a device can hold a chord, the third `DeviceKind` with a patch
published through an `ArcSwap` and `Dest::Pan` in the mixer's pan stage, `SAVE_VERSION` 21, the face with its patch heading and LFO row,
and a factory pool of **eight instruments in twenty-nine CC0 recordings** with **sixteen patches** over them.

Two things the design proposed did not survive contact with the recordings, and both are recorded with their costs in the plan's
`## Progress`: Sonic Pi's only choir is a chord with no single fundamental, so `CHOIR AHH`/`CHOIR STAB` ship over VCSL's pipe organ as
`ORGAN PAD`/`ORGAN STAB`; and `KOTO TREM` is the Dan Tranh's own recorded tremolo, because an LFO belongs to the machine and a patch
cannot carry one.

The player's page is [`26-the-sampler`](../../docs/guide/src/26-the-sampler.md) in the book, with three pictures and `check.sh`'s pins on
the words it must keep saying. Phase two — the player's own WAVs — starts from `## The seam phase two uses` in
[`01-the-sampler`](01-the-sampler.md).
