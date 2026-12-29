# Phase 65 — UX tidy-up: bottom action row, scale picker and the drum face

Phase 65 is one UX tidy-up round: the two old bottom rows (`switches` + `transport`) shrink to one 32 px bottom action
row, `COPY`/`PASTE` move into the `PATTERN` box, `CLEAR`/`REVERSE`/`SHUFFLE` rearrange there, the `RANDOM` box's
scale becomes an arrow picker with ten appended scales, and the drum face gains the three performance boxes
(`DEVICE` with a kit picker and `TR`, `PATTERN` with `GRID`/`SHUFFLE`/`CLEAR`/`REVERSE`/`COPY`/`PASTE`, `RANDOM` with
`REPEAT RANDOM`/`BARS`/`NOW`/`DENSITY`/`SWAP`/`RESET`), a filter arrow picker, mapped-voice labels for `SWAP`, drum
hit rolls, learnable `SWAP`/`SWAP RESET`, and a working `STEP` entry via GM drum MIDI notes.

The player's rulings: copy/paste duplicated into `PATTERN`; old rows replaced by the seven-key bottom action row with
irrelevant keys greyed (`ROLL` on ACID/SAMPLER/DRUMS); scale is a picker with ten useful appended scales; drums drop
`OCT` and `SCALE`, move `SHUFFLE` to `PATTERN`, gain a kit picker and filter picker, and use a per-device voice
permutation `SWAP` mode with `RESET` (labels change, mapping is runtime-only, `DENSITY` greyed while `SWAP` is lit);
`SWAP`/`SWAP RESET` learnable with templates unchanged; `STEP` on drums writes a GM drum note into the selected step
and walks on release; the drum step sequencer revisit is in `plans/future/wishlist.md`.

The full design and builder-check rulings are in
[`docs/superpowers/specs/2026-12-29-ux-tidy-up-design.md`](../../docs/superpowers/specs/2026-12-29-ux-tidy-up-design.md).

Take [`01-ux-tidy-up.md`](01-ux-tidy-up.md) next; its follow-up is
[`02-spare-key-style.md`](02-spare-key-style.md), [`03-display-font-and-drum-filter.md`](03-display-font-and-drum-filter.md)
and [`04-well-font-and-colours.md`](04-well-font-and-colours.md), then [`05-mixer-layout.md`](05-mixer-layout.md) and
[`06-mixer-send-knobs.md`](06-mixer-send-knobs.md), then [`07-mute-solo-clicks.md`](07-mute-solo-clicks.md) and
[`08-boxes-bottom-and-roll-visible.md`](08-boxes-bottom-and-roll-visible.md).
