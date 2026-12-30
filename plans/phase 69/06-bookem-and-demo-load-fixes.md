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

- [x] Plan written; implementation pending.
- [x] Task 1 complete (this commit):
  - Bookem `DEEP BASS` (`devices[1]`, `SUB BASS`) now sets `texzy.algo = 7` (stored 0-based value for ALGO 8; `TEXZY_ALGO_COUNT == 8`,
    UI shows value+1). Tabla Trance's `SUB BASS` (`devices[4]`) had the same latent `algo = 0` override over the patch's
    native algorithm 7, so it now sets `texzy.algo = 7` too. Added `demo::tests::bookem_deep_bass_keeps_sub_bass_algo_eight_after_load`
    and `tabla_trance_sub_bass_keeps_sub_bass_algo_eight_after_load`, asserting the saved field is 7 and that after
    `load_into` + `texzy_banks::fill_if_silent_with` the resolved device reports `texzy_algo() == 7` and the patch's
    `algorithm == 7`; existing Bookem patch resolution test still passes.
  - `song::clear_song_data` now resets `rack.song_runtime()` source to `PlaybackSource::Pattern` and says so in its doc
    comment; `tests/song_record.rs::clear_song_data_returns_playback_to_the_pattern_source` proves Song -> clear -> Pattern.
  - `main.rs` `Request::LoadDemo` resolves the demo first and routes `demo.is_full_song()` through the full-song loader
    before the device-kind match, from any face including Drums; the full-song body (confirm_replace, song_edit cancel,
    cancel_patch_draft, `demo.load_into`, close_device_card, pattern_swap::adopt, pending_patterns clear,
    after_document_load, kit_wanted/load_wanted_kits, new name/file/bank_file/rack_file/card/dirty/tooltips/autosave/eco)
    stays in one place. Only the seven sketches reach the kind match: Drums takes `load_drum_bank`, other kinds take the
    sketch bank/line path.
  - `ui::banks::Banks` gained `full_demos: Vec<bool>`, filled by `ui::mod::open_banks` from `demo::songs()`; `Kind::Demo`
    guard uses session wording (`REPLACE_HINT` / `REPLACE_SESSION`) when `full_demos.get(row.index)` is true and keeps the
    per-device guard otherwise. Tests: `songs_live.rs::a_full_song_demo_row_on_a_drum_machine_warns_about_the_session_not_the_grid`
    (sketch row still grid, full-song row session) and `the_card_marks_which_demo_rows_are_full_songs`, plus the banks unit
    guard check; existing fakes with empty `full_demos` still compile and pass.
  - Guide updated: `12-songs-and-demos.md` says the nine full songs load on any face including a drum machine, and the
    seven sketch rows load the drum bank on a drum machine while a full-song row loads its whole rack/timeline there too;
    `22-the-drum-machine.md` says the same for its demos section. `check.sh` Phase 69 pins now require the new wording
    (`pick any of the nine on any face, including a drum machine`, `A full-song row is the exception on that face too`,
    `the seven sketch rows load that demo`), with `gone` guards for `on any face except a drum machine` and
    `the same sixteen rows`.
  - Validation: `cd rust && cargo nextest run --workspace` 3257 passed, 1 skipped; `cargo clippy --workspace --all-targets
    -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 2 complete (this commit):
  - Made to Love reworked to A major, 124 BPM, 112 bars (~216.8 s / 3:37) with six devices in the same lane order/names/
    kinds: DRUMS `MOTOWN DRUMS` on `Acoustic`, JUNIOR `MOTOWN BASS` now on `PUNCH BASS`, CORGY `MOTOWN`, CEAZY
    `MOTOWN CLAV` on `CLAV KEYS`, TEXZY `MOTOWN HORNS` on `HORN FM` and JUNIOR `MOTOWN STRINGS` on `SILK STRINGS`.
  - Structure: Intro 0-7, Verse 1 8-23, Pre-chorus 24-31, Chorus 1 32-47, Verse 2 48-63, Chorus 2 64-79, Horn Break
    80-87, Build 88-95, Final Chorus 96-111 (resolving A chord and tonic bass note in bar 111); all 16 bank slots per
    device used by linked `ClipRef::Bank` placements and every bar covered.
  - Bass: all 16 patterns rewritten as driving four-to-the-bar root-fifth-octave boogie lines (accented steps 0/4/8/12 on
    every pattern) with scale and chromatic (G, D#) passing pickups; tests assert the quarter-note accents, the A-major
    notes plus pinned passing tones and at least one chromatic pickup. Drums/parts/effects/mix brightened and busier
    for high-energy Motown; song automation spans 0..=112*96=10752 with clip envelopes on used slot 8, unshadowed.
  - Tests/docs updated: `demo.rs` Made to Love BPM/bar/key/patch/section/automation/effects tests, `demo_levels.rs`
    load (124 BPM, 112 bars, `PUNCH BASS`) and render (112 bars, ~216.8 s) tests; `12-songs-and-demos.md`,
    `docs/guide/check.sh` pins/gone guards, `EAR_TESTING.md`, `README.md`. No screenshot needed: the demo's name and
    list position did not change and no stored screenshot shows Made to Love's timeline content.
  - Earcheck (`cargo run --release -p acid-app --example earcheck-demos`): Made to Love song 216.83 s, peak 0.599,
    rms 0.0616, brightness 0.360; per-bar rms 0.0369-0.0872, all 112 bars audible, no bar at the limiter ceiling.
  - Gates: `cargo nextest run --workspace` 3257 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D
    warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 3 — independent review and final fixes:
  - Reviewer confirmed Bookem `DEEP BASS` is saved `texzy.algo = 7` (painted `08`, runtime `texzy_algo() == 7`, patch
    algorithm 7), `clear_song_data` resets Song -> Pattern, and full-song demos route from any face via `Demo::route`.
  - Fixed the remaining same TEXZY algo override on Feeling Love's `GLASS ARP` (`GLASS BELL` -> index 5 / `06`) and
    Italo Rave's `ITALO BASS` (`PICK BASS` -> index 1 / `02`), added
    `every_demo_texzy_patch_keeps_its_native_algorithm_after_load` across every demo TEXZY device, and added the
    `texzy.algo = patch.algorithm` gotcha to the song skill.
  - Updated stale README/EAR_TESTING full-song-on-Drums wording, `ui/banks.rs` demo comments, and `main.rs` to dispatch
    through the new tested `Demo::route` helper (`DemoRoute::{FullSong, Device, DrumBank}`).
  - Gates: `cargo nextest run --workspace` 3258 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D
    warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No app/Xvfb launched by this work
    (a pre-existing release app process was left untouched).
