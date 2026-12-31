# Seven original demos as full arranged songs, plus browser paging and filtering

## Intent

The nine newer demos show what takka-acid can do: full racks, sixteen one-bar patterns per machine, timelines,
effects, automation and clip envelopes. The seven demos that shipped first are still single-machine sketches:
one 303 patch, eight patterns and no timeline. The player wants those seven kept as familiar starting points but
grown into complete arranged songs — genre-appropriate structures, interesting and distinct chords, the expanded
instrument library, dual 303s on the acid songs, a blues band with harmonica and guitar, a conventional rock song,
a huge effects-swept drop, and plenty of automation.

The player also wants the browsers easier to use: paging for the `BANKS` list, and a text filter for the
patch/bank browser card. The existing synth patch card already pages via `PREV`/`NEXT`; the `BANKS` card already
has a search field. Each card gets the counterpart it lacks, consistent with the other.

Nobody depends on the old sketch behaviour, so this round can retire the sketch-only demo path rather than keep a
duplicated second loader.

## Goals

- Convert **Slow Acid, Hard Techno Acid, Blues, Rock, Funk, Acid Jazz, Fast Acid** (demo indexes 0–6, names and
  order unchanged) into full-rack arranged songs, like the nine newer demos.
- Keep each old demo's **basic start**: its original line, original fill and patch character become the first Acid
  device's `A1–A8` patterns; its original eight-groove drum bank becomes the Drums device's `A1–A8` patterns.
  Normalise all old patches' `TUNING` to `0.5` (A440) so added pitched instruments sit in tune with them; keep
  waveform/filter/envelope/volume character, tempo and shuffle.
- Each old demo gains **`B1–B8` patterns** for every device, 5–6 devices where the genre wants them, effects/mix,
  a full timeline, automation and clip envelopes, with all sixteen bank slots used somewhere.
- Give each song a genre-shaped structure and distinct harmonic identity (below).
- Give all electronic songs effect-led automation and restrained volume (the existing automation contract), with a
  slow filter/drive build, quirky lines and two 303s running at once on the acid songs; a huge breakdown / effects
  sweep / massive drum drop and return in **Hard Techno Acid** (and a big final drop on **Fast Acid**).
- Give **Blues** a real band and solos: FM harmonica, FM guitar, bass, drums and organ, over a 12-bar blues.
- Give **Rock** a conventional intro–verse–pre-chorus–chorus–verse–pre-chorus–chorus–solo–bridge–final-chorus–outro
  song structure.
- All sixteen demos become full-rack arranged songs. All demo rows load the whole rack and timeline from every face
  (including `DRUMS` and `PolySampler`); remove the sketch-only route, `drum_banks`/`load_drum_bank` path and the
  per-demo sidecar drum field rather than leave dead code. The first eight Drums patterns are still the old drum
  grooves, now inside the song's Drums device.
- Add `PREV`/`NEXT` paging (with page readout, wheel still working) to the `BANKS` card; add a text filter field to
  the shared patch/bank card that narrows voices and bank-menu rows, resets paging, and shows `NOTHING MATCHES` when
  empty.
- Update tests, guide, `EAR_TESTING.md`, README, check pins, song skill and screenshots (new `BANKS` pager and patch
  card filter are visible).

## Non-goals

- No audio-engine, automation-engine, save-file/`SAVE_VERSION`, MIDI, performance or device-catalogue changes.
- No new sample downloads or third-party recordings; use existing built-in banks/presets, and only add an original
  built-in preset if a needed sound is genuinely absent (the FM factory banks already contain guitars and a
  harmonica; the other sounds come from CORGY/JUNIOR/CEAZY/TEXZY/DRUMS factories). Any preset addition follows the
  existing bank-count/docs/CREDITS/check-pin rules.
- No new demo names, list positions or total demo count; keep the sixteen demos at indexes 0–15.
- Do not change the nine newer arranged songs except where shared test/documentation updates require it.
- No UI redesign beyond the explicit pager and filter; no font glyphs; no new dialog; no save format change.

## Constraints

- Follow `AGENTS.md`: catalogue enums exhaustive; no hand-kept second lists; no locks/allocations on audio path;
  `egui::Id` is behaviour; one test harness; guide updated before push; screenshots whenever visible content changes.
- Song data lives in `rust/crates/acid-app/src/demo.rs` (facade) and one file per song under `rust/crates/acid-app/src/demo/<song>.rs`, with shared builders in `rust/crates/acid-app/src/demo/authoring.rs`; all full songs use 16 one-bar patterns per device, all
  bank slots used, every bar audible, strict peak below the limiter ceiling, all harmonic lanes aligned per bar.
- Automation must pass the existing full-song contract: Master `0.78..=0.96` and range `<= 0.16`; track Volume
  `<= 0.12` (drums/break no Volume or `<= 0.05`); no clip Volume `> 0.08`; at least four non-volume lanes with range
  `>= 0.20`; at least one reverb/global-send sweep `>= 0.25`; every track has automation.
- Patches named by a demo must resolve in built-in banks at render time (`demo_render::resolve_demo_devices`).
  FM factory banks (`vrc1a2` Guitars & Basses, `vrc2b` Flutes & Leads with `Harmonica`) are bundled and usable from
  the demo document by bank key/voice name.
- The demo count stays sixteen and the first seven rows keep their names and order.

## Approaches considered

**A — Full conversion (chosen).** All sixteen demos are full-rack arranged songs. The seven old rows keep their
names/order and their original lines and grooves as opening `A1–A8`; every device gets `B1–B8`; the sketch-only
loader and sidecar drum-bank path are retired. Most coherent result, one loader and one song format; costs the old
single-machine shorthand, which no one depends on now.

**B — Keep sketches and add separate arranged versions.** Preserves one-machine demos but grows the card to 23
rows, needs a second set of names and two loading paths. Rejected: duplicates content and contradicts "no need to
keep anything in vanilla state".

**C — Staged conversion.** Ship the three flagship songs first and defer the rest. Lower single-step risk but does
not deliver the requested complete original set. Rejected.

The player approved A and added the browser paging/filter request.

## Song plans

Every old Acid device keeps its original line/fill as slots 0–7 (`A1–A8`) and uses slots 8–15 (`B1–B8`) for new
patterns; every new device also gets sixteen distinct audible one-bar patterns (A1–A8 starting set + B1–B8
variations) and all sixteen slots are arranged somewhere. All patterns / harmonic devices align chords per bar
(the Feeling Love lesson). Tuning normalised to 0.5 on every old Acid patch. Each song gets `saved_device`s with
effects/mix, full-length song automation, unshadowed clip envelopes and restrained volume as above.

### 1. Slow Acid — A minor / A Dorian, 118 BPM, 16th grid, 128 bars (~4:20)

- **Chords:** `Am9 | Fmaj7 | Dm9 | Em7` (four-bar cycle; distinct from every other demo).
- **Devices:** 1 ACID `SLOW ACID` (original saw patch/line, A1–A8 original eight variations, B1–B8 quirky
  octave/slide/pickup/fill lines); 2 ACID `ACID ECHO` (second 303, square/saw, high quirky counterline/answers and
  fills, running alongside device 1 in builds/drops); 3 JUNIOR `AMBIENT PAD` (`ROUND PAD` or `WARM PAD`, held/open
  four-note voicings over the progression); 4 CORGY `ELECTRIC KEYS` (`RHODES EP`/`TINE KEYS`, chords, sparse stabs
  and arp figures); 5 DRUMS `SLOW DRUMS` (909 kit, original eight grooves in A1–A8, B1–B8 lifts, rolls, kick-only
  breakdown, half-time, tom fills, crash ending).
- **Form (128):** Intro 0–7 · Groove 1 8–23 · Build 1 24–31 · Drop 1 32–47 · Breakdown 48–55 · Build 2 56–63 ·
  Drop 2 64–79 · Bridge 80–95 · Final build 96–103 · Final drop 104–119 · Outro 120–127.
- **Automation:** slow long cutoff/resonance/envmod/decay build across the whole song on both 303s (starts dark,
  opens through each build to final drop), drive/tone and delay/reverb sends on both, pad chorus depth/rate and
  reverb swells, keys chorus/tremolo and sends, drum compressor/shares/reverb wash, rack reverb SIZE/DAMP and
  delay FDBK/TONE sweeps, drop-end filter/reverb swells; master gentle. Drop-end tom/snare fills.

### 2. Hard Techno Acid — E Phrygian, 142 BPM, 16th grid, 128 bars (~3:36)

- **Chords:** `Em7 | Fmaj7 | Cmaj7 | Dm9` (dark Phrygian techno cycle).
- **Devices:** 1 ACID `HARD ACID` (original chug patch/line A1–A8, B1–B8 offbeat/roll/octave/fill patterns);
  2 ACID `ACID SCREAM` (second 303 high resonant quirky scream/counterline, sparse in grooves, active in builds and
  drops); 3 DRUMS `TECHNO DRUMS` (909 kit, original eight grooves A1–A8, B1–B8 pedal hats, rolls, clap/snare
  layers, tom fills, crash, big breakdown roll); 4 CEAZY `DARK ORGAN` (`FULL ORGAN`/`SOFT ORGAN` or `GRIT BASS`
  for dark chord stabs/held swells); 5 JUNIOR `DARK PAD` (`PULSE PAD` or `DARK CHOIR`, long chord swells and
  breakdown bed); 6 TEXZY `SUB BASS` (`SUB BASS`, low-end weight entering with drops and breakdown tension).
- **Form (128):** Intro 0–7 · Chug 8–23 · Build 1 24–31 · Drop 1 32–47 · **Huge Breakdown/Build 48–63** ·
  **Drop 2 (massive return) 64–79** · Groove/Bridge 80–95 · Build 3 96–103 · Final Drop 104–119 · Outro 120–127.
- **The huge drop:** breakdown 48–63 strips to sub/kick/rim and a long snare roll while the automation sweeps
  rack reverb SIZE/DAMP, delay FDBK, phaser/chorus depth, both 303 filters and drum drive/sends; a riser of
  filter/feedback + tom/snare roll lands on bar 64 with all six machines, open filters, crash, sub bass and
  layered drums — the "slam back in with massive sounds". Final drop repeats at a tighter scale.
- **Automation:** slow dual-303 filter/resonance/envmod/drive build over the song, huge breakdown sweeps, drop
  lifts, drum fills at ends, master gentle and volume restrained.

### 3. Blues — A blues, 92 BPM, 16th grid with swing 0.35, 96 bars (~4:10)

- **Chords:** 12-bar blues in A, coloured dominants: `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7`
  (turnaround E7; distinct 12-bar form). All harmonic lanes follow the 12-bar cycle per bar.
- **Devices:** 1 ACID `BLUES LEAD` (original square blues patch/line A1–A8, B1–B8 fills/answers/solo-style slides,
  tuning 0.5); 2 FM `HARMONICA` (bundled `vrc2b` Flutes & Leads `Harmonica` voice; draw/comp licks A1–A8 and a
  full 12-bar solo + trade licks B1–B8); 3 FM `GUITAR` (bundled `vrc1a2` Guitars & Basses guitar voice chosen
  from its real parsed names; rhythm comping/strums A1–A8, fills and lead/turnaround B1–B8); 4 CORGY `UPRIGHT
  BASS` (`FRETLESS`/bass preset, walking blues bass A1–A8 + B1–B8); 5 DRUMS `BLUES DRUMS` (Acoustic kit, original
  shuffle grooves in A1–A8, B1–B8 ride/brush variations, shuffles, fills, breaks, crashes); 6 CEAZY/CORGY
  `BLUES ORGAN` (`SOFT ORGAN`/`HOUSE ORG`, comping stabs and pads).
- **Form (96 = 8×12 bars):** Intro 12 · Head/Verse 12 · **Harmonica solo 12** · **Guitar solo 12** · Breakdown/organ
  feature 12 · Harp–guitar trade 12 · Final head 12 · Outro/turnaround 12.
- **Automation:** harmonica/guitar delay and reverb sends, guitar drive/tone and solo boosts, organ chorus/rotary
  depth, acid filter/drive movement, drum compressor/sends; rack reverb/delay sweeps at the breakdown/solos;
  restrained volume; blues fills at solo/section ends.

### 4. Rock — E minor, 126 BPM, 16th grid, 136 bars (~4:19)

- **Chords:** Verse `Em | G | C | D`; Pre-chorus `Am | C | D | B7`; Chorus `G | D | Em | C`; Solo/Bridge
  `Am | Em | C | D`; every harmonic device aligned per bar.
- **Devices:** 1 ACID `ROCK BASS` (original square root/fifth rock-bass line/patch A1–A8, B1–B8 variations and
  fills); 2 FM `RHYTHM GUITAR` (FM factory guitar voice + Drive/Shaper insert, power-chord/strum patterns A1–A8,
  verse/chorus/bridge variants B1–B8); 3 FM `LEAD GUITAR` (second FM guitar voice + drive/delay/reverb, melody
  and solo patterns A1–B8); 4 DRUMS `ROCK DRUMS` (Acoustic kit, original backbeat grooves A1–A8, B1–B8 verse ride,
  pre-chorus build, fills, crash, half-time bridge, tom rolls); 5 JUNIOR `ROCK ORGAN` (`WARM ORGAN`/`BRASS HALL`,
  chord pads/stabs); 6 CORGY `ROCK KEYS` (`SOLO PIANO` or `STRINGS`/`BRASS` for chorus lifts).
- **Form (136):** Intro 8 · Verse 1 16 · Pre-chorus 1 8 · Chorus 1 16 · Verse 2 16 · Pre-chorus 2 8 · Chorus 2 16
  · **Guitar solo 16** · Bridge 8 · Final chorus 16 · Outro 8. Conventional song arc.
- **Automation:** guitar drive/tone and delay/reverb sends, lead-guitar solo boost/filter, rhythm-guitar chorus,
  organ chorus, bass cutoff/drive, drum compressor/sends, rack reverb/delay sweeps; restrained volume; fills at
  section ends; no electronic trap excesses.

### 5. Funk — E Dorian, 104 BPM, 16th grid with swing 0.12, 112 bars (~4:18)

- **Chords:** `Em9 | A13 | Dmaj9 | B7#9` (E Dorian/bluesy 4-bar cycle; distinct).
- **Devices:** 1 ACID `FUNK ACID` (original E/G/B ghost line/patch A1–A8, B1–B8 quirky synth-funk lead/answers);
  2 CORGY `FUNK BASS` (`SLAP BASS` or `PICK BASS`, ghost/slap/octave lines A1–B8); 3 DRUMS `FUNK DRUMS`
  (Acoustic kit, original syncopated kick/hat/clave grooves A1–A8, B1–B8 ghost snares, open hats, congas, fills);
  4 CEAZY `CLAVINET` (`CLAV KEYS`, percussive chord comping, stabs and solo B1–B8); 5 CORGY `RHODES` (`RHODES EP`,
  warm comping/rhythm chords); 6 CORGY `HORNS` (`BRASS STAB`/`TENOR SAX`, horn stabs and answers).
- **Form (112):** Intro groove 8 · Verse 1 16 · Hook 1 16 · Percussion breakdown 8 · Clav/synth solo 8 · Verse 2
  16 · Hook 2 16 · Bridge/turnaround 8 · Final hook 16.
- **Automation:** clav phaser/RATE-DEPTH-FDBK and drive, Rhodes chorus depth/rate and sends, horn reverb/delay
  sends and swells, bass drive/compressor, acid filter/drive, drum compressor/sends, rack reverb/delay sweeps;
  restrained volume; fills at section ends.

### 6. Acid Jazz — A minor jazz, 140 BPM, EighthTriplet grid (12 steps), 112 bars (~3:12)

- **Chords:** 8-bar jazz form: `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9`.
- **Devices:** 1 ACID `JAZZ ACID` (original walking triplet square line/patch A1–A8, B1–B8 solo/comping answers,
  tuning 0.5); 2 CORGY `JAZZ PIANO` (`SOLO PIANO`, comping voicings/strums + solo patterns); 3 CORGY `TENOR SAX`
  (`TENOR SAX`, head melody, solo and answers); 4 CORGY `JAZZ BASS` (`FRETLESS`, walking bass A1–B8); 5 DRUMS
  `JAZZ DRUMS` (Acoustic kit, original ride/brush triplet grooves A1–A8, B1–B8 comping, brushes, fills); 6 CORGY
  `VIBES` (`VIBES`, comping and colour figures).
- **Form (112):** Intro 8 · Head 1 16 · Sax solo 16 · Piano solo 16 · Head 2 16 · Breakdown 8 · Trade 8 · Final
  head 16 · Outro 8.
- **Automation:** Rhodes/piano chorus/tremolo and sends, sax delay/reverb sends and swells, vibes tremolo/pan,
  acid cutoff/resonance/drive slow sweep, bass compressor/drive, drum sends, rack reverb/delay sweeps; gentle
  master and restrained volume; no electronic drop excess, fills at section edges.

### 7. Fast Acid — E minor (uplifting), 152 BPM, 32nd grid, 160 bars (~4:13)

- **Chords:** `Em9 | Cmaj7 | G6 | Dsus4` (uplifting E-minor cycle; distinct from Hard Techno's Phrygian set).
- **Devices:** 1 ACID `FAST ACID` (original 32nd line/patch, A1–A8 original variations, B1–B8 rolls, octave,
  stabs, sparse breakdown and fills, tuning 0.5); 2 ACID `FAST COUNTER` (second 303 high quirky counterline,
  offbeat/32nd answers, active in builds/drops); 3 DRUMS `FAST DRUMS` (909 kit, original eight grooves A1–A8,
  B1–B8 32nd hat rolls, claps, kicks, half-time break, tom fills, crash); 4 TEXZY `TRANCE STABS` (`DIGI PLUCK`/
  `WIRE LEAD`/`DIGI LEAD`, chord stabs/arp/lead lines); 5 JUNIOR `TRANCE PAD` (`PULSE PAD`/`SILK STRINGS`, chord
  pads/swells); optional 6 CEAZY `TRANCE ORGAN` (`FULL ORGAN`/`SOFT ORGAN`, chord stabs/lift).
- **Form (160):** Intro 0–7 · Groove 1 8–23 · Build 1 24–31 · Drop 1 32–47 · Breakdown 1 48–55 · Build 2 56–63 ·
  Drop 2 64–79 · Groove 2 80–95 · Breakdown 2/Bridge 96–111 · Build 3 112–119 · Final Drop 120–151 (32 bars,
  layered) · Outro 152–159.
- **Automation:** slow long filter/drive build on both 303s, delayed/reverb feedback sweeps, pad chorus/phaser
  sweeps, organ/key sends, drum drive/compressor, rack reverb SIZE/DAMP and delay FDBK/TONE sweeps; huge final
  drop with drop-end rolls/tom fills; restrained master/volume.

## Browser changes

### BANKS card paging

- The `BANKS` card already has a search field, chips, wheel scrolling and a scroll thumb. Add explicit `PREV` and
  `NEXT` page keys and a `PAGE n / m` readout in the band/footer, using the existing shared paging arithmetic
  (`page_count`, `page_of`, `page_start`, `turn_page`) and the same visual style as the patch card.
- The page window is the band's visible row count; `PREV`/`NEXT` move `top` by a page, clamped to the list; wheel
  scrolling still moves `top` as today; the thumb still reflects the visible window. `top` resets to the first page
  when search or chip changes, and re-clamps after delete exactly as today.
- One pager per list; when the list has one page the keys are disabled/inert (or drawn dimmed) and the readout says
  `PAGE 1 / 1`. Empty/search/empty states remain `NOTHING MATCHES` / chip empty lines.
- Update `Banks`/`paint`/`card_rects` layout for the pager row, preserve all existing `egui::Id`s (`banks-search`,
  `banks-filter-*`, row ids, save strip ids) and add ids for pager (`banks-prev`, `banks-next`).

### Patch/bank card text filter

- Add a search/filter text field to `PatchCardState` (default empty; forgotten when card closes, like existing
  page state) and paint it in `patch_card` between the title/bank row and the voice rows, using the same hint
  `"search"` and shared text edit style as the BANKS card; id `patch-filter` / scope-derived per card.
- Typing filters the **selected bank's** voice list case-insensitively by substring and narrows the bank-menu list by
  bank title; it is not a cross-bank voice search. The bank selector remains the way to change which bank's voices
  are listed. The bank selector itself still shows the current bank. When the filter changes, reset voice `scroll`
  and `bank_scroll` to the top of the filtered list. Paging/readout (`PREV`/`NEXT`, `PAGE n / m`) counts the filtered
  rows; clearing restores the full list; no matches draws `NOTHING MATCHES` in the voice area and in the bank menu.
- The bank dropdown keeps its existing paging keys; its page readout and `PREV`/`NEXT` operate on the filtered
  bank list. Same keyboard focus/text edit behaviour as BANKS search (typing does not trigger panel shortcuts
  while the field has focus). The filter row sits above the voice list and above the bank menu (the bank menu
  starts below it), so the field stays usable while the menu is open.
- Update the shared card layout (`card_rect`, `card_rows`/related constants) so the filter row does not overlap
  rows/buttons; all synth panels that share `PatchCardState` get the filter automatically, and the CHOPPER
  `BREAK BANKS` picker shares the same `PatchCardState`/`patch_card` so it gets the filter too (matching break names
  and break genres; update its tests and guide wording). The SAMPLER/PolySampler `PATCH` card keeps its own
  layout and row count: only the shared synth/break `patch_card` reserves the filter row (parameterise the layout
  helper or add a filter-aware variant; do not shrink the sampler card's rows). No new per-synth copy.
- Tests: pure helper for filtered voice/bank lists and page counts; live egui tests through the real panel/card for
  typing, page keys, resetting on filter change, empty message and clearing; BANKS paging live tests through
  `draw_panel`/card; break-picker filter tests. Update existing tests that assert patch-card geometry/row count/ids
  and BANKS layout.

## Migration and cleanup

- `Demo` becomes `{ name, state }` (all full songs). `Demo::route`, `DemoRoute`, `Demo::is_full_song` (if no longer
  needed), `Demo.drums`, `demo::drum_banks`, `load_drum_bank`, `apply_drum_bank`, `demo_drum_swing`, and the old
  sketch-only render helpers (`render_line`, `render_drums`, `render_together`, and their earcheck WAV loops) are
  removed or reduced to what full-song tests still use. `main`'s `LoadDemo` always loads the whole rack/timeline;
  `Banks.full_demos` and sketch guard text are removed; all demo rows guard as replacing the session.
- `tests/demo_levels.rs`: test all sixteen full-song renders for per-bar audibility, finite samples and strict
  peak below limiter ceiling; remove the old sketch three-take/level pin tests (or retain shared level checks only
  where meaningful for full songs). `tests/drum_banks.rs`: replace/remove sketch drum-bank tests; assert the
  original grooves are present in each song's Drums device A1–A8 via per-song data tests. `tests/songs_live.rs`
  update route/guard tests for all-full demos. `demo` tests (`src/demo/<song>.rs` and `src/demo/contract_tests.rs`): replace sketch bank/song tests with full-song
  per-song tests (16 distinct audible patterns/device, all slots used, arrangement coverage, harmonic alignment,
  endings, automation contract, clip envelopes, effects fed); update cross-song contract full_songs count to 16
  and extend drop-fill test to new dance/electronic drops.
- `main.rs`/`ui/banks.rs` docs/comments updated for all-full demos and new pager/filter behavior.
- Guide pages updated: `12-songs-and-demos.md` (all sixteen described as arranged songs with keys/structures/
  chords/instruments/solos/drop; all rows whole-rack from any face; no sketch paths; paging/search/filter),
  `05-the-three-cards.md`, `04-the-face.md`, `03-first-sound.md`, `01-what-it-is.md`, `22-the-drum-machine.md`,
  `27-the-poly-sampler.md`, `README.md`, `EAR_TESTING.md`, `docs/guide/check.sh` pins/gone guards,
  `.agents/skills/takkaacid-song/SKILL.md`.
- Screenshots: retake `banks-card.png` (pager row) and any guide image showing the patch/bank card (patch filter
  row), updating `docs/guide/src/img/README.md` with state/commands; follow AGENTS.md Xvfb/display-size rules and
  kill exact app/Xvfb PIDs.

## Tests and gates

- Per-song data tests for all seven new arranged songs (BPM/grid/shuffle/key/device roster/patch resolution/16
  patterns distinct+audible/all slots used/arrangement coverage/harmonic alignment per bar/ending/effects/
  automation/clip envelopes/drop fills).
- Cross-song full-song automation contract applies to 16 songs; drop fills cover Slow Acid, Hard Techno Acid and
  Fast Acid plus existing dance songs.
- Render all 16 full songs through `demo_render`/`tests/demo_levels.rs`: every bar above `AUDIBLE_RMS`, finite,
  strict peak `< limiter::CEILING`.
- Browser tests for paging/filter pure helpers + live frames, IDs and focus behavior.
- Full gates: `cd rust && cargo nextest run --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
  cargo fmt --check`, from root `./docs/guide/check.sh`. Guide pins updated for new demo descriptions and browser
  controls.
- Earcheck `cargo run --release -p acid-app --example earcheck-demos` (or the updated example) renders one WAV per
  full song for listening; do not commit WAVs.

## Resolved builder-check questions

A fresh builder-check read the design and raised five questions; all were settled here:

1. **First run / `demo::seed()`:** keep a simple single-303 starter for first run and `NEW` (aligned with
   `persist::new_song()`) so `03-first-sound.md`'s "a line that already plays" one-machine face stays true; do not
   seed the full Slow Acid rack. `demo::seed()` uses that starter state (named `New song`), not demo index 0.
   Update `03-first-sound.md` / `01-what-it-is.md` and the first-run tests if any wording names Slow Acid.
2. **CHOPPER `BREAK BANKS` picker:** shares `PatchCardState`/`patch_card`, so it receives the filter too; match
   break names and break genres; update break-picker tests and guide wording.
3. **Patch filter scope:** selected bank's voices + bank titles (not global cross-bank voice search); filter row
   stays above the bank menu, and menu geometry starts below it; `NOTHING MATCHES` in both empty states.
4. **Swing is per device:** a swinging song (Blues 0.35, Funk 0.12) sets its swing on every device's `swing`
   field, so the whole band shares the feel rather than the rhythm section swinging against straight synths.
5. **Sampler/PolySampler `PATCH` card:** keeps its own layout and row count; only the shared synth/break
   `patch_card` reserves a filter row (parameterise the layout helper or add a filter-aware variant).

## What is left to the builder

- Exact per-song pattern tables, voicings, lane forms, effects choices, automation curves and clip envelopes,
  following the existing full-song helpers and tests.
- Exact FM factory bank key/voice names for Harmonica/Guitar (verify by resolving against `fm_banks` before writing
  tests; bank keys/titles and voice names must resolve in `resolve_demo_devices`).
- Layout geometry for the BANKS pager row and patch-card filter row (follow existing `card_rects`/`card_rows`
  helpers and screenshot/guide measurements).
- Split into ordered implementation plans/tasks (likely: demo data for old songs in 2–3 tasks, retirement/cleanup
  + tests, browser paging/filter tasks, docs/screenshots, full gates, independent review).

## Approval

Approach A and the browser changes above are written up here for the player's approval. Once approved, this moves
to the implementation plans under `plans/phase 69/`.
