# The Trim — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use `- [ ]` checkboxes.

**Goal:** a zone's start, end and loop points are numbers in the patch's document that the player moves on a card with a
drawn waveform, and every voice honours them — with the 10 ms seam blend at the wrap, so a loop point the player moved is
still a wave.

**Architecture:** `acid-core` gains `Region` (start, end, an optional sustain loop) beside `Zone`, and `voice.rs`'s
`Source::Sample` reads that region instead of the whole file — the one new audio-path state, a crossfade at the wrap. The
import stops baking its trim into the bytes: it writes the whole recording, peak-normalised, and records the region it used
to bake, so a re-import sounds like a phase-16 one while its numbers are now editable. `patch.json` gains one optional field;
the session file and `SAVE_VERSION` do not move. The card is a sibling of the patch card in `ui/sampler_panel.rs`.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (`eframe`/`egui` 0.37, `cpal`, `midir`, `serde`, `rfd`),
`cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 18/01-the-trim.md` — read it first. Its approaches A–E are the player's calls; `## Constraints` is
binding; its `## The tests that make it safe` names the seven phase-16 tests that must move.

**Base:** `main` with **phase 17 merged** (both rounds change `patch_library::land_one`; phase 17 first is the design's own
ordering). Cut `phase-18-the-trim` from it.

## Global Constraints

- **Nothing that already ships may move.** The 303, the drum machine, the mixer and the default console's bytes are untouched;
  `tests/voice_*.rs` (except the sample ones this round owns), `tests/accent.rs`, `tests/gain_staging.rs`,
  `the_console_still_writes_these_bytes` and `tests/fixtures/console_default.bin` pass **unmodified**.
- **`SAVE_VERSION` stays 22.** The session file carries a patch *name* and knows nothing of zones. `patch.json` gains an
  **optional** field, which is backward-compatible in both directions and needs no version of its own.
- **A v16 patch folder plays as it does today.** No `region` means the whole file, looped or not by the `looped` field that
  is still written. That is a test with pinned bytes, not a hope.
- **One place decides the invariants.** `Region::clamped(len)` — `0 <= start < end <= len`, `start <= sustain.start <
  sustain.end <= end`. Load, import and the card all go through it.
- **The region is `f32` seconds in the document and `f32` samples at playback.** `SavedRegion::to_region(rate, len)` and
  `Region::to_saved(rate)` are the only conversions; a rate change re-decodes and re-converts, and the seam stays a wave.
- **The loop is spelled `sustain`** (`Region.sustain: Option<Loop>`), because `loop` is a keyword and a held note's loop is
  its sustain loop. The document's field is `"sustain"`.
- **No allocation, no lock on the audio path.** The crossfade and the end fade read the `Arc` the voice already holds.
  `tests/no_alloc.rs` gains a window over a **looped, crossfading** voice.
- **`Zone` is built at compile time only** — `sampler_patches::compile`, `patch_library::build_zones`, and the card's
  republish. The audio thread receives finished `Arc<Patch>`es.
- **One commit per gesture.** A drag commits on `drag_stopped()`, a key press commits on the press: one `Request`, one
  document write, one `Arc` swap. Never per frame.
- **No `_` arm, no `==` on a catalogue.** `Handle` (`Start`, `End`, `SustainStart`, `SustainEnd`) is a catalogue with `ALL`
  and a derived `index()`; the card's `egui::Id`s come from `index()`, never a literal.
- **Panel behaviour is tested through `draw_panel`** in `tests/sampler_live.rs` with `tests/common/mod.rs`'s harness, at
  0.65× for the fit test.
- **No font glyph.** Every drawn character is ASCII from the bundled font; the wave is `Shape`s.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **A seam that clicks at a loop the import did not choose.** Task 2 — `a_loop_point_the_player_moved_is_still_a_wave`.
2. **A region the voice can read backwards** — a hand-edited `patch.json`. Task 1 and Task 4 —
   `a_region_that_is_clamped_cannot_read_backwards`, `a_hand_edited_region_is_clamped_on_load`.
3. **A v16 folder that plays differently.** Task 4 — `a_v16_patch_document_opens_as_the_whole_file`.
4. **A click at a shortened end.** Task 2 — `a_shortened_end_fades_instead_of_stepping`.
5. **An allocation or a free on the audio path.** Task 2 — `a_looped_region_allocates_nothing` in `tests/no_alloc.rs`.
6. **A trim lost by a launch, or a file written per frame.** Task 4 and Task 5 — `set_region_writes_the_document_and_answers_the_patch`,
   and the request is one per gesture (asserted by counting requests through `draw_panel`).
7. **A factory zone offered a trim it cannot save.** Task 6 — `a_factory_patch_has_no_trim_row`.
8. **A card that does not fit at 0.65×**, or a drag routed by a literal id. Task 6 —
   `the_trim_card_fits_the_smallest_window`, and every id built from `Handle::index()`.
9. **A rate change that moves the pitch or the seam.** Task 4 — `a_rate_change_keeps_the_region_and_the_pitch`.
10. **A phase-16 test quietly deleted instead of moved.** The seven in the design's table each appear in a task below with
    its new assertion, and `## Progress` says what each one now measures.

---

### Task 1: `Region` in the core, and a `Zone` that carries one

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/tests/sampler.rs`

**Interfaces:**
- Consumes: `Zone` as it is, `midi_to_hz`, `lay_out`.
- Produces:
  - `pub struct Loop { pub start: f32, pub end: f32 }` — sample indices into the zone's file.
  - `pub struct Region { pub start: f32, pub end: f32, pub sustain: Option<Loop> }`.
  - `Region::whole(len: usize) -> Region`, `Region::clamped(self, len: usize) -> Region`, `Region::span(&self) -> f32`.
  - `Zone { sample, root_hz, key_low, key_high, level, region }`; `Zone::looped(&self) -> bool`.

**Steps:**

- [ ] **Step 1: Write the failing tests** — in `acid-core/tests/sampler.rs`:

```rust
#[test]
fn a_whole_file_region_is_a_zone_with_no_trim() {
    // `Region::whole(len)`: start 0, end len, no sustain — what a factory zone and a v16 document both mean.
}

#[test]
fn a_region_that_is_clamped_cannot_read_backwards() {
    // end past the file, start below zero, end <= start, a sustain pair crossed, a sustain outside the region, a NaN:
    // `clamped` answers a region holding every invariant and never panics. The NaN arm is not decoration — a hand-edited
    // json is an `f32` nobody validated.
}

#[test]
fn a_zone_answers_whether_it_loops_from_its_region() {
    // `Zone::looped()` is `region.sustain.is_some()`. There is no field left that can disagree with it.
}
```

- [ ] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test sampler`. Expected: no `Region`; and
  five `Zone` literals plus `sampler.rs:319` fail to compile once the field lands, which is the seam doing its job.
- [ ] **Step 3: Implement** `Loop`, `Region`, `Zone.region`, `Zone::looped()`; update `sampler.rs`'s own `Zone` uses. Do
  **not** touch `voice.rs` in this commit.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-core`.
- [ ] **Step 5: Gates and commit** — `feat(core): a zone is a region of a file, with a sustain loop of its own`.

---

### Task 2: The voice reads the region — and the seam moves to the wrap

**Files:**
- Modify: `rust/crates/acid-core/src/voice.rs` (`Source::Sample`, `next`, `retrigger`, `Voice::sample`, `Voice::set_sample`),
  `rust/crates/acid-core/src/sampler.rs` (the `set_sample` call site)
- Test: `rust/crates/acid-core/tests/voice_trim.rs` (new), `rust/crates/acid-app/tests/no_alloc.rs`

**Interfaces:**
- Consumes: Task 1's `Region`.
- Produces: `Voice::sample(sample_rate, sample, root_hz, region)`;
  `Voice::set_sample(&mut self, sample: Arc<[f32]>, root_hz: f32, region: Region)` — the `looped: bool` argument is gone;
  `Source::Sample { sample, position, ratio, root_hz, region }` with a 10 ms `FADE` constant shared by the wrap and the end.

**The arithmetic, written down before it is coded** (the one thing this round must not invent twice): `position` is an
absolute index into the file. Each sample: if `sustain` is `Some` and `position >= sustain.end`, wrap
`position = sustain.start + (position - sustain.end).rem_euclid(sustain.end - sustain.start)`; a read inside the last `FADE`
samples of the loop overlaps the tail with the span immediately *before* `sustain.start`. If `sustain` is `None` and
`position >= region.end`, the source is silent and the last `FADE` samples fade linearly. Interpolation at either boundary
reads across the boundary, so the seam is one sample wide and never a step.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
// acid-core/tests/voice_trim.rs
#[test]
fn a_loop_point_the_player_moved_is_still_a_wave() {
    // A 2 s 220 Hz file with a sustain loop the test chose — not one the import would have chosen. Render 3 s and measure
    // the wrap the way tests/sampler_patches.rs measures the pool's: against the file's own RMS sample step. THE HEADLINE.
}

#[test]
fn a_voice_starts_at_the_region_s_start() {
    // start = 0.5 s: the first rendered sample is the file's sample at 0.5 s, not at 0.
}

#[test]
fn a_shortened_end_fades_instead_of_stepping() {
    // A region whose end cuts a 220 Hz wave mid-cycle: the last 10 ms decays to zero, measured against the wave's own step.
}

#[test]
fn a_sustain_loop_stays_inside_its_own_span() {
    // 5 s of render on a 0.1 s loop: the output's period is the loop's, so the loop is being followed and not the file.
}

// acid-app/tests/no_alloc.rs — inside `the_audio_path_never_allocates`
#[test]
fn a_looped_region_allocates_nothing() {
    // 1,000 blocks with the voice inside the crossfade for all of them: zero allocations and zero frees.
}
```

- [ ] **Step 2: Run and watch them fail** — the signature mismatch first, then the seam at a moved loop.
- [ ] **Step 3: Implement** the region read, the wrap, the crossfade and the end fade, in that order; `FADE` lives beside
  `LOOP_FADE`'s old value and both are 10 ms because they are the same fade.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-core && cargo test -p acid-app --test no_alloc`.
- [ ] **Step 5: Gates and commit** — `feat(core): a voice reads its zone's region, and the seam is a crossfade at the wrap`.

---

### Task 3: The import keeps the recording whole, and records the region it used to bake

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs` (`land_one`, `shape` → the whole-file arm plus a region), `:56`'s
  `SavedPatchZone`
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Consumes: Task 1's `Region`; `patch_library::{sound_start, attack_end, rising, rising_before, MAX_SECONDS, PEAK, ATTACK, FADE}`.
- Produces: `fn shape(samples: &[f32], rate: f32, root_hz: f32) -> Option<(Vec<f32>, Region)>` — the file to write (the whole
  recording, peak-normalised, capped at `MAX_SAMPLES`) and the region the old `shape` used to bake; `land_one` writes the file
  and stores the region.

**Steps:**

- [ ] **Step 1: Write the failing tests** — the three phase-16 tests **move** rather than being deleted:

```rust
#[test]
fn an_import_keeps_the_recording_whole() {
    // The written file's length is the decoded recording's, peak-normalised: the trim is not in the bytes any more.
}

#[test]
fn an_import_records_the_region_it_used_to_bake() {
    // A held tone: region.start == sound_start, region.end <= start + 10 s, region.sustain == the loop the old code cut,
    // and `Region::clamped` accepts it. A decaying pluck: no sustain.
}

#[test]
fn a_loop_is_cut_from_the_sound_and_not_from_the_room_before_it() {
    // MOVED from the written file to `region.sustain.start`, on the same room-tone fixture (1.5 s of room, then the tone):
    // the loop begins inside the tone, not inside the room, and the assertion is the same sentence it always was.
}

#[test]
fn a_looped_import_is_a_wave_at_its_seam() {
    // MOVED from the bytes to the voice: compile the imported patch, render across the wrap, measure against the file's
    // own sample step. The seam now lives where the player can move it, so this test reads the voice.
}

#[test]
fn a_file_too_short_to_hold_a_loop_plays_out() {
    // MOVED: `region.sustain` is `None`, and the region is still the whole file — a readable WAV is never "not a WAV".
}

#[test]
fn a_re_import_sounds_like_a_phase_16_import() {
    // The room-tone fixture through the new import: root, level, region.start and the sustain span are the numbers phase
    // 16's `shape` produced — so a re-import is the same sound with editable numbers, not a different one.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement.** `shape` normalises the whole decode (and still refuses a file too short to hold anything) and
  computes the region with the old arithmetic — `sound_start`, `ATTACK`, `rising_before`, `FADE`'s span — so the numbers are
  the ones the pool was tuned with. `land_one` writes that file and stores `SavedPatchZone { source, root_hz, level,
  looped: region.sustain.is_some(), region: Some(region.to_saved(rate)) }`.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): an import keeps the recording and records its region`.

---

### Task 4: The document's one optional field

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs` (`SavedPatchZone`, `SavedRegion`, `build_zones`, `set_region`),
  `rust/crates/acid-app/src/main.rs` (the import notice reads the region)
- Test: `rust/crates/acid-app/tests/patch_library.rs`, `tests/fixtures/patch_v16.json` (new pin)

**Interfaces:**
- Produces: `SavedRegion { start: f32, end: f32, sustain: Option<SavedLoop> }` (seconds);
  `SavedRegion::to_region(&self, rate: f32, len: usize) -> Region`, `Region::to_saved(&self, rate: f32) -> SavedRegion`;
  `SavedPatchZone.region: Option<SavedRegion>` with `#[serde(default)]`;
  `patch_library::set_region(dir: &Path, name: &str, zone: usize, region: Region, rate: f32) ->
  Result<Arc<Patch>, ImportError>`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_v16_patch_document_opens_as_the_whole_file() {
    // `tests/fixtures/patch_v16.json`: a document with `looped: true` and no `region`. It loads with one zone over the
    // whole file, a sustain loop over the whole file, and plays as it did — the pin the design promised.
}

#[test]
fn a_region_round_trips_through_its_document() { /* write, read, same four numbers within a sample */ }

#[test]
fn a_hand_edited_region_is_clamped_on_load() {
    // start 9, end 2, sustain crossed: it loads, clamped, and the zone is playable — never a refusal for a region.
}

#[test]
fn a_region_in_seconds_lands_on_the_same_samples() { /* 0.5 s at 48 k is 24_000, both ways, at 44.1 k it is 22_050 */ }

#[test]
fn set_region_writes_the_document_and_answers_the_patch() {
    // The document on disk changes and the returned patch's zone has the new region, with no decode (the file is read
    // once, as before).
}

#[test]
fn a_rate_change_keeps_the_region_and_the_pitch() {
    // The same document at 48 k and at 96 k: the region's seconds are equal, the root's Hz is equal, and the seam is a
    // wave at both.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the two types, the two conversions, `build_zones` resolving `None` to `Region::whole` and
  `Some` through `clamped`, and `set_region` (read the document, clamp, write, answer the compiled patch).
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library --test persist`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): a zone's region is in its document, and a v16 one is the whole file`.

---

### Task 5: `main` — one request per gesture, and the sound follows it

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs` (`Request`), `rust/crates/acid-app/src/main.rs` (the arm), `state.rs` (the
  notice's words, if they live there)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Produces: `device::Request::TrimZone { zone: u8, region: Region }`; `main`'s arm calling `patch_library::set_region` and
  then publishing what it answers (the import's `land_import` publish shape, phase 16's fix): the machine plays the new
  region on the gesture that asked for it, and a notice says what happened.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_trimmed_zone_reaches_the_machine() {
    // Through the seam `main` calls: `set_region` then publish, and the Rack's published patch has the new region on the
    // frame of the trim — the same order `a_zone_added_to_the_playing_patch_reaches_the_machine` pins.
}

#[test]
fn the_notice_still_says_looped_or_one_shot() {
    // `LOOPED` and `ONE SHOT` are unchanged words, read from `region.sustain` — a face's word moved, not a face's word
    // changed.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the request, the arm, the publish order, and the notice words from `Zone::looped()`.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test mixer`.
- [ ] **Step 5: Gates and commit** — `feat(panel): a trim reaches the machine on the gesture that made it`.

---

### Task 6: The trim card

**Files:**
- Create: nothing — `ui/sampler_panel.rs` is the card's home, as the patch card's is
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` (the `TRIM` row, `trim_card`, `Handle`), `ui/tips.rs`,
  `ui/mod.rs`, `state.rs` (which zone and which handle are being dragged; nothing saved)
- Test: `rust/crates/acid-app/tests/sampler_live.rs`

**Interfaces:**
- Consumes: the published `Arc<Patch>` (the samples for the wave), `SharedState::zone`/`set_zone`,
  `device::Request::TrimZone`, `Region`, `Region::clamped`, `Zone::root_hz` (for the period step).
- Produces: `sampler_panel::Handle { Start, End, SustainStart, SustainEnd }` with `ALL` and `index()`;
  `trim_card(...) -> Option<CardAnswer>`; the `TRIM` row in the patch card, drawn only for a patch the player owns;
  `tips::Control` entries for the row and every key.

**The card, as it must read on the face** (`## The face` in the design is the sketch):

```
TRIM  MY PIANO  ZONE 1/3
[ one polyline per design pixel column, four vertical handles, one of them selected ]
start 0.000 s   end 2.140 s   sustain 0.120 - 2.140 s
-  +  SNAP  LOOP  RESET  CLOSE
```

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_patch_card_offers_trim_for_your_own_patch() { /* a user patch: the row is there; `draw_panel`'s painted text */ }

#[test]
fn a_factory_patch_has_no_trim_row() { /* absent, not greyed — the door is not offered */ }

#[test]
fn dragging_the_start_handle_moves_the_start() {
    // RawInput: press inside the start handle's grab zone, move, release. One `Request::TrimZone` with a moved start, and
    // the region is clamped. The drag's id is `Id::unique(("trim-handle", Handle::Start.index()))`.
}

#[test]
fn the_period_keys_move_by_one_period() {
    // A 220 Hz zone: `+` moves the selected handle by 1/220 s, within a sample. Derived from the measured root, not a
    // constant.
}

#[test]
fn snap_moves_a_loop_handle_to_a_rising_crossing() {
    // A handle parked mid-slope: `SNAP` lands it on a rising zero crossing within a period, and the seam test then passes.
}

#[test]
fn loop_toggles_without_losing_the_pair() {
    // `LOOP` twice: the region is one-shot in between and the sustain pair is the same one afterwards.
}

#[test]
fn dragging_commits_once_and_not_once_a_frame() {
    // Ten frames of a held drag, one release: exactly one request. The rule the design's E1 made.
}

#[test]
fn the_trim_card_fits_the_smallest_window() {
    // 0.65x with a long patch name: every readout, every key and the wave inside the panel, none overlapping.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the wave (one min/max column per design pixel from the published samples, `Shape::line`), the
  four handles with 8 px grab zones, the selected-handle readout, the keys with tips, and the `TRIM` row gated on
  `sampler_patches::ships(&name)` staying false — the same predicate `ADD A ZONE` uses, not a second one.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live`.
- [ ] **Step 5: Gates and commit** — `feat(panel): the trim card — a wave, four handles, and a loop you can move`.

---

### Task 7: The book

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/img/README.md`,
  `docs/guide/src/img/sampler-card.png` (retaken or added beside it), `docs/guide/check.sh`, `EAR_TESTING.md`

**Steps:**

- [ ] **Step 1: The prose.** `26-the-sampler.md`'s `## Your own samples` gains `### Trimming a zone`: what the region is,
  the four handles, that `-`/`+` step by a period of the note the file was measured at, what `SNAP` does, `LOOP`, `RESET`,
  and the two limits — a trim belongs to the patch (re-importing the file starts again), and a factory patch has no `TRIM`.
- [ ] **Step 2: The pins** — `TRIM`, `SNAP`, `RESET`, and the sentence "a loop point you move is still a wave" go into
  `check.sh`'s list. Run `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: The picture** — through `img/README.md`'s procedure (`AGENTS.md`: `getdisplaygeometry` 2000×1400, the window
  1960×1340, a fresh `TAKKA_ACID_DATA_DIR`, a patch imported first, the pointer parked away from the panel), with its row
  updated in the same commit.
- [ ] **Step 4: `EAR_TESTING.md`** — three items: a loop that must not click where the import did not put it, an attack
  recovered by dragging `start` back into the room tone, and an end that must not tick.
- [ ] **Step 5: Gates and commit** — `docs(guide): trimming a zone, and why a moved loop is still a wave`.

---

### Task 8: The review

- [ ] Dispatch a fresh read-only reviewer over the whole branch diff against phase 17's merge base, given this plan's
  Files/Interfaces blocks and `## Review Focus` — not the session's reasoning. It reports; it does not edit. Fix what it
  finds with RED→GREEN tests, record each finding and ruling in `## Progress`, then open the PR. There is no self-review
  fallback (`AGENTS.md`).

---

## Non-goals

- **No slicing, no velocity layers, no per-zone send, no key-range editing.**
- **No sample processing**: no normalise knob, reverse, gain, time-stretch or fade control; no destructive edit of a file.
- **No factory-patch editing** and no `SAVE AS MY PATCH`.
- **No zoom lane, no scroll, no waveform image.**
- **No auto-slice** and no "find the loop for me".
- **No `SAVE_VERSION` bump** and no second region format.

## Progress

- **Base:** `origin/main` at `ce62179` ("Phase 17 — compressed imports (#37)"). Branch `phase-18-the-trim`.
- **Task 1 — `Region` in the core.** `Loop`, `Region` (`whole`, `span`, `clamped`), `Zone.region`, `Zone::looped()`; the
  compiler walked every `looped` reader. Three new tests in `acid-core/tests/sampler.rs`, RED as the missing types, then
  green; workspace tests, clippy and fmt green. Ruling: `Region::clamped` swaps a crossed start/end (and a crossed sustain
  pair) and falls back to the whole file when a span collapses to zero, rather than refusing the region or producing an
  empty one. Cost if wrong: a hand-edited nonsense region becomes the whole file instead of a refusal; the voice still
  never reads backwards.
- **Task 2 — the voice reads the region.** `Voice::sample`/`set_sample` take `Region`; `Source::Sample` wraps
  `position` around the sustain span, crossfades the last 10 ms into the span behind the loop start, fades a one-shot's
  last 10 ms, and interpolates across the loop boundary. `FADE_SECONDS = 0.010` is one constant for both fades. Four new
  tests in `acid-core/tests/voice_trim.rs` and `a_looped_region_allocates_nothing` in `tests/no_alloc.rs`; mutation check
  with `FADE_SECONDS = 0.0` fails both `a_loop_point_the_player_moved_is_still_a_wave` and
  `a_shortened_end_fades_instead_of_stepping` (without the crossfade the moved loop's step is ~10x the wave's RMS step).
  Gates green. Ruling: the wrap fade is capped at `min(loop.start, loop_len / 4)` so a loop shorter than the fade does not
  blend its whole span; cost if wrong a sub-40 ms loop gets a shorter crossfade than 10 ms.
- **Task 3 — the import keeps the recording and records its region.** `shape` returns `(Vec<f32>, Region)`: the whole
  recording peak-normalised and capped, plus the region the old arithmetic baked (`loop_region` or `one_shot_region`).
  `land_one` writes that file and stores `looped: region.sustain.is_some()`, `region: Some(region.to_saved(rate))`.
  Moved tests: `a_loop_is_cut_from_the_sound_and_not_from_the_room_before_it` (now reads `region.start`/`region.span()`
  and the region slice), `a_looped_import_is_a_wave_at_its_seam` (now renders the loaded zone through `Voice` and
  measures the wrap), `a_file_too_short_to_hold_a_loop_plays_out` (`region.sustain == None`, region is whole),
  `an_import_writes_a_document_and_its_wav` (asserts the document carries a region), and
  `tests/sampler_patches.rs`'s looped-zone check (compiles the factory patch and inspects `compiled_zone.region.sustain`).
  New: `an_import_keeps_the_recording_whole`, `an_import_records_the_region_it_used_to_bake`,
  `a_re_import_sounds_like_a_phase_16_import`. All patch_library tests green, workspace gates green.
  Rulings: (1) Task 3 had to pull `SavedRegion`/`SavedLoop`, their two conversions, `SavedPatchZone.region` and
  `build_zones`' region resolution forward from Task 4, because `land_one` cannot store a region and `import_sample` cannot
  compile a zone with one without them; Task 4 adds the v16 pin, clamping/round-trip/rate tests, `set_region` and the
  notice. Cost if wrong: Task 4 is a smaller commit, no behaviour difference. (2) `Region::to_saved` cannot be an inherent
  method in `acid-app` (orphan rule: `Region` is in `acid-core`), so it is a public `ToSavedRegion` trait implemented for
  `Region`, keeping the call spelling `region.to_saved(rate)`; cost if wrong a caller outside `patch_library` imports the
  trait. (3) `patch_library::FADE` is deleted rather than left unused: the fade is now playback's `FADE_SECONDS` in
  `voice.rs`, one fact in one place; cost if wrong an import-side fade would be added as one shared constant again.
  (4) The plan's test comment "`region.start == sound_start`" contradicts its own Step 3 ("old arithmetic — `sound_start`,
  `ATTACK`, `rising_before`") and the design's "sounds like a phase-16 import"; `region.start` is the old looped cut's
  start (rising crossing at or after `sound_start + ATTACK`), and the test pins that window.
- **Task 4 — the document's one optional field.** `tests/fixtures/patch_v16.json` and its README note pin a v16 document
  with `looped: true` and no `region`; `build_zones` resolves absent `region` to the whole file (looped over the whole file
  when `looped`), `Some` through `SavedRegion::to_region`/`clamped`. `set_region` reads the document, compiles once, clamps
  against the compiled sample, swaps the region into that zone, writes the document and answers the compiled `Arc<Patch>`
  without a second decode. `main`'s import notice reads `LOOPED`/`ONE SHOT` from the last zone's `region.sustain` rather
  than the `ImportedPatch` bool. New tests: `a_v16_patch_document_opens_as_the_whole_file`,
  `a_region_round_trips_through_its_document` (pins the `sustain` spelling), `a_hand_edited_region_is_clamped_on_load`,
  `a_region_in_seconds_lands_on_the_same_samples`, `set_region_writes_the_document_and_answers_the_patch`, and
  `a_rate_change_keeps_the_region_and_the_pitch` (seconds, root and seam at 48 k and 96 k). Gates green. Ruling:
  `set_region` compiles the document once and swaps the clamped region into that compiled patch rather than calling a second
  compile after writing; cost if wrong a caller expecting `set_region` to avoid even the first WAV decode would need a
  published-patch parameter, which the plan's signature does not have.
- **Task 5 — a trim reaches the machine.** `device::Request::TrimZone { zone: u8, region: Region }`; `main`'s arm
  calls `set_region`, publishes the answered `Arc<Patch>` on the device's `SharedState` and says
  `trimmed <NAME>` (an error says `<NAME> <error>`). `patch_library::import_notice` owns the import notice's words so `main`
  and the test share them; `LOOPED`/`ONE SHOT` come from the last zone's `Zone::looped()`. New tests in `tests/mixer.rs`:
  `a_trimmed_zone_reaches_the_machine` (set_region → publish, `Arc::ptr_eq`, request variant) and
  `the_notice_still_says_looped_or_one_shot` (held tone → LOOPED, added → ADDED TO, pluck → ONE SHOT). Gates green.
  Rulings: `Request` drops its `Eq` derive because `Region` carries `f32` and cannot be `Eq`; cost if wrong a caller using
  `Request` as an `Eq` bound needs a custom comparison. `import_notice` moved the notice formatting from `main` into
  `patch_library` so the test pins the words the player actually sees; cost if wrong a second place describes the import
  notice.
- **Task 6 — the trim card.** `Handle { Start, End, SustainStart, SustainEnd }` and `TrimKey` are catalogues with derived
  `index()`, full matches and tips; every handle interaction uses `Id::unique(("trim-handle", Handle::index()))`. `TRIM` is
  a patch-card row only for the player's own patch and opens the trim card; the card is a shielded modal in the modal sweep.
  It draws the wave as one min/max `Shape::line_segment` per design-pixel column, four vertical handles with an 8 design-px
  grab zone (floored at 6 screen px), the three-part readout with the selected handle lit, and the six keys
  `-`/`+`/`SNAP`/`LOOP`/`RESET`/`CLOSE` with hover tips. Drags preview and commit once on `drag_stopped()`; keys commit on
  the press; the preview is kept until the published patch matches it. `-`/`+` step by `rate / root_hz`, `SNAP` takes the
  nearest rising crossing within one period, `LOOP` remembers its pair in `PanelState` across an off/on, `RESET`
  recomputes `patch_library::imported_region` from the whole file. New tests in `tests/sampler_live.rs`:
  `the_patch_card_offers_trim_for_your_own_patch`, `a_factory_patch_has_no_trim_row`,
  `dragging_the_start_handle_moves_the_start`, `the_period_keys_move_by_one_period`,
  `snap_moves_a_loop_handle_to_a_rising_crossing`, `loop_toggles_without_losing_the_pair`,
  `dragging_commits_once_and_not_once_a_frame`, `the_trim_card_fits_the_smallest_window`, and
  `reset_restores_the_region_the_import_recorded`; `tests/modal_live.rs`'s sweep now has nine cards including trim. Gates
  green. **Measured at the smallest window (`DESIGN_SIZE * 0.65`):** panel 637 × 435.5, card 293 × 338, wave 277.4 wide,
  **427 design-pixel columns**, **6.0 screen-px grab width** (8 × 0.65 = 5.2 floored at 6). Rulings: `RESET` recomputes the
  import region from the whole recording through the same arithmetic the import uses, so it survives `CLOSE` (and a
  relaunch) without a second document field; cost if wrong a phase-16 file whose bytes were already shaped resets to the
  region a phase-18 import would cut from it. `CardAnswer` drops `Eq` for `Region`'s `f32`. `trim_card` also refuses a
  factory patch if it is somehow open; the player has no door to one. `LOOP`'s remembered pair lives only in `PanelState`
  while the card is open, so the guide must not promise it across a close.
- **Task 7 — the book.** `docs/guide/src/26-the-sampler.md`'s `## Your own samples` now says the whole recording is kept and
  the import records the region, with `### Trimming a zone` covering `TRIM`, the drawn wave, the four handles, `-`/`+`,
  `SNAP`, `LOOP` (pair kept while the card is open), `RESET`, `CLOSE`, why a moved loop is still a wave, and the two limits
  (a trim belongs to the patch, re-importing starts again; factory patches have no `TRIM`). `20-reference.md` gained the
  trim-card gestures, `check.sh` pins `TRIM`, `SNAP`, `RESET`, and "a loop point you move is still a wave" (rewrapped so the
  phrase is on one line for the per-file pin), and `EAR_TESTING.md` gained items 15–17 (a moved loop must not click, the
  attack/room tone recovered by dragging `start` back, a shortened end or toggled loop must not tick). `sampler-card.png`
  retaken through `img/README.md`'s procedure: display `:86` at 2000 × 1400, window 1960 × 1340, fresh
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-18` with a hand-written `GUIDE PAD` patch and a 2 s 220 Hz WAV, the grab checked
  before install, `img/README.md`'s row updated. `./docs/guide/check.sh` → `guide: ok`.
- **Task 8 — the review.** A fresh read-only reviewer (no shell, so it reviewed the checked-out tree at `330eaff` against
  every Task's Files/Interfaces and the ten Review Focus items rather than running `git diff`, and said so) reported one
  Important and twelve Minor findings. All were acted on, each fix with a test where the behaviour is testable:
  - **P1 — `a_looped_region_allocates_nothing` never entered the crossfade.** The fixture had `sustain.start == 0`, so
    `min(fade, sustain.start, loop_len / 4)` was 0 and the new crossfade arm was never reached; the comment claimed
    otherwise. Fixed: loop `0.01 s .. 0.02 s`, fade length 120 samples across wraps in every block; comment now says
    "allocate nothing" (the harness counts allocations, not frees). Mutation check: inserting `vec![0.0; 1]` in the
    crossfade branch fails the test with 512,007 allocations; removing it passes.
  - **P2 — `TrimLoop` tip overpromised across a close.** Narrowed to "while the card is open".
  - **P2 — `trim_rate` lost the compiled rate when the stream was not `Running`, and used a `_` arm on `AudioStatus`.**
    Added `PanelState::sampler_trim_rate`, updated on `Running`, with an explicit three-variant match; new
    `the_trim_card_keeps_the_running_rate_when_the_stream_fails` was RED at 48 kHz and is GREEN at 44.1 kHz.
  - **P2 — two hand-built handle subsets bypassed `Handle::ALL`.** Added `Handle::shown(region)` filtering `ALL`; both
    interaction and drawing use it; new `every_handle_in_the_catalogue_is_shown_when_it_applies` (compile RED → GREEN).
  - **P2 — `ImportedPatch.looped` was a dead second copy of `region.sustain.is_some()`.** Deleted; the four tests now read
    `zone.looped()`.
  - **P2 — `Region::span` is `pub` with test-only callers.** Plan-mandated in Task 1 Interfaces; stands so the tests can
    assert a region's length; cost if wrong: one accessor without a production caller.
  - **P2 — stale doc on `a_looped_import_is_a_wave_at_its_seam`.** Rewritten to describe the region/voice measurement.
  - **P2 — design's "PREV/NEXT step keys" never landed.** Ruling: follow the plan's authoritative Task 6 face
    (`- + SNAP LOOP RESET CLOSE`), with the zone chosen by `ZONE` before opening; switching zones while the card is open
    needs close → turn `ZONE` → reopen `TRIM`. Cost if wrong: one extra gesture per zone.
  - **P2 — whole-recording peak normalisation can change the loop's level vs phase 16.** Design B1's consequence; the
    re-import test comment now says it pins root, the zone's level field, start and span, not gain. Cost if wrong: a loud
    moment outside the region changes the loop's level relative to a phase-16 import.
  - **P2 — `main`'s trim marked the session dirty although `SavedState` holds no trim.** Dropped `dirty = true`; the patch
    document is already durable. On a `set_region` error `main` now clears `sampler_trim_preview` so the card does not keep
    showing an unpersisted region. Cost if wrong: the unsaved lamp does not light for a patch-document edit.
  - **P2 — `RESET` differed from the import for a recording past the ten-second cap.** `shape` now computes the recorded
    region from the capped recording (`&samples[..whole_len]`), so `RESET`'s recomputation from the written file is the same
    region; new `reset_region_matches_the_import_for_a_capped_long_recording` was RED and is GREEN.
  - **P2 — `SNAP` could land outside the region and swap/drop a pair.** `nearest_rising` now takes inclusive bounds; each
    handle searches only within its valid span (Start `< end`, End `> start`, sustain start `< loop end`, sustain end
    `> loop start`), so `SNAP` never swaps or drops the region. Cost if wrong: no crossing in bounds leaves the handle alone.
  The reviewer could not run the gates; the executor ran all four green before committing these fixes. Because that review
  could not inspect the committed diff, a second fresh reviewer was dispatched over the final branch diff before the PR.

- **Second fresh reviewer over the committed diff (`main..f735ad0`, supplied as a patch file because the reviewer has no
  shell).** It read the whole 3,789-line diff, the plan, the tree and the retaken picture, and checked all ten Review Focus
  items clean. It reported two Important and five Minor findings; all were fixed with RED→GREEN where testable:
  - **Important — `SNAP`'s bounds were a no-op at sample-index magnitudes (`f32::EPSILON` is below the ULP above 2.0), so
    `SNAP` could still snap a handle onto its opposite boundary and collapse the region or drop the loop.** Fixed with
    `next_down()`/`next_up()` on the open boundaries (strict at every magnitude); new
    `snap_cannot_collapse_a_region_or_drop_its_loop` was RED (region became whole, sustain dropped) and is GREEN.
  - **Important — a loop at start 0 has no material before it, so the 10 ms crossfade is zero there, while the guide and
    EAR item 15 said "wherever the loop now is".** Ruling: there is nothing before sample 0 to blend into; the guide's
    paragraph, EAR item 15 and `voice.rs`'s comment were narrowed to say so (the pinned sentence "a loop point you move is
    still a wave" remains true where material precedes the start; a loop dragged to the first sample keeps its own start).
    Cost if wrong: an unshaped recording looped from its first sample can click at the wrap — factory and phase-16 files
    have a baked seam, and the player can move the loop start right.
  - **Minor — a drag release dropped the last frame's pointer movement.** `drag_stopped()` now applies the release frame's
    pointer position before committing; new `dragging_commits_at_the_release_position` was RED (committed the previous
    frame) and is GREEN.
  - **Minor — vacuous `matches!` assertion in `a_trimmed_zone_reaches_the_machine`.** Removed; the publish/region assertions
    remain.
  - **Minor — `dispatch::escape` comments did not name the trim card.** Updated both the rung list and the branch comment.
  - **Minor — turning `LOOP` off left a hidden sustain handle selected.** Selection falls back to `Start` (on the toggle
    and on any frame the selected handle is not shown); new `turning_the_loop_off_keeps_a_visible_selection` was RED and is
    GREEN.
  - **Minor — exact float equality on the short-file round trip.** Loosened to one sample, matching the other round-trip
    tests.
  - **Deferred untested low-risk arms (deliberate):** the card's `ships` guard (no face can open it), `set_region`'s
    out-of-range zone arm, and `main`'s `kit_rate == None` silent return (unreachable once a user patch is published).
  The executor ran all four gates green after this second pass; the second review's merge verdict was "OK with notes" on
  the two Important items, both now addressed and tested.
- **Rulings carried in from the design:** all three sections on a card with a drawn wave (the player's call); your own
  patches only; the import keeps the whole recording and records the region it used to bake; the seam is a 10 ms crossfade at
  the wrap, which is also the end fade.
- **Rulings made while planning, with what they cost if wrong:**
  - The loop is spelled **`sustain`** because `loop` is a keyword; the document's field is `"sustain"` too, so nothing
    translates it. Cost if wrong: a word in a hand-editable file that a reader has to look up once.
  - **`Region::clamped` owns every invariant**, rather than the loader and the card each clamping their own. Cost if wrong:
    one clamping rule where a player's hand-edited json and their drags could disagree.
  - **`shape` keeps its name and returns the file plus the region** rather than being split into two functions, because
    `tests/patch_library.rs` and the pool's reasoning are written in its vocabulary. Cost if wrong: a name that now does two
    things, which the doc comment has to say.
- **The seven moved tests are the round's real risk.** Each appears in Task 3's list with what it now measures; if one is
  quietly deleted instead, that is the finding this plan exists to prevent.
- **`RESET` after `CLOSE`** (`## What is left to the builder`): resolved by recomputing the import's region from the whole
  file in `patch_library::imported_region`, so it survives `CLOSE` and the guide promises it; the remembered `LOOP` pair is
  only kept while the card stays open, and the guide says so.
