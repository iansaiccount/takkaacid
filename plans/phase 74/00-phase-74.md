# Phase 74 — The Mutator effect

Phase 74 adds the `MUTATOR` effect kind — a clone of the Behringer Mutator (itself a clone of the
Mutronics Mutator): a stereo pair of 24 dB/oct resonant low-pass filters with an envelope follower
and a 4-waveform LFO, with a VCA. Its nine controls span three pages of three knobs, which widens
effect slots from six to nine positions and adds a slot `mode` byte for the LFO destination; the
save format moves to version 59 with a tolerant six-knob load.

The approved design is in
[`docs/superpowers/specs/2026-12-31-mutator-effect-design.md`](../../docs/superpowers/specs/2026-12-31-mutator-effect-design.md).

Take [`01-mutator-effect.md`](01-mutator-effect.md) next.
