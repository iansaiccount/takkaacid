# 30.01 — Loading a demos drum bank keeps the existing tempo

## What is wrong today

`demo::load_drum_bank` (called by `main` when a `DEMO` row is clicked on a drum machine) writes the bank into the
device, sets that device's shuffle to the demo's, and then calls `rack.set_tempo_bpm(demo.state.bpm)`. The rack's tempo
is one cell shared by every machine, so loading grooves into one drum machine also retunes any 303/sampler/FM beside
it. A saved `BANK` file already carries no tempo and never changes the rack clock.

## Design

Remove the `rack.set_tempo_bpm` call from `demo::load_drum_bank`. Keep the demo's shuffle on the drum device itself,
because shuffle is per-device and is part of the groove's feel; the selected machine still gets the bank's patterns
and shuffle. Update the function's doc, the drum-bank test, and the guide/README wording that currently says loading a
drum bank retunes the rack and arrives at the demo's tempo.

## Files and interfaces

- Modify `rust/crates/acid-app/src/demo.rs`: `load_drum_bank` no longer calls `rack.set_tempo_bpm`.
- Modify `rust/crates/acid-app/tests/drum_banks.rs`: set a non-demo session tempo before loading and assert it survives,
  while the bank, current pattern and device shuffle still arrive.
- Modify `docs/guide/src/12-songs-and-demos.md`, `docs/guide/src/22-the-drum-machine.md`, and `README.md`: loading a
  drum bank uses the session's existing tempo; only its shuffle travels with the drum machine.
- No save-file format change: the session's tempo is already saved.

## Tests

- `tests/drum_banks.rs::a_demo_arrives_on_a_drum_machine_as_patterns_a_shuffle_and_keeps_the_tempo`:
  - Start with the rack at an existing tempo (e.g. 118 BPM), load the Funk demo bank, and assert the rack tempo is still
    118 rather than the demo's tempo.
  - The whole bank, current pattern and the demo's shuffle still land on the drum device; the kit, knobs and session
    name stay as they were.

## Tasks

1. Change the test expectation first and confirm it fails.
2. Remove the global tempo write from `demo::load_drum_bank`; update its doc comment.
3. Update the guide/README wording and add the guide check if useful.
4. Run the workspace gates and guide check.

## Non-goals

- No change to demo song loading on pitched/roll machines (still a whole song with its tempo).
- No change to `demo_render` or the demo definitions' authored tempos.
- No change to saved `BankDocument` format or `load_bank_now`.

## Progress

- [x] Task 1: regression test updated and seen failing (expected tempo 118, `load_drum_bank` wrote Funk's 104).
- [x] Task 2: `demo::load_drum_bank` no longer calls `rack.set_tempo_bpm`; it still loads the bank and sets the device's shuffle.
- [x] Task 3: guide pages 12 and 22, README, and `check.sh` pins updated; `./docs/guide/check.sh` passes.
- [x] Task 4: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `./docs/guide/check.sh` green.
- Decision: the demo's shuffle still rides along on the selected drum device (it is the device's own, not global); only the rack's shared tempo is left alone. If the player wanted shuffle untouched too, that is one line in `load_drum_bank`.
- Review (fresh subagent): P1 fixed — the `main.rs` drum-demo comment no longer claims a tempo arrives. P2 test tightenings applied — assert the whole bank beyond `A` is cleared, every tone knob survives, and an invalid demo index leaves shuffle and pattern index unchanged. Guide-pin note accepted as existing convention (the `gone` guards protect the old wording). Gates and guide check rerun after fixes.
