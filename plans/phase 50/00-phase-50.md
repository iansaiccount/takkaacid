# Phase 50 — the RE-PLAYER and roll notes past the bar

One round, one branch, one PR: a monophonic single-sample `RE-PLAYER` device that plays long files whole, and piano-roll
notes whose lengths can pass the bar and suppress their own next start while held.

- [`01-re-player.md`](01-re-player.md) — the design and task list: core long-note playback and roll editing, the uncapped
  sample path and sounds store, the `RE-PLAYER` engine and app face, MIDI learn targets, save version 46, guide pages,
  pins, tests and screenshot.
- [`02-import-normalise-and-lock-chains.md`](02-import-normalise-and-lock-chains.md) — the same round's second plan: a
  `STD`/`MAX` normalise choice on the three sample-device import doors, and shift-clickable keyboard and automation lock
  chains.
- [`03-editor-normalise-and-sample-folders.md`](03-editor-normalise-and-sample-folders.md) — the same round's third plan:
  raw deduplicated imports, editors reopening on load, explicit in-place normalise actions in the sampler/RE-PLAYER
  editors, and one folder per RE-PLAYER sample.
