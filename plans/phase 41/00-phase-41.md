# Phase 41 — one interface for a sound, in one file

Phase 41 turns the two signal families — effects and instruments — from "an enum plus one `match` arm per method per variant"
into a compiler-checked `trait` each, with the enums kept as zero-cost dispatch and the metadata table-driven. A new effect
becomes one struct + one `impl` + one catalogue row.

The design and the decisions that shaped it are [`01-effect-and-instrument-traits.md`](01-effect-and-instrument-traits.md).
Every decision below is the player's, made in conversation, and recorded there: approach 3 (trait + enum + catalogue), one
effect composed internally, the amp sim as the proof, a 6-knob slot over two face pages, a short-FIR cab (no FFT dependency),
compile-time only, and four rounds with measured optimization last.

Rounds, in order:

1. **`trait Effect` — pure.** The plan is [`02-effect-trait.md`](02-effect-trait.md). No behaviour change; the existing suite
   is the proof; `SAVE_VERSION` does not move.
2. **The amp sim — the proof.** `Cab` + `Amp { drive, tone, cab }`, short FIR + biquad cab, the slot stores six values
   (a `SAVE_VERSION` bump), the two-page face. Its own plan follows when round 1 lands.
3. **`trait Instrument` — pure.** The same recipe on the `Machine` enum; the trait holds the common core, the divergent bits
   stay explicit matches. Its own plan follows.
4. **Measured optimization.** Profile first, fix what is hot, record before/after.

Deferred (not this phase): `trait MidiEffect` for the note-path effects, and full IR convolution for the cab.

Take round 1's plan next.
