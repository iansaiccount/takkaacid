# Phase 64 — CORGY, a Korg M1-style PCM workstation voice

Phase 64 adds the eleventh device kind, **CORGY**, inspired by the 1988 Korg M1
AI synthesis workstation. It is a new PCM-multisound engine (two oscillators,
single/double programs, 16/8 voices, non-resonant VDF, 6-stage VDF/VDA envelopes,
pitch EG, pitch/VDF MG LFOs) with the curated shared-shape face, a self-authored
`TakkaCorgy` 32-program starter bank, a hybrid CC0 + self-authored multisample
bank, and the shared `IMPORT SYSEX` seam for player-supplied M1 program dumps.

The player's rulings: `CORGY` neutral branding; self-authored `TakkaCorgy` plus
clearly licensed CC0 samples (existing repo CC0 recordings) with CREDITS; single/
double programs with the full AI voice path and M1 program SysEx import (no
combis, drum mode, sequencer or internal effects DSP); MIDI learn for
CORGY-specific controls deferred (no new targets or template rows).

The full design is in
[`docs/superpowers/specs/2026-12-29-corgy-design.md`](../../docs/superpowers/specs/2026-12-29-corgy-design.md).
A downloaded `/home/ian/Downloads/1491.syx` was checked and is a Korg M1 All
Data Dump containing Korg factory preload data; it is not bundled or committed,
though the import seam can read player-supplied all-data dumps.

Take [`01-corgy.md`](01-corgy.md) next.
