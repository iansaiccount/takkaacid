# Phase 21 — the piano roll and the PolySampler

The sampler's sound engine already plays ten voices for the keyboard, but its pattern player is monophonic and a step
has no length: every note is one grid cell and the next step releases it. This phase adds a second sampler kind,
`POLYSAMPLER`, with a **piano roll** for chords and overlapping notes and a per-note whole-cell length; keeps `SAMPLER`
as the working monophonic machine; and splits the sampler engine so the sound, patch, LFOs and controls are one base
shared by both kinds while pattern playback is separate.

- [`01-the-piano-roll`](01-the-piano-roll.md) — **the design.** The shared `SamplerMachine` base and the two playback
  layers, the `Note` table and `Step.length` on the shared `Pattern`, the fourth device kind, the `ROLL` face mode and
  its gestures, the mono sampler's sideways-drag length, persistence and the tests.
- [`02-the-piano-roll-plan`](02-the-piano-roll-plan.md) — the implementation plan, with a `## Progress` ledger a later
  session resumes from.
- [`03-roll-undo`](03-roll-undo.md) — Ctrl+Z for the current roll session, cleared when the roll closes.

**Why now.** The sampler's ten voices and ten patches are a polyphonic instrument played by one note at a time in a
pattern; a player writing a pad, a chord or a bass-and-melody line needs several notes in the bar and needs a note to
last longer than a cell. The synth's pattern model already carries fields for more than one machine, so a fixed note
table beside the steps extends the one shared pattern and bank format rather than growing a second one.

**The shape of the round, in one paragraph.** `acid-core` gains `Note`, `MAX_NOTES`, `Step.length`, `Pattern.notes`
and the note helpers (one conversion from steps, transpose/grid/held rules). `Performer::step` hands a player the
sounding step index and the pattern. `SamplerMachine` becomes the voice/patch/LFO/tone base with token ownership
between keyboard and sequence notes; `MonoPlayer` (with note-length countdown and slide-first ordering) drives
`Sampler`, and `PolyPlayer` drives the new `PolySampler`. `DeviceKind` gains `POLYSAMPLER`, with the sampler face,
patch box, edit card, mixer strip and `SavedSampler` half; the renderer gets `Machine::PolySampler` and one
`SamplerSurface` wiring path; `SAVE_VERSION` becomes 24 and clipboard version 3. The face gets a lit `ROLL` key on a
PolySampler that swaps the five middle bands for a 24-row, whole-bar piano roll (click to add, drag to move, right
edge to resize, double-click to delete, Shift+click accent, wheel to scroll, playhead on the sounding step) and a
read-only mini preview in the step band when the roll is closed. The mono sampler's step row gains a sideways-drag
length with a tail strip; `STEP` entry on a PolySampler writes notes only while `ROLL` is open.

**What this phase is not.** It is not fractional/sub-step note lengths, micro-timing, velocity editing or polyphonic
slide; not a second clock or a second pattern bank/save format; not a change to the 303 or drum machine; not patch/zone/
trim/import changes; not `ROLL` on the other three kinds; not a note-to-step conversion on paste; not the wishlist's
solo, clip light or compressor makeup gain.

**Gate.** Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`, and `./docs/guide/check.sh` when the book moves. A task ends with the gates green, its
`## Progress` line current, and a commit; the branch is reviewed at the pull request by a subagent that wrote none of
it (`AGENTS.md`).
