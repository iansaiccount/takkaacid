# Compressed Imports — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use `- [ ]` checkboxes.

**Goal:** an MP3 or a FLAC chosen at the patch card imports like a WAV does — rooted at its measured fundamental, shaped,
written as a WAV into the patch's folder — through **one** decode entry that both the import and the load use, and the book
says which formats the door takes.

**Architecture:** `wav` keeps its decoder and makes the fold-and-resample callable, which is the only shared half. A new
`decoder` module sniffs the container and answers one `Arc<[f32]>` at the engine's rate; `patch_library::land_one` and
`build_zones` both go through it. Nothing downstream of the import moves: the file on disk is still a WAV, so no playback
path, no zone type and no save-file field is touched.

**Tech Stack:** Rust 2024, `acid-core` (no new dependency), `acid-app` (`eframe`/`egui` 0.37, `cpal`, `midir`, `serde`,
`rfd`, and **`symphonia` 0.6** with `mp3`, `flac`, `id3v2`), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 17/01-compressed-imports.md` — read it first. Its approaches A–D are decided; `## Constraints` is
binding, and its `## The face's row` carries the player's word: **`NEW PATCH FROM A SAMPLE`**.

**Base:** `main` at `de30b34` ("plans(phase 16): ADD A ZONE, what it did, and why the fix is where it is"), phase 16 merged.
Cut `phase-17-compressed-imports` from it.

## Global Constraints

- **Nothing that already ships may move.** The drum machine's kits, the sampler's 29 measured pool roots, the 303, the mixer
  and the default console's bytes are untouched. `tests/kits.rs`, `tests/voice_*.rs`, `tests/persist.rs`,
  `the_console_still_writes_these_bytes` and `tests/fixtures/console_default.bin` pass **unmodified**.
- **`SAVE_VERSION` stays 22.** No saved field moves; the session file never sees a sample.
- **`wav::decode` keeps its behaviour**: the same signature, and `TooLong` still refuses a kit's oversized file. The patch
  path's cut is a *different* entry, not a change to this one.
- **One entry for a sample file.** `decoder::decode_any` is called from `land_one` and `build_zones` and nowhere else; a
  second path would make a hand-placed file read as broken.
- **One resampler and one cap.** `wav::to_engine_rate` is the only fold-and-resample; `wav::MAX_SAMPLES` is the only cap.
- **The words a player reads come from a catalogue.** `Container` is an enum with `ALL`, a derived `index()` and its labels,
  and both the dialog's filter and `ImportError::Undecodable`'s sentence are **generated from it**. No second hand-kept list.
- **The kit's "not a WAV" sentence stays.** `persist::KitError::Undecodable` keeps `WavError`'s words; only the patch path's
  sentence broadens, and `check.sh`'s single pin becomes two.
- **No `_` arm, no `==` on a catalogue.**
- **Fixtures are committed, small, and reproducible from a recorded command.** No test runs `ffmpeg`.
- **Dialogs in `main`, bytes in `decoder`.** `decoder` takes bytes, never a path, so every import step is testable against a
  `tempdir` with no display.
- **Panel behaviour is tested through `draw_panel`** in `tests/*_live.rs`, with `tests/common/mod.rs`'s harness.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes this phase implies, each with the test that owns it, in the task below.

1. **A file that lands fine and breaks on the next launch** — the load path left on the old decoder. Task 1 and Task 3 —
   `a_compressed_file_dropped_into_a_folder_loads`.
2. **A WAV's samples changed by a refactor.** Task 1 — `the_wav_arm_is_the_decoder_that_already_shipped` (sample for
   sample, not "close enough").
3. **An MP3 with a tag read as broken**, which is most MP3s a player owns. Task 2 — `an_mp3_with_an_id3v2_tag_decodes`.
4. **A song refused because it is longer than 21.8 seconds**, contradicting page 26's "cut at ten". Task 1 and Task 3 —
   `a_file_longer_than_the_cap_is_cut_not_refused`, `a_long_song_lands_as_ten_seconds`.
5. **A second resampler, and therefore a second pitch.** Task 1 — one function, and `every_container_lands_at_the_same_pitch`
   runs all three fixtures through the same tone check.
6. **Two sentences where the player needs one**, or a kit told it can take an MP3. Task 4 — the sentence is generated from
   `Container::ALL` and pinned to the exact words; the kit's test stays green untouched.
7. **A dependency nobody measured.** Task 2 — the cold-build number is a step with a recorded figure, not a guess.
8. **A tag, an artwork or a filename in a patch's name.** Task 3 — `a_stem_with_a_dot_and_a_tag_still_folds_to_a_name`.
9. **A half-copied file that leaves a phantom patch.** Task 3 — `a_half_an_mp3_leaves_no_patch_behind`.
10. **A dialog offering a format the build cannot read**, or not offering one it can. Task 4 —
    `the_dialog_offers_every_container`.

---

### Task 1: The WAV half — a cut you can ask for, and a fold you can call

**Files:**
- Modify: `rust/crates/acid-app/src/wav.rs` (`MAX_SAMPLES` becomes `pub`, `decode` splits into a shared body plus
  `decode_upto`, and `to_engine_rate` is new), `rust/crates/acid-app/src/lib.rs`
- Create: `rust/crates/acid-app/src/decoder.rs`, `rust/crates/acid-app/tests/decoder.rs`

**Interfaces:**
- Consumes: `wav::{decode, Format, fold, resample, output_length}` as they are.
- Produces:
  - `pub const wav::MAX_SAMPLES: usize` (unchanged value, `1 << 20`).
  - `wav::decode_upto(bytes: &[u8], target_rate: f32, limit: usize) -> Result<Arc<[f32]>, WavError>` — returns at most
    `limit` output samples and **never** `TooLong`; `decode` keeps its signature and is the `limit = MAX_SAMPLES` arm that
    still refuses.
  - `wav::to_engine_rate(interleaved: &[f32], channels: usize, from: f32, target: f32, limit: usize) ->
    Result<Arc<[f32]>, WavError>` — the one fold-then-resample, capped in output samples.
  - `decoder::Container { Wav, Mp3, Flac }` with `ALL`, `index()`, `label()` (`"WAV"`, `"MP3"`, `"FLAC"`),
    `extension()` (`"wav"`, …), `list_words()` (`"WAV, MP3 or FLAC"`) and `sniff(bytes) -> Option<Container>`; matched in
    full, no `_` arm.
  - `decoder::DecodeError { Wav(WavError), Unknown, Broken }`, `Display` for the developer only — `ImportError` owns what a
    player reads.
  - `decoder::decode_any(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError>`. **This task implements the WAV arm
    only** and answers `Unknown` for the other two containers it recognises; Task 2 fills them in.

**Steps:**

- [ ] **Step 1: Write the failing tests** — `tests/decoder.rs`:

```rust
#[test]
fn the_wav_arm_is_the_decoder_that_already_shipped() {
    // A synthesised WAV (16- and 24-bit, mono and stereo, 44.1 k and 48 k): `decode_any` and `wav::decode`
    // agree sample for sample. Not "within a tolerance" — this is the refactor's whole safety net.
}

#[test]
fn a_file_longer_than_the_cap_is_cut_not_refused() {
    // A 30-second WAV: `wav::decode` still answers Err(TooLong), and `decode_upto(bytes, 48_000., 48_000)` answers
    // 48_000 samples. One cap, two questions, and neither answer moved.
}

#[test]
fn a_wav_that_is_broken_keeps_its_reason() {
    // A truncated RIFF is `DecodeError::Wav(WavError::Truncated)`, not `Broken` — a player's notice must not lose the
    // difference between a file that is wrong and a format that is not read.
}

#[test]
fn a_file_that_is_no_container_at_all_is_unknown() {
    // A text file: `Unknown`. A PNG: `Unknown`. (Nothing is `Broken` yet — Task 2 owns it.)
}

#[test]
fn the_filter_and_the_sentence_name_every_container() {
    // For every `Container::ALL`: its label and extension appear in `list_words()` and in `extension()`, and the count
    // is `ALL.len()`. The relation, never a position.
}
```

- [ ] **Step 2: Run and watch them fail** — `cd rust && cargo test -p acid-app --test decoder`. Expected: FAIL, no
  `decoder` module.
- [ ] **Step 3: Implement.** Split `wav::decode`'s body so `decode` and `decode_upto` are one implementation with the limit
  as its parameter; move the `output_length` check so `decode` keeps `TooLong` and `decode_upto` truncates instead. Add
  `to_engine_rate` over the existing `Format::fold` and `resample`. Then `decoder` with the catalogue and the WAV arm.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test decoder && cargo test -p acid-app --test wav` (the
  existing WAV suite proves the split changed nothing), then `cargo test --workspace`.
- [ ] **Step 5: Gates and commit** — `feat(wav): a cut you can ask for, a fold you can call, and one entry for a sample file`.

---

### Task 2: `symphonia`, the two arms, and three fixtures

**Files:**
- Modify: `rust/crates/acid-app/Cargo.toml`, `rust/crates/acid-app/src/decoder.rs`, `rust/crates/acid-app/Cargo.lock`
- Create: `rust/crates/acid-app/tests/fixtures/tone.flac`, `tone.mp3`, `tone-tagged.mp3`, `tests/fixtures/README.md`,
  `rust/crates/acid-app/tests/fixtures/broken.mp3`
- Test: `rust/crates/acid-app/tests/decoder.rs`

**Interfaces:**
- Consumes: Task 1's `decode_any`, `Container`, `DecodeError`, `wav::to_engine_rate`.
- Produces: the MP3 and FLAC arms of `decode_any`, and `DecodeError::Broken` for a container whose frames will not decode.

**The fixtures, generated once** (ffmpeg n9.1, lame and flac are installed on this machine; whichever tool wrote each file
goes in the fixtures `README` with its exact command):

```bash
cd rust/crates/acid-app/tests/fixtures
ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a flac tone.flac
ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a libmp3lame -b:a 128k tone.mp3
ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a libmp3lame -b:a 128k \
  -metadata title="Tone" -metadata artist="takka-acid" tone-tagged.mp3
head -c 4096 tone.mp3 > broken.mp3          # a file that starts as an MP3 and stops inside a frame
```

If `libmp3lame` is missing from the build, `lame -b 128 tone.wav tone.mp3` writes the same thing; the `README` records which
was used rather than pretending they are identical.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn an_mp3_decodes_to_the_tone_it_holds() {
    // The fixture's fundamental is 220 Hz within 1 %, its length is 2 s within 50 ms. Lossy, so a tone and not a
    // sample-for-sample comparison with the WAV.
}

#[test]
fn a_flac_decodes_to_the_tone_it_holds() { /* the same assertions, at tighter tolerance: FLAC is lossless */ }

#[test]
fn an_mp3_with_an_id3v2_tag_decodes() {
    // The tagged fixture. RED evidence for the `id3v2` feature, recorded in Progress: with the feature off, this file's
    // first bytes are a tag and the frame search never starts.
}

#[test]
fn every_container_lands_at_the_same_pitch() {
    // tone.wav, tone.mp3 and tone.flac through `decode_any`: `acid_core::pitch::dominant_hz` answers 220 Hz for all
    // three within 1 %. One resampler, one pitch.
}

#[test]
fn a_truncated_mp3_is_broken_not_empty() {
    // broken.mp3: `Broken`, or a short decode that is not silence — either is acceptable, silence is not: a half file
    // must not import as a silent zone.
}

#[test]
fn a_compressed_file_is_never_mistaken_for_a_wav() {
    // `Container::sniff` answers Mp3/Flac for the fixtures and Wav for the WAV, and the arms are not reachable for each
    // other's bytes.
}
```

- [ ] **Step 2: Run and watch them fail** — `cargo test -p acid-app --test decoder`. Expected: `Unknown` for every
  compressed fixture.
- [ ] **Step 3: Add the dependency and implement.** `symphonia = { version = "0.6", default-features = false, features =
  ["mp3", "flac", "id3v2"] }`. Each arm: probe the bytes with `symphonia::default::get_probe()`, take the default track,
  decode frames into a growing interleaved `Vec<f32>` until the frame budget or the end, then `wav::to_engine_rate`. Decode
  errors map to `Broken`, an unrecognised container to `Unknown`. **Record in `## Progress`** the cold-build cost
  (`CARGO_TARGET_DIR=/tmp/symphonia-cold cargo build -p acid-app --bin takka-acid` from an empty dir) and the dependency's
  licence (MPL-2.0) — the design's constraint is that this figure exists, not that it is small.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test decoder`, then `cargo test --workspace`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): mp3 and flac at the door, decoded once and written as a wav`.

---

### Task 3: Both call sites, the cut, and the notice

**Files:**
- Modify: `rust/crates/acid-app/src/patch_library.rs` (`land_one`, `build_zones`, `ImportError`'s `Display`),
  `rust/crates/acid-app/src/main.rs` (the import notice)
- Test: `rust/crates/acid-app/tests/patch_library.rs`

**Interfaces:**
- Consumes: `decoder::decode_any`.
- Produces: `land_one` and `build_zones` decoding through `decode_any`; `ImportError::Undecodable` printing
  `is not a WAV, MP3 or FLAC file this build can read` **generated** from `Container::list_words()`; and a notice that names
  the file it refused, as it does today.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn an_mp3_imports_as_a_wav() {
    // `tone.mp3` through `import_sample`: the folder holds one file, it starts with RIFF, `wav::decode` reads it, and
    // `root_hz` is 220 within 1 %. The door widened; nothing behind it moved.
}

#[test]
fn a_flac_imports_as_a_wav() { /* the same for tone.flac */ }

#[test]
fn a_compressed_file_dropped_into_a_folder_loads() {
    // Copy `tone.mp3` into an existing patch's folder and name it in the document (a player editing by hand): the patch
    // loads with that zone sounding, because `build_zones` goes through the one entry too.
}

#[test]
fn a_long_song_lands_as_ten_seconds() {
    // A 30-second WAV, written by the test: today it is refused with "longer than the sample limit", and page 26 says
    // "cut at ten". After this task it imports, and the patch keeps ten seconds of it.
}

#[test]
fn a_half_an_mp3_leaves_no_patch_behind() {
    // `broken.mp3` with an importable stem: the import fails, the folder is gone, and the library lists nothing.
}

#[test]
fn a_file_that_is_not_audio_names_the_formats_this_build_reads() {
    // A text file: `could not import NOTES.TXT: is not a WAV, MP3 or FLAC file this build can read` — the exact words,
    // which `check.sh` also pins.
}

#[test]
fn an_mp3_s_encoder_delay_is_trimmed() {
    // The written WAV's first 10 ms is not silence: ~50 ms of encoder delay sat at the head and `shape`'s attack trim
    // removed it. Measured against the written file's own peak.
}
```

- [ ] **Step 2: Run and watch them fail.** `a_long_song_lands_as_ten_seconds` fails on `TooLong`, the compressed ones on
  `Undecodable`.
- [ ] **Step 3: Implement.** Swap the two `wav::decode` calls for `decoder::decode_any` and map `DecodeError` to
  `ImportError::Undecodable`. Replace the literal sentence with the catalogue's words.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test patch_library --test mixer`.
- [ ] **Step 5: Gates and commit** — `feat(sampler): mp3 and flac import through both rows, and a long file is cut`.

---

### Task 4: The face's row, the dialog, and the two sentences

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` (the row label), `rust/crates/acid-app/src/main.rs` (the filter,
  built from `Container::ALL`), `docs/guide/check.sh` (the pin splits), `docs/guide/src/26-the-sampler.md`,
  `docs/guide/src/20-reference.md`, `docs/guide/src/img/README.md` and `docs/guide/src/img/sampler-card.png` (retaken)
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `rust/crates/acid-app/tests/decoder.rs`

**Interfaces:**
- Produces: the row's text `NEW PATCH FROM A SAMPLE`; `main`'s `.add_filter(Container::list_words(), &extensions)` where
  `extensions` is `Container::ALL`'s extensions in both cases; `check.sh`'s two pins — the patch sentence and the kit's — and
  `'NEW PATCH FROM A SAMPLE'` where it used to pin the WAV wording.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```rust
// tests/sampler_live.rs
#[test]
fn the_new_patch_row_reads_from_a_sample() {
    // The patch card through `draw_panel`: the painted text contains `NEW PATCH FROM A SAMPLE` and not `FROM A WAV`.
}

// tests/decoder.rs
#[test]
fn the_dialog_offers_every_container() {
    // The extension list `main` builds is `Container::ALL`'s, in both cases: every container's extension appears, and
    // the length is `ALL.len() * 2`. The filter cannot drift from the decoder because it is not written down twice.
}
```

- [ ] **Step 2: Run and watch them fail.**
- [ ] **Step 3: Implement** the label, the filter, and the two sentence pins. Update `26-the-sampler.md:23`'s heading
  sentence and `:163`'s quoted refusal; `20-reference.md:72-73`'s two cells; retake `sampler-card.png` through
  `img/README.md`'s procedure (`AGENTS.md`: check `getdisplaygeometry` says 2000×1400, the window 1960×1340, a fresh
  `TAKKA_ACID_DATA_DIR`, the pointer parked) and update its row.
- [ ] **Step 4: Run and make green** — `cargo test -p acid-app --test sampler_live --test decoder &&
  ./docs/guide/check.sh`.
- [ ] **Step 5: Gates and commit** — `feat(panel): the patch card says a sample, and takes three formats`.

---

### Task 5: The book's prose

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, `CREDITS.md`, `EAR_TESTING.md`

**Steps:**

- [ ] **Step 1: The prose.** `26-the-sampler.md`'s `## Your own samples` gains the formats the door takes, that a
  compressed file becomes a WAV in the patch's folder (so a patch folder's files are all WAVs), and the one limit worth
  saying: a file longer than the cap is cut, and the import keeps ten seconds.
- [ ] **Step 2: The pins** — the format sentence, the row's new text, and the refusal's exact words go into `check.sh`;
  the old `'is not a WAV file this build can read'` pin becomes the kit's sentence only (keep it, with a comment saying which
  path says it). Run `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 3: `CREDITS.md`** gains the decoder's provenance: `symphonia`, MPL-2.0, and which features this build turns
  on — the same claim style the kit recordings get.
- [ ] **Step 4: `EAR_TESTING.md`** — one item: an MP3 of a held pad loops like its WAV, and its attack is not eaten by the
  encoder delay.
- [ ] **Step 5: Gates and commit** — `docs(guide): mp3 and flac at the sampler's door`.

---

### Task 6: The review

- [ ] Dispatch a fresh read-only reviewer over the whole branch diff against `main`, given this plan's Files/Interfaces
  blocks and `## Review Focus` — not the session's reasoning. It reports; it does not edit. Fix what it finds with
  RED→GREEN tests, record each finding and ruling in `## Progress`, then open the PR. There is no self-review fallback
  (`AGENTS.md`).

---

## Non-goals

- **No OGG/Vorbis, M4A/AAC, AIFF, CAF or WMA.** The wishlist keeps the first two.
- **No metadata** reaching a name, a level or a face.
- **No compressed file on disk** after an import, and no decode on the audio path.
- **No `SAVE_VERSION` bump** and no change to a kit's decoder.
- **No bitrate, channel or rate control**, and no re-encode.

## Progress

**Not started.** Start at Task 1; each task ends with the gates green, this ledger current, and a commit.

- **Base:** `main` at `de30b34`. Branch `phase-17-compressed-imports`, not yet cut.
- **Rulings carried in from the design:** the format set is MP3 + FLAC (the player's call); the row is
  `NEW PATCH FROM A SAMPLE` (the player's word, 2026-12-13); the sentence is generated from `Container::ALL` rather than
  written twice; the kit's "not a WAV" sentence stays, so `check.sh`'s pin splits in two instead of being rewritten.
- **The one measurement that must be recorded, not estimated** — Task 2's cold-build cost with `symphonia` in the tree.
  If it is materially worse than a dependency-free build, say so in this ledger with the figure and take it to the player
  before Task 3, because it is the only cost of this round that is not reversible by an edit.
- **Authoring-time check:** `ffmpeg` n9.1, `lame` and `flac` are installed here, so the fixture commands are runnable; the
  fixtures themselves are committed so no test needs them.
