# Bring Your Own Samples — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.
> Steps use `- [ ]` checkboxes.

**Goal:** a WAV the player chose, imported into a patch of their own at `<data>/patches/<NAME>/`, rooted at its measured
fundamental, laid out across the keyboard by the roots alone, looped when its tail is still sounding — and a saved song
that names it, keeps its silence when the folder has gone, and says so.

**Architecture:** `acid-core` gains one thing — `Patch.name` becomes owned, and the map's arithmetic (`lay_out`) lives
beside `Zone`. `acid-app` gains a disk half (`patch_library`, built on `kits`' playbook), two measurements (`pitch`),
a second `SampleSource` variant the compiler walks every site of, one name lookup over code and disk, and a patch card
with two import rows and a delete.

**Tech Stack:** Rust 2024, `acid-core` (DSP, no dependencies beyond `std` and an optional `serde`), `acid-app` (egui
0.37 / eframe, cpal, midir, serde, `arc-swap`, `rfd`), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 16/01-bring-your-own-samples.md` — read it first. Its approach tables (A–F) are the player's
calls; `## The how` is what this plan implements; `## Constraints` is binding and several entries there were paid for by
a builder check that found them missing.

**Base:** `main` at `34f6e00` ("Phase 15 — the sampler (#35)"), merged and green at 98 suites. Cut
`phase-16-bring-your-own-samples` from it.

## Global Constraints

- **Nothing that already ships may move.** The 303's and the drum machine's engine output, every existing face, and the
  default console's bytes are untouched. `tests/voice_*.rs`, `tests/accent.rs`, `tests/gain_staging.rs`,
  `tests/waveform.rs`, `the_console_still_writes_these_bytes`, `tests/fixtures/console_default.bin` and
  `tests/fixtures/session_v16.json` are the net and must pass **unmodified**.
- **`SAVE_VERSION` 22.** `SavedSampler.zones` and `SavedZone` leave; every remaining field is `#[serde(default)]`.
  `tests/persist.rs` pins the bytes, renames the pin to `the_save_version_is_pinned_at_twenty_two`, and gains
  `a_v21_document_opens_as_it_was`.
- **`sanitize` never touches the disk.** It runs on every save through `rack_to_saved` and takes no directory; a
  filesystem check there makes the suite read the developer's own `~/.local/share` and drops a name while a disk is
  unmounted. A user patch name resolves in `main`, which owns the directory.
- **One lookup for a patch name.** `sampler_patches::named` answers for factory and library alike; `ships()` keeps
  meaning *compiled in*. No second path may decide what a name means.
- **No allocation, no lock on the audio path.** A file-backed patch resolves where it is published. A silent patch
  **carries the name it stands for**, so `fill_if_silent`'s once-a-frame compare settles instead of republishing.
- **No `_` arm, no `==` on a catalogue.** `SampleSource` is matched in full wherever it is matched; `Site`/`Kind`-style
  catalogues added here get `ALL` and a derived `index()`.
- **Names are upper-case ASCII**, folded from the file's stem, and the folder takes the same name as the display.
- **The save file is a contract**; `AGENTS.md`'s *One list per fact* rules apply to every table this round adds.
- **Panel behaviour is tested through `draw_panel`** in `tests/*_live.rs`, with `tests/common/mod.rs`'s harness — no
  second geometry.
- **Dialogs in `main`, paths in `patch_library`/`persist`.** Every import step is a plain path function, testable with
  a `tempdir` and no display.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes this phase implies, each with the test that owns it, in the task below.

1. **A user patch is silent on the frame it is picked.** `compile` reads the disk; the publish order is the app's own.
   Task 4 and Task 6 — `a_user_patch_is_audible_the_block_it_is_picked`.
2. **An allocation a frame from a missing folder.** A silent patch with an empty name re-publishes for ever. Task 5 —
   `a_missing_patch_settles_instead_of_republishing`.
3. **A missing folder that substitutes a sound.** The book's rule for a kit is silence, not a default. Task 5 —
   `a_missing_patch_keeps_its_name_and_plays_nothing`.
4. **The detector answers an octave out on real material.** The corpus cannot see it. Task 2 —
   `the_detector_agrees_with_every_pool_recording` (pitch class) and `the_detector_answers_the_octave_of_a_sine`.
5. **A loop that clicks.** Task 2 — `a_looped_import_is_a_wave_at_its_seam`, `a_decayed_tail_is_not_looped`.
6. **A map with a gap, or a root outside its own range.** Task 1 — `every_root_set_covers_the_keyboard`,
   `every_root_falls_inside_its_own_zone`.
7. **A rate change that moves the pitch or does not re-read the file.** Task 6 — `a_rate_change_re_reads_a_patch_at_the_new_rate`.
8. **An import that overwrites a patch, or shadows a factory name.** Task 3 — `an_import_never_overwrites`,
   `an_import_refuses_a_factory_name`.
9. **A name the face cannot draw.** Task 3 — `a_stem_that_is_not_ascii_is_folded`.
10. **The card at 0.65× with a variable-length group.** Task 7 — `the_card_fits_the_smallest_window_with_your_patches`.
11. **A v21 document turning into something else.** Task 5 — `a_v21_document_opens_as_it_was`.

---

### Task 1: The map's arithmetic, and a patch name that is owned

**Files:**
- Modify: `rust/crates/acid-core/src/sampler.rs`
- Test: `rust/crates/acid-core/src/sampler.rs`'s `mod tests`, `rust/crates/acid-core/tests/sampler.rs`

**Interfaces:**
- Consumes: `Zone` as it is; `midi_to_hz`/`hz_to_midi` as the crate already has them.
- Produces: `Patch.name: String`; `sampler::lay_out(roots_hz: &[f32]) -> Vec<(u8, u8)>` — the key ranges, sorted by
  root, boundaries at the geometric mean of neighbours, first zone at 0, last at 127.

**Steps:**

- [ ] **Step 1: Write the failing tests** — in `acid-core/tests/sampler.rs`:

```rust
#[test]
fn every_root_set_covers_the_keyboard() {
    // For several root sets — one root, two, eight, two at the same pitch, a root at 32 Hz and one at 4 kHz —
    // the ranges are contiguous from 0 to 127 with no gap and no overlap.
}

#[test]
fn every_root_falls_inside_its_own_zone() {
    // The clause `every_patch_covers_the_keyboard_without_a_gap` already asserts for the factory sixteen.
}

#[test]
fn the_boundary_is_the_midpoint_in_pitch() {
    // 32.23 Hz and 260.74 Hz split at 92 Hz, not at the 146 Hz an arithmetic midpoint gives:
    // assert the split's frequency against the geometric mean, in cents.
}
```

- [ ] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-core --test sampler`
  Expected: FAIL, `no function named lay_out`.

- [ ] **Step 3: Implement.** `lay_out` sorts by root, converts to MIDI notes at the boundaries, and returns the ranges.
  `Patch.name` becomes `String`; the two constructions in `acid-app` (`compile`, `silent`) take `.to_string()` in this
  same commit so the workspace builds.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-core && cargo test --workspace`.

- [ ] **Step 5: Gates and commit** — message `feat(core): a patch name that is owned, and a map laid out from its roots`.

---

### Task 2: Two measurements — the fundamental, and a tail that is still sounding

**Files:**
- Create: `rust/crates/acid-app/src/pitch.rs`
- Modify: `rust/crates/acid-app/src/lib.rs`
- Test: `rust/crates/acid-app/tests/pitch.rs`

**Interfaces:**
- Consumes: `Arc<[f32]>` at the engine's rate; `sampler_patches::POOL` and its `root_hz` (for the corpus test only).
- Produces: `pitch::note(samples: &[f32], rate: f32) -> Option<f32>` (the fundamental in hertz, `None` when there is no
  honest answer); `pitch::tail_is_sounding(samples: &[f32], rate: f32) -> bool`; `pitch::loop_seam(samples: &[f32], rate:
  f32) -> Option<Vec<f32>>` (the file cut at a rising zero crossing with the last 10 ms blended into what precedes it, or
  `None` when the file is too short to hold a loop).

**Steps:**

- [ ] **Step 1: Write the failing tests** — `tests/pitch.rs`:

```rust
#[test]
fn the_detector_answers_the_octave_of_a_sine() {
    // Sines at 55, 110, 440, 1760 and 4186 Hz: the answer is within 1% of the frequency, with the octave right.
    // This half is unambiguous, which is why it is separate from the corpus test below.
}

#[test]
fn the_detector_agrees_with_every_pool_recording() {
    // Every POOL entry, decoded: the detector's answer is the same *pitch class* as the table's, within 50 cents
    // after folding octaves. Not the same note: the table's own check cannot settle an octave either
    // (refresh.py's single-lag autocorrelation passes 2x and 0.5x alike), so a test demanding exact notes
    // would assert something the corpus cannot know.
}

#[test]
fn a_looped_import_is_a_wave_at_its_seam() {
    // A sustained sine's seam, measured the way tests/sampler_patches.rs measures the pool's: against the file's
    // own RMS sample step, so a cut through the slope fails and a cut at a crossing passes.
}

#[test]
fn a_decayed_tail_is_not_looped() {
    // A pluck that decays to silence answers `tail_is_sounding` false, and one that is still loud answers true.
}
```

- [ ] **Step 2: Run and watch them fail** — `cargo test -p acid-app --test pitch`.

- [ ] **Step 3: Implement.** One estimator, documented; `tail_is_sounding` compared against peak; `loop_seam` reusing
  `rising`'s idea from `refresh.py`. No allocation in `note` beyond a bounded working buffer of its own, and none of it
  reachable from the audio thread.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test pitch`. Expect the corpus test to need tuning;
  if the detector disagrees with a recording's pitch class, that is a finding to record in `## Progress`, not a
  threshold to loosen.

- [ ] **Step 5: Gates and commit** — `feat(sampler): a measured root, a sounding tail, and a loop that is a wave`.

---

### Task 3: The patch library on disk

**Files:**
- Create: `rust/crates/acid-app/src/patch_library.rs`
- Modify: `rust/crates/acid-app/src/lib.rs`, `rust/crates/acid-app/src/persist.rs` (`patch_dir`, beside `kit_dir`)
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Consumes: `pitch::{note, tail_is_sounding, loop_seam}`, `wav::{decode, encode}`, `sampler::Tone`.
- Produces: `SavedPatch { name: String, zones: Vec<SavedPatchZone>, launch: Tone }`,
  `SavedPatchZone { source: String, root_hz: f32, level: f32, looped: bool }`;
  `import_sample(from: &Path, dir: &Path, name_hint: &str, rate: f32, launch: Tone) -> Result<ImportedPatch, ImportError>`;
  `load_patch(dir, name, rate) -> Result<LoadedPatch, ImportError>`;
  `save_patch(patch, dir) -> Result<PathBuf, ImportError>`; `list_patches(dir) -> Vec<String>`;
  `delete_patch(dir, name) -> Result<(), ImportError>`; `free_patch_name(dir, wanted) -> String`;
  `pub enum ImportError { Missing, Unreadable, Undecodable, NotAName, NoDocument, UnreadableDocument, BadName, Write }`
  with a `Display` in the kit browser's voice.

**Steps:**

- [ ] **Step 1: Write the failing tests** — each against a `tempdir`:

```rust
#[test]
fn an_import_writes_a_document_and_its_wav() { /* a 2 s 220 Hz sine lands as ROOTED A3, one zone, file on disk */ }

#[test]
fn a_second_import_appends_and_re_lays_the_map() {
    // Import at 220 Hz then at 880 Hz: two zones, the split at 440 Hz, both roots inside their own ranges.
}

#[test]
fn an_import_never_overwrites() { /* importing the same stem twice lands MY PIANO and MY PIANO 2 */ }

#[test]
fn an_import_refuses_a_factory_name() { /* a WAV called "sampler init.wav" is refused with BadName */ }

#[test]
fn a_stem_that_is_not_ascii_is_folded() { /* "Café Piano.wav" becomes CAFE PIANO, folder and display alike */ }

#[test]
fn a_missing_zone_file_still_loads_the_patch() {
    // Delete one WAV: the patch loads, that zone is silent, and the problem names the file — the kit browser's rule.
}

#[test]
fn a_patch_round_trips_through_its_document() { /* name, roots, levels, loops and launch all back */ }

#[test]
fn a_document_nobody_can_read_is_refused_not_guessed() { /* garbage json is UnreadableDocument */ }
```

- [ ] **Step 2: Run and watch them fail** — `cargo test -p acid-app --test patch_library`.

- [ ] **Step 3: Implement**, modelled line for line on `persist`'s kit half: a folder per patch, `patch.json`, a
  `document_name`-shaped check on every `source`, clamping on load, provenance not needed yet.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library`.

- [ ] **Step 5: Gates and commit** — `feat(sampler): a patch library on disk, beside the kits`.

---

### Task 4: A sample that is a file, and one lookup for a name

**Files:**
- Modify: `rust/crates/acid-app/src/sampler_patches.rs` (`SampleSource`, `compile`, `named`, `ships`), `rust/crates/
  acid-app/src/state.rs` if a problem channel lands there
- Test: `rust/crates/acid-app/tests/sampler_patches.rs`, `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: Task 3's library.
- Produces: `SampleSource::File(String)`; `compile(spec: &PatchSpec, rate: f32) -> Arc<Patch>` unchanged in signature
  for factory patches, and a new `compile_file(...) -> (Arc<Patch>, Vec<ImportError>)`;
  `named(name: &str, rate: f32, dir: &Path, out_problems: &mut Vec<ImportError>) -> Option<Arc<Patch>>`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_user_patch_compiles_from_its_folder() { /* a two-zone library patch plays both files */ }

#[test]
fn a_factory_name_still_wins_over_a_library_folder() { /* a folder called SAMPLER INIT is never the one picked */ }

#[test]
fn a_zone_whose_file_is_gone_reports_the_file() { /* the patch compiles, that zone is silent, the problem names it */ }
```

- [ ] **Step 2: Run and watch them fail** — expected: `SampleSource` has no `File`.

- [ ] **Step 3: Implement.** The variant, the exhaustive matches the compiler names, `named` consulting code then disk,
  `errors` accumulating rather than failing the compile.

- [ ] **Step 4: Run and make green** — `cargo test --workspace`.

- [ ] **Step 5: Gates and commit** — `feat(sampler): a zone whose sample is a file, and one lookup for a name`.

---

### Task 5: The file at 22

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION`, `SavedSampler`, delete `SavedZone`, `fill_if_silent`'s
  caller contract), `rust/crates/acid-app/src/sampler_patches.rs` (`fill_if_silent`)
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/rack_recall.rs`

**Interfaces:**
- Produces: `SAVE_VERSION = 22`; `SavedSampler { patch: Option<String>, zone: u8, lfos: [SavedLfo; LFOS] }`;
  `sampler_patches::silent(name: &str) -> Arc<Patch>` (a patch with no zones that **carries its name**);
  `fill_if_silent(state, rate, dir) -> bool`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_v21_document_opens_as_it_was() { /* the v21 bytes of a sampler device, with `zones` still in the json, read back */ }

#[test]
fn a_missing_patch_keeps_its_name_and_plays_nothing() { /* a device naming FOO with no folder: no substitute sound */ }

#[test]
fn a_missing_patch_settles_instead_of_republishing() {
    // Call `fill_if_silent` twice at one rate: the second answers false. A silent patch with an empty name
    // republishes every frame — this is the test that fails if `silent` loses its name.
}
```

- [ ] **Step 2: Run and watch them fail.**

- [ ] **Step 3: Implement** — the bump, the field's removal, `silent(name)`, and the rule: a factory name resolves as
  today, a library name resolves from disk, a name with no folder is a silent patch carrying it.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test persist --test rack_recall`.

- [ ] **Step 5: Gates and commit** — `feat(persist): SAVE_VERSION 22 — a patch is a name, and a missing one is silence`.

---

### Task 6: `main` — the dialog, the requests, the notices

**Files:**
- Modify: `rust/crates/acid-app/src/main.rs`, `rust/crates/acid-app/src/device.rs` (`Request`), `rust/crates/acid-app/
  src/state.rs` (`want_patch` clearing)
- Test: `rust/crates/acid-app/tests/mixer.rs`, `rust/crates/acid-app/tests/no_alloc.rs`

**Interfaces:**
- Produces: `device::Request::{NewPatchFromWav, AddZoneToPatch, DeletePatch(String)}`; the dialog arms; the silence
  window in `no_alloc`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
// tests/mixer.rs
#[test]
fn a_user_patch_is_audible_the_block_it_is_picked() { /* published through the same order a factory pick uses */ }

#[test]
fn a_rate_change_re_reads_a_patch_at_the_new_rate() { /* twice the samples, the same pitch */ }

// tests/no_alloc.rs — a window inside `the_audio_path_never_allocates`
#[test]
fn a_silent_zone_allocates_nothing() {
    // A patch with one zone whose `Arc` is empty and one that plays: 1,000 blocks, zero allocations.
    // This is the only genuinely new audio-path state; a file-backed zone is an Arc<[f32]> like any other.
}
```

- [ ] **Step 2: Run and watch them fail.**

- [ ] **Step 3: Implement** the dialog, the arms, the notices, delete clearing `want_patch` on every device that named
  it, and the missing count reaching the panel state.

- [ ] **Step 4: Run and make green** — `cargo test --workspace`.

- [ ] **Step 5: Gates and commit** — `feat(panel): importing a wav, adding a zone, deleting a patch`.

---

### Task 7: The card

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`, `rust/crates/acid-app/src/ui/tips.rs`,
  `rust/crates/acid-app/src/ui/mod.rs`
- Test: `rust/crates/acid-app/tests/sampler_live.rs`

**Interfaces:**
- Produces: the `YOURS` group, `NEW PATCH FROM A WAV`, the conditional `ADD A ZONE`, the two-click delete, and the
  heading's `(N MISSING)`; `tips::Control` entries for each, with named `egui::Id`s.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_card_lists_your_patches_above_the_factory_ones() { /* two library patches, sixteen factory rows, groups in order */ }

#[test]
fn the_new_patch_row_asks_for_a_dialog() { /* a click sets the request; no dialog opens in a test */ }

#[test]
fn the_add_zone_row_appears_only_for_a_user_patch() {
    // A factory patch has no ADD A ZONE row; a user patch does. Asserted through drawn text, not geometry alone.
}

#[test]
fn deleting_a_patch_takes_two_clicks() { /* the first arms, the second requests the delete, a third would re-arm */ }

#[test]
fn the_card_fits_the_smallest_window_with_your_patches() {
    // 0.65x, eight user patches: every row and CLOSE inside the panel, none overlapping.
}
```

- [ ] **Step 2: Run and watch them fail.**

- [ ] **Step 3: Implement**, with every id built from a catalogue index rather than a literal, and no font glyph.

- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test modal_live`.

- [ ] **Step 5: Gates and commit** — `feat(panel): the patch card's own half — a new patch, a zone, a delete`.

---

### Task 8: The book

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/img/README.md`,
  `docs/guide/check.sh`, `EAR_TESTING.md`, `docs/guide/src/img/sampler-card.png` (retaken)
- Create: nothing — page 26 is the page this belongs on.

**Steps:**

- [ ] **Step 1: The prose.** Page 26 gains "Your own samples": where the files live, importing, what a root is and why
  it is measured, the layout rule in a sentence a player can follow, why some files loop and some play out, and delete.
  `20-reference.md` gains the two import rows and the delete gesture.
- [ ] **Step 2: The pins** — every claim worth holding goes into `check.sh`'s list, including the missing-folder rule
  ("keeps the silence") and the words the notices print. Run `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: The picture** — retake `sampler-card.png` through the `AGENTS.md` procedure (a display checked for
  2000×1400, the window at 1960×1340, a fresh `TAKKA_ACID_DATA_DIR`, rects from a throwaway `print_rects` example, the
  pointer parked), with its `img/README.md` row updated.
- [ ] **Step 4: `EAR_TESTING.md`** — the octave on real material, a pad that must sustain, a loop's seam.
- [ ] **Step 5: Gates and commit** — `docs(guide): your own samples, and what happens when one goes`.

---

### Task 9: The review

- [ ] Dispatch a fresh read-only reviewer over the whole branch diff against `main`, given this plan's Files/Interfaces
  blocks and `## Review Focus` — not the session's reasoning. It reports; it does not edit. Fix what it finds with
  RED→GREEN tests, record each finding and ruling in `## Progress`, then open the PR. There is no self-review fallback.

---

## Non-goals

- **No zone editor**: nothing sets a low key, a high key, a root or a level.
- **No sample editing**: no trim, normalise, reverse, or movable loop points.
- **No rename**, no per-zone sends, no velocity layers, no slicing.
- **No shared sample folder**: a file belongs to the patch whose folder holds it.
- **No change to the drum machine, the 303, or the mixer.**

## Progress

- **Task 1 — the map and an owned name. Done.** `Patch.name` is `String`; `sampler::lay_out(&[f32])` answers one key
  range per root, in the order given, with boundaries at the midpoint **in pitch** computed from the frequencies (not
  from the notes they round to) and floored so the cut sits within half a semitone of it. Tests in
  `acid-core/tests/sampler.rs`: the map covers 0..=127 with no gap for five root sets, every root falls inside its own
  zone, the boundary is the geometric mean and not the arithmetic one, and two zones on one note share a range.
  Rulings: the boundary **floors** (rounding put the split 66 cents sharp); the midpoint is taken from the frequencies
  (rounding the roots first threw the measurement away); output is in input order, not sorted, so a caller zips.
- **Task 2 — a measured root and a sounding tail. Done.** `acid-app/src/pitch.rs`: `root_of` and `tail_is_sounding`.
  **No new detector was written** — `acid_core::analysis::dominant_hz` already answers a fundamental with a sub-octave
  guard, so `pitch::note` was not built and `root_of` is the adapter that reads the loudest window *past the attack*.
  Rulings that changed `acid-core`: `dominant_hz`'s search range widened `40..=2000` → `25..=5000 Hz`, because the pool
  found both ends — its lowest recording is a 32.23 Hz FM bass and, near 2 kHz, the sub-octave guard answered an octave
  low at 1760 Hz. `tests/pitch.rs` proves the octave on sines and the **pitch class on all 29 pool recordings** (a
  single-lag check cannot settle an octave; `EAR_TESTING.md` carries it, Task 8). Known limit, documented in `root_of`:
  above ~3 kHz the guard reports an octave low.
- **Task 3 — the patch library on disk. Done.** `acid-app/src/patch_library.rs`: `SavedPatch`/`SavedPatchZone`,
  `import_sample`, `add_zone`, `load_patch`, `delete_patch`, `list_patches`, `free_patch_name`, `name_from_stem`, and
  `ImportError` on `KitError`'s eight-variant pattern. A zone stores its root as `root_hz: f32` and **no key range**;
  the ranges are `lay_out`'s on every load, which `a_hand_edited_document_cannot_leave_a_gap` pins. The file's shaping
  is `refresh.py`'s `pool_shape` ported call for call (attack trim, tail fade, the loop seam blend, peak 0.89).
  `Tone` gained serde derives; `persist` gained `PATCHES_DIR`/`patches_dir()`. Ten tests, all on a `tempdir`. Rulings:
  `problems` names the file (`Vec<(String, ImportError)>`); `load_all` and a duplicate `patches_dir` were deleted as dead
  pub names; a file is capped at 10 s; a WAV's name goes through `persist::document_name`.
- **A trap re-confirmed, at cost:** the language server reported `patch_library.rs` "not found", then a blocker in
  `lib.rs`, both on files this round had just written; `cargo check -p acid-app --all-targets` finished clean at each
  point and the full gate is green. `cargo` is the authority (`AGENTS.md`).
- **Task 4 — one lookup. Done.** `patch_library::resolve(name, rate, dir, &mut problems)` answers for a factory name and a
  user folder alike, code asked first. **`SampleSource::File` was deliberately not built** (see the task's ruling): the
  seam's real content is that samples are resolved off the audio path, and the unresolved side is two tables, not one
  enum — a `File` variant would have had a single caller and no reader. Four tests: a factory name beating a folder that
  wears its name, a user patch resolving, a patch with a missing file resolving *and* reporting, and a name with nothing
  behind it resolving to nothing.
- **Task 5 — the file at 22. Done.** `SAVE_VERSION = 22`; `SavedSampler::zones` and `SavedZone` deleted;
  `fill_if_silent(state, rate, dir, &mut problems)` resolves through `resolve` and publishes **silence carrying the name**
  when a name has nothing behind it — never `SAMPLER INIT` as a stand-in, and it settles instead of republishing every
  frame. `main` puts the first problem on the status line, so nothing is swallowed. Tests: `a_v21_document_opens_as_it_was`
  (a v21 file that still writes `"zones": []` opens with its patch, `ZONE` and LFOs), the pin renamed to
  `the_save_version_is_pinned_at_twenty_two` with its document sentence moved to 22. **Resume at Task 6**: `main`'s dialog
  and `device::Request` variants, `delete_patch` clearing `want_patch`, and the two Task 6 tests (`a_user_patch_is_audible_the_block_it_is_picked`,
  `a_silent_zone_allocates_nothing`). Task 6's notice for a refused import is partly in place already (the fill path's
  problems reach the status line).
- **Task 6 — `main`: the dialog, the requests, the notices. Done.** `device::Request` gains `NewPatchFromWav`,
  `AddZoneToPatch` and `DeletePatch(String)`; `import_a_wav` owns the `rfd` dialog and calls `patch_library`, and a file
  that lands becomes what the machine plays (the name goes into `want_patch` and `fill_if_silent` resolves it).
  `delete_a_patch` removes the folder and clears the name on every device that held it, so each lands on the first patch.
  The notice prints the design's words through `pitch::note_name`: `IMPORTED PIANO - 1 ZONES, ROOTED A3, LOOPED`.
  **A live defect the plan's Review Focus predicted and this task fixed:** the rate-change arm resolved through the factory
  table only, so a player's patch kept files decoded at the old rate and played at the wrong pitch — it now goes through
  `patch_library::resolve`, guarded by `a_rate_change_re_reads_a_patch_at_the_new_rate`. Rulings: an import's launch is
  `Tone::LAUNCH` (the hand's six positions are not reachable from `main`; that is the later "save my tone as a patch"
  round); `main` refuses `ADD A ZONE` on a factory name as well as the face hiding the row. Tests added:
  `a_user_patch_is_audible_the_block_it_is_picked` (mixer) and `a_silent_zone_allocates_nothing` (no_alloc).
- **Resume at Task 7 — the card.** The data it needs is all in place: `patch_library::list_patches(dir)` gives the
  player's names, `SavedPatch`'s zones give a count without decoding (`load_patch` decodes — read the document instead if
  the card gets slow), `sampler_patches::ships(name)` says whether a name is code, and `main` already refuses the two
  mistakes a request can carry. **The geometry is the open work**, exactly as `## What is left to the builder` says: the
  card is one column of rows centred on the panel, `card_rows` sizes it from `PATCHES.len()`, and a `YOURS` group whose
  length is the player's means the list has to scroll or the card has to grow — pick one and say why in the ledger. Task 8
  then owns page 26, `check.sh`'s pins, the retaken `sampler-card.png` and `EAR_TESTING.md`'s three sampler items (the
  octave above ~3 kHz, a pad that must sustain, a loop's seam). Task 9 is the branch review, and it cannot be skipped.
- **Task 7 — the card. Done.** `sampler_panel::patch_card` returns a `CardAnswer` (`Play`/`NewFromWav`/`AddZone`/
  `Delete`) instead of one name, and the list it shows is `state.sampler_patches` (your own) + `NEW PATCH FROM A WAV` +
  `ADD A ZONE` when the playing patch is yours + the sixteen. **The geometry decision the design left open, made: the
  card takes the panel's height (`min(panel − margins, MAX_HEIGHT)`) and shows a window of rows that the wheel scrolls**,
  because a list whose length is the player's cannot size a card. `DELETE` is one key for the playing patch — drawn only
  when it is yours — with `CLEAR`'s two-click rule, rather than a key per row: a second column across a scrolling list
  does not fit at 0.65×. The card reads no disk; `main` fills `sampler_patches` when it opens and after an import or a
  delete (`sampler_refresh`, `kits.names`' pattern). Five tests: `YOURS` above the sixteen (checked behaviourally — row 0
  asks for `MY PIANO`), the import door asking for `NewPatchFromWav`, `ADD A ZONE` present for a user patch and absent for
  a factory one, `DELETE` arming then answering, and the card with eight patches at 0.65× with every rect inside the panel
  and none overlapping. **Two phase-15 tests were rewritten to the new shape** (window-size floor instead of one-rect-per-
  patch; the clicked row named by what it is) and one test helper's scroll guard replaced `raw_scroll_delta` with
  `smooth_scroll_delta`, which is what egui 0.37 has.
- **Resume at Task 8 — the book.** Nothing else in the engine or the face is outstanding: Tasks 1-7 are committed and the
  whole workspace is green. What is left is page 26's `## Your own samples`, `20-reference.md`'s gestures, `check.sh`'s
  pins for the words the notices print (`IMPORTED … - N ZONES, ROOTED …, LOOPED|ONE SHOT`) and for the missing-folder rule
  ("keeps the silence"), the retaken `sampler-card.png` through `img/README.md`'s procedure, and `EAR_TESTING.md`'s three
  items — the octave above ~3 kHz, a pad that must sustain, and a loop's seam. Then Task 9's branch review, which is not
  optional and must be a subagent that wrote none of this.
- **Task 8 — the book. Done, picture included.** Page 26 gains `## Your own samples` — the import, the
  measured root, the splits halfway in pitch, which files loop, where the patches live, the missing-folder rule, `DELETE`,
  and the two limits a player will hit (a 10 s cut, and the octave above ~3 kHz). It also quotes the notices verbatim:
  `IMPORTED PIANO - 1 ZONES, ROOTED A3, LOOPED`, `ADDED TO PIANO - 2 ZONES, ROOTED C4, ONE SHOT`, and
  `could not import: … is not a WAV file this build can read`. `20-reference.md` gains four gesture rows and the card's
  new shape in the sampler's face paragraph. `check.sh` gains ten pins and one `gone` guard for the sentence that counted
  the card's rows from the factory table. `EAR_TESTING.md` gains a `## Your own samples` section with three items: the
  octave the suite cannot see, a pad that must sustain against a pluck that must die, and the split falling halfway in
  pitch. `./docs/guide/check.sh` → `guide: ok`.
- **The picture was the open item, and it was recorded rather than pretended; it is now retaken.** `img/sampler-card.png` was
  left **stale** at the end of that session: the card
  gained the `YOURS` group, the two import rows and `DELETE`, and it is the panel's height with a scrolled window instead
  of sixteen fixed rows. Its `img/README.md` row now says STALE, why, and the exact state to photograph. It was not retaken
  because the session ran out of room: the shot needs a `SAMPLER` device on the panel, which means driving the strip's `+`
  and the picker's row, and the throwaway `examples/print_rects.rs` that would give those coordinates was written, run for
  the heading (`132,666`, scale 1), and deleted again. **It has since been retaken** — see the picture bullet below.
- **Both defects the player found by playing it are fixed, each with a test that failed first.** What they were:
  1. **The looped cut ignored where the sound starts.** `shape`'s looped branch began at `rising(samples, ATTACK * rate)` — a
     fixed 0.12 s — while the one-shot branch asked `attack_end`. `sound_start` now answers the first 10 ms block within
     `ROOM` (a twentieth, -26 dB) of the file's loudest block, and the loop begins `ATTACK` after that, so a take that starts on
     its first sample answers 0 and nothing that already worked moved.
  2. **A chord was rooted on a partial.** `partial_root` holds `dominant_hz`'s answer to the file's own spectrum: the lowest
     local maximum on the semitone grid below it (`LOWEST_PARTIAL`, A1 — below that a window's own decay is the loudest thing
     it holds), within `PARTIAL` of the loudest one down there, that the answer is a whole multiple of (`PARTIALS`, a quarter
     tone of slack). Then the lower note is the root.
  Both were found by ear and not by the suite, so each got a test that would have caught it — which is why they were fixed
  before the review rather than after.
- **Final: fixed the looped cut ignoring the room before the sound — `a_loop_is_cut_from_the_sound_and_not_from_the_room_before_it`
  RED→GREEN, suite 100/100.** RED: `the loop begins inside the tone: 2.68s landed of a 0.8s tone, so most of it is the room
  before it`. GREEN: 0.68 s, rms/peak 0.71. Evidence for the threshold: the player's own long recording opens with 1.55 s of
  room tone at -43.6 dB against a choir at -15 dB, which is *above* `attack_end`'s -60 dBFS floor — that is why the looped
  branch needed its own measurement and the one-shot branch did not.
- **Final: fixed a chord rooted on a partial of its bass — `a_chord_is_not_rooted_on_a_partial_of_its_bass` RED→GREEN, suite
  100/100.** RED: `two notes: rooted 24 semitones above the lowest note — 441.91 Hz for a chord on 110 Hz`. GREEN: 109.83 Hz.
  Rulings, with the evidence they were made on (a throwaway probe over the pool's 29 recordings and the player's six stabs):
  - The guard is **not** a bass finder. A "lowest significant partial" root finder, measured over the whole file, corrects the
    worst stab (488 Hz → 81.5 Hz, its real E2) but moves **seven** pool recordings by a fifth or worse — `koto-low` to D3,
    `marimba-hard-high` to D2, `organ-high` to B1 — because a decaying recording's window carries real low-frequency energy
    that is not a note. That is a design change for its own round, not a guard, and it would silently mistune the shipped
    sixteen. Cost if wrong: a chord whose bass is *not* a whole multiple of the loudest note (a choir stab rooted on its
    loudest voice) keeps that answer, and `EAR_TESTING.md`'s note covers it.
  - Measured in the **root_of window**, in the band **below the answer**: with the band capped at the answer, the relative
    level of a quiet bass is the honest one, and this is what makes the player's own offending stab (488 Hz) land on its E2
    without touching a single pool recording. The corpus test — all 29 by pitch class — is the net and it stayed green.
  - `midi_of` was added and `note_name` now reads it, so the frequency-to-note-number inverse lives in one place (rule 1).
- **Also recorded from this session, and out of scope for phase 16:** the player wants a real sampler's trim — start,
  length and loop sections — in a future phase. It is written up in `plans/future/wishlist.md` with what it would cost. The
  one-line reason it is not here: `Zone.looped` is a `bool` that wraps the whole file, so the import bakes its trim into
  the bytes and there are no loop points to move.

- **Final: `sampler-card.png` is retaken, and the page that describes the card shows it.** `Xvfb :86` checked at
  `getdisplaygeometry` `2000 1400`, the window `1960x1340`, a fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-16`, and one patch
  (`GUIDE PAD`, a 2 s 220 Hz loop) imported into `<data>/patches` by a throwaway example before the app started. The picture
  is the state that shows everything new: `GUIDE PAD` playing, so the card carries `NEW PATCH FROM A WAV`, `ADD A ZONE` and
  `DELETE` beside the sixteen in its scrolled window, and the heading cell behind it reads `GUIDE PAD` rather than
  `SAMPLER INIT`. `DELETE` is drawn unarmed, which is the state the face rests in. Clicks: `+` 1898,62, the picker's
  `SAMPLER` 980,712, the heading **135,687** (not the `132,666` the old row recorded — that point was the panel's, not the
  cell's; the cell is `sampler_panel::heading_cell` at design 67,343, doubled), `GUIDE PAD` 979,246, the heading again; pointer
  parked at 20,1340, `import -window` uncropped, 1960x1340. `img/README.md`'s row is updated and page 26 now shows the picture
  in `## Your own samples` — it had been listed in the table but referenced by no page, which is its own kind of staleness.
- **The book's other stale sentence, fixed with it:** `## The patch box` still said the card opens "a row for each of the
  sixteen", which the card has not done since Task 7. It now says your own first, under `NEW PATCH FROM A WAV`, then the
  sixteen, and `check.sh` pins that phrase so a rewrite cannot quietly drop the group again.

- **Task 9 — the branch review. Done; verdict "not ready", and the findings are fixed.** A fresh read-only `reviewer` subagent
  (it wrote none of this) was given `AGENTS.md`, the design `01`, this plan's Files/Interfaces blocks and `## Review Focus`, and
  the diff `git merge-base main HEAD..HEAD`. Fifteen findings, two blockers:
  1. **blocker — a saved session dropped the player's patch name.** `sanitize_sampler` cleared any name `ships()` did not know,
     and `sanitize` runs on the **save** path too: the first autosave emptied a user patch out of the song, and the design's
     "a folder that has gone keeps its name" rule could not happen from a file at all. It now repairs only a name whose zone
     count the build holds (a factory name, or an absent one) and leaves every other name exactly as written — `01`'s
     Constraint in the code. The phase-15 test that had frozen the wrong rule is now
     `a_missing_patch_keeps_its_name_and_plays_nothing`.
  2. **blocker — `delete_patch` joined an unvalidated name**, so a document saying `..` made `DELETE` remove `<data>`. One
     `patch_folder(dir, name)` now goes through `persist::document_name`, and load, add and delete all use it —
     `a_name_that_is_not_a_name_cannot_reach_the_disk`.
  3. A user patch's six launch positions **never landed** and `adopt_patch` had no caller: the pick resolves through the one
     lookup and adopts it; `fill_if_silent` keeps `set_patch` so a load cannot undo a hand's work. Untested deliberately:
     the arm lives in `main`, which no test drives — the seam it calls (`resolve`, `adopt_patch`, `seed_tone`) is what is
     tested, and `main`'s arms have never been unit-tested in this project. Cost if wrong: a pick before the rate is known
     still moves only a factory patch's knobs, which is what it did before.
  4. Three promised tests were missing — the looped import's seam, and both missing-patch rules.
  5. The card's `(N MISSING)` never landed (page 26 and `img/README.md` described it, the code did not draw it). The heading
     counts the zones whose published sample is empty; the cell is a ninth of the band, so `text::fit` cuts the word to
     `MY PIANO (1 M…`, which is the ellipsis's one job.
  6. `ZONE` was a dead readout on every user patch and its saved position clamped to 0 — both asked the factory table instead of
     the published patch's own zone count.
  7. `free_patch_name` was a second implementation of `persist::free_name`, spelling the suffix `PIANO 2` where every other name
     is `PIANO (2)`; the rate-change test guarded the decoder rather than the arm (the arm is `republish_samplers` now, and a
     test drives it with a real rack); the PATCH tooltip described the old card; the frequency→note inverse lived in three places
     (now `acid_core::pitch::hz_to_midi`); a refused import printed a sentence with no subject (`could not import: is not a WAV…`
     — it names the file now, and page 26 quotes that shape); a refused import left a phantom patch row; a readable WAV too short
     to hold a loop was called "not a WAV file"; `attack_end` hard-coded 48 kHz; `ImportedPatch.problems` was always empty; two
     comments and one guide sentence were lies. Every one is fixed, and each got a test where a test was the proof.
- **The review's sharpest finding was a missing test, not a bug:** `a_missing_patch_settles_instead_of_republishing` and
  `a_missing_patch_keeps_its_name_and_plays_nothing` were the two tests Task 5 promised and did not write, and the first of them is
  exactly what would have caught the save-path blocker. A "done" that skipped its own Review Focus entries is how it got through
  eight green tasks.
- **One new test is a pin, not a fix, and says so:** `every_pool_recording_keeps_the_root_it_was_measured_at` records all 29
  measured roots unfolded, because the corpus test's pitch-class tolerance cannot see a fifth out and the partial guard is exactly
  that class of change. It is a value table: the corpus's own answers, not a position.
- **Final gates, after everything above:** `cargo test --workspace` **100 suites green**, `cargo clippy --workspace --all-targets
  -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` → `guide: ok`. The branch is ready to open its PR.

- **Final: fixed `ADD A ZONE` doing nothing audible — `a_zone_added_to_the_playing_patch_reaches_the_machine` RED→GREEN,
  suite 100/100.** The player reported it from the face, and the Review Focus did not cover it: `add_zone` wrote the zone to
  the folder and compiled a two-zone patch, but `main` published nothing — it set `want_patch` and left the publish to
  `fill_if_silent`, which settles on the patch's **name**, and a zone added to the patch that is playing does not change the
  name. So the notice said `ADDED TO PIANO - 2 ZONES, ROOTED A4, ONE SHOT` and the machine went on playing one zone until a
  restart or a device change. Measured through the seam first (a throwaway test, deleted): `published=false, zones on the
  machine=1` after an import that produced two. `sampler_patches::land_import` publishes the compiled patch from the frame the
  import returns and keeps the name in the wait (a rate change re-reads through it); `import_a_wav` calls it for both doors.
  Ruling: an import **publishes**, it does not wait — a wait is right for a document's name (the rate is not known yet) and
  wrong for a file that has just been compiled. Cost if wrong: `NEW PATCH FROM A WAV` also publishes immediately instead of a
  frame later, which is the same patch either way.
- **The new test's RED is a missing seam, not a wrong number**, and the ledger says so: the exploration above proved the
  behaviour first (`published=false`, one zone), then the test was written against `land_import` and failed with
  `no function named land_import` — the same RED shape plan Task 1 accepted for `lay_out`.
- **Gates after this fix:** 100 suites, clippy `-D warnings`, `cargo fmt --check`, `guide: ok`.
