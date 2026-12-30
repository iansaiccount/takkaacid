# Phase 69.04 — Bookem and Tabla Trance, plus Indian presets

**Goal:** Add two more full-rack built-in demo songs, appended after Stay:

1. **Bookem** — atmospheric drum and bass in the spirit of LTJ Bukem's lush, rolling DnB: 174 BPM, 160 bars
   (≈3:41), with the **CHOPPER** chopping a factory break as the main beat, deep sub bass, ambient pads, Rhodes
   chords and a lead voice.
2. **Tabla Trance** — a danceable Indian-fusion piece in the spirit of Talvin Singh's *HA!* material: 132 BPM,
   128 bars (≈3:53), driven by tabla/low-tabla and sitar presets, tanpura drone, sub bass and a chopped
   `indian-slope` break.

The user asked that anything added for sample sounds ships as presets: add four self-authored **CORGY** presets —
`SITAR`, `TABLA BAY`, `TABLA DAY` and `TANPURA` — to the built-in `TakkaCorgy` bank and use them in Tabla Trance.
No downloaded or copyrighted audio/MIDI/lyrics; tabs are original patterns in the style of the references.
The CHOPPER also needs its factory break resolved in `demo_render::render_song` so arranged demo renders hear the
break (currently only `main` resolves chopper breaks).

**Architecture:** Both songs are `Demo` values in `rust/crates/acid-app/src/demo.rs` appended at indexes 9 and 10,
using the existing `SavedState`/`Arrangement`/`Automation`/`Demo::load_into`/`demo_render::render_song` seams.
The four new CORGY programs extend `corgy_patches.rs` (`CORGY_COUNT` 32→36) and are visible in the `TakkaCorgy` bank.
`demo_render::resolve_demo_devices` calls `persist::fill_chopper_breaks` with the demo sample rate and an empty data
directory so factory breaks decode. No save-format, UI, device-kind or effect-kind change.

## Global Constraints

- Append Bookem at index 9 and Tabla Trance at index 10; never reorder or rename the existing 7 sketches, Feeling Love
  or Stay; keep all their pins unchanged.
- `Demo.drums` stays the eight-pattern sidecar for every demo; the Drums/Rhodes/Chopper/etc. device bank can carry 16
  patterns (first 8 Drums equal sidecar). Every used bank slot is distinct and audible.
- No new device/effect/save/UI/layout change; no external copyrighted audio/lyrics/MIDI downloads.
- CORGY preset names are ≤10 printable uppercase ASCII; `CORGY_COUNT` and tests/docs pins update 32→36 together.
- Every arrangement bar has a sounding placement; sections differ; breakdowns thin, builds rise, final bar resolves.
- Automation lanes span the full song, are sorted/in range, and clip envelopes target controls not shadowed by a song
  lane.
- Tests must not duplicate the entire form; assert contracts (length, sections, coverage, audibility, banks, patches).
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`; kill any app/Xvfb started for checks.

## Bookem design — 174 BPM, 160 bars

Devices in lane order:
1. **CHOPPER — `ATMOS BREAKS`**: factory `dnb-174` break (Jungle/DnB bank), bar markers from the break catalogue,
   `SPEED NORM`, 16 slice-trigger patterns (in-order, rolling re-edits, half-time, slice-repeat stutters, drum-roll
   builds, sparse/fill variants) using slice notes MIDI 36..51.
2. **TEXZY — `DEEP BASS`**, patch `SUB BASS`: deep sub-bass lines in E minor, long notes and syncopated pushes,
   16 patterns.
3. **JUNIOR — `ATMOS PAD`**, patch `ROUND PAD` (or `SILK STRINGS`): lush pad chords over Em9 | Cmaj7 | Am9 | Bm7,
   16 patterns including open/high/breakdown voicings.
4. **CORGY — `RHODES`**, patch `RHODES EP`: electric-piano chords/broken figures, 16 patterns.
5. **CEAZY — `LEAD`**, patch `VIBE LEAD` (or `SOFT LEAD`): atmospheric top-line phrases and answering motifs, 16
   patterns.

Mix/effects: Chopper compressor insert + light room; bass subtle compressor/drive and dry centre; pad chorus + large
reverb send; Rhodes chorus + reverb/delay sends; lead delay + reverb; rack reverb + delay on, gentle EQ, master <1.

Form:
- 0–7 Intro (filtered break/pad swell/sparse Rhodes)
- 8–23 Groove 1 (full chopped break, bass, pad, Rhodes)
- 24–31 Build 1 (busier chops, lead enters, sends/filter rise)
- 32–47 Chorus/Drop 1 (all five full)
- 48–55 Breakdown 1 (thin/filtered break, pad/Rhodes/lead carry)
- 56–63 Build 2 (break returns with rolls, bass rises, sends open)
- 64–79 Chorus/Drop 2 (peak)
- 80–95 Groove 2 variation (different lead/chord reading)
- 96–103 Breakdown 2
- 104–119 Build 3 (long rising build)
- 120–135 Chorus/Drop 3 (peak return)
- 136–143 Bridge/outro groove
- 144–159 Outro/Ending (break thins, pad/keys resolve on Em, clean stop at bar 160)

Automation spans `0..=160*96`: master arcs/ending; Chopper cutoff/volume/filter arcs; bass cutoff/volume; pad/Rhodes/
lead volume and sends; clip envelope(s) on used slots targeting unshadowed controls (e.g. Chopper Pan or a compressor
EffectKnob, pad/lead EffectKnob).

## Tabla Trance design — 132 BPM, 128 bars

New CORGY presets (added to `TakkaCorgy` bank):
- **`SITAR`**: `Multisound::Sitar1`, short plucked amp envelope, VDF bite, vibrato/velocity.
- **`TABLA BAY`**: low tabla/bayan approximation from the percussion multisounds (`CongaLow`/`TomLow`), short decay,
  mono/low-register friendly.
- **`TABLA DAY`**: high dayan approximation (`CongaHigh`/`Clave`), short bright stroke, velocity-sensitive.
- **`TANPURA`**: sustained drone from `Strings`/`Voices`/`KotoTrem`, slow attack/sustain/release with gentle vibrato.

Devices in lane order:
1. **CORGY — `TABLA BAY`**, patch `TABLA BAY`: low bayan strokes, 16 syncopated patterns.
2. **CORGY — `TABLA DAY`**, patch `TABLA DAY`: fast dayan strokes, 16th/32nd rolls and cross-rhythms, 16 patterns.
3. **CORGY — `SITAR`**, patch `SITAR`: raga phrases in D Dorian/minor colour, bends/answers, 16 patterns.
4. **CORGY — `TANPURA`**, patch `TANPURA`: D/A drone beds and open fifths, 16 patterns, sparse/high variants.
5. **TEXZY — `SUB BASS`**, patch `SUB BASS`: electronic sub-bass in D, 16 patterns.
6. **CHOPPER — `INDIAN BREAKS`**, factory `indian-slope` break (Funk bank): sliced electronic beat, 16 patterns.

Mix/effects: tabla low compressor/dry; tabla high room; sitar chorus/delay/reverb; tanpura chorus/reverb; bass
compressor; chopper compressor + room; rack reverb/delay, gentle EQ, master <1. CORGY devices do not read the 303
shared tone, so automate their Volume/Pan/Send/EffectKnob rather than shared `Knob::Cutoff`.

Form:
- 0–7 Intro (tanpura + sitar + sparse tabla)
- 8–23 Groove 1 (tabla polyrhythm, chopper, bass, sitar, drone)
- 24–31 Build 1 (tabla rolls, chopper fills, sitar climb, sends open)
- 32–47 Chorus/Drop 1 (full break + tabla + bass + sitar hook)
- 48–55 Breakdown 1 (chopper out/thin, sitar/tanpura raga, sparse tabla)
- 56–63 Build 2 (tabla rolls, break returns, bass rises)
- 64–79 Chorus/Drop 2 (peak)
- 80–95 Bridge/half-time (different raga phrase, tabla feature)
- 96–103 Build 3 (big build with rolls/filter/send rises)
- 104–119 Final Chorus/Drop 3
- 120–127 Outro/Ending (thin to sitar/tanpura, final D resolve, clean stop at bar 128)

Automation spans `0..=128*96`: master arcs/ending; chopper cutoff/res/volume; bass cutoff/volume; tabla low/high
volume/pan/EffectKnob; sitar volume/send/EffectKnob; tanpura volume/send; clip envelopes on used unshadowed targets.

## Tasks

### Task 1: CORGY Indian presets and demo_render CHOPPER break resolution

**Files:** `rust/crates/acid-app/src/corgy_patches.rs`, `rust/crates/acid-app/tests/corgy_patches.rs`,
`rust/crates/acid-app/tests/corgy_banks.rs`, `rust/crates/acid-app/src/demo_render.rs`,
`rust/crates/acid-app/tests/demo_levels.rs`, `rust/crates/acid-app/corgy_banks/CREDITS.md`,
`docs/guide/src/38-the-corgy.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`.

- [x] Add `SITAR`, `TABLA BAY`, `TABLA DAY`, `TANPURA` to TakkaCorgy; bump `CORGY_COUNT` 32→36 and update
  tests/docs/check pins (`32-program starter bank` → `36-program starter bank`, mention new presets); update the
  program count and Indian names in `corgy_banks/CREDITS.md`.
- [x] In `demo_render::resolve_demo_devices`, call `persist::fill_chopper_breaks(rack, SAMPLE_RATE, Path::new(""))` so
  factory breaks decode during arranged renders; add a test proving a synthetic/chopper arrangement is audible with a
  factory break loaded.
- [x] Run targeted tests/gates; commit.

### Task 2: Author Bookem

**Files:** `rust/crates/acid-app/src/demo.rs`, `rust/crates/acid-app/tests/demo_levels.rs`,
`rust/crates/acid-app/tests/drum_banks.rs`.

- [x] Append `bookem()` at index 9 with the five devices, 16-pattern banks (chopper slice patterns + synths),
  mix/effects, 160-bar layout, full automation and unshadowed clip envelopes.
- [x] Update demo count/name tests to 10 (Bookem index 9); `drum_banks::NAMES` append `Bookem`, out-of-range index 10.
- [x] Add Bookem structural tests (174 BPM, 160 bars ≈220.7s, 5 devices/patches, Chopper break `dnb-174`, 16 distinct
  audible patterns per bank, coverage/sections, automation ending at 15360, clip envelopes) and load/render tests
  (`render_song`: 160 bars, finite, strict peak < CEILING, per-bar audible, exact length).
- [x] Run earcheck, tune only Bookem data, commit.

### Task 3: Author Tabla Trance

**Files:** `rust/crates/acid-app/src/demo.rs`, `rust/crates/acid-app/tests/demo_levels.rs`,
`rust/crates/acid-app/tests/drum_banks.rs`.

- [x] Append `tabla_trance()` at index 10 with the six devices using `TABLA BAY`, `TABLA DAY`, `SITAR`, `TANPURA` presets +
  TEXZY sub bass + CHOPPER `indian-slope`; 16 patterns each, mix/effects, 128-bar layout, automation and clip envelopes.
- [x] Update demo count/name tests to 11; `drum_banks::NAMES` append `Tabla Trance`, out-of-range index 11.
- [x] Add Tabla Trance structural tests (132 BPM, 128 bars ≈232.7s, 6 devices/presets resolve, break `indian-slope`,
  16 distinct audible patterns each, coverage/sections/ending, automation ending at 12288, clip envelopes) and
  load/render tests (128 bars, finite, strict peak < CEILING, per-bar audible).
- [x] Run earcheck, tune only Tabla Trance data, commit.

### Task 4: Docs, guide counts/pins, screenshot and final gates

**Files:** `docs/guide/src/01-what-it-is.md`, `12-songs-and-demos.md`, `22-the-drum-machine.md`,
`38-the-corgy.md`, `20-reference.md`, `docs/guide/check.sh`, `EAR_TESTING.md`, `README.md`,
`.agents/skills/takkaacid-song/SKILL.md`, `docs/guide/src/img/banks-card.png`, `docs/guide/src/img/README.md`,
this plan.

- [x] Update guide for eleven demos and Bookem/Tabla Trance descriptions (tempos, bars, devices, five/six lanes, load as
  `New song` + `SONG` source); update drum page demo names and CORGY docs if not already done; update `check.sh` pins
  (11 demos, names, Bookem/Tabla Trance facts, retired 9/10-demo gone guards, CORGY 36-program fact).
- [x] Update `EAR_TESTING.md` (11 demos, Bookem/Tabla Trance rows, `bookem-song.wav`, `tabla-trance-song.wav`, 25 WAVs
  total), `README.md`, and skill worked examples.
- [x] Retake `banks-card.png` on fresh Xvfb/data dir showing eleven demo rows ending in Tabla Trance; update `img/README.md`
  session bullet and row; kill exact PIDs.
- [x] Run all gates and `./docs/guide/check.sh`; record measurements/commits in Progress; final gates/cleanup.
- [x] Independent review; fix findings (reviewed with 69.05; fixed under 69.05 review pass `8b261ae6` and
  recorded in `05-five-more-classics.md` Progress).

## Progress

- [x] Plan written.
- [x] Task 1 complete (`65dc56b`): added four self-authored `TakkaCorgy` voices after the unchanged first 32 —
  `SITAR` (`Sitar1`, plucked amp envelope, VDF bite, vibrato, velocity), `TABLA BAY` (`CongaLow`, short mono low
  stroke), `TABLA DAY` (`CongaHigh` + `Clave` up an octave, short bright mono stroke, higher velocity sensitivity)
  and `TANPURA` (`Strings` + `KotoTrem` a fifth apart, slow attack, high sustain, long release, gentle vibrato);
  `CORGY_COUNT` is 36 and all 36 programs remain distinct valid M1-layout data.
- `demo_render::resolve_demo_devices` now calls `persist::fill_chopper_breaks(rack, SAMPLE_RATE, Path::new(""))`
  (asserting no notices) so full-song renders decode factory breaks (`dnb-174`, `indian-slope`); non-CHOPPER devices
  are skipped by `fill_chopper_breaks`. Added `synthetic_chopper_song` and
  `a_full_song_with_a_chopper_renders_its_factory_break_audibly` in `tests/demo_levels.rs`, proving a CHOPPER-only
  four-bar arrangement naming `dnb-174` renders every bar above `AUDIBLE_RMS`.
- Tests/docs updated: `tests/corgy_patches.rs` 36-name count and
  `the_indian_voices_use_their_multisounds_and_envelopes`; `tests/corgy_banks.rs` 36 voices plus the four names;
  `docs/guide/src/38-the-corgy.md`, `20-reference.md`, `check.sh` (`36-program starter bank`, `SITAR`/`TABLA BAY`/
  `TABLA DAY`/`TANPURA` pins, retired 32-program gone guards), and `corgy_banks/CREDITS.md`.
- Gates: `cargo nextest run --workspace` 3190 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No screenshots or WAVs were generated and no
  app/Xvfb was launched.
- [x] Task 2 complete (`e997ffb`): authored Bookem as the tenth demo at index 9 — 174 BPM, 160 bars (≈3:41); five
  devices in lane order: CHOPPER `ATMOS BREAKS` (factory `dnb-174` break from Jungle/DnB, metadata `bar_start 0.0`/
  `bar_end 2.617`, NORM speed, repeat random and stretch off, 16 slice-trigger bars), TEXZY `DEEP BASS`/`SUB BASS`,
  JUNIOR `ATMOS PAD`/`ROUND PAD`, CORGY `RHODES`/`RHODES EP`, CEAZY `LEAD`/`VIBE LEAD`; 16 distinct audible patterns
  per bank (chopper slice notes MIDI 36..=51); 160-bar linked form with intro, two grooves, builds, drops, two
  breakdowns, bridge and outro resolving on Em; full 0..=15360 automation and five unshadowed clip envelopes; all
  enabled effects fed (chopper compressor insert + light room; bass drive + compressor inserts, dry centre; pad
  chorus insert + large reverb send; Rhodes chorus insert + both sends; lead delay + both sends; rack reverb slot 0,
  delay slot 1, EQ, master 0.82); eight-groove drum sidecar kept with no Drums device in the rack.
- Bookem earcheck measurements (`cargo run --release -p acid-app --example earcheck-demos`): 221.01 s rendered
  length (160 bars at 174 BPM, bar-quantized), overall peak 0.479, RMS 0.0499, brightness 0.108; per-bar RMS
  0.0044–0.0999 (quietest intro bars; loudest tail of Chorus/Drop 3; final bar 0.0054), no silent or limiter-ceiling
  bar warnings. Ending volume/master automation raised once to keep the final bar clearly above `AUDIBLE_RMS`.
- Tests: `demo.rs` demo count 10/name order with Bookem index 9 and Bookem structural tests (174 BPM, 160 bars,
  five devices/names/patches, `dnb-174` break metadata, 16 distinct audible patterns per bank with chopper notes in
  MIDI 36..=51, linked form coverage and sections/builds/final Em resolve, ending at tick 15360, unshadowed clip
  envelopes, effects on and fed, patch names resolve); `tests/drum_banks.rs` `NAMES` + Bookem, out-of-range 10;
  `tests/demo_levels.rs` demo count 10 and Bookem load + full render tests. Old sketches, Feeling Love and Stay pins
  unchanged.
- Task 2 gates: `cargo nextest run --workspace` 3198 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D
  warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. Earcheck wrote only git-ignored WAVs
  under `rust/earcheck/demos/`; none committed and no app/Xvfb launched.
- [x] Task 3 complete (`296c8a9`): authored Tabla Trance as the eleventh demo at index 10 — 132 BPM, 128 bars
  (≈3:53); six devices in lane order: CORGY `TABLA BAY`/`TABLA BAY`, CORGY `TABLA DAY`/`TABLA DAY`, CORGY
  `SITAR`/`SITAR`, CORGY `TANPURA`/`TANPURA`, TEXZY `SUB BASS`/`SUB BASS`, CHOPPER `INDIAN BREAKS` on the factory
  `indian-slope` break (`bar_start 0.0`/`bar_end 2.200`, Funk bank, NORM speed, repeat random and stretch off); 16
  distinct audible patterns per bank (bayan low C2/D2/E2 strokes, dayan 16th cross-rhythms and 32nd rolls, sitar raga
  phrases in D Dorian/minor with held and plucked notes, D/A tanpura beds from sparse to dense, D sub-bass patterns,
  chopper slice notes MIDI 36..=51); 128-bar linked form with intro, groove, three builds, three choruses/drops,
  breakdown with the chopper out then thin, half-time bridge and outro resolving on D with the chopper thinning out at
  the end; full 0..=12288 automation (Master, chopper cutoff/resonance/volume, bass cutoff/volume, bayan/dayan
  volume/pan/EffectKnob, sitar volume/Send/delay-send GlobalSend/EffectKnob, tanpura volume/GlobalSend) and six
  unshadowed clip envelopes; all enabled effects fed (bayan compressor insert dry; dayan reverb send and rack reverb;
  sitar chorus insert + delay send + both rack sends; tanpura chorus insert + reverb; bass compressor insert dry
  centre; chopper compressor insert + light room; rack reverb slot 0, delay slot 1, gentle EQ, master 0.80); eight
  Indian-percussion drum sidecar grooves kept with no Drums device in the rack.
- Tabla Trance earcheck measurements (`cargo run --release -p acid-app --example earcheck-demos`): 232.79 s rendered
  length (128 bars at 132 BPM, bar-quantized), overall peak 0.326, RMS 0.0322, brightness 0.123; per-bar RMS
  0.0045–0.0588 (quietest intro bar 3; loudest tail of Final Chorus/Drop 3; final bar 0.0059), no silent or
  limiter-ceiling bar warnings. Intro tanpura/sitar/bayan/master automation and the intro tanpura bed were raised once
  after the first render left bar 3 at 0.0015 RMS (under `AUDIBLE_RMS`).
- Tests: `demo.rs` demo count 11/name order with Tabla Trance index 10 and Tabla Trance structural tests (132 BPM,
  128 bars, six devices/names/patches, four CORGY presets resolve via `corgy_banks::has_voice` with bank `corgy`,
  `indian-slope` break metadata, 16 distinct audible patterns per bank with register/scale checks and chopper notes in
  MIDI 36..=51, linked form coverage and intro/breakdown/chorus/builds/final D resolve, ending at tick 12288,
  unshadowed clip envelopes, effects on and fed where CORGY tracks carry no shared-tone Knob lane);
  `tests/drum_banks.rs` `NAMES` + Tabla Trance, out-of-range 11; `tests/demo_levels.rs` demo count 11 and Tabla Trance
  load + full render tests. Old sketches, Feeling Love, Stay and Bookem pins unchanged.
- Task 3 gates: `cargo nextest run --workspace` 3206 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D
  warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. Earcheck wrote only git-ignored WAVs
  under `rust/earcheck/demos/`; none committed and no app/Xvfb launched.
- [x] Task 4 complete (`b334eb96` plus this progress record): updated the guide for eleven demos and the four full-rack
  songs — `01-what-it-is.md` (eleven demo songs), `12-songs-and-demos.md` (eleven demos, Bookem 174 BPM/160-bar
  atmospheric drum and bass with five devices and the CHOPPER `dnb-174` break, Tabla Trance 132 BPM/128-bar
  Indian-fusion with six devices, CORGY `TABLA BAY`/`TABLA DAY`/`SITAR`/`TANPURA` presets, TEXZY sub bass and CHOPPER
  `indian-slope`, both loading as `New song` with the `SONG` source, `the same eleven rows` drum-bank path and
  PolySampler whole-rack list), and `22-the-drum-machine.md` (the same eleven demo names). `38-the-corgy.md` and
  `20-reference.md` were already updated for the 36-program bank in Task 1 and remain consistent.
- `docs/guide/check.sh` Phase 69 pins now require eleven demos, all four full songs, 5/6 devices, 160/128-bar timelines,
  the 3:41/3:53 durations, `dnb-174`/`indian-slope`, the four CORGY presets, both whole-rack load sentences and the
  PolySampler whole-rack path, with `gone` guards for retired seven-, eight-, nine-, ten- and seventeen-demo counts
  (all literal matches verified against the flattened book).
- `EAR_TESTING.md` now lists eleven demos, Bookem and Tabla Trance rows, `bookem-song.wav` and `tabla-trance-song.wav`,
  25 WAVs total (21 sketch takes plus 4 full-song takes), and says the `demo_levels` pins cover all four full songs.
  `README.md`'s demo summary lists eleven demos and describes both new songs; `.agents/skills/takkaacid-song/SKILL.md`
  names Bookem and Tabla Trance as the third worked example and records that new sample sounds ship as presets (CORGY
  programs, chopper factory breaks).
- Screenshot: retook `docs/guide/src/img/banks-card.png` (1960x1340, 74250 bytes) on a fresh
  `Xvfb :172 -screen 0 2000x1400x24` (`getdisplaygeometry` `2000 1400`, window `1960x1340`) with fresh empty
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-69-11-banks`, `WINIT_X11_SCALE_FACTOR=2` software GL. Waited for the window to
  be ready, clicked `BANKS` at 162,1266, waited, parked the pointer at 1990,1390 and grabbed with `import -window`
  uncropped; the image shows eleven DEMO rows ending in Tabla Trance. Updated `img/README.md` with the phase-69.04
  session bullet and the `img/banks-card.png` row, and corrected the phase-6 note's demo count. The debug app and
  `Xvfb :172` were killed by exact PID and `pgrep` confirmed no `takka-acid` or `Xvfb` remained.
- Task 4 gates: `cargo nextest run --workspace` 3206 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D
  warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No generated WAVs or temporary files
  are tracked. Independent review is covered together with 69.05 under 69.05 Task 7 (independent read-only branch review
  across 69.04/69.05 completed; its findings were fixed in `8b261ae6` and recorded in `05-five-more-classics.md`
  Progress).
