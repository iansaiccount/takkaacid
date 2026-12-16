# Phase 27 — FM saved ALGO and algorithm curation

A short follow-up to the FM machine. Loading a saved session must keep the saved `ALGO` override instead of resetting it
to the voice's stored algorithm. The player's algorithm worksheet for curating the 32 factory voices lives beside this
note; any blank answer keeps the voice's current stored algorithm.

- [`01-saved-fm-algo`](01-saved-fm-algo.md) — fix the save/load override and pin it with tests.
- [`02-fm-algorithm-worksheet`](02-fm-algorithm-worksheet.md) — the fill-in sheet for choosing each factory voice's best
  displayed algorithm (1–32).
- [`03-roll-note-preview`](03-roll-note-preview.md) — preview a note by holding its pitch label in the roll gutter.
- [`04-midi-default-port`](04-midi-default-port.md) — skip ALSA's virtual `Midi Through` when choosing the default input.
- [`05-digital-algo-zone`](05-digital-algo-zone.md) — read `ALGO` and `ZONE` as digital selectors with up/down keys.
- [`06-tone-row-alignment`](06-tone-row-alignment.md) — align the compact tone dials and the second LFO/performance columns.

**Deferred until after phase 28:** the algorithm worksheet in
[`02-fm-algorithm-worksheet`](02-fm-algorithm-worksheet.md) is still being completed by the player. Applying its chosen
`ALGO` values to the 32 `TakkaAcid` voices is deliberately left until after phase 28 (FM patch banks); the stored
algorithms of those voices stay unchanged in the meantime.
