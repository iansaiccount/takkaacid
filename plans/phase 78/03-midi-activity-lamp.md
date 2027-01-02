# MIDI activity lamp Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Repurpose the small round lamp in each top-strip device cell from a rack-wide transport indicator into a
per-device **external MIDI activity lamp**: it lights for about 150 ms whenever that device receives MIDI from an
external source (notes or mapped controllers addressed to it), and is dark otherwise.

**Architecture:** `SharedState` gains a monotonically increasing `midi_activity: AtomicU64` counter with
`mark_midi_input()` / `midi_activity()`; the MIDI thread increments it where a device actually receives a message
(`message::handle` for delivered notes, and a target-scope helper in `performance::apply` for mapped controllers and
button notes). `ui::strip::MidiLamps` turns each device's counter into a timed flash on the UI thread (150 ms hold,
no audio-path work), stored on `PanelState`; `strip::paint` reads each cell's shared state counter and paints the
lamp lit or dim. `StripCell::running` is replaced by this activity-derived lamp; no transport field remains on the
cell.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide.

**Spec:** follow-up to
[`docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`](../../docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md);
this plan records the lamp decisions.

## Global Constraints

- **Activity counter:** `SharedState` gains `midi_activity: AtomicU64` (initially 0), `pub fn mark_midi_input(&self)`
  (`fetch_add(1, Relaxed)`) and `pub fn midi_activity(&self) -> u64` (`load(Relaxed)`). MIDI thread writes only
  atomics; no lock, allocation or I/O on the audio path.
- **What counts (external MIDI addressed to a device):**
  - Notes delivered to a device by `midi::message::handle` (including keyboard-lock chains, the focus device path and
    per-device port/channel routing) mark that device; NoteOn and NoteOff both count.
  - A controller or note consumed by `midi::performance::apply` marks every device its binding's
    `target.device_scope(effect_focus)` resolves to (explicit device, `Focused` fanning across automation locks or
    the selected device; track effect/EQ scopes count, rack/global targets count for no device). This happens for
    matched bindings even when pickup ignores the value; an unmapped CC marks no device and produces no flash. A
    button-bound note marks its scoped device(s).
  - Clock/Start/Stop/Continue do not mark; internal UI edits, automation playback and computer-keyboard notes do not
    mark (they are not external MIDI). Rack-only targets (tempo, master volume, global effects) light no strip cell.
- **Lamp display:** `ui::strip::MIDI_LAMP_HOLD_MS: u64 = 150`. `MidiLamps::lit(number, counter, now)` returns true
  for `now < last_mark + 150 ms`, extending on each new message; a counter that goes backwards (device state
  replaced) resets without lighting; `0` never lights. `StripCell` drops `running`; `strip::paint` paints the lamp
  circle with `p.led_on` when that cell's device is lit and `p.led_off` otherwise (same geometry/radius as today).
  `main` no longer needs a transport value in the cell; `PanelState` holds the per-device lamp tracker and every
  device's shared state is already in `PanelState::states` in cell order.
- **No other change:** no new learn target or shortcut, no save-format change, no audio-path change, no `_` arm on a
  catalogue enum, no font glyph; the square/rounded cell geometry and name/lock keys are unchanged.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; guide task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before reporting
  complete (leave a pre-existing player-owned release instance untouched). One cargo writer at a time.
- **Screenshots:** do not retake any guide picture without the player's approval; record the answer in `## Progress`.
- **Branch:** extend `phase-78-automation-recording-and-lanes` (PR #127); every task commits there and the PR is
  updated.

## Review Focus

- **Per-device, not rack-wide:** playing a note on a keyboard-lock chain lights every locked device and not the
  others; a focused mapping lights the automation-locked devices or the selected device; an explicit `Device(n)`
  mapping lights only `n`; an unmapped CC lights nobody; a rack/global mapping lights nobody; clock does not flash
  anyone; a device with a port/channel filter only lights when it actually hears/delivers the message.
- **Decay and replacement:** a single message lights for 150 ms then clears; a second message during the hold
  extends it; each cell has its own timer; replacing a device's state with a lower counter does not flash; no
  transport playing makes a lamp light.
- **No audio/MIDI-path cost:** the only new work on the MIDI thread is one atomic increment per addressed
  device/message; `strip::paint` does one atomic read and one map update per cell per frame on the UI thread; no
  allocation on the audio path.
- **Field cutover:** no `StripCell::running` references remain; existing device strip tests (selection border, keys,
  names, drag) stay green; lit/dim lamp geometry is preserved and pinned.

---

## Files and Interfaces

- Modify `rust/crates/acid-app/src/state.rs` — `SharedState::midi_activity: AtomicU64`, `mark_midi_input`,
  `midi_activity`; initialise in `SharedState::new`.
- Modify `rust/crates/acid-app/src/midi/message.rs` — mark the device at the start of `handle` for NoteOn/NoteOff
  (every call means the message reached that device); tests that the counter increments for note on/off and not for
  CC/clock.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — helper marking `target.device_scope(effect_focus)`
  resolved devices via `for_each_device` on each matched binding in `apply`'s ControlChange and NoteOn/NoteOff
  branches; tests in `performance.rs`/`route.rs` for device/focused/locked/rack/unmapped/clock cases and keyboard
  lock chain.
- Modify `rust/crates/acid-app/src/ui/strip.rs` — remove `StripCell::running`, add `MIDI_LAMP_HOLD_MS`, `MidiLamps`
  (`lit(number, counter, now)`), paint the lamp from `state.states[index].midi_activity()` and
  `state.midi_lamps.lit(...)`; keep the same lamp circle geometry/colour pair; unit tests for hold/extension/reset and
  independent devices; update the module/field docs.
- Modify `rust/crates/acid-app/src/ui/mod.rs` — add `PanelState::midi_lamps: strip::MidiLamps` with its default in
  `PanelState::default`.
- Modify `rust/crates/acid-app/src/main.rs` — drop `running:` from `strip_cell` construction (and the helper if its
  only use changes); update main test `StripCell` literals.
- Modify `rust/crates/acid-app/tests/devices_live.rs` — update `panel_of`/lamp test to drive activity via
  `SharedState::mark_midi_input()` (lit) vs no activity (dark) and set `panel.states`, plus keep selection/keys/drag
  tests; rename tests/comments from running to MIDI activity. Mechanically update every other test file's `StripCell`
  literal (remove `running`) so the workspace compiles.
- Modify `docs/guide/src/04-the-face.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/40-glossary.md`,
  `docs/guide/check.sh` — describe the lamp as external MIDI activity with the ~150 ms hold, name what lights it and
  what does not (clock, transport, internal edits); pin the new facts and guard the retired "lamp while it runs"
  wording; picture rows only if retaken with approval.

Interfaces later tasks rely on:

```rust
// acid-app/src/state.rs
impl SharedState {
    pub fn mark_midi_input(&self);
    pub fn midi_activity(&self) -> u64;
}

// acid-app/src/ui/strip.rs
pub const MIDI_LAMP_HOLD_MS: u64 = 150;
#[derive(Clone, Debug, Default)]
pub struct MidiLamps { /* per-device seen counter + lit_until */ }
impl MidiLamps {
    /// Light `number`'s lamp for the hold window when `counter` has advanced past what this tracker saw.
    pub fn lit(&mut self, number: usize, counter: u64, now: std::time::Instant) -> bool;
}
// StripCell loses `running`; no new cell field replaces it.

// acid-app/src/ui/mod.rs
pub struct PanelState {
    // ...
    pub midi_lamps: strip::MidiLamps,
}
```

## What is wrong today

- The lamp is painted from `StripCell::running`, which `main::strip_cell` fills from `device.state.is_playing()`.
  The rack transport is global and `Rack::sync_transport` fans it out to every device, so while the transport plays
  every cell lamp is lit; it carries no per-device or incoming-MIDI information.
- `SharedState` has no way for the MIDI thread to tell the UI that a specific device received a message, and the
  strip painter never looks at a device's shared state.

## The design

- **Atomic counter:** `SharedState::midi_activity: AtomicU64` is incremented by the MIDI thread when a message reaches
  a device: `message::handle` marks for delivered NoteOn/NoteOff, and `performance::apply` marks each device resolved
  from a matched controller/button binding's `target.device_scope(effect_focus)`. Unmapped controllers, clock bytes,
  rack targets and internal UI/automation activity do not increment.
- **UI flash tracker:** `ui::strip::MidiLamps` keeps per device number the last seen counter and a `lit_until`
  `Instant`. `lit(number, counter, now)` lights for `now + 150 ms` whenever the counter advances, clears when the
  deadline passes, and resets silently when the counter goes backwards (fresh state). It lives on `PanelState` so
  the painter can call it each frame without allocating on the audio path; correctness is tested with synthetic
  `Instant`s.
- **Painter:** `strip::paint` gets each cell's shared state from `PanelState::states[index]`, reads its activity
  counter and calls `state.midi_lamps.lit` with one `Instant::now()` per frame; the existing lamp circle paints
  `p.led_on` when lit and `p.led_off` otherwise. `main` stops copying transport into the cell and `StripCell` loses
  `running`.
- **Guide:** page 4, the reference strip paragraph and the glossary describe the lamp as lighting on external MIDI
  data routed to that device (notes or mapped controllers) for about 150 ms, dark otherwise, with clock/transport
  bytes and internal edits not lighting it; the old "lamp while it runs" wording is gone.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `state` unit tests | `midi_activity` starts at 0, each `mark_midi_input` increments, independent per `SharedState` |
| `message` tests | `handle` marks a device on NoteOn and NoteOff; CC/clock unaffected (no counter change) |
| `route`/`performance` tests | Keyboard-lock chain marks every locked device and only them; focus path marks focused; per-device port/channel filter marks only hearing devices; explicit Device(n) mapped CC marks n only; Focused mapped CC with automation locks marks every locked device (else selected); rack/global mapping marks nobody; unmapped CC marks nobody; clock marks nobody; matched button note marks its scoped device |
| `strip` unit tests | `MidiLamps::lit`: lights on counter advance for 150 ms, stays dark at/after deadline, extends on a new counter, independent devices don't share timers, initial 0 dark, backwards counter resets without lighting |
| `devices_live` lamp test | With `panel.states` populated, marking one device's shared state lights that cell's lamp with `led_on` while another device's stays `led_off`; a playing-but-unmarked rack lights none; the lamp circle geometry/position is unchanged |
| All `StripCell` literals | Workspace compiles with `running` gone; existing selection, keys, name and drag tests stay green |
| Guide `./docs/guide/check.sh` | Pages 04/20/40 describe MIDI activity lamp and the ~150 ms hold; old "lamp while it runs" guarded gone; pins green; photo rows only with approval |

## Task list

1. **Activity counter and MIDI-thread marking.** Add `SharedState::midi_activity`/`mark_midi_input`/`midi_activity`
   and init; mark delivered notes in `message::handle` and matched controller/button-note bindings in
   `performance::apply` via `target.device_scope(effect_focus)`; add state/message/route/performance tests for
   per-device marking and exclusions. Run the three cargo gates and commit. **Green commit.**
2. **MIDI activity lamp in the strip.** Add `MIDI_LAMP_HOLD_MS`, `MidiLamps` and its unit tests; add
   `PanelState::midi_lamps`; remove `StripCell::running`; paint the lamp in `strip::paint` from the shared state
   counters and tracker; update `main::strip_cell`/literals across tests and rewrite the `devices_live` lamp test
   for lit/dim via `mark_midi_input`; run the three cargo gates and commit. **Green commit.**
3. **Guide wording and pinned facts.** Update the guide's face page, reference strip paragraph and glossary for the
   MIDI activity lamp and hold, add pins and gone guards in `docs/guide/check.sh`; check pictures and record whether
   any needs a player-approved retake (do not retake without approval); run `./docs/guide/check.sh` and the three
   cargo gates and commit. **Green commit.**
4. **Branch review and PR update.** Dispatch a fresh read-only strong-tier reviewer over the new commit range on
   `phase-78-automation-recording-and-lanes`, apply findings, update `## Progress`, re-run gates, push the branch
   (PR #127 updates; never push directly to `main`).

## Non-goals

- No change to transport playback state or the deck's transport keys; the lamp no longer mirrors transport playing.
- No MIDI clock/transport-byte flashing, no internal note/automation activity flashing, no per-cell MIDI channel
  display or meter.
- No new automation targets, save-format change, audio-path change, learn target, template binding or shortcut.
- No screenshot retake without the player's approval.

## Progress

- [x] Task 1 — activity counter and MIDI-thread marking.
  - `SharedState` now has `midi_activity: AtomicU64` (init 0), `mark_midi_input()` and `midi_activity()`; `message::handle` marks at the start of every NoteOn/NoteOff branch (including zero-velocity note-on as off); `performance::apply` marks matched ControlChange and NoteOn/NoteOff bindings via `mark_target_devices` resolving `target.device_scope(effect_focus)` through `for_each_device`.
  - Tests added: `state.rs` (`midi_activity_starts_at_zero_and_counts_each_mark`, `midi_activity_is_independent_per_state`); `message.rs` (`note_on_and_note_off_mark_midi_activity_but_cc_and_clock_do_not`); `performance.rs` (explicit device, focused + automation locks, track/global effect scopes and rack targets, unmapped CC/clock, button-bound note); `route.rs` (keyboard-lock chain, per-device port/channel/role filtering, focus path, clock).
  - Gates: `cargo nextest run --workspace` (3633 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean).
  - Deviations: none. `mark_target_devices` is called after `consumed = true` and before applying the binding, so a matched binding marks even when pickup ignores the value.
- [x] Task 2 — MIDI activity lamp in the strip.
  - `ui::strip` adds `MIDI_LAMP_HOLD_MS = 150` and `MidiLamps` (`lit(number, counter, now)` tracking per-number seen counter and `lit_until`; advances light/extend, backwards counters reset silently, initial 0 stays dark). `StripCell::running` and its doc are removed; module/lamp docs now describe the external MIDI activity lamp.
  - `PanelState` gains `midi_lamps: strip::MidiLamps` (defaulted). `strip::paint` takes one `Instant::now()` per frame, reads each filled cell index's `state.states[index].midi_activity()` (0 when absent), calls `state.midi_lamps.lit(cell.number, counter, now)` and paints the unchanged lamp circle with `p.led_on`/`p.led_off`.
  - `main::strip_cell` no longer copies transport; all `StripCell` literals across `src` and `tests` drop `running` (~64 lines). `tests/devices_live.rs` `panel_of` now takes `(name, muted)` and populates `panel.states` with one `SharedState` per cell; the lamp test was renamed to `the_selected_cell_wears_the_accent_and_midi_activity_lights_its_lamp`, marks device 2 with `mark_midi_input()`, sets device 1's transport playing (proving playing-but-unmarked stays dark), and pins the lamp circle geometry/position.
  - Tests added: `strip.rs` unit tests `a_lamp_lights_on_advance_for_the_hold_then_clears`, `a_new_counter_extends_the_hold`, `each_devices_lamp_is_independent`, `a_backwards_counter_resets_without_lighting`.
  - Gates: `cargo nextest run --workspace` (3637 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean after `cargo fmt`).
  - Deviations: none; no screenshot retake (guide task is Task 3).
- [x] Task 3 — guide wording and pinned facts.
  - `docs/guide/src/04-the-face.md`, `docs/guide/src/18-a-rack-of-devices.md`, `docs/guide/src/20-reference.md` and `docs/guide/src/40-glossary.md` now describe the strip's round lamp as an external MIDI activity lamp: it lights for about 150 ms whenever that device receives external MIDI (notes delivered to it, or a mapped controller or button note addressed to it) and stays dark otherwise; transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not light it; it is a status indicator, not a button. The retired "lamp while it runs" wording is gone from pages 04 and 20, and page 18's "lit while that device's sequencer is running" and the "cell in the strip is already lit" transport-waiting sentence are rewritten.
  - `docs/guide/check.sh` gains Phase 78 plan 03 positive pins on pages 04/18/20/40 and on the flattened book for the ~150 ms hold, what lights the lamp, what does not, and the status-indicator wording; gone guards block "lamp while it runs", "lit while that device's sequencer is running", "its cell in the strip is already lit" and "it is playing the rack's transport".
  - Pictures: inspected `docs/guide/src/img/README.md` and the strip band of every full-window guide picture. All stopped/face/mixer/timeline pictures show dim strip lamps and remain valid (no external MIDI activity is shown); `img/running.png` visibly contradicts the new behaviour — its first strip cell's lamp is lit and its README row attributes that lit lamp to transport playback — so it needs the player's approval to retake (not retaken). No other picture visibly contradicts the new lamp behaviour.
  - Gates: `./docs/guide/check.sh` (ok). Cargo gates not run because no Rust code changed.
  - Deviations: `18-a-rack-of-devices.md` was also edited although the plan's Files list named only pages 04, 20 and 40, because page 18's strip bullet and the waiting-device sentence described the retired transport lamp.
- [x] Task 4 — branch review and PR update.
  - Reviewer verdict: approve, no blocking findings (one informational finding requiring no fix).
  - Finding 1 (minor, tests): `performance.rs` lacked coverage that a matched but route-gate-rejected binding marks nobody, and the effect-scope activity test did not cover explicit `EffectScope::TrackEq` / `EffectScope::GlobalEq` (and `EffectScope::GlobalFx`, already covered by CC 11). Done: added `a_binding_rejected_by_the_route_gate_marks_nobody` (two devices, focused device 0, `Volume { device: DeviceScope::Device(second) }`, second device's route channel filter hears another channel, both counters stay 0) and extended `track_effect_scopes_mark_their_device_while_rack_targets_mark_nobody` with `TrackEq { device }` (marks that device) and `GlobalEq` (marks nobody).
  - Finding 2 (minor, guide gate): `check.sh` pinned the meaningless fragment `'it'` on page 18 and grepped brittle line-wrap fragments on pages 18 and 20. Done: replaced both page loops with full-sentence pins against `$flat` (the page 18 bullet sentence and the page 20 strip paragraph), removed the `'it'` pin, and collapsed runs of spaces in `$flat` so wrapped bullet indentation still matches a full sentence; all four gone guards for the retired lamp-while-running wording remain. `./docs/guide/check.sh` green.
  - Finding 4 (informational): no fix needed, recorded as-is.
  - `img/running.png` visibly contradicts the new lamp behaviour and its README row is stale; it awaits the player's approval for a retake and was not retaken. If declined, the player's ruling will be recorded here later.
  - Gates: `cargo nextest run --workspace` (3638 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean), `./docs/guide/check.sh` (ok).
  - Final parent verification on `3270c460`: `cargo nextest run --workspace` (3638 passed, 1 skipped),
    `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh`
    `guide: ok`. Branch pushed to `origin/phase-78-automation-recording-and-lanes`; PR #127 updated (open, no merge).
    No app or Xvfb launched; pre-existing release `takka-acid` left untouched. `img/running.png` still awaits the
    player's approval for a retake.
