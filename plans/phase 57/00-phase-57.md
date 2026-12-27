# Phase 57 — Post-PR #103/#104 follow-ups: vocoder store cleanup and core test harness

This is a narrow cleanup round with no new feature. It closes two small follow-ups left from the PR #103/#104
notes and corrects one stale wishlist entry:

- [`01-vocoder-sweep-test-harness.md`](01-vocoder-sweep-test-harness.md) — sweep orphaned files from the
  `<data>/vocoder` sample store on a successful save, finish deduplicating the remaining `acid-core` test audio
  helpers into `tests/common/mod.rs`, document the save-time cleanup, and remove the stale "compressor with makeup
  gain" wishlist entry (plus the vocoder-sweep entry this phase earns).

The CHOPPER/Signalsmith signal path is untouched, as is the save-file format/version (`SAVE_VERSION` stays `50`).
There is no UI or face change, so no screenshots are retaken. The design is the plan; there is no separate design
doc.
