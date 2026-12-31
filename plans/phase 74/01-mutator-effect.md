# The Mutator effect Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Add a `MUTATOR` effect kind — a stereo dual 24 dB/oct resonant low-pass filter with an envelope follower,
4-waveform LFO and VCA — over three knobs pages, widening effect slots to nine knobs and a mode byte with a save
migration.

**Architecture:** `acid_core::effects::mutator::Mutator` implements `Effect` over two `LadderFilter`s, an envelope
follower, a free-running LFO (right side inverted) and a VCA. `EffectParams` gains `mode: u8`, `MAX_KNOBS`/`FX_KNOBS`
move 6 → 9, and `SavedSlot` gains nine knobs (tolerant of old six-float arrays) and `mode` under `SAVE_VERSION` 59.
`EffectKind::Mutator` appends at index 14; `draw_slot_row` gains `draw_mutator_row` with a generalized `1/N` page
key, `ENV`/`GATE` key and `VCF`/`BOTH`/`VCA` destination cycle key. Guide page 41 and pictures move with it.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live panel tests, mdBook guide, Xvfb/xdotool/
ImageMagick for pictures.

**Spec:** [`docs/superpowers/specs/2026-12-31-mutator-effect-design.md`](../../docs/superpowers/specs/2026-12-31-mutator-effect-design.md)

## Global Constraints

- **Catalogue order:** `EffectKind::Mutator` is appended after `Robot` at index 14; `EffectKind::ALL` becomes length
  15; no existing kind's index moves. No `_` arm on a catalogue enum; no `==` on a catalogue enum.
- **Mutator captions, exact:** index 0 `CUTOFF`, 1 `RESO`, 2 `ENV SWP`, 3 `SENS`, 4 `ATTACK`, 5 `RELEASE`,
  6 `RATE`, 7 `LFO DEP`, 8 `WAVE`. Launch `[0.45, 0.35, 0.65, 0.5, 0.15, 0.15, 0.4, 0.25, 0.0]`. Switches
  `[Some(KindSwitch { on: "GATE", off: "ENV" }), None]`; the second key is the custom destination cycle key showing
  `VCF` / `BOTH` / `VCA` and stored in the slot's `mode` byte (`Destination::ALL` order). `resets_knobs: true`,
  `routable: true`, `is_midi: false`.
- **Engine constants, exact:** cutoff `MIN_CUTOFF_HZ = 30.0`, `MAX_CUTOFF_HZ = 12_000.0` (log); env sweep
  `MAX_ENV_SWEEP_OCTAVES = 4.0` bipolar (knob 0.5 = zero); LFO `MIN_LFO_HZ = 0.1`, `MAX_LFO_HZ = 100.0` (log);
  attack `MIN_ATTACK_MS = 1.0`, `MAX_ATTACK_MS = 2_000.0` (log); release `MIN_RELEASE_MS = 10.0`,
  `MAX_RELEASE_MS = 5_000.0` (log); sensitivity gain `MIN_SENS_GAIN = 0.5`, `MAX_SENS_GAIN = 64.0` (log);
  `MAX_LFO_OCTAVES = 4.0`. `Waveform::ALL = [Triangle, Square, RampUp, RampDown]`, labels `TRI`, `SQR`, `RAMP+`,
  `RAMP-`; `Destination::ALL = [Vcf, Both, Vca]`, labels `VCF`, `BOTH`, `VCA`. VCA is always in; the right side's
  LFO is always inverted; the envelope follower reads only its own input (no external sidechain).
- **Slot shape:** `acid_core::effect::MAX_KNOBS = 9`, `FX_KNOBS` follows; `EffectParams` gains `mode: u8`;
  `EffectSlot` gains `mode: AtomicU8` with `mode()`/`set_mode()`; `ResolvedSlot` carries nine knobs and mode with a
  `params()` helper; `SavedSlot.knobs: [f32; FX_KNOBS]` tolerant of a shorter array (pad `0.0`), `SavedSlot.mode: u8`
  after `switches` and before `sample`; `SAVE_VERSION = 59`. Old six-knob documents load with trailing zeros.
- **Paging:** existing two-page kinds keep the `1/2` caption and 1↔2 flip; `Mutator` paints `1/3`, `2/3`, `3/3`
  and cycles 1→2→3→1 in `extras[2]`. The page is a view, not saved or learnable, and resets to 1 on kind change.
- **Learning/automation:** all nine knobs are learnable/automatable through the existing `EffectKnob` indices 0–8;
  `ENV`/`GATE` is `EffectSwitch` index 0; the destination cycle key is not learnable. No new `PerformanceTarget`,
  no shipped template edit. Generic loops over `FX_KNOBS` cover 0–8.
- **Audio promises:** wet only; off is exact silence; `process` allocates nothing after `new`; insert folding and
  send routing unchanged; no layout change to the band.
- **Conventions:** all face text ASCII (no font glyphs); no allocation or lock on the audio path; guide and
  screenshots travel with code; `AGENTS.md` in full.
- **Gates after every code task:** `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; docs/picture task also runs
  `./docs/guide/check.sh`. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing before
  reporting complete.
- **Branch:** `phase-74-mutator` from `main`. Every task commits on the branch.

## Review Focus

- **Version-58 documents still open:** a slot with a six-float `knobs` array and no `mode` loads with its six values
  preserved, positions 6–8 zeroed and mode 0; the load stamps version 59; a file with version 60 is still refused.
  (`persist.rs`/`tests/persist.rs` Task 1 & 3.)
- **The stereo pair and gate are real:** `ENV`/`GATE` threshold is set by `SENS` (below-threshold quiet input closes
  the gate and is near-silent, `ENV` keeps it audible; above-threshold opens it); positive and negative `ENV SWP`
  move the cutoff in opposite directions; `Destination::Vcf`/`Vca`/`Both` route the LFO as named; the right side's
  LFO is inverted (square/depth 1 swaps left/right VCA levels and filter sweeps); resonance stays finite at 1.0;
  off writes exact silence; nothing allocates. (Task 2 engine tests, Task 3 no-alloc list.)
- **The third page and keys work on the face:** the page key cycles `1/3`→`2/3`→`3/3`→`1/3`; page 2 knobs write
  3–5 and page 3 knobs write 6–8; `ENV`/`GATE` flips switch 0; the destination key cycles mode 0→1→2→0 and paints
  `VCF`/`BOTH`/`VCA`; existing two-page kinds still read `1/2` and flip; a kind change resets page to 1.
  (Task 4 `mutator_live` tests; existing compressor/amp tests.)
- **Save/sanitize and reset:** a Mutator slot round-trips nine knobs, switch 0, mode and on; a bad mode clamps to
  `VCA` (2), NaN knobs fall back to launch, non-Mutator mode repairs to 0; picking `MUTATOR` from another kind
  resets all nine knobs, clears switches and resets mode to 0. (Task 3 state/persist tests.)
- **Learn, automation and captions:** `KNOB 1..9` reach `EffectKnob` indices 0–8 across the three pages; the
  destination key is not a learn target; automation catalogues offer nine knob targets; captions render complete
  and ASCII at the design and 0.65× sizes; the 15-row picker still fits the smallest window. (Task 3/4 tests.)

---

## Files and Interfaces

- Create `rust/crates/acid-core/src/effects/mutator.rs` — `Mutator`, `Waveform`, `Destination`, mapping helpers.
- Modify `rust/crates/acid-core/src/effects/mod.rs` — `pub mod mutator;`.
- Modify `rust/crates/acid-core/src/lib.rs` — re-export `mutator` alongside the other effects (`acid_core::mutator::…`).
- Modify `rust/crates/acid-core/src/effect.rs` — `MAX_KNOBS = 9`, `EffectParams.mode: u8`.
- Create `rust/crates/acid-core/tests/mutator.rs` — engine, mapping, waveform, no-alloc tests.
- Modify `rust/crates/acid-app/src/effects.rs` — catalogue padding to 9, `Mutator` entry, `snap_knob`, tests.
- Modify `rust/crates/acid-app/src/state.rs` — `EffectSlot` mode byte, `set_kind` reset, `play_routing`, tests.
- Modify `rust/crates/acid-app/src/persist.rs` — `SavedSlot` nine knobs + mode + tolerant deserializer,
  `SAVE_VERSION` 59, `sanitize_slot` mode handling, `saved_slot`/`apply_slot`, tests.
- Modify `rust/crates/acid-app/src/audio/mixer.rs` — `ResolvedSlot` nine knobs + mode + `params()`,
  `Engine::Mutator` in every written-out match, `build_engine`, unit test.
- Modify `rust/crates/acid-app/src/ui/mixer_panel.rs` — page key generalization, `draw_mutator_row`, `MutatorCell`,
  `draw_slot_row` arm, `extras_learn_target`, temporary plain-row arm in Task 3 replaced in Task 4.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — updated `MixEffectPage`, `MutatorEnvGate`, `MutatorDest` tips.
- Modify `rust/crates/acid-app/tests/mixer_live.rs` — picker counts/order, any pinned counts.
- Modify `rust/crates/acid-app/tests/mixer.rs` — wet-only/send/insert cases include Mutator; engine build.
- Modify `rust/crates/acid-app/tests/no_alloc.rs`, `rust/crates/acid-app/tests/automation.rs` — Mutator in the effect-kind list; nine-knob automation coverage.
- Create `rust/crates/acid-app/tests/mutator_live.rs` — live face, page, keys, learn and tip tests.
- Modify `rust/crates/acid-app/tests/persist.rs`, `tests/rack_recall.rs` — 9-knob + mode literals, migration and
  round-trip tests.
- Modify `rust/crates/acid-core/tests/amp.rs`, `rust/crates/acid-core/src/effects/robot.rs` (test helper) —
  `EffectParams { mode: 0, … }` and nine-knob literals where needed.
- Guide: create `docs/guide/src/41-the-mutator.md`; modify `docs/guide/src/SUMMARY.md`, `25-the-effects.md`,
  `24-the-mixer.md`, `20-reference.md`, `29-performance-templates.md`, `33-the-vocoder.md`,
  `34-the-robot-voice.md`, root `README.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`, new
  `docs/guide/src/img/mutator-face.png`, `mutator-face-page2.png`, `mutator-face-page3.png`, retaken
  `effect-picker.png`.

Interfaces later tasks rely on:

```rust
// acid-core/src/effects/mutator.rs
pub const MIN_CUTOFF_HZ: f32 = 30.0;
pub const MAX_CUTOFF_HZ: f32 = 12_000.0;
pub const MAX_ENV_SWEEP_OCTAVES: f32 = 4.0;
pub const MAX_LFO_OCTAVES: f32 = 4.0;
pub const MIN_LFO_HZ: f32 = 0.1;
pub const MAX_LFO_HZ: f32 = 100.0;
pub const MIN_ATTACK_MS: f32 = 1.0;
pub const MAX_ATTACK_MS: f32 = 2_000.0;
pub const MIN_RELEASE_MS: f32 = 10.0;
pub const MAX_RELEASE_MS: f32 = 5_000.0;
pub const MIN_SENS_GAIN: f32 = 0.5;
pub const MAX_SENS_GAIN: f32 = 64.0;

pub enum Waveform { Triangle, Square, RampUp, RampDown }
impl Waveform {
    pub const ALL: [Waveform; 4];
    pub fn index(self) -> usize;
    pub fn from_index(index: usize) -> Waveform;
    pub fn from_position(position: f32) -> Waveform;
    pub fn position(self) -> f32;
    pub fn label(self) -> &'static str;
    pub fn at(self, phase: f32) -> f32;
}

pub enum Destination { Vcf, Both, Vca }
impl Destination {
    pub const ALL: [Destination; 3];
    pub fn index(self) -> usize;
    pub fn from_index(index: usize) -> Destination;
    pub fn label(self) -> &'static str;
}

pub fn cutoff_hz(knob: f32) -> f32;
pub fn env_sweep_octaves(knob: f32) -> f32;
pub fn lfo_rate_hz(knob: f32) -> f32;
pub fn attack_ms(knob: f32) -> f32;
pub fn release_ms(knob: f32) -> f32;
pub fn sensitivity_gain(knob: f32) -> f32;

pub struct Mutator { /* two LadderFilters, follower, LFO phase, resolved params, quiet */ }
impl Mutator {
    pub fn new(sample_rate: f32) -> Self;
    pub fn set(&mut self, on: bool, knobs: [f32; MAX_KNOBS], switches: [bool; 2], destination: Destination);
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
    pub fn is_silent(&self) -> bool;
    pub fn clear(&mut self);
}
impl Effect for Mutator { /* delegates to the inherent methods */ }

// acid-core/src/effect.rs
pub const MAX_KNOBS: usize = 9;
pub struct EffectParams { pub on: bool, pub knobs: [f32; MAX_KNOBS], pub switches: [bool; 2], pub mode: u8 }

// acid-app/src/state.rs
impl EffectSlot {
    pub fn mode(&self) -> u8;
    pub fn set_mode(&self, mode: u8);
}

// acid-app/src/persist.rs
pub struct SavedSlot {
    /* … existing fields … */
    pub knobs: [f32; crate::state::FX_KNOBS],
    pub switches: [bool; 2],
    pub mode: u8,
    pub sample: Option<String>,
}
```

---

### Task 1: Widen effect slots to nine knobs and a mode byte

**Files:**
- Modify: `rust/crates/acid-core/src/effect.rs`, `rust/crates/acid-app/src/effects.rs`,
  `rust/crates/acid-app/src/state.rs`, `rust/crates/acid-app/src/audio/mixer.rs`,
  `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/rack_recall.rs`,
  `rust/crates/acid-core/src/effects/robot.rs`, `rust/crates/acid-core/tests/amp.rs`

**Interfaces:**
- Consumes: nothing new.
- Produces: `MAX_KNOBS = 9`; `EffectParams.mode: u8`; `FX_KNOBS = 9`; `EffectSlot::mode()/set_mode(u8)`;
  `ResolvedSlot` with `knobs: [f32; FX_KNOBS]`, `mode: u8`, `fn params(&self) -> EffectParams`;
  `SavedSlot { knobs: [f32; FX_KNOBS], mode: u8 }` with tolerant `deserialize_knobs`; `SAVE_VERSION = 59`.
  `EffectKind::ALL` stays length 14 in this task; no Mutator yet.

- [ ] **Step 1: Write the failing tests.**
  - In `effects.rs` unit tests, extend every pinned `knobs()`/`launch()` array for the 14 existing kinds to nine
    entries (three trailing `""` / `0.0`) and assert `EffectKind::ALL.len() == 14`, with `pump`, `amp`,
    `vocoder`, `robot` page counts still 1/2/2/1 and their first six values unchanged.
  - In `state.rs` tests add `a_slot_holds_nine_knobs_and_a_mode_byte`: `FX_KNOBS == 9`;
    `EffectSlot::new(EffectKind::Reverb).mode() == 0`; `set_mode(2)` reads back 2; knob(8) is 0.0.
  - In `tests/persist.rs` update `the_save_version_is_pinned_at_fifty_eight` to
    `the_save_version_is_pinned_at_fifty_nine` asserting `SAVE_VERSION == 59` and the saved text contains
    `"version": 59` (keep the field-order assertions). Update all `SavedSlot`/knob literals in `tests/persist.rs`
    and `tests/rack_recall.rs` to nine floats and `mode: 0`. Add
    `a_six_knob_slot_from_version_58_loads_with_zeros`: serialize `SavedState::default()` to a
    `serde_json::Value`, set `version` to 58, set `devices[0].mix.slots[0].knobs` to
    `[0.1, 0.2, 0.3, 0.0, 0.0, 0.0]`, remove `mode` from every slot object, write `state.json`, call
    `load_or_default`, and assert `version == SAVE_VERSION`, `slots[0].knobs[0..3]` are the three values,
    `slots[0].knobs[3..9]` are `0.0`, and `slots[0].mode == 0`. Also assert the current save writes a nine-element
    `knobs` array and `"mode": 0` for each slot.
  - Update `EffectParams` literals in `acid-core` (`robot.rs` test helper, `tests/amp.rs`) with `mode: 0` and
    nine-element knobs as needed.
- [ ] **Step 2: Run the failing tests.**
  `cd rust && cargo test -p acid-app --test persist a_six_knob_slot_from_version_58_loads_with_zeros` — expect
  failures because the fields/types are not widened yet.
- [ ] **Step 3: Widen the core contract.**
  - `effect.rs`: `MAX_KNOBS = 9`; add `pub mode: u8` to `EffectParams`; update doc comments ("six"/"two-page").
  - `effects.rs`: import `acid_core::effect::MAX_KNOBS`; change `knobs()` to `[&'static str; MAX_KNOBS]` and
    `launch()` to `[f32; MAX_KNOBS]`; pad all 14 catalogue entries' arrays with three trailing `""`/`0.0`.
    Keep `ALL: [EffectKind; 14]` in this task.
  - `state.rs`: add `mode: AtomicU8` to `EffectSlot` (initial 0), `mode()`/`set_mode(mode: u8)`; update docs.
  - `mixer.rs`: `ResolvedSlot { on, knobs: [f32; FX_KNOBS], switches, mode: u8 }`, add
    `fn params(&self) -> EffectParams { EffectParams { on: self.on, knobs: self.knobs, switches: self.switches, mode: self.mode } }`;
    `resolve_slot` fills knobs with `std::array::from_fn(|index| pick(ov.knobs[index], slot.knob(index)))` and
    `mode: slot.mode()`. Replace each `Engine::set` arm's repeated `EffectParams { … }` literal with
    `let mut params = slot.params();` (delay sets `params.knobs[0] = seconds;`) then `Effect::set(e, &params);`.
- [ ] **Step 4: Widen the save format.**
  - `persist.rs`: `SavedSlot.knobs` becomes `[f32; crate::state::FX_KNOBS]` with
    `#[serde(deserialize_with = "deserialize_knobs")]`; add `pub mode: u8` after `switches`, before `sample`;
    `SavedSlot::new` sets `mode: 0`; `saved_slot` fills knobs with `std::array::from_fn(|index| slot.knob(index))`
    and copies `mode: slot.mode()`; `apply_slot` loops over all nine knobs and calls `slot.set_mode(saved.mode)`.
    Add:
    ```rust
    fn deserialize_knobs<'de, D>(deserializer: D) -> Result<[f32; crate::state::FX_KNOBS], D::Error>
    where D: serde::Deserializer<'de> {
        let values = Vec::<f32>::deserialize(deserializer)?;
        let mut knobs = [0.0; crate::state::FX_KNOBS];
        for (slot, value) in knobs.iter_mut().zip(values) { *slot = value; }
        Ok(knobs)
    }
    ```
    Update `SAVE_VERSION` to 59 and its doc comment (`59` widened slot knobs to nine and added the slot mode byte).
    Update `SavedSlot`/`sanitize_slot` docs; `sanitize_slot`'s knob loop already walks all nine.
- [ ] **Step 5: Run tests and gates.**
  `cd rust && cargo test -p acid-app --test persist --test rack_recall`, then `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 6: Commit.**
  `git add … && git commit -m "widen effect slots to nine knobs and a mode byte"`

---

### Task 2: `acid-core` Mutator engine

**Files:**
- Create: `rust/crates/acid-core/src/effects/mutator.rs`
- Modify: `rust/crates/acid-core/src/effects/mod.rs`, `rust/crates/acid-core/src/lib.rs`
- Create: `rust/crates/acid-core/tests/mutator.rs`

**Interfaces:**
- Consumes: `Effect`, `EffectCtx`, `EffectParams`, `MAX_KNOBS` from `crate::effect`; `LadderFilter` from
  `crate::filter`; `SILENCE` from `crate::reverb`.
- Produces: the `Mutator`, `Waveform`, `Destination`, constants and mapping helpers listed in **Files and
  Interfaces**. Add `pub mod mutator;` in `effects/mod.rs` and `mutator` to the `pub use effects::{…}` in `lib.rs`
  so `acid_core::mutator::Mutator` resolves like `acid_core::robot::Robot`.

- [ ] **Step 1: Write the failing engine tests in `tests/mutator.rs`.**
  Helpers: `const RATE: f32 = 48_000.0;`, `const BLOCK: usize = 512;`, `fn defaults() -> [f32; MAX_KNOBS]`
  returning the launch array, `fn build(on, knobs, switches, destination) -> Mutator` that calls `set`, and
  `fn render(m, input) -> (Vec<f32>, Vec<f32>)`. Use `LadderFilter`-based audio on tone/impulse inputs. Pin:
  - `off_is_exact_silence`: `on = false`, 512 samples of a 0.5 sine → all-zero L/R and `is_silent()`.
  - `mappings_span_and_clamp`: `cutoff_hz(0)≈30`, `cutoff_hz(1)≈12_000`; `env_sweep_octaves(0)==-4.0`,
    `(0.5)==0.0`, `(1)==4.0`; `lfo_rate_hz(0)≈0.1`, `(1)≈100`; `attack_ms(0)==1`, `(1)==2000`;
    `release_ms(0)==10`, `(1)==5000`; `sensitivity_gain(0)==0.5`, `(1)==64`; out-of-range knobs clamp to the same
    ends (within 1e-4).
  - `cutoff_darkens_a_bright_tone`: 2 kHz sine, launch but `ENV SWP=0.5`, `LFO DEP=0`, `SENS=1.0`,
    `ATTACK=0`, `RELEASE=0`, `RESO=0`; compare settled RMS at cutoff knob 0.0 vs 0.9 — low is less than 0.2× high.
  - `env_sweep_is_bipolar`: loud tone, env sweep knob 0.85 vs 0.15 (other sweep controls off); positive sweep's
    high-frequency energy (sum of squared sample-to-sample differences after settling) is more than 2× negative's.
  - `gate_closes_below_the_sensitivity_threshold`: `SENS=0.5` (threshold ≈ 0.177 amplitude), quiet 0.05 tone for 8
    blocks: `GATE` peak < 0.01 × `ENV` peak, and `ENV` peak > 1e-3; loud 0.4 tone in `GATE` after settling is
    non-silent (> 0.01 peak) and within 2× of `ENV` peak.
  - `attack_and_release_shape_the_follower`: one block of 0.4 tone: short-attack peak > 2× long-attack peak;
    after four loud blocks then one near-silent (0.001 tone) block, long-release peak > 2× short-release peak.
  - `resonance_lifts_the_corner`: tone at the launch cutoff (~445 Hz), `ENV SWP=0.5`, `LFO DEP=0`;
    settled `RESO=0.95` RMS > 1.5× `RESO=0.05` RMS; a loud `RESO=1.0` block stays finite (no NaN/inf) and bounded.
  - `the_lfo_runs_the_right_side_inverted`: `WAVE=Square` (`Waveform::Square.position()`), `Destination::Vca`,
    `LFO DEP=1.0`, `RATE` giving ~3 Hz, `ENV SWP=0.5`, `SENS=1.0`, zero attack/release; render enough blocks to
    cover one period: the block in the first half has left RMS > 10× right RMS, and a block in the second half
    has right RMS > 10× left RMS.
  - `destination_selects_cutoff_vca_or_both`: square wave, depth 1, cutoff knob 0.15 (~70 Hz), 2 kHz tone,
    first half (LFO +1): `Vcf` left RMS > 2× right RMS and right is not silent (VCA env open on both); `Vca`
    keeps the filter dark — left RMS < 0.5× `Vcf`'s left RMS and right RMS < 0.01× left; `Both` left non-silent
    and right < 0.01× left.
  - `waveform_and_destination_catalogues`: `Waveform::ALL` order, ASCII labels `TRI`/`SQR`/`RAMP+`/`RAMP-`,
    `from_position`/`position` round-trip at 0, 1/3, 2/3, 1 (within 1e-6), `at(0.0)`/`at(0.5)` values consistent
    with the module docs; `Destination::ALL` order/labels; `from_index(200)` clamps to `Vca` and `Waveform`'s to
    `RampDown`.
  - `switching_off_clears_the_tail`: render a loud block, `set(on=false, …)`, render zeros (all zero), `set(on=true,
    …)`, render near-silent input — output starts from clean state, not a lingering filter/env tail.
  - `process_allocates_nothing`: with a counting global allocator in the test binary (pattern from
    `tests/ceazy_no_alloc.rs`), build and `set` a Mutator (on, launch knobs), warm up one block, then render 16
    blocks with the counter armed and assert 0 allocations.
- [ ] **Step 2: Run the failing tests.**
  `cd rust && cargo test -p acid-core mutator` — expect "module not found"/missing symbols.
- [ ] **Step 3: Implement `mutator.rs` and export it.**
  Implement the constants, `Waveform`, `Destination`, mapping helpers, `Mutator`, and `impl Effect for Mutator` as
  specified in the design and **Files and Interfaces**:
  - `new`: `sample_rate.max(1.0)`, two `LadderFilter::new(rate)`, off, `quiet = SILENT_RUN`, phase 0, env 0.
  - `set`: clear on the on→off transition; resolve all nine knobs through the helpers; `gate = switches[0]`;
    `wave = Waveform::from_position(knobs[8])`; update each filter's resonance in `set`.
  - `process`: per sample compute `drive = (|input| * sens_gain).min(1.0)`, gate/env target and attack/release
    smoothing; `lfo = wave.at(phase)` and `lfo_right = -lfo`; `env_octaves = env * env_sweep_octaves`; apply
    `± depth * MAX_LFO_OCTAVES * lfo` to cutoff for left/right when destination includes VCF (0 otherwise), clamp
    `MIN_CUTOFF_HZ .. 0.45*sr`, set both filter cutoffs, process both filters; VCA gains are `env`, multiplied by
    `1 - depth * (1 - 0.5*(±lfo + 1))` when destination includes VCA; write `out_l`/`out_r`; advance phase modulo
    1; update `quiet` from both outputs and input against `SILENCE`. Off fills zeros and sets `quiet = SILENT_RUN`.
  - `clear`: reset both filters, `env = 0`, `quiet = SILENT_RUN` (phase stays).
  - `Effect` impl delegates to inherent methods; `process` ignores `ctx` (no sidechain).
- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo test -p acid-core --test mutator`, then `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 5: Commit.**
  `git add … && git commit -m "add the Mutator filter/follower/LFO engine"`

---

### Task 3: Mutator kind — catalogue, state, persistence, mixer wiring

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs`, `rust/crates/acid-app/src/state.rs`,
  `rust/crates/acid-app/src/persist.rs`, `rust/crates/acid-app/src/audio/mixer.rs`
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (temporary plain-row arm, learn target, Task 4 replaces the
  row painter)
- Test: `rust/crates/acid-app/tests/mixer.rs`, `rust/crates/acid-app/tests/mixer_live.rs`,
  `rust/crates/acid-app/tests/no_alloc.rs`, `rust/crates/acid-app/tests/persist.rs`,
  `rust/crates/acid-app/tests/automation.rs`

**Interfaces:**
- Consumes: `acid_core::mutator::{Mutator, Destination, Waveform}` from Task 2; the nine-knob/mode slot shape from
  Task 1.
- Produces: `EffectKind::Mutator` at index 14 (`ALL: [EffectKind; 15]`), `Engine::Mutator(Mutator)`,
  `EffectSlot::play_routing` for Mutator, reset of knobs/switches/mode on `set_kind` for reset kinds, Mutator
  `sanitize_slot`, picker/no-alloc coverage. The Mutator row is drawn through `draw_plain_row` temporarily; Task 4
  replaces that arm with `draw_mutator_row`.

- [ ] **Step 1: Write the failing tests.**
  - `effects.rs` tests: pin index 14, label `MUTATOR`, exact 9 captions, `switches() == [Some(KindSwitch { on:
    "GATE", off: "ENV" }), None]`, launch, `knob_count() == 9`, `pages() == 3`, `!is_midi()`, `resets_knobs()`,
    `routable()`, `midi_setting(&on_slot) == None`, `says()` names all nine captions plus `ENV`, `GATE`, `VCF`,
    `BOTH`, `VCA`; `EffectKind::ALL.len() == 15`, `ALL.last() == Some(&EffectKind::Mutator)`,
    `from_index(200) == Mutator`; `snap_knob(8, v)` snaps to `Waveform` positions (0.0→0.0, 0.3→1/3, 0.8→2/3,
    1.0→1.0) while other indices return `v`.
  - `state.rs` tests: `picking_mutator_resets_nine_knobs_switches_and_mode`: a Delay slot with changed knobs,
    `switch(0) == true`, `mode() == 2`; `set_kind(EffectKind::Mutator)` → knobs == launch, `switch(0) == false`,
    `switch(1) == false`, `mode() == 0`; same reset for `Pump` (existing resets kinds now clear switches/mode);
    `EffectSlot::new(EffectKind::Mutator).play_routing()` follows its stored routing.
  - `persist.rs` tests: `the_mutator_slot_round_trips_nine_knobs_mode_and_switch`: set a slot to Mutator with
    knobs 0.1..0.9, mode 2, switch 0 true, on true → save → `load_or_default` → slots equal;
    `sanitize_clamps_mutator_mode_and_nan_knobs`: Mutator mode 200 → 2, knob 7 NaN → launch[7] (0.25); a Reverb
    slot with mode 1 → 0 after `sanitize`; add Mutator sanitize arm to existing `sanitize_clamps_a_wild_mix` shape
    if convenient.
  - `audio/mixer.rs` unit test: `a_mutator_engine_builds`: `build_engine(EffectKind::Mutator, 48_000.0, &mut [])`
    is `Some`, `kind() == Mutator`, `!is_delay()`.
  - `tests/mixer.rs`: add `EffectKind::Mutator` to the wet-only/send/insert test list (with launch knobs it
    renders non-silent under a PRE send and leaves the dry untouched when shut); add an integration test
    `mutator_is_routable_and_off_is_silent`: Mutator slot on in a strip renders non-silent, off renders silence.
  - `tests/mixer_live.rs`: update pinned picker counts/order: pitched track 15 kinds with Mutator last at 14;
    rack/DRUMS audio-only 12 kinds; `ALL.len() == 15`.
  - `tests/no_alloc.rs`: add `(EffectKind::Mutator, "a mutator in a slot")` to
    `every_effect_kind_allocates_nothing_in_the_mix_path` and set the slot on with launch knobs/mode.
  - `tests/automation.rs`: add `automation_catalogues_offer_nine_effect_knobs`: both a track catalogue
    (`Some((1, DeviceKind::Acid))`) and the rack catalogue (`None`) contain `EffectKnob`/`RackEffectKnob` indices
    `0..=8` for slot 0, and a lane targeting knob 8 writes the slot's `knob(8)`.
- [ ] **Step 2: Run the failing tests.**
  `cd rust && cargo test -p acid-app effects::tests --lib` and `cargo test -p acid-app --test persist mutator`.
- [ ] **Step 3: Wire the catalogue, state, persistence and mixer.**
  - `effects.rs`: import `acid_core::mutator::Waveform` for the `snap_knob` detent. Add the `Mutator` entry after
    `Robot` with exact label/captions/switches/launch/says; `ALL: [EffectKind; 15]`; add
    `EffectKind::Mutator => None` to `midi_setting`; add
    `EffectKind::Mutator => match index { 8 => Waveform::from_position(value).position(), _ => value }` to
    `snap_knob`; update reset doc comment to include `MUTATOR`; update tests.
  - `state.rs`: `play_routing` add `EffectKind::Mutator` to the group that returns `self.routing()`. In
    `set_kind`'s reset branch, also reset `switches` to `[false, false]` and `mode` to 0, and update its doc.
  - `persist.rs`: import `acid_core::mutator::Destination`; in `sanitize_slot`, take the saved mode before the
    match (`let raw_mode = slot.mode; slot.mode = 0;`) and add `EffectKind::Mutator => { slot.mode =
    Destination::from_index(usize::from(raw_mode)).index() as u8; }`; leave every other arm's body unchanged.
    `saved_slot`/`apply_slot` already carry mode from Task 1.
  - `audio/mixer.rs`: `use acid_core::mutator::Mutator;`; add `Engine::Mutator(Mutator)` and arms to every
    written-out match (`kind`, `is_delay`, `set` using `let params = slot.params(); Effect::set(e, &params);`,
    `refresh_sample` no-op, `process` delegating through `Effect::process` with `ctx`, `is_silent`, `clear`,
    `build_engine` → `Some(Engine::Mutator(Mutator::new(sample_rate)))`); update any other exhaustive match the
    compiler reports. Add the build test.
  - `ui/mixer_panel.rs`: add `crate::effects::EffectKind::Mutator => draw_plain_row(ui, state, rects, effect,
    effect.kind(), slot, row, scope, control, page, key, scale, palette),` in `draw_slot_row` with a comment that
    Task 4 replaces it; in `extras_learn_target` add `EffectKind::Mutator => match index { 0 =>
    Some(effect_switch_target(scope, 0)), _ => None }`. No `_` arm spanning the catalogue.
- [ ] **Step 4: Run tests and gates.**
  `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.
- [ ] **Step 5: Commit.**
  `git add … && git commit -m "add MUTATOR effect kind and mixer wiring"`

---

### Task 4: Mutator face, tooltips and live tests

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`, `rust/crates/acid-app/src/ui/tips.rs`
- Create: `rust/crates/acid-app/tests/mutator_live.rs`
- Test: `rust/crates/acid-app/src/ui/tips.rs` unit tests

**Interfaces:**
- Consumes: `EffectKind::Mutator`, `EffectSlot::mode()/set_mode()`, `Destination`, `Waveform`, existing
  `page_key`/`knob_cell`/`bool_key`/`paint_key` helpers and `tips::Control`.
- Produces: `draw_mutator_row` (page cells + `ENV`/`GATE` in `extras[0]`, destination cycle key in `extras[1]`,
  page key in `extras[2]`, `ON`), `MutatorCell` with wave snapping/signed env-sweep text, generalized `page_key`,
  tips `MutatorEnvGate`, `MutatorDest`, updated `MixEffectPage`; live tests.

- [ ] **Step 1: Add the tips entries.**
  In `ui/tips.rs`:
  - Update `MixEffectPage` to: `title: "EFFECT PAGE"`, what explains stepping through three-knob pages with
    wrapping, `1/2` for two-page kinds, `1/3`/`2/3`/`3/3` for a three-page one, page is a view not saved/learnable,
    resets to page 1 on kind change.
  - Add `MutatorEnvGate => Tip { title: "MUTATOR ENV/GATE", what: "Whether the envelope follower follows the
    sound's level (ENV) or switches fully on when it crosses the sensitivity threshold (GATE), shaping both the
    filter sweep and the VCA.", shortcut: None }`.
  - Add `MutatorDest => Tip { title: "MUTATOR LFO DEST", what: "Press to cycle where the LFO goes: VCF sweeps the
    filter cutoff, VCA swells the level for tremolo and stereo panning, and BOTH does both.", shortcut: None }`.
  Add a unit test asserting the three tips contain their key words (`ENV`, `GATE`, `sensitivity`; `VCF`, `BOTH`,
  `VCA`; `1/3`, `2/3`, `3/3`). No `_` arm over `Control` where a match is written out.
- [ ] **Step 2: Write the failing live tests in `tests/mutator_live.rs`.**
  Use the existing test harness (`common::{screen, design_screen, run_frame, click_in, painted_text,
  painted_text_rects, hover}`, `mixer_panel::band_rects`, `PanelState`, `SharedState`) and helpers modelled on
  `robot_live.rs`/`mixer_live.rs`: a `mutator_panel()` with slot 0 (and optionally slot 1/rack row) set to
  `EffectKind::Mutator`, on, launch knobs, and a `row_captions` filter scoped to the slot row's cell. Pin:
  - `the_mutator_row_shows_three_pages_and_cycles_the_page_key`: page 1 paints `CUTOFF`, `RESO`, `ENV SWP`, `ENV`,
    `VCF`, `1/3`, `ON`, and `SEND` routing on the track row; page 2 click on `extras[2]` paints `SENS`, `ATTACK`,
    `RELEASE`, `2/3` and hides page 1 captions; page 3 paints `RATE`, `LFO DEP`, `WAVE`, `3/3`; a fourth click
    returns to `1/3`; dragging the page-2 middle cell writes knob 4 and page-3 cells write knobs 6, 7 and 8 while
    leaving the other page's knobs untouched; the `ENV`/`VCF`/`ON` keys keep their positions on every page.
  - `the_mutator_keys_write_gate_and_cycle_destination`: clicking `extras[0]` flips `switch(0)` and the word
    `ENV`↔`GATE`; clicking `extras[1]` advances `mode()` 0→1→2→0 with painted `VCF`→`BOTH`→`VCA`→`VCF`; a second
    slot's switch/mode stay untouched; clicking `ON` toggles `is_on()`; with learn active the destination click
    changes nothing (same guard as other keys).
  - `picking_mutator_resets_its_launch_controls_and_page`: start from a slot holding another kind with changed
    knobs, switch 0 true and mode 2; open the picker from the heading, click the `MUTATOR` row (index 14); assert
    knobs equal `EffectKind::Mutator.launch()`, `switch(0) == false`, `mode() == 0`, and the row paints page 1
    (`1/3`). Also change a Mutator slot to page 3, pick another kind and back to Mutator, and assert page 1 again.
  - `every_mutator_knob_is_learnable_and_the_destination_is_not`: set `panel.learn = ui::learn::Step::Choosing`;
    on page 1 clicking knob cells records/teaches `PerformanceTarget::EffectKnob` indices 0, 1, 2 for the track
    slot's scope; use `panel.set_effect_page(key, EffectKind::Mutator, 2|3)` between separate learn sessions to
    check indices 3–5 and 6–8; clicking `extras[0]` teaches `EffectSwitch { index: 0 }`; clicking `extras[1]`
    records no target and does not change `mode()`.
  - `the_mutator_keys_and_pages_explain_themselves`: hover `extras[0]` paints `MUTATOR ENV/GATE`, `ENV`, `GATE`,
    `sensitivity`; hover `extras[1]` paints `MUTATOR LFO DEST`, `VCF`, `BOTH`, `VCA`; hover `extras[2]` paints
    `EFFECT PAGE`, `1/3`, `2/3`, `3/3`; hover the heading paints `Now MUTATOR.` and the `says()` sentence.
  - `the_mutator_captions_fit_at_the_smallest_window`: at `scale = 0.65` render pages 1–3 through `run_frame_at`
    and assert each page's three captions appear in full (no `…`), plus `1/3`/`2/3`/`3/3`.
- [ ] **Step 3: Run the failing live tests.**
  `cd rust && cargo test -p acid-app --test mutator_live` — expect failures before the row is drawn.
- [ ] **Step 4: Implement the row and page key.**
  In `ui/mixer_panel.rs`:
  - Generalize `page_key`: compute `pages = kind.pages().max(1)`; caption `"1/2"` when `pages == 2`, else
    `format!("{page}/{pages}")`; paint lit when `page > 1`; click advances to `if page >= pages { 1 } else { page
    + 1 }` via `state.set_effect_page(key, kind, next)` (guarded by `!learn::active`). Keep two-page kinds reading
    `1/2` and flipping.
  - Add `MutatorCell` (`get`/`set`/`range` `(0,1)`, `snap` = `EffectKind::Mutator.snap_knob(index, value)`,
    `value_text`: index 2 signed percent `{:+.0}%` from `value*2-1`; index 8 `Waveform::from_position(value).label()`;
    others percent).
  - Add `draw_mutator_row` as specified: captions from `EffectKind::Mutator.knobs()` for the current page;
    `knob_cell` with IDs `("mix-mutator-knob", slot, index, global)`, target `effect_knob_target(scope, index)`,
    section `control`; `extras[2]` `page_key`; `extras[0]` `bool_key` with `ENV`/`GATE` words from
    `kind.switches()[0]` and `tips::Control::MutatorEnvGate`, target `effect_switch_target(scope, 0)`; `extras[1]`
    destination key: interact, `paint_key` with `Destination::from_index(mode).label()`, lit `true`,
    `tips::hover(... MutatorDest)`, click advances mode wrapping `(index + 1) % Destination::ALL.len()` and
    `state.dirty = true`; `ON` with `bool_key` and `mix-mutator-on` id. Replace the temporary arm in
    `draw_slot_row` with `draw_mutator_row`. `extras_learn_target` stays as Task 3 wrote it.
- [ ] **Step 5: Run live tests and gates.**
  `cd rust && cargo test -p acid-app --test mutator_live --test mixer_live`, then
  `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.
- [ ] **Step 6: Commit.**
  `git add … && git commit -m "mutator face, page key, tooltips and live tests"`

---

### Task 5: Guide, pins and pictures

**Files:**
- Create: `docs/guide/src/41-the-mutator.md`
- Modify: `docs/guide/src/SUMMARY.md`, `docs/guide/src/25-the-effects.md`, `docs/guide/src/24-the-mixer.md`,
  `docs/guide/src/20-reference.md`, `docs/guide/src/29-performance-templates.md`,
  `docs/guide/src/33-the-vocoder.md`, `docs/guide/src/34-the-robot-voice.md`, root `README.md`,
  `docs/guide/check.sh`, `docs/guide/src/img/README.md`
- Create: `docs/guide/src/img/mutator-face.png`, `docs/guide/src/img/mutator-face-page2.png`,
  `docs/guide/src/img/mutator-face-page3.png`
- Retake: `docs/guide/src/img/effect-picker.png`

**Interfaces:**
- Consumes: the finished Mutator face/kind; the project screenshot recipe in `AGENTS.md` and
  `docs/guide/src/img/README.md`.
- Produces: guide page 41, updated counts/kind lists/knob-target counts/pins, the three Mutator pictures and the
  fifteen-row picker picture, all recorded in `img/README.md`.

- [ ] **Step 1: Write the new page and update the guide text.**
  - `41-the-mutator.md`: title `The Mutator`; what it is (Behringer Mutator / Mutronics Mutator clone: stereo pair
    of 24 dB/oct resonant low-pass filters, envelope follower, 4-waveform LFO, VCA; wet-only, `SEND` or `INSERT`);
    the three-page control table:
    - page 1 `CUTOFF`, `RESO`, `ENV SWP` (bipolar: left negative, centre zero, right positive)
    - page 2 `SENS`, `ATTACK`, `RELEASE`
    - page 3 `RATE`, `LFO DEP`, `WAVE` (`TRI`, `SQR`, `RAMP+`, `RAMP-`)
    - keys: `ENV`/`GATE`, destination key cycling `VCF` → `BOTH` → `VCA`, page key `1/3`/`2/3`/`3/3`, `ON`,
      `SEND`/`INSERT` routing; explain the stereo right-side LFO inversion, VCA always in, no EXT sidechain this
      round, launch/reset, learning/saving (knobs 1–9 and switch 1 learnable on `TRACK FX`/`GLOBAL FX` rows;
      destination key and page key not learnable; generic templates still address knobs 1–3), and the save version
      59 widening with old six-knob slots loading.
  - Update `25-the-effects.md`: fifteen kinds; "the fifteen kinds one by one" wherever the phrase is; add
    `MUTATOR` row to the table (`CUTOFF`, `RESO`, `ENV SWP` · `SENS`, `ATTACK`, `RELEASE` · `RATE`, `LFO DEP`,
    `WAVE` over three pages | `ENV`/`GATE`, `VCF`/`BOTH`/`VCA`, `1/3`); explain the `1/3` page key and link to
    page 41; update `KNOB 1..6`/six-knob language to `KNOB 1..9`/nine-knob and saved mode byte; keep the existing
    two-page `AMP`/`COMPRESSOR`/`VOCODER` facts and the `1/2` key statements pinned by `check.sh`.
  - Update `24-the-mixer.md` (fifteen kinds, `MUTATOR` in list/table, three-page key note, reset list includes
    `MUTATOR`), `20-reference.md` (nine knobs/slot, twelve audio kinds + 15-row picker, `MUTATOR` row and its
    keys/`1/3` key), `29-performance-templates.md` (`KNOB 1..9`, slot's nine knobs), `33-the-vocoder.md`
    (`KNOB 1` through `KNOB 9` capacity, its six controls unchanged), `34-the-robot-voice.md` (`KNOB 4` through
    `KNOB 9` are inert; `MUTATOR` is a new kind), and root `README.md` (fifteen kinds, add Mutator to the list).
  - Add `41-the-mutator.md` to `SUMMARY.md` under Part II; add a cross-reference from `25-the-effects.md` and
    `24-the-mixer.md`.
- [ ] **Step 2: Update `docs/guide/check.sh` pins.**
  Update the changed pinned strings (`'the fifteen kinds one by one'`, `KNOB 1` through `KNOB 9` on page 33, any
  fifteen-kind wording in the 25-effects pin block) and add guarded facts for page 41 (`MUTATOR`, `CUTOFF`, `RESO`,
  `ENV SWP`, `SENS`, `ATTACK`, `RELEASE`, `RATE`, `LFO DEP`, `WAVE`, `ENV`, `GATE`, `VCF`, `BOTH`, `VCA`, `1/3`,
  `2/3`, `3/3`, `SEND`, `INSERT`, `SAVE_VERSION`/version 59, `img/mutator-face.png`, `img/mutator-face-page2.png`,
  `img/mutator-face-page3.png`). Add a `gone_re`/`gone` guard against "fourteen kinds" returning if it is not
  caught by existing patterns.
- [ ] **Step 3: Take the pictures.**
  Follow the AGENTS.md screenshot recipe exactly, on a fresh Xvfb display confirmed `2000 1400` with
  `xdotool getdisplaygeometry`, window `1960x1340`, fresh `TAKKA_ACID_DATA_DIR` per session, pointer parked at
  1990,1390 before grabs, `import -window <id>` uncropped. Derive click coordinates from a throwaway
  `examples/print_rects.rs` over `layout::mixer_areas`, `mixer_panel::band_rects`, `effect_picker::{picker_rect,
  picker_rows}`, doubled for 2× — do not hardcode guessed coordinates or reuse the old phase-73 session numbers.
  - `mutator-face.png`: `MIX`, `TRACK` slot 1 heading, picker row `MUTATOR` (15th row); page 1 with `CUTOFF`,
    `RESO`, `ENV SWP`, `ENV`, `VCF`, `1/3`.
  - `mutator-face-page2.png` and `mutator-face-page3.png`: click the page key (`band_rects` `extras[2]`) once and
    twice, showing `SENS`/`ATTACK`/`RELEASE`/`2/3` and `RATE`/`LFO DEP`/`WAVE`/`3/3`.
  - `effect-picker.png`: retake `MIX`, `TRACK` slot 1 heading, showing all fifteen rows ending `MUTATOR`.
  Update `docs/guide/src/img/README.md`: add rows for the three Mutator pictures, update the `effect-picker.png`
  row and session note (date, display, window geometry, data directories, derived click coords, kill-by-PID).
  Kill the app and Xvfb by exact PID; confirm `pgrep -x takka-acid` and `pgrep -a Xvfb` show nothing you started.
- [ ] **Step 4: Run the guide check and gates.**
  `./docs/guide/check.sh` from the repo root, then `cd rust && cargo nextest run --workspace`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 5: Commit.**
  `git add … && git commit -m "document the Mutator effect and its three-page face"`

---

### Task 6: Full gates and branch review

**Files:** none directly; update this plan's `## Progress`.

**Interfaces:**
- Consumes: Tasks 1–5, all committed on `phase-74-mutator`.
- Produces: a green branch and a recorded read-only review against `main`.

- [ ] **Step 1: Run all gates from a clean tree.**
  `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, then `./docs/guide/check.sh` from the repo root; confirm `pgrep -x takka-acid` is empty.
- [ ] **Step 2: Dispatch a fresh read-only reviewer.**
  Give the reviewer this plan's **Files and Interfaces** and **Global Constraints**, the design spec path, and the
  branch diff against `main` (not session history). It reports findings; `AGENTS.md`'s review questions apply
  (scope, conventions, untested gaps). No executor self-review.
- [ ] **Step 3: Act on findings and record in `## Progress`.**
  Apply or record each finding (including disagreements and why), rerun the gates, commit, and write the progress
  line. Do not open the PR until the review is back and acted on.

## Non-goals

- No external/sidechain envelope source (`EXT`), no `LINK IN/OUT`, `LINK NORMAL/INVERT`, or `VCA IN/OUT` keys, no
  self-oscillation runaway, no fourth knob page, no new `PerformanceTarget`, no shipped template edit, no band
  layout change, no new device kind, no change to default slots or existing effect audio.

## Progress

- [x] Task 1 — widen effect slots to nine knobs and a mode byte. (gates green: nextest 3428 passed, clippy, fmt; `SAVE_VERSION` 59 with six-knob load test.)
- [x] Task 2 — `acid-core` Mutator engine. (13 engine/mapping/waveform/no-alloc tests in `tests/mutator.rs`; gates green: nextest 3441 passed, clippy, fmt.)
- [x] Task 3 — Mutator kind: catalogue, state, persistence, mixer wiring. (index 14 / `ALL` 15, catalogue + snap tests, reset switches/mode on `set_kind`, Mutator `sanitize_slot` mode clamp, `Engine::Mutator`, temporary `draw_plain_row` and `extras_learn_target` arms, picker/no-alloc/automation coverage; gates green: nextest 3449 passed, clippy, fmt.)
- [x] Task 4 — Mutator face, tooltips and live tests. (generalized `page_key` for 1/2 vs 1/N; `draw_mutator_row` with `MutatorCell` wave snapping and signed `ENV SWP`, `ENV`/`GATE` and destination cycle keys, page key in `extras[2]`; `MutatorEnvGate`/`MutatorDest` tips and updated `MixEffectPage`; 6 live tests in `tests/mutator_live.rs` + tips unit test; gates green: nextest 3456 passed, clippy, fmt.)
- [x] Task 5 — guide, pins and pictures. (new page 41 with the three-page face, keys, stereo/follower/LFO behaviour, launch/reset, learning and save version 59; fifteen-kind wording in 24/25/20/README, nine-knob targets in 25/29/33/34, Updated `check.sh` pins for page 41 and fifteen kinds; retaken `effect-picker.png` with fifteen rows and new `mutator-face.png`, `mutator-face-page2.png`, `mutator-face-page3.png` from fresh `Xvfb :91`/`:92` (`2000 1400`, window `1960x1340`) with derived rects; guide check green, nextest 3456 passed, clippy, fmt.)
- [x] Task 6 — full gates and branch review. (First read-only review read the branch tree because its harness had no shell/git; findings acted: added `mutator_cell_value_text_reads_env_sweep_signed_and_wave_by_label` in `mixer_panel.rs`; fixed stale six-knob comments in `performance.rs`, `ui/mod.rs`, `mixer_panel.rs`; pinned `switches < mode < sample` in `tests/persist.rs`. Finding 4 (new `drag_knob` copy in `mutator_live.rs`) stands: it mirrors the pre-existing per-file helpers (`mixer_live`, `vocoder_live`, `robot_live`) and consolidating into `tests/common/mod.rs` would touch three unrelated test files; deferred to a harness tidy-up. Fresh reviewer read the generated branch diff `/tmp/phase74-diff.txt`: verdict **OK with notes**, no blockers or should-fix; its P2 note that `tests/mixer.rs` still said "four" was fixed, while the remaining notes were plan-prescribed (`snap_knob`/`MutatorCell` index literals, the recorded `drag_knob` copy, the "new fifteenth kind" wording) and the two out-of-Files touches (`demo/authoring.rs`, `tests/performance.rs`) were mechanical nine-knob compile fixes. Final gates: `cargo nextest run --workspace` (3457 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green; `pgrep -x takka-acid` empty. PR: #123.)
- Merged `origin/main` (Phase 73, PR #122) into `phase-74-mutator`: the only conflict was the two append-only pin blocks at the end of `docs/guide/check.sh`, resolved by keeping both; post-merge gates green: nextest 3463 passed, 1 skipped, clippy, fmt, guide check.
