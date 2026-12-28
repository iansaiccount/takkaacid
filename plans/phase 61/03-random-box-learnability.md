# MIDI-learnable RANDOM box controls — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of the task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every control in the `RANDOM` box is MIDI-learnable via the normal LEARN flow:
`REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE` (CHOPPER's `AMOUNT` already is) and the new `POLY`/`MONO` roll
mode key.

**Architecture:** one new target family `RandomBoxControl::{RepeatRandom, Bars, Now, Density, Scale, Mode}` with
`PerformanceTarget::RandomBox { device: DeviceScope, control: RandomBoxControl }`, serialized as
`SavedTarget::RandomBox { device, control: u8 }` (appended; `SAVE_VERSION` 54 → 55). Kinds: `RepeatRandom`/`Mode`
Toggle, `Bars`/`Scale` Selector (16 bars / 6 scales), `Density` Dial, `Now` Trigger. `NOW` is a one-shot request
(new `PerformanceState` scope request + `Requests.randomise`) drained by `main` on the UI thread, sharing the
randomise helper with the face button. The `RANDOM` box wires learn outline/hover/pick on every control (CHOPPER's
`REPEAT RANDOM` face moves to the shared `RandomBox` target; the old `ChopperControl::RepeatRandom` target remains
load/apply-compatible with a distinct mapping label).

**Tech Stack:** Rust workspace (`acid-app`), egui live-panel tests, mdBook guide/screenshots.

**Spec:** `docs/superpowers/specs/2026-12-29-random-roll-modes-and-save-cleanup-design.md`

## Global Constraints

- Player ruling (new, overrides the earlier face-only ruling for mode): **all** RANDOM-box controls are
  MIDI-learnable, including `POLY`/`MONO`; `LEARN` outlines/picks work on every one; shipped mapping templates stay
  unchanged (no new template bindings); no new template/dependency.
- Target kinds/pickup: `RepeatRandom` Toggle (no pickup); `Bars` Selector len 16 (`repeat_random_control::MAX_BARS -
  MIN_BARS + 1`, pickup); `Now` Trigger (no pickup, one-shot request drained by `main`); `Density` Dial (pull/0..1,
  pickup); `Scale` Selector len `Scale::ALL.len()` (6), pickup; `Mode` Toggle (no pickup). All device-scoped; mapping
  section `Pattern`; labels distinct across every `PerformanceTarget` (`REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`,
  `SCALE`, `ROLL MODE`; existing `ChopperControl::RepeatRandom` target label becomes distinct, e.g. `CHOPPER
  REPEAT`). `RandomBoxControl` is a catalogue with derived `ALL`/`index`/`from_index` (no positional maps), no `_`
  arms / no `==` on catalogue enums.
- `NOW` from MIDI rolls the bound device's pattern through the same mode/density/scale/kind helper as the face
  (`actions::randomise` refactored so both call it), using the device's own `SharedState`; updates `panel.pattern`,
  clamps selection, disarms CLEAR and cancels step entry when that device is the selected panel device, marks the
  session dirty; other devices' requests still apply to their own pattern without switching focus. No locks/alloc
  on the audio path (MIDI thread just sets a request cell).
- Existing CHOPPER `AMOUNT` learn target stays `Chopper { control: Amount }`; CHOPPER `REPEAT RANDOM` face teaches
  the shared `RandomBox { control: RepeatRandom }`; old saved `Chopper { control: RepeatRandom }` bindings still
  decode/apply (label updated to stay distinct in the label-distinctness test).
- Save: add `SavedTarget::RandomBox { device: SavedDeviceScope, control: u8 }` (index pinned 0..=5),
  `SAVE_VERSION = 55` with one-line note (old files missing it load; no legacy migration code added).
- Gates from `rust/` after the task: nextest, clippy `-D warnings`, fmt check; `./docs/guide/check.sh` from root.
  Guide/pins update and screenshots are plan 01 Task 4 (after this task; screenshots still need player approval).

## Review Focus

1. **Every RANDOM control learnable:** `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE`/`AMOUNT`, `POLY`/`MONO`
   all show learn outline/pick on the right device, hover shows mapped detail, CC/Note behaviour matches each kind,
   and a click during LEARN picks instead of acting.
2. **NOW trigger:** bound CC/Note fires randomise on the bind target's own device with that device's density/scale/
   mode and kind; focused device updates panel pattern/clears arm/cancels step entry and dirties; non-focused device
   rolls without switching focus; repeated presses roll fresh patterns; no audio-thread allocation.
3. **Saved targets & compatibility:** `SavedTarget::RandomBox` round-trips per device + control index, indices pinned,
   `SAVE_VERSION = 55`, old `Chopper { RepeatRandom }` saved bindings still apply, labels distinct, templates
   unchanged.
4. **UI/guide:** learn outlines/labels fit at 700×400/0.65×/1.0×/1.6×; guide learn lists updated later in Task 4.

## Files and Interfaces

- Modify `rust/crates/acid-app/src/midi/performance.rs`: add `RandomBoxControl` catalogue + `PerformanceTarget::
  RandomBox { device, control }`; exhaustive arms in `section`, `kind`, `takes_pickup`, `device_scope`, `label`,
  `mapping_label`, `selector_len`, `target_current`, `apply_dial`, `apply_selector_index`, `apply_selector_next`/
  `selector_next_index`, `apply_button`, `action_targets`/catalogue test lists; add request cell/`Requests.randomise
  -> Option<DeviceScope>` + `take_requests` drain; update label of `PerformanceTarget::Chopper { RepeatRandom }` to
  distinct `CHOPPER REPEAT` (face caption stays via `ChopperControl::label`).
- Modify `rust/crates/acid-app/src/persist.rs`: `SavedTarget::RandomBox { device: SavedDeviceScope, control: u8 }`
  in enum, `saved_target`/`live_target` conversions (clamped via `RandomBoxControl::from_index`), `SAVE_VERSION = 55`
  one-line note; tests for round-trip, index pin (0..=5), old chopper target still loads.
- Modify `rust/crates/acid-app/src/ui/random_box.rs`: learn target/outline/hover/pick on generic `REPEAT RANDOM`,
  `BARS` arrows/well, `NOW`, `DENSITY`, `SCALE`, and `POLY`/`MONO`; CHOPPER `REPEAT RANDOM` teaches shared target;
  `AMOUNT` unchanged; dynamic tips keep mapped-detail hover when learn active (add helper in `learn.rs`/`tips.rs` as
  needed, e.g. `learn::hover_tip_value`/`hover_tip` including `mapped_detail`).
- Modify `rust/crates/acid-app/src/ui/actions.rs`: expose/factor the roll helper used by `NOW` (seed + device
  `SharedState` kind/density/scale/mode/pattern -> Pattern) so `main.rs` can apply MIDI `NOW` requests using the
  same code; `actions::randomise` uses it.
- Modify `rust/crates/acid-app/src/main.rs`: drain `Requests.randomise` in `apply_performance_requests` (resolve
  device scope, roll with `roll_seed()`/helper, set device pattern, selected panel mirror/clamp/CLEAR disarm/step
  entry cancel/dirty; non-selected just rolls + dirty); tests for focused and non-focused MIDI NOW.
- Tests: `tests/performance.rs` (target kinds/labels/sections/pickup/selector lens/CC + Note + trigger behaviour and
  request drain), `tests/random_box_live.rs` (learn outline/pick/toggle for every RANDOM control incl. mode key,
  hover mapped detail), `tests/learn_live.rs`/`learn_highlight_live.rs` (outline inventory/counts), `tests/persist.rs`
  (random target round-trip/index pin/version 55), `src/midi/performance.rs` unit tests/catalogue labels,
  `main.rs` request-drain unit tests.

---

### Task 1: MIDI-learnable RANDOM box controls

- [ ] **Step 1: Failing tests.** Add tests for each RANDOM-box target (kinds/labels/section/scope/pickup, CC/Note
  behaviour and pick during LEARN, saved round-trip + index pins + version 55, old chopper repeat target still
  applies and labels stay distinct, new `NOW` request drain focused/non-focused, no template changes) and live
  learn outline/pick assertions for every RANDOM control (including `POLY`/`MONO`). Confirm failure.
- [ ] **Step 2: Implement** the target family, saved variant, request drain + shared roll helper, and learn UI wiring
  as above.
- [ ] **Step 3: Run gates** from `rust/`: nextest, clippy `-D warnings`, fmt check; and `./docs/guide/check.sh` from
  repo root (must stay green; guide prose updates are Task 4 of plan 01). All green.
- [ ] **Step 4: Update `## Progress`** in this plan (summary, tests, gates, commit hash); commit
  `Make every RANDOM box control MIDI-learnable`.

## Progress

- **Planning** — done: player asked for every RANDOM box control to be MIDI-learnable; included the `POLY`/`MONO`
  key (overrides earlier face-only ruling); shipped templates unchanged; implement before Task 4 guide/screenshots.
- **Task 1 (MIDI-learnable RANDOM controls)** — done (commit `30a3d02`): added the `RandomBoxControl` catalogue (`RepeatRandom, Bars, Now, Density, Scale, Mode`, indices 0..=5) and `PerformanceTarget::RandomBox { device, control }` with Toggle/Selector(16)/Trigger/Dial/Selector(6)/Toggle kinds, Pattern section, device scopes, CC/Note pickup and selector/trigger/toggle application; `NOW` raises `Requests.randomise` and `main` drains it through `actions::randomise_shared` (focused mirror/selection clamp/CLEAR disarm/step-entry cancel/dirty; unselected roll keeps focus and still dirties); `SavedTarget::RandomBox` appended with `SAVE_VERSION` 55; old `Chopper::RepeatRandom` saved targets still load/apply under the distinct `CHOPPER REPEAT` label while the CHOPPER face teaches the shared `REPEAT RANDOM` target; every RANDOM control (`REPEAT RANDOM`, BARS arrows/well, NOW, DENSITY, SCALE, POLY/MONO mode key and CHOPPER AMOUNT) wears learn outline/pick and mapped-detail hover with learn clicks acting as picks, and shipped templates are unchanged. Tests added/updated across `src/random_control.rs`, `src/midi/performance.rs`, `src/main.rs` drain tests, `tests/performance.rs`, `tests/persist.rs`, `tests/random_box_live.rs`, `tests/learn_live.rs`, `tests/learn_highlight_live.rs` and `tests/chopper_live.rs`. Gates: `cargo nextest run --workspace` 2878 passed/1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` green, `cargo fmt --check` green, `./docs/guide/check.sh` ok (guide prose and pins are plan 01 Task 4).
