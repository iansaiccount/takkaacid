# Phase 47 — eight devices

The rack holds **eight machines** instead of four, and the faces grow to hold them: a two-row strip of eight always-visible
slot cells (`EMPTY SLOT` for unfilled positions), the drum face giving up its caption row to pay for the extra height, and a
compact nine-column mixer (eight 100 px strips plus a 100 px master).

One round, one PR. The design and the plan are [`01-eight-devices.md`](01-eight-devices.md).

## Holes and templates — the next phase

The player's ruling: the shipped MIDI templates stay on the first four devices for this round, and the **next phase** starts
with a holes audit after this one ships, then extends templates where they fall short. Nothing in this round edits
`midi/templates.rs`.

The headroom/latency question (a release-mode benchmark of 8 devices, a buffer/latency setting, and whether to trim the
delay-line pool) is also parked for a later round; this phase makes no audio-path change beyond the pool count the existing
`MAX_DEVICES` formula produces.

Take [`01-eight-devices.md`](01-eight-devices.md) next.
