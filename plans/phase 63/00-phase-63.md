# Phase 63 — CEAZY, a CZ-101 style phase-distortion machine

Phase 63 adds the tenth device kind, **CEAZY**, inspired by the Casio CZ-101/CZ-1000 phase-distortion
synth. It is a new engine (two lines, eight waveforms, six eight-step envelopes, phase distortion)
rather than a 303 tone-stage reuse, with the curated shared-shape face, a self-authored `TakkaCeazy`
starter bank including a rave-organ voice, the ten categorised SynthLib banks already downloaded into
`rust/crates/acid-app/ceazy_banks/`, and the shared `IMPORT SYSEX` seam.

The player's rulings: functional phase-distortion compatibility (Option A), curated face, self-authored
starter bank + downloaded banks, and MIDI learn asked once the synth is built (no new learn targets or
template rows this round). The full design and builder-check rulings are in
[`docs/superpowers/specs/2026-12-28-ceazy-design.md`](../../docs/superpowers/specs/2026-12-28-ceazy-design.md).

Take [`01-ceazy.md`](01-ceazy.md) next.
