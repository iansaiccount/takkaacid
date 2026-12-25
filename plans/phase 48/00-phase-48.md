# Phase 48 — the robot voice

Phase 48 adds `ROBOT`, a one-pick 70s robot-voice preset built on the existing 16-band vocoder. One round, one
branch, one PR.

- [`01-robot-voice.md`](01-robot-voice.md) — the design and task list: a thin `acid-core` `Robot` adapter over
  `Vocoder`, the appended `EffectKind::Robot` catalogue entry, the simplified face (`SOURCE`/`MIX`/`SHIFT` and
  `MOD`), tooltip setup hints, and a guide page with step-by-step instructions.
