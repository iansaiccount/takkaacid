# Vocoder — design brief (pre-plan handoff)

The next round's idea, captured before it earns a numbered plan. This is a brief, not a design: it records
what the player has already decided and what the design session must resolve.

## What it is

A vocoder: cross-synthesis. A **carrier** (a synth, usually playing chords) is split by a bank of N band-pass
filters; the **modulator** (usually a voice) is split by the same bank; each band's level is driven by the
modulator's envelope in that band. The result is the modulator "speaking" through the carrier's timbre.

In takka-acid it is an **insert effect** — a new `EffectKind` in `rust/crates/acid-core/src/effects/`, on a
device's effects slot, like `delay`/`reverb`/`phaser`/`compressor`. The **carrier is the device it is inserted
on** (the player plays chords on it). The **modulator is a per-slot source**.

## Scope — three stages, in this order (player's decision: all three)

1. **Sample modulator.** The modulator is a loaded sample (a voice/beat). Reuses the sampler's sample loading.
   The "easy" first cut.
2. **Device-sidechain modulator.** The modulator is another device's output, routed through the compressor's
   key/sidechain seam (phase 14) — a per-band version of the compressor's key input.
3. **Self modulator.** The modulator is the device's own output. Cheap once (2) exists.

## Decisions already made

- Insert effect, not a standalone device; the carrier is the inserted device.
- Three modulator sources, built in the order above.
- Stage 2 reuses the compressor's key/sidechain routing; stage 1 reuses the sampler's sample loading.

## What the design session must resolve (brainstorm, then bring the player options + a recommendation)

- **Band count** (roughly 8–20; more bands = clearer speech, more CPU — a decision, not a guess).
- **The face** — every control is a player question (AGENTS.md): a `MODULATOR` source selector (sample / device /
  self), a mix knob, a bands/shift control, and how they fit the effect's existing band shape (three knobs + keys).
- **Sample trigger/loop** — one-shot, loop, transport-synced, or a held-preview; where the sample is chosen.
- **Carrier vs vocoded level** — dry/wet and per-band level so the carrier is not swallowed.
- **Where the sidechain source is chosen** — the compressor's sidechain-card pattern.
- **One `EffectKind::Vocoder` with a source parameter, or three kinds** — one kind with a source is the lean.

## Conventions that bind (AGENTS.md)

- One catalogue per kind of control; no `_` arm on a catalogue enum; one mapping per question.
- Save-file contract: any effect/slot change is a `SAVE_VERSION` bump, pinned in `tests/persist.rs`.
- No allocation and no lock on the audio render path (`tests/no_alloc.rs`).
- A new face control is a player question before any code.
- Test behaviour through the panel (`tests/*_live.rs`), not private helpers.

## Files to read first

- `rust/crates/acid-core/src/effects/` — one existing effect (e.g. `phaser.rs`, `compressor.rs`) for the insert shape.
- The compressor's key/sidechain (in `compressor.rs` + its sidechain card in `ui/`) for stage 2's routing seam.
- `rust/crates/acid-core/src/sampler.rs` for stage 1's sample loading.
- `AGENTS.md` (gates + conventions) and `plans/phase 43/04-tx81z.md` (the plan shape to match).
