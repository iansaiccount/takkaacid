# Phase 33 — Complete performance MIDI learn, mapping card, sticky learn and Shift shortcuts

Phase 31 put one rack-level performance map behind `LEARN`, but that map only reaches the acid face and a
handful of global controls. Sampler, FM and drum controls are not teachable, the mixer's strips and
effect band lack highlights and bind the wrong scope, the device card's `PORTS`/`CHANNEL` filters do
not govern controllers, and `LEARN` is one-shot. There is also no way to inspect or edit every existing
binding, and occasional pattern-editing buttons have no keyboard shortcut.

- [`01-complete-performance-learn`](01-complete-performance-learn.md) — the complete target catalogue,
  device-filter routing, sticky learn, mapping browser card, Shift shortcut catalogue and reveal,
  persistence migration, tests, files and numbered tasks.
- [`02-multi-controller-templates`](02-multi-controller-templates.md) — multiple controller layers,
  mapping re-learn in place, persistence v32 and controller setup guide.
- [`03-mapping-sections-and-source`](03-mapping-sections-and-source.md) — mapping browser sections
  dropdown, controller source column, source retention and persistence v33.
- [`04-learn-mapped-outline`](04-learn-mapped-outline.md) — learn-mode mapped-control outline colour and
  hover details of the mapped controller(s).

**Non-goals for this phase:** manual numeric/text binding edits, fixed-voice drum targets, DAW host
transport, patch/kit/effect-kind browser mapping, pattern-cell/piano-roll editing through MIDI learn,
and changing ordinary MIDI note routing.

**Gate.** `cargo fmt --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
and `./docs/guide/check.sh` when the book moves.
