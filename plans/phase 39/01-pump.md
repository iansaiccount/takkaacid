# 39.01 — PUMP: a beat-synced compressor

## What is wrong today

The console's `COMPRESSOR` is a manual tool: `THRESH`, `RATIO`, `RELEASE`, `FAST`/`SLOW` and an `SC` key that
opens the sidechain picker. Getting the classic house pump means routing a track or kick into it and setting
all five controls carefully. It deliberately has no makeup gain (`docs/guide/src/25-the-effects.md:185`).

A new effect is wanted that is the compressor's pumping job made easy: a virtual metronome kick inside the
effect, one `INTENSITY` control for depth, an `OFFSET` control that moves where in the beat the sound is
loudest, and a `MAKEUP` gain. `COMPRESSOR` stays untouched. The new kind must sit **after** `COMPRESSOR` in the
effect order, with the MIDI effects moved to the end of the list.

The effect catalogue order is the save file's kind index (`effects.rs` module doc, `persist.rs`
`SavedSlot.kind`), and the three MIDI effects currently occupy indices 7, 8 and 9. Putting `PUMP` at 7 and the
MIDI kinds at 8..10 therefore changes the stored index of existing MIDI-effect slots: it needs a save-version
bump and a migration, not just a new enum variant.

## Design

> **Superseded in part by the follow-up below:** the shipped curve is a kick-keyed sidechain shape (short attack, release
> across the beat), `OFFSET` is where the duck lands with `0` = downbeat (the default), and picking `PUMP` resets its knobs
> to launch `[0.65, 0.0, 0.5]`.

### One beat, one pump curve

`PUMP` is its own audio engine in `acid-core` (`rust/crates/acid-core/src/pump.rs`), mono in / stereo out like
every audio effect, wet, no tail, no allocation in `process`. It uses a smooth beat-periodic gain curve:

- One **beat** is one quarter note. The mixer owns a `Beat { phase: f64, step: f64 }`, with `phase` in
  `0..1` (`0` = downbeat) and `step = bpm / 60 / sample_rate` per sample while the transport plays.
- `OFFSET` is a knob position `o` in `0..1` which is the **phase of the loudest point**:
  `0` = downbeat (`-max`), `0.5` = half-beat (center, the default), `1` = end of the beat (`+max`).
  At any sample phase `p`, `shape = 0.5 - 0.5 * cos(TAU * (p - o))`; it is `0` at `p == o` and `1` half a
  beat away, so the duck trough is opposite the peak. With the default `o = 0.5` the trough is on the
  downbeat and the peak on the half-beat.
- `INTENSITY` `i` in `0..1` gives `depth = i * MAX_DEPTH`: `0` is a wire; `1` leaves 5 % gain at the trough
  (`MAX_DEPTH = 0.95`, about −26 dB).
- `MAKEUP` is post-pump gain: knob position `m` maps linearly from `-12 dB` at 0 to `+12 dB` at 1
  (`0.5` = unity). `gain = makeup * (1 - depth * shape)`.
- `on = false` writes silence and clears the quiet counter, like the compressor. `is_silent()` tracks a run
  of silent input; `clear()` resets it. Changing a knob takes effect at the next block (no smoothing beyond
  the existing effect routing/mute ramps), as with the other effect kinds.

`Pump` interface:
```rust
pub struct Beat { pub phase: f64, pub step: f64 }
pub struct Pump { /* on, depth, offset, makeup, quiet */ }
impl Pump {
    pub fn new() -> Self;
    pub fn set(&mut self, on: bool, intensity: f32, offset: f32, makeup: f32);
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], beat: Beat);
    pub fn is_silent(&self) -> bool;
    pub fn clear(&mut self);
}
```
Launch positions are `[0.65, 0.0, 0.5]` (see the follow-up): a picked `PUMP` pumps audibly at once, on the downbeat, at unity makeup.

### The mixer clock

`Mixer` holds `pump_phase: f64` and `transport_was_playing: bool`. In `render`, before the chunk loop, the
transport is playing when the first published slot is playing, and the rack tempo is the first slot's
`tempo_bpm` (or `DEFAULT_BPM` when there are no slots). A stopped→playing edge resets `pump_phase` to `0.0`;
while not playing `step` is `0.0` so the phase holds until the next start. Each chunk computes one
`Beat { phase, step }`, passes it to every strip's and rack slot's engines, and advances the phase by
`step * n` modulo 1 after the chunk. Every pump instance (track or global) shares the same phase.

`Engine` in `audio/mixer.rs` gains `Pump(Pump)`, `kind() -> EffectKind::Pump`, `set` reading the three
`ResolvedSlot` knobs, `process(..., beat)`, `is_silent`, `clear`, no delay line (`take_line` is `None`), and
`make_engine` builds it. `Engine::process` gains the `Beat` argument for all arms; every existing arm ignores
it. The orphan path passes `Beat::default()`. No lock, no allocation, and no engine state larger than a few
floats is added to the audio path.

### Catalogue order and save migration

`EffectKind::ALL` becomes, in order:

`Reverb`, `Delay`, `Chorus`, `Drive`, `Phaser`, `Crush`, `Compressor`, **`Pump`**, `MidiDelay`, `Chord`,
`Arpeggiator` — `[EffectKind; 11]`, `Pump` at index 7 and the MIDI kinds at 8, 9, 10.

`SAVE_VERSION` becomes **38** and `SavedState::upgraded` migrates files older than 38: every saved slot
(device mixes and `global.slots`) whose stored `kind` is 7, 8 or 9 shifts to 8, 9 or 10, preserving
`MidiDelay`/`Chord`/`Arpeggiator`. All other fields and `SavedState` field order stay unchanged. `sanitize_slot`
accepts `EffectKind::Pump` and adds no narrowing beyond the common `0..1` knobs. Existing v37 files and older
sessions with no MIDI kinds are unaffected.

### Face, learn and templates

`EffectKind::Pump` has label `PUMP`, knobs `["INTENSITY", "OFFSET", "MAKEUP"]`, no spare keys
(`switches() = [None, None]`), launch `[0.65, 0.0, 0.5]`, a `says()` sentence, `is_midi() = false`,
`offered_for` true on every track/global slot, `midi_setting` `None`, and continuous `snap_knob` like the other
plain effects. `ui/mixer_panel.rs::draw_slot_row` sends it through `draw_plain_row` (three knobs and `ON`, no
`FAST`/`SLOW` or `SC`). The three knobs use the existing `effect_knob_target(scope, index)` path, so they are
learnable through `LEARN` as `EffectKnob { scope, index }` and the existing generic `FX KNOB 1–3` template
mappings drive them with no new target and no template table change.

The effect picker reads `EffectKind::ALL`, so its rows become 11, with `PUMP` immediately after
`COMPRESSOR` and `MIDI DELAY`/`CHORD`/`ARPEGGIATOR` at the end; `picker_rect` grows by one row and must still
fit at 0.65× (`the_effect_picker_lands_inside_the_smallest_window`).

### Guide and picture

- `docs/guide/src/25-the-effects.md`: "eleven kinds", add the `PUMP` table row after `COMPRESSOR`, add a
  `### PUMP` section describing `INTENSITY`, `OFFSET` (0 = half beat, −max = downbeat, +max = end of beat),
  `MAKEUP` and the transport-start reset; keep the compressor's "no makeup knob" sentence and contrast it.
- `docs/guide/src/20-reference.md`, `24-the-mixer.md`, root `README.md`: update the "ten kinds"/"seven audio
  kinds" counts and lists to include `PUMP` in the Compressor-then-Pump-then-MIDI order.
- `docs/guide/check.sh`: pin `PUMP`, `INTENSITY`, `OFFSET`, `MAKEUP`, `the eleven kinds one by one`.
- Retake `docs/guide/src/img/effect-picker.png` with the 11-row picker in the new order; update its row and
  the picture session in `docs/guide/src/img/README.md` (no other picture shows a changed face; `mixer.png`
  remains valid because its first-run slots are Reverb/Delay).

## Files and interfaces

- Create `rust/crates/acid-core/src/pump.rs`: `Beat`, `Pump`, `MAX_DEPTH`, `MAKEUP_DB`, `Pump::set`,
  `Pump::process`, `Pump::is_silent`, `Pump::clear`, unit tests.
- Modify `rust/crates/acid-core/src/lib.rs`: `pub mod pump;`.
- Modify `rust/crates/acid-app/src/effects.rs`: `EffectKind::Pump`, 11-entry `ALL`, label/knobs/switches/
  launch/says/is_midi/offered_for/midi_setting/snap_knob, catalogue tests.
- Modify `rust/crates/acid-app/src/audio/mixer.rs`: mixer pump beat clock, `Engine::Pump`, beat-aware
  `Engine::process`, `make_engine`, no-alloc path; integration tests.
- Modify `rust/crates/acid-app/src/ui/mixer_panel.rs`: draw `Pump` with `draw_plain_row`; picker/row tests.
- Modify `rust/crates/acid-app/src/persist.rs`: `SAVE_VERSION = 38`, v37→v38 effect-kind migration,
  `sanitize_slot` Pump arm, version doc, migration tests.
- Modify tests: `rust/crates/acid-app/tests/mixer.rs` (pump render/phase/offset/routing), `tests/mixer_live.rs`
  (row captions, knobs, learn pick, picker order/fit), `tests/persist.rs` (version 38 pin, v37 migration,
  Pump save round trip), `tests/no_alloc.rs` (pump on the audio path), plus `effects.rs` unit tests.
- Modify docs: `docs/guide/src/25-the-effects.md`, `20-reference.md`, `24-the-mixer.md`, root `README.md`,
  `docs/guide/check.sh`, `docs/guide/src/img/effect-picker.png`, `docs/guide/src/img/README.md`, this phase's
  files.

## Tests

- **`pump.rs` unit tests:** zero intensity is a wire at unity makeup; makeup scales by the exact dB range;
  default offset has maximum at half-beat and minimum on the downbeat; offset 0 moves the peak to the downbeat
  and offset 1 to the beat end; a block with `Beat { phase, step }` advances phase per sample; `on=false` is
  silent and `clear` resets quiet.
- **`tests/mixer.rs`:** with a smooth continuous strip and an inserted `PUMP`, the output is lowest near the
  downbeat and highest near the half-beat at the default offset, moves with `OFFSET` to the downbeat/end,
  applies `MAKEUP`, bypasses when off, works sent and inserted, ignores sidechain bytes (no SC card), and
  starts its phase at the downbeat on a transport start; include `EffectKind::Pump` in the new-kind routing
  loop.
- **`tests/mixer_live.rs`:** the PUMP row paints `INTENSITY`, `OFFSET`, `MAKEUP` and `ON` with no `FAST`/
  `SLOW`/`SC` keys; knobs write the three positions; picking a PUMP knob through `LEARN` records
  `EffectKnob { scope, index }`; picker offers 11 kinds in the pinned order with `PUMP` after `COMPRESSOR` and
  the MIDI kinds last, and fits the smallest window.
- **`tests/persist.rs`:** `SAVE_VERSION` pinned at 38; a v37 document with stored kinds 7/8/9 on device and
  global slots upgrades to `MidiDelay`/`Chord`/`Arpeggiator` at indices 8/9/10; a `PUMP` slot round-trips
  through save/load; existing version pin / byte prefix assertions updated.
- **`tests/no_alloc.rs`:** a `PUMP` slot renders through the audio path with no allocation.
- **Guide:** `./docs/guide/check.sh` passes with the new pins; the retaken effect picker shows the new order.

## Tasks

1. **Branch and plan.** Create `phase-39-pump` off updated `main`; write this plan and the phase overview.
2. **Pump DSP.** Add `acid-core::pump` with failing unit tests first, then the implementation and export.
3. **Mixer beat clock and engine.** Add `Beat` plumbing, `Engine::Pump`, phase reset/advance, integration
   and no-allocation tests.
4. **Catalogue and persistence.** Reorder `EffectKind::ALL` with `Pump` at 7, bump `SAVE_VERSION` to 38,
   migrate v37 MIDI-kind indices, update the catalogue/persist tests.
5. **Face and learn.** Draw `Pump` as a plain three-knob row, verify row/picker/learn tests and the smallest
   window fit.
6. **Guide and picture.** Update the pages, pins, effect-picker retake and `img/README.md`; run
   `./docs/guide/check.sh`.
7. **Gates and review.** Run the full Rust gates, commit, dispatch a fresh-context reviewer with the exported
   diff, act on findings, update Progress, open the PR and wait for CI.

## Follow-up — PUMP is a channel duck and a classic sidechain shape

After round 39.01 shipped, a player's session had `PUMP` in a track slot with the default `SEND` routing and `TRK` at
1, and reported no audible ducking. `SEND` is parallel: the dry passes untouched and the pump's gain only shapes a copy
added beside it (further hidden when `MAKEUP` is at its -12 dB end). A pump's job is to duck the strip itself, so a
`Pump` in a track slot now always plays inserted, with the `TRK` knob its wet/dry mix, whatever routing byte the slot
carries; the stored routing is kept for the next kind. The picker offers no routing key for `PUMP` and the heading reads
`(INSERT)`. The global rack slot stays a wet send return (the rack has no channel). Tests:
`a_pump_in_a_send_slot_ducks_the_strip_itself` and the updated sent case of
`pump_bypasses_when_off_and_works_sent_and_inserted`.

A second listening pass found the sound off: the original curve was an offset-as-peak cosine, so `OFFSET = 0` peaked on the
downbeat and ducked off the beat, and a picked `PUMP` inherited an unrelated kind's knobs (often `MAKEUP` at -12 dB). The
follow-up makes `OFFSET` where the duck lands (`0` = downbeat, the default; `0.5` half-beat; `1` beat end), gives the curve a
sidechain-compressor shape (short attack just after the duck point, release to unity across the rest of the beat), and makes
picking `PUMP` reset its three knobs to launch `[0.65, 0.0, 0.5]` (downbeat, 65 %, unity makeup). Full `INTENSITY` now bottoms at
two percent gain (about -34 dB) rather than five percent, so full intensity ducks a little deeper. Tests updated in `pump.rs`
and `tests/mixer.rs`; state and live-row tests pin the launch reset and on-beat default.

A picker pass then found the routing control was a single full-width key that read like another effect row, and the inserted
effect's own row carried no mode marker (the band heading did print `ACID 1 (INSERT)` under the effect name already). The
picker now shows a `SEND` / `INSERT` radio pair side by side, defaulting to `SEND`, and the inserted slot's row prints
`(INS)` after the effect name (`CHORUS (INS)`). Tests updated in `tests/mixer_live.rs`; `effect-picker.png` retaken for the
new radio pair and `img/README.md` records the retake; docs/check pins updated. Final gates green: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`.

A further face pass moved routing out of the effect card altogether: the card now carries only the kinds and `CLOSE`; a
track slot whose kind can both send and insert draws a `SEND`/`INSERT` toggle directly under its `ON` key, with `ON` moved
up and slightly shorter there (global rows, MIDI kinds and `PUMP` keep the centred `ON` and no toggle). `band_rects`
reserves the routing rect on every track slot row, `draw_slot_row` draws and handles it, and the picker keeps the `(INS)`
row marker. Tests updated in `tests/mixer_live.rs`; `mixer.png`, `delay-column.png`, `sidechain-card.png` and
`effect-picker.png` retaken and `img/README.md` updated; docs/check pins updated.

## Non-goals

- No change to the existing `COMPRESSOR` — its knobs, `FAST`/`SLOW`, `SC` sidechain, and deliberate lack of
  makeup gain stay as they are; `MAKEUP` belongs to `PUMP` only.
- No new `PerformanceTarget`, controller template, sidechain card or saved slot field: the existing effect
  knob learn path and generic `FX KNOB 1–3` template mappings cover `PUMP`, and its three knobs use the existing
  slot positions.
- No time signatures or beat divisions other than one quarter-note beat, no free-running pump clock while the
  transport is stopped, and no multi-band/other pump shapes.
- No change to other effect kinds' stored indices (only the MIDI kinds shift from 7..9 to 8..10, migrated by
  `SAVE_VERSION` 38).

## Progress

- **Task 1 — branch/plan.** `phase-39-pump` branched from `main`; plan and phase overview written.
- **Task 2 — Pump DSP.** `acid-core::pump` with `Beat`, `Pump`, `MAX_DEPTH`, `MAKEUP_DB`, `set`/`process`/`is_silent`/`clear`; six unit tests (wire at zero depth, exact ±12 dB makeup, default offset trough/peak, offsets 0 and 1, per-sample phase advance, off/clear quiet; offset 0.25 is covered by the mixer offset test). `cargo test -p acid-core pump` passes.
- **Task 3 — mixer beat clock/engine.** `Engine::Pump`, beat-aware `Engine::process` (orphan passes `Beat::default()`), mixer `pump_phase`/`transport_was_playing`, one `Beat` per chunk shared by track and rack pumps, phase reset on a playing edge and advance by `step * n`. `tests/mixer.rs` covers downbeat trough/half-beat peak, offset movement, makeup, bypass, sent/inserted, ignored sidechain bytes, transport restart, and the new-kind routing loop; `tests/no_alloc.rs` pump window passes.
- **Task 4 — catalogue and persistence.** `EffectKind::Pump` at 7 with 11-entry `ALL` and MIDI kinds at 8/9/10; `SAVE_VERSION = 38` with v37 slot-kind migration over device and global slots (old-version sanitize keeps old MIDI indices for the migration), Pump arm in `sanitize_slot`; catalogue and persist tests pass (`the_save_version_is_pinned_at_thirty_eight`, `a_v37_document_shifts_its_midi_effect_kinds`, `a_pump_slot_round_trips_through_save_and_load`, `the_old_effect_kind_indices_are_pinned`).
- **Task 5 — face and learn.** `draw_slot_row` sends `Pump` through `draw_plain_row`; `tests/mixer_live.rs` pins the `INTENSITY`/`OFFSET`/`MAKEUP` row without `FAST`/`SLOW`/`SC`, all three knob writes, the `EffectKnob` learn pick, and the 11-kind picker order; the smallest-window picker test still fits.
- **Task 6 — guide and picture.** `25-the-effects.md`, `20-reference.md`, `24-the-mixer.md`, root `README.md` updated for eleven kinds / PUMP order; `docs/guide/check.sh` pins `PUMP`, `INTENSITY`, `OFFSET`, `MAKEUP`, `the eleven kinds one by one`; `effect-picker.png` retaken at 1960×1340 on fresh `Xvfb :160` and `img/README.md` records the session and row.
- **Task 7 — gates and review.** Gates green before review: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`. A fresh-context reviewer read the plan and the exported diff against `main` and found: **P0** `RackDocument` v37→v38 migration was missing — fixed by calling `upgrade_effect_kinds` in `load_rack` and `RackDocument::into_saved`, with `a_v37_rack_document_shifts_its_midi_effect_kinds`; **P1** old kind bytes were validated against the new catalogue and the shift ran for pre-v27 versions — fixed with `old_effect_kind` (0..=6 unchanged, 7..=9 only from v27, anything else repaired to the slot default) and a `27..38` guard, plus a v37 out-of-range test; the P1 claim that v37 `GLOBAL`/`DRUMS` MIDI kinds should be repaired instead of shifted was declined because the plan's Design and Tests explicitly say every saved slot including `global.slots` shifts 7..9 to 8..10 preserving the MIDI kinds (valid v37 files cannot hold those kinds because the app already repaired them on save, so the cost is limited to hand-edited/foreign v37 files; if the convention is preferred, drop the old-version `allow_midi` and change the global assertion to slot defaults); **P2** a rack pump had no mixer or no-allocation test and several comments were stale — fixed with `a_rack_pump_follows_the_same_beat_clock`, a rack-pump window in `tests/no_alloc.rs`, updated comments, and a corrected Task 2 Progress note. Final gates re-run after the fixes.
- **Follow-up — PUMP is a channel duck with a classic sidechain shape.** A live session had `PUMP` in a track slot with the default `SEND` routing, `TRK` at 1, INTENSITY/OFFSET off centre and MAKEUP at the -12 dB end, and heard no ducking: `SEND` is parallel, so the dry passed untouched and only a quiet copy beside it moved. A kick-sidechain-style pump must duck the strip itself, so `EffectSlot::play_routing` makes a track `Pump` always play inserted (stored routing kept for the next kind), the mixer and strip setup use it, the heading/send tips read it, and the picker hides the routing key for `PUMP`. Tests: new `a_pump_in_a_send_slot_ducks_the_strip_itself`, updated sent case of `pump_bypasses_when_off_and_works_sent_and_inserted`, UI heading/tip/picker assertions, and a `play_routing` state assertion. Guide updated (`PUMP` is a channel effect; `TRK` is wet/dry mix; global rack pump stays a wet return). A second listening pass found the original offset-as-peak cosine ducked off the beat at `OFFSET = 0` and a picked `PUMP` inherited unrelated knobs (often MAKEUP -12 dB): the shipped curve is now a kick-keyed attack/release, `OFFSET` is the duck phase (`0` = downbeat, `1` = beat end), launch is `[0.65, 0.0, 0.5]`, and `EffectSlot::set_kind` resets `PUMP` knobs to launch on a fresh pick. Tests updated in `pump.rs`, `tests/mixer.rs`, `tests/mixer_live.rs`, `state.rs`; guide updated for the launch exception, duck timing and sidechain shape; all four gates green (`cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`).
