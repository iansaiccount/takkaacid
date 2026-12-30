# Phase 69 — Feeling Love and a song-creation skill Implementation Plan

**Goal:** Add a full-rack arranged demo song named **Feeling Love** based on "I Feel Love" — with multiple synths, a
drum machine, effects, banks of one-bar patterns, a timeline arrangement and automation — without disturbing the seven
single-machine demo sketches; update the book; and record the repeatable process in a project skill for future classic
demo songs.

**Architecture:** A `Demo` already carries a `SavedState`; the seven old demos just happen to carry one device and an
empty arrangement. Feeling Love uses the same `Demo` shape with a multi-device `SavedState`, populated banks, mix/effect
slots, an `Arrangement` and automation lanes. `Demo::is_full_song` (derived from whether the state has an arrangement)
lets `main` load a full-song demo through `Rack::replace_from_saved`, while old demos and drum-machine loads keep their
current behaviour. `demo_render` gains an arranged-song render path for ear checking and level audibility tests.

**Tech Stack:** Rust, `acid-app`/`acid-core`, `acid_core::pattern::{Pattern, Step, Note}`, `acid_app::arrangement`,
`acid_app::automation`, egui/eframe only where existing demo UI is exercised, cargo nextest, mdBook guide.

## Global Constraints

- No new device kind, effect kind, UI control, layout change, save-file field or `SAVE_VERSION` bump: Feeling Love is
  made from the existing catalogue and existing `SavedState` shape.
- No `_` arm on a catalogue enum; no hand-kept second list of device/effect/pattern names; patch and bank names come
  from the existing catalogues.
- The seven existing demos keep their names, order, patterns, patches, drum banks and level pins. Adding Feeling Love must
  not move their indexes.
- Every placed pattern and every drum groove in Feeling Love must be audible; every automation target must be valid and
  every bank/pattern referenced by the arrangement must exist.
- No external audio recordings, samples, lyrics or downloaded assets are added. The song is authored as patterns,
  notes, patch choices, effects and automation inside the repository.
- Copyright clearance is the player's responsibility; provenance is noted in code/docs as an original interpretation.
- No new `pub fn` without a caller (tests count).
- Gates: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` from the root.
- If the app or Xvfb is launched for a check, kill the exact processes before reporting done.

## Approaches considered

1. **Extend `Demo` with full-song states while keeping the seven sketches unchanged (chosen).** The save format already
   contains everything a full song needs (`devices`, `global`, `performance`, `arrangement`); the only missing seam is
   demo loading and rendering. Old demo tests/levels remain valid and the card still lists one read-only demo family.
2. **Turn all demos into full songs.** Cleaner model long-term, but it rewrites seven level-pinned demo fixtures, docs and
   tests for no player-facing gain in this round. Rejected.
3. **Ship Feeling Love as a bundled song file/import.** Avoids changing the demo model, but makes the demo a file-like
   object, needs lookup/read-only handling and does not appear in the built-in `DEMOS` list without extra plumbing.
   Rejected.

## Design

### Demo model and loading

- Keep `Demo { name, state, drums }` and append `feeling_love()` to `demo::songs()` so the first seven indexes stay
  unchanged.
- Add `Demo::is_full_song(&self) -> bool`, true when `state.arrangement` has tracks (the single-machine sketches have
  none). The full-song demo also supplies its eight drum patterns in `drums`, built from the same array as its `Drums`
  device bank so `drum_banks()` and drum-machine demo loads continue to work.
- In `main`'s `Request::LoadDemo` handling:
  - On a `Drums` device: keep the existing behaviour — load the demo's drum bank into that machine; this matches the
    card's `grid` guard.
  - On every other device: if the demo is a full song, replace the whole rack with `rack.replace_from_saved(&demo.state)`
  - On every other device: if the demo is a full song, `Demo::load_into` replaces the whole rack from `demo.state`
    and selects `PlaybackSource::Song`, so the arrangement is what `PLAY` runs; `main` closes the device card, adopts
    and clears panel state as a new unsaved song, loads wanted kits, resets the song runtime through
    `after_document_load`, and keeps the existing "New song" naming and dirty flag. Old demos keep the existing
    single-device `apply_saved` path.
- `load_drum_bank` uses the Drums device's shuffle when the demo has one, falling back to the old `devices[0].swing` so
  the existing demos are byte-for-byte unchanged.

### Feeling Love musical blueprint

- Tempo **126 BPM**, 16 bars, C minor, four-on-the-floor disco feel, 4/4; original patterns in the style/spirit of the
  record, not a transcription.
- Rack, in timeline lane order:
  1. **ACID — `BASS PULSE`**: saw/square pulse bass, 16th-note driving pattern with octave/slide/accent movement;
     filter opens through the build and closes at the end. Eight distinct bank patterns for main groove, high/low
     variants, breakdown and fills.
  2. **DRUMS — `DISCO DRUMS`**: factory `909` kit, four-on-the-floor kick, snare/clap on 2 and 4, offbeat/open hats and
     a turnaround fill. Eight distinct audible grooves for intro, full groove, hat/clap variations, kick-out break and
     fill.
  3. **JUNIOR — `STRING PAD`**: lush Juno-style strings (`STRING PAD` / `LONG STRINGS` from the built-in `junior` bank);
     held triads over the disco progression **Cm | Ab | Eb | Bb**, with alternate voicings and an open/breakdown pad.
  4. **TEXZY — `GLASS ARP`**: bell/pluck FM arpeggio (`GLASS BELL` or `DIGI PLUCK` from the built-in `texzy` bank);
     16th-note C-minor arpeggios over the same progression, sparse intro and echo-like high answering figures.
  5. **CEAZY — `ORGAN STAB`**: phase-distortion organ chords (`ORGAN CHORD` / `WARM PAD` from the built-in `ceazy`
     bank); short chord stabs/held pad in the middle section, leaving space in the intro and outro.
- Every device has eight distinct audible one-bar patterns in its bank; the arrangement references bank slots through
  linked `ClipRef::Bank` placements. `Arrangement::tidy` order places lanes as devices 1..5.
- 16-bar form (0-based bars):
  - 0–1 intro: drums and bass enter with sparse high arpeggio answering figures;
  - 2–3 build: strings/organ join the progression while the drums add a closed-hat lift;
  - 4–7 groove A: full drums, bass, strings, organ and full 16th-note arpeggios;
  - 8–11 peak/chorus: brighter filters, shaker/crash lift and swelling delay/reverb sends;
  - 12–13 breakdown: drums drop to kick-only, pad and arp carry;
  - 14–15 turnaround: full groove returns with fills and a closing filter/master gesture.
- Effects and mix (using existing `SavedSlot`/`Mix`/`GlobalMix`):
  - acid: subtle `DRIVE` insert or compressor, dry-ish centre, small global send;
  - drums: `COMPRESSOR` insert, tight centre mix;
  - strings: `CHORUS` insert, generous global reverb send;
  - arp: synced `DELAY` send/insert with moderate feedback, global reverb send;
  - organ: light `CHORUS` insert, global reverb send;
  - rack: `REVERB` in slot 0 enabled, `DELAY` in slot 1 enabled, gentle rack EQ, master below unity.
- Automation in `Arrangement` (song lanes, absolute ticks `bar * 96`):
  - rack `Master` fade/settle;
  - acid `Knob::Cutoff` opening through intro→peak and closing in the turnaround;
  - strings `Volume`/`Send` fade-in and reverb swell;
  - arp `Volume` or `Send` rise in the peak and pull-back in the breakdown;
  - organ `Volume` entry and exit;
  - at least one clip envelope (`ClipEnvelope`, one-bar wrapping) on a used bank slot, e.g. a gentle filter/volume move
    on the bass groove, so both song lanes and clip envelopes are represented.
- All values are clamped to the model's ranges (`0..=1`, valid knob targets, valid device numbers) before `sanitize`.

### Rendering, tests and ear check

- Add `demo_render::render_song(demo) -> Rendered`: for a full-song demo, build the rack from `demo.state`, resolve
  factory kits/patches through the same fill functions `main` uses, play `PlaybackSource::Song`, compile the
  arrangement, render `arrangement.end_bar()` bars bar-by-bar through `Mixer`, and collect per-bar peak/RMS. Existing
  `render_line`/`render_drums`/`render_together` keep their behaviour for the seven sketches.
- `examples/earcheck-demos.rs`: write the arranged take for a full-song demo (`<stem>-song.wav`) and keep the three
  takes for the seven sketches; print per-bar levels and a clipping/audibility warning.
- `tests/demo_levels.rs`:
  - keep the existing three-take level test for the seven sketches (update counts/comments to say seven sketches);
  - add a full-song test: Feeling Love renders 16 bars, every bar with a placement is audible (no silent bars/pattern
    sections), samples are finite and below clipping/ceiling, and its arranged take is not silent.
- `tests/drum_banks.rs`: update the pinned names to include `Feeling Love` as the eighth demo and update out-of-range
  assertions; keep the rule that all demos have eight distinct audible grooves and that existing names/indexes did not
  move.
- `demo.rs` unit tests: document count is eight; Feeling Love is a full song; its device kinds/names/patches/effects are
  present; every bank slot used by a placement is non-empty; all automation lanes are enabled with valid non-empty
  points sorted in song range; every clip envelope is valid; old demos still pass the existing invariants.
- Add a small loading test through `Rack::from_saved`/`replace_from_saved` asserting Feeling Love loads five devices,
  effects and the 16-bar arrangement, and that its drum bank loads on a `Drums` device without touching the rack's tempo.

### Documentation and skill

- Update `docs/guide/src/01-what-it-is.md` (demo count) and `docs/guide/src/12-songs-and-demos.md` (the demo row
  description: Feeling Love is a full-rack arranged demo, how it loads, and that it appears as `New song` until saved).
- Update `docs/guide/check.sh` pinned facts so the guide must keep saying the eighth demo and its full-song nature.
- Do not retake screenshots unless the demo list/timeline picture actually changes; no UI layout is changing, so record
  in Progress that no screenshot was needed.
- Create `.agents/skills/takkaacid-song/SKILL.md` capturing the repeatable workflow: choose reference/key/tempo/form;
  inspect the current catalogues in code; select devices/patches/effects; author patterns/notes/banks; build the
  arrangement and automation; test data/render/audibility; update the guide and demo levels; run gates and clean up
  app processes. It should link to this plan as the worked example.

## Task list

### Task 1: Full-song demo seam and loader

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/demo_render.rs` (if `is_full_song` plumbing needs it)
- Test: `rust/crates/acid-app/src/demo.rs` unit tests and/or `rust/crates/acid-app/tests/drum_banks.rs`
- Test: `rust/crates/acid-app/tests/demo_levels.rs`

**Interfaces:**
- Produces: `Demo::is_full_song(&self) -> bool`; full-song branch in `Request::LoadDemo` using
  `Rack::replace_from_saved` and kit resolution; `demo_render::render_song`.
- Conserves: existing seven demo indexes, names, `load_drum_bank` behaviour, and `SavedState` schema.

- [x] **Step 1: Add the failing tests** for full-song detection/loading and a synthetic multi-device `SavedState` if
  Feeling Love is not yet present; verify old seven demo checks still pass.
- [x] **Step 2: Implement `is_full_song`, full-song loader path and `load_drum_bank` swing selection.**
- [x] **Step 3: Add `render_song` and keep the existing render functions unchanged.**
- [x] **Step 4: Run targeted tests and gates.**

### Task 2: Author Feeling Love's rack, banks, effects and arrangement

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Test: `rust/crates/acid-app/src/demo.rs` unit tests
- Test: `rust/crates/acid-app/tests/drum_banks.rs`
- Test: `rust/crates/acid-app/tests/demo_levels.rs`

**Interfaces:**
- Consumes: existing `DeviceKind`, `EffectKind`, `Routing`, `SavedSlot`, `SavedDevice`, `Mix`, `GlobalMix`,
  `Pitch`/`Note`, `Drum`, built-in patch bank names.
- Produces: eighth demo `Feeling Love` with five device states, five eight-pattern banks, effects, 16-bar
  `Arrangement` with linked placements, song automation lanes, one clip envelope, and drum bank.

- [x] **Step 1: Write a failing data test** naming Feeling Love and asserting the full-song shape (five devices, 16
  bars, effects on, automation non-empty, every used pattern audible, all bank patterns distinct/audible).
- [x] **Step 2: Author the pattern/bank tables** for Acid bass, Drums, Junior strings, Texzy arpeggio and Ceazy organ,
  with helper functions for step lines, drum bars and polyphonic note chords/arpeggios (no duplicated hand-kept lists).
- [x] **Step 3: Build the `SavedState`**: device patches/names/kits, levels/pans, effect slots, rack mix, arrangement
  placements, automation lanes and clip envelopes; run `persist::sanitize` on the document before returning it.
- [x] **Step 4: Update demo name/index tests** and run targeted tests plus the full workspace gates.**

### Task 3: Full-song audio render, ear check and level/audibility tests

**Files:**
- Modify: `rust/crates/acid-app/src/demo_render.rs`
- Modify: `rust/crates/acid-app/examples/earcheck-demos.rs`
- Test: `rust/crates/acid-app/tests/demo_levels.rs`
- Test: `rust/crates/acid-app/tests/drum_banks.rs`

**Interfaces:**
- Consumes: `render_song`, `Demo::is_full_song`, factory kit/patch fill functions.
- Produces: arranged WAV for Feeling Love, 16-bar audibility/render assertions; seven old sketch level pins unchanged.

- [x] **Step 1: Add the failing full-song render assertion** (16 bars, finite samples, audible bars, no clipping).
- [x] **Step 2: Implement the arranged render path** and make the earcheck example branch between sketches and full
  songs.
- [x] **Step 3: Run render tests and listen/measure the WAV** (write to `rust/earcheck/demos/<stem>-song.wav`); adjust
  mix/levels only inside the song data if a bar is silent or overly hot.
- [x] **Step 4: Run all workspace gates.**

### Task 4: Update the guide, its fact checks, and create the song-creation skill

**Files:**
- Modify: `docs/guide/src/01-what-it-is.md`
- Modify: `docs/guide/src/12-songs-and-demos.md`
- Modify: `docs/guide/check.sh`
- Create: `.agents/skills/takkaacid-song/SKILL.md`
- Update: this plan's `## Progress` section

**Interfaces:**
- Produces: guide statements describing eight demos and Feeling Love's full-song load; pinned facts in `check.sh`; a
  reusable project skill for authoring later classic demo songs.

- [x] **Step 1: Write/update guide facts first** (the book must name Feeling Love and explain its full-rack/timeline
  behaviour), and add the pinned fact(s) to `docs/guide/check.sh`.
- [x] **Step 2: Create `.agents/skills/takkaacid-song/SKILL.md`** with frontmatter and a concise workflow referencing
  the real catalogues and this round's tests/earcheck/gates.
- [x] **Step 3: Run `./docs/guide/check.sh` and all cargo gates; record no-screenshot rationale and results in
  `## Progress`.**

## Non-goals

- No new synth/drum/effect engines or catalogue entries.
- No save-file format change, `SAVE_VERSION` bump, MIDI mapping or learn-target change.
- No UI layout, shortcut, screenshot or card geometry change.
- No further classic songs in this round beyond Feeling Love; the skill makes the next one repeatable.
- No copyrighted audio files, lyrics or MIDI dumps downloaded or committed.

## Progress

- [x] Task 1 — full-song demo seam and loader. Commit `f4934a9e`.
  - `Demo::is_full_song` is derived from `state.arrangement.tracks`; `Request::LoadDemo` on non-Drums devices routes a
    full-song demo through `Rack::replace_from_saved`, closes the device card, adopts/clears panel state as `New song`
    (no files, dirty, tooltips/autosave/eco), sets `kit_wanted` and loads wanted kits when `kit_rate` is known, and calls
    `after_document_load`; the seven sketches keep the single-device path and Drums keeps `load_drum_bank`.
  - `load_drum_bank` takes the document's `Drums` device shuffle and falls back to `devices[0].swing` for the sketches
    (existing demos unchanged).
  - `demo_render::render_song` renders the arranged rack from bar 0 for `arrangement.end_bar()` bars through `Mixer`,
    resolving factory kits/patches/samples; `render_line`/`render_drums`/`render_together` are unchanged.
  - Tests: `demo::tests::the_seven_sketches_are_not_full_songs_and_an_arranged_state_is`,
    `demo::tests::a_drum_bank_takes_the_drum_machines_shuffle_when_the_document_has_one`,
    `demo::tests::a_drum_bank_without_a_drum_machine_falls_back_to_the_first_device_swing`,
    `demo_levels::a_full_song_loaded_from_its_demo_restores_devices_and_arrangement`,
    `demo_levels::a_full_song_demo_renders_every_arranged_bar_audibly` (synthetic three-device, four-bar fixture; no
    Feeling Love data added).
  - Gates: `cargo nextest run --workspace` (3172 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` green. The guide is untouched: Task 1 changes no player-facing text.
- [x] Task 2 — Feeling Love rack, banks, effects and arrangement. Commit `85f60d12`.
  - Added the eighth demo `Feeling Love` (appended at index 7 so the seven sketches keep their order): 126 BPM, 16
    bars, C minor, five devices in lane order — ACID `BASS PULSE`, DRUMS `DISCO DRUMS` (factory `909` kit), JUNIOR
    `STRING PAD` (`STRING PAD`), TEXZY `GLASS ARP` (`GLASS BELL`) and CEAZY `ORGAN STAB` (`ORGAN CHORD`).
  - Each device has eight distinct, audible one-bar patterns in its bank (`A1`–`A8`, rest empty); the drums array is
    built once and shared by `Demo.drums` and the Drums device bank. Acid uses two authored step lines through
    `variations`; the poly machines have real `Pattern::add_note` chords/arpeggios/stabs over Cm | Ab | Eb | Bb.
  - Mix/effects are enabled and fed: acid `SHAPER` insert, drums `COMPRESSOR` insert, strings `CHORUS` insert and
    global reverb send, arp eighth-note synced `DELAY` send plus rack reverb/delay sends, organ `CHORUS` insert and
    reverb send; rack reverb slot 0 and delay slot 1 on, gentle rack EQ, master 0.85.
  - 16-bar linked `ClipRef::Bank` arrangement over intro 0–1, build 2–3, groove 4–7, peak 8–11, breakdown 12–13 (drums
    kick-only) and turnaround 14–15; strings enter at bar 2, organ plays bars 2–13 and leaves intro/turnaround space.
    Song automation lanes cover rack `Master`, drums/strings/arp/organ `Volume`, acid `Knob::Cutoff`, strings
    `GlobalSend`, arp `Send`; bass bank slot 0 (`A1`, used) carries a one-bar `ClipEnvelope` on `Volume`. The built
    `SavedState` runs through `persist::sanitize` before return.
  - Tests: `demo::tests::there_are_eight_demos_and_no_two_share_a_name`,
    `feeling_love_is_a_five_machine_sixteen_bar_song`,
    `feeling_love_banks_are_eight_distinct_audible_patterns_each`,
    `feeling_love_arrangement_uses_linked_audible_bank_slots`,
    `feeling_love_automation_and_clip_envelopes_are_valid`, `feeling_love_effects_are_on_and_fed`,
    `feeling_love_patch_names_resolve_in_the_built_in_banks`, and
    `the_seven_sketches_are_not_full_songs_and_feeling_love_is`; `tests/drum_banks.rs` names now include
    `Feeling Love` as the eighth and the out-of-range load is index 8; `tests/demo_levels.rs` keeps the three-take level
    pins on the seven sketches and updates its counts/comments. No full-song render/level assertion was added here —
    that is Task 3's step.
  - Gates: `cargo nextest run --workspace` (3178 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` green.
- [x] Task 3 — full-song audio render, ear check and level/audibility tests. Commit `4a772a27`.
  - `demo_render::render_song` was verified against the real Feeling Love state and needed no change: it builds the five-device
    rack from the demo, resolves the `909` kit and the Junior/Texzy/Ceazy patches through the same factory fill functions `main`
    uses, plays `PlaybackSource::Song` from bar 0, renders `arrangement.end_bar()` bars through `Mixer` and returns per-bar
    peak/RMS. `tests/drum_banks.rs` already had Feeling Love as the eighth demo from Task 2 and needed no change.
  - `examples/earcheck-demos.rs` branches on `Demo::is_full_song`: the seven sketches keep their `<stem>-line.wav`,
    `<stem>-drums.wav`, `<stem>-song.wav` takes and per-pattern output, while Feeling Love writes `feeling-love-song.wav`
    (30.55 s) and prints every bar's RMS/peak with audible and master-ceiling clipping warnings.
  - Added `tests/demo_levels.rs::feeling_love_renders_sixteen_audible_bars_without_clipping`: 16 bars, 16 per-bar levels,
    finite samples, peak at or below `acid_core::limiter::CEILING` (0.98), every bar with a placement audible above
    `AUDIBLE_RMS` (all 16 bars are occupied), and the overall take non-silent. The seven-sketch three-take level pins and the
    synthetic full-song test are unchanged.
  - Measured Feeling Love per-bar RMS: min `0.0716` (bar 16, closing bar), max `0.1249` (bar 8, peak section), other bars
    `0.0763`–`0.1149`; overall take RMS `0.1000`, peak `0.600`, brightness `0.126`. No bar touches the 0.98 limiter ceiling and
    no bar is near the `0.002` audible floor, so no mix/level tuning in `demo.rs` was needed.
  - Gates: `cargo nextest run --workspace` (3179 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
    `cargo fmt --check` green. `cd rust && cargo run -p acid-app --example earcheck-demos` ran and wrote the WAVs (git-ignored,
    not committed).
- [x] Task 4 — guide, fact checks and song skill. Commit `785b995f`.
  - Updated `docs/guide/src/01-what-it-is.md` (eight demo songs), `docs/guide/src/12-songs-and-demos.md` (eight demos;
    Feeling Love described as a five-device full-rack arranged song with effects, a sixteen-bar timeline, automation
    and a clip envelope; sketches load their line/patch into the selected machine while Feeling Love loads the whole
    rack and timeline as `New song` on non-drums faces and selects the `SONG` source; drum-machine, PolySampler and `New song` wording kept true) and
    `docs/guide/src/22-the-drum-machine.md` (the same eight demo names under `DEMOS`, including Feeling Love). Also
    updated the stale seven-demo summary in `README.md` (documentation only; the book's demo-list picture was retaken for phase 69).
  - Added Phase 69 pins to `docs/guide/check.sh`: positive facts for eight demos, `Feeling Love`, five devices, the
    sixteen-bar timeline and the whole-rack/timeline load, plus `gone` guards for the retired seven-demo count and
    wording. `./docs/guide/check.sh` green (`guide: ok`).
  - Created `.agents/skills/takkaacid-song/SKILL.md` with `name`/`description` frontmatter and a repeatable workflow
    covering reference/key/tempo/form, catalogue inspection from code (no duplicated lists), device/patch/effect
    selection, banks/patterns/arrangement/automation/clip envelopes, tests and ear check, guide/`check.sh` updates,
    gates, process cleanup and commit/PR rules; it links this plan as the worked example and records that no external
    audio/copyright assets are added without clearance.
  - Screenshot retaken for phase 69: adding the eighth demo row changed the content of `banks-card.png` even though no
    layout changed; it was retaken on a fresh `TAKKA_ACID_DATA_DIR` following the Xvfb/2× recipe, and `img/README.md`
    records the session and row. The initial "no screenshot needed" note was wrong because the picture shows the demo list.
  - Gates: `cargo nextest run --workspace` (3179 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D
    warnings`, `cargo fmt --check` green; `./docs/guide/check.sh` green.

- [x] Review findings addressed on the branch (independent read-only reviewer; commit `1e532bb2`):
  - **P1 stale `banks-card.png`:** retaken on fresh `Xvfb :169` / `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-69-banks`
    showing all eight demo rows including Feeling Love; `docs/guide/src/img/README.md` records the session and updated
    `img/banks-card.png` row; Progress screenshot note corrected.
  - **P1 full-song load path coverage:** `Demo::load_into` now owns the `replace_from_saved` + `PlaybackSource::Song`
    load, `main` uses it, and `tests/demo_levels.rs::feeling_love_loads_as_a_five_machine_sixteen_bar_song` asserts the
    actual Feeling Love state through loading: 126 BPM, `SONG` source, five devices/names, five lanes, 16 bars,
    automation, bass clip envelope, and drum-bank load keeping tempo. The synthetic loader test stays for the seam.
  - **P2 EAR_TESTING:** updated the demo section for eight demos, Feeling Love's arranged WAV and `New song`/`SONG`
    load behaviour, the 22-file earcheck output, the per-song pin, and the sketch/vs/full-song distinction.
  - **P2 guide playback wording:** `12-songs-and-demos.md` now says the full-song demo selects `SONG`, so `PLAY` runs
    the timeline; `Demo::load_into` implements that.
  - **P2 stale comments/names:** updated `main.rs` row comment, `ui/banks.rs` demo counts, `demo.rs` top/drum-bank
    comments, and renamed the sketch level test to `every_sketch_renders_three_audible_takes_of_eight_bars`.
  - **P2 blueprint/actual form:** plan form text now matches the authored drums/arp entry (closed-hat lift, sparse arp
    from intro, full arps from groove A).
  - **P2 skill screenshot/loader rules:** `.agents/skills/takkaacid-song/SKILL.md` now retakes a picture when content
    changes (e.g. a new demo row) and requires the loader-test coverage added above.
  - **P2 plan/tests:** Task 2–4 checkboxes marked done; the Feeling Love render test keeps per-bar audibility and the
    loader test now exercises the real demo rather than only a fixture.
