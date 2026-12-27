# Pitched sample-player `HI-Q`/`LIVE` stretch quality — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's
> `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a `QUALITY` face key (`HI-Q` / `LIVE`) to `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` beside their `STRETCH`
key. `LIVE` stays the default WSOLA engine; `HI-Q` runs a preallocated spectral Signalsmith port (`audio-stretch
0.1.0`) per sample voice in the audio callback, with quality sampled at note-on, save v52 (`stretch_live` default
`true`), and a guide that names strings and pads as the main benefit and the CPU/reserved-memory performance hit.

**Architecture:** `acid-core` gains a `HiqStretch` engine behind `LiveStretch` (wrapping `AudioStretch<f32>` with
pre-roll/seek, streaming, transpose factor and one-shot flush) and one shared `set_live(bool)` quality selector on the
sample machines/voices; every sample-player voice preallocates both WSOLA and spectral engines (CHOPPER's pool stays
WSOLA-only). `acid-app` unifies the quality state/catalogue (`stretch_live`, default `LIVE` on sample players,
`HI-Q` on CHOPPER), appends `SavedSampler.stretch_live`/`SavedRePlayer.stretch_live` at `SAVE_VERSION = 52`, wires the
renderer, and draws the non-learnable `QUALITY` key on the three faces; the guide/pins/screenshots and README licence
note follow.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), new MIT dependency `audio-stretch = "0.1.0"` (with `rustfft`,
`num-complex`, `num-traits`), egui live-panel tests, `no_alloc` allocator tests, mdBook guide and capture recipe.

**Spec:** `docs/superpowers/specs/2026-12-27-sample-player-stretch-quality-design.md`

## Global Constraints

- `STRETCH` off stays the tape path in both qualities. With `STRETCH` on, `LIVE` is WSOLA and `HI-Q` is the spectral
  Signalsmith port; duration follows tempo (`span / tempo_speed`), pitch follows `hz / root_hz`; no pitch change alters
  duration. `STRETCH` and `QUALITY` are sampled at note-on (a sounding note keeps both; live tempo/pitch/glide/LFO
  changes still apply, and `note_continue` keeps position).
- No allocation, lock, decode or C++ in the audio callback after construction. `audio-stretch`'s real-time entry points
  are non-blocking; all engines/streaming buffers are built when a sample `Voice` is built. `audio-stretch` is `!Send`
  only because of its private optional frequency-map closure: the wrapper keeps it private, never calls/exposes
  `set_freq_map` (uses `set_transpose_factor` only), records the safety invariant, and asserts `HiqStretch: Send`.
- Every sample-player voice owns both engines (preallocated; CHOPPER's `VoicePool` stays WSOLA-only). This reserves
  ~0.6 MB/voice (~6.2 MB per ten-voice sampler) whether `LIVE` or `HI-Q` is selected; the guide says so and does not
  claim `LIVE` saves memory. `HI-Q` can cost more CPU per voice than `LIVE`, especially with many voices; `LIVE` is the
  lighter default. The guide's main benefit wording is strings and pads; short percussive one-shots may not benefit.
- State/save: one shared `SharedState::stretch_live` (default `HI-Q`/false on CHOPPER, `LIVE`/true on `SAMPLER`,
  `POLYSAMPLER`, `RE-PLAYER`; `chopper_live`/`set_chopper_live` wrappers stay consistent); one shared `StretchQuality`
  catalogue (`HiQ`/`Live`, labels `HI-Q`/`LIVE`, `ALL`, `label`, `other`, `read`, `publish`); family-specific tips in
  `tips::Control` with distinct ASCII titles (CHOPPER keeps `HI-Q`/`LIVE` titles; sample titles distinct). `SAVE_VERSION
  = 52` appends `stretch_live` after `stretch` in `SavedSampler` and `SavedRePlayer`, serde default `true` (`LIVE`); old
  v51 documents open `LIVE`; CHOPPER's v51 field unchanged default false. No `_` arm, no `==` on catalogue enums, one
  mapping per question, no dead `pub fn`.
- Face: ASCII only (`HI-Q`, `LIVE`), no font glyphs; `QUALITY` immediately right of `STRETCH` on `SAMPLER`/`POLYSAMPLER`
  and the fourth upper-row switch after `REPITCH`/`RESTART`/`STRETCH` on `RE-PLAYER`; stable ids
  `sampler-quality`, `poly-sampler-quality`, `replayer-quality`; lit when `LIVE`; **not MIDI-learnable** (no
  `PerformanceTarget`, saved-target byte, template or learn outline/pick; clicks ignored while choosing a learn target);
  layout clear of the right cluster at design and small scales.
- Guide is documentation: edit `26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`,
  `20-reference.md`, `04-the-face.md`, `10-performance-row.md`, tips, `docs/guide/check.sh` pins/gone guards, affected
  screenshots (`sampler-face.png`, `poly-face.png`, `re-player-face.png`, and `help-card.png` only if help lines move)
  with `img/README.md` rows, and `README.md` dependency/licence notes. Docs must say strings and pads are the main
  benefit and `HI-Q` can have a performance hit (CPU + reserved workspace memory), default `LIVE`, `STRETCH` off no
  effect, non-learnable, old sessions open `LIVE`.
- Gates after every Rust task from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets --
  -D warnings`, `cargo fmt --check`; docs task runs `./docs/guide/check.sh`; kill any `takka-acid`/our `Xvfb`.
- Never push to `main`: branch `phase-59-sample-player-quality` off `phase-58-chopper-stretch-quality`; open a **stacked
  PR against `phase-58-chopper-stretch-quality`** with a fresh reviewer. Do not rebase onto main until phase 58 merges.

## Rulings recorded for this phase

1. **Engine: pure-Rust `audio-stretch 0.1.0` (MIT)** behind `LiveStretch`, default preset, with the documented `Send`
   wrapper and no C++ on the audio callback. (C++ streaming shim and offline pre-render rejected.)
2. **Default `LIVE`** on the sample players (preserves existing sessions' sound; `HI-Q` opt-in). CHOPPER's default stays
   `HI-Q`.
3. **Quality is not MIDI-learnable** on the sample players either; no `PerformanceTarget`/saved-target/template change.
4. **CHOPPER-only v58 untouched; DRUMS excluded**; only the three pitched sample players get the new key.
5. **Guide wording (player requirement):** the main benefit is for **strings and pads**, and `HI-Q` **can have a
   performance hit** (CPU per sounding voice + reserved spectral workspace per sample-player voice, ~0.6 MB/voice even
   under `LIVE`). Short percussive one-shots may not benefit; `STRETCH` off is tape.

## Review Focus

1. **Speech/short/malformed sources in `HiQStretch`:** empty, tiny, one-shot and NaN/malformed regions render finite,
   finish one-shots and never panic or hang; a short one-shot finishes and is silent after its stretched span.
2. **Attack alignment and streaming seams:** a burst/attack lands at its stretched time (pre-roll/output-seek), loops
   wrap without clicks/allocations, and one-shot flush trims to the expected length; live tempo/pitch changes behave
   as with WSOLA (`tempo` changes duration, `pitch` leaves duration to tempo).
3. **Engine selection snapshots:** `STRETCH` and `QUALITY` are sampled at note-on; a sounding note keeps engine/position
   (including `RE-PLAYER` `RESTART` off `note_continue`), a new note uses the new mode/quality; CHOPPER voices do not
   allocate the spectral engine; `HI-Q` with no sample/wrong region behaves like LIVE's edge cases.
4. **Audio path and preallocation:** `HI-Q` sampler chord/poly and re-player render 25 blocks with zero Rust allocator
   calls and no C++ call; both engines are preallocated off-callback; no dead `pub` APIs added.
5. **Save/face/docs contract:** v51 opens `LIVE`; `stretch_live` appended after `stretch`; v52 round-trips; quality key
   is not learnable and saves no target byte; labels/layout fit at every scale; the guide pins strings/pads, the
   performance hit, default LIVE, `STRETCH` off and old-session LIVE.

## Files and Interfaces

- Modify `rust/crates/acid-core/Cargo.toml` — add `audio-stretch = "0.1.0"`.
- Create `rust/crates/acid-core/src/hi_q_stretch.rs` — `pub struct HiqStretch` implementing `LiveStretch` and `Send`:
  ```rust
  pub struct HiqStretch { /* AudioStretch<f32>, preallocated buffers, source position, finished */ }
  impl HiqStretch { pub fn new(sample_rate: f32) -> Self; }
  impl LiveStretch for HiqStretch { /* reset, next_sample */ }
  // unsafe impl Send documented: AudioStretch's only !Send field is its private freq map, always None here.
  ```
- Modify `rust/crates/acid-core/src/lib.rs` — `pub mod hi_q_stretch;`.
- Modify `rust/crates/acid-core/src/voice.rs` — `Voice::sample_with_hi_q(...)`, `Voice::set_live(bool)`, `StretchState`
  holds both engines, note-on snapshots `active_live`, `Source::next` selects engine, reset/panic.
- Modify `rust/crates/acid-core/src/voice_pool.rs` — `VoicePool::new(sample_rate, tone, amp_env, hi_q: bool)`,
  `set_live(bool)`, `apply_settings` re-states it; `SamplerMachine`/`PolySampler` pass `true`, `ChopperMachine` false.
- Modify `rust/crates/acid-core/src/sampler.rs` — `SamplerMachine::set_live(bool)`, `Sampler::set_live(bool)`,
  `PolySampler::set_live(bool)`; `RePlayerMachine::set_live(bool)`/`RePlayer::set_live(bool)` in `replayer.rs`; use
  `Voice::sample_with_hi_q` for the RE-PLAYER voice and `VoicePool::new(..., true)` for the samplers.
- Modify `rust/crates/acid-app/src/state.rs` — `DEFAULT_SAMPLE_LIVE = true`; one `stretch_live: AtomicBool` initialised
  per kind (`default_stretch_live(kind)`), `stretch_live()`/`set_stretch_live(bool)`, keep `chopper_live()`/
  `set_chopper_live(bool)` delegating.
- Create `rust/crates/acid-app/src/stretch_quality.rs` — shared `StretchQuality` catalogue (`HiQ`, `Live`, `ALL`,
  `label`, `other`, `read`, `publish`); update `chopper_control.rs` to use it and provide `quality_tip`; update
  `sample_stretch_control.rs` with `quality_tip`, `quality_control_id(kind)`.
- Modify `rust/crates/acid-app/src/persist.rs` — `SAVE_VERSION = 52`, `SavedSampler.stretch_live` and
  `SavedRePlayer.stretch_live` appended after `stretch` serde default true, save/apply per kind, migration comment.
- Modify `rust/crates/acid-app/src/audio/renderer.rs` — `SamplerSurface::set_live` and `service_sampler`/
  `service_replayer` pass `state.stretch_live()`; CHOPPER unchanged.
- Modify `rust/crates/acid-app/src/ui/tips.rs`, `sample_stretch.rs`, `sampler_panel.rs`, `replayer_panel.rs` —
  `SampleQualityHiQ`/`SampleQualityLive` tips (distinct ASCII titles, strings/pads + performance hit wording),
  `sample_stretch::quality_cell`/`draw_quality`, `replayer_panel::quality_rect` and fourth slot, draw keys on the three
  faces with `target: None`/no learn outline/pick.
- Tests: `rust/crates/acid-core/tests/hi_q_stretch.rs` (new), `live_stretch.rs`, `sampler.rs`, `poly_sampler.rs`,
  `replayer.rs`, `chopper.rs`; `rust/crates/acid-app/tests/persist.rs`, `sampler_live.rs`, `poly_sampler_live.rs`,
  `replayer_live.rs`, `no_alloc.rs`, `panel_layout.rs`, `performance.rs` (pin unchanged bytes), unit tests in
  `stretch_quality.rs`/`chopper_control.rs`/`sample_stretch_control.rs`/`ui/tips.rs`.
- Docs: `docs/guide/src/26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`, `20-reference.md`,
  `04-the-face.md`, `10-performance-row.md`, `docs/guide/check.sh`, `docs/guide/src/img/{sampler-face,poly-face,
  re-player-face}.png` + `img/README.md` (and `help-card.png` if changed), `README.md`.

---

### Task 1: `audio-stretch` dependency and the `HiqStretch` engine behind `LiveStretch`

**Files:**
- Modify: `rust/crates/acid-core/Cargo.toml`, `rust/crates/acid-core/src/lib.rs`
- Create: `rust/crates/acid-core/src/hi_q_stretch.rs`
- Test: `rust/crates/acid-core/tests/hi_q_stretch.rs` (new; may reuse helpers in `tests/common/mod.rs`)

**Interfaces:**
- Consumes: `LiveStretch`/`SampleWindow`/`StretchSample` from `live_stretch.rs`; `audio-stretch` `AudioStretch<f32>`
  (`with_seed`, `preset_default(1, sr, false)`, `set_transpose_factor`, `output_seek`/`output_seek_length`, `process`,
  `flush_with_rate`, `reset`).
- Produces: `acid_core::hi_q_stretch::HiqStretch::new(f32)` implementing `LiveStretch` and `Send`; wrapper private.

- [x] **Step 1: Write the failing tests** in `rust/crates/acid-core/tests/hi_q_stretch.rs`:
  - `hiq_stretch_is_send` (compile-time `assert_send::<HiqStretch>()`).
  - `hiq_stretch_keeps_pitch_while_tempo_changes_duration`: 600 Hz sine 1 s at 48 kHz through a helper that pulls
    `next_sample` until `finished` (bounded); at tempo 0.5/pitch 1 output length is within 2 samples of twice the span,
    dominant hz ~600; at tempo 2/pitch 1 length within 2 of half span, hz ~600; at tempo 1/pitch 1 near tape length.
  - `hiq_stretch_pitch_leaves_duration_to_tempo`: pitch 2 at tempo 1 -> length within 2 of span and dominant ~1200 Hz;
    pitch 0.5 -> length within 2 of span and dominant ~300 Hz.
  - `hiq_stretch_attack_lands_at_the_stretched_time`: a 1 s buffer with a 440 Hz burst at 0.25–0.5 s through
    `HiqStretch` at tempo 0.5/pitch 1 and tempo 2/pitch 1 lands the first sample above 0.05 within 30 ms of 0.5 s /
    0.125 s (matching phase 55's exact alignment tolerance; streaming pre-roll must not shift attacks).
  - `hiq_stretch_one_shot_finishes_and_is_silent_after`: 1 s break at tempo 2 renders the expected ~24 000 samples,
    returns `finished` on/before the loop bound, and the tail beyond the expected span is silent (rms < 0.005).
  - `hiq_stretch_sustain_loop_runs_forever_and_wraps`: looped `Region` (`sustain` inside a 0.5 s sine) renders 2 s
    without finishing, stays finite, is audible in both halves, and does not click at the loop wrap.
  - `hiq_stretch_follows_live_tempo_and_pitch_changes`: mid-stream tempo doubling shortens remaining duration; a
    mid-stream pitch ratio change shifts dominant frequency without changing remaining duration; output finite.
  - `hiq_stretch_handles_short_malformed_and_empty_sources`: empty sample, 16-sample one-shot, malformed/NaN region and
    zero span return finite output, finish/pin neither panics; reset after finished works again.
  - `hiq_stretch_reset_restarts_cleanly`: render a note, reset, render again, same output bounded; engine constructed
    once. (App `no_alloc` test proves allocator zero counts.)
- [x] **Step 2: Run and confirm failure** (`cargo test -p acid-core --test hi_q_stretch` — module missing).
- [x] **Step 3: Implement.** Add `audio-stretch = "0.1.0"` to `acid-core` dependencies. Create
  `hi_q_stretch.rs` with `HiqStretch { stretch: AudioStretch<f32>, ... }` private; configure default preset mono at
  `sample_rate` (fallback 48 kHz for invalid rates), preallocate streaming/pre-roll buffers; at first `next_sample`
  do the pre-roll (`output_seek` with source samples from logical 0, padded past a one-shot end; `output_seek_length
  (tempo)`), then serve output by feeding source at `tempo` samples per output sample via `process` in a small fixed
  block, updating `set_transpose_factor(pitch_ratio, 0)` at that block boundary; at source end flush with
  `flush_with_rate`, stop-fade, mark `finished`; sustain loops wrap via `SampleWindow` and never finish; reset clears
  state (and `AudioStretch::reset`). The wrapper never calls/exposes `set_freq_map`; add `unsafe impl Send` with the
  safety invariant comment and no other public API. Register `pub mod hi_q_stretch;` in `lib.rs`.
- [x] **Step 4: Run the tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Commit** (`git add rust/crates/acid-core/Cargo.toml rust/crates/acid-core/Cargo.lock
  rust/crates/acid-core/src/lib.rs rust/crates/acid-core/src/hi_q_stretch.rs rust/crates/acid-core/tests/hi_q_stretch.rs
  && git commit -m "Add the pure-Rust HI-Q spectral stretch engine"`).

---

### Task 2: Voice and machine quality selection

**Files:**
- Modify: `rust/crates/acid-core/src/voice.rs`, `voice_pool.rs`, `sampler.rs`, `replayer.rs`, `chopper.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`, `poly_sampler.rs`, `replayer.rs`, `live_stretch.rs`

**Interfaces:**
- Consumes: `HiqStretch::new` from Task 1.
- Produces: `Voice::sample_with_hi_q(sample_rate, sample, root_hz, region) -> Voice`;
  `Voice::set_live(bool)`; `VoicePool::new(sample_rate, tone, amp_env, hi_q: bool)`; `VoicePool::set_live(bool)`;
  `SamplerMachine::set_live(bool)`, `Sampler::set_live(bool)`, `PolySampler::set_live(bool)`,
  `RePlayerMachine::set_live(bool)`, `RePlayer::set_live(bool)`.

- [x] **Step 1: Write the failing tests** in `acid-core`:
  - `live_stretch.rs` (or `voice_source.rs`): a `Voice::sample_with_hi_q` with `set_stretch(true)` at `set_live(false)`
    renders correct pitch/duration (600 Hz at pitch 2 for 1 s) and at `set_live(true)` renders through WSOLA; an
    `Voice::sample` (live-only) keeps working. `set_stretch(false)` is tape in both engines.
  - `sampler.rs`: `hi_q_sampler_keeps_pitch_and_tempo`: `SamplerMachine::new`, `set_stretch(true)`, `set_live(false)`,
    sample a 600 Hz file at 130 BPM and a key ratio: output pitch and duration match the `LIVE` result (within existing
    stretch test tolerances) and a multi-harmonic HI-Q output has lower out-of-band artifact energy than LIVE under a
    stretch ratio (use the analysis helpers; keep thresholds robust). `sampler_quality_is_sampled_at_note_on`: start a
    LIVE note, toggle `set_live(false)` mid-note, the sounding note keeps its output; a new note uses HI-Q.
  - `poly_sampler.rs`: `hi_q_poly_sampler_plays_a_chord`: a two-note chord with HI-Q renders both pitches/duration and
    no panic; quality sampled at note-on mid-chord.
  - `replayer.rs`: `hi_q_replayer_keeps_repitch_and_restart_rules`: `REPITCH off + STRETCH + HI-Q` keeps pitch and
    tempo duration; `RESTART off` `note_continue` keeps position and retunes pitch under HI-Q; quality sampled at
    note-on.
  - `chopper.rs`: existing CHOPPER tests stay green; add a test that `ChopperMachine` still uses WSOLA for `LIVE` and
    its offline `HI-Q` path unchanged.
- [x] **Step 2: Run and confirm failure** (`set_live`/`sample_with_hi_q` missing).
- [x] **Step 3: Implement.** `voice.rs`: add `sample_with_hi_q` (builds both `Wsola` and `HiqStretch`); factor
  construction so `Voice::sample` remains WSOLA-only (no spectral memory for CHOPPER/tests); extend `StretchState` with
  `hi_q_engine: Option<Box<dyn LiveStretch>>`, `requested_live: bool` (default true), `active_live: bool`; add
  `set_live(bool)`; `note_at` snapshots `active`, `active_live` and resets the selected engine; `Source::next` chooses
  the engine (`active_live` or no hi-q engine -> WSOLA, else `hi_q_engine`); `note_continue` changes nothing; `panic`
  resets both/selected safely; `sample_finished` unchanged. `voice_pool.rs`: add `hi_q: bool` parameter to `new`
  (`true` for `SamplerMachine`, `false` for `ChopperMachine`), `live: bool` field default true, `set_live(bool)` and
  `apply_settings` calling `voice.set_live(live)`. `sampler.rs`: `SamplerMachine::new` uses `VoicePool::new(..., true)`,
  add `set_live` on `SamplerMachine`/`Sampler`/`PolySampler`. `replayer.rs`: `RePlayerMachine::new` uses
  `Voice::sample_with_hi_q`, add `set_live` on machine/`RePlayer`. `chopper.rs`: update `VoicePool::new(..., false)`
  call; no behaviour change.
- [x] **Step 4: Run the tests and full gates** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [x] **Step 5: Commit** (`git add` the core source/tests, `git commit -m "Select LIVE or HI-Q per sample-player
  voice at note-on"`).

---

### Task 3: Shared quality state, v52 save, catalogue refactor and renderer wiring

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs`, `persist.rs`, `audio/renderer.rs`, `chopper_control.rs`,
  `sample_stretch_control.rs`, `lib.rs`
- Create: `rust/crates/acid-app/src/stretch_quality.rs`
- Test: `rust/crates/acid-app/tests/persist.rs`, `sampler_live.rs`, `poly_sampler_live.rs`, `replayer_live.rs`,
  `no_alloc.rs`, `performance.rs` (unchanged-bytes pin), unit tests in `stretch_quality.rs`/`chopper_control.rs`/
  `sample_stretch_control.rs`

**Interfaces:**
- Consumes: `Sampler/PolySampler/RePlayer::set_live(bool)` from Task 2; `SharedState::chopper_live` existing.
- Produces: `SharedState::stretch_live()`/`set_stretch_live(bool)` with per-kind default; `StretchQuality` (`ALL`,
  `label`, `other`, `read`, `publish`, `pub mod stretch_quality`); `chopper_control::quality_tip(StretchQuality)`;
  `sample_stretch_control::quality_tip(StretchQuality)`/`quality_control_id(DeviceKind)`; `SAVE_VERSION = 52`;
  `SavedSampler.stretch_live`/`SavedRePlayer.stretch_live`.

- [x] **Step 1: Write the failing tests**:
  - `stretch_quality.rs` unit tests: `ALL` labels `["HI-Q", "LIVE"]` ASCII; `read/publish/other` through
    `SharedState` (launch `HiQ` for Chopper, `Live` for Sampler/PolySampler/RePlayer; publishing/toggling);
    `chopper_live` wrappers still read/write the same field.
  - `persist.rs`: `a_v51_sampler_and_replayer_open_with_live` — rack with SAMPLER, POLYSAMPLER, RE-PLAYER and CHOPPER;
    set sample players `stretch(true)`, `stretch_live(false)` (HI-Q), CHOPPER `chopper_stretch(true)`,
    `chopper_live(true)`; serialize to JSON, remove `"stretch_live"` only from sampler/replayer halves (chopper's
    `stretch_live` existed in v51), write `state.json`, load: version `SAVE_VERSION`, sampler/replayer `stretch` true,
    `stretch_live` true and rebuilt `stretch_live()` true; CHOPPER keeps its saved value.
  - `persist.rs`: `the_v52_sampler_and_replayer_round_trip_stretch_live` — HI-Q round-trips (`false`) for SAMPLER,
    POLYSAMPLER, RE-PLAYER; field order `"stretch"` before `"stretch_live"` in both halves; non-sample kinds write
    defaults; version pin updated to 52; CHOPPER's `stretch_live` field/behavior unchanged (existing v51 test green).
  - `no_alloc.rs`: `a_hi_q_sampler_allocates_nothing_in_the_mix_path` (mirror existing sampler no_alloc chord test with
    `set_stretch(true)` and `set_stretch_live(false)`; warm-up builds machines, then 25 blocks count 0 and peak > 0)
    and `a_hi_q_replayer_allocates_nothing_in_the_mix_path` (single voice, HI-Q, stretch true; analogous existing
    replayer no_alloc test).
  - `sampler_live.rs`/`replayer_live.rs`/`poly_sampler_live.rs`: renderer wiring test — set stretch true and
    `set_stretch_live(false)` (HI-Q) on a sampler/replayer with a known tone; render through `AudioRenderer`; assert
    stretched pitch/duration and that audio is produced; a stretched harmonic-rich tone with HI-Q has lower out-of-band
    artifact energy than LIVE through the renderer (or assert outputs differ and HI-Q matches the expected pitch/time).
  - `performance.rs`: existing `saved_chopper_control_bytes_are_pinned` unchanged; add assertion `ChopperControl::ALL`
    len still 4 and saved-target bytes 0..3 unchanged (or rely on existing test).
- [x] **Step 2: Run and confirm failure**.
- [x] **Step 3: Implement.** `state.rs`: rename/replace `chopper_live` field with `stretch_live: AtomicBool`
  initialised by `default_stretch_live(kind)` (exhaustive: Chopper false; Sampler/PolySampler/RePlayer true; others
  false), `DEFAULT_SAMPLE_LIVE = true`, `stretch_live()`/`set_stretch_live(bool)`, keep
  `chopper_live()`/`set_chopper_live(bool)` delegating. `stretch_quality.rs`: shared enum `HiQ`/`Live`, `ALL`,
  `label`, `other`, `read`/`publish` via `stretch_live`; export in `lib.rs`. `chopper_control.rs`: remove duplicate
  quality enum (use shared `StretchQuality`), `pub fn quality_tip(quality) -> tips::Control` mapping to
  `ChopperQualityHiQ`/`ChopperQualityLive`; update chopper panel callers/tests if needed (existing `chopper_control`
  tests updated to shared catalogue; removed dead methods stay removed). `sample_stretch_control.rs`: `quality_tip`
  mapping to new `SampleQualityHiQ`/`SampleQualityLive` tips (added to `ui/tips.rs` with their final wording in this
  task; Task 4 tests them and draws the keys); `quality_control_id(kind)` exhaustive with
  `Some("sampler-quality"|"poly-sampler-quality"|"replayer-quality")`, None for others (Task 4 draws the keys).
  `persist.rs`: `SAVE_VERSION
  = 52`, append fields/default fn true, save/apply per kind, migration comment. `renderer.rs`: add
  `SamplerSurface::set_live`, implement for Sampler/PolySampler, call with `state.stretch_live()` in
  `service_sampler`; call `replayer.set_live(state.stretch_live())` in `service_replayer`; chopper unchanged
  (`chopper_live` wrapper).
- [x] **Step 4: Run the tests and full gates** from `rust/`.
- [x] **Step 5: Commit** (`git add` source/tests/Cargo.lock, `git commit -m "Add sample-player stretch quality state,
  v52 save and renderer wiring"`).

---

### Task 4: The `QUALITY` keys, tips, non-learnability and layout on the three faces

**Files:**
- Modify: `rust/crates/acid-app/src/ui/tips.rs`, `ui/sample_stretch.rs`, `ui/sampler_panel.rs`,
  `ui/replayer_panel.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `poly_sampler_live.rs`, `replayer_live.rs`,
  `panel_layout.rs`, `ui/tips.rs` unit tests

**Interfaces:**
- Consumes: `StretchQuality`/`sample_stretch_control::{quality_tip, quality_control_id}` from Task 3.
- Produces: `SampleQualityHiQ`/`SampleQualityLive` tips; `sample_stretch::quality_cell(l, s)` and `draw_quality(...)`;
  `replayer_panel::quality_rect(l, s)` and fourth switch slot; quality keys drawn on `SAMPLER`/`POLYSAMPLER`/
  `RE-PLAYER`.

- [x] **Step 1: Write the failing tests**:
  - `ui/tips.rs`: `the_sample_quality_tips_describe_strings_pads_and_the_performance_hit` — titles distinct from all
    existing tips (`HI-Q`/`LIVE` CHOPPER included) and ASCII; both texts ASCII ≥3 words; HI-Q text names `"strings"`
    and `"pads"`, `"performance"` (or `"CPU"`/`"memory"`) and `"Click to switch to LIVE"`; LIVE text mentions it is
    the default/lighter and `"Click to switch to HI-Q"`; `SampleStretch` tip updated to name the QUALITY key if it
    changes (update existing test accordingly). (Task 3 adds the tip variants with final wording; Task 4 tests them.)
  - `sampler_live.rs`, `poly_sampler_live.rs`, `replayer_live.rs`: `the_<face>_face_has_a_quality_key` — at launch
    face paints `"LIVE"` (not `"HI-Q"`) in `<face>::quality_cell/rect` (or `sample_stretch::quality_cell`), shared
    `stretch_live()` true; clicking toggles to `HI-Q` (painted) and marks dirty; clicking back to `LIVE`; hover
    tooltips include the expected titles/strings/pads/performance words and switch sentence; stable face id unchanged.
  - `the_<face>_quality_key_is_not_learnable`: in `learn::Step::Choosing`, hover/click quality key -> learn stays
    Choosing, `performance.learning()` false, no learn-target outline, state unchanged (click ignored while learning);
    `ChopperControl::ALL.len() == 4` and saved-target bytes unchanged; sample `STRETCH` learn target still works as
    before (existing tests green).
  - `panel_layout.rs`: extend `the_sample_face_keys_fit_at_every_scale` (700x400, 0.65x, 1.0x, 1.6x) to include
    `sample_stretch::quality_cell` (sampler/poly) and `replayer_panel::quality_rect`, asserting inside `perform_top`,
    clear of shared row/right cluster, not overlapping `stretch`/`repitch`/`restart`.
- [x] **Step 2: Run and confirm failure**.
- [x] **Step 3: Implement.** `ui/tips.rs`: add `SampleQualityHiQ`/`SampleQualityLive` entries with distinct ASCII titles
  (e.g. `HI-Q STRETCH`/`LIVE STRETCH`), text naming strings and pads as the main benefit, the performance hit
  (CPU per voice and reserved spectral workspace), default LIVE/lighter in use, short one-shot caveat, click-to-switch
  sentences; update `SampleStretch` text to mention the quality key. `ui/sample_stretch.rs`: add `quality_cell` (delegate
  to `row_repeat_random::quality_cell`), `draw_quality` using `quality_control_id(kind)` (return early on None),
  `StretchQuality::read(shared)`, label, lit `matches!(quality, Live)` (via match, no `==`), `quality_tip`, `target:
  None`, no learn outline/pick; on click and not learning publish `other` and set `state.dirty = true`. `sampler_panel.rs`:
  draw quality key at `sample_stretch::quality_cell(l, s)` beside `STRETCH` (both sampler and poly use this face). `replayer_panel.rs`:
  update switch slot count/geometry to add a fourth slot after STRETCH, `pub fn quality_rect(l, s) -> Rect`, draw
  `sample_stretch::draw_quality` at it in `draw_keys`. Update module docs/comments.
- [x] **Step 4: Run the tests and full gates** from `rust/`.
- [x] **Step 5: Commit** (`git add` modified files, `git commit -m "Add the QUALITY keys to the pitched sample-player
  faces"`).

---

### Task 5: The guide, pinned facts, screenshots, help card and README dependency note

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`,
  `20-reference.md`, `04-the-face.md`, `10-performance-row.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, `README.md`
- Retake: `docs/guide/src/img/sampler-face.png`, `poly-face.png`, `re-player-face.png` (and `help-card.png` only if
  the help lines change; verify `ui/help.rs` line budgets — existing `RE-PLAYER: LOAD its card; REPITCH, RESTART,
  STRETCH, START` is 58 chars, adding QUALITY would exceed 64; record the decision in Progress)
- Test: guide `check.sh` pins/gone guards

**Interfaces:**
- Consumes: Task 4 faces/tips, Task 3 save/state behavior, design doc wording.
- Produces: documented QUALITY behavior on all three pages, updated reference/face pages, pins, retaken screenshots,
  README licence note.

- [x] **Step 1: Edit the guide pages.** `26-the-sampler.md`, `27-the-poly-sampler.md`, `35-the-re-player.md`: add the
  `QUALITY` key beside `STRETCH` (on RE-PLAYER fourth key), launch `LIVE` lit / `HI-Q` dark, no effect with `STRETCH`
  off; explain `LIVE` default/lighter vs `HI-Q` spectral; **main benefit strings and pads** (sustained tonal/chordal
  material; ~8–11 dB lower sideband energy on a harmonic-rich test signal under stretch, identity essentially same);
  **performance hit** (spectral engine per sounding voice, more CPU with many voices/chords; spectral workspace
  reserved ~0.6 MB per sample-player voice, ~6 MB for a ten-voice sampler, even while `LIVE` plays; use `LIVE` when
  light playing matters); short percussive one-shots may not benefit; `STRETCH` off/identity no change; `QUALITY`
  sampled at note-on, not learnable, saved, old sessions open `LIVE`. Update `20-reference.md` gesture/learn/face
  lines (quality not learnable), `04-the-face.md`, `10-performance-row.md`; mention CHOPPER/DRUMS unaffected and sample
  players only. Update `README.md` dependency/licence notes for `audio-stretch`/`rustfft`/`num-*`.
- [x] **Step 2: Pin the facts.** `docs/guide/check.sh` add pins over pages 26/27/35 for the `QUALITY` key, `strings and
  pads`, performance hit (CPU/memory wording), `LIVE` default, `STRETCH` off, old sessions `LIVE`, not learnable; pin
  the reference/face lines; add gone guards for retired claims if wording replaced; run `./docs/guide/check.sh` and
  confirm `guide: ok`.
- [x] **Step 3: Retake screenshots.** Follow `docs/guide/src/img/README.md`: build the app, launch a fresh `Xvfb`
  display verified `getdisplaygeometry` >= 2000x1400, fresh `TAKKA_ACID_DATA_DIR`, `WINIT_X11_SCALE_FACTOR=2`, verify
  window 1960x1340; capture each affected face in its recorded first-run state (with QUALITY key visible, `LIVE` lit);
  add a phase-59 picture-session line and update rows in `img/README.md`; retake help-card only if its lines changed.
  Kill the app and exact Xvfb PID; verify `pgrep -x takka-acid` and `pgrep -a Xvfb` show none of yours.
- [x] **Step 4: Run `./docs/guide/check.sh`** (`guide: ok`) and confirm README notes/dependency directions accurate.
- [x] **Step 5: Commit** (`git add` docs/images/README and plan progress, `git commit -m "Document the sample players'
  HI-Q and LIVE stretch quality"`).

---

### Task 6: Branch review, fixes and stacked pull request

**Files:**
- Modify: any file findings require; update this plan's `## Progress`.

**Interfaces:**
- Consumes: whole `phase-58-chopper-stretch-quality...HEAD` diff (or `origin/main...HEAD` noting phase-58 files),
  plan, design, `AGENTS.md`.

- [x] **Step 1: Dispatch a fresh read-only reviewer** on the strong tier with the saved branch diff artifact, plan's
  Global Constraints/Rulings/Review Focus/Files and Interfaces, and AGENTS.md. It reports, does not edit; answer: does
  it do only what the plan/design said; AGENTS conventions (catalogue/no `_`/no `==`, one mapping, no dead `pub`, audio
  path no alloc/lock/C++/Send safety, save v52, face ASCII/geometry/non-learnable, guide pins); untested gaps and
  deliberate deferrals in Progress.
- [x] **Step 2: Act on findings**, re-run gates from `rust/` (`cargo nextest run --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`) and `./docs/guide/check.sh`; record findings/dispositions in
  `## Progress`; re-dispatch if review was not valid (wrong diff/unreachable/timeout).
- [x] **Step 3: Round-2 review** with updated diff artifact if fixes were non-trivial; confirm no Critical/Important
  findings; record round-2 result.
- [x] **Step 4: Push `phase-59-sample-player-quality` and open a stacked PR against `phase-58-chopper-stretch-quality`**
  (never push to `main`); record the PR link and plan path; verify no `takka-acid`/our `Xvfb` processes remain.

---

## Progress

- **Planning** — done: design written, builder-checked (2 questions resolved: `audio-stretch` `AudioStretch<f32>` is
  `!Send` because of its private optional freq map -> private wrapper + documented `unsafe impl Send` never calling
  `set_freq_map`; memory reserved per sample-player voice even under LIVE -> docs state CPU hit + reserved workspace
  rather than claiming LIVE saves memory), player approved whole phase and required docs to name strings/pads as the
  main benefit and the performance hit. Design committed on branch `phase-59-sample-player-quality` off
  `phase-58-chopper-stretch-quality`.
- **Task 1 (HiqStretch engine)** — done: added `audio-stretch = "0.1.0"` to `acid-core`, `src/hi_q_stretch.rs` (`HiqStretch` behind `LiveStretch`, private `AudioStretch<f32>` with `with_seed(1)` + `preset_default(1, sr, false)`, documented `unsafe impl Send`, no `set_freq_map`), `pub mod hi_q_stretch` and `tests/hi_q_stretch.rs` (all 9 tests written first and confirmed failing on the missing module). Streaming wrapper pre-rolls logical 0..`output_seek_length(tempo)` through `output_seek`, feeds source at `tempo_speed` samples per output sample in fixed 64-output-sample blocks (tempo/pitch sampled and `set_transpose_factor(pitch, 0.0)` updated per block), then at a one-shot's source end drains the analysis tail with zero-input `process` blocks and calls `flush_with_rate` once for the final `output_latency` (or the remaining short count); sustain loops wrap through `SampleWindow` and never finish. Ruling: tempo is sanitised into `[0.25, 4.0]` (wider than the panel's reachable `MIN_BPM..MAX_BPM` / `DEFAULT_BPM` of ~0.31..2.31) so the pre-roll/flush buffers are bounded (~58 KB/voice at 48 kHz, reused scratch for pre-roll and flush; all buffers preallocated in `new`, verified zero allocator calls across a one-shot, reset and a loop in a temporary counting-allocator test). Gates: `cargo nextest run --workspace` (2791 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Task 2 (Voice/machine quality selection)** — done: tests written first and confirmed failing on missing `Voice::sample_with_hi_q`/`set_live`; implemented `Voice::sample_with_hi_q` (builds both WSOLA and `HiqStretch`) while `Voice::sample` stays WSOLA-only; `StretchState` now holds `engine` + optional `hi_q_engine` and `requested_live`/`active_live` (default `true` = `LIVE`); `note_at` snapshots `STRETCH`+quality and resets the selected engine, `note_continue` leaves mode/position alone, `panic` resets both engines; `Source::next` uses `active_live` or falls back to WSOLA when no spectral engine exists; `VoicePool::new(..., hi_q: bool)` (samplers `true`, CHOPPER `false`), `VoicePool::set_live(bool)` re-stated in `apply_settings`; `set_live(bool)` on `SamplerMachine`/`Sampler`/`PolySampler`/`RePlayerMachine`/`RePlayer`; `RePlayerMachine::new` uses `Voice::sample_with_hi_q`. Added tests: `voice_quality_selects_hi_q_or_wsola_and_stretch_off_is_tape` (`live_stretch.rs`), `hi_q_sampler_keeps_pitch_and_tempo` + `sampler_quality_is_sampled_at_note_on` (`sampler.rs`), `hi_q_poly_sampler_plays_a_chord` (`poly_sampler.rs`), `hi_q_replayer_keeps_repitch_and_restart_rules` (`replayer.rs`), `chopper_quality_paths_stay_wsola_live_and_prepared_hi_q` (`chopper.rs`). Ruling/measurement note: the HI-Q-vs-LIVE artifact test uses a detuned 3-note chord pad under tempo 0.5 and measures RMS left after removing best-fit partial projections; HI-Q measured ~13 dB lower than LIVE (threshold `HI-Q < 0.5 * LIVE`), because WSOLA is near-exact on a stationary single harmonic series while a multi-note pad exposes its cross-partial grain artifacts (so the guide/wording should stick to strings/pads, not claim HI-Q beats WSOLA on every signal). Gates: `cargo nextest run --workspace` (2797 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Task 3 (State, v52 save, shared catalogue, renderer)** — done: tests written first and confirmed failing on the missing catalogue/state APIs. Added `state::stretch_live: AtomicBool` initialised from exhaustive `default_stretch_live(kind)` (`LIVE`/true on `SAMPLER`/`POLYSAMPLER`/`RE-PLAYER`, `HI-Q`/false on `CHOPPER`, false elsewhere), `DEFAULT_SAMPLE_LIVE = true`, `stretch_live()`/`set_stretch_live()` with `chopper_live()`/`set_chopper_live()` delegating to the same field. Created shared `src/stretch_quality.rs` (`StretchQuality { HiQ, Live }`, `ALL`, `label`, `other`, `read`/`publish`; no `PartialEq`, no `_` arms), exported from `lib.rs`; removed the duplicate `ChopperQuality` and added `chopper_control::quality_tip` (CHOPPER tips); updated `ui/chopper_panel.rs` and `tests/chopper_live.rs` to use the shared enum/tips. Added `sample_stretch_control::{quality_tip, quality_control_id}` (`sampler-quality`, `poly-sampler-quality`, `replayer-quality`) and the final `SampleQualityHiQ`/`SampleQualityLive` tips (`HI-Q STRETCH`/`LIVE STRETCH`, strings/pads benefit, CPU + reserved spectral memory hit, `STRETCH off`, click-to-switch). `persist.rs` bumped `SAVE_VERSION = 52` with migration comment; appended `SavedSampler.stretch_live` and `SavedRePlayer.stretch_live` after `stretch` with `default_sample_live` (true), manual `SavedSampler::default` (true), save/apply per kind and defaults for other kinds, CHOPPER's existing field untouched; pinned version literals/messages updated to 52. `renderer.rs` added `SamplerSurface::set_live` (Sampler/PolySampler) and passes `state.stretch_live()` in `service_sampler`/`service_replayer`; CHOPPER stays on `chopper_live`. Tests added: `stretch_quality` unit tests (labels, per-kind launch default, read/publish/other, wrapper aliasing), `chopper_control`/`sample_stretch_control` quality tip/id tests, persist `a_v51_sampler_and_replayer_open_with_live` + `the_v52_sampler_and_replayer_round_trip_stretch_live` + 52 pins, `no_alloc` HI-Q sampler chord and HI-Q replayer 25-block zero-allocation tests, renderer wiring tests in `sampler_live`/`poly_sampler_live`/`replayer_live` (HI-Q pitch/duration/audio and differs from LIVE, plus sampler HI-Q lower out-of-partial energy than LIVE through the renderer). Gates: `cargo nextest run --workspace` (2811 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Task 4 (QUALITY keys, tips, non-learnability, layout)** — done: tests written first and confirmed failing (missing `sample_stretch::quality_cell`/`draw_quality`, `replayer_panel::quality_rect`, and the `QUALITY` mention in the `SampleStretch` tip). Added `sample_stretch::quality_cell` (delegating to `row_repeat_random::quality_cell`) and `draw_quality` (`quality_control_id(state.showing_kind())` with early `None` return, `StretchQuality::read`, match-derived lit for `Live` only, `quality_tip`, `target: None`, no learn outline/pick, click ignored while learning, otherwise `quality.other().publish(shared)` and `state.dirty = true`); drew it beside `STRETCH` in `sampler_panel::draw` (covers SAMPLER and POLYSAMPLER). Updated the `SampleStretch` tip to name the `QUALITY` key (the `SampleQualityHiQ`/`SampleQualityLive` wording was already added in Task 3 and keeps strings/pads + performance hit + switch sentences). In `replayer_panel`, extended the upper-row switch slots with `quality_slot() = stretch_slot() + 1`/`switch_count`, added `pub fn quality_rect(l, s)`, and drew `sample_stretch::draw_quality` there in `draw_keys`; updated module docs/comments in `sample_stretch.rs`, `sampler_panel.rs`, `replayer_panel.rs` and `row_repeat_random.rs`. Added tests: `the_sample_quality_tips_describe_strings_pads_and_the_performance_hit` and `QUALITY` in the `SampleStretch` tip test (`ui/tips.rs`); `the_sampler_face_has_a_quality_key`/`the_sampler_quality_key_is_not_learnable` (`sampler_live.rs`), the matching poly-sampler tests (`poly_sampler_live.rs`), the matching RE-PLAYER tests (`replayer_live.rs`), each asserting launch `LIVE` lit, toggle to dark `HI-Q` and back with `dirty`, tooltip words and titles, stable face id, no learn outline/pick/state change while choosing, and `ChopperControl::ALL.len() == 4`; extended `the_sample_face_keys_fit_at_every_scale` in `panel_layout.rs` with the sampler quality cell and the RE-PLAYER's fourth `QUALITY` slot. Gates: `cargo nextest run --workspace` (2818 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green.
- **Task 5 (Guide, pins, screenshots, README)** — done: updated `26-the-sampler.md`, `27-the-poly-sampler.md` and `35-the-re-player.md` with the `QUALITY` key (on the sampler/poly upper row immediately right of `STRETCH`; fourth key on `RE-PLAYER`), `LIVE` lit at launch / `HI-Q` dark, `STRETCH` off tape, the main-benefit wording for strings and pads (sustained tonal/chordal material, held notes/loops; ~8–11 dB lower sideband energy on a harmonic-rich test signal under stretch, identity essentially the same), the performance-hit wording (spectral engine per sounding voice, more CPU especially with many voices/chords, ~0.6 MB spectral workspace reserved per sample-player voice (~6 MB for a ten-voice sampler) even while `LIVE` plays, `LIVE` does not save memory and is only the lighter default in use), short percussive one-shot caveat, `QUALITY` sampled at note-on, not MIDI-learnable, saved, old sessions open `LIVE`, CHOPPER/DRUMS unaffected. Updated `20-reference.md` (learnable list, sampler/poly and RE-PLAYER gesture rows, face paragraphs, replaced the now-false 'sample players have no quality key' CHOPPER claim and the CHOPPER gesture row's 'not on the sample players'), `04-the-face.md` and `10-performance-row.md` (upper-row wording and CHOPPER key sentence no longer says the sample players have none). Added Phase 59 pins to `docs/guide/check.sh` over all six pages (strings/pads, CPU/memory hit, default LIVE/lighter, `STRETCH` off, old sessions LIVE, non-learnable, sampled at note-on, DRUMS unaffected) plus gone guards for the retired 'sample players have no quality key' / 'runs only WSOLA' / 'not on the sample players' claims. `README.md` dependency/licence notes updated for `audio-stretch` 0.1.0 (MIT, pure-Rust Signalsmith Stretch 1.3.2 port) and its `rustfft` / `num-complex` / `num-traits` (MIT OR Apache-2.0) deps, keeping the vendored Signalsmith C++ notes and noting the C++ compiler is now only for the CHOPPER's offline `HI-Q`. Ruling on help card: `ui/help.rs` is unchanged — the existing `RE-PLAYER: LOAD its card; REPITCH, RESTART, STRETCH, START` line is 58 chars and adding `QUALITY` would be 67, over the 64-character `HELP_LINE_MAX`; `help-card.png` was therefore not retaken. Screenshot session: 2026-12-27, fresh `Xvfb :131`/`:132`/`:133` at `2000x1400x24` (each `getdisplaygeometry` said `2000 1400`, window `1960x1340` at `WINIT_X11_SCALE_FACTOR=2`), fresh empty `/tmp/takka-guide-59-sampler`/`-poly`/`-replayer`, `+` at 1898,94 then picker rows `SAMPLER` 980,568 / `POLYSAMPLER` 980,616 / `RE-PLAYER` 980,808, nine seconds, pointer parked at 1990,1390, `import -window` uncropped; retook `sampler-face.png`, `poly-face.png`, `re-player-face.png` (each shows `LIVE` lit beside the dark `STRETCH`), recorded the phase-59 session bullet and updated the three rows in `docs/guide/src/img/README.md`; exact app/Xvfb PIDs killed, `pgrep` confirmed none of ours remained. `./docs/guide/check.sh` → `guide: ok`. No Rust changed, so no cargo gates were needed.
- **Task 6 (Review, fixes, stacked PR)** — Step 1 done (fresh read-only reviewer dispatched on the strong tier with the
  `origin/phase-58-chopper-stretch-quality...HEAD` diff, plan constraints and AGENTS.md; no Critical findings, seven
  Important/Minor findings recorded below). Step 2 done; Steps 3–4 (round-2 review and the stacked PR) not started.
  Review findings and dispositions:
  1. *Important — doc contradiction (`20-reference.md:67`)*: the sample players' `QUALITY` keys sat inside the sentence
     of controls that can all be taught. Reworded as a parenthetical exclusion on the shared `STRETCH` item ("the
     `QUALITY` keys beside it on those faces are face-only and not learnable"), updated the pinned phrase in
     `check.sh` and added a gone guard for the old contradictory phrase. `./docs/guide/check.sh` → `guide: ok`.
  2. *Important — CHOPPER spectral-engine test gap*: added `#[cfg(test)]`-gated accessors `Voice::has_hi_q_engine`,
     `VoicePool::hi_q_engine_count` and `ChopperMachine::hi_q_engine_count` (no production `pub` added) and unit tests
     `sample_voice_hi_q_engine_follows_the_constructor`, `voice_pool_builds_hi_q_engines_only_when_asked` and
     `chopper_voices_build_no_spectral_engine` proving `Voice::sample`, `VoicePool::new(..., false)` and
     `ChopperMachine::new` carry no Hi-Q engine while `Voice::sample_with_hi_q`/`VoicePool::new(..., true)` do.
  3. *Minor — no_alloc HI-Q tests missed the one-shot tail*: shortened the sample in
     `a_hi_q_sampler_allocates_nothing_in_the_mix_path` and `a_hi_q_replayer_allocates_nothing_in_the_mix_path` from
     2.0 s to 0.25 s (at 180 BPM ≈ 8.7 k output samples), so the Drain/Flush tail runs inside the 25-block measured
     window after `reset()`; peak > 0 and allocator count 0 still hold.
  4. *Minor — machine-level HI-Q with no sample untested*: added
     `hi_q_replayer_with_no_sample_is_silent_and_finite` (`tests/replayer.rs`) and
     `hi_q_sampler_with_no_sample_is_silent_and_finite` (`tests/sampler.rs`), both asserting finite zero output/no
     panic under `STRETCH` + HI-Q.
  5. *Minor — stale RE-PLAYER alt text (`35-the-re-player.md:3`)*: removed the nonexistent dark `HI-Q` at launch;
     now reads `NO SAMPLE, REPITCH, RESTART and LIVE lit, STRETCH dark` (no check pin affected).
  6. *Minor — one-shot Hi-Q end not pinned near zero*: added
     `hiq_stretch_one_shot_stop_fade_reaches_near_zero`; it failed at tempo 2 (final sample `-0.0287`), so added a
     10 ms output-time stop fade in `HiqStretch::next_sample` before `finished` (`STOP_FADE_SECONDS`, precomputed
     `stop_fade` field) without changing output length tolerance; test now passes at tempos 0.5/1.0/2.0.
  7. *Minor — stale doc comments*: `voice.rs` `Source` doc now names `Voice::sample_with_hi_q`; `replayer_panel.rs`
     `draw_keys` doc reworded to list `REPITCH`/`RESTART` switch keys plus the shared `STRETCH` and `QUALITY` keys.
     The redundant back-to-back `set_stretch`/`set_live` `apply_settings` sweep in `renderer.rs` was left unchanged
     (report-only; harmless and avoids touching renderer behaviour).
  Gates after the fixes: `cargo nextest run --workspace` (2824 passed, 1 skipped), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). Updated branch diff saved to
  `.superpowers/phase-59-review.diff`.
  - Review round 2 (fresh reviewer, strong tier, reading the updated 51-file diff): **round 2 clean** — no Critical or
    Important findings; all seven round-1 findings verified ADDRESSED; scope/AGENTS conventions/Review Focus/guide
    wording verified. Three report-only P2 notes were fixed: stale phase-58 comment in `docs/guide/check.sh:792` no
    longer says "not on the sample players"; `live_stretch.rs` module doc now names both `Wsola` and `HiqStretch` as
    `LiveStretch` implementations; Tasks 1–5 and Task 6 steps 1–3 checkboxes ticked (Step 4 PR open after this).
    Final gates re-run by the orchestrator after those fixes: from `rust/`, `cargo nextest run --workspace` 2824
    passed, 1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean;
    `./docs/guide/check.sh` printed `guide: ok`; `pgrep -x takka-acid` and `pgrep -a Xvfb` printed nothing.
- **PR:** opened as a stacked PR against `phase-58-chopper-stretch-quality`: https://github.com/iansaiccount/takkaacid/pull/107
  (branch `phase-59-sample-player-quality`). Player ear check of `HI-Q` vs `LIVE` (strings/pads and a short one-shot)
  is the pre-merge listen.
