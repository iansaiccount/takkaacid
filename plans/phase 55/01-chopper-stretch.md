# CHOPPER pitch-preserving STRETCH — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a MIDI-learnable `STRETCH` toggle to the CHOPPER that switches `SPEED`'s `HALF`/`NORM`/`DOUBLE` detents
from tape-style repitching to pitch-preserving time-change, using Signalsmith Stretch prepared on the UI thread.

**Architecture:** `acid-core` vendors Signalsmith Stretch (MIT) behind a tiny C++ shim and exposes
`stretch::stretch_offline`. `ChopperMachine` gains a `stretch` flag and optional half/double stretched renditions; at
note-on it maps a slice into the chosen rendition while preserving pitch. The app prepares both renditions on the UI
thread when `STRETCH` is on, stores them in `ChopperBreak.stretch`, and publishes them to the renderer through the
existing `Arc` compare. `ChopperControl::Stretch` is the fourth learnable device-scoped control, `SavedChopper.stretch`
is appended with `SAVE_VERSION = 49`, and `main` pumps preparation once a frame where the rate is known.

**Tech Stack:** Rust workspace (`acid-core` engine, `acid-app` egui panel), vendored C++11 Signalsmith Stretch headers
built with `cc`, egui live-panel tests.

**Spec:** `docs/superpowers/specs/2026-12-27-chopper-stretch-design.md`

## Global Constraints

- `DeviceKind` and `ChopperControl` are catalogues: every match is written out in full; no `_`, no `==` on a catalogue.
- Library is pinned to Signalsmith Stretch (MIT) with Signalsmith Linear headers; vendor both MIT licence files. No
  Rubber Band, no licence change. The C++ shim is compiled with optimisation even in dev/test (`.opt_level(2)`).
- No allocation, lock, decode or C++ call on the audio path: renditions are prepared on the UI thread and published as
  `Arc` data; the callback only reads sample buffers and pointer-compares `Arc`s.
- `STRETCH` is chosen at note-on with `SPEED`, like the existing speed sampling; a sounding slice keeps the mode/speed
  it was struck with. `NORM` in either mode reads the original sample.
- The save file is a contract: append `SavedChopper.stretch` with `#[serde(default)]`, bump `SAVE_VERSION` `48 → 49`;
  old documents open with `STRETCH` off. `ChopperControl::Stretch` is appended after `Amount` in `ChopperControl::ALL`
  so saved-target bytes 0/1/2 keep their meaning; index 3 is pinned in the bytes test.
- No font glyphs; all captions are ASCII (`STRETCH`, `ON`, `OFF`). `STRETCH` is a device-scoped learnable target;
  shipped controller templates are unchanged (standing ruling for device-specific controls).
- Gates after every Rust task, from `rust/`:
  `cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`.
  Docs-only tasks run `./docs/guide/check.sh` when the guide moved; kill any `takka-acid` or `Xvfb` launched.
- Never push to `main`: branch `add-timestretch`, PR at the end.

## Rulings recorded for this phase

1. **CHOPPER-only, prepared rather than streamed.** Signalsmith Stretch runs offline on the UI thread to prepare both
   `HALF` (`playback_rate = 0.5`, twice the duration) and `DOUBLE` (`playback_rate = 2.0`, half the duration)
   renditions of the whole break. No per-voice streaming state or callback DSP this round; pitched sample players stay
   in `plans/future/wishlist.md`.
2. **A separate `STRETCH` toggle, not extra `SPEED` detents.** The existing three detents `HALF`/`NORM`/`DOUBLE` keep
   their captions and meanings; the new key switches their interpretation between tape repitch (`SPEED`) and
   pitch-preserving duration change (`STRETCH`). It is lit when `STRETCH` is on and defaults off.
3. **Fallback is tape speed.** If `STRETCH` asks for a rendition that has not been prepared yet (or preparation failed),
   a note plays the original break at that detent's tape ratio rather than going silent; the next pump publishes the
   renditions. Existing sounding voices are unaffected.
4. **Marker edits preserve prepared renditions.** `SharedState::set_chopper_break` keeps `ChopperBreak.stretch` when
   the published sample `Arc` is pointer-equal to the old one; a new sample (break swap, rate-change re-decode) drops
   it. `attach_chopper_stretch` ignores a stale sample `Arc`.
5. **Preparation is lazy and UI-thread only.** `chopper_stretch::pump` computes only when a CHOPPER has `STRETCH` on,
   a non-empty break and no renditions; `main` calls it once a frame in `service_kits` after break fills/republishes.
   Tests call `chopper_stretch::prepare`/`pump` explicitly; no audio-path code calls Signalsmith.
6. **`TUNING`/`TRANS` stay as they are.** The pitch-preservation guarantee covers the `SPEED` detent; the tone `TUNING`
   dial and rack `TRANS` continue to affect the voice exactly as before.

## Review Focus

- **Pitch and duration:** at `HALF`/`DOUBLE` in `STRETCH`, a slice's duration doubles/halves and its dominant frequency
  is unchanged; in `SPEED` the same detents repitch an octave down/up with the original duration. `NORM` is identical
  in both modes.
- **Alignment:** a transient at a known time in the input lands at the scaled time in both renditions (no leading
  pre-roll silence or shifted slice boundaries after the region scale).
- **Note-on snapshot:** toggling `STRETCH` or `SPEED` while a slice is sounding changes the next note, not the held
  one; a missing rendition falls back to tape speed without silence.
- **Cache invalidation:** moving bar markers on the same sample keeps the renditions; swapping the break or changing the
  sample rate clears and recomputes them; a stale `attach_chopper_stretch` is ignored; toggling `STRETCH` off does not
  allocate or compute.
- **Save/learn contract:** v48 documents open at v49 with `stretch = false`; round-trip preserves `true`; saved-target
  bytes for Speed/RepeatRandom/Amount stay 0/1/2 and Stretch is 3; `STRETCH` toggles through a learned CC/note like the
  other chopper toggles, and no shipped template binds it.
- **Audio path:** a stretching CHOPPER renders audible output over 25 blocks with zero Rust allocator calls and no C++
  code entering the callback; malformed/short/empty breaks do not panic.

## Files and Interfaces

- Create `rust/crates/acid-core/third_party/signalsmith/` — vendored `signalsmith-stretch.h`, `LICENSE-stretch.txt`,
  `signalsmith-linear/{linear.h, fft.h, stft.h, approx.h, platform/fft-linear.h, LICENSE-linear.txt}`.
- Create `rust/crates/acid-core/src/stretch_shim.cpp` — mono C ABI over `SignalsmithStretch<float>`:
  `acid_stretch_create(float)`, `acid_stretch_destroy(void*)`, `acid_stretch_min_input(void*, double playback_rate)`,
  `acid_stretch_exact(void*, const float*, size_t, float*, size_t) -> bool`.
- Create `rust/crates/acid-core/build.rs` and modify `Cargo.toml` (`[build-dependencies] cc = "1"`).
- Create `rust/crates/acid-core/src/stretch.rs`:
  ```rust
  pub fn stretch_offline(input: &[f32], sample_rate: f32, playback_rate: f32) -> Vec<f32>;
  ```
  `playback_rate` is output/input rate (`0.5` doubles length, `2.0` halves length, `1.0` copies); `sample_rate` only
  configures the stretcher; empty/non-finite/non-positive inputs or exact-library refusal return `input.to_vec()`.
- Modify `rust/crates/acid-core/src/lib.rs` — `pub mod stretch;`.
- Modify `rust/crates/acid-core/src/chopper.rs`:
  ```rust
  impl ChopperMachine {
      pub fn set_stretch(&mut self, on: bool);
      pub fn set_stretched(&mut self, half: Option<Arc<[f32]>>, double: Option<Arc<[f32]>>);
  }
  impl Chopper {
      pub fn set_stretch(&mut self, on: bool);
      pub fn set_stretched(&mut self, half: Option<Arc<[f32]>>, double: Option<Arc<[f32]>>);
  }
  ```
- Modify `rust/crates/acid-app/src/state.rs` — `DEFAULT_CHOPPER_STRETCH: bool = false`, `SharedState.chopper_stretch:
  AtomicBool`, `chopper_stretch()`/`set_chopper_stretch(bool)`, `ChopperStretch { half: Arc<[f32]>, double:
  Arc<[f32]> }`, `ChopperBreak.stretch: Option<Arc<ChopperStretch>>`,
  `attach_chopper_stretch(&self, source: &Arc<[f32]>, stretch: Arc<ChopperStretch>)`.
- Create `rust/crates/acid-app/src/chopper_stretch.rs`:
  ```rust
  pub fn render_break(sample: &[f32], sample_rate: f32) -> ChopperStretch;
  pub fn prepare(shared: &SharedState, sample_rate: f32) -> bool;
  pub fn pump(rack: &Rack, sample_rate: f32) -> bool;
  ```
  `render_break` calls `stretch_offline(sample, rate, 0.5)` and `stretch_offline(sample, rate, 2.0)`;
  `prepare` returns true iff it published renditions; `pump` iterates devices with exhaustive `DeviceKind` matches.
- Modify `rust/crates/acid-app/src/lib.rs` — `pub mod chopper_stretch;`.
- Modify `rust/crates/acid-app/src/audio/renderer.rs` — `service_chopper` passes `latest.stretch` to
  `set_stretched` when the break `Arc` changes and calls `set_stretch(self.state.chopper_stretch())` each block.
- Modify `rust/crates/acid-app/src/main.rs` — call `chopper_stretch::pump(&self.rack, rate)` in `service_kits` after
  `fill_chopper_breaks` (and after rate changes' `republish_chopper_breaks` on the same/next frame).
- Modify `rust/crates/acid-app/src/chopper_control.rs` — append `ChopperControl::Stretch` after `Amount` in `ALL`;
  label `STRETCH`, tip `tips::Control::ChopperStretch`, read/publish `chopper_stretch`, value text `ON`/`OFF`, learn
  target `PerformanceTarget::Chopper { device, control: Stretch }`.
- Modify `rust/crates/acid-app/src/midi/performance.rs` — every exhaustive `ChopperControl` arm gets `Stretch`
  (Toggle kind, no pickup, selector len 1, zone read, toggle on press, dial/selector no-ops); SavedTarget index 3.
- Modify `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 49`; `SavedChopper.stretch: bool` with
  `#[serde(default)]` after `bars`; write/apply in `saved_chopper`/`apply_chopper` for Chopper only; target bytes
  read/write stay `from_index`/`index`.
- Modify `rust/crates/acid-app/src/ui/chopper_panel.rs` — `control_id(Stretch) = "chopper-stretch"`,
  `pub fn stretch_cell(l: &PanelLayout, s: f32) -> Rect` at the left of `l.perform_top` (104 design px scaled),
  `draw_stretch` key in the upper row with learn highlight/pick and dirty on click.
- Modify `rust/crates/acid-app/src/ui/tips.rs` — add `ChopperStretch` tip (title `STRETCH`) and reword `ChopperSpeed`
  to say it repitches when `STRETCH` is off and changes duration at the same pitch when on.
- Modify `rust/crates/acid-app/src/ui/help.rs` — include `STRETCH` in the CHOPPER notes line if it fits the 0.65× card;
  otherwise keep the line and record why in Progress (the guide and reference carry the full list).
- Tests: create `rust/crates/acid-core/tests/stretch.rs`; modify `rust/crates/acid-core/tests/chopper.rs`,
  `rust/crates/acid-app/tests/chopper_live.rs`, `rust/crates/acid-app/tests/persist.rs`,
  `rust/crates/acid-app/tests/learn_live.rs`, `rust/crates/acid-app/tests/no_alloc.rs`, and (if help line moves)
  `tests/help_live.rs`.
- Docs: `docs/guide/src/36-the-chopper.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/chopper-face.png` + `img/README.md` (and `help-card.png` if the help line changed), `README.md`.

---

### Task 1: Pin Signalsmith Stretch and the offline primitive

**Files:**
- Create: `rust/crates/acid-core/third_party/signalsmith/` (headers + licence files)
- Create: `rust/crates/acid-core/src/stretch_shim.cpp`
- Create: `rust/crates/acid-core/build.rs`
- Modify: `rust/crates/acid-core/Cargo.toml`, `rust/crates/acid-core/src/lib.rs`
- Create: `rust/crates/acid-core/src/stretch.rs`
- Test: `rust/crates/acid-core/tests/stretch.rs`

**Interfaces:**
- Consumes: upstream Signalsmith Stretch v1.3.2 header and Signalsmith Linear headers (MIT).
- Produces: `acid_core::stretch::stretch_offline(&[f32], f32, f32) -> Vec<f32>`; C shim functions listed above.

- [x] **Step 1: Write the failing tests** in `tests/stretch.rs`:
  - `half_speed_doubles_duration_and_keeps_pitch` — 1 s 440 Hz sine at 48 kHz through `stretch_offline(..., 0.5)`:
    length `96_000 ± 2`, `dominant_hz` in `430.0..=450.0`, RMS > 0.05.
  - `double_speed_halves_duration_and_keeps_pitch` — same input at `2.0`: length `24_000 ± 2`, `dominant_hz` in
    `430.0..=450.0`.
  - `a_burst_lands_at_the_scaled_time` — 1 s buffer with a 440 Hz burst at 0.25–0.5 s: first sample above 0.05 lands
    within 30 ms of 0.5 s at `0.5` and within 30 ms of 0.125 s at `2.0` (proves `exact` alignment, no pre-roll shift).
  - `norm_is_a_bit_exact_copy_and_bad_inputs_do_not_panic` — `1.0` returns the same Vec; empty, NaN/zero/negative rate
    and rate/sample-rate non-finite return the input unchanged; no panic and all output finite.
- [x] **Step 2: Run and confirm the failure** (`cargo test -p acid-core --test stretch` — module/function missing).
- [x] **Step 3: Vendor the headers and build the shim.** Copy the MIT-licensed upstream files into
  `third_party/signalsmith/` with their licence texts; add `cc = "1"` to `[build-dependencies]`; `build.rs` compiles
  `src/stretch_shim.cpp` with `.cpp(true).std("c++14").include("third_party/signalsmith").file("src/stretch_shim.cpp")
  .opt_level(2)` and prints `cargo:rerun-if-changed` for the shim and headers. The shim creates
  `SignalsmithStretch<float>`, calls `presetDefault(1, sample_rate)` and `setTransposeFactor(1, 0)`, exposes latencies
  for `acid_stretch_min_input`, and forwards `exact` over `const float*` input / `float*` output.
- [x] **Step 4: Implement `stretch_offline`.** Short-circuit `1.0` and invalid inputs to `input.to_vec()`; compute
  `out_len = (input.len() as f64 / playback_rate as f64).round()`; pad input with trailing zeros when shorter than
  `acid_stretch_min_input(handle, playback_rate)`; call `acid_stretch_exact` into a padded output length; trim to
  `out_len`; destroy the handle; return input copy if the shim returns false/null.
- [x] **Step 5: Run tests and the full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 6: Update `## Progress` and commit** (`git commit -m "Pin Signalsmith Stretch and add offline stretch primitive"`).
  **Listen:** render `funky-drummer` at `HALF` and `DOUBLE` in `STRETCH` once the face is wired (Task 5/after Task 4)
  and note in Progress whether the break sounds smeared; this is the player's ear check, not a code gate.

---

### Task 2: Stretched playback in the CHOPPER engine

**Files:**
- Modify: `rust/crates/acid-core/src/chopper.rs`
- Test: `rust/crates/acid-core/tests/chopper.rs`

**Interfaces:**
- Consumes: `ChopperMachine`, `Chopper`, `Voice::set_sample`/`note_at`, `Region`, `SPEED_RATIOS`.
- Produces: `ChopperMachine::set_stretch`, `ChopperMachine::set_stretched`, `Chopper::set_stretch`,
  `Chopper::set_stretched`; note-on chooses the rendition and region as described in the spec.

- [x] **Step 1: Write the failing core tests** in `tests/chopper.rs`:
  - `stretch_mode_keeps_pitch_while_speed_repitches`: 600 Hz break, 16-step grid, set stretched renditions from
    `stretch_offline(..., 0.5/2.0)`, set speed `HALF`; with `set_stretch(true)` the first slice's dominant frequency
    stays 600 Hz (±20) and lasts about twice the `NORM` slice; with `set_stretch(false)` it is about 300 Hz.
  - `stretch_mode_at_norm_is_the_original_playback`: `stretch(true)` + speed `NORM` renders the same slice as
    `stretch(false)` + `NORM` (same length/pitch).
  - `stretch_mode_maps_slices_onto_the_stretched_break`: the second slice at `DOUBLE` has its boundaries scaled by
    `rendition.len()/sample.len()` and plays the matching source region (use the `per_slice_break` frequency helper).
  - `stretch_mode_falls_back_to_speed_without_a_rendition`: `set_stretch(true)` with no `set_stretched` output equals
    the `SPEED` `HALF`/`DOUBLE` output, not silence.
  - `stretch_is_sampled_at_note_on`: start a slice in `SPEED` `HALF`, toggle `set_stretch(true)` and `set_speed(NORM)`
    before the next note; the held voice keeps the speed it was struck with.
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement the engine changes.** `ChopperMachine` stores `stretch: bool`, `stretched_half:
  Option<Arc<[f32]>>`, `stretched_double: Option<Arc<[f32]>>`; `set_break` clears the two holdings; `set_stretched`
  stores them; `start_voice` computes the sample/region/hz before claiming the voice:
  - `stretch && speed != NORM`: use matching rendition when present and non-empty, region
    `Region { start: slice.start * scale, end: slice.end * scale, sustain: None }.clamped(stretched.len())` with
    `scale = stretched.len() as f32 / self.sample.len() as f32`, `hz = NATIVE_HZ`; otherwise tape fallback.
  - `NORM` or `!stretch`: original sample, original region, `hz = NATIVE_HZ * speed_ratio(speed)`.
  Forward both methods from `Chopper` to its machine (same exhaustive `PolySurface` unchanged).
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Play stretched CHOPPER slices at note-on"`).

---

### Task 3: `STRETCH` control, state, save v49, learning and face key

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`
- Modify: `rust/crates/acid-app/src/chopper_control.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Modify: `rust/crates/acid-app/src/ui/chopper_panel.rs`, `ui/tips.rs`, `ui/help.rs`
- Test: `rust/crates/acid-app/tests/chopper_live.rs`, `tests/persist.rs`, `tests/learn_live.rs`,
  `tests/performance.rs` (unit tests in `midi/performance.rs`), `tests/help_live.rs` if needed.

**Interfaces:**
- Consumes: `SharedState`, `ChopperControl`, `PerformanceTarget::Chopper`, `SavedChopper`, `SAVE_VERSION`.
- Produces: `DEFAULT_CHOPPER_STRETCH = false`; `SharedState::chopper_stretch()` / `set_chopper_stretch(bool)`;
  `ChopperControl::Stretch` (index 3, label `STRETCH`, learnable toggle); `ChopperBreak` unchanged until Task 4;
  `pub fn chopper_panel::stretch_cell(&PanelLayout, f32) -> Rect`.

- [x] **Step 1: Write the failing tests.**
  - `chopper_live.rs`: `the_chopper_face_has_a_stretch_key` (painted `STRETCH`, right/left geometry does not overlap
    `RESET`/right cluster, clicking toggles `shared.chopper_stretch()` and `state.dirty`); `a_chopper_control_can_be_learned_from_the_face`
    gains `ChopperControl::Stretch => chopper_panel::stretch_cell(&l)`; `stretch_is_learnable_and_toggles` exercises a
    learned CC/note toggle and no shipped template binding; existing face text assertions include `STRETCH`.
  - `persist.rs`: update `SAVE_VERSION` assertions to 49 and JSON version; add `a_v48_chopper_opens_with_stretch_off`
    and `the_v49_chopper_round_trips_stretch`; update `saved_chopper_control_bytes_are_pinned` to bytes 0/1/2/3.
  - `midi/performance.rs` catalogue tests: all chopper controls have distinct ASCII labels/tips; `Stretch` is Toggle,
    no pickup; `saved_chopper_control_bytes_are_pinned` keeps old bytes and adds 3.
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement state, control, save and learning.** Add the atomic + default/getter/setter; append
  `ChopperControl::Stretch` after `Amount` (update catalogue doc: order is not face order; saved bytes pinned);
  implement read/publish/value_text/tip/learn target and every exhaustive arm in `midi/performance.rs` as listed in
  Files and Interfaces; persist `SavedChopper.stretch` appended after `bars`, default false, `SAVE_VERSION = 49`,
  exhaustive save/apply arms; add `stretch_cell`/`draw_stretch` key in `chopper_panel.rs` using `controls::switch_key`
  with id `"chopper-stretch"`, learn outline/pick, click toggles and marks dirty; add/update tips and help line.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Add the CHOPPER STRETCH control, v49 save and learn target"`).

---

### Task 4: UI-thread renditions, renderer wiring and audio-path tests

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`ChopperStretch`, `ChopperBreak.stretch`, `attach_chopper_stretch`,
  `set_chopper_break` preservation)
- Create: `rust/crates/acid-app/src/chopper_stretch.rs`, modify `lib.rs`
- Modify: `rust/crates/acid-app/src/audio/renderer.rs`, `main.rs`
- Test: `rust/crates/acid-app/tests/chopper_live.rs`, `tests/no_alloc.rs` (and any test constructing `ChopperBreak`
  literals).

**Interfaces:**
- Consumes: Task 1's `stretch_offline`, Task 2's `set_stretch`/`set_stretched`, Task 3's `chopper_stretch()` state.
- Produces: `ChopperStretch`, `ChopperBreak.stretch`, `attach_chopper_stretch`, `chopper_stretch::{render_break,
  prepare, pump}`, renderer wiring and `main`'s per-frame pump.

- [x] **Step 1: Write the failing tests.**
  - `chopper_live.rs`: `stretch_renditions_are_prepared_only_when_asked` (`prepare`/`pump` with stretch off does
    nothing; with stretch on publishes `half`/`double` with expected lengths and leaves `SPEED` mode path untouched);
    `marker_moves_keep_renditions_and_a_break_swap_clears_them` (`set_chopper_break` same sample `Arc` preserves pointer;
    new sample/rate drops it; `prepare` recomputes; stale `attach_chopper_stretch` ignored); `stretch_mode_plays_half_speed_at_the_breaks_own_pitch`
    and `speed_mode_still_repitches_the_break` through `AudioRenderer` (a 600 Hz break at `HALF`: ~600 Hz with STRETCH
    prepared, ~300 Hz with STRETCH off; single note slice duration roughly doubled in STRETCH).
  - `no_alloc.rs`: add `a_stretching_chopper_allocates_nothing_in_the_mix_path` (or extend the existing chopper test):
    build break, set `chopper_stretch(true)` and `HALF`, call `chopper_stretch::pump(&rack, RATE)` before the measured
    window, render warm-up then 25 blocks through `Mixer`, assert peak > 0 and `count() == 0`.
- [x] **Step 2: Run and confirm the failures.**
- [x] **Step 3: Implement the state/rendition seam and renderer wiring.**
  Add `ChopperStretch`/`ChopperBreak.stretch` (preserve on same sample, drop on new sample), `attach_chopper_stretch`
  (pointer-checked); create `chopper_stretch.rs` with `render_break`, `prepare`, `pump` using exhaustive `DeviceKind`
  matches; call `pump` in `main::service_kits` after `fill_chopper_breaks` (and after rate republish on the same
  frame); in `renderer::service_chopper` when the `ChopperBreak` `Arc` changes call `set_break`, then
  `set_stretched(latest.stretch…)`; always call `chopper.set_stretch(self.state.chopper_stretch())`.
- [x] **Step 4: Run tests and full gates.**
- [x] **Step 5: Update `## Progress` and commit** (`git commit -m "Prepare CHOPPER stretch renditions on the UI thread"`).

---

### Task 5: The book, the fact list, the licence note and the screenshot

**Files:**
- Modify: `docs/guide/src/36-the-chopper.md`, `docs/guide/src/20-reference.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/README.md`; retake `docs/guide/src/img/chopper-face.png` (and `help-card.png` if the
  help line changed in Task 3)
- Modify: `README.md` (Licence/dependency note for Signalsmith Stretch MIT + C++ build requirement)

**Interfaces:**
- Consumes: Task 3/4's face, state and behaviour.
- Produces: guide pages, pinned facts, screenshots and the README's dependency note.

- [x] **Step 1: Update the guide pages.** `36-the-chopper.md`: the `STRETCH` key in the upper row (off at launch;
  lit = `HALF`/`NORM`/`DOUBLE` change duration at the same pitch; unlit = tape repitch), note-on sampling of mode and
  speed, MIDI learnability and save round trip. `20-reference.md`: face paragraph, CHOPPER gesture row for `STRETCH`,
  learnable list, and the MIDI list.
- [x] **Step 2: Update `docs/guide/check.sh`.** Replace the old `gone`/fact around `tape-style repitch and never a
  pitch-preserving time-stretch` with pinned facts for `STRETCH` (`STRETCH` key, pitch-preserved `HALF`/`DOUBLE`
  wording, learnable target) and a gone guard for the retired "never a pitch-preserving time-stretch" claim.
- [x] **Step 3: Update `README.md`.** Note Signalsmith Stretch (MIT) and Signalsmith Linear (MIT) as vendored
  dependencies with licence files, and the C++ compiler requirement for the `cc` shim.
- [x] **Step 4: Retake the affected screenshot(s).** Use the `docs/guide/src/img/README.md` recipe with a fresh
  Xvfb display and data dir, load `funky-drummer`, show the new `STRETCH` key on `chopper-face.png` (and retake
  `help-card.png` only if its printed line changed); record the command/state in `img/README.md`; kill the app and
  `Xvfb` by exact PID and confirm with `pgrep`.
- [x] **Step 5: Run `./docs/guide/check.sh` and commit** (`git commit -m "Document the CHOPPER STRETCH key"`).

---

### Task 6: Branch review (read-only reviewer, strong tier)

**Files:**
- None (review only; findings are fixed by the executor on this branch).

**Interfaces:**
- Consumes: the branch diff against `main`, the spec `docs/superpowers/specs/2026-12-27-chopper-stretch-design.md`, this
  plan's Files/Interfaces/Global Constraints/Review Focus blocks, and `AGENTS.md`.
- Produces: a written finding list; fixes, `## Progress` update and a green branch before the PR.

- [x] **Step 1: Dispatch a fresh read-only reviewer** (one that did not write the code; strong tier as AGENTS.md names)
  with the branch diff and the plan/spec blocks. It answers: does the branch do what the plan said and only that; does
  it break any AGENTS.md convention; what is left untested and is that deliberate; are the Review Focus cases covered.
- [x] **Step 2: Act on findings.** Fix code/test/doc findings on the branch, rerun the gates (Rust plus
  `./docs/guide/check.sh` if the guide moved), record what was found and done in `## Progress`, and commit.
- [x] **Step 3: Confirm no `takka-acid` or `Xvfb` left running** and the branch is ready for the PR.

---

## Progress

- Branch `add-timestretch`; plan and spec written. No task started yet.
- **Task 1 (Pin Signalsmith Stretch and the offline primitive)** — done. Vendored Signalsmith Stretch v1.3.2
  (`signalsmith-stretch.h`, `LICENSE-stretch.txt`) and Signalsmith Linear headers (`linear.h`, `fft.h`, `stft.h`,
  `approx.h`, `platform/fft-linear.h`, `LICENSE-linear.txt`) under `rust/crates/acid-core/third_party/signalsmith/`;
  added `build.rs` (cc, C++14, opt_level 2, rerun-if-changed) and `cc = "1"` build-dependency; wrote
  `src/stretch_shim.cpp` (mono C ABI over `SignalsmithStretch<float>` with `presetDefault(1, rate)` and
  `setTransposeFactor(1, 0)`, min-input query pads for `exact`'s seek length) and `src/stretch.rs`
  (`stretch_offline`, 1.0/invalid/refusal copy fallback, trailing-zero padding and trim to expected length).
  Tests `rust/crates/acid-core/tests/stretch.rs`: the four named tests all pass (TDD failure confirmed first:
  missing module/function). Gates from `rust/`: `cargo nextest run --workspace` (2671 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Committed as
  `Pin Signalsmith Stretch and add offline stretch primitive`. Ear check of `funky-drummer` at `HALF`/`DOUBLE` in
  `STRETCH` still pending the face wiring (Task 4/5).
- **Task 2 (Stretched playback in the CHOPPER engine)** — done. `ChopperMachine` now stores `stretch`, `stretched_half`
  and `stretched_double`; `set_break` clears both renditions, `set_stretch`/`set_stretched` are forwarded on
  `Chopper`, and `start_voice` resolves the sample/region/hz before claiming a voice: `STRETCH` with `HALF`/`DOUBLE`
  uses the matching non-empty rendition with the slice region scaled by `rendition.len()/sample.len()` at
  `NATIVE_HZ`; `NORM` or `STRETCH` off uses the original at `NATIVE_HZ * speed_ratio(speed)`; a missing rendition falls
  back to tape speed. Mode and speed are snapshotted at note-on. Tests in `rust/crates/acid-core/tests/chopper.rs`:
  `stretch_mode_keeps_pitch_while_speed_repitches`, `stretch_mode_at_norm_is_the_original_playback`,
  `stretch_mode_maps_slices_onto_the_stretched_break`, `stretch_mode_falls_back_to_speed_without_a_rendition`,
  `stretch_is_sampled_at_note_on` all pass (TDD compile failure confirmed first). Gates from `rust/`:
  `cargo nextest run --workspace` (2676 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` all green. Committed as `Play stretched CHOPPER slices at note-on`.
- **Task 3 (`STRETCH` control, state, save v49, learning and face key)** — done. `DEFAULT_CHOPPER_STRETCH = false`
  and `SharedState.chopper_stretch` with `chopper_stretch()`/`set_chopper_stretch(bool)`. `ChopperControl::Stretch`
  appended after `Amount` in `ALL` (index 3, `STRETCH`, tip `ChopperStretch`, `ON`/`OFF` value text, `Toggle` kind,
  no pickup, learn target); every exhaustive `ChopperControl` match in `midi/performance.rs` gained `Stretch`, and
  `saved_chopper_control_bytes_are_pinned` pins bytes 0/1/2/3. `ChopperControl` order documented as saved-target order,
  not face order. `SavedChopper.stretch` appended after `bars` with `#[serde(default)]` false, `SAVE_VERSION = 49`,
  exhaustive save/apply arms for CHOPPER only; v48 documents open with `STRETCH` off and v49 round-trips true. Face:
  `chopper_panel::stretch_cell` at the left of `perform_top` (104 design px), `control_id(Stretch) = "chopper-stretch"`,
  `draw_stretch` with learn outline/pick, click toggles and marks `state.dirty`. `tips::Control::ChopperStretch` added
  and `ChopperSpeed` reworded for both modes; the CHOPPER help line now reads
  `CHOPPER: break card; STRETCH, SPEED, REPEAT RANDOM, AMOUNT` (58 chars, fits the 64-char budget). Tests:
  `the_chopper_face_has_a_stretch_key`, `stretch_is_learnable_and_toggles` (learned CC and note toggles on the press
  edge, no shipped template binds any chopper control), face/label/geometry updates, `a_chopper_control_can_be_learned_from_the_face`
  handles `Stretch`, `a_v48_chopper_opens_with_stretch_off`, `the_v49_chopper_round_trips_stretch`,
  `saved_chopper_control_bytes_are_pinned` (0/1/2/3), `chopper_targets_are_in_the_device_section`,
  `a_chopper_control_learns_from_a_cc`, `the_chopper_speed_and_stretch_tips_describe_both_modes`, and the help live
  line; TDD compile failures confirmed first. Gates from `rust/`: `cargo nextest run --workspace` (2680 passed, 1
  skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Committed as
  `Add the CHOPPER STRETCH control, v49 save and learn target`. Guide, README and screenshots untouched (Task 5).
- **Task 4 (UI-thread renditions, renderer wiring and audio-path tests)** — done. `state.rs` gains `ChopperStretch
  { half, double }`, `ChopperBreak.stretch: Option<Arc<ChopperStretch>>`, and `attach_chopper_stretch(source, stretch)
  -> bool` (ignores a stale sample `Arc`); `set_chopper_break` keeps the renditions when the published sample `Arc` is
  pointer-equal and drops them on a new sample. New `chopper_stretch.rs` (`render_break` via `stretch_offline` at 0.5 and
  2.0, `prepare`, `pump` with exhaustive `DeviceKind` matches) is exported from `lib.rs`; `main::service_kits` calls
  `pump(&self.rack, rate)` after `fill_chopper_breaks` (covering the rate-change republish in the same frame).
  `renderer::service_chopper` re-attaches `latest.stretch` after `set_break` when the break `Arc` changes and calls
  `chopper.set_stretch(self.state.chopper_stretch())` each block. Tests: `chopper_live.rs`
  (`stretch_renditions_are_prepared_only_when_asked`, `marker_moves_keep_renditions_and_a_break_swap_clears_them`
  incl. rate-change republish, `stretch_mode_plays_half_speed_at_the_breaks_own_pitch`,
  `speed_mode_still_repitches_the_break`) and `no_alloc.rs`
  (`a_stretching_chopper_allocates_nothing_in_the_mix_path`) all pass (TDD compile failure confirmed first). Gates
  from `rust/`: `cargo nextest run --workspace` (2685 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Committed as
  `Prepare CHOPPER stretch renditions on the UI thread`. Guide/README/screenshots untouched (Task 5).

- **Task 5 (The book, the fact list, the licence note and the screenshot)** — done. `docs/guide/src/36-the-chopper.md`
  documents the `STRETCH` key at the far left of the upper row, off at launch, the unlit tape-repitch and lit
  pitch-preserving (`HALF` twice the time, `DOUBLE` half the time, both at the same pitch; `NORM` unchanged) readings,
  note-on sampling of both `SPEED` and `STRETCH`, the fallback to tape speed until the renderings are ready, marker edits
  keeping the renderings, learnability and the save round trip. `docs/guide/src/20-reference.md` adds the `STRETCH`
  gesture row, face paragraph, learnable/MIDI list and the updated `SPEED` wording; `docs/guide/src/04-the-face.md` and
  `docs/guide/src/10-performance-row.md` record `STRETCH` at the far left beside the `RESET` placement.
  `docs/guide/check.sh` replaces the retired tape-only fact with Phase 55 pins for the `STRETCH` key, the
  pitch-preserved `HALF`/`DOUBLE` wording and the learnable target plus gone guards for
  `tape-style repitch and never a pitch-preserving time-stretch` and `Time-stretching is not in this machine yet`.
  `README.md` names Signalsmith Stretch and Signalsmith Linear as vendored MIT dependencies with their licence files and
  notes the C++ compiler needed by the `cc` shim. `docs/guide/src/img/chopper-face.png` and `help-card.png` were retaken
  from fresh Xvfb displays (`:77`, `:78`, both `2000 1400`, windows `1960x1340`) and fresh data directories
  `/tmp/takka-guide-55-chopper` (loading `funky-drummer` from the break banks) and `/tmp/takka-guide-55-help` (`F1`),
  with the session and rows recorded in `docs/guide/src/img/README.md`; the debug app and both Xvfb servers were killed
  by exact PID and `pgrep` showed only the pre-existing release instance. `./docs/guide/check.sh` printed `guide: ok`.
  Committed as `Document the CHOPPER STRETCH key`.

- **Task 6 (Branch review)** — review round 1 findings and dispositions. Important 1 (short-input padding/trim path
  untested): added `a_short_input_uses_the_padding_path_and_trims_to_the_expected_length` in
  `acid-core/tests/stretch.rs` (64/256/2000-sample inputs at 0.5 and 2.0) and
  `a_short_break_prepares_finite_renditions` in `chopper_live.rs`. Important 2 (a refused `stretch_offline` returns the
  input unchanged, which was stored as a rendition and played like NORM instead of ruling 3's tape fallback): `start_voice`
  now validates a rendition's length against the speed detent (`rendition_matches`) and falls back to tape otherwise;
  added `stretch_mode_falls_back_when_a_rendition_has_the_wrong_length` in `chopper.rs`. Minor 2
  (`stretch_cell` scaled by screen scale instead of the row unit like its siblings): now derives `unit` from
  `l.perform_top.height() / layout::PERFORM_TOP_ROW_HEIGHT` and scales `STRETCH_KEY_WIDTH` by it. Minor 1: the two
  AGENTS.md commits earlier on this branch (`a4102d7` local-only web search, `bedeabc` documentation-only gates) were
  requested by the player on this branch before the plan and are intentional. Minor 3 (old `ChopperStretch`/`ChopperBreak`
  Arcs can free on the audio thread when a break or marker swap retires the last reference): this extends the existing
  `ChopperBreak`/`Kit`/pattern retirement exception already named in `audio/renderer.rs`; recorded as an accepted
  limitation for this round (the audio path allocates nothing and no C++ runs in it). The pending ear check of
  `funky-drummer` at `HALF`/`DOUBLE` remains the player's audition before merge; it is not a code gate. Gates after these
  fixes from `rust/`: `cargo nextest run --workspace` (2688 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; `./docs/guide/check.sh` prints
  `guide: ok`.

- **Task 6 review round 2 (explicit `main...HEAD` diff artifact):** clean — no Critical/Important findings. The reviewer
  verified the round-1 fixes in the diff, all conventions/save/learn/audio-path/doc rules, and every Review Focus case.
  Minor cleanup applied after the re-review: removed the duplicated finite assertion in `stretch.rs`'s norm test and
  tightened `rendition_matches` to the exact rounded length (`< 0.5`) so a refused copy cannot pass for a tiny break;
  the remaining minor notes (padded short-burst alignment, malformed-non-finite end-to-end, renderer mid-slice toggle,
  recorded ear audition / Arc-retirement deferral) are recorded as coverage notes with no blocking gap. Gates after
  cleanup: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` (`guide: ok`) all green. Branch ready for the PR; the player's
  `funky-drummer` ear audition remains the pre-merge listen.

- **Ear audition:** the player checked `funky-drummer` at `HALF` and `DOUBLE` in `STRETCH` by ear after the phase-55
  follow-up (plan 02) and is happy with the sound; the pre-merge listen is satisfied.
