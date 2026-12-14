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

**Done, reviewed and fixed.** Six implementation commits and the plans commits on `phase-17-compressed-imports`, rebased onto
`main` once phase 16 merged as #36. Every gate green at every task, again at the end of the review's fix pass, and again after
the rebase. (No total is written down: a count in a document that grows a commit is a line that goes wrong, which this
section's own review found once already.)

- **Base:** `main` at `5e7ceb5` ("Phase 16 — bring your own samples (#36)"). The round was developed **stacked** on phase
  16's unmerged head (`de30b34`) because phase 17's whole subject — `patch_library::land_one` — did not exist on `main` until
  phase 16 merged; it was rebased onto `main` afterwards, and the replay was clean because the squashed tree and the branch's
  tree were identical (`git diff de30b34 origin/main` was empty). The diff this round is `git diff origin/main..HEAD`.
- **Task 1 — the WAV half.** `wav::MAX_SAMPLES` public; `decode` splits into `decode_with(bytes, rate, None)` and
  `decode_upto(bytes, rate, limit)`; `wav::out_len` replaces `output_length` (refusing vs cutting); `wav::to_engine_rate` is
  the one fold-and-resample; `decoder::{Container, DecodeError, decode_any}` with the WAV arm. Five tests in
  `tests/decoder.rs`, RED first as three compile errors. Rulings: `Broken` deferred to Task 2 (a variant with no constructor
  fails `-D warnings`); the plan's `--test wav` does not exist, the suite is `src/wav.rs`'s inline `mod tests`; the fold is
  fed only the frames the answer needs, and `decode`'s output is unchanged.
- **Task 2 — `symphonia`.** `symphonia` 0.6.1, `default-features = false, features = ["mp3", "flac", "id3v2"]`;
  `decoder::symphonia_any` is both compressed arms and stops decoding when it has enough frames for `MAX_SAMPLES`. Six tests,
  three committed fixtures, `tests/fixtures/README.md` recording each command. **Measured:** cold `cargo build -p acid-app
  --lib` from an empty target is **26.5 s / 2.0 GB with the dependency, 26 s / 1.9 GB without it** — 12 crates, +0.5 s,
  +0.1 GB, so no decision was owed to the player. Licence MPL-2.0, recorded in `README.md`. Two findings worth keeping:
  `copy_to_vec_interleaved` **replaces** its vector (the first version imported each fixture as its own last frame, 0.003 s of
  a 2 s tone, caught by the length assertion), and 0.6's API is not 0.5's (`next_packet` answers `Option`, tracks are asked
  for by `TrackType`, `make_audio_decoder`, and `CodecParameters` is `#[non_exhaustive]` — the module's one `_`).
- **Task 3 — both call sites.** `land_one` and `build_zones` on `decode_any`; `ImportError::Undecodable` generated from
  `Container::list_words()`; a long file is **cut**, which is what page 26 has promised since phase 16. Seven tests, six RED
  first; the seventh was green from the start because this build's decoder salvages a partially readable MP3, so the refusal
  test cuts to 120 bytes (ledger has the ruling). `main` needed no change.
- **Task 4 — the face's word.** The row reads `NEW PATCH FROM A SAMPLE`; `Container::dialog_filter()` is the only emitter of
  the dialog's filter; `sampler-card.png` **retaken for real** (display checked at 2000×1400, window at 1960×1340, a fresh
  data directory with one hand-written patch, the grab read back before it was installed) and `img/README.md`'s row updated.
  The design's "`check.sh`'s pin splits in two" was **wrong** — the kit path prints `WavError`'s own words — so the pin is
  changed, not split.
- **Task 5 — the book.** Page 26 on the three formats and decode-once-to-a-WAV; two new pins; `EAR_TESTING.md` item 14; the
  licence note in `README.md` rather than a CREDITS file (the only `CREDITS.md` is the kits' sample provenance).
- **Task 6 — the review. Done, and it blocked on three P1s, all now fixed.** A fresh reviewer that wrote none of this read
  the tree at `20a90ca` (it had no shell, and said so) against the plan's Files blocks and `## Review Focus`, and reported
  every "does it do only what was asked" question clean, with the catalogue, the one entry, the one resampler, the untouched
  save file and the untouched kits all verified. What it found, and what was done:
  - **P1 — this Progress said "Not started".** Fixed here: a git-ignored ledger is not the plan's Progress, and `AGENTS.md`
    requires the plan to be current. The base line above is corrected in the same edit.
  - **P1 — `20-reference.md:73` still said "choose a WAV" for `ADD A ZONE`**, which now offers three formats through the same
    dialog. Fixed, and `check.sh` pins the new sentence so it cannot drift back.
  - **P1 — Review Focus 8's `a_stem_with_a_dot_and_a_tag_still_folds_to_a_name` did not exist.** Written; it asserts the
    shape a name takes (`my.take` → `MY TAKE`, `my-take_v2` → `MY TAKE V2`, a run of punctuation collapsing to one space,
    and `???` naming nothing). It was green on its first run, which is the honest shape of a *missing* test: it pins
    behaviour that was already right and had no proof.
  - **P2 — two doc blocks interleaved in `decoder.rs`** (`sniff`'s paragraph sat above `dialog_filter`, leaving `sniff`
    undocumented). Fixed.
  - **P2 — `DecodeError::Wav`'s doc** said "refused by the RIFF decoder", but the compressed arm maps `to_engine_rate`'s
    `WavError` into it. Widened.
  - **P2 — a stale quote in a test's comment** (`"is not a WAV file this build can read"`). Requoted.
  - **P2 — `device.rs` and `ui/sampler_panel.rs` still said "Add a WAV to the patch".** Fixed to "a file": the ledger's
    deferral covered the *identifiers*, not this prose.
  - **P2 — `CodecParameters::Video(_) | Subtitle(_) | _` might trip `clippy::wildcard_in_or_patterns`.** It does not: the
    gate is `-D warnings` and clippy is clean on every run, before and after the review. Nothing changed.
- **Deferred, deliberately:** `Row::NewFromWav` and `Request::NewPatchFromWav` keep their names (a rename for a tidying
  round, not this one); the harness's stale finding on `tests/decoder.rs` could not be retired from this side and is believed
  against `cargo check -p acid-app --all-targets` per `AGENTS.md`.

### The gates, at the end of the round

`cd rust && cargo test --workspace` → **101 suites, 0 failed**; `cargo clippy --workspace --all-targets -- -D warnings` clean;
`cargo fmt --check` clean; `./docs/guide/check.sh` → `guide: ok`.

### What phase 18 inherits

The region is counted in **seconds**, so it is format-blind, and the import is the only place a compressed file is ever read:
phase 18 changes what the import *keeps* without adding a second place a decoder can be reached from.
