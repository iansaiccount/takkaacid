# Phase 69.05 — Five more classics and the presets they need

**Goal:** Append five more full-rack built-in demo songs to the existing eleven, plus the synth presets they need:

1. **Italo Rave** — early-90s Italo piano house in the spirit of ASHA's "JJ Tribute" / Jinny's "Keep Warm":
   130 BPM, 128 bars (≈3:56), bright piano stabs, four-on-the-floor 909 kit, offbeat bass, organ/strings and a
   simple lead hook.
2. **Canon in D** — a public-domain classical showcase: Johann Pachelbel's *Canon in D* (1680), 72 BPM, 64 bars
   (≈3:33), with piano, strings, horns and basso continuo; the melody/chord progression is reproduced as an
   original orchestration, not a sampled recording.
3. **Bristol Rain** — trip hop in the spirit of Portishead / Massive Attack: 84 BPM, 96 bars (≈4:34), dusty chopped
   break, dark sub bass, moody electric keys, strings and an eerie lead.
4. **Velvet Soul** — smooth soul in the spirit of Marvin Gaye's "Let's Get It On": 105 BPM, 96 bars (≈3:39),
   warm electric piano, strings, horn swells, clavinet and a relaxed live kit.
5. **Made to Love** — upbeat Motown in the spirit of Stevie Wonder's "I Was Made to Love Her": 112 BPM, 96 bars
   (≈3:26), bright piano/clavinet, tambourine/shaker, tight kit, funky bass, horns and strings.

Audio/pattern rights remain the player's responsibility; all patterns are original interpretations except the
public-domain Pachelbel piece. No external copyrighted audio/lyrics/MIDI files are downloaded.

## Presets added (the user's request: ship anything added as presets)

The existing built-in **CORGY `TakkaCorgy` bank** is the self-authored preset bank used for showcase keys/strings/
horns. Add five new presets there (append after `TANPURA`, bump `CORGY_COUNT` 36→41), so the player can pick them
independently of the demo songs:

- **`RAVE PIANO`** — bright, percussive APiano for Italo house stabs/chords.
- **`SOLO PIANO`** — APiano with a longer body/sustain for the classical showcase.
- **`TRIP KEYS`** — dark, detuned EPiano for trip hop.
- **`SOUL KEYS`** — warm EPiano with a mellow VDF for smooth soul.
- **`MOTOWN`** — bright piano with a short percussive envelope for Motown.

All CORGY presets are 10-character max uppercase ASCII, original parameter data over the existing hybrid CC0/
procedural multisound bank; no new sample recordings are added, and no existing CORGY presets are reordered.
Update `CORGY_COUNT`, tests (`corgy_patches`, `corgy_banks`), guide pages (`38-the-corgy`, `20-reference`,
`check.sh` 41-program pins and preset names). If a genre wants a sound that cannot be made from the existing
catalogue/pool without new copyrighted recordings, record that in Progress instead of adding unlicensed audio.

## Global Constraints

- Append the five demos at indexes 11..15; never reorder or rename the 7 sketches or Feeling Love, Stay, Bookem,
  Tabla Trance. Keep all previous pins and tests intact.
- Each full song has 16 distinct audible one-bar patterns per device (first 8 drums equal `Demo.drums` where a Drums
  device is present), linked `ClipRef::Bank` placements covering every bar, effects/mix, automation spanning the full
  song, at least one unshadowed clip envelope on a used slot, and a resolving final bar.
- `Demo.drums` remains eight distinct audible patterns for every demo (DEMO BANKS contract).
- No new device kind, effect kind, UI/layout or save field; no `SAVE_VERSION` bump.
- CORGY (and JUNIOR/CEAZY) do not read the shared 303 tone; automate Volume/Pan/Send/EffectKnob for them rather than
  shared `Knob::Cutoff`. CHOPPER/TEXZY do read the shared tone.
- Gates after every task: nextest workspace, clippy `-D warnings`, fmt, guide check; kill any app/Xvfb started.

## Tasks

### Task 1: Add five CORGY presets
**Files:** `rust/crates/acid-app/src/corgy_patches.rs`, `tests/corgy_patches.rs`, `tests/corgy_banks.rs`,
`docs/guide/src/38-the-corgy.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`, plan Progress.
- Append `RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS`, `MOTOWN`; bump `CORGY_COUNT` 36→41; update tests and
  41-program docs/pins; verify each resolves and is valid/distinct. Run gates; commit.

### Task 2: Author Italo Rave
**Files:** `demo.rs`, `tests/demo_levels.rs`, `tests/drum_banks.rs`, plan Progress.
- 130 BPM, 128 bars, six devices: DRUMS (909 kit) `RAVE DRUMS`; CORGY `RAVE PIANO` patch `RAVE PIANO`; TEXZY
  `ITALO BASS` patch `PICK BASS` (or `LATE BASS`); JUNIOR `ITALO STRINGS` patch `STRING PAD`/`SILK STRINGS`;
  CEAZY `RAVE ORGAN` patch `RAVE ORGAN`/`ORGAN CHORD`; CEAZY or TEXZY `ITALO LEAD` patch `SAW LEAD`/`FAT LEAD`.
  Four-on-the-floor, piano stabs/hook, offbeat bass, organ/strings, breakdown piano build and drop, ending.
  16 patterns/device, 128-bar form, automation, clip envelopes. Tests count 12/names; load/render/earcheck; commit.

### Task 3: Author Canon in D
**Files:** `demo.rs`, `tests/demo_levels.rs`, `tests/drum_banks.rs`, plan Progress.
- 72 BPM, 64 bars, Pachelbel's D-major progression **D | A | Bm | F#m | G | D | G | A** with the familiar
  descending bass **D–A–B–C#–D** variation and violin melody/counterpoint; five devices: CORGY `SOLO PIANO`
  patch `SOLO PIANO`, JUNIOR `VIOLINS` patch `SILK STRINGS`/`STRING PAD`, CORGY `STRINGS` patch `STRINGS` (or
  `CHAMBER`), TEXZY `HORNS` patch `HORN FM`/`DIGI BRASS`, SAMPLER `CELLO` patch `BASS SUB`/`BASS FINGER` (or TEXZY
  bass if sampler patch unsuitable; verify). Build a real high-quality showcase with clear melody, countermelody,
  dynamics, section build and cadence/ending; 16 patterns/device, 64-bar form, automation, clip envelope. Tests
  count 13/names; load/render/earcheck; commit.

### Task 4: Author Bristol Rain
**Files:** `demo.rs`, `tests/demo_levels.rs`, `tests/drum_banks.rs`, plan Progress.
- 84 BPM, 96 bars, five devices: CHOPPER `DUSTY BREAKS` factory `boom-bap-86` (or `funky-drummer`) chopped;
  TEXZY `DARK BASS` patch `LATE BASS`/`SUB BASS`; CORGY `TRIP KEYS` patch `TRIP KEYS`; JUNIOR `DARK STRINGS`
  patch `DARK CHOIR`/`STRING PAD`; CEAZY `EERIE LEAD` patch `FLUTE LEAD`/`VIBE LEAD`. 16 patterns/device, moody
  96-bar form with verses/chorus/breakdown/build/outro, automation, clip envelopes. Tests count 14/names;
  load/render/earcheck; commit.

### Task 5: Author Velvet Soul
**Files:** `demo.rs`, `tests/demo_levels.rs`, `tests/drum_banks.rs`, plan Progress.
- 105 BPM, 96 bars, six devices: DRUMS `SOUL DRUMS` (`Acoustic` or `808`); JUNIOR `SOUL BASS` patch `FUNK BASS`;
  CORGY `SOUL KEYS` patch `SOUL KEYS`; JUNIOR `SOUL STRINGS` patch `SILK STRINGS`/`WARM PAD`; CEAZY `CLAVINET`
  patch `CLAV KEYS`; TEXZY `HORNS` patch `HORN FM`/`DIGI BRASS`. Smooth laid-back soul/funk groove, 16 patterns/
  device, 96-bar form, automation, clip envelopes. Tests count 15/names; load/render/earcheck; commit.

### Task 6: Author Made to Love
**Files:** `demo.rs`, `tests/demo_levels.rs`, `tests/drum_banks.rs`, plan Progress.
- 112 BPM, 96 bars, six devices: DRUMS `MOTOWN DRUMS` (`Acoustic`/`909` with shaker/tambourine); JUNIOR
  `MOTOWN BASS` patch `FUNK BASS`/`PUNCH BASS`; CORGY `MOTOWN` patch `MOTOWN`; CEAZY `MOTOWN CLAV` patch `CLAV KEYS`;
  TEXZY `MOTOWN HORNS` patch `HORN FM`/`DIGI BRASS`; JUNIOR `MOTOWN STRINGS` patch `SILK STRINGS`/`STRING PAD`.
  Bright upbeat Motown groove, 16 patterns/device, 96-bar form, automation, clip envelopes. Tests count 16/names;
  load/render/earcheck; commit.

### Task 7: Docs, pins, screenshot and final review
**Files:** guide pages 01/12/22/38/20, `docs/guide/check.sh`, `EAR_TESTING.md`, `README.md`, skill,
`docs/guide/src/img/banks-card.png`, `docs/guide/src/img/README.md`, plan Progress.
- Update guide to sixteen demos with all five new descriptions/counts, CORGY 41 presets/pins, gone guards for retired
  11/10 counts; EAR_TESTING rows + 30 WAVs total (21 sketches + 9 arranged); README/skill; retake banks-card.png with
  sixteen DEMO rows ending in Made to Love on fresh Xvfb/data dir; kill exact PIDs; img/README session+row.
- Run all gates; independent read-only branch review across 69.04/69.05; address findings, re-run gates; final
  Progress and cleanup check (`pgrep` no takka-acid/Xvfb).

## Progress

- [x] Task 1 complete (`f070e002` plus this progress record): appended `RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`,
  `SOUL KEYS` and `MOTOWN` after `TANPURA` in `corgy_patches.rs` and bumped `CORGY_COUNT` 36→41; existing 36 presets
  unchanged. New programs use existing multisounds/envelopes: `RAVE PIANO` double APiano+EPiano2 up-4 (bright
  percussive), `SOLO PIANO` double APiano+APiano detuned for body (longer decay/sustain/release), `TRIP KEYS` double
  EPiano1+EPiano2 down-8 detuned dark cutoff with VDF MG, `SOUL KEYS` single EPiano1 mellow cutoff with vibrato,
  `MOTOWN` single APiano short bright percussive envelope. Tests updated: `corgy_patches` 41 voices/ASCII/uniqueness
  plus a new `the_phase_69_voices_use_their_multisounds_and_envelopes` test checking each voice's multisound,
  envelope and distinctness; `corgy_banks` expects 41 and the five names in `TakkaCorgy`. Docs updated:
  `38-the-corgy.md` 41-program starter bank and the five new voices described, `20-reference.md` self-authored 41
  programs plus the five names, `check.sh` pins 41-program starter bank / five preset names and adds gone guards for
  the retired 36 counts. Validation: `cargo nextest run --workspace` 3207 passed, 1 skipped; `cargo clippy
  --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No
  screenshots/WAVs or app/Xvfb launched.
- [x] Task 2 complete (committed with this record): appended `Italo Rave` at index 11 after `Tabla Trance` — 130 BPM,
  128 bars, six devices in lane order: DRUMS `RAVE DRUMS` (`909` kit, 16 patterns with first 8 as `Demo.drums`), CORGY
  `RAVE PIANO` patch `RAVE PIANO`, TEXZY `ITALO BASS` patch `PICK BASS`, JUNIOR `ITALO STRINGS` patch `SILK STRINGS`,
  CEAZY `RAVE ORGAN` patch `RAVE ORGAN` and CEAZY `ITALO LEAD` patch `SAW LEAD`. All 16 patterns/device are original
  A-minor (Am | F | C | G) piano-house material: four-on-the-floor 909 kit with claps/snare/hats/ride/toms, piano
  stabs + hook, offbeat/syncopated/driving/held bass, strings pads/swells/stabs, organ held/stab/swell patterns and
  lead hook/answer/held/high patterns. 128-bar form: Intro 0-7, Groove 1 8-23, Build 1 24-31, Drop 1 32-47,
  Breakdown/Piano build 48-63, Build 2 64-71, Drop 2 72-87, Bridge 88-103, Final Drop 104-119, Outro/Ending
  120-127, resolving on A minor in bar 127 with a closing crash; every lane uses all 16 slots and every bar is covered.
  Effects: drums compressor insert + room send; piano chorus insert + eighth delay send + reverb/delay rack sends;
  bass compressor + drive inserts dry and centred with shared Knob cutoff automation only; strings chorus +
  reverb; organ chorus + reverb; lead eighth delay + reverb; rack reverb slot 0, delay slot 1, gentle EQ and master
  0.80. Automation spans 0..=12288 with Master, per-device Volume/Pan/Send/GlobalSend/EffectKnob arcs (TEXZY Cutoff
  only for shared tone), plus one unshadowed clip envelope per machine on used slots. Tests updated: demo count 12 and
  name order in `demo.rs` and `tests/demo_levels.rs`, `tests/drum_banks.rs` NAMES/out-of-range index 12; added five
  `demo.rs` Italo Rave structural tests (shape/patches, distinct audible banks + drum sidecar equality, arrangement
  sections/builds/final resolve, automation + clip envelopes, effects) and two `demo_levels.rs` tests (load as
  six-machine Song with drum bank tempo kept; full render 128 bars, ~236.9 s, finite, peak 0.585 < limiter ceiling,
  per-bar RMS 0.0113-0.0932 > AUDIBLE_RMS, no silent or ceiling bars). Earcheck: 236.89 s, overall RMS 0.0537, peak
  0.585, brightness 0.209, no warnings; no tuning needed, no WAVs committed. Validation: `cargo nextest run --workspace`
  3215 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean;
  `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 3 complete (`a4228ac4` plus this progress record): appended `Canon in D` at index 12 after `Italo Rave` —
  72 BPM, 64 bars (~213.3 s, 3:33), five devices in lane order: CORGY `SOLO PIANO` patch `SOLO PIANO`, JUNIOR
  `VIOLINS` patch `SILK STRINGS`, CORGY `STRINGS` patch `STRINGS`, TEXZY `HORNS` patch `HORN FM`, SAMPLER `CELLO`
  patch `BASS FINGER` (verified shipped in `sampler_patches::ships` and that SAMPLER reads the shared 303 tone, so no
  fallback was needed). All 16 patterns/device are original D-major material: piano eighth broken chords + sixteenth
  arpeggios; violins descending melody + two-voice counterpoint with a lower countermelody; strings low held triads +
  high open two-entry swells; horns warm two-entry chords + quarter-note climax fanfares; cello Pachelbel ground bass
  (D-A-B-F#-G-D-G-A) + flowing eighth-note continuo figures. 64-bar form: Intro 0-7 (strings, piano, cello; violins
  and horns wait), Statement 8-23, Counterpoint 24-39, Climax 40-55, Cadence / Ending 56-63; every eight-bar cycle
  follows D | A | Bm | F#m | G | D | G | A and bar 62-63 cadences A -> D, resolving on a D-major final chord in bar
  63. Effects: piano chorus insert + rack reverb/delay sends; violins and strings chorus inserts + reverb sends; horns
  eighth delay send + reverb/delay rack sends; cello compressor insert + light reverb; rack reverb slot 0, delay slot
  1, warm EQ (low 0.56, mid 0.50, high 0.48) and master 0.78. Automation spans 0..=6144 with Master dynamic arc,
  per-device Volume/Pan/Send/GlobalSend/EffectKnob arcs (TEXZY and SAMPLER also shared Knob cutoff; CORGY/JUNIOR have
  no shared-tone lanes), plus one unshadowed clip envelope per machine on used slot 8. Demo.drums is an eight-pattern
  chamber sidecar (no Drums device in the rack). Tests updated: demo count 13 and name order in `demo.rs` and
  `tests/demo_levels.rs`, `tests/drum_banks.rs` NAMES/out-of-range index 13; added six `demo.rs` Canon structural tests
  (shape/patches/progression; distinct audible banks + sidecar; arrangement coverage/sections/ground-bass/melody/
  final-resolution; automation + unshadowed clip envelopes; effects; patch resolution) and two `demo_levels.rs` tests
  (load as five-machine Song with drum bank tempo kept; full render 64 bars, ~213.3 s, finite, peak 0.507 < limiter
  ceiling, per-bar RMS 0.0094-0.1460 > AUDIBLE_RMS, no silent or ceiling bars). Earcheck: 213.33 s, overall RMS
  0.0726, peak 0.507, brightness 0.058, no warnings; tuned Canon mix only (raised intro/master/velocities from first
  pass min RMS 0.0024 to 0.0094, retained climax and ending settle); no WAVs committed. Validation: `cargo nextest run
  --workspace` 3223 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt
  --check` clean; `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 4 complete (`21bd8c2d` plus this progress record): appended `Bristol Rain` at index 13 after `Canon in D` —
  84 BPM, 96 bars (274.43 s, 4:34), five devices in lane order: CHOPPER `DUSTY BREAKS` on factory `boom-bap-86`
  (`Hip-Hop`, bar markers from `break_banks`, speed NORM, repeat_random/stretch off), TEXZY `DARK BASS` patch
  `LATE BASS`, CORGY `TRIP KEYS` patch `TRIP KEYS`, JUNIOR `DARK STRINGS` patch `DARK CHOIR`, CEAZY `EERIE LEAD`
  patch `FLUTE LEAD`; all patches resolve in the built-in banks (including the new CORGY `TRIP KEYS`). All 16
  patterns/device are original D-minor material over Dm | Bb | F | C | Dm | Gm | Am | Dm: 16 distinct audible slice
  patterns (full boom-bap with ghost repeats, half-time, ghost chops, late kick, chorus push, fills, roll builds,
  sparse drops, ending); 16 dark sub-bass lines (deep roots, ghost answers, long closing D sub); 16 detuned keys
  patterns (8 held seventh voicings + 8 syncopated comping chords); 16 choir beds/swells; 16 sparse haunting flute
  phrases resolving on D. 96-bar form: Intro 0-7, Verse 1 8-23, Chorus/Hook 24-39, Breakdown 40-47, Verse 2 48-63,
  Bridge/Build 64-71, Chorus 2/Peak 72-87, Outro/Ending 88-95; every bar covered, bass enters bar 4, lead waits for
  bar 16 and stands out of the breakdown, final bar 95 resolves all five lanes on D minor. Effects: chopper compressor
  insert + reverb send; bass compressor + shaper inserts dry in the centre; keys chorus insert + reverb send; strings
  chorus insert + reverb and delay sends; lead eighth-dotted delay send + reverb/delay sends; rack reverb slot 0, long
  dubby quarter-dotted delay slot 1, gentle warm EQ (low 0.54, mid 0.50, high 0.48) and master 0.80. Automation spans
  0..=9216 with a Master arc/ending, CHOPPER and TEXZY shared cutoff/volume arcs plus Send/GlobalSend/EffectKnob, and
  CORGY/JUNIOR/CEAZY Volume/Pan/Send/GlobalSend/EffectKnob only (no shared-tone lanes), plus one unshadowed clip
  envelope per machine on used slot 8. `Demo.drums` is an eight-pattern dusty trip-hop sidecar (no Drums device).
  Tests updated: demo count 14, name order and full-song count in `demo.rs` and `tests/demo_levels.rs`,
  `tests/drum_banks.rs` NAMES/out-of-range index 14; added six `demo.rs` Bristol structural tests (shape/patches/break
  metadata; distinct audible banks + sidecar; linked placement coverage/sections/root cycle/build/final D-minor
  resolution; automation ending 9216 + unshadowed clip envelopes; effects on and fed; patch/break resolution) and two
  `demo_levels.rs` tests (load as five-machine Song with drum bank tempo kept; full render 96 bars, 274.43 s, finite,
  strict peak 0.267 < limiter ceiling, per-bar RMS 0.0111–0.0658 > AUDIBLE_RMS, all 96 bars occupied and audible,
  overall audible). Earcheck: 274.43 s, overall RMS 0.0410, peak 0.267, brightness 0.045, no warnings; no mix tuning
  needed and no WAVs committed. Validation: `cargo nextest run --workspace` 3231 passed, 1 skipped; `cargo clippy
  --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No
  app or Xvfb started.
- [x] Task 5 complete (`58403bc7` plus this progress record): appended `Velvet Soul` at index 14 after `Bristol Rain` — 105 BPM, 96 bars (renders 219.65 s, about 3:39), six devices in lane order: DRUMS `SOUL DRUMS` on factory `Acoustic` (verified factory kit decodes and `Demo.drums` is its first 8 patterns), JUNIOR `SOUL BASS` patch `FUNK BASS`, CORGY `SOUL KEYS` patch `SOUL KEYS`, JUNIOR `SOUL STRINGS` patch `SILK STRINGS`, CEAZY `CLAVINET` patch `CLAV KEYS` and TEXZY `HORNS` patch `HORN FM`; every patch name resolves in the built-in banks. All 16 patterns/device are original Eb-major material over the cycle Eb | Ab | Eb | Bb | Cm | Ab | Bb | Eb: 16 distinct audible soul drum grooves (first 8 the sidecar: intro, main, verse, chorus, lift, break, fill, turnaround; then ride, half-time, bridge, build, peak, breakdown, outro, final crash), 16 warm melodic bass lines (verse walks, chorus syncopations and a final Eb resolve), 16 electric-piano held/broken/comping figures, 16 string beds/swells, 16 syncopated clavinet comping patterns and 16 smooth horn answers/swells. 96-bar form: Intro 0-7, Verse 1 8-23, Chorus/Hook 24-39, Verse 2 40-55, Breakdown/strings feature 56-63 (clavinet and horns out, keys rest 56-57, strings featured), Build 64-71, Final Chorus 72-87, Outro/Ending 88-95 walking Eb Cm Ab Bb into the final held Eb chord in bar 95; every bar covered, every lane uses all 16 slots, linked `ClipRef::Bank` placements throughout. Effects: drums compressor insert + room reverb send; bass compressor + drive inserts dry and centred; keys chorus insert + reverb and subtle delay sends; strings chorus insert + reverb/delay; clavinet phaser insert + reverb; horns chorus insert + reverb/delay; rack reverb slot 0, subtle eighth-note delay slot 1, gentle warm EQ (low 0.55, mid 0.50, high 0.48) and master 0.78. Automation spans 0..=9216 with a Master arc/ending, DRUMS/JUNIOR/CORGY/CEAZY Volume/Pan/Send/GlobalSend/EffectKnob lanes only (no shared-tone lanes), TEXZY shared cutoff plus its mix lanes, and one unshadowed clip envelope per machine on used slot 8. Tests updated: demo count 15, name order and full-song count in `demo.rs` and `tests/demo_levels.rs`, `tests/drum_banks.rs` NAMES/out-of-range index 15; added six `demo.rs` Velvet Soul structural tests (shape/kit/patches, distinct audible banks + sidecar equality, linked coverage/sections/root cycle/final Eb cadence, automation ending 9216 + unshadowed clip envelopes, effects on and fed, patch resolution) and two `demo_levels.rs` tests (load as six-machine Song with Acoustic kit queue and drum bank tempo kept; full render 96 bars, 219.65 s, finite, strict peak 0.272 < limiter ceiling, per-bar RMS 0.0087–0.0580 > AUDIBLE_RMS, all 96 bars occupied and audible, overall RMS 0.0253). Earcheck: 219.65 s, overall RMS 0.0253, peak 0.272, brightness 0.166, no warnings; no mix tuning needed and no WAVs committed. Validation: `cargo nextest run --workspace` 3239 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 6 complete (`cf4a0810` plus this progress record): appended `Made to Love` at index 15 after `Velvet Soul` —
  112 BPM, 96 bars (renders 205.82 s, about 3:26), six devices in lane order: DRUMS `MOTOWN DRUMS` on factory
  `Acoustic`, JUNIOR `MOTOWN BASS` patch `FUNK BASS`, CORGY `MOTOWN` patch `MOTOWN`, CEAZY `MOTOWN CLAV` patch
  `CLAV KEYS`, TEXZY `MOTOWN HORNS` patch `HORN FM` and JUNIOR `MOTOWN STRINGS` patch `SILK STRINGS`; every patch name
  resolves in the built-in banks (including the new CORGY `MOTOWN`). All 16 patterns/device are original D-major
  material over D | G | D | A | Bm | G | A | D: 16 distinct audible Motown drum grooves with tambourine-like shaker
  (first 8 the sidecar: intro, main, verse, chorus, lift, break, fill, turnaround; then ride, half-time, bridge,
  build, peak, feature breakdown with clave, outro and final crash), 16 bouncy melodic bass lines, 16 bright piano
  comping/stab/broken-chord/hook patterns, 16 syncopated clavinet comping figures, 16 bright horn stabs/swells and 16
  string beds/swells. 96-bar form: Intro 0-7, Verse 1 8-23, Chorus/Hook 24-39, Verse 2 40-55, Horn/String Feature
  56-63, Build 64-71, Final Chorus 72-87, Outro/Ending 88-95; every bar covered by linked `ClipRef::Bank` placements
  and every lane uses all 16 slots, resolving on a held D-major chord in bar 95 with a closing crash. Effects: drums
  compressor insert + room reverb send; bass compressor + drive inserts dry and centred; piano chorus insert +
  reverb; clavinet phaser insert + reverb; horns chorus insert + reverb/delay; strings chorus insert + reverb; rack
  reverb slot 0 on, subtle eighth-note delay slot 1 on, gentle brighter EQ (low 0.48, mid 0.50, high 0.56) and master
  0.78. Automation spans 0..=9216 with a Master arc/ending, DRUMS/JUNIOR/CORGY/CEAZY Volume/Pan/Send/GlobalSend/
  EffectKnob lanes (no shared-tone lanes), TEXZY shared cutoff plus its mix lanes, and one unshadowed clip envelope per
  machine on used slot 8. Tests updated: demo count 16, name order and full-song count in `demo.rs` and
  `tests/demo_levels.rs`, `tests/drum_banks.rs` NAMES/out-of-range index 16; added six `demo.rs` Made to Love
  structural tests (shape/kit/patches, distinct audible banks + sidecar equality, linked coverage/sections/root
  cycle/final D-major cadence, automation ending 9216 + unshadowed clip envelopes, effects on and fed, patch
  resolution) and two `demo_levels.rs` tests (load as six-machine Song with Acoustic kit queue and drum bank tempo
  kept; full render 96 bars, 205.82 s, finite, strict peak 0.257 < limiter ceiling, per-bar RMS 0.0079–0.0585 >
  AUDIBLE_RMS, all 96 bars occupied and audible, overall RMS 0.0246). Earcheck: 205.82 s, overall RMS 0.0246, peak
  0.257, brightness 0.216, no warnings; no mix tuning needed and no WAVs committed. Validation: `cargo nextest run
  --workspace` 3247 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt
  --check` clean; `./docs/guide/check.sh` `guide: ok`. No app or Xvfb started.
- [x] Task 7 complete (this commit, plus screenshot/progress record): updated the guide for sixteen demos while
  `38-the-corgy.md`/`20-reference.md` already matched Task 1's 41-program starter bank and five new CORGY presets —
  `01-what-it-is.md` (sixteen demo songs), `12-songs-and-demos.md` (sixteen demos; Italo Rave 130 BPM/128-bar six-device
  909/`RAVE PIANO`/`ITALO BASS`/`ITALO STRINGS`/`RAVE ORGAN`/`ITALO LEAD`; Canon in D public-domain Pachelbel 72 BPM/64-bar
  five-device `SOLO PIANO`/`VIOLINS`/`STRINGS`/`HORNS`/`CELLO`; Bristol Rain 84 BPM/96-bar five-device CHOPPER
  `boom-bap-86`/`DARK BASS`/`TRIP KEYS`/`DARK STRINGS`/`EERIE LEAD`; Velvet Soul 105 BPM/96-bar six-device `SOUL DRUMS`/
  `SOUL BASS`/`SOUL KEYS`/`SOUL STRINGS`/`CLAVINET`/`HORNS`; Made to Love 112 BPM/96-bar six-device `MOTOWN DRUMS`/
  `MOTOWN BASS`/`MOTOWN`/`MOTOWN CLAV`/`MOTOWN HORNS`/`MOTOWN STRINGS`; all nine full songs load whole rack/timeline as
  `New song` + `SONG` source, sketches load into the selected machine, drum machine loads drum bank, PolySampler whole-rack
  list) and `22-the-drum-machine.md` (sixteen demo names). `docs/guide/check.sh` Phase 69 pins now require sixteen demos,
  all nine full-song names, the five new song facts, 96/64-bar timelines, all nine load sentences, the PolySampler
  whole-rack list, the 41-program starter bank and five presets, with `gone` guards for the retired seven/eight/nine/ten/
  eleven-demo counts and the retired four-song wording. `EAR_TESTING.md` lists sixteen demos, five new song rows, the five
  new WAV names (`italo-rave-song.wav`, `canon-in-d-song.wav`, `bristol-rain-song.wav`, `velvet-soul-song.wav`,
  `made-to-love-song.wav`), thirty WAVs total (21 sketch + 9 arranged) and the full-song pin narrative. `README.md` and
  `.agents/skills/takkaacid-song/SKILL.md` reach sixteen demos and the new songs/presets. Retook
  `docs/guide/src/img/banks-card.png` on a fresh `Xvfb :173 -screen 0 2000x1400x24` (`getdisplaygeometry` `2000 1400`,
  window `1960x1340`) with fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-69-16-banks`, `WINIT_X11_SCALE_FACTOR=2`
  software GL; the image shows all sixteen DEMO rows ending in Made to Love. Updated `img/README.md` with the phase-69.05
  session bullet, the banks-card row and the phase-6 pointer. The debug app and `Xvfb :173` were killed by exact PID and
  `pgrep -a takka-acid; pgrep -a Xvfb` printed nothing. Validation: `cd rust && cargo nextest run --workspace` 3247 passed,
  1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean;
  `./docs/guide/check.sh` `guide: ok`. No generated WAVs or temporary files are tracked. Independent read-only branch
  review across 69.04/69.05 is pending for the supervisor to dispatch.
- [x] Independent read-only branch review findings applied (`8b261ae6` plus this progress record):
  - **P1 CORGY/CEAZY preset envelopes.** `corgy_banks::fill_if_silent_with` and `ceazy_banks::fill_if_silent_with`
    now compare the device's `amp_env` against the current patch's clamped seed before resolving and restore the old
    `amp_env` only when it was moved (`moved`). A fresh or otherwise unmoved box now takes the resolved preset's
    `amp_env` seed; moved boxes still survive save/load. Function docs and `state::set_corgy_patch`/`set_ceazy_patch`
    docs updated. Regression tests: `tests/corgy_banks.rs::resolving_a_wanted_corgy_voice_from_an_unmoved_state_seeds_its_amp_env`,
    `tests/ceazy_banks.rs::resolving_a_wanted_ceazy_voice_from_an_unmoved_state_seeds_its_amp_env`, and
    `tests/demo_levels.rs::every_full_song_corgy_and_ceazy_device_seeds_the_resolved_preset_amp_env` (loads every
    full-song demo and asserts each CORGY/CEAZY device after `fill_if_silent_with` matches its resolved patch's
    clamped `amp_env`; exhaustive `DeviceKind` match with no `_` arm). Existing moved-amp-env tests still pass.
  - **P1 stale `corgy_banks/CREDITS.md`.** Updated to 41 programs and lists all nine added presets (`SITAR`, `TABLA BAY`,
    `TABLA DAY`, `TANPURA`, `RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS`, `MOTOWN`); the credit test now pins
    `"41 programs"` and those nine names so it cannot drift.
  - **P2 stale comments.** `ui/banks.rs` now says sixteen names/demos, `demo_render.rs` says the seven sketches (not
    seven demos), and `demo.rs`'s Bristol Rain comment now says the bass waits four bars and its voicings are
    four-note; searched the touched files for other stale nine/eight/seven demo counts.
  - **P2 Pan automation domain.** `automation::apply_strip_routing` now maps the `0..=1` lane value to strip pan
    `-1..=1` (`value * 2.0 - 1.0`), and `read_base` maps strip pan back to `0..=1` (`(pan + 1.0) * 0.5`). Added
    `tests/automation.rs::a_pan_lane_maps_between_its_zero_to_one_domain_and_the_strip_pan` (centre strip reads 0.5,
    a 0.5 lane overrides to 0.0) while the existing `1.0 -> 1.0` catalogue test still passes; all Feeling Love/Stay
    pins and every demo render test still pass.
  - **P2 CORGY/CEAZY preset render gap.** Added
    `tests/corgy_banks.rs::every_takka_corgy_voice_renders_non_silent_at_c4` rendering all 41 `takka_names()` presets
    through `CorgyMachine` on `corgy_samples::bank(48_000.0)` for 48,000 samples at C4 and asserting peak > 1e-4; all
    41 pass. CEAZY already has
    `tests/ceazy_patches.rs::takka_voices_span_the_ceazy_timbre_and_are_non_silent` rendering all 32 `takka_names()`
    voices on `CeazyMachine`, so no duplicate was added.
  - **Decision — full-song render tests stay separate.** The nine full-song render blocks were deliberately not
    merged into one sequential test: separate nextest tests run in parallel (the full `demo_levels` render set finishes
    in ~25 s instead of serialising every full song) and a failure names the affected song directly.
  - **Earcheck after fixes** (`cargo run --release -p acid-app --example earcheck-demos`): all nine full songs had
    no silent-bar or limiter-ceiling warnings and unchanged durations; sketches unchanged. Full-song measurements:
    Feeling Love 305.49 s peak 0.891 RMS 0.1154 per-bar RMS 0.0464–0.1655; Stay 221.70 s peak 0.473 RMS 0.0541
    per-bar 0.0099–0.0922; Bookem 221.01 s peak 0.464 RMS 0.0520 per-bar 0.0044–0.0995; Tabla Trance 232.79 s
    peak 0.339 RMS 0.0338 per-bar 0.0059–0.0604; Italo Rave 236.89 s peak 0.546 RMS 0.0565 per-bar 0.0132–0.0981;
    Canon in D 213.33 s peak 0.829 RMS 0.1125 per-bar 0.0178–0.2197; Bristol Rain 274.43 s peak 0.479 RMS 0.0732
    per-bar 0.0172–0.1086; Velvet Soul 219.65 s peak 0.467 RMS 0.0473 per-bar 0.0153–0.0875; Made to Love 205.82 s
    peak 0.480 RMS 0.0434 per-bar 0.0140–0.0869. Peaks rose where CORGY/CEAZY now use their preset envelopes
    (Canon in D and Feeling Love highest) but every bar stays above `AUDIBLE_RMS` and below the 0.98 limiter ceiling;
    no demo data tuning was needed. No app/Xvfb was launched; `pgrep` showed none.
  - **Gates:** `cargo nextest run --workspace` 3252 passed, 1 skipped; `cargo clippy --workspace --all-targets --
    -D warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` `guide: ok`.
