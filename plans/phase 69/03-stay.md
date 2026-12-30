# Phase 69.03 — Stay, a second full-rack demo song

**Goal:** Add a ninth built-in demo named **Stay**, an original full-rack arrangement in the spirit of Sly and the
Family Stone's "If You Want Me to Stay" — laid-back syncopated funk bass, clavinet, electric piano, horn stabs and live
kit drums — with verses, choruses, builds, breakdowns and a proper ending. Keep the seven single-machine sketches and
Feeling Love untouched, and use the project skill `.agents/skills/takkaacid-song/SKILL.md`.

**Architecture:** Stay is a `Demo` in `rust/crates/acid-app/src/demo.rs` appended to `demo::songs()` at index 8. It uses
the existing `SavedState` rack/arrangement/automation model and the existing `Demo::is_full_song`/`Demo::load_into`
loader; `demo_render::render_song` already renders any full-song demo. No new engine, effect, UI, layout or save field.

**Tech Stack:** Rust, `acid-app`/`acid-core`, existing pattern/note/chord/arrangement/automation helpers, cargo
nextest, mdBook guide, Xvfb screenshot recipe.

## Global Constraints

- Append Stay at the end of `demo::songs()`; never reorder or rename the seven sketches or Feeling Love.
- Keep the vibe distinct from Feeling Love: slower funk/soul groove at **104 BPM** in **B minor / B Dorian**, with a
  syncopated bass hook, clavinet comping, Rhodes chords, horn answers and laid-back live-feel drums — not a
  transcription, and no downloaded audio/lyrics/MIDI.
- No new device kind, effect kind, UI control, layout, save-file field or `SAVE_VERSION` bump.
- Every used bank slot is a distinct, audible pattern; every placed clip references a real audible slot; every
  automation lane is valid and spans the song; clip envelopes sit on used slots.
- `Demo.drums` is the eight-pattern sidecar for `DEMO BANKS`; the Drums device bank may carry 16 patterns with its
  first eight equal to the sidecar.
- Tests must not duplicate the whole arrangement form; assert the contract (length, coverage, audibility, banks,
  sections, ending) instead.
- Old seven sketch level pins and Feeling Love tests stay unchanged.
- Gates: cargo nextest, clippy `-D warnings`, fmt, `./docs/guide/check.sh`; kill any app/Xvfb started for checks.

## Design — Stay at 104 BPM, 96 bars (≈3:42)

Five devices in lane order:

1. **JUNIOR — `FUNK BASS`**, patch `FUNK BASS`: round analog bass playing the syncopated 16th-note bass hook in B
   Dorian (B–D–E–F# colour, octave pops, ghost notes).
2. **DRUMS — `FUNKY DRUMS`**, factory `Acoustic` kit: laid-back live-feel groove — kick on 1 and syncopated offbeats,
   snare/clap on 2 and 4, 16th hats with open-hat lifts and ghost notes, fills/turnarounds.
3. **CEAZY — `CLAVINET`**, patch `CLAV KEYS`: short syncopated clavinet chords/stabs with a light phaser insert.
4. **CORGY — `RHODES`**, patch `RHODES EP` (or `TINE KEYS`): warm electric-piano chord bed, light chorus and reverb.
5. **TEXZY — `HORN SECTION`**, patch `HORN FM` (or `DIGI BRASS`): brass stabs, swells and answering hook lines.

Mix/effects: bass subtle drive/compressor and dry centre; drums compressor insert; clavinet phaser insert + small
room; Rhodes chorus + reverb; horns chorus + reverb/delay; rack reverb slot 0 on, delay slot 1 on, gentle rack EQ,
master below unity. Every enabled effect is fed.

Each device gets **16 distinct audible one-bar patterns** (A1–A8 + B1–B8), with `Demo.drums` equal to the first eight
drum slots. Arrangement:

| Bars | Section | Job |
|---|---|---|
| 0–7 | Intro | Drums and bass hook establish the groove; clavinet answers; filtered. |
| 8–23 | Verse 1 | Bass, drums, clavinet comping, Rhodes chords, horn answers. |
| 24–31 | Build 1 | Horn swells, busier clavinet, rising filter/volume/sends. |
| 32–47 | Chorus 1 | Full band, horn hook, brighter mix and fuller drums. |
| 48–55 | Breakdown 1 | Drums thin to kick/hat, Rhodes and bass carry, clavinet sparse. |
| 56–63 | Build 2 | Full groove returns with fills/tom rolls and swelling horns/sends. |
| 64–79 | Chorus 2 / Peak | Biggest groove, horn hook, busy clavinet, peak mix. |
| 80–87 | Breakdown 2 / Bridge | Half-time feel, Rhodes pad, sparse bass/clavinet, horn swells. |
| 88–95 | Outro / Ending | Final cadence on Bm/E, full band hit, held chord/crash and clear stop. |

Song automation spans `0..=96*96` ticks: rack Master dynamics/ending, bass and clavinet filter/volume moves, drum
volume dips/builds, Rhodes/horn volume and reverb/delay send swells, plus at least one clip envelope on a used slot
(e.g. clavinet pan/volume or bass volume not shadowed by a song lane).

## Tasks

### Task 1: Author Stay, tests, ear check and docs

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Modify: `rust/crates/acid-app/tests/demo_levels.rs`
- Modify: `rust/crates/acid-app/tests/drum_banks.rs`
- Modify: `docs/guide/src/01-what-it-is.md`
- Modify: `docs/guide/src/12-songs-and-demos.md`
- Modify: `docs/guide/src/22-the-drum-machine.md`
- Modify: `docs/guide/check.sh`
- Modify: `EAR_TESTING.md`
- Modify: `README.md`
- Modify: `.agents/skills/takkaacid-song/SKILL.md` (mention Stay as a second worked example)
- Update: this plan's `## Progress`

**Interfaces:**
- Consumes: `Demo`, `songs()`, `drum_banks()`, `Demo::load_into`, `demo_render::render_song`, existing helpers
  (`line`, `bar`, `variations`, `held_chord`, `arp_bar`, `note_bar`, `stab_chords`, `place_form`, `lane`,
  `clip_envelope`, `saved_device`, `effect_slot`, `strip_mix`, `bank_of`).
- Produces: ninth demo `Stay` with five devices, 16-pattern banks, 96-bar arrangement, full automation, tests,
  earcheck WAV `stay-song.wav`, and updated guide/README/EAR_TESTING/skill.

- [x] Append `stay()` to `demo::songs()` and add all five devices, 16-pattern banks, mix/effects, 96-bar form,
  automation and clip envelopes; run `persist::sanitize`.
- [x] Update demo count/order tests (`demo.rs`, `drum_banks.rs`, `demo_levels.rs`) to nine demos / index 8 while
  keeping old names, patterns and level pins unchanged.
- [x] Add Stay structural/load/render tests: 104 BPM, 96 bars ≈3:42, five devices/patches/kits resolve, 16 distinct
  audible patterns per bank, every bar covered and audible, linked used slots, breakdown/drop contrast, automation
  spans end tick, clip envelopes valid, render finite/below ceiling, drum bank keeps tempo.
- [x] Run earcheck example and measure Stay per-bar RMS/peak and duration; tune song data only if a bar is silent or
  too hot.
- [x] Update guide facts (nine demos, Stay description, nine rows under `DEMOS`), `check.sh` pins and gone guards,
  `EAR_TESTING.md` (Stay row and `stay-song.wav`, 23 WAVs total), `README.md`, and the skill worked examples.
- [x] Run all gates; update Progress with measurements/commits. Do not commit generated WAVs.

### Task 2: Retake the banks-card screenshot for nine demos

**Files:**
- Replace: `docs/guide/src/img/banks-card.png`
- Modify: `docs/guide/src/img/README.md` (session bullet and `img/banks-card.png` row)
- Update: this plan's `## Progress`

- [x] Build the debug binary and follow the AGENTS/`img/README.md` screenshot recipe on a fresh Xvfb display and fresh
  `TAKKA_ACID_DATA_DIR`: verify `getdisplaygeometry` 2000x1400 and window geometry 1960x1340, open BANKS, click the
  bottom action row's `BANKS` cell, park pointer at 1990,1390, grab uncropped. Confirm the image shows all nine demo
  rows ending in Stay; kill the exact app and Xvfb PIDs and verify `pgrep`.
- [x] Update `img/README.md` with the new session and row; run `./docs/guide/check.sh` and all gates; commit.

## Progress

- Task 1 complete: `Stay` appended at index 8 of `demo::songs()` (104 BPM, 96 bars, five devices in lane order — JUNIOR
  `FUNK BASS`, DRUMS `FUNKY DRUMS` on factory `Acoustic`, CEAZY `CLAVINET`, CORGY `RHODES`, TEXZY `HORN SECTION` —
  sixteen distinct audible patterns per bank, linked 96-bar form, full-song automation and two unshadowed clip
  envelopes). Existing seven sketches and Feeling Love are untouched; old level pins unchanged.
- Ear check (`cargo run --release -p acid-app --example earcheck-demos`): `Stay song 221.70 s  peak 0.476  rms 0.0518
  brightness 0.182`; per-bar RMS 0.0099–0.0841 (all 96 bars above `AUDIBLE_RMS`, no bar at the limiter ceiling).
  Generated WAVs under `rust/earcheck/demos/` are git-ignored and not committed.
- Tests added/updated: `demo.rs` nine-demo order and full-song assertions, `stay_is_a_five_machine_full_song_at_104_bpm`,
  `stay_banks_are_sixteen_distinct_audible_patterns_each`,
  `stay_arrangement_uses_linked_audible_bank_slots_and_sections`, `stay_automation_and_clip_envelopes_are_valid`,
  `stay_effects_are_on_and_fed`, `stay_patch_names_resolve_in_the_built_in_banks`; `tests/drum_banks.rs` nine names
  and index 9 out of range; `tests/demo_levels.rs` demo count 9 plus `stay_loads_as_a_five_machine_funk_soul_song` and
  `stay_renders_full_length_audible_bars_without_clipping`.
- Docs updated: `docs/guide/src/01-what-it-is.md`, `12-songs-and-demos.md`, `22-the-drum-machine.md`,
  `docs/guide/check.sh` (nine-demo/Stay pins plus retired eight-demo gone guards), `EAR_TESTING.md` (Stay row,
  `stay-song.wav`, 23 WAVs total), `README.md`, `.agents/skills/takkaacid-song/SKILL.md`.
- Gates: `cargo nextest run --workspace` 3188 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean; `./docs/guide/check.sh` ok.
- Screenshots: Task 2 handles the `banks-card.png` retake; no app/Xvfb was launched for Task 1.
- Commit: `d5c50d2` (implementation); this plan record follows in its own commit.
- Task 2 complete: retook `docs/guide/src/img/banks-card.png` (1960x1340, 68 KB) on a fresh `Xvfb :171 -screen 0
  2000x1400x24` (`getdisplaygeometry` `2000 1400`, window `1960x1340`) with fresh empty
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-69-stay-banks`, `WINIT_X11_SCALE_FACTOR=2` software GL. Clicked `BANKS` at
  162,1266, waited, parked pointer at 1990,1390, `import -window` uncropped. The image shows nine DEMO rows: Slow
  Acid, Hard Techno Acid, Blues, Rock, Funk, Acid Jazz, Fast Acid, Feeling Love, Stay. The debug app and `Xvfb :171`
  were killed by exact PID and `pgrep` confirmed no `takka-acid` or `Xvfb` remained. Updated `img/README.md` with the
  phase-69.03 session bullet and the `img/banks-card.png` row (nine demo rows ending in Stay; nine-demo reference in
  the phase-6 note). No other picture needed retaking (`song.png` does not show the demo list). Gates green:
  `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`. Commit: `62411ec` (screenshot, README and Task 2 record); this hash note follows in its own
  commit.
- [x] Independent review findings addressed:
  - stale eight-demo comments in `main.rs` and `ui/banks.rs` updated to nine;
  - Stay bass comment no longer claims slides (Junior notes do not glide) and helper panic text says "a demo bar";
  - guide/check wording aligned to "B Dorian" for Stay;
  - shared Bm7/E/Em/F#m/A voicings deduplicated across clavinet, Rhodes and horns;
  - README's pre-existing drum-face summary corrected to match the guide (no kit caption above dials, filter picker
    rather than three-way key, kit name on hover/card);
  - gates re-run green after these doc/comment/refactor fixes.
