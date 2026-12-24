# Phase 46 — the input locks

Phase 46 adds two per-device routing locks so live playing and controller automation can sit on two different machines: a
**`KEY LOCK`** (keyboard icon) that pins notes from the MIDI controller and the computer keyboard to one device, and an
**`AUTO LOCK`** (automation icon) that pins the performance map's `FOCUSED` device-scoped mappings to one device. Both
appear as small icon keys beside `S`/`M` in the strip, as `KEY LOCK`/`AUTO LOCK` keys under `SOLO`/`MUTE` in each mixer
strip, and are learnable through `LEARN`.

One round, one PR. The design and the plan are [`01-input-locks.md`](01-input-locks.md).

Take round 1's plan next.
