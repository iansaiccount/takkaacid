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

- [ ] Append `stay()` to `demo::songs()` and add all five devices, 16-pattern banks, mix/effects, 96-bar form,
  automation and clip envelopes; run `persist::sanitize`.
- [ ] Update demo count/order tests (`demo.rs`, `drum_banks.rs`, `demo_levels.rs`) to nine demos / index 8 while
  keeping old names, patterns and level pins unchanged.
- [ ] Add Stay structural/load/render tests: 104 BPM, 96 bars ≈3:42, five devices/patches/kits resolve, 16 distinct
  audible patterns per bank, every bar covered and audible, linked used slots, breakdown/drop contrast, automation
  spans end tick, clip envelopes valid, render finite/below ceiling, drum bank keeps tempo.
- [ ] Run earcheck example and measure Stay per-bar RMS/peak and duration; tune song data only if a bar is silent or
  too hot.
- [ ] Update guide facts (nine demos, Stay description, nine rows under `DEMOS`), `check.sh` pins and gone guards,
  `EAR_TESTING.md` (Stay row and `stay-song.wav`, 23 WAVs total), `README.md`, and the skill worked examples.
- [ ] Run all gates; update Progress with measurements/commits. Do not commit generated WAVs.

### Task 2: Retake the banks-card screenshot for nine demos

**Files:**
- Replace: `docs/guide/src/img/banks-card.png`
- Modify: `docs/guide/src/img/README.md` (session bullet and `img/banks-card.png` row)
- Update: this plan's `## Progress`

- [ ] Build the debug binary and follow the AGENTS/`img/README.md` screenshot recipe on a fresh Xvfb display and fresh
  `TAKKA_ACID_DATA_DIR`: verify `getdisplaygeometry` 2000x1400 and window geometry 1960x1340, open BANKS, click the
  bottom action row's `BANKS` cell, park pointer at 1990,1390, grab uncropped. Confirm the image shows all nine demo
  rows ending in Stay; kill the exact app and Xvfb PIDs and verify `pgrep`.
- [ ] Update `img/README.md` with the new session and row; run `./docs/guide/check.sh` and all gates; commit.

## Progress

- [ ] Plan written; implementation pending.
