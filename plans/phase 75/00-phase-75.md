# Phase 75 — Song key and FORCE KEY

Phase 75 adds one song-wide key (`OFF` or one of 24 Major/Minor keys) selected left of the
BPM, and a per-device `KEY` toggle in the `RANDOM` box. While `KEY` is on, random generation and
played notes follow the song key, the scale selector is replaced by a `FORCE NOW` key, and the
piano roll highlights in-key rows. The save format moves to version 60 with the additive song-key
byte and per-device `force_key` flag.

The approved design is in
[`docs/superpowers/specs/2027-01-01-song-key-and-force-key-design.md`](../../docs/superpowers/specs/2027-01-01-song-key-and-force-key-design.md).

Take [`01-song-key-and-force-key.md`](01-song-key-and-force-key.md) next.
