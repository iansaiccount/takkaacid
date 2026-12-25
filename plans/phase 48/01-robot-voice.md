# Robot Voice Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at
> the end of every task.

**Goal:** Add a `ROBOT` effect kind: a simplified 16-band vocoder with a fixed 1970s robot-voice setting, a
`SOURCE`/`MIX`/`SHIFT` face, a mod-source setup hint in its tooltips, and step-by-step guide documentation.

**Architecture:** `acid-core::effects::robot::Robot` is a thin wrapper around the existing `Vocoder` engine with
fixed attack/release/Q constants; `acid-app` appends `EffectKind::Robot` at index 13, wires it into the mixer's
written-out `Engine` matches and the existing sample/sidechain seams, and draws a one-page robot row reusing the
vocoder's `SOURCE` key and `MOD` door. No save format change.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe panel tests, mdBook guide.

**Spec:** `docs/superpowers/specs/2026-12-25-robot-voice-design.md`

## Global Constraints

- `EffectKind::ALL` order is a save-file fact. `Robot` is appended **after** `Vocoder` at index 13; no existing
  kind's index moves. `SAVE_VERSION` stays **45**; no `SavedState` field or order changes.
- No `_` arm or `==` on a catalogue enum (`EffectKind`, `ModSource`, `Routing`, etc.). Every new variant gets a
  written-out arm where a decision is owed.
- The audio path allocates nothing after engine construction (`tests/no_alloc.rs`).
- No font glyphs: all face text is ASCII (`ROBOT`, `SOURCE`, `MIX`, `SHIFT`, `MOD`, `ON`).
- `Robot` is insert-only (`play_routing() == Routing::Insert`, `routable() == false`), and `resets_knobs: true`.
- Robot tuning constants: **16 bands** (existing `BANDS`), `ROBOT_ATTACK_MS = 8.0`, `ROBOT_RELEASE_MS = 25.0`,
  `ROBOT_Q = 6.0`. Launch positions: `[0.0, 0.9, 0.5, 0.0, 0.0, 0.0]` (`SOURCE` = `Device`, `MIX` = 90%,
  `SHIFT` centred).
- `SOURCE`, `MIX`, `SHIFT` are learnable through the existing `EffectKnob` targets at indices 0, 1, 2; `MOD` is a
  door like `SC` and is not learnable. No new `PerformanceTarget` and no shipped template edit.
- Tooltip setup hint must contain the exact words **`dry spoken phrase`** and **`hold a chord`** on both the
  `SOURCE` key and the `MOD` door tips.
- Run the repo gates at the end of each task that touches Rust: `cd rust && cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; run `./docs/guide/check.sh` when
  the guide moves. Kill any `takka-acid` or `Xvfb` you launch.

## Review Focus

- A new `EffectKind` must fail to compile at every written-out match; after adding `Robot`, verify no match arm
  was missed in `effects.rs`, `state.rs`, `persist.rs`, `audio/mixer.rs`, or `ui/mixer_panel.rs`.
- Picking `ROBOT` over another kind must reset all six positions to launch `[0.0, 0.9, 0.5, 0.0, 0.0, 0.0]`, and
  a fresh `EffectSlot::new(EffectKind::Robot)` starts there; a held chord with `SOURCE=DEVICE` and no key is
  audible immediately.
- A `ROBOT` slot's looped sample must load, save by name, restore on open, and refresh the engine without
  resetting the loop each block (`Engine::Robot` must join the `refresh_sample` path, not only `Engine::Vocoder`).
- `SOURCE` and `MOD` tooltips must actually show the setup hint (`dry spoken phrase`, `hold a chord`) through
  real egui hover frames, not only live in a constant.
- The 14-row effect picker must still fit the smallest window at 0.65×; `Robot` must appear after `Vocoder` in
  the picker and save/load round trip at index 13.
- The guide must describe the setup to a player who has never used a vocoder: carrier placement, holding a
  chord, loading a dry spoken phrase via `SAMPLE` (or keying a voice-like track via `DEVICE`), `SELF` fallback,
  and where the knob/route controls are.

---

## Files and Interfaces

- Create `rust/crates/acid-core/src/effects/robot.rs` — `Robot` adapter over `Vocoder` and its unit tests.
- Modify `rust/crates/acid-core/src/effects/mod.rs` — `pub mod robot;`.
- Modify `rust/crates/acid-core/src/lib.rs` — re-export `robot` alongside the other effect modules.
- Modify `rust/crates/acid-app/src/effects.rs` — `EffectKind::Robot` entry, `ALL: [EffectKind; 14]`, match arms,
  catalogue tests.
- Modify `rust/crates/acid-app/src/state.rs` — `EffectKind::Robot => Routing::Insert` in `play_routing`, sample
  doc comments, state tests.
- Modify `rust/crates/acid-app/src/persist.rs` — `sanitize_slot` Robot arm; persistence tests.
- Modify `rust/crates/acid-app/src/audio/mixer.rs` — `Engine::Robot(Robot)` in every written-out match,
  `build_engine`, sample refresh for both vocoders, unit/integration tests.
- Modify `rust/crates/acid-app/src/ui/mixer_panel.rs` — robot row drawn through the shared vocoder face helpers,
  learn overlay mapping for Robot knobs/source.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — `RobotSource`, `RobotMix`, `RobotShift`, `RobotMod` entries.
- Create `rust/crates/acid-app/tests/robot_live.rs` — live face, tooltip, picker, learn and audio tests.
- Modify `docs/guide/src/34-the-robot-voice.md` (new), `docs/guide/src/SUMMARY.md`,
  `docs/guide/src/25-the-effects.md`, `docs/guide/src/33-the-vocoder.md`,
  `docs/guide/src/24-the-mixer.md`, `docs/guide/src/20-reference.md`, `README.md`,
  `docs/guide/check.sh`, `docs/guide/src/img/robot-face.png` (new), `docs/guide/src/img/effect-picker.png`
  (retaken), `docs/guide/src/img/README.md`.

Interfaces later tasks rely on:

```rust
// acid-core/src/effects/robot.rs
pub const ROBOT_ATTACK_MS: f32 = 8.0;
pub const ROBOT_RELEASE_MS: f32 = 25.0;
pub const ROBOT_Q: f32 = 6.0;

pub struct Robot { /* Vocoder */ }
impl Robot {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set(&mut self, p: &EffectParams);
    pub fn set_sample(&mut self, sample: Option<Arc<[f32]>>);
    pub fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
    pub fn is_silent(&self) -> bool;
    pub fn clear(&mut self);
}
impl Effect for Robot { /* delegates to the inherent methods */ }
```

`EffectKind::Robot` uses the six-knob slot layout as `["SOURCE", "MIX", "SHIFT", "", "", ""]`; knob 0 is
`ModSource` via `ModSource::from_position`, knob 1 is `MIX`, knob 2 is `SHIFT`. `EffectSlot` already carries
`sample`, `sample_name`, `sidechain` and `key_pre` for every slot, and `main`/`persist` restore samples for every
slot regardless of kind, so no new slot field or file field is needed.

---

### Task 1: `acid-core` Robot engine

**Files:**
- Create: `rust/crates/acid-core/src/effects/robot.rs`
- Modify: `rust/crates/acid-core/src/effects/mod.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`

**Interfaces:**
- Consumes: `crate::vocoder::{Vocoder, ModSource, BANDS, MIN_ENVELOPE_MS, MAX_ENVELOPE_MS, MIN_Q, MAX_Q,
  MIN_ATTACK_MS, MAX_ATTACK_MS}` and `crate::effect::{Effect, EffectCtx, EffectParams}`.
- Produces: the `Robot` struct and constants listed in **Files and Interfaces**.

- [ ] **Step 1: Write failing unit tests in `robot.rs`.**

  Include tests that pin:
  - `robot_off_is_exact_silence`: `Robot::new(SR)` with `p.on = false` renders all zero and `is_silent()`.
  - `robot_holds_the_carrier_level`: a static `Device` modulator (empty key falls back to self) with
    `knobs = [0.0, 1.0, 0.5, 0.0, 0.0, 0.0]` on a 0.5-amplitude band-centre sine renders non-silent with settled RMS
    between `0.5 * input_rms` and `1.5 * input_rms`; changing unused knobs 3..5 to `1.0`/`0.0` produces the same
    output samples (fixed robot tuning ignores the unused vocoder knobs).
  - `robot_matches_the_vocoder_at_its_fixed_robot_setting`: construct a `Vocoder::new(SR)` configured with
    `ModSource::from_position(0.0)`, `mix = 0.9`, `shift = 0.5`, release position from `ROBOT_RELEASE_MS`,
    Q position from `ROBOT_Q`, attack position from `ROBOT_ATTACK_MS`, and assert its output for the same
    input/key equals `Robot`'s output sample-for-sample (within `1e-6`). This pins that the wrapper truly uses the
    existing band bank with those constants.
  - `robot_sample_source_loops_and_plays`: set `SOURCE=Sample` (position `1.0`), `Mix=1.0`, `set_sample(Some(sine))`;
    output is non-silent after the sample length wraps.
  - Use unnormalised log-position helper `log_position(value, min, max) = ((value / min).ln() / (max / min).ln()).clamp(0.0, 1.0)`
    in `Robot::set` for the attack, release and Q positions.
- [ ] **Step 2: Run the new tests to verify they fail.**

  `cd rust && cargo test -p acid-core robot` — expect failures because `robot` module/types do not exist.
- [ ] **Step 3: Implement `Robot` in `robot.rs`, register `pub mod robot;` in `effects/mod.rs` and re-export
  `robot` in `lib.rs`'s `pub use effects::{...}` line (update the "eight slot effects" comment count to nine).**

  `Robot` owns one `Vocoder`; `Robot::new` calls `Vocoder::new(sample_rate)`. `Robot::set` maps
  `p.knobs[0] -> ModSource::from_position`, `p.knobs[1] -> mix`, `p.knobs[2] -> shift`, and passes the three fixed
  robot positions to `Vocoder::set`; `Robot::process` passes `key` through; `set_sample`, `is_silent`, `clear`
  delegate. Implement `Effect for Robot` by delegating (explicit `Robot::set(self, p)` style to avoid recursion).
- [ ] **Step 4: Run tests and gates for the core crate.**

  `cd rust && cargo test -p acid-core` and `cargo clippy -p acid-core --all-targets -- -D warnings` — green.
- [ ] **Step 5: Commit.**

  `git add rust/crates/acid-core/src/effects/robot.rs rust/crates/acid-core/src/effects/mod.rs rust/crates/acid-core/src/lib.rs && git commit -m "acid-core: robot vocoder adapter"`

---

### Task 2: EffectKind, state, persistence, mixer wiring

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs`
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Modify: `rust/crates/acid-app/src/audio/mixer.rs`
- Test: `rust/crates/acid-app/src/effects.rs` unit tests, `rust/crates/acid-app/tests/mixer.rs`,
  `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/no_alloc.rs`

**Interfaces:**
- Consumes: `acid_core::robot::Robot` from Task 1.
- Produces: `EffectKind::Robot` (index 13, label `ROBOT`, `ALL: [EffectKind; 14]`), `Engine::Robot(Robot)`,
  insert-only state routing, save/load round trip at kind index 13.

- [ ] **Step 1: Add failing catalogue/state tests and wire the catalogue.**

  In `effects.rs`: add the `Robot` entry after `Vocoder` with:
  - `label: "ROBOT"`
  - `knobs: ["SOURCE", "MIX", "SHIFT", "", "", ""]`
  - `switches: [None, None]`
  - `launch: [0.0, 0.9, 0.5, 0.0, 0.0, 0.0]`
  - `says: "A simplified vocoder tuned for a 70s robot voice: SOURCE picks DEVICE or SAMPLE, MIX blends the dry carrier, SHIFT moves the formants; best is SAMPLE with a dry spoken phrase or DEVICE keyed to a voice-like track while you hold a chord."`
  - `is_midi: false`, `resets_knobs: true`, `routable: false`.
  Change `ALL` length `13 -> 14`; add `EffectKind::Robot => None` to `midi_setting` and
  `EffectKind::Robot => value` to `snap_knob`; update the `resets_knobs` doc comment to include `ROBOT`.
  Add catalogue tests pinning index 13, label, captions, launch, `knob_count() == 3`, `pages() == 1`,
  `is_midi() == false`, `resets_knobs() == true`, `routable() == false`, `ModSource::from_position(launch[0]) ==
  ModSource::Device`, and `EffectKind::ALL.last() == Some(&EffectKind::Robot)`.
  In `state.rs`, extend `play_routing` with `EffectKind::Robot => Routing::Insert` and add a state test that
  `EffectSlot::new(EffectKind::Robot).play_routing() == Routing::Insert` and picking Robot from another kind
  resets the six knobs to launch.
  In `persist.rs`, add `EffectKind::Robot => {}` to `sanitize_slot`; add a persistence test that a Robot slot
  round-trips through save/load with kind index 13 and that `SAVE_VERSION` is still 45.
- [ ] **Step 2: Run the failing tests.**

  `cd rust && cargo test -p acid-app effects::tests --lib` (or the specific new tests) — expect the new Robot
  assertions to fail before the code is complete.
- [ ] **Step 3: Wire the mixer.**

  In `audio/mixer.rs`: `use acid_core::robot::Robot;`; add `Engine::Robot(Robot)` and add `Robot` arms to every
  written-out match: `kind`, `is_delay`, `set` (same six-knob `EffectParams` as the vocoder arm), `process`,
  `is_silent`, `clear`, `take_line`, and `build_engine` (`EffectKind::Robot =>
  Some(Engine::Robot(Robot::new(sample_rate)))`). Extend `refresh_sample` so both `Engine::Vocoder(v)` and
  `Engine::Robot(r)` receive `set_sample` only when the slot's sample `Arc` pointer changes. Add the Robot engine
  build unit test beside the existing Vocoder build test at the bottom of `mixer.rs`.
- [ ] **Step 4: Add audio/no-alloc/persistence tests.**

  In `tests/mixer.rs`, add an integration test `robot_is_insert_only_and_vocodes_with_its_sample`: an inserted
  Robot slot in a strip with a sustained carrier renders non-silent output when fed a loaded sample and is silent
  when off; its output is distinct from a bypassed/dry strip. Also add `EffectKind::Robot` to any "new kind is
  insert-only" loop already in the file.
  In `tests/no_alloc.rs`, add a Robot slot rendering case beside the vocoder case: build a Robot slot, warm up
  `Mixer`, then render blocks with no allocation.
  In `tests/persist.rs`, add `SAVE_VERSION` stays 45 and a Robot sample-name save/restore round trip (reuse the
  existing vocoder sample test shape, setting the slot kind to `Robot` and checking it restores).
- [ ] **Step 5: Run tests and gates.**

  `cd rust && cargo test --workspace` (or at least `-p acid-core -p acid-app` now, full gate in Task 5),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 6: Commit.**

  `git add ... && git commit -m "add ROBOT effect kind and robot mixer engine"`

---

### Task 3: Robot face, tooltips, learn and live tests

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Create: `rust/crates/acid-app/tests/robot_live.rs`
- Test: `rust/crates/acid-app/tests/mixer_live.rs` (picker order/fit updates if pinned there)

**Interfaces:**
- Consumes: `EffectKind::Robot`, `EffectSlot` knobs 0/1/2, `ModSource`, `ui::open_vocoder_mod` and the existing
  `VocoderKnob`/`draw_vocoder_row` helpers; `tips::Control`.
- Produces: a one-page Robot row (`SOURCE` key in `extras[0]`, `MOD` door in `extras[1]`, `MIX`/`SHIFT` dials in
  knob cells 0/1 with the third cell blank, `ON` in the on rect), learn mapping for `EffectKnob` indices 0/1/2,
  four new `tips::Control` entries, and live tests.

- [ ] **Step 1: Add the tips entries.**

  In `ui/tips.rs` add four catalogue entries (in the vocoder section) with ASCII text:
  - `RobotSource`: title `ROBOT SOURCE`; what explains press cycles `DEVICE`/`SAMPLE` and contains the exact
    hint `dry spoken phrase` and `hold a chord`; mentions `DEVICE` with no key is `SELF`.
  - `RobotMix`: title `ROBOT MIX`; how much vocoded carrier against dry input.
  - `RobotShift`: title `ROBOT SHIFT`; moves the analyser bands up/down to place the robot formants.
  - `RobotMod`: title `ROBOT MOD`; door opens sample browser (`SAMPLE`) or sidechain card (`DEVICE`), and carries
    the exact hint `dry spoken phrase` and `hold a chord` (plus a lit/dark sentence matching the vocoder door).
  Use full matches; no `_` arm over the catalogue.
- [ ] **Step 2: Write failing live tests in `tests/robot_live.rs`.**

  Mirror `tests/vocoder_live.rs` helpers (`robot_cells`, `robot_panel` with both rows set to Robot and launch
  knobs, `three_track` sidechain panel). Pin:
  - **picker**: Robot is offered after Vocoder at index 13, picked from the picker into slot 0, and the picker card
    fits inside the smallest window (existing `mixer_live` test plus a Robot-position assertion).
  - **row captions**: both rows paint `MIX`, `SHIFT` once each and `DEVICE`/`MOD` on both; no `RELEASE`, no page
    key `1/2`, no routing toggle on the Robot row.
  - **knob writes**: dragging knob cell 0 changes slot knob 1 (`MIX`), cell 1 changes slot knob 2 (`SHIFT`), and
    the rack row stays independent; the third cell is inert.
  - **source key**: click cycles `DEVICE -> SAMPLE -> DEVICE`, writing slot knob 0 between 0.0 and 1.0 detents.
  - **mod door**: with `SAMPLE`, clicking opens `sample_browser.open` and sets `SampleDoor::Vocoder` target slot 0
    (the existing door seam is shared); with `DEVICE`, clicking opens `sidechain_picker`; `SELF` detail says
    `its own sound`.
  - **tooltip hint**: hover `SOURCE` and `MOD`; the painted words include `dry spoken phrase` and `hold a chord`.
  - **learn**: with `shared.performance` or learn active, picking `SOURCE`/`MIX`/`SHIFT` records
    `PerformanceTarget::EffectKnob { scope, index: 0|1|2 }`, and `MOD` is not learnable (no pick target).
  - **launch reset**: `set_kind(EffectKind::Robot)` from a slot holding another kind restores launch `[0.0, 0.9,
    0.5, 0.0, 0.0, 0.0]`.
- [ ] **Step 3: Run the new live tests to see them fail, then implement the row.**

  In `ui/mixer_panel.rs`:
  - Add `EffectKind::Robot` to the `draw_slot_row` full match, drawing through a shared helper with the existing
    `VocoderKnob` (`Source`, `Mix`, `Shift`) and the vocoder row's `SOURCE`/`MOD` logic. Keep one source of truth
    for the source cycling/door/detail code; do not copy `draw_vocoder_row` wholesale and do not use `_` arms over
    `EffectKind`. The Robot row has no page key and only `Mix`/`Shift` dials in cells 0/1.
  - Extend the learn overlay in `draw_band`: map Robot dial cells 0/1 to `EffectKnob` indices 1/2 (cell 2 is not a
    control), map Robot `extras[0]` to `EffectKnob` index 0 (`SOURCE`), and do not map the `MOD` door as a learn
    target. Mirror the Vocoder mapping.
  - Update `mixer_live.rs` pinned `EffectKind::ALL` order assertions to include Robot at index 13 as the last kind
    and confirm picker rows equal `EffectKind::ALL.len()`.
- [ ] **Step 4: Run live tests and gates.**

  `cd rust && cargo test -p acid-app --test robot_live --test mixer_live` then `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 5: Commit.**

  `git add ... && git commit -m "robot voice face, tooltips and live tests"`

---

### Task 4: Guide, pins and pictures

**Files:**
- Create: `docs/guide/src/34-the-robot-voice.md`
- Modify: `docs/guide/src/SUMMARY.md`, `25-the-effects.md`, `33-the-vocoder.md`, `24-the-mixer.md`,
  `20-reference.md`, `README.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`
- Create/retake: `docs/guide/src/img/robot-face.png`, `docs/guide/src/img/effect-picker.png`

**Interfaces:**
- Consumes: the shipped `ROBOT` face and `EffectKind` catalogue from Tasks 1–3; screenshot recipe in
  `docs/guide/src/img/README.md` and `AGENTS.md`.
- Produces: guide page 34, updated counts/pins, two current images with rows in `img/README.md`.

- [ ] **Step 1: Write `docs/guide/src/34-the-robot-voice.md`.**

  Cover, in the book's voice:
  - `ROBOT` is the simplified 70s robot-voice vocoder, the fourteenth kind, insert-only with no `SEND`/`INSERT`
    toggle and the slot's send knob as the insert's wet/dry mix, global rows a send return.
  - Face table: `SOURCE` key (`DEVICE`/`SAMPLE`; `DEVICE` with no key is `SELF`), `MIX`, `SHIFT`, `MOD`, `ON`;
    explain the fixed robot tuning (16 bands, faster attack/release, sharper band Q) and launch values.
  - **Classic robot voice setup**, numbered:
    1. Put `ROBOT` in a track slot on the synth you want to talk (the carrier) — e.g. a bright saw/pulse patch.
    2. Hold a chord or sustained note on that track; the carrier must sound continuously while the modulator
       moves.
    3. Best: click `SOURCE` until it reads `SAMPLE`, click `MOD`, and load a **dry spoken phrase** recording
       (WAV/MP3/FLAC/OGG/M4A) with pauses; the whole file loops, and `MIX`/`SHIFT` shape the result.
    4. Or `SOURCE=DEVICE`, click `MOD`, and pick another track carrying speech-like or rhythmic phrasing
       (`PRE`/`POST` and muted-source behavior as in page 33); `DEVICE` with no track is `SELF`.
    5. `SELF` is the fallback with nothing loaded: the carrier shapes itself into a metallic robot texture.
  - Learning/saving: `SOURCE`/`MIX`/`SHIFT` are `KNOB 1`–`KNOB 3` `EffectKnob` targets; `MOD` is a door;
    the sample name saves with the song and uses the vocoder sample store; `SAVE_VERSION` unchanged.
- [ ] **Step 2: Update cross-references, counts and pins.**

  - `SUMMARY.md`: add `34-the-robot-voice.md` after the vocoder in the appropriate Part II place.
  - `25-the-effects.md`: "one of thirteen kinds" → fourteen; heading `## The fourteen kinds`; add a `ROBOT` table
    row after `VOCODER`; add a `### ROBOT` section with a link to `34-the-robot-voice.md`; add `ROBOT` to the
    "no routing toggle" sentence with `PUMP`/`VOCODER`; add `ROBOT` to the resets-knobs exceptions.
  - `33-the-vocoder.md`: add a cross-reference line to `34-the-robot-voice.md` from the vocoder page.
  - `24-the-mixer.md`, `20-reference.md`, `README.md`: update any counts ("thirteen kinds") and kind lists
    ("... `AMP`, `VOCODER`") to include `ROBOT` after `VOCODER`; no claim should still say thirteen audio kinds.
  - `docs/guide/check.sh`: change the vocoder/fact pin `'the thirteen kinds one by one'` to `'the fourteen kinds
    one by one'`; add a Robot page fact block requiring `` '`ROBOT`' ``, `` '`SOURCE`' ``, `` '`MIX`' ``,
    `` '`SHIFT`' ``, `` '`MOD`' ``, `'dry spoken phrase'`, `'hold a chord'`, `'16 log-spaced bands'` (or the page's
    exact wording), `'img/robot-face.png'`; add a `gone_re 'thirteen kinds'` guard if not already covered.
- [ ] **Step 3: Take the pictures.**

  Follow `docs/guide/src/img/README.md` and `AGENTS.md`: `cargo build -p acid-app --bin takka-acid`, start a
  fresh `Xvfb :N -screen 0 2000x1400x24`, verify `DISPLAY=:N xdotool getdisplaygeometry` says `2000 1400` and the
  takka window is `1960x1340`, use a fresh `TAKKA_ACID_DATA_DIR`, drive with `xdotool` (coordinates doubled),
  park the pointer away before grabbing, `import -window <id>`.
  - Retake `effect-picker.png` with the 14-row picker in the pinned order (ROBOT after VOCODER).
  - Take `robot-face.png` showing a Robot slot in the mixer band (SOURCE key, MIX/SHIFT dials, MOD door, ON) at
    the design size, from a fresh data directory.
  - Update the corresponding rows and screenshot session log in `docs/guide/src/img/README.md` with date, display,
    data dir and click coordinates.
  - Kill the app and Xvfb by exact PID and confirm `pgrep -x takka-acid` and your display's Xvfb are gone.
- [ ] **Step 4: Run the book's gate.**

  `./docs/guide/check.sh` from the repo root — green. Also ensure image references exist.
- [ ] **Step 5: Commit.**

  `git add ... && git commit -m "guide: the robot voice and its setup"`

---

### Task 5: Full gates, branch review and Progress

**Files:**
- Modify: `plans/phase 48/01-robot-voice.md` (Progress and fixes)
- Possibly fix code/docs/tests from review findings.

**Interfaces:**
- Consumes: all prior task commits and the design doc's Goals/Non-goals.
- Produces: green gates, an independent read-only review record, and a current `## Progress`.

- [ ] **Step 1: Run the full gates.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  and from repo root `./docs/guide/check.sh`. Record any command failure and fix before proceeding.
- [ ] **Step 2: Dispatch a fresh-context read-only reviewer** (separate agent that wrote none of the branch),
  giving it the spec, this plan's **Files and Interfaces** and **Review Focus** blocks, and the branch diff against
  `main`. It answers: does the branch do what the plan says and only that; does it break an AGENTS.md convention;
  what is left untested and is that deliberate. The reviewer reports and does not edit.
- [ ] **Step 3: Act on findings** in the working tree, re-run the gates, commit fixes, and record in `## Progress`
  what the review found and what was done (including any finding declined, with the reason).
- [ ] **Step 4: Check no stray process** (`pgrep -x takka-acid || true` empty; no Xvfb you opened).
- [ ] **Step 5: Commit the Progress update** and report the branch ready for PR; do not push directly to `main`.

---

## Non-goals

- No change to the full `VOCODER` engine, its face or its two-page controls.
- No new DSP band bank, no new band-count/parameter knob.
- No bundled speech sample.
- No save-file field/version change, no new MIDI template row or learn target.
- No new device kind and no routing toggle for `ROBOT`.

## Progress

- [x] Task 1 — `acid-core` Robot engine. Added `effects/robot.rs` (`Robot` wrapping `Vocoder`, `ROBOT_ATTACK_MS = 8.0`, `ROBOT_RELEASE_MS = 25.0`, `ROBOT_Q = 6.0`, unnormalised `log_position` helper, `Effect` delegation) with 6 unit tests; `effects/mod.rs` declares `pub mod robot;` and `lib.rs` re-exports it. Ruling (supervisor): the stale "eight slot effects" comments now say "eleven insert/rack slot effects" in `effects/mod.rs` (11 modules) and "ten slot effects" in `lib.rs` (10 re-exports; `amp` is not re-exported). Gates: `cargo test -p acid-core`, `cargo check -p acid-core --all-targets`, `cargo clippy -p acid-core --all-targets -- -D warnings`, `cargo fmt --check` all green.
- [x] Task 2 — EffectKind, state, persistence, mixer wiring. Appended `EffectKind::Robot` at index 13 (`ALL` length 14, launch `[0.0, 0.9, 0.5, 0, 0, 0]`, `resets_knobs: true`, insert-only), `Engine::Robot(Robot)` in every mixer match, `refresh_sample` extended to both vocoders through the shared `refresh_engine_sample` pointer check, `sanitize_slot` Robot arm; `SAVE_VERSION` stays 45. Tests: catalogue/state unit tests, `a_robot_engine_builds_and_refreshes_its_sample`, mixer `robot_is_insert_only_and_vocodes_with_its_sample`, persist `a_robot_slot_and_its_sample_name_survive_save_and_load`, no-alloc Robot block. Minimal compile-required edits outside Task 2's listed Files (supervisor-approved): temporary `EffectKind::Robot` arm in `ui/mixer_panel.rs` calling `draw_vocoder_row` (TODO for Task 3's `draw_robot_row`) and `tests/mixer_live.rs` picker order/count pins updated to Robot at 13. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- [x] Task 3 — Robot face, tooltips, learn and live tests. Added `draw_robot_row` through the shared `draw_source_and_door` helper (one SOURCE cycle/MOD door/detail implementation) and the `ROBOT_DIALS` table, Robot learn mapping (cells 0/1 -> `EffectKnob` 1/2, `extras[0]` SOURCE -> `EffectKnob` 0, MOD door not learnable via written-out `extras_learn_target`), and four `tips::Control` entries (`RobotSource`/`RobotMix`/`RobotShift`/`RobotMod`) carrying `dry spoken phrase` and `hold a chord`; `tests/robot_live.rs` has 8 live tests (picker order/pick, row captions/knob writes/inert third cell, source cycle, MOD door sample/sidechain and SELF detail, setup-hint tooltips, learn, launch reset). `mixer_live.rs` picker/order/fit pins already had Robot at index 13 from Task 2. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Commit: `robot voice face, tooltips and live tests`.
- [x] Task 4 — Guide, pins and pictures. Added `docs/guide/src/34-the-robot-voice.md` (simplified 70s robot voice, face, fixed tuning, numbered classic setup with `dry spoken phrase`/`hold a chord`, learning/saving), cross-referenced from `25`/`24`/`33`, updated counts/lists and resets-knobs/routing sentences in `25`/`24`/`20`/`README.md`, added the robot pins and `thirteen kinds` guard in `docs/guide/check.sh`, retook `effect-picker.png` with 14 rows and added `robot-face.png`, logged the 2026-12-25 `Xvfb :500` session in `img/README.md`. Gates: `./docs/guide/check.sh` green; no Rust files changed. Commit: `guide: the robot voice and its setup`.
- [x] Task 5 — Full gates and branch review. Full gates green at HEAD `8516921`: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). Fresh-context read-only reviewer (`deepseek/deepseek-v4-pro:high`, wrote none of the branch) reviewed the full `main...HEAD` diff against the spec, plan Files/Interfaces/Global Constraints/Review Focus and AGENTS.md: **merge verdict OK — no blocking or should-fix findings**. It confirmed all Review Focus items tested (exhaustive matches compile-enforced, launch reset, DEVICE/no-key audibility, sample save/restore/refresh without per-block restart, real-hover tooltip hints, 0.65x picker fit and Robot at index 13, full guide setup/counts/pins/screenshots); the loose Task 2 "silent when off" wording resolves to the repo-wide insert bypass contract (`Engine` silence when off, slot OFF = dry bypass, documented on guide page 34). No code/docs fixes needed. Minor out-of-scope note only: pre-existing historical counts in `effects.rs`/`tips.rs` doc comments untouched (accurate history, outside diff). Review record: no stray app/Xvfb launched by Task 5; `Xvfb` none; pre-existing `target/release/takka-acid` PID 1523204 (started before Task 1) left untouched as it was not launched by this branch. Branch ready for PR; not pushed.
