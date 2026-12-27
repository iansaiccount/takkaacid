# Pitch-preserving `STRETCH` for the pitched sample players — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a MIDI-learnable `STRETCH` toggle to `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` that makes keyboard pitch
and duration independent: with `STRETCH` on, keyboard/`TUNING`/`TRANS`/glide/LFO set pitch while session tempo sets
duration relative to the `130` BPM launch tempo (a 1/16th sample stays a 1/16th), using a pure-Rust per-voice
WSOLA/granular engine behind a drop-in `LiveStretch` seam.

**Architecture:** `acid-core` gains `live_stretch` (`SampleWindow`, `LiveStretch`, `Wsola`, `tempo_speed`). `Voice`'s sample
source can pull from a per-voice engine when a note was struck with `STRETCH` on; machines pass tempo and the note-on mode
through `VoicePool`. `acid-app` adds one generic `stretch` atomic, a shared sample-stretch control/learn target, save v50
fields, renderer wiring, face keys on the three faces, and the docs/screenshots.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), pure Rust standard library for the live
engine (no new crates), egui live-panel tests, `no_alloc` allocator tests.

**Spec:** `docs/superpowers/specs/2026-12-27-pitched-sample-stretch-design.md`

## Global Constraints

- With `STRETCH` off, sound, timing, saves and behaviour are unchanged. With `STRETCH` on: duration = source span /
  `tempo_speed`, `tempo_speed = clamp_bpm(bpm) / timing::DEFAULT_BPM` (`130`), pitch ratio = `Voice`'s existing
  `hz / root_hz` (keyboard as the machine applies it, `TUNING`, `TRANS`, glide, pitch LFO). Duration and pitch are
  independent. A sample that is a 1/16th at 130 BPM stays a 1/16th at every tempo.
- `STRETCH` is sampled at note-on: a sounding note keeps the mode it was struck with; live tempo and live pitch
  (glide/LFO/automated `TUNING`) changes continue to apply to that stretched voice. `RE-PLAYER` `REPITCH` off + `STRETCH`
  on keeps keys at root pitch while duration still follows tempo.
- No heap allocation, lock, decode or C++ call on the audio path after construction. Engine workspaces are allocated
  when machines/voices are built off the audio callback; `reset`/`next_sample` allocate nothing. Prove with `no_alloc`.
- The live engine is behind one trait (`LiveStretch`) with per-sample controls, in its own module independent of
  sampler/UI/state code, so a future pure-Rust Signalsmith engine, C++ streaming or CHOPPER path can drop in later.
  This round implements only WSOLA; no `LIVE-Q`/`HI-Q` control, no new crate/dependency, no CHOPPER change.
- One catalogue per control; no `_` arm on a catalogue enum; no `==` on a catalogue; one pitch mapping (never duplicate
  `hz / root_hz`); one shared sample-source position/loop/fade mapping for tape and stretch paths.
- `STRETCH` is MIDI-learnable (player ruling): one shared device-scoped toggle target `PerformanceTarget::Stretch
  { device }` valid on all three sample-player faces, saved-target variant appended after existing bytes, shipped
  templates unchanged. `SavedSampler.stretch` and `SavedRePlayer.stretch` appended with `#[serde(default)]`,
  `SAVE_VERSION` `49 → 50`, v49 documents open with `STRETCH` off.
- Faces are ASCII only, no font glyphs; layout derived from geometry constants and tested through real `draw_panel`
  frames. Guide pages, `docs/guide/check.sh` pins/gone guards and affected screenshots travel with the code.
- Gates after every Rust task, from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Docs-only tasks run `./docs/guide/check.sh` when the guide moved; kill any `takka-acid`/`Xvfb` you launch.
- Never push to `main`: branch `sample-player-stretch`, PR at the end after review.

## Review Focus

- **Tempo/pitch independence:** raising tempo shortens a stretched sample at the same pitch; raising keyboard pitch
  raises pitch with the same duration; a 1/16th at 130 BPM stays a 1/16th; `STRETCH` off matches today's tape output.
- **Sounding-note changes:** a note struck with `STRETCH` on keeps its mode if the toggle flips, follows a live tempo
  change from its current source position without a jump or repitch, and tracks glide/LFO/automated `TUNING` at audio
  rate without stepping.
- **One-shots vs loops:** a one-shot finishes at the expected scaled duration with its tail drained and no click; a
  sustain loop wraps with the existing 10 ms source-domain fade and never goes silent/finished; `START` offset regions and
  very short samples behave.
- **Audio path and algorithm swap:** 25 blocks of a stretching chord allocate zero Rust memory; all 10 voices have
  preallocated workspaces; `LiveStretch` stays a seam another engine can implement without editing sampler machines.
- **Save/learn/face:** v49 sampler/replayer opens with `STRETCH` off; v50 round-trips true; `PerformanceTarget::Stretch`
  toggles from a learned CC/note on press edge and no shipped template binds it; three face keys fit/do not overlap and
  mark dirty; `RE-PLAYER` `REPITCH`/`STRETCH` combinations follow the rule.

## Files and Interfaces

- Create `rust/crates/acid-core/src/live_stretch.rs`:
  ```rust
  pub fn tempo_speed(bpm: f32) -> f32;
  pub struct SampleWindow<'a> { pub sample: &'a [f32], pub region: Region, pub fade: f32 }
  impl<'a> SampleWindow<'a> {
      pub fn new(sample: &'a [f32], region: Region, fade: f32) -> Self;
      pub fn span(&self) -> f64;
      pub fn is_looped(&self) -> bool;
      pub fn read(&self, position: f64) -> Option<f32>;
  }
  pub struct StretchSample { pub sample: f32, pub finished: bool }
  pub trait LiveStretch {
      fn reset(&mut self);
      fn next_sample(&mut self, source: &SampleWindow<'_>, tempo_speed: f32, pitch_ratio: f32) -> StretchSample;
  }
  pub struct Wsola { /* preallocated grains/windows */ }
  impl Wsola { pub fn new(sample_rate: f32) -> Self; }
  impl LiveStretch for Wsola { /* ... */ }
  ```
- Modify `rust/crates/acid-core/src/lib.rs` — `pub mod live_stretch;`.
- Modify `rust/crates/acid-core/src/voice.rs` — `Voice::set_stretch(&mut self, on: bool)`,
  `Voice::set_tempo_speed(&mut self, tempo_speed: f32)`, note-on snapshot and per-sample engine pull; sample tape read
  shares `SampleWindow` mapping.
- Modify `rust/crates/acid-core/src/voice_pool.rs` — `set_stretch`, `set_tempo_speed`.
- Modify `rust/crates/acid-core/src/sampler.rs` — `SamplerMachine::set_stretch`, `SamplerMachine::set_bpm`,
  `Sampler::set_stretch`, `PolySampler::set_stretch`; `set_bpm` forwards to the machine.
- Modify `rust/crates/acid-core/src/replayer.rs` — `RePlayerMachine::set_stretch`, `RePlayerMachine::set_bpm`,
  `RePlayer::set_stretch`; `set_bpm` forwards to the machine.
- Modify `rust/crates/acid-app/src/lib.rs` — `pub mod sample_stretch_control;`.
- Create `rust/crates/acid-app/src/sample_stretch_control.rs` — shared `STRETCH` label/tip/read/publish/learn target
  (`PerformanceTarget::Stretch { device }`) and face `control_id(kind)` (`sampler-stretch`, `poly-sampler-stretch`,
  `replayer-stretch`).
- Modify `rust/crates/acid-app/src/state.rs` — `DEFAULT_STRETCH = false`, one `stretch: AtomicBool`,
  `stretch()`/`set_stretch(bool)`; `chopper_stretch`/`set_chopper_stretch` delegate to the same field.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — `PerformanceTarget::Stretch { device }`, every exhaustive arm,
  press-edge toggle, selector len 1, no pickup, no-ops for dial/zone/selector, tests.
- Modify `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 50`, `SavedSampler.stretch` after `lfos`,
  `SavedRePlayer.stretch` after `lfos`, save/apply arms, `SavedTarget::Stretch { device }` appended after existing
  variants, `saved_target`/`live_target` conversions, field-order/old-doc/byte tests.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — `SampleStretch` tip (title `STRETCH MODE`, distinct from
  `STRETCH`), `RePlayerRepitch` wording mentions `STRETCH`.
- Create `rust/crates/acid-app/src/ui/sample_stretch.rs` — `stretch_cell(l, s) -> Rect` at the left of `perform_top`
  and `draw(...)` shared key (learn outline/pick, click toggles + dirty); add module in `ui/mod.rs`.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` — draw the shared key on `SAMPLER`/`POLYSAMPLER`.
- Modify `rust/crates/acid-app/src/ui/replayer_panel.rs` — draw `STRETCH` beside `REPITCH`/`RESTART`; update key-row slot
  geometry/count; add `stretch_rect(l, s)`.
- Modify `rust/crates/acid-app/src/audio/renderer.rs` — `service_sampler`/`service_replayer` push
  `self.state.stretch()` each block; existing `set_bpm` calls now carry tempo to the machines.
- Modify `rust/crates/acid-app/src/ui/help.rs` — update the relevant NOTES line only if it fits the 0.65× card; else
  record why in Progress.
- Tests: create `rust/crates/acid-core/tests/live_stretch.rs`; modify `rust/crates/acid-core/tests/sampler.rs`,
  `poly_sampler.rs`, `replayer.rs`; create/extend `rust/crates/acid-app/tests/sampler_live.rs`, `poly_sampler_live.rs`,
  `replayer_live.rs`, `learn_live.rs`, `no_alloc.rs`, `persist.rs`, `performance.rs`, `tips_live.rs`/`help_live.rs`,
  `panel_layout.rs` as needed.
- Docs: `docs/guide/src/26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`, `20-reference.md`,
  `04-the-face.md`, `10-performance-row.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`, retake
  `sampler-face.png`, `poly-face.png`, `re-player-face.png` (and `help-card.png` only if its line changed); `README.md`
  licence note stays unchanged (no new dependency).

---

### Task 1: The `LiveStretch` seam and the pure-Rust WSOLA engine

**Files:**
- Create: `rust/crates/acid-core/src/live_stretch.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`
- Test: create `rust/crates/acid-core/tests/live_stretch.rs`

**Interfaces:**
- Consumes: `acid_core::timing::DEFAULT_BPM`/`clamp_bpm`, `acid_core::sampler::{Region, Loop}`.
- Produces: `acid_core::live_stretch::{tempo_speed, SampleWindow, StretchSample, LiveStretch, Wsola}` as listed above.

- [x] **Step 1: Write the failing tests** in `tests/live_stretch.rs`:
  - `tempo_speed_is_bpm_over_130_and_invalid_falls_back` — `130 -> 1.0`, `260 -> 2.0`, `65 -> 0.5`, non-finite/zero/
    negative -> `1.0`, clamps to the panel tempo range.
  - `tempo_speed_scales_duration_at_fixed_pitch` — render a 0.5 s 600 Hz source through `Wsola` with a helper that
    pulls `next_sample` until `finished`; at `1.0` length `24_000 ± 2` and dominant Hz `600 ± 20`; at `2.0` length
    `12_000 ± 2`, Hz 600; at `0.5` length `48_000 ± 2`, Hz 600.
  - `pitch_ratio_changes_pitch_at_fixed_duration` — same source at tempo 1 with pitch ratio `2.0`: length
    `24_000 ± 2`, dominant Hz `1200 ± 50`; at `0.5`: length same, Hz `300 ± 20`. Together tempo `2.0` + pitch `2.0`:
    length half, Hz 1200.
  - `a_burst_lands_at_the_scaled_time_and_attack_starts_on_the_first_tick` — source with a 600 Hz burst from 0.25 s to
    0.5 s: first audible sample is within 48 samples of tick 0 (no pre-roll), burst onset at tempo `2.0` lands within
    30 ms of 0.125 s and at tempo `0.5` within 30 ms of 0.5 s.
  - `sustain_loop_wraps_without_going_silent_or_clicking` — region with a sustain loop; render several loop lengths at
    tempo 1 and 2, assert RMS stays audible and consecutive-sample jumps stay below a click threshold (e.g. `0.5` for
    a 0.8-amplitude sine).
  - `live_tempo_change_continues_from_the_current_position` — start at tempo 1, render half the source span, switch
    `tempo_speed` to 2.0, render to finish: dominate Hz stays 600 and total output length is `0.75 * source_len ± 4`
    (remaining half now takes half as long, no jump).
  - `live_pitch_change_does_not_change_remaining_duration` — start at ratio 1, render half, switch ratio to 2.0:
    total length stays `source_len ± 2`; dominant frequency before/after the switch is ~600/~1200.
  - `short_malformed_and_empty_sources_stay_finite_and_do_not_panic` — empty sample, one-sample region, NaN/infinite
    sample values, non-positive tempo/pitch ratios: output stays finite, `finished` eventually true, no panic.
  - `sample_window_matches_tape_region_loop_and_fade_rules` — direct tests of `SampleWindow::read` for one-shot end
    fade (returns near-zero then `None` past end), sustain loop wrap/fade, fractional linear interpolation and `span`.
  - `reset_rearms_the_attack` — render, reset, render again; first samples match a fresh engine.
- [x] **Step 2: Run and confirm the failure** (`cargo test -p acid-core --test live_stretch` — module/types missing).
- [x] **Step 3: Implement the seam and WSOLA engine.** In `live_stretch.rs`: `tempo_speed`; `SampleWindow` sharing the
  exact region/loop/end-fade rules of `voice.rs::read_sample` (logical position `0` = `region.start`, fractional linear
  interpolation, sustain wrap with the 10 ms behind-loop crossfade, one-shot end fade, `None` past a one-shot end);
  `Wsola` with fixed preallocated grain state (grain ~40 ms scaled by sample rate, hop = grain/2, bounded search radius
  ~12 ms, complementary crossfade windows), macro source advance `tempo_speed * hop` per output hop with an accumulator,
  per-sample pitch integration inside a grain, WSOLA similarity search around the nominal macro start with a low-energy
  fallback, an immediate attack (short/no first-grain fade-in), exact one-shot stop with a short output-time stop fade,
  and sustain loops wrapping via `SampleWindow`. No allocations in `reset`/`next_sample`; sanitise non-finite inputs to
  zero output. Export the module from `lib.rs`.
- [x] **Step 4: Run tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Add the LiveStretch seam and pure-Rust WSOLA engine"`).

---

### Task 2: Voice, pool and sample-player machine wiring

**Files:**
- Modify: `rust/crates/acid-core/src/voice.rs`, `voice_pool.rs`, `sampler.rs`, `replayer.rs`
- Test: modify `rust/crates/acid-core/tests/sampler.rs`, `poly_sampler.rs`, `replayer.rs`

**Interfaces:**
- Consumes: `LiveStretch`, `Wsola`, `SampleWindow`, `StretchSample`, `tempo_speed` from Task 1.
- Produces: `Voice::set_stretch(&mut self, on: bool)`, `Voice::set_tempo_speed(&mut self, tempo_speed: f32)`;
  `VoicePool::set_stretch`/`set_tempo_speed`; `SamplerMachine::set_stretch`/`set_bpm`, `Sampler::set_stretch`,
  `PolySampler::set_stretch`; `RePlayerMachine::set_stretch`/`set_bpm`, `RePlayer::set_stretch`.

- [x] **Step 1: Write the failing core tests.**
  - In `tests/sampler.rs`: `stretch_keeps_duration_while_a_higher_key_raises_pitch` (600 Hz zone, root 60; key 60 vs
    72 with `set_stretch(true)`: same NORM-length duration ± small, dominant Hz 600 vs 1200; `set_stretch(false)` key 72
    is shorter and repitched); `stretch_scales_duration_with_tempo_at_fixed_pitch` (`set_bpm(260)` halves duration at
    600 Hz, `set_bpm(65)` doubles at 600 Hz); `stretch_off_matches_the_tape_path` (same output as a fresh machine with
    no stretch wiring); `stretch_mode_is_sampled_at_note_on` (strike in tape mode, toggle stretch + tempo before next
    note, held note keeps tape mode; next note uses stretch and new tempo); `a_stretch_loop_keeps_wrapping_at_the_same_
    pitch` (sustain-loop region stays audible and at pitch).
  - In `tests/poly_sampler.rs`: `stretch_chord_voices_end_together_at_different_pitches` (a three-note chord via
    `strike`/`note_on` with stretch on: low/high voices end within a few ms of each other while dominant pitch differs).
  - In `tests/replayer.rs`: `replayer_stretch_keeps_duration_across_keys` (MIDI 48 vs 60 at stretch on: same duration,
    48 native pitch, 60 octave up); `replayer_repitch_off_with_stretch_keeps_root_pitch_and_follows_tempo` (REPITCH off,
    STRETCH on: both keys root pitch; tempo 260 halves duration); `replayer_restart_off_carries_a_stretch_position`
    (RESTART off + stretch on, new note while sounding keeps source position and mode).
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement the wiring.**
  - `Voice`: allocate the `Wsola` engine once for sample voices only (`Voice::sample`, not oscillator `Voice::new`);
    `set_stretch` updates the request, `note_at` snapshots it into the sounding mode, `note_continue` preserves the
    sounding mode/position, `set_tempo_speed` updates the live speed; `tick` for a stretched sample calls
    `engine.next_sample(&SampleWindow::new(sample, region, fade), tempo_speed, hz / root_hz)` with the current `hz`
    (so glide/LFO/tuning apply per sample), then runs the existing filter/VCA/envelope; `sample_finished` reflects the
    engine's finished flag for stretched one-shots and ignores loops; `panic` resets the engine. Refactor the tape sample
    read to use `SampleWindow::read` so loop/fade rules have one home (existing `voice_source`/`sample_finished` tests
    must stay green).
  - `VoicePool`: store/forward `set_stretch` and `set_tempo_speed` to all voices; default stretch false/tempo 1.
  - `SamplerMachine`/`Sampler`/`PolySampler` and `RePlayerMachine`/`RePlayer`: add `set_stretch`; add machine `set_bpm`
    using `tempo_speed(bpm)` and call it from the outer `set_bpm` (`Sampler`, `PolySampler`, `RePlayer`), keeping the
    sequencer/bridge updates. `ChopperMachine`/`Chopper` keep their existing offline stretch path and never enable the
    live stretch request this round.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Wire per-voice live stretch into the sample players"`).

---

### Task 3: State, save v50, shared control and MIDI learn target

**Files:**
- Modify: `rust/crates/acid-app/src/lib.rs`, `state.rs`, `midi/performance.rs`, `persist.rs`, `ui/tips.rs`
- Create: `rust/crates/acid-app/src/sample_stretch_control.rs`
- Test: modify `rust/crates/acid-app/tests/persist.rs`, `performance.rs`; add unit tests in
  `sample_stretch_control.rs`, `midi/performance.rs`, `ui/tips.rs`.

**Interfaces:**
- Consumes: `SharedState`, `PerformanceTarget`, `SavedTarget`, `SavedSampler`, `SavedRePlayer`, `SAVE_VERSION`.
- Produces: `DEFAULT_STRETCH = false`; `SharedState::stretch()/set_stretch(bool)` (with `chopper_stretch` wrappers
  delegating to it); `PerformanceTarget::Stretch { device }`; `SavedTarget::Stretch { device }`;
  `SavedSampler.stretch`/`SavedRePlayer.stretch`; `sample_stretch_control::{LABEL, tip, read, publish, learn_target,
  control_id}`; `tips::Control::SampleStretch`.

- [x] **Step 1: Write the failing tests.**
  - `persist.rs`: update `SAVE_VERSION` assertions to 50; add `a_v49_sampler_and_replayer_open_with_stretch_off` and
    `the_v50_sampler_and_replayer_round_trip_stretch` (JSON field order included); add a saved-target round-trip/append
    test for `SavedTarget::Stretch` after existing variant bytes (extend the existing pinned bytes test so old bytes do
    not move).
  - `performance.rs`/`midi/performance.rs`: `PerformanceTarget::Stretch` is a Toggle with no pickup, selector len 1,
    reads `shared.stretch()`, toggles on press edge, is device-scoped, and no shipped template binds it; saved-target
    byte test includes the new variant after the previous ones.
  - Unit tests in `sample_stretch_control.rs`: label `STRETCH`, tip title `STRETCH MODE` (distinct from every other
    tip), read/publish state, learn target `PerformanceTarget::Stretch { device }`, control ids stable.
  - `tips.rs`: `the_sample_stretch_tip_describes_tempo_duration_and_keyboard_pitch` (ASCII, mentions tempo/duration/
    `1/16`/pitch/`STRETCH` off) and `RePlayerRepitch` mentions `STRETCH`.
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement state, save, control, learn and tips.** Replace the CHOPPER-only `chopper_stretch` atomic
  with the shared `stretch` field and keep its accessor wrappers; add `SAVE_VERSION = 50`, append the two saved fields
  with `#[serde(default)]`, write/apply them for Sampler/PolySampler/RePlayer only; append `SavedTarget::Stretch`
  with its conversions; add `PerformanceTarget::Stretch` and every exhaustive match; create the shared control module;
  add `tips::Control::SampleStretch` and update `RePlayerRepitch`. Shipped templates stay unchanged.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Add sample-player STRETCH state, v50 save and learn target"`).

---

### Task 4: Renderer wiring, live audio-path tests and `no_alloc`

**Files:**
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`
- Test: extend `rust/crates/acid-app/tests/sampler_live.rs`, `poly_sampler_live.rs`, `replayer_live.rs`, `no_alloc.rs`

**Interfaces:**
- Consumes: `SharedState::stretch()`, machine `set_stretch`, machine `set_bpm` from Task 2/3.
- Produces: per-block renderer propagation of `STRETCH` and tempo to the three players; audio-path tests.

- [x] **Step 1: Write the failing live tests.**
  - `sampler_live.rs`: `stretch_sampler_keeps_duration_across_keys` (through `AudioRenderer`/live panel state: key 60 vs
    72 with stretch on have equal duration and 600 vs 1200 Hz; stretch off key 72 is shorter/repitched);
    `stretch_sampler_follows_tempo_without_repitching` (tempo 260 halves duration at 600 Hz, tempo 65 doubles it);
    `sampler_stretch_off_stays_tape`.
  - `poly_sampler_live.rs`: `stretch_poly_sampler_chord_ends_together_at_different_pitches` (three keys same end time,
    distinct pitches).
  - `replayer_live.rs`: `stretch_replayer_keeps_duration_across_keys_and_repitch_states` (REPITCH on: keys 48/60 same
    duration, pitch native/octave; REPITCH off: both root pitch, tempo still scales duration);
    `stretch_replayer_follows_live_tempo`.
  - `no_alloc.rs`: `a_stretching_sampler_chord_allocates_nothing_in_the_mix_path` (a POLYSAMPLER with a sample patch,
    `set_stretch(true)`, chord keys, tempo 180, warm-up, 25 blocks, `peak > 0` and `count() == 0`), plus
    `a_stretching_replayer_allocates_nothing_in_the_mix_path` (RE-PLAYER with a loaded sample and stretch on).
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement renderer propagation.** `service_sampler` calls `sampler.set_stretch(self.state.stretch())`
  each block (both Sampler/PolySampler); `service_replayer` calls `replayer.set_stretch(self.state.stretch())`;
  confirm the existing per-block `set_bpm(params.tempo_bpm)` calls reach `SamplerMachine::set_bpm`/
  `RePlayerMachine::set_bpm` so live tempo changes reach sounding voices. CHOPPER unchanged.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Wire sample-player STRETCH into the renderer"`).

---

### Task 5: Face keys, learn pick and panel tests

**Files:**
- Create: `rust/crates/acid-app/src/ui/sample_stretch.rs` (plus `ui/mod.rs`)
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `replayer_panel.rs` (`row_repeat_random.rs` comments if
  wording moves), `ui/help.rs` only if its line fits
- Test: extend `rust/crates/acid-app/tests/sampler_live.rs`, `poly_sampler_live.rs`, `replayer_live.rs`, `learn_live.rs`,
  `panel_layout.rs`, `help_live.rs` if the line changes

**Interfaces:**
- Consumes: `sample_stretch_control`, `SharedState::stretch()`, `PerformanceTarget::Stretch`, `tips::Control::SampleStretch`.
- Produces: `ui::sample_stretch::{stretch_cell, draw}`; `replayer_panel::stretch_rect`; face ids `sampler-stretch`,
  `poly-sampler-stretch`, `replayer-stretch`.

- [x] **Step 1: Write the failing panel tests.**
  - `sampler_live.rs`: `the_sampler_face_has_a_stretch_key` (paints `STRETCH`, clicks toggle `shared.stretch()` and
    `state.dirty`, geometry left of the right cluster); `a_sample_stretch_control_can_be_learned_from_the_face`
    (learn outline/pick on the key; hover tip `STRETCH MODE`).
  - `poly_sampler_live.rs`: `the_poly_sampler_face_has_a_stretch_key` (same geometry/toggle checks).
  - `replayer_live.rs`: `the_replayer_face_has_a_stretch_key` (three keys `REPITCH`/`RESTART`/`STRETCH` fit in the
    upper row without overlap, click toggles state/dirty); `the_replayer_stretch_can_be_learned_from_the_face`.
  - `learn_live.rs`: `sample_stretch_toggles_from_a_learned_cc_and_note` (press-edge toggle for a learned CC and note
    on a sampler and RE-PLAYER), plus the no-shipped-template-binding assertion if not already in performance tests.
  - `panel_layout.rs`: the sample-face key fits the design size and small scales; RE-PLAYER key row still clears the
    right cluster.
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement the face key and learn wiring.** Add `ui/sample_stretch.rs` with the 104 design-px key cell
  at the left of `perform_top` (scaled like the CHOPPER key) and a `draw` helper using `controls::switch_key` with the
  shared label/tip/learn target, learn highlight/pick, click toggling `SharedState::stretch` and setting
  `state.dirty`; call it from `sampler_panel::draw` for both sampler kinds. On `replayer_panel`, update `key_rect`'s
  switch count/slot geometry to include the third switch, draw `STRETCH` beside `REPITCH`/`RESTART` with the same shared
  helper/id/learn target, and add `stretch_rect`. Update comments in `row_repeat_random.rs`/panels that describe the
  upper row. Update `help.rs` only if the line fits the 0.65× budget; otherwise record why in Progress.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Add the STRETCH key to the sample-player faces"`).

---

### Task 6: The book, fact list and screenshots

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`, `20-reference.md`,
  `04-the-face.md`, `10-performance-row.md`
- Modify: `docs/guide/check.sh`, `docs/guide/src/img/README.md`
- Retake: `docs/guide/src/img/sampler-face.png`, `poly-face.png`, `re-player-face.png` (and `help-card.png` only if its
  NOTES line changed)

**Interfaces:**
- Consumes: Task 3/4/5 face, state, learn and behaviour.
- Produces: guide pages, pinned facts/gone guards, screenshots and rows; README licence note unchanged.

- [x] **Step 1: Update the guide pages.** In `26-the-sampler.md`/`27-the-poly-sampler.md`: the `STRETCH` key at the far
  left of the upper row, off at launch; off = tape-style pitch tracking; on = keyboard/`TUNING`/`TRANS`/glide/LFO set
  pitch while duration follows the session tempo relative to `130` BPM, so a 1/16th sample stays a 1/16th at any tempo;
  `STRETCH` is sampled at note-on, live tempo changes adjust sounding notes at the same pitch; it is MIDI-learnable.
  In `35-the-re-player.md`: `STRETCH` beside `REPITCH`/`RESTART`, the `REPITCH` on/off interplay, learnable list.
  `20-reference.md`: face paragraphs, gesture rows for `STRETCH`, learnable/MIDI list updates; `04-the-face.md` and
  `10-performance-row.md`: upper-row descriptions. Keep ASCII; no font glyphs.
- [x] **Step 2: Update `docs/guide/check.sh`.** Add Phase 56 pins for the rule (`tempo` sets duration, keyboard sets
  pitch, `1/16` stays `1/16`, `REPITCH` interplay, learnable target) and gone guards for retired "no time-stretch on
  the pitched players" claims if present. Comment the block.
- [x] **Step 3: Retake the affected screenshots.** Use the `img/README.md` recipe with fresh Xvfb displays and fresh
  data dirs, loading a sampler/poly/re-player so the new dark `STRETCH` key shows at the left of the upper row; retake
  `help-card.png` only if its NOTES line changed. Record commands/states in `img/README.md`; kill the app and each
  `Xvfb` by exact PID and confirm with `pgrep`.
- [x] **Step 4: Run `./docs/guide/check.sh` and commit** (`git commit -m "Document the sample-player STRETCH key"`).

---

### Task 7: Branch review (read-only reviewer, strong tier)

**Files:**
- None (review only; findings are fixed by the executor on this branch).

**Interfaces:**
- Consumes: the branch diff against `main`, the spec
  `docs/superpowers/specs/2026-12-27-pitched-sample-stretch-design.md`, this plan's Files/Interfaces/Global
  Constraints/Review Focus blocks, and `AGENTS.md`.
- Produces: written finding list; fixes, `## Progress` update and a green branch before the PR.

- [x] **Step 1: Dispatch a fresh read-only reviewer** (one that did not write the code; strong tier as AGENTS.md names)
  with an explicit `origin/main...HEAD` diff artifact and the plan/spec blocks. It answers: does the branch do what the
  plan said and only that; does it break any AGENTS.md convention; what is left untested and is that deliberate; are
  the Review Focus cases covered.
- [x] **Step 2: Act on findings.** Fix code/test/doc findings on the branch, rerun the gates (Rust plus
  `./docs/guide/check.sh` if the guide moved), record what was found and done in `## Progress`, and commit.
- [x] **Step 3: Confirm no `takka-acid` or `Xvfb` left running** and the branch is ready for the PR.

---

## Progress

- Branch `sample-player-stretch` from merged `main` (phase 55 merged as `9c2c06c3`); design doc
  `docs/superpowers/specs/2026-12-27-pitched-sample-stretch-design.md` approved (learnability: yes, one shared
  device-scoped target; shipped templates unchanged). Plan written; no task started yet.

- **Task 1 (The `LiveStretch` seam and pure-Rust WSOLA engine)** — done. `acid-core/src/live_stretch.rs` (new) adds
  `tempo_speed`, `SampleWindow` (`new`/`span`/`is_looped`/`read` mirroring the tape path's region/sustain-loop/10 ms
  fade/fractional interpolation), `StretchSample`, the per-sample `LiveStretch` trait, and `Wsola` (fixed 40 ms grains,
  half-grain hops, 12 ms WSOLA search with coarse-to-fine pass, complementary Hann crossfade, flat first-grain attack,
  exact one-shot stop with stop fade, loop wrap). Workspace is one template `Vec` sized in `Wsola::new`; `reset` and
  `next_sample` allocate nothing. `lib.rs` exports the module. `tests/live_stretch.rs` adds the 13 engine tests
  (tempo/pitch independence, burst alignment, loop continuity, live tempo/pitch changes, malformed input, `SampleWindow`
  rules, reset). TDD RED (unresolved module import) confirmed before implementation; gates from `rust/`:
  `cargo nextest run --workspace` (2710 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green. Committed as `Add the LiveStretch seam and pure-Rust WSOLA engine` (`870825dc`) and
  follow-up `Tighten WSOLA one-shot tail and tests` (`be80054d`). Review round: spec compliant; Important was only the
  controller's skipped Step 5 plan update (fixed here); minor cleanups applied in `be80054d` (centering-term comment,
  units/`tempo_speed` docs, clamp final grain nominal start so the source tail is not skipped at tempo > pitch, RMS +
  stop-fade + loop-edge + sample-rate tests). Deferred/noted: `voice.rs::read_sample` duplicate is Task 2's shared-map
  refactor; WSOLA search cost (~147 reads/output sample per voice) is recorded for the ear/CPU check and may be tuned
  later; `no_alloc` app test lands in Task 4.

- **Task 2 (Voice, pool and sample-player machine wiring)** — done. `Voice` owns a sample-only `StretchState` with the
  preallocated `Wsola` engine, `set_stretch`/`set_tempo_speed`, note-on mode snapshot and `note_continue` preservation,
  per-sample `next_sample(... hz / root_hz)` with live pitch/tempo, `sample_finished` for stretched one-shots vs loops,
  panic reset, and the tape path now reads through `SampleWindow::read` (the duplicate `voice.rs::read_sample` is gone).
  `VoicePool` stores and re-states `stretch`/`tempo_speed`; `SamplerMachine`/`RePlayerMachine` add `set_stretch`/`set_bpm`
  via `tempo_speed`, with outer `Sampler`/`PolySampler`/`RePlayer` forwarding `set_bpm`; CHOPPER untouched. Nine new
  core tests in `tests/sampler.rs`/`poly_sampler.rs`/`replayer.rs` (plus empty-sample finish, `sample_finished` loop/
  one-shot and panic-reset tests) pass; gates from `rust/`: `cargo nextest run --workspace` (2722 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Committed as `Wire per-voice
  live stretch into the sample players` (`6795cf93`) and `Fix stretch pool state and empty-sample finish` (`fe1a53ce`).
  Review round approved; minors fixed in `fe1a53ce` (one source of truth for pool stretch/tempo, empty stretched
  sample finishes, unit coverage for `sample_finished`/panic) and notes recorded for pre-refactor f64 fade exactness
  and duplicated test helper names in core test files.

- **Task 3 (State, save v50, shared control and MIDI learn target)** — done. `SharedState` has one `stretch` atomic with
  `stretch()`/`set_stretch(bool)` and CHOPPER accessor wrappers; `SAVE_VERSION = 50` appends `SavedSampler.stretch` and
  `SavedRePlayer.stretch` after `lfos` and appends `SavedTarget::Stretch { device }`; `PerformanceTarget::Stretch
  { device }` is a device-scoped Toggle with no pickup and press-edge toggle across every exhaustive match; new
  `sample_stretch_control` module owns label/tip/read/publish/learn target (`STRETCH MODE` mapping label) and face ids;
  `tips::Control::SampleStretch` added and `RePlayerRepitch` mentions STRETCH; no shipped template binds it. Tests
  cover v49/v50 saves, saved-target bytes/order, performance learn/toggle, control module and tips. TDD RED confirmed
  before the first worker timed out mid-task; a second implementer finished the uncommitted work; gates from `rust/`:
  `cargo nextest run --workspace` (2735 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green. Committed as `Add sample-player STRETCH state, v50 save and learn target` (`f427db46`)
  and `Polish sample STRETCH control labels` (`bce96908`). Review approved; minors fixed in `bce96908` (accurate label
  docs, module-owned `target_label`, no `!=` on the tips catalogue). Noted: `control_id` has an unreachable fallback id
  for non-sample kinds. Note the first Task 3 worker timed out (~20 min) on the large cross-file change; the retry
  finished the remaining compile/test fixes and committed — keep Task 4/5 narrower if they slow down.

- **Task 4 (Renderer wiring, live audio-path tests and `no_alloc`)** — done. `renderer::service_sampler` pushes
  `self.state.stretch()` each block through the shared `SamplerSurface` seam for both Sampler/PolySampler and
  `service_replayer` pushes it for RE-PLAYER; existing per-block `set_bpm` reaches the machines (live tempo test proves
  it); CHOPPER untouched. Added live audio tests: `stretch_sampler_keeps_duration_across_keys`,
  `stretch_sampler_follows_tempo_without_repitching`, `sampler_stretch_off_stays_tape`; `stretch_poly_sampler_chord_
  ends_together_at_different_pitches`; `stretch_replayer_keeps_duration_across_keys_and_repitch_states`,
  `stretch_replayer_follows_live_tempo`; and `a_stretching_sampler_chord_allocates_nothing_in_the_mix_path` plus
  `a_stretching_replayer_allocates_nothing_in_the_mix_path` (25 blocks, audible peak, zero allocations). TDD RED/GREEN
  confirmed; gates from `rust/`: `cargo nextest run --workspace` (2743 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Committed as `Wire
  sample-player STRETCH into the renderer` (`adc3bbe2`). Review approved; noted test-helper duplication across the
  app audio test files (readable but a candidate for shared helpers later).

- **Task 5 (Face keys, learn pick and panel tests)** — done. New `ui/sample_stretch.rs` draws the shared `STRETCH` key
  at the left of the upper row on `SAMPLER`/`POLYSAMPLER` (reusing the shared cell helper, now delegated by CHOPPER) and
  beside `REPITCH`/`RESTART` on `RE-PLAYER` (derived three-slot geometry, no new `RePlayerControl` variant), with the
  shared label/tip/learn target, learn outline/pick, click toggling `SharedState::stretch` + `state.dirty`; upper-row
  comments updated. Help line reworded to `RE-PLAYER: LOAD its card; REPITCH, RESTART, STRETCH, START` (58 chars) and
  pinned in `help_live.rs`, so `help-card.png` needs the Task 6 retake. Tests added for face keys/layout/learn pick/hover
  tip and learned CC/note press-edge toggles; TDD RED/GREEN confirmed; gates from `rust/`:
  `cargo nextest run --workspace` (2750 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green. Committed as `Add the STRETCH key to the sample-player faces` (`c68d1d67`). Review
  approved; minors noted for final review (lit-state assertion on the key, one RE-PLAYER test's screen helper alias, and
  passing the already-computed learning flag into the new key helper).

- **Task 6 (The book, fact list and screenshots)** — done, split into 6a/6b. Guide pages (`26`, `27`, `35`, `20`, `04`,
  `10`) document the `STRETCH` key, the tempo-sets-duration / keyboard-sets-pitch rule relative to `130` BPM, 1/16th
  persistence, note-on sampling, live tempo, `REPITCH` interplay, learnability and save; `docs/guide/check.sh` adds a
  Phase 56 block with unique per-page phrase pins for 04/10/20 (mutation-checked) plus 26/27/35 pins and gone guards.
  Fresh-display screenshots retaken: `sampler-face.png`, `poly-face.png`, `re-player-face.png`, `help-card.png`
  (NOTES line `RE-PLAYER: LOAD its card; REPITCH, RESTART, STRETCH, START`), all 1960×1340, with the phase-56 session
  recorded in `img/README.md`; no app/Xvfb left running. `./docs/guide/check.sh` prints `guide: ok`. Committed as
  `Document sample-player STRETCH in the guide` (`4fe9ae00`), `Retake sample-player faces and help card for STRETCH`
  (`d58e502d`) and `Tighten STRETCH guide pins and wording` (`8dc77cda`). Review approved after the per-page pin fix.

- **Task 7 (Branch review)** — done. Fresh read-only reviewer on the strong tier read the complete
  `origin/main...HEAD` diff (`9c2c06c3..8a53a660`) against the plan, design and `AGENTS.md`. No Critical findings;
  two Important: (1) WSOLA search radius vs `o_needed` alignment claim, and (2) missing end-to-end test that glide/LFO/
  mid-note `TUNING` reach a stretched voice; plus cheap minors (malformed-loop `is_looped` mismatch, `LiveStretch` seam
  at `Voice` still concrete `Wsola`, lit-state face assertions + `learning` pass-through, WSOLA early-exit at
  Cauchy-Schwarz max, `target_label` independence). One fix wave (`c378781d`) addressed them: Important 1 was ruled
  against the suggested continuation-locking/search-radius change because the probe showed it corrupts macro timing
  (burst end 9279 vs expected 8000 at tempo 2/pitch 1), and the macro-centred ±12 ms search is now pinned by
  deterministic non-periodic noise/multi-tone/burst tests (length, pitch, RMS, continuity, onset/end); Important 2 added
  stretched-voice glide/LFO/mid-note-tuning core tests; minors fixed (`Region::is_looped()` shared, `Box<dyn LiveStretch>`
  factory in `Voice`, lit-state assertions + caller `learning`, exact-max early exit, independent `target_label` const);
  `control_id` unreachable fallback (7b) and duplicated audio test helpers (8) remain recorded deferred minors. One
  scoped re-review verified all findings ADDRESSED with no new Critical/Important breakage. Gates after the fix wave:
  `cargo nextest run --workspace` (2757 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green; no `takka-acid`/`Xvfb` left running. The player's
  ear audition of the WSOLA sound at `HALF`/`DOUBLE`-style pitches/tempos (vocal chord, one-shot, loop) is the remaining
  pre-merge listen.
