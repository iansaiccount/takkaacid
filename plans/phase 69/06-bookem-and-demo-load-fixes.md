# Phase 69.06 — Bookem bass fix, demo loading reliability, Made to Love rework

Three player-reported fixes after the full demo library shipped.

## 1. Bookem bass out of key

Bookem's TEXZY `DEEP BASS` device names patch `SUB BASS`, whose native algorithm is ALGO 8 (`patch.algorithm = 7`,
all operators carriers). A freshly built demo left `SavedDevice.texzy.algo` at its default `0`, and
`apply_texzy` marks that saved value as an explicit override, so `fill_if_silent_with` kept ALGO 1 instead of the
preset's ALGO 8 — producing inharmonic/noisy bass.

Fix: set the Bookem bass device's `texzy.algo = 7` (the stored 0-based value shown as `ALGO 8` in the panel and
`ALGO 8 of 8` in the tooltip), and add a regression test that the Bookem `DEEP BASS` device loads with TEXZY algorithm
8 (`texzy_algo() == 7` / `SavedTexzy.algo == 7`). Check any other `SUB BASS` demo device (Tabla Trance) too; set it to
7 as well if it has the same latent override, recording why.

## 2. Demo loading intermittently leaves old instruments / empty timeline / no sound

Two compounding causes:

- `clear_song_data` empties the arrangement for sketch demos, drum-bank loads and `NEW` without restoring
  `PlaybackSource::Pattern`. After any full-song demo has selected `SONG`, loading a sketch/drum demo leaves the
  source on `SONG` with an empty arrangement: previous instruments remain, timeline is empty, and PLAY is silent.
  Fix: `clear_song_data` sets the song runtime source back to `PlaybackSource::Pattern`. Add regression test.
- A full-song demo loaded while the selected device is `Drums` takes the drum-bank branch (`load_drum_bank`), which
  only replaces that machine's patterns and clears the timeline — the previous rack remains and the song does not
  load. Fix: route full-song demos through the full-song loader before the device-kind match, from **any** face
  (including `Drums`); only the seven single-machine sketches keep the drum-bank path on `Drums`. Update the card's
  armed/guard wording for full-song demo rows on a drum machine so it says the session is replaced, not the grid
  (give `Banks` a `full_demos` flag list derived from `demo::songs()`, with old tests/fakes defaulting false). Update
  `docs/guide/src/12-songs-and-demos.md` (full songs load the whole rack/timeline from any face; sketches load their
  line on non-drum faces and drum bank on a drum machine), `check.sh` pins, and tests in `tests/songs_live.rs` /
  `tests/demo_levels.rs`.

## 3. Velvet Soul vs Made to Love

Velvet Soul (Eb major, 105 BPM, 96 bars) and Made to Love (D major, 112 BPM, 96 bars) sound too alike, and Made to
Love's bassline reads as reggae (offbeat skank feel). Rework **Made to Love** to be clearly different and more
energetic:

- **Key:** A major (bright Motown key distinct from Velvet Soul's Eb).
- **Tempo / length:** **124 BPM**, **112 bars** (≈217 s / 3:37).
- **Structure:** Intro 0–7, Verse 1 8–23, Pre-chorus 24–31, Chorus 1 32–47, Verse 2 48–63, Chorus 2 64–79,
  Instrumental/horn break 80–87, Build 88–95, Final chorus 96–111 (resolving cadence in bar 111).
- **Bass:** switch JUNIOR `MOTOWN BASS` patch to `PUNCH BASS` (distinct from Velvet Soul's `FUNK BASS`) and rewrite
  all 16 patterns as driving Motown four-to-the-bar/walking eighth-note root–fifth–octave boogie lines in A major,
  with on-beat accents and chromatic/passing pickups — no offbeat reggae skank rhythm.
- **Drums:** more energetic than Velvet Soul — driving kick with extra pickups/four-on-floor push, stronger backbeat,
  tambourine/shaker 8ths/16ths, open-hat lifts and busier fills.
- **Other parts:** brighter, busier piano/clavinet/horns/strings figures in A major, different hook/voicings from
  Velvet Soul, automation tuned for a high-energy Motown arc.
- Update Made to Love tests (BPM/bar/duration/key/pattern/bass patch/sections), load/render tests, guide page,
  `EAR_TESTING.md`, `README.md`, `check.sh` pins, and re-run earcheck measurements.

## Tasks

### Task 1: Bookem algorithm fix and demo loading reliability
**Files:** `rust/crates/acid-app/src/demo.rs`, `src/main.rs`, `src/song.rs`, `src/ui/banks.rs`, tests (`demo.rs`,
`demo_levels.rs`, `songs_live.rs`, `banks_live.rs` as needed), `docs/guide/src/12-songs-and-demos.md`,
`docs/guide/check.sh`, plan Progress.
- Set Bookem (and any same-preset `SUB BASS` demo device) TEXZY algo to 7 with regression tests.
- `clear_song_data` resets source to Pattern; full-song demos load whole rack/timeline from any face including Drums;
  UI `Banks.full_demos` guard wording; docs/tests.
- Run gates; commit.

### Task 2: Rework Made to Love
**Files:** `rust/crates/acid-app/src/demo.rs`, `tests/demo_levels.rs`, `docs/guide/src/12-songs-and-demos.md`,
`docs/guide/check.sh`, `EAR_TESTING.md`, `README.md`, plan Progress.
- Rebuild Made to Love as A major, 124 BPM, 112 bars, new structure and driving boogie bass in `PUNCH BASS`; more
  energetic drums/parts/automation; update all tests/docs/pins; earcheck measure; gates; commit.

### Task 3: Final review, gates, cleanup
- Independent read-only review of the two tasks; fix findings; run all gates; verify no `takka-acid`/`Xvfb` processes;
  record Progress.

## Progress

- [ ] Plan written; implementation pending.
