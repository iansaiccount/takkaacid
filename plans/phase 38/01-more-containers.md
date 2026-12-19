# 38.01 — More containers: OGG/Vorbis and M4A/AAC

## What is wrong today

`decoder::Container` reads WAV, MP3 and FLAC; the import door, file dialog filter and refused sentence
all come from that catalogue. OGG/Vorbis and M4A/AAC are one `Container` arm, one symphonia feature set
and one committed fixture each away; the book currently promises only the three existing formats.

## Design

- **Catalogue:** add `Container::Ogg` (`"OGG"`, `"ogg"`) and `Container::M4a` (`"M4A"`, `"m4a"`) to
  `decoder::Container`, keeping `ALL` in the order `WAV, MP3, FLAC, OGG, M4A`; `index()`, `list_words()`
  and `dialog_filter()` derive from `ALL` as before.
- **Sniffing:** `OggS` → `Ogg`; ISO-BMFF `ftyp` at bytes 4..8 → `M4a`; existing signatures unchanged.
- **Decode:** extend `symphonia` features to `["mp3", "flac", "id3v2", "ogg", "vorbis", "isomp4", "aac"]`
  and route `Ogg | M4a` through the existing `symphonia_any` arm; no second resampler or decoder path.
- **Fixtures:** commit `tone.ogg` (Vorbis) and `tone.m4a` (AAC) beside the existing 220 Hz tone fixtures,
  with their generation commands in `tests/fixtures/README.md`; no test shells out to ffmpeg.
- **The words:** `ImportError::Undecodable` and the dialog filter are generated from `Container`, so the
  sentence becomes `WAV, MP3, FLAC, OGG or M4A`; update guide page 26, page 20's file row, README's
  sampler summary, and `docs/guide/check.sh`'s pins to match.

## Tests

- `tests/decoder.rs`: an OGG and an M4A decode to the 220 Hz two-second tone; all five containers land at
  the same pitch; a broken OGG/M4A is refused or an audible partial, never silence; `Container::sniff` identifies each fixture;
  the filter/sentence relation test already walks `Container::ALL` and now covers five.
- `tests/patch_library.rs`: importing the OGG and M4A fixtures lands as WAVs with the measured root and
  no compressed file left in the folder; the refused sentence names all five formats.
- Full gates plus `./docs/guide/check.sh`.

## Tasks

1. Add the two `Container` arms, sniffing, symphonia features and fixtures; make decoder tests pass.
2. Confirm both fixtures import through `patch_library` and update the refused-sentence test.
3. Update guide pages/pins, fixtures README and README's format list.

## Non-goals

- No raw ADTS `.aac`, AIFF, CAF or WMA; no metadata, playback path, streaming or save-file change.
- No new face controls beyond the dialog filter generated from the catalogue.

## Progress

- **Tasks 1–3 — decoder, import and book.** `Container::{Ogg, M4a}` added to the catalogue with
  `OggS` / `ftyp` sniffing; symphonia features extended to `ogg`/`vorbis`/`isomp4`/`aac`; `tone.ogg` and
  `tone.m4a` committed with README commands. `tests/decoder.rs` (15 passed, including the two new
  formats and broken-file checks), `tests/patch_library.rs` (61 passed, including both imports and
  the five-format refusal sentence), and `./docs/guide/check.sh` green. Guide 26/20, check.sh pins,
  README and the main.rs comment updated; guide untouched by face changes beyond those words.
