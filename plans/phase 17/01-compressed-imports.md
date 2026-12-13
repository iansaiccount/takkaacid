# Compressed imports — MP3 and FLAC, decoded once, written as a WAV

A WAV is what the sampler can bring in today, and a player's file is not always a WAV. This phase decodes MP3 and FLAC at the
door: the import reads the chosen file, measures its root, shapes it as it shapes a WAV, and writes a **WAV** into the
patch's folder. Everything after that door — the zones, `Source::Sample`, `patch.json`, the session file, the audio
callback — is untouched, because none of it ever saw a compressed file.

## The player's call

Settled in the conversation that produced this (2026-12-13), in the order asked.

- **Formats: `MP3` and `FLAC`, and nothing else this round.** Chosen over "everything symphonia reads" — which would add
  OGG/Vorbis and M4A/AAC, one feature and one committed fixture each, and four formats is four promises in the book; `aac`
  is also the least exercised decoder in that crate. The leftover is a wishlist line, not a gap: the door is one enum arm
  away from opening.
- **The face's full trim editor is not this round** — that is phase 18, and it is the reason this one stays small: one seam,
  no face.

**The face's row was the player's word** and they have given it: `NEW PATCH FROM A SAMPLE`. What that costs is `check.sh`'s
pin, page 26's heading, `20-reference.md:72`'s cell and one retaken picture — the same list in either direction, which is why
it was worth asking rather than guessing.

## What is here today, and what it has to become

| Piece | Today | This round |
|---|---|---|
| A decoder | `wav::decode` (`wav.rs:62`): a hand-rolled RIFF walk, `Format::fold` and `resample` private, `std` only | stays, and becomes the WAV arm of one new entry; kits and the pool never call anything else |
| Where a sample is decoded | twice: `land_one` on import (`patch_library.rs:330`) and `build_zones` on load (`:407`) | both call `decoder::decode_any`; a compressed file dropped into a folder by hand then reads like one the import wrote |
| The length cap | `MAX_SAMPLES = 1 << 20` (21.8 s at 48 kHz), checked on the **output** length before allocating, refused as `WavError::TooLong` | the same cap, but a **cut** rather than a refusal on the patch path: the import keeps ten seconds of any file. The kit path keeps refusing, because a 22-second drum voice is a mistake |
| What the import keeps | `shape` (`:446`) trims the attack, blends a loop's seam, fades the tail and peak-normalises, then writes the file | unchanged — the shaping is exactly why a compressed file needs no playback path |
| The dialog's filter | `["wav", "WAV"]` (`main.rs:698`) | `wav`, `mp3`, `flac`, in both cases |
| The refused sentence | `ImportError::Undecodable` prints *"is not a WAV file this build can read"* (`patch_library.rs:114`), pinned by `docs/guide/check.sh:180` and quoted by `26-the-sampler.md:163` | a sentence that is true of all three formats, and the pin and the page move with it |
| The kit's refused sentence | `KitError::Undecodable { error: WavError }` (`persist.rs:2031`) prints the decoder's own words | **unchanged**: a kit is a folder of WAVs and no round promised it an MP3. Two paths, two sentences, and that is the honest split |
| Dependencies | `anyhow`, `arc-swap`, `cpal`, `eframe`/`egui`, `midir`, `rfd`, `serde`, `serde_json` | `+ symphonia`, feature-gated |
| Fixtures | synthesised WAVs written in the test itself | three committed files — a WAV, an MP3 and a FLAC of the same tone — because a test that shells out to `ffmpeg` fails on a machine without it |

There is no compressed audio anywhere in the app today, no sniffing of any container, and no dependency that can decode one.
What exists is exactly one place a sample enters the machine and exactly one place it is read back.

## Goals

- **An MP3 or a FLAC imports** through both rows of the patch card — `NEW PATCH FROM A SAMPLE` and `ADD A ZONE` — landing as a
  WAV in the patch's folder, rooted at its measured fundamental, and sounding like the WAV it came from.
- **One decode entry** for a sample file: `decoder::decode_any(bytes, rate)`, which answers the same `Arc<[f32]>` at the
  engine's rate whatever the container was.
- **A WAV's samples are bit-identical to today's**, proved rather than asserted: the WAV arm is the same code, and a test
  compares `decode_any`'s answer against `wav::decode`'s on the same bytes.
- **A file longer than the machine's cap is cut, not refused**, on the patch path — which is what page 26 already promises
  ("A file longer than ten seconds is cut at ten") and what today's 21.8-second refusal contradicts.
- **The book says which formats the door takes**, in one sentence, and the refused sentence names them.
- **The build cost is measured and recorded**, because `AGENTS.md` records what a careless dependency does to this tree.

## Non-goals

- **No compressed file on disk or in memory after the import.** A patch folder holds WAVs; nothing else is a patch's file.
- **No new playback path, no streaming, no decode on the audio callback.** A file-backed zone is an `Arc<[f32]>` like any
  other and `tests/no_alloc.rs` needs no new window.
- **No OGG/Vorbis, M4A/AAC, AIFF, CAF or WMA.** The wishlist keeps the first two; the rest are not asked for.
- **No metadata.** Tags, artwork, chapters and replay gain are dropped by the decoder and never reach a name or a level. A
  patch is still named from the file's stem.
- **No change to the drum machine's or the pool's decoder.** `wav::decode` and its `WavError` vocabulary stay as they are.
- **No `SAVE_VERSION` bump.** The session file never sees a sample; nothing in it moves.
- **No bitrate, channel-count or sample-rate control**, and no re-encode.

## Anti-goals

- **A second answer to "decode a sample file".** Two entries — one for the import and one for the load — is how a
  hand-placed file becomes a file that "does not read". One function, both call sites.
- **A second resampler.** Symphonia hands back interleaved frames at the file's rate; the fold to mono and the resample to
  the engine's rate are `wav`'s, made callable, because two resamplers is two pitches.
- **A refusal a player cannot act on.** "Not a WAV file this build can read" for an `m4a` is a sentence that does not say
  what *would* read. The new one names the three formats.
- **A test that depends on a program the machine may not have.** No `ffmpeg`, no `lame`, no `sox` in the suite.
- **A dependency whose cost nobody measured.** `symphonia` is MPL-2.0, not MIT/Apache, and it must be recorded as such
  beside the tree's other provenance (`CREDITS.md`).
- **A silence where a refused import's reason used to be.** Every arm of `DecodeError` maps to a sentence a player reads.

## Constraints

- **`wav::decode` keeps its signature and its behaviour.** Kits, the pool and every existing test call it and must not move.
  The compressed path is new code beside it; the shared half is the fold-and-resample, which becomes public.
- **The cap is a property of the *machine*, not of the format.** `wav::MAX_SAMPLES`, public, is the memory bound for both
  arms; the import's ten seconds is `patch_library::MAX_SECONDS` and stays where it is.
- **`symphonia` is `default-features = false, features = ["mp3", "flac", "id3v2"]`.**
  - `default` does **not** include `mp3` (`default` is `adpcm, flac, mkv, ogg, pcm, vorbis, wav`), so `mp3` is explicit.
  - `flac` is the `symphonia-bundle-flac`, which carries FLAC's own stream reader as well as its decoder — no container
    feature is needed beside it.
  - **`id3v2` is not optional in practice**: most MP3s in the wild open with an ID3v2 tag, and without that feature the
    reader has no answer for those bytes. A fixture with a tag proves it, and a second fixture without one proves the rest.
  - `opt-simd` stays **off**: the decode runs once, on the UI thread, over a few seconds of audio, and a per-crate SIMD
    build is a cost with no listener.
  - The exact feature list is confirmed by Task 1, which decodes the fixtures; if FLAC needs one more, it is added and the
    build cost measured again rather than assumed.
- **No `_` arm on a catalogue.** A container kind added here gets an enum, an `ALL` and a derived `index()`, or it is a
  `match` on magic bytes — not a `match` with a catch-all that silently means "unknown".
- **Names stay upper-case ASCII**; a stem still goes through `name_from_stem`.
- **Dialogs in `main`, paths in `patch_library`.** `decoder` is a path-free function over bytes, so the whole import stays
  testable against a `tempdir` with no display.
- **Every arm of the decode error is reachable by a test**, the three fixtures and two broken files being the whole of it.

## Approaches

### A. Where the sniff lives

| | How | What it trades |
|---|---|---|
| **A1** | **One entry, `decoder::decode_any(bytes, rate)`** — magic bytes decide, WAV goes to `wav::decode_upto`, the rest to symphonia | One answer to "decode a sample file", both call sites use it, and a compressed file a player drops into a folder by hand works instead of reading as broken |
| **A2** | A second function on the import path only; `build_zones` keeps `wav::decode` | Two entries answering one question, and the asymmetry is invisible until it bites: the file is fine on the frame it lands and broken on the next launch |
| **A3** | Symphonia for WAV too | One decoder for everything, at the price of the hand-rolled one the pool's 29 measured roots and the kits' bytes are pinned against |

**A1.** The two call sites are the whole of the question, and they are both off the audio path.

### B. Which codec features

| | How | What it trades |
|---|---|---|
| **B1** | `default-features = false, features = ["mp3", "flac", "id3v2"]` | Exactly the two formats promised; a build that compiles two decoders and no more |
| **B2** | `default` features (12 codecs and 6 containers) | Every format anyone could hand it, and ~10 crates the book does not mention and no test covers |
| **B3** | `mp3` only | The smallest, and FLAC — the format a player's own recordings are most likely in — is left out |

**B1.** A format a build cannot read is a sentence; a format it can read badly is a bug. B1 is the two we promise and test.

### C. What a file longer than the cap does

| | How | What it trades |
|---|---|---|
| **C1** | **Cut at `MAX_SAMPLES`**, on the patch path, both arms | The import keeps ten seconds of a four-minute song instead of refusing it — and it is what page 26 already says. A cut file's tail question is asked of what was decoded, which is the region the import keeps anyway |
| **C2** | Refuse, as today | A song cannot be sampled from, and the page's "cut at ten" is either a lie or waits for a different round |
| **C3** | Decode the whole file | Unbounded memory: a 40-minute podcast is ~420 MB of `f32` before anything looks at it |

**C1**, with the kit path keeping C2: a drum voice that is 22 seconds long is a mistake, and telling the player so is right.

### D. Where the fold and the resample live

| | How | What it trades |
|---|---|---|
| **D1** | **`wav` keeps them and makes them callable** — `wav::to_engine_rate(interleaved, channels, from, target)` folds to mono, resamples, and enforces the cap | One resampler and one cap rule for both arms; symphonia's arm builds one `Vec<f32>` and hands it over |
| **D2** | The compressed arm folds and resamples its own way | Two resamplers is two pitches and two caps, and the pool's roots were measured through one of them |

**D1.** `fold` and `resample` are private because nothing outside `wav` needed them; that was true until now.

## The how

**The module.** `rust/crates/acid-app/src/decoder.rs`:

```rust
pub enum Container { Wav, Mp3, Flac }                    // ALL + index(), matched in full, no `_`
pub enum DecodeError { Wav(WavError), Unknown, Broken }  // Display for the developer; ImportError owns the words a player reads

/// A sample file, mono, at `rate` — whatever container it came in.
pub fn decode_any(bytes: &[u8], rate: f32) -> Result<Arc<[f32]>, DecodeError>
```

`decode_any` sniffs `RIFF….WAVE` → `wav::decode_upto`, `fLaC` → the FLAC arm, `ID3` or a run of MPEG frame syncs → the MP3
arm. Each arm produces interleaved `f32` plus its channel count and rate, and calls `wav::to_engine_rate`, so the cap, the
fold and the resample are one implementation.

**The three sentences and the one filter.** `ImportError::Undecodable` prints *"is not a WAV, MP3 or FLAC file this build can
read"*; `check.sh:180`'s pin splits into that sentence and the kit's (which keeps saying WAV); `26-the-sampler.md:163`,
`:141` and `20-reference.md:72-73` move with them; `main.rs:698`'s filter gains `mp3` and `flac` in both cases. `shape` and
`MAX_SECONDS` are untouched: the door changes, the surgery does not.

**The face's row.** `NEW PATCH FROM A WAV` is inaccurate the moment an MP3 can land through it, and the row is a word the
player reads. **Decided by the player on 2026-12-13: `NEW PATCH FROM A SAMPLE`** — over the `NEW PATCH FROM A SOUND` the
design recommended, and over `NEW PATCH FROM A FILE`; keeping `NEW PATCH FROM A WAV` was not on the table once the door
widened. `ADD A ZONE` needs nothing: a zone is a zone in any container.

That is the round's whole face change — one label — and it drags four things with it, all of them named in Task 3: the
`check.sh` pin, `26-the-sampler.md:23`, `20-reference.md:72`, and `img/README.md`'s row for the retaken card picture.

**Tests.** Against a `tempdir`, with three committed fixtures under `tests/fixtures/`: `tone.wav` (written by hand in the
test, as today), `tone.mp3` and `tone.flac` — each a 0.5 s 220 Hz tone, generated once with `ffmpeg`'s `sine` source and
recorded in a fixtures `README` with the command, so the file's provenance is a line and not a memory. No other program is
needed at test time.

- `an_mp3_imports_as_a_wav` — a patch folder holds one RIFF file, `wav::decode` reads it, and its fundamental is the tone's.
- `a_flac_imports_as_a_wav` — the same for FLAC, which needs no lossy caveat.
- `an_mp3_with_a_tag_imports` — the ID3v2 fixture, because that is the file a player actually has.
- `a_wav_decodes_exactly_as_it_did` — `decode_any` and `wav::decode` agree sample for sample on `tone.wav`.
- `a_cut_file_is_cut_and_not_refused` — a 30-second file stops at the cap, the import lands it, and the patch keeps ten
  seconds of it.
- `a_half_an_mp3_is_refused` — truncated bytes are `Undecodable`, and the patch leaves nothing behind.
- `a_file_that_is_not_audio_names_the_formats_this_build_reads` — the sentence, pinned once, in the place a player reads it.
- `an_mp3_s_encoder_delay_is_trimmed` — an MP3 carries ~50 ms of encoder delay at the head; the attack trim already removes
  it, so the written WAV opens on the tone rather than on the delay. Measured, not assumed.

## What the next phase inherits

Phase 18's region is counted in **seconds**, so it is format-blind: whether the file arrived as a WAV, an MP3 or a FLAC, the
document names a region of the recording and the import has already made that file the same shape on disk. One consequence
worth naming here, because phase 18 leans on it: **the import is the only place a compressed file is ever read**, so
phase 18 changes what the import *keeps* (a whole recording and a region instead of a pre-trimmed file) without adding a
second place a decoder could be reached from.

## What is left to the builder

- The exact symphonia feature list, confirmed by decoding the fixtures (Task 1) and the cold-build cost measured and
  recorded in `## Progress` — that measurement, not the wishlist's estimate, is what makes this round acceptable.
- Whether the MP3 arm needs `enable_gapless` for the encoder delay: the trimming is already done by `shape`, so gapless is a
  nicety unless the delay turns out to move the measured root — in which case the root is measured past the trim, as it is
  today.
- The fixtures' own numbers (length, frequency, bitrate), as long as they are small, committed, and reproducible from the
  command the fixtures `README` records.
