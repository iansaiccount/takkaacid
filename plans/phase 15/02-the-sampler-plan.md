# The Sampler — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.
> Steps use `- [ ]` checkboxes.

**Goal:** a third device kind, `SAMPLER` — a polyphonic, multisampled, *pitched* machine with the 303's tone section in front of a sample
reader, two routable LFOs, a patch box of sixteen factory patches, `SAVE_VERSION` 21, and the sample-identity seam that lets phase two load
the player's own WAVs without rewriting any of it.

**Architecture:** `acid-core/src/voice.rs` gains a private `Source` enum so one `Voice` can be fed by the 303's `Oscillator` or by a sample
reader — the tone stage (envelope-modulated filter, accent pulse, glide, velocity, tuning) stays single-copy. `acid-core/src/sampler.rs`
owns a ten-voice `SamplerMachine` (a `Performer` like `DrumMachine`) driven by the same `Sequencer`, with stealing, and an `Lfo` module.
`acid-app` owns the device: `DeviceKind::Sampler`, a `Machine::Sampler` arm whose patch is an `Arc<CompiledPatch>` published through an
`ArcSwap` the way a kit is, `main` compiling patches wherever it already decodes kits, an eight-slot note set per device so the keyboard can
play chords, and a face whose LFO row sits in the band the 303 gives its performance row.

**Tech Stack:** Rust 2024, `acid-core` (DSP, no dependencies beyond `std`), `acid-app` (egui 0.37 / eframe, cpal, midir, serde,
`arc-swap`), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 15/01-the-sampler.md` — read it first. Its approach tables are the record of the player's calls (zones are a pure
sample map, the knobs are the machine's, the sampler is polyphonic), its `## The how` is what this plan implements, and its
`## The seam phase two uses` is why four of the fields below exist now rather than later.

**Base:** `main` via `phase-14-compressor` (PR #34, open). Cut this phase's branch `phase-15-sampler` from it; when #34 merges, rebase and
retarget the PR to `main`.

## Global Constraints

- **The 303 does not move.** After Task 1, the acid's engine renders exactly what it rendered before. `tests/voice_*.rs`, `tests/accent.rs`,
  `tests/gain_staging.rs` and `tests/waveform.rs` are the net and must pass **unmodified**; if a test needs editing, the refactor is wrong,
  not the test.
- **The default console's bytes do not move.** `the_console_still_writes_these_bytes` and `tests/fixtures/console_default.bin` stay
  byte-identical; `tests/fixtures/session_v16.json` is never regenerated.
- **`SAVE_VERSION` 21.** Every new field `#[serde(default)]`, so a version-20 document opens with every sampler on the first factory patch
  and both LFOs flat. `tests/persist.rs` pins the bytes and the migration.
- **No allocation, no lock on the audio path.** A patch resolves where it is published; the audio thread reads `Arc`s and walks samples.
  `tests/no_alloc.rs` gains a sampler window (a patch playing, both LFOs moving, a key held).
- **One catalogue per kind of control.** `DeviceKind`, `SamplerKnob`, `Lfo::Shape`, `Lfo::Dest` each have `ALL` and an index *derived*
  from it; every `match` on them is written out (no `_` arm), and no `==` on one. `Knob::ALL` remains the acid's and is not reused.
- **A `tips::Control` for every pointer-landable control** the face adds, each with a named `egui::Id`; no font glyphs.
- **The save file is a contract**: the sixteen factory patches are *code* (`include_bytes!`), so a session stores a patch **name**; the
  player's own zones (phase two) are the only sample data a file ever carries, and `SavedSampler.zones` exists from Task 6 to carry them.
- **Panel behaviour is tested through `draw_panel`** in `tests/*_live.rs`, with the harness in `tests/common/mod.rs` — no second geometry.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`,
  plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes this phase implies, each with the test that owns it, in the task below.

1. **The 303 sounds different after the refactor.** The single riskiest change: `Voice` gains a source. Task 1 — the nine existing
   `voice_*`/`accent`/`gain_staging` tests unmodified, plus `an_oscillator_voice_is_the_303_still`.
2. **A freshly added sampler is silent.** Nothing compiles its patch, or compiles it at the wrong rate. Task 5 —
   `a_sampler_device_is_audible_the_block_it_is_added`, `a_rate_change_recompiles_the_patch`.
3. **An allocation appears on the audio path.** A patch compiled lazily, an `Arc` cloned per block, a `Vec` for the voices. Task 5 —
   `a_sampler_in_the_rack_allocates_nothing`.
4. **Polyphony that leaks or never steals.** A pad's release eating all ten voices, or a chord stealing the note being played. Task 3 —
   `ten_voices_steal_the_quietest`, `a_release_does_not_eat_the_pool`.
5. **`slide` on a sampler that clicks or does nothing.** The 303's glide is the seam; a sample source must glide by ratio. Task 1 and Task 3
   — `a_sample_voice_glides_between_notes`, `a_slide_step_glides_the_ratio`.
6. **An old file turning into a sampler.** A version-20 document must open as it was. Task 6 — `a_v20_document_opens_with_no_samplers`.
7. **The face at 0.65×.** Eight cells in the performance band, the seven knobs, the patch heading. Task 7 —
   `the_sampler_face_fits_the_smallest_window`.

---

### Task 1: `Voice` gains a source — the seam

**Files:**
- Modify: `rust/crates/acid-core/src/voice.rs`
- Test: `rust/crates/acid-core/src/voice.rs`'s `mod tests`, and `rust/crates/acid-core/tests/voice_source.rs` (new)

**Interfaces:**
- Consumes: `Oscillator`, `Envelope`, `MultimodeFilter`, `param::{cutoff_hz, env_mod, decay_seconds, accent_amount}` as they are.
- Produces: `Voice::oscillator(sample_rate: f32) -> Voice`; `Voice::sample(sample_rate: f32, sample: Arc<[f32]>, root_hz: f32) -> Voice`;
  `Voice::note_on(&mut self, hz: f32, velocity: f32, accent: bool)`; `Voice::release(&mut self)`; `Voice::render(&mut self, out: &mut [f32])`;
  `Voice::is_idle(&self) -> bool`; `Voice::level(&self) -> f32`; `Voice::age(&mut self) -> u64` (**not** in `Envelope`). The old
  `Voice::new` keeps its signature as `Voice::oscillator`'s alias only if every caller is in the same crate — otherwise it becomes
  `oscillator` everywhere.

**Steps:**

- [ ] **Step 1: Write the failing test** — `acid-core/tests/voice_source.rs`:

```rust
// A sample source is pitched by the note against its root, and follows the same tone stage as the oscillator.
#[test]
fn a_sample_voice_plays_the_note_its_root_is_tuned_to() {
    // A 1 kHz sine at 48 kHz, one second, its root at A4 (440 Hz).
    let sample: Arc<[f32]> = sine(1000.0, 48_000.0, 1.0).into();
    let mut voice = Voice::sample(48_000.0, Arc::clone(&sample), 440.0);
    voice.note_on(440.0, 1.0, false);           // unity ratio: the file as recorded
    // …render one block and assert the output's dominant frequency is the file's (1 kHz), within a few Hz.
}

#[test]
fn a_sample_voice_glides_between_notes() {
    // The 303's glide is the seam: ratio follows `hz / root_hz`, and `slide` moves it over the glide time.
    // Assert the measured frequency moves monotonically from the first note's to the second's across a glide.
}

#[test]
fn an_oscillator_voice_is_the_303_still() {
    // The refactor's own guard: a fresh oscillator voice at 55 Hz, accent off, renders the same first 64 samples as the
    // committed expectation (captured from the pre-refactor build in the same commit, as a byte slice in the test file).
}
```

- [ ] **Step 2: Run it and watch it fail** — `cd rust && cargo test -p acid-core --test voice_source`
  Expected: FAIL to compile, `no function or associated item named 'sample'`.

- [ ] **Step 3: Implement** — in `voice.rs`, replace the `oscillator: Oscillator` field with
  `source: Source` where `enum Source { Oscillator(Oscillator), Sample { sample: Arc<[f32]>, position: f32, ratio: f32, root_hz: f32 } }`,
  keep every other field, and give the render loop one arm per source (the oscillator's existing code moves verbatim into its arm). A sample
  is read with **linear interpolation** at `position`, advanced by `ratio` per sample, and wraps at its loop region when it has one. Add
  `age` (a monotonic `u64` set on `note_on`) and `level()` (the amp envelope's value). `Engine` calls `Voice::oscillator`.

- [ ] **Step 4: Run the tests and make them pass** — `cargo test -p acid-core`
  Expected: PASS, and **the nine existing voice tests untouched**.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "feat(core): a voice can be fed by a sample, and the 303 does not hear it"
```

---

### Task 2: The LFO

**Files:**
- Create: `rust/crates/acid-core/src/lfo.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (`pub mod lfo;`)
- Test: `rust/crates/acid-core/tests/lfo.rs`

**Interfaces:**
- Consumes: `param::lfo_rate_hz(k: f32) -> f32` (already exists).
- Produces: `lfo::Shape { Sine, Triangle, Square, Saw }` with `ALL: [Shape; 4]` and a derived `index()`;
  `lfo::Dest { Pitch, Cutoff, Amp, Pan }` with `ALL: [Dest; 4]`, `index()`, and `amount(knob: f32) -> f32` (the per-destination depth law);
  `lfo::Lfo::new(sample_rate: f32)`; `set(rate_knob: f32, shape: Shape, dest: Dest, depth: f32)`; `advance(&mut self, out: &mut [f32])`;
  `value(&self) -> f32` in `-1.0..=1.0`.

**Steps:**

- [ ] **Step 1: Write the failing test** — `acid-core/tests/lfo.rs`:

```rust
#[test]
fn every_shape_stays_inside_its_range() {
    // Each shape over ten seconds at full depth: min >= -1.0, max <= 1.0, and a sine crosses zero twice per cycle.
}

#[test]
fn the_rate_is_the_one_the_chorus_uses() {
    // The same `param::lfo_rate_hz` the chorus and phaser share: a rate knob of 0.0 is LFO_MIN_HZ, 1.0 is LFO_MAX_HZ.
}

#[test]
fn the_destination_sets_the_depth_law() {
    // `Dest::Pitch.amount(1.0) == 12.0` semitones, `Cutoff` 4 octaves, `Amp` 0.5, `Pan` 1.0 — the four numbers the design names.
}
```

- [ ] **Step 2: Run it and watch it fail** — `cargo test -p acid-core --test lfo` (expected: no module).

- [ ] **Step 3: Implement** — a normalised phase `0.0..1.0` advanced by `rate / sample_rate` per sample, `shape` mapped from the phase, and
  `advance` writing one value per output sample (the machine multiplies it by the destination's law). No allocation, no branches per sample
  beyond the shape match — which is a `match` written out in full.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-core --test lfo`.

- [ ] **Step 5: Gates and commit** — as Task 1, message `feat(core): a general lfo, with four shapes and four destinations`.

---

### Task 3: `SamplerMachine` and `Sampler` — polyphony, zones, stealing

**Files:**
- Create: `rust/crates/acid-core/src/sampler.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`

**Interfaces:**
- Consumes: `Voice` (Task 1), `Lfo` (Task 2), `sequencer::{Performer, Sequencer}`, `pitch::step_hz`.
- Produces: `sampler::Zone { sample: Arc<[f32]>, root_hz: f32, key_low: u8, key_high: u8, level: f32, looped: bool }`;
  `sampler::Patch { name: &'static str, zones: Vec<Zone>, launch: [f32; 6] }`;
  `sampler::Sampler::new(sample_rate: f32, patch: Arc<Patch>)`; `set_patch(&mut self, patch: Arc<Patch>)`; `set_params(&mut self, tone: [f32; 6], lfos: [LfoSetting; 2], zone: u8)`;
  `Sampler::note_on(&mut self, midi: u8, velocity: f32)`; `note_off(&mut self, midi: u8)`; and `impl Performer for Sampler`.
  `const VOICES: usize = 10;`

**Steps:**

- [ ] **Step 1: Write the failing tests** — `acid-core/tests/sampler.rs`, each with a two-zone patch built in the test (a 440 Hz sine
  zoned C3–B3 rooted at C3, a 880 Hz sine zoned C4–B4 rooted at C4):

```rust
#[test]
fn a_note_plays_the_zone_its_key_falls_in() {
    // Play C#3 and C#4; the first is the low zone's sample at its ratio, the second the high zone's. Measured dominant frequency.
}

#[test]
fn ten_voices_steal_the_quietest() {
    // Eleven notes held: the eleventh takes the voice whose envelope is lowest, and the loudest ten are still audible.
}

#[test]
fn a_release_does_not_eat_the_pool() {
    // Ten notes, all released, two blocks of release: the pool's idle count returns to ten and nothing is left gated.
}

#[test]
fn a_slide_step_glides_the_ratio() {
    // Two steps with `slide` on the second: the output's frequency moves monotonically between them.
}

#[test]
fn the_two_lfos_reach_their_destinations() {
    // LFO 0 → cutoff at full depth: a bright sample's high-frequency energy swings at the LFO's rate.
    // LFO 1 → amp at full depth: the output's envelope swings at the LFO's rate.
}

#[test]
fn a_sequenced_step_takes_a_voice_and_the_last_one_releases() {
    // A sixteen-step line with a long release: every step sounds, and the voice count stays at `VOICES`.
}
```

- [ ] **Step 2: Run them and watch them fail** — `cargo test -p acid-core --test sampler`.

- [ ] **Step 3: Implement** — `Sampler` = `Sequencer` + `SamplerMachine { voices: [Voice; VOICES], notes: [Option<u8>; VOICES], ages: [u64; VOICES], next_age: u64, lfos: [Lfo; 2], settings }`.
  `note_on` allocates (free voice → same note → lowest `level()` → oldest `age`), computes `hz = midi_to_hz(midi)` and calls `Voice::note_on`
  with the zone's `root_hz`, and the zone's `level`. `Performer::step` reads the step's pitch/octave/velocity/accent/slide, calls `note_on`
  for the previous note's `note_off` first unless the step slides, and `release` releases the sequence's note. `render` sums the voices and
  applies both LFOs to their destinations (pitch → the voice's ratio before `render`, cutoff → the filter's cutoff, amp → the sum, pan is the
  app's job and stays `Dest::Pan` only on the sampler's stereo path — in `acid-core` the sampler is mono like every machine and `Pan` is
  applied by the mixer, so **`Dest::Pan` is a no-op in this task and is wired in Task 5**; record that in the plan's Progress).
  A patch with a zone whose range the note misses is silent, not an error.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-core --test sampler && cargo test -p acid-core`.

- [ ] **Step 5: Gates and commit** — message `feat(core): a ten-voice sampler, with zones, stealing and two lfos`.

---

### Task 4: The note set — a device can hold a chord

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (the note/gate pair), `rust/crates/acid-app/src/audio/renderer.rs`
  (`midi_gate_on` and the acid-only note path), `rust/crates/acid-app/src/main.rs` or wherever the MIDI handler writes the note
- Test: `rust/crates/acid-app/tests/state_live.rs` (or the nearest existing home), `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: nothing from Task 3 (the machine is independent).
- Produces: `state::Notes` — eight slots, each an `AtomicU8` note number plus `0xFF` for empty, with `press(&self, midi: u8)`,
  `release(&self, midi: u8)`, `last(&self) -> Option<u8>`, `iter(&self) -> impl Iterator<Item = u8>`, and a `version(&self) -> u32` bumped on
  every change so a block that changes nothing costs one load. `SharedState::notes: Notes`; the old `note`/`gate` fields go.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
// state.rs's tests
#[test]
fn the_last_note_wins_and_a_release_frees_its_slot() { /* press 60, 64, release 64 → last is 60, iter is [60] */ }

// tests/mixer.rs
#[test]
fn the_303_plays_the_last_note_of_a_chord() {
    // Two notes pressed in one block: the acid's engine sounds the newer, which is exactly the behaviour the old pair had.
}
```

- [ ] **Step 2: Run them and watch them fail.**

- [ ] **Step 3: Implement** — `Notes` in `state.rs` (eight slots; a ninth press replaces the oldest slot; `release` clears its slot);
  `SharedState` holds one; the MIDI handler writes `press`/`release` instead of the pair; `AudioRenderer` reads
  `last()` for a machine that is not polyphonic and `iter()` for one that is (a `Machine::accepts_chords(&self) -> bool`, `false` for
  `Acid` and `Drums`, `true` for `Sampler`), calling `note_on`/`note_off` per note. The 303's behaviour must be indistinguishable: same note,
  same block, same gate.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test mixer --test state_live --test keys_live`.

- [ ] **Step 5: Gates and commit** — message `feat(panel): a device can hold eight notes, and the 303 still takes the last`.

---

### Task 5: The third kind, and a patch on the audio path

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs` (`DeviceKind`), `rust/crates/acid-app/src/audio/renderer.rs` (`Machine`, every arm),
  `rust/crates/acid-app/src/state.rs` (`adopt_patch`), `rust/crates/acid-app/src/main.rs` (compile a patch on add, on pick, on rate change)
- Create: `rust/crates/acid-app/src/sampler_patches.rs` (the pool table and one `SAMPLER INIT` patch in this task; the sixteen arrive in Task 8)
- Test: `rust/crates/acid-app/tests/mixer.rs`, `rust/crates/acid-app/tests/no_alloc.rs`, `rust/crates/acid-app/tests/devices_live.rs`

**Interfaces:**
- Consumes: `sampler::{Sampler, Patch, Zone}` (Task 3), `Notes` (Task 4), `wav::decode`, `state::adopt_kit`'s shape.
- Produces: `DeviceKind::Sampler` (with `name()`, `ALL`, `default_name`, `every match` written out); `Machine::Sampler { sampler, patch: Arc<Patch> }`;
  `sampler_patches::compile(patch: &Patch, rate: f32) -> Arc<Patch>` (bundled bytes → `Arc<[f32]>` per zone) and
  `sampler_patches::first_patch(rate: f32) -> Arc<Patch>`; `SharedState::adopt_patch(patch: Arc<Patch>)` over an `ArcSwap`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
// tests/mixer.rs
#[test]
fn a_sampler_device_is_audible_the_block_it_is_added() {
    // A rack with one sampler, its `INIT` patch, a note pressed: the master peak is above zero on the next block, with no patch
    // compiled by the test itself.
}

#[test]
fn a_rate_change_recompiles_the_patch() {
    // The path `main` uses for kits, called for a sampler: the sample's length changes and the pitch does not.
}

// tests/no_alloc.rs
#[test] // a window inside `the_audio_path_never_allocates`, the pattern the file already uses
fn a_sampler_in_the_rack_allocates_nothing() {
    // One sampler device, a note held, both LFOs at full depth and an LFO on cutoff: 1,000 blocks, zero allocations.
}
```

- [ ] **Step 2: Run and watch them fail** — expected: no `DeviceKind::Sampler`.

- [ ] **Step 3: Implement** — the catalogue variant (the compiler names every match site: `device.rs`'s `name`/`ALL`/`default_name`,
  `audio/renderer.rs`'s seven `Machine` matches, `persist`'s kind round trip, `ui`'s face dispatch, `midi`'s channel filter);
  `Machine::Sampler { sampler, patch }` with the refcount-compare-before-`set_patch` idiom `Machine::Drums` uses for a kit; `adopt_patch`
  cloning `adopt_kit`'s shape; `main`'s add/pick/rate-change arms compiling through `sampler_patches::compile`; and **`Dest::Pan`** wired
  here, in `render_slot`'s pan stage, as the one destination the core cannot apply.

- [ ] **Step 4: Run and make green** — `cargo test --workspace`.

- [ ] **Step 5: Gates and commit** — message `feat(device): the sampler, a third kind that is audible on its first block`.

---

### Task 6: The file at 21

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs` (`SavedDevice`, `SAVE_VERSION`, `saved_device_from`, `apply`, `sanitize`)
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/rack_recall.rs`

**Interfaces:**
- Consumes: the patch names from Task 5.
- Produces: `SavedSampler { patch: Option<String>, zone: u8, tone: [f32; 6], lfos: [SavedLfo; 2], zones: Vec<SavedZone> }` with
  `SavedLfo { rate: f32, shape: u8, dest: u8, depth: f32 }` and `SavedZone { source: String, root: u8, low: u8, high: u8, level: f32 }`, all
  `#[serde(default)]`; `SAVE_VERSION = 21`; the version pin renamed `the_save_version_is_pinned_at_twenty_one`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_v20_document_opens_with_no_samplers() { /* a v20 file with two acids opens as it was: no sampler fields, no panic */ }

#[test]
fn a_sampler_survives_a_round_trip() {
    // patch "CHOIR AHH", zone 2, a non-flat tone, LFO 1 on amp at 0.7: all back on load, and the LFO's shape/dest are the same variants.
}

#[test]
fn a_patch_name_nobody_ships_opens_the_first() { /* sanitize repairs the name and reports nothing, as a missing kit does */ }

#[test]
fn a_zone_index_past_the_patch_is_clamped() { /* zone 7 into a two-zone patch opens on the last zone */ }
```

- [ ] **Step 2: Run and watch them fail.**

- [ ] **Step 3: Implement** — the struct and the bump; `saved_device_from` reads the `SharedState`'s patch name (a `name` on `Patch`), zone,
  tone and LFOs; the load path publishes through `adopt_patch` **after** `sanitize` has resolved the name, and clamps `zone`; every
  `SavedDevice` literal in the tests gains `sampler: SavedSampler::default()`.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test persist --test rack_recall`.

- [ ] **Step 5: Gates and commit** — message `feat(persist): a sampler's patch, tone and lfos, at SAVE_VERSION 21`.

---

### Task 7: The face

**Files:**
- Create: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (dispatch by `showing_kind`), `rust/crates/acid-app/src/ui/tips.rs`
  (`SamplerKnob`-driven entries, `SamplerLfoDest`, `SamplerLfoShape`, `SamplerPatch`), `rust/crates/acid-app/src/ui/perm`/`knobs` as the
  existing rows require
- Test: `rust/crates/acid-app/tests/sampler_live.rs`

**Interfaces:**
- Consumes: `SamplerKnob` (a new seven-variant catalogue in `ui/knobs.rs` or a `sampler_panel` module of its own), `Lfo::{Shape, Dest}`,
  `sampler_patches`' names.
- Produces: `sampler_panel::draw(ui, state, shared, rects, scale, palette)`; `sampler_panel::patch_card` (the sixteen as rows, the current
  one lit); `tips::Control::{SamplerKnob(Knob), SamplerLfoDest, SamplerLfoShape, SamplerPatch}`.

**Steps:**

- [ ] **Step 1: Write the failing tests** — `tests/sampler_live.rs`, with the `tests/common` harness:

```rust
#[test]
fn the_seven_sampler_knobs_write_their_atomics() { /* drag each cell; assert the matching SharedState cell moved */ }

#[test]
fn the_lfo_row_writes_shape_and_destination() {
    // Click cell 3 of LFO 0 twice: dest cycles PITCH → CUTOFF → AMP → PAN → PITCH, and the saved byte follows.
}

#[test]
fn the_patch_heading_opens_the_sixteen() { /* click the heading, assert sixteen rows painted and the current one lit */ }

#[test]
fn picking_a_patch_writes_its_launch_and_keeps_the_lfos() {
    // Choose a patch whose launch differs; the six tone cells move to it, the two LFOs and `volume` do not.
}

#[test]
fn the_sampler_face_fits_the_smallest_window() {
    // At 0.65×: the seven knobs, eight LFO cells and the heading all inside the panel, and the eight cells do not overlap.
}
```

- [ ] **Step 2: Run them and watch them fail.**

- [ ] **Step 3: Implement** — the face draws the seven knob cells (one per `SamplerKnob`, with `ZONE` stepping through the patch's zones as
  it turns), the eight LFO cells in the `perform` band (`DEST` key, `RATE` knob, `SHAPE` key, `DEPTH` knob per LFO), the step row and the
  switch row as the acid's, the patch name as the heading, and the patch card over the band the way `effect_picker` does it. Every control
  gets a named id built from its catalogue index, never a literal.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live`.

- [ ] **Step 5: Gates and commit** — message `feat(panel): the sampler's face, its lfo row and its patch card`.

---

### Task 8: The pool and the sixteen patches

**Files:**
- Modify: `rust/crates/acid-app/src/sampler_patches.rs`, `rust/crates/acid-app/kits/…` (a `samples/` directory), `refresh.py`, `CREDITS.md`
- Test: `rust/crates/acid-app/tests/sampler_patches.rs`

**Interfaces:**
- Consumes: `Patch`, `Zone`, `SampleSource` (Tasks 3 and 5).
- Produces: `sampler_patches::POOL: [PoolEntry; 8]` and `sampler_patches::PATCHES: [Patch; 16]`, each with a `&'static str` name, and
  `first_patch(rate)` returning `SAMPLER INIT`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn every_patch_covers_the_keyboard_without_a_gap() {
    // For all sixteen: sorted zones' ranges are contiguous and reach low to high; no zone is empty (level > 0, root inside its range).
}

#[test]
fn every_bundled_sample_decodes() {
    // Each pool entry's bytes decode at 48 kHz to a non-empty `Arc<[f32]>` whose peak is above -40 dBFS.
}

#[test]
fn the_pool_fits_its_budget() {
    // The sum of `POOL`'s embedded bytes is under six megabytes, and no sample is longer than three seconds.
}

#[test]
fn the_sixteen_are_named_and_distinct() { /* names are ASCII, distinct, and the first is `SAMPLER INIT` */ }
```

- [ ] **Step 2: Run and watch them fail.**

- [ ] **Step 3: Implement** — fetch and shape the eight instruments with `refresh.py` (mono, 48 kHz, one velocity, trimmed, looped where
  the design says), write the `include_bytes!` table and the sixteen patches with their launch positions, and add the credits rows.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_patches`.

- [ ] **Step 5: Gates and commit** — message `feat(samples): a pool of eight and sixteen patches over them`.

---

### Task 9: The book

**Files:**
- Create: `docs/guide/src/NN-the-sampler.md`, a picture or two (`docs/guide/src/img/`), and their `img/README.md` rows
- Modify: `docs/guide/src/SUMMARY.md`, `20-reference.md`, the device-picker's page, `09-the-drum-machine.md` (a cross-reference),
  `docs/guide/check.sh`, `EAR_TESTING.md`, `plans/future/wishlist.md` (the sampler entry leaves), `plans/phase 15/00-phase-15.md`

**Steps:**

- [ ] **Step 1: Write the page** — what the machine is, the patch box and how to change a patch, the seven knobs (with `ZONE` as the sample
  chooser), the LFO row, and the sixteen by name with one line each on what they are for.
- [ ] **Step 2: Pin the facts** in `check.sh` and run `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: Pictures** — the sampler's face and the patch card, taken by the `AGENTS.md` procedure (a display checked for 2000×1400, the
  window at 1960×1340, rects from a throwaway `print_rects` example, the pointer parked), with `img/README.md` rows.
- [ ] **Step 4: The wishlist and the overview** — the sampler leaves `plans/future/wishlist.md` (it has a design and a plan now), and
  `00-phase-15.md` says what shipped.
- [ ] **Step 5: Gates and commit** — message `docs(guide): the sampler, its sixteen patches and its lfo row`.

---

## Progress

- **The design is approved** (`01-the-sampler.md`, 2026-12-12), after one builder check that caught a false claim about MIDI notes reaching
  the machine, a save-file contradiction (per-zone tone), and four decisions the player settled: knobs are the machine's, zones are a pure
  sample map, the sampler is **polyphonic**, and `Voice` gains a source so the 303's tone is single-copy.
- **Task 1 — `Voice` gains a source. Done.** `voice.rs` holds a private `Source { Oscillator, Sample }`; `Voice::oscillator` is
  the 303's and `Voice::sample(rate, arc, root_hz)` reads a file through the same tone stage. Proven by the new
  `tests/voice_source.rs`: a sample at its root plays the file's pitch, an octave up doubles it, `SLIDE` bends the ratio
  monotonically to the new note, and the file running out leaves a decay rather than a held sample. **The 303 did not move**:
  `an_oscillator_voice_is_the_303_still` pins the first 64 samples as bit patterns captured from the build before the refactor,
  and every existing `voice_*`/`accent`/`gain_staging`/`waveform` test passes **unmodified**. Rulings, each with its cost, are in
  the SDD ledger; the three that change the plan's Interfaces block:
  - `note_on` keeps its `(hz, accent)` signature and `note_at(hz, accent, velocity)` its own. The plan wrote
    `note_on(hz, velocity, accent)`, which no existing test could compile against; the Global Constraint wins over the Interfaces
    block. Cost if wrong: Task 3 calls `note_at` where the plan said `note_on` — same fields, no behaviour.
  - `Voice::new` stays, as a one-line alias of `Voice::oscillator`. The plan allowed it to disappear only "if every caller is in
    the same crate"; the integration tests are separate crates, so it does not. Cost if wrong: one extra name for one constructor.
  - `is_idle` was **not** added — `is_active` already answers that question, and a second name for one question is the bug the
    maintainability rules exist to stop. `waveform()` became `Option<Waveform>`, because a sample voice makes no waveform and the
    alternative was returning a shape it is not making. Both cost: a reader of Task 3's Interfaces finds `is_active` not `is_idle`.
  - Deferred to Task 3, where the caller is: `age()` (Task 3's Interfaces already give the machine `ages: [u64; VOICES]`, so a
    counter on the voice would be the same fact twice) and the loop region (a `Zone.looped` fact — no constructor in Task 1's
    Interfaces can express one). Cost if wrong: Task 3 widens the private `Source`, which it touches anyway.
- **Task 2 — the LFO. Done.** `acid-core/src/lfo.rs`: `Shape` and `Dest` are catalogues with `ALL` and a derived `index()`,
  `Dest::amount(knob)` is the one home of the four depth numbers (±12 semitones, ±4 octaves, ±0.5 gain, ±1 pan), and `Lfo`
  carries a free-running phase with `new`/`set`/`advance`/`value`. `tests/lfo.rs` pins all four shapes inside `-1.0..=1.0` and
  reaching both ends, the sine's two zero crossings a cycle, the rate as `param::lfo_rate_hz` at both ends of the travel, and the
  depth law at zero, half, full and past both ends of the knob. `chorus`/`phaser` keep their own inline phases — out of this
  round, and their sound is pinned by their own tests; the ruling and its cost are in the ledger.
- **Task 3 — the sampler machine. Done.** `acid-core/src/sampler.rs`: `Zone`/`Patch`/`Tone`, a ten-voice `SamplerMachine` that is the
  `Performer` (stealing the lowest level, then the oldest; a released voice returning to the pool), and `Sampler` = the 303's `Sequencer` +
  that machine. `tests/sampler.rs` has 14 tests: which zone a key reaches and what ratio its root gives it, a key in a gap being silent, a
  looped zone holding a note past the end of its file, both stealing tie-breaks, a release returning the pool, a slide bending the tape, the
  sequence taking and releasing voices, all four LFO destinations (pitch, cutoff, amp, and `pan` pinned as the mixer's no-op), and the
  machine's six tone knobs landing on every held voice. Rulings, in the ledger with their costs: `Tone` is a named struct rather than the
  plan's `[f32; 6]` (a positional array would be a second hand-kept list against Task 7's `SamplerKnob`, across a crate boundary); the
  `Performer` impl is the machine's, as `Drums` does it; `Zone.looped` wraps the whole file because a `bool` carries no loop region, so
  Task 8 must pick loop points at a zero crossing; `ZONE` has no engine reader yet (a key outside the map is silent, per the plan) and its
  audition is Task 7's; `Dest::Pan` is the mixer's and `Sampler::pan()` exposes it for Task 5. **A bug the tests caught:** re-stating the
  tone every block used to restart the glide, so a slide jumped to its destination at the first block boundary — `Voice::set_tuning_semitones`
  now returns early on an unchanged value, and `a_slide_survives_the_settings_being_re_stated_every_block` is the test that failed first.
- **Task 4 — the note set. Done.** `state::Notes`: eight atomic slots written round-robin, `press`/`release`/`release_all`/
  `last`/`iter`, and a `version` that moves only on a real change so an unchanged block costs one load. `SharedState` holds one and
  `midi_hz`/`midi_gate` are gone; the MIDI thread and the computer keyboard both press and release by note number, and
  `AudioRenderer::service_note` acts only when the version moves. Tests: four in `state.rs` and
  `the_303_plays_the_last_note_of_a_chord` in `tests/mixer.rs` — two notes in one block sound the newer, and releasing it hands the
  voice back to the one still held. Rulings (in the ledger with their costs): the MIDI thread's hand-off queue was already called
  `notes`, so it is now `waiting` and the held set has the plan's name; `accepts_chords` and the per-note dispatch move to Task 5,
  where a machine exists that can accept them; `keys::key_hz` became `keys::key_midi` (the set holds notes, and one place converts);
  and the 303 gains last-note priority **across releases** — a single note is unchanged, but releasing the newer of two now sounds
  the older instead of going silent.
- **Task 5 — the third kind, and a patch on the audio path. Done.** `DeviceKind::Sampler` (a third `ALL` entry, `name`, `has_kit`,
  `enabled`, the new `has_patch`); `Machine::Sampler { sampler, patch }` with all eleven arms plus `pan`; `service_sampler`, which
  swaps in a published patch on one refcount compare and re-states the six tone knobs, both LFOs and `ZONE`; Task 4's per-note
  dispatch (`follow_keys`: every held note is a voice, every voice the set no longer holds is released); `state::adopt_patch` /
  `set_patch` / `patch` over an `ArcSwapOption<Patch>`, `LfoParams` per LFO and a `ZONE` atomic; and `sampler_patches`, the pool,
  `compile`/`named`/`first_patch`/`silent`/`fill_if_silent`. `Dest::Pan` is wired in `render_slot`'s pan stage, which is the one
  destination the machine cannot apply. Tests: `a_sampler_device_is_audible_the_block_it_is_added` (the app's own order — the
  mixer's slot is built before the patch exists, and the patch arriving through `service_sampler` is what makes it sound),
  `a_rate_change_recompiles_the_patch` (twice the samples, the same pitch), `a_pan_routed_lfo_moves_the_sampler_across_the_bus`,
  a sampler window inside `the_audio_path_never_allocates` (three keys held, both LFOs moving, one on cutoff and one on pan), and
  `the_picker_offers_the_sampler_and_its_row_asks_for_one`. Rulings, in the ledger with their costs:
  - **The open decision, ruled: Task 5 ships a synthesised placeholder.** `kits/samples/init.wav` is a generated 0.6 s 110 Hz tone
    behind `POOL`/`SampleSource::Bundled`, exactly the shape Task 8's real pool takes, so Task 8 replaces one table and one file
    instead of writing the seam from the other end. Cost if wrong: if Task 8 forgets, a synthetic tone ships as `SAMPLER INIT`'s
    recording — so no page of the book may describe that patch's *sound* until Task 8 has replaced the file.
  - `Machine::accepts_chords` was **not** added. Task 4 deferred it, but `service_note`'s exhaustive match already answers the
    same question with a compile error where a kind is added; a predicate beside it would be a second answer to one question
    (rule 9). Cost if wrong: a reader looking for the deferred name finds the match instead.
  - **The sampler's six tone knobs are the six atomics the 303's face already draws.** The design's "the knobs are the machine's"
    makes a device's six cells its own, and `Parameters` already carried exactly those six, so `tone_of` is the one place they
    become a `Tone`. A second set of six would have been a second answer to "where is CUTOFF". Cost if wrong: a sampler and a 303
    in one rack share the *names* of six cells, which is correct only because a device is one machine for its life.
  - `adopt_patch` seeds the six knobs from the patch's launch (the load and pick path); `set_patch` publishes only (the rate
    reload). Two methods because a rate change must not move a hand's tone, exactly as `adopt_kit`/`set_kit` are two. Cost if
    wrong: one extra name where the plan's Interfaces block had one.
  - The LFO and `ZONE` storage landed here rather than in Task 7, because this task's own no-alloc test needs a way to route an
    LFO and `Parameters` is the seam the audio path reads. `set_lfo`'s production caller is Task 7's face (same push, one round);
    `set_zone` was **not** added, because nothing writes it yet and a dead `pub fn` is a second answer waiting to drift.
  - `Tone::LAUNCH` in `acid-core` gathers the launch patch from the six `DEFAULT_*_KNOB` constants that already exist, so the
    sampler opens on the 303's tone by construction rather than by a second list of six numbers.
  - Two tests moved because the catalogue grew, not because the behaviour did: `sanitize_repairs_a_devices_list`'s "a kind this
    build does not have" was `SAMPLER`, which is now real, so it is `UKULELE`; and `tests/rack.rs`'s hand-kept
    `ALL == [Acid, Drums]` became the relation `from_name(kind.name()) == kind` for every entry, which is rule 2's shape and
    a test that a new kind does not have to edit.
  - **The face is interim until Task 7.** A sampler draws the 303's knob and performance rows over its own six atomics and the
    303's step row under them; the six are live, and the `WAVEFORM` cell does nothing on this machine. Cost if wrong: a build
    between Tasks 5 and 7 shows one cell that lies, which is why Task 7 is in the same push and the book is not touched yet.
  - **A bug the audible test caught:** a key held while the machine still had no patch (the frame the device is added, before the
    frame that decodes one) had no zone to be struck into, and the version-gated `service_note` then never looked again. A
    `notes_stale` flag set by the patch swap re-reads the key set once; removing it is the mutation that fails the test.
- **Resume at Task 6.** Tasks 1-5 are committed and green; the tree is clean. `cargo test --workspace` 96 suites, clippy
  `-D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` → `guide: ok` (the book still has not moved: Tasks 1-5
  are engine and seam, and the page that describes the sampler is Task 9's). Anchors a resuming session needs:
  - `persist.rs:497` — `SAVE_VERSION: u32 = 20`; `SavedDevice` (its `kind` is `DeviceKind::name()`, so `SAMPLER` writes itself) and
    `sanitize`, which already repairs an unknown kind to `Acid` and a duplicate/blank name from `Device::default_name`.
  - `sampler_patches::named(name, rate)` and `first_patch(rate)` are the lookup a load resolves a saved name through;
    `state.adopt_patch` seeds the six tone knobs and `state.set_patch` does not. `state.lfo(i)`/`set_lfo(i, Setting)` and
    `state.zone()` are the four numbers a `SavedLfo`/`zone` need; `set_zone` still does not exist — Task 6's load path is its
    first caller.
  - `SavedDevice::from_mirror` infers `Drums` from a kit name and `Acid` otherwise; a version-11 file cannot name a sampler, so
    nothing changes there.
- **Task 6 — the file at 21. Done.** `SAVE_VERSION = 21`; `SavedDevice::sampler: SavedSampler` appended after `mix` with
  `#[serde(default)]`, and inside it `patch: Option<String>`, `zone: u8`, `lfos: [SavedLfo; LFOS]`, `zones: Vec<SavedZone>`
  (empty in this phase, skipped when empty). `SavedLfo` and `SavedZone` carry `#[serde(default)]` on every field, and
  `SavedLfo::default()` is written *from* `lfo::Setting::default()` so "a machine nobody routed" is one answer. Tests:
  `a_v20_document_opens_with_no_samplers` (the field removed from a serialized device, then read back), `a_sampler_survives_a_round_trip`
  (patch name, both LFOs, the hand's tone, and the name resolving to the patch the audio thread reads),
  `a_patch_name_nobody_ships_opens_the_first`, `a_zone_index_past_the_patch_is_clamped`, the pin renamed
  `the_save_version_is_pinned_at_twenty_one`, and `rack_recall`'s document gained a sampler device whose half the recall test
  now reads back. Rulings, with their costs:
  - **`SavedSampler` carries no `tone`.** The plan's Interfaces block wrote `tone: [f32; 6]`, but the six are the device's own
    `knobs`, which every machine already writes and `apply_device` already pours — the sampler's tone *is* the 303's tone. A
    second copy of six floats in the same file would be a second answer to "where is CUTOFF", free to disagree with the first.
    Cost: a reader of the plan finds a field that is not there, and must look one level up at `SavedDevice::knobs`.
  - **The wanted patch name lives on the state** (`SharedState::want_patch`, a `Mutex<Option<String>>`, UI-thread only and
    never touched by the audio thread) rather than in a queue on `main` beside `kit_wanted`. Every load path — a song, a rack,
    a recall, a duplicate, the next launch — funnels through `apply_device`, so one writer and one reader (`fill_if_silent`)
    is right for all of them; a queue in `main` would have needed a call site in each. Cost: a non-atomic field on a struct
    that is otherwise atomics, and a lock the audio path must keep ignoring.
  - `fill_if_silent` now reads that name and publishes with **`set_patch`**, not `adopt_patch`: the document's six knobs are
    already poured and a patch arriving must not move a hand's work. `adopt_patch` is the *pick* path (Task 7), where the
    launch really is what should move them. Cost: `fill_if_silent` no longer seeds the tone; a device added from the picker
    arrives on the state's own launch, which is `Tone::LAUNCH` — the same six numbers — so nothing audible changed.
  - `sanitize` repairs an unknown patch name to **`None`**, not to the first patch's name: absence already means "the first
    patch" everywhere else in this file, so writing the name would be a second spelling of one meaning. The `zone` clamp is
    `sampler_patches::zone_count(name)` — off the *spec*, so a load does not decode a recording to count its zones — and falls
    back to the first patch's count when the file names none.
  - `SharedState::set_zone` returns, with `apply_sampler` as the caller Task 5's ledger said Task 6 would be.
  - Unrelated to the sampler and fixed on the way past: this task's edits to `tests/persist.rs` and `tests/rack_recall.rs`
    needed `SavedLfo`/`SavedSampler` in two fixtures — the fixtures are the file's "every field set to something a default
    would not produce" shape, so the sampler half is set only on a `SAMPLER`-kinded device.
- **Resume at Task 8 — the pool and the sixteen patches.** Tasks 1-7 are committed and green: `cargo test --workspace` 97
  suites, clippy `-D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` → `guide: ok`. Anchors:
  - `sampler_patches.rs` — `POOL` (one entry: the placeholder), `INIT` (a `PatchSpec` with one zone over 0..=127 at root 110 Hz),
    `PATCHES` (`[PatchSpec; 1]`), and the functions already name-driven: `compile`, `named`, `launch`, `ships`, `zone_count`,
    `first_name`, `first_patch`, `silent`, `fill_if_silent`, plus the per-rate decoded-pool cache `DECODED`. Task 8 replaces the
    pool, the patch table, the file beside it (`kits/samples/init.wav` — **the placeholder this plan's Task 5 ruling owns**) and
    adds the credits rows; nothing else in the tree needs to change for sixteen patches of several zones.
  - `kits/refresh.py` and `kits/CREDITS.md` — the fetch-and-shape script, and the page it generates from its own table; the
    "what was done to them" paragraph is the shape the sampler's rows should take. A `samples/` directory beside the drum kits'.
  - The card and the face read `PATCHES.len()` and `spec.zones.len()`; `tests/sampler_live.rs`'s row count and the card's height
    are both derived, so sixteen patches need no test edit either.
  - `ZONE`'s stepping is the one behaviour waiting on multi-zone patches (Task 7's ruling); the engine's half of it is
    `tests/sampler.rs`'s `a_note_plays_the_zone_its_key_falls_in`.
  - Then Task 9, and **the book is not optional before the PR**: Task 7 made the sampler visible.
- **Task 7 — the face. Done.** `ui/sampler_panel.rs` is the machine's own face: the six tone dials and `ZONE` in the knob band,
  the patch heading and the two LFOs' `DEST`/`RATE`/`SHAPE`/`DEPTH` twice in the band the acid gives its pattern, and the
  acid's step row under both (it plays the same `Pattern`). A `LfoControl` catalogue drives the row — `ALL`, a derived `index`,
  `is_dial`, `label`, `tip`, every `match` written out — and the two cycled keys take the next entry from `Dest::ALL`/`Shape::ALL`,
  so no second list of destinations exists. `sampler_panel::patch_card` paints one row per shipped patch with the playing one
  lit; a row asks for that patch with `device::Request::SetPatch(name)` and the card closes with its answer. `PanelState::
  sampler_card` is the card (opened by the heading, closed by CLOSE, a click outside, Escape — its rung is `dispatch::escape`'s
  first — and by `put_cards_away`). Tests: `tests/sampler_live.rs`, five of them — the six dials write their atomics, the DEST
  and SHAPE keys walk their catalogues, the heading opens the list and a row asks for the patch, a launch hands over its six
  positions and leaves the LFOs and the fader alone, and the face plus its card fit the smallest window (0.65×) with every cell
  inside its band and none overlapping. Rulings, with their costs:
  - **The heading lives in the LFO row's first cell — the finding this task stopped on, ruled by the player.** The row is
    `layout::knob_cells(area, 1 + LFOS * LfoControl::ALL.len())` = nine cells: the patch name, then four per LFO. It moves no
    existing band, and it reads the way the drum face's key row does. Cost: the LFO row's cells are one ninth of the band where
    the acid's performance cells are a seventh, so `DEST`/`RATE`/`SHAPE`/`DEPTH` are narrower than `OCT -`/`CLEAR` are — the
    0.65× test is what holds that, and it passes.
  - **There is no `SamplerKnob` catalogue.** The six dials are `crate::knobs::Knob`'s — `dials()` is `Knob::ALL` minus the
    `WAVEFORM` switch — so the sampler's captions, atomics and hover help are the acid's, which is what "one face a 303 player
    can already drive" means. A `SamplerKnob` re-listing the same six would be the renaming second list rule 6 forbids. Cost: a
    reader of the plan's Interfaces block looks for `SamplerKnob` and finds `Knob` plus `dials()`; and a sampler's `WAVEFORM`
    has no control at all, which is right — it has no oscillator.
  - **A pick is a request, and its launch lands without the sample rate.** `device::Request::SetPatch(name)` → `main` does
    `set_want_patch(name)` and `seed_tone(sampler_patches::launch(name))` — six numbers off the patch's *spec* — and the frame
    that knows the rate resolves the samples through `fill_if_silent`, which now re-resolves whenever the wanted name differs
    from the playing patch's. `seed_tone` is the half of `adopt_patch` that needs no rate, extracted so `adopt_patch` is one
    line over it and the two cannot land the six knobs differently. Cost: one more `Request` variant, one more `pub fn` on the
    state, and `fill_if_silent` is no longer only a first-frame fill — it is also where a pick lands, which is why its doc
    comment says so. A pick made before the stream opens is not lost; before this, it would have been.
  - **`ZONE` is a detent knob whose travel is the patch's own zone count**, read off the spec each frame and published on
    change, so a one-zone patch has a still knob rather than a lying one. Cost: with one patch there is nothing to step, so
    `the_six_sampler_dials_write_their_atomics` covers the six dials and Task 8's multi-zone patches are what will exercise the
    stepping; the `ZONE` cell is asserted present, in-band and reachable instead.
  - **Mutation checks, both restored:** replacing `shared.set_lfo(lfo, setting)` with a no-op fails
    `the_lfo_row_writes_shape_and_destination`; dropping the `device_request` assignment in `draw_panel` fails
    `the_patch_heading_opens_the_list_and_a_row_asks_for_it`. The tests were written after the face (the face was ruled before
    it was built), so these are the evidence that they bite rather than the record of a RED first.
  - **The book has not moved yet and must move before this is pushed.** This task is the first player-visible change of the
    phase: the sampler's page, its pictures and `check.sh`'s pins are Task 9's, in this same branch, and the PR must not open
    without them (`AGENTS.md`, *Documentation*).
- **Task 8 — the pool and the sixteen patches. Done.** `sampler_patches.rs` carries a pool of **eight instruments in 29 recordings**
  and **sixteen patches**, each with its own zones and launch tone; `kits/samples/` holds the files, `kits/refresh.py` fetches,
  measures, shapes and generates the page, and `kits/CREDITS.md` gains both halves of the sampler's story (the table of 29
  recordings with a measured note each, and what was done to them). Tests: `tests/sampler_patches.rs`, six of them — the sixteen are
  named, uppercased ASCII, distinct, and the first is `SAMPLER INIT`; every patch's sorted zones are contiguous from 0 to 127, each
  zone's level is in range and its root's note falls inside its own range; every bundled sample decodes and peaks above -40 dBFS; the
  pool is under six megabytes with no file longer than three seconds; **every zone's file repeats at the root its zone plays it at**;
  and a looped file's seam is a wave and not a step. `kits/samples/init.wav`, the placeholder this plan's Task 5 ruling owned, is
  deleted. Rulings, with their costs:
  - **The pool is twenty-nine recordings, not eight files.** The Interfaces block said `POOL: [PoolEntry; 8]`; a multisample needs
    one recording per register because a zone's root must be the recording's *own* fundamental — one file cannot honestly serve three
    roots. The design's "pool of eight" survives as eight **instruments**, which is the prefix of each pool name, and the test derives
    the eight from those prefixes rather than listing them again. Cost: a reader of the Interfaces block finds a longer table, and
    "eight" is a count of instruments rather than of files.
  - **The two choir patches became `ORGAN PAD` and `ORGAN STAB` — a player-visible change, and the one ruling here that needs the
    player's word.** Sonic Pi's only choir recording (`ambi_choir`) is a chord, not a note: its strongest partial is 638 Hz with a
    separate 278 Hz series beside it, so it has no single fundamental and cannot root a pitched zone. Neither collection holds a
    monophonic choir. VCSL's pipe organ open-flute stop is the closest sustained pad, so both patches ship over it, under names that
    match what a player hears. Cost if wrong: two of the design's sixteen names differ (`CHOIR AHH`/`CHOIR STAB`) — one row each in
    the table and one line in the book change them back, and the pool would need a recording that does not exist in either CC0
    collection.
  - **`KOTO TREM` is the recording's own tremolo, not an LFO.** The design's parenthetical said "(LFO on amp)", but an LFO belongs to
    the *machine* — a pick deliberately leaves both LFOs alone — so a patch cannot carry one. VCSL's Dan Tranh tremolo files make the
    patch's character part of its sound, which is what a factory patch should be. Cost: the design's parenthetical is not what ships.
  - **GLASS BELL and GLASS WASH are wine glasses, not a glockenspiel.** A glockenspiel bar is inharmonic: its autocorrelation at the
    nominal fundamental measured -0.36 to 0.30 across the files, so it cannot satisfy "a zone's root is the recording's fundamental"
    without a hand-kept exemption — exactly the kind of exception the pitch test exists to refuse. A wine glass is almost a sine
    (correlation 1.00), and VCSL has both struck (its `Releases`) and rubbed (its `Sustains`) takes. Cost: two recordings re-sourced;
    the bell is struck glass rather than a mallet on a bar.
  - **The loop seam takes a crossfade, not only a zero crossing.** `Zone.looped` wraps the whole file, so Task 3's ruling asked for a
    cut at a zero crossing; the test found that a crossing alone still steps 11% of peak at the wrap, because the recording's bow
    noise is not periodic. `refresh.py` now blends the last 10 ms with the material that *precedes* the cut — the material that leads
    into the first sample — so the wrap continues the wave. Cost: one more constant and a loop 10 ms shorter than it asks for.
  - **The loop test measures the wave, not zero.** "Both ends near zero" is not the property: at 1046 Hz a wave at 48 kHz moves a
    tenth of its own peak between two samples, so the first sample after a rising crossing is legitimately 8.6% of peak. The test
    measures each end against the file's own RMS sample step instead, which fails a cut through the slope and passes a cut at a
    crossing. Cost: a reader expecting a "near zero" test finds a slope test, and its threshold is derived from the file rather than
    a number.
  - **Mutation checks, both restored (backups, not `git checkout` — see the ledger):** a zone root moved a fifth (260.74 → 390.00)
    fails `every_zone_root_is_the_recordings_own_pitch`; a one-key gap (`key_high: 41` → `40`) fails
    `every_patch_covers_the_keyboard_without_a_gap`. Both were reverted and the suite re-run green.
  - **A tooling trap that cost a rewrite:** `git checkout -- <file>` on a file that is *uncommitted* restores HEAD, not the working
    tree, so it destroyed the new table once mid-mutation. Later mutations were applied and reverted with `cp` backups. Recorded in
    the ledger; the plan's own "two traps" list is the right place for it, and Task 9's session may want it there.
  - The pool is **4.9 MiB of the six-megabyte budget**; `cargo test --workspace` is 98 suites, clippy `-D warnings` and `cargo fmt
    --check` clean, `./docs/guide/check.sh` → `guide: ok`.
- **Resume at Task 9 — the book.** The sampler is now player-visible *and* its sounds are real, so every page of Task 9 may describe
  them: the sixteen names are in `sampler_patches::PATCHES`, their characters are the `launch` tones beside them, and `CREDITS.md`
  names what each recording actually is (which is where the book can point a reader who asks "is that really a koto?").
- **Task 9 — the book. Done.** `docs/guide/src/26-the-sampler.md` is the player's page: what the machine is (a 303 under the keys and a
  sampler over them, ten voices, the same `Pattern`), the patch box and what a pick does, the seven knobs with `ZONE`, the LFO row, the
  sixteen patches by name with one line each, and where the sounds come from. It is in `SUMMARY.md` under *Part II*, reached from the
  picker's page (`18`), the picker card's paragraph (`05`) and the drum machine's page (`22`); `20-reference.md` gains a gesture table
  for the sampler, a paragraph on what its face prints, and the `SAMPLER` row in the picker; `check.sh` pins twenty-one of its words;
  `EAR_TESTING.md` gains the nine things only ears settle; the wishlist says the sampler shipped, and `00-phase-15.md` gains
  `## What shipped`. Three pictures through `img/README.md`: `sampler-face.png`, `sampler-lfo.png` (a `-crop` of the same state) and
  `sampler-card.png`, taken on `Xvfb :95` at 2000×1400 with the window at 1960×1340 and a fresh `TAKKA_ACID_DATA_DIR`, the rects from a
  throwaway `examples/print_rects.rs` that was deleted after use. `./docs/guide/check.sh` → `guide: ok`.
- **The pictures found three defects, and each was fixed with a test before the page was written.** They are three commits ahead of this
  one (`11f4afc`, `0bc4b4c`) and belong to the phase, not to the book:
  - **`ZONE` named a zone the engine never read.** `SamplerMachine::note_on`'s doc has said since Task 3 that "a key the map does not
    reach plays the `ZONE` knob's zone", and `strike` returned silence instead, so the face's seventh knob was a readout that could not
    even answer a hole. It answers one now — the map wins where it covers a key, the knob answers a key it does not — and
    `a_key_no_zone_reaches_plays_the_zone_the_knob_names` replaces the silence test, with two zones a fifth apart so the measured pitch
    says which file played. Ruling: this is a behaviour change to a Task 3 test, taken because the engine's own contract and the design's
    "ZONE chooses which sample of the map you hear" both said so and the code did not. Cost: a patch with a gap now plays the chosen
    zone rather than nothing, which is the behaviour every reader of the code already believed it had.
  - **The patch card was centred on the mixer's band**, the effect picker's shape, which is the wrong rect for sixteen rows: the last two
    fell under the window and could not be clicked. It is centred on the panel now, and the fits test asserts every row and `CLOSE` are
    inside the panel at 0.65×. The old test passed because it measured `card_rect(panel)` while the frame painted `card_rect(band)` — two
    geometries, and the test checked the one nothing drew. Ruling: the card is the machine's, not the console's. Cost: it covers the top
    strip while it is open, as the device picker does.
  - **The patch heading was measured at one font and drawn at another**: fitted at the legend's 11 px, drawn by `transport_button` at
    `key_font` (18 px here), so every factory name overran its ninth-of-the-band cell and ran into the first LFO key. The plate, the
    interact and the hover ring are drawn at the heading's own font now. Cost: the heading is a plate that behaves like a key (a click,
    a lit state, a hover ring) without being drawn by the key widget — the one place on the face where that is true.
- **Three rulings on the words the face prints**, because a book may only name a control as the face spells it:
  - **The LFO row prints the keys' *values*, not their names.** A player sees `AMP` and `SINE` beside `RATE` and `DEPTH`; `DEST` and
    `SHAPE` are never painted (they exist in `LfoControl::label`, used for the dials' captions). The page and the reference call them
    "the destination key" and "the shape key" and quote what they print. Cost: a reader looking for `DEST` engraved finds `AMP`; adding
    the two captions under the keys is a face change for the player to ask for, and the hover help names them today.
  - **`ZONE` is a readout on the factory sixteen.** Every factory map covers 0..=127, so no key ever needs the fallback; the page says so
    plainly rather than promising an audition the machine does not perform. Cost: the seventh knob's story is "for a patch with a hole",
    which is phase two's patches, and the design's "turn it to hear each sample" is not what ships.
  - **The sampler's face has no `OCT`, `RANDOM`, `SHUFFLE`, density or scale** — the LFO row has that band — and its device card carries
    no `KIT` row. The reference states all three, and `the_sampler_face_fits_the_smallest_window` is what holds the row's geometry.
- **Final review — one Critical and four Important, all fixed with RED→GREEN tests (`fb8f9ff`).** A fresh read-only reviewer was dispatched
  on the whole branch diff against `main` (`3328a39..HEAD`), given the plans' Files/Interfaces blocks, the `## Review Focus` list and the
  ledger's rulings — not this session's reasoning. Its verdict: the nine tasks land and the catalogue/audio-path/save-file conventions hold;
  the findings were a behaviour break and three places the branch itself wrote what the code does not do. Re-graded by effect and acted on:
  - **Critical — a MIDI note lasted one panel frame.** `play_computer_keys` swept the *whole* note set whenever no computer key was down, and
    a controller's notes live in the same set, so a held MIDI note was released on the next frame the panel drew — on the panel's device only,
    which is worse to diagnose. The book's "hold a chord from a controller" was therefore false. Swept to the keys this panel pressed
    (`PanelState::placed`) and only those the input no longer reports down; `a_note_a_controller_is_holding_survives_a_panel_frame` is the
    failing-first test. **A second failure the fix itself caused, caught by the gate:** popping every placed key broke step mode's walk on
    `backspace` (`backspace_rests_the_selected_step_and_walks_in_step_mode`) — a key that is still down must keep its press. Both are the
    reason the sweep is a filtered walk and not `retain`/`take`. The two doc comments promising "one voice, one gate" are rewritten.
  - **Important — the destination key was lit on a machine nobody had touched.** The face lights a cycled key when it is off its catalogue's
    first entry; the flat LFO's destination was `Amp` — third — so a fresh device showed `AMP` raised, and the book said the opposite. The flat
    default is now each catalogue's first entry (`Setting::default`, `Lfo::new`), pinned by `a_flat_lfo_sits_at_its_catalogues_home`, so
    "off its first entry" and "not flat" agree. Ruling: the *default is the home*, rather than making `lit` mean "depth > 0", because the drum
    face's keys already read "lit = not the home value" and one meaning for a light is worth more than one extra reading. Cost: a flat LFO now
    points at `PITCH` instead of `AMP`, which is inaudible at zero depth and changes nothing a file stores (v21 is new). Pictures retaken.
  - **Important — two documents said what the code no longer does.** `Patch::zone_for`'s doc claimed a gap is silence (the `ZONE` knob answers
    it since this branch's own fix) and `SamplerMachine::zone`'s claimed nothing in the engine read the knob at all; that accessor and
    `Sampler::patch` had no caller anywhere (rule 9), so both are deleted with their delegation. Cost: a reader of Task 3's Interfaces block
    looks for `zone()` and finds the knob read in `strike`.
  - **Important — the pitch test cannot see an octave, and the doc claimed it could.** Normalised autocorrelation at one lag passes a root an
    octave low, and the reviewer's own reproduction (`MARIMBA HARD`'s top zone rooted at 1045.90 instead of 2091.80) stays green. A spectral
    guard is not available: a recording with a weak fundamental (the marimba's high bar) repeats an octave down just as well, so the honest fix
    is the claim, not a flaky test — `POOL`'s doc now says what the test holds (the file repeats at its root, so a fifth or a third out fails)
    and sends the octave to `EAR_TESTING.md`'s first sampler item. Cost: an octave error in the table would be found by ear, not by the suite.
  - **Important — two prose defects in the reference**: the LFO row is nine cells (not eight) and a sentence about the step row had lost its
    subject. Fixed. **Minors fixed in the same pass because the files were open** (AGENTS.md, *fix the instance you touched*): the patch card's
    two stacked comments, `next`'s literal `[T; 4]` (rule 10), and a duplicate pool name — which `decoded`'s name-keyed cache would serve to
    two zones — now fails `every_bundled_sample_decodes`.
  - **Deferred minors, ledgered not fixed** (`Final: minor (deferred)`): `voice.rs`'s `(Some(low), None) => *low` arm returns the last sample
    while its comment says it never holds one; `AGENTS.md`'s two traps and `Cargo.toml`'s `debug = 1`/`split-debuginfo` ride this branch
    without a task's Files block; and the wishlist's 476→226-line rewrite came from an earlier plans commit (`33bb881`) rather than this
    round's. None of the three changes behaviour.
  - The reviewer declined to judge eight things (the block-rate `PAN` LFO, the bass patches' four-octave stretch, `PATCHES[0]`'s pinned
    position, and others); each stands as it was written, and the two that are face decisions are already recorded above.
- **Tooling confirmed, so no round is spent re-discovering it:** `cargo`, `git`, `sed`, `pkill`, `curl`, `python3`, `graphify`,
  `mdbook`, `Xvfb`, `xdotool`, `import`, `identify`, `ffmpeg`, and the superpowers scripts run by path all pass the shell gate.
  `bash <script>` is refused, but running the script by its own path is not, which is how `task-start`, `task-done` and
  `docs/guide/check.sh` all run. `perl -0pi` and `python3 -c` are refused on purpose (inline code leaves no auditable artefact);
  write a file to `/tmp` and run it instead. Prefer `ctx_read`/`ctx_grep`, and trust `cargo check` over a language-server finding
  that names a file this round has already changed.
