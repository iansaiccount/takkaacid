# 29.01 — Every machine follows the rack tempo and swing

## What is wrong today

`AudioRenderer::render_mono` snapshots the rack parameters, then calls `push`. `push` calls `apply` for a 303 and
`apply_drums` for drums; its arm for `Sampler`, `PolySampler` and `Fm` does nothing. `service_sampler` and
`service_fm` push the patch, tone, LFOs, zone and algorithm, but never call `set_bpm` or `set_swing`.

Those three machines are built with `Clock::new`, which starts at 130 BPM and swing 0. They therefore ignore the
rack's tempo cell and their own `SHUFFLE` atomic for their whole lifetime. The 303 and drums follow the rack, so a
session at any tempo other than 130 — or with shuffle — has roll notes on the downbeat and then drifts or fails to
swing against the step machines. The MIDI-effect bridge inside a sampler/FM also keeps the stale tempo.

## Design

Push tempo and swing into every machine in `AudioRenderer::push`, before `settle_transport` starts a machine, so a
freshly started roll machine arms its clock at the rack's tempo and swing on its first block. The per-kind match stays
exhaustive: `Sampler` and `PolySampler` call their `set_bpm`/`set_swing`, and `Fm` calls its own. `set_bpm` is also
what updates each machine's MIDI-effect bridge, so timed effects on the roll faces follow the rack too.

## Files and interfaces

- Modify `rust/crates/acid-app/src/audio/renderer.rs`: `AudioRenderer::push` gains the tempo/swing pushes for
  `Machine::Sampler`, `Machine::PolySampler` and `Machine::Fm`.
- Modify `rust/crates/acid-app/tests/renderer.rs`: a rolling-grid regression test covering all five machine kinds at a
  non-default tempo and with swing.

## Tests

- `tests/renderer.rs::every_machine_uses_the_rack_tempo_and_swing`:
  - At 100 BPM with a note/step on step 4, all five kinds (Acid, Drums, Sampler, PolySampler, Fm) sound at sample
    28 800 rather than the 130 BPM launch-clock position. This fails today for Sampler, PolySampler and Fm.
  - With swing 1.0 and an event on step 1, all five kinds sound at the swung step-1 boundary (10 800 samples at
    100 BPM, with the FM block's bounded pending offset accounted for), not the straight 7 200. This fails today for
    the three roll kinds.
- The test builds only public state and drives `AudioRenderer`, so it pins the wiring the app actually uses.
- `tests/renderer.rs::roll_machine_midi_delay_uses_the_rack_tempo`: a quarter-note `MidiDelay` on Sampler, PolySampler
  and Fm echoes at 28,800 samples at 100 BPM, not at the launch clock's 22,154.

## Tasks

1. Write the failing test in `tests/renderer.rs`.
2. Push tempo and swing into `Sampler`, `PolySampler` and `Fm` in `AudioRenderer::push`.
3. Run the workspace gates.

## Non-goals

- No change to `Clock`, `timing`, `Sequencer` or the step machines' existing wiring.
- No change to the FM block size or its pending-buffer latency.

## Progress

- [x] Task 1: `every_machine_uses_the_rack_tempo_and_swing` written and seen failing — Sampler/ PolySampler/ Fm fired before the expected step under the launch clock.
- [x] Task 2: `AudioRenderer::push` now calls `set_bpm`/`set_swing` on `Sampler`, `PolySampler` and `Fm`; the new test passes for all five kinds at 100 BPM and at swing 1.0.
- [x] Task 3: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` green.
- Guide unchanged: this restores the clock behaviour the rack already promised; no face or wording moved.
- Review (fresh subagent): no P0/P1. Fixed all three P2 notes — the test iterates `DeviceKind::ALL` and uses
  `Grid::Sixteenth.steps_per_bar()` instead of hand lists/magic 16, and the MIDI-delay tempo claim is now pinned for all
  three roll kinds by `roll_machine_midi_delay_uses_the_rack_tempo`. Gates rerun after the fixes.
