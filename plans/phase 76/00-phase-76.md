# Phase 76 — Sampler root DETECT

Phase 76 adds a `DETECT` key to the sampler edit card's `ROOT` row. It re-measures the selected zone's root from its
current playback region using the same estimator the import uses, sets the root in the draft, and leaves the root
unchanged with a notice when no pitch is found.

The approved design is in
[`docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md`](../../docs/superpowers/specs/2027-01-01-sampler-root-detect-design.md).

Take [`01-sampler-root-detect.md`](01-sampler-root-detect.md) next; its follow-up map rule and persistent warning are in
[`02-root-key-in-zone.md`](02-root-key-in-zone.md).
