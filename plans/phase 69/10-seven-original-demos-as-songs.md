# Seven original demos as full-rack arranged songs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Convert the seven original single-machine demo sketches (Slow Acid, Hard Techno Acid, Blues, Rock, Funk, Acid Jazz, Fast Acid, demo indexes 0–6) into full-rack arranged songs, keeping their names/order/indexes and their original lines, fills and drum grooves as the first Acid device's `A1–A8` and the Drums device's `A1–A8`.

**Architecture:** Replace each old sketch function in `rust/crates/acid-app/src/demo.rs` in place with a full-song function using the existing full-song helpers (`saved_device`, `bank_of`, `effect_slot`, `strip_mix`, `place_form`, `form`, `cycle`, `lane`, `clip_envelope`, `variations`, `drum_variations`, `held_chord`, `stab_chords`, `broken_chord`, `arp_bar`, `note_bar_on`). Keep the temporary `Demo.drums` sidecar equal to the new Drums device's `A1–A8`; plan 11 removes it once every demo is a song.

**Tech Stack:** Rust, `acid-core` pattern/drum/pitch types, `acid-app` persistence/arrangement/automation data, cargo nextest/clippy/fmt, mdBook guide check.

**Spec:** `docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md` (read the song's `## Song plans` section and `## Resolved builder-check questions` in full). Authoring contract: `.agents/skills/takkaacid-song/SKILL.md`.

## Global Constraints

- Do not add an audio-engine, automation-engine, save-file/`SAVE_VERSION`, MIDI or device-catalogue change, and do not add new demos, names, list positions or a preset bank unless a named voice genuinely does not resolve (verify against the catalogues first; no new preset is expected).
- Keep the demo count sixteen and rows 0–6 in their current names, order and indexes: `Slow Acid`, `Hard Techno Acid`, `Blues`, `Rock`, `Funk`, `Acid Jazz`, `Fast Acid`.
- Only `TUNING` changes on the old Acid patches (to `0.5`); keep waveform, cutoff, resonance, env mod, decay, accent, volume, tempo and swing character. Acid Jazz's old tuning `0.6` and Fast Acid's `0.35` must become `0.5`.
- Every device has exactly 16 non-empty, distinct, audible one-bar patterns on the song's grid in `A1–B8`; slots `B9`–`H8` are empty (`bank_of` leaves them so). Every one of the 16 slots is placed somewhere in the arrangement on every lane.
- Harmonic lanes change chords together every bar and pass a per-bar pitch-class equality test against the progression in the design doc (the Feeling Love lesson, phase 69.09).
- Automation follows the phase 69.08 contract: Master full length `0..end_tick` in `0.78..=0.96` and range `<= 0.16`; every track Volume range `<= 0.12`; on `Drums`/`Chopper` no Volume lane or range `<= 0.05`; clip Volume `<= 0.08`; clip Pan `<= 0.12`; clip EffectKnob span `>= 0.18`; every track has a non-empty automation lane; at least four non-volume song lanes with range `>= 0.20`; at least one `GlobalSend { slot: 0 }` or `RackEffectKnob { slot: 0, .. }` sweep with range `>= 0.25`; rack reverb slot 0 and delay slot 1 enabled and fed; clip envelopes are on used slots and unshadowed by song lanes.
- Shared 303/tone `Knob` lanes (`Cutoff`, `Resonance`, `EnvMod`, `Decay`, `Accent`) are only on `Acid`/`Texzy`/`Chopper`/`Sampler` devices; never on CORGY/JUNIOR/CEAZY/DRUMS/FM.
- Every named FM voice resolves through `fm_banks::has_voice`/`resolve` with the exact trimmed parsed name and `fm.algo` equals the resolved patch's `algorithm`; every TEXZY device stores its resolved patch's native `algo`; every CORGY/CEAZY/JUNIOR voice resolves; every factory kit name exists. FM factory bank keys are `vrc1a2` ("Guitars & Basses": parsed names include `Ac.Guitar1`, `Elec.Guit`, `Guit.Mute`, `Comp.Lead`, `Guit.Synth`) and `vrc2b` ("Flutes & Leads": parsed name `Harmonica`). Verify names with a test before pinning them.
- Every change ends with all gates green: from `rust/` `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; from repo root `./docs/guide/check.sh`. Commit only the task's files and record the result in `## Progress` at the end of this plan. After `cargo fmt`, re-read changed regions before further anchored edits.
- If the app or Xvfb is launched, kill exact PIDs as `AGENTS.md` says; no audio/UI changes are expected in this plan so screenshots are plan 13's work.

## Review Focus

- **Harmonic lane desync:** a pad/keys/organ/guitar/vibes lane holding or cycling a chord on a different bar grid than its sibling; catch with a per-bar placed-pitch-class equality test for every song, including section changes in Rock/Blues.
- **Lost original start:** the old line/fill or grooves drifting from `A1–A8`; catch by extracting `<song>_line()` / `<song>_drums()` helpers used by both the song and its test, asserting `A1–A8 == variations(main, fill)` / `drum_variations(groove, turnaround)` and asserting the old patch with `TUNING == 0.5`.
- **Silent or over-hot bars / limiter ceiling:** a full render with a quiet breakdown or peaks at `CEILING`; catch with the per-song render test in `tests/demo_levels.rs` (every bar `> AUDIBLE_RMS`, finite, strict peak `< acid_core::limiter::CEILING`) and the per-bar breakdown assertions.
- **Unused bank slot or missing section:** a `B1–B8` pattern authored but never placed, or a `None` gap over an arranged section; catch with the per-song arrangement test (all 16 slots used per lane, every bar `0..end_bar` covered, section ranges checked).
- **Unresolved or wrong-algorithm patch:** FM/TEXZY voice falling back to INIT because the voice name is mistyped or `algo` masks the native algorithm; catch with per-song patch-resolution tests and the existing `every_demo_texzy_patch_keeps_its_native_algorithm_after_load`/FM resolve assertions.
- **First run seeding the full rack:** `demo::seed()` still cloning Slow Acid after Task 1; catch with the updated first-run test asserting the single-device starter state.

## Common song task contract

Each Task 1–7 does all of the following for its song, in addition to the song-specific values below:

- Read the design doc's song section, the skill, and one existing full song's code/tests (`feeling_love`, `stay`, `italo_rave`) before editing.
- In `rust/crates/acid-app/src/demo.rs`:
  - Replace the old song function in place (same function name and position in `songs()`), returning `Demo { name, state, drums }`; run `crate::persist::sanitize(&mut state)` before return.
  - Extract the existing original pattern tables into private helpers named `<song>_line() -> (Pattern, Pattern)` (main, fill) and `<song>_drums() -> (Pattern, Pattern)` (groove, turnaround); the song builds the first Acid device's first eight slots with `variations(main, fill)` and the Drums device's first eight slots with `drum_variations(groove, turnaround)`. New devices get their own 16-pattern vectors; every pattern is on the song's grid (`Grid::Sixteenth` unless stated, `Grid::EighthTriplet` for Acid Jazz, `Grid::ThirtySecond` for Fast Acid).
  - Set every device's `swing` to the song's swing (for Blues and Funk this is every device, not only the drums) and its `saved_device` number in lane order; set patch fields (`junior.patch`, `corgy.patch`, `ceazy.patch`, `texzy.patch` + native `texzy.algo`, `fm.bank` + `fm.patch` + native `fm.algo`, `kit`, old Acid `knobs`).
  - Fill effects/mix: `saved_device`, `effect_slot`, `strip_mix`, device `global_sends`; enable global rack slot 0 `EffectKind::Reverb` (`Routing::Send`), slot 1 `EffectKind::Delay` (`Routing::Send`), rack `eq_on`, `global.master` below unity and above 0; every enabled effect has a fed send/source.
  - Build each lane's `form` from the exact sections below, place with `place_form`; assert all 16 slots used per lane and every bar covered.
  - Add song automation lanes (`lane` + `points`) on `rack_automation` (Master plus rack effect knobs) and every track; add at least one `ClipEnvelope` on a used bank slot per harmonic/lead device so at least 5 unshadowed clip envelopes exist; obey every numeric limit above.
  - Temporary `Demo.drums` sidecar: `std::array::from_fn(|slot| *drums_device_bank.get(slot))` (equal to Drums device `A1–A8`) until plan 11 removes the field.
- In `rust/crates/acid-app/src/demo.rs` `mod tests` add tests mirroring the existing per-song suite (names use lower-case identifiers of the song):
  - `<song>_is_a_<n>_machine_<genre>_song_at_<bpm>_bpm`: name, index, BPM, `end_bar()`, duration seconds, grid/shuffle (all devices share swing), key/chord description, device roster with number/kind/name/kit/patch voice/bank/algo, old patch knobs equal original with `tuning == 0.5`, lanes `1..=n`, 16-pattern bank shape, first Acid `A1–A8 == variations(original_line)`, Drums `A1–A8 == drum_variations(original_drums)`.
  - `<song>_banks_are_sixteen_distinct_audible_patterns_each`: for every device, 16 slots audible and pairwise distinct, drum `step.on == (struck(step) > 0)`, slots 16..63 empty, first Acid/Drums original equality, sidecar first 8 == Drums device `A1–A8`.
  - `<song>_arrangement_uses_linked_audible_bank_slots_and_sections`: linked `ClipRef::Bank` placements sorted/non-overlapping, every slot 0..15 used per lane, every bar covered, the section/drop/breakdown/final-bar assertions noted in the task.
  - `<song>_harmonic_lanes_agree_every_bar`: per-bar pitch-class set equality across the harmonic device numbers listed in the task and the progression chord sets appear/cycle; final bars resolve as stated.
  - `<song>_automation_and_clip_envelopes_are_valid`: copy the Feeling Love validity checks (finite/enabled/sorted/0..=1/tick endpoints, owner matches, clip slot used, unshadowed, master 0.78..=0.96 & range <=0.16, volume/pan/effect clip limits), assert the task's required targets and no drum Volume lane, envelope count `>= 5`.
  - `<song>_effects_are_on_and_fed`, `<song>_patch_names_resolve_in_the_built_in_banks`: assert enabled effect kinds/routings/sends/global sends and rack slots; resolve every CORGY/CEAZY/JUNIOR/FM/TEXZY voice (FM/TEXZY algorithm equality) and factory kit.
- In `rust/crates/acid-app/tests/demo_levels.rs` add `<song>_loads_as_a_<n>_machine_..._song` and `<song>_renders_full_length_audible_bars_without_clipping`, mirroring Feeling Love's pair (load once with `load_into` and assert devices/tracks/source/automation/clip envelopes; render once and assert bar count, sample length, seconds, finite samples, strict peak `< acid_core::limiter::CEILING`, every bar `rms > AUDIBLE_RMS`, whole take not silent). Update the literal sketch count in `every_sketch_renders_three_audible_takes_of_eight_bars` to the number still not full songs after the task (6, 5, 4, 3, 2, 1, 0 in task order).
- Run the full gates, add a `## Progress` entry with commit, test counts, the fill slots chosen and any judgment call, then commit.

## Chord tone sets

Use these pitch-class sets as the harmonic lanes' chord sets (voicings may reuse/double octaves but must contain exactly these pitch classes) so the per-bar alignment tests and the guide descriptions agree:

- `Am9`: A, C, E, G, B. `Fmaj7`: F, A, C, E. `Dm9`: D, F, A, C, E. `Em7`: E, G, B, D.
- `Em9`: E, G, B, D, F#. `Cmaj7`: C, E, G, B. `G6`: G, B, D, E. `Dsus4`: D, G, A.
- `A7`: A, C#, E, G. `D9`: D, F#, A, C, E. `E7`: E, G#, B, D.
- `Em`: E, G, B. `G`: G, B, D. `C`: C, E, G. `D`: D, F#, A. `Am`: A, C, E. `B7`: B, D#, F#, A (`E7b9` adds F: E, G#, B, D, F).
- `A13`: A, C#, E, G, B, F#. `Dmaj9`: D, F#, A, C#, E. `B7#9`: B, D#, F#, A, D.
- `Gmaj9`: G, B, D, F#, A. `Cmaj9`: C, E, G, B, D. `Bm7b5`: B, D, F, A.

---

### Task 1: Slow Acid

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Modify: `rust/crates/acid-app/tests/demo_levels.rs`
- Modify: `plans/phase 69/10-seven-original-demos-as-songs.md` (`## Progress`)
- Test: `rust/crates/acid-app/src/demo.rs` unit tests

**Interfaces:**
- Consumes: `patches::patch`, `patches::SAW`/`SQUARE`, `variations`, `drum_variations`, `bank_of`, `saved_device`, `effect_slot`, `strip_mix`, `form`, `cycle`, `place_form`, `points`, `lane`, `clip_envelope`, `held_chord`, `stab_chords`, `broken_chord`, `arp_bar`, `note_bar_on`, `persist::sanitize`, `persist::new_song`.
- Produces: `fn slow_acid() -> Demo` (full song at index 0), `fn slow_acid_line() -> (Pattern, Pattern)`, `fn slow_acid_drums() -> (Pattern, Pattern)`, `seed()` using the single-303 starter.

- [ ] **Step 1: Convert Slow Acid and the seed.** In `slow_acid()`, keep the original `main`/`fill` tables in `slow_acid_line()` and original `groove`/`turnaround` in `slow_acid_drums()`. Build devices in lane order:
  1. ACID `SLOW ACID`, old patch `[SAW, 0.5, 0.35, 0.78, 0.72, 0.46, 0.52, 0.87]`, A1–A8 `variations(main, fill)`, B1–B8 new quirky octave/slide/pickup/fill lines (16 patterns total).
  2. ACID `ACID ECHO`, square/bright second 303 patch with `tuning 0.5` (distinct knobs from device 1), 16 high quirky counterline/answer/fill patterns.
  3. JUNIOR `AMBIENT PAD`, voice `ROUND PAD`, 16 held/open four-note voicings over `Am9 | Fmaj7 | Dm9 | Em7`.
  4. CORGY `ELECTRIC KEYS`, voice `RHODES EP`, 16 chord stabs/arp/broken-chord patterns over the same progression.
  5. DRUMS `SLOW DRUMS`, kit `909`, A1–A8 `drum_variations(groove, turnaround)`, B1–B8 slots 8..15 = build lift, build roll, kick-only (`slot 10`), half-time break (`slot 11`), tom fill (`slot 12`), snare roll (`slot 13`), sparse break (`slot 14`), ending crash (`slot 15`).
  Mix/effects: both Acids `Drive` insert slot 0 with sends and both global sends; pad `Chorus` insert + reverb send; keys `Chorus` insert + delay/reverb sends; drums `Compressor` insert + reverb send; global reverb slot 0 and delay slot 1 on, `eq_on`, master < 1.

  Form (128 bars): Intro 0–7 · Groove 1 8–23 · Build 1 24–31 · Drop 1 32–47 · Breakdown 48–55 · Build 2 56–63 · Drop 2 64–79 · Bridge 80–95 · Final build 96–103 · Final drop 104–119 · Outro 120–127. Every bar is covered; every lane uses all 16 slots. Bars 47, 79 and 119 (drop endings) play drums slots 12 or 13 with toms or snare; bar 127 plays slot 15 with `Drum::Crash`.

  Automation: slow long cutoff/resonance/env-mod/decay build across the song on devices 1 and 2 (starts dark, opens through builds to final drop), drive/tone and delay/reverb sends on both; pad chorus depth/rate (EffectKnob slot0 knobs 1/0) + reverb sends; keys chorus (knob1) + sends; drums compressor character (EffectKnob slot0 knob1/2/3) + reverb send wash, no Volume lane; rack `RackEffectKnob { slot: 0, knob: 0/1 }` and `{ slot: 1, knob: 1/2 }` sweeps; Master gentle full-length lane; at least 5 unshadowed clip envelopes.

  Change `seed()` to:
  ```rust
  let mut state = crate::persist::new_song();
  state.song = Some(NEW_SONG.to_string());
  state
  ```
  Update the first-run unit test to assert `seed()` equals the single-device starter (`new_song()` with `song = Some(NEW_SONG)`), not Slow Acid.

- [ ] **Step 2: Add the Slow Acid tests.** Include the common contract tests. Harmonic lanes are devices 3 and 4; assert per-bar equality and the four chord sets `Am9`, `Fmaj7`, `Dm9`, `Em7`; final bars 126–127 resolve to `Am9` on both. In the arrangement test assert the exact section ranges, the drop-ending fills (bars 47, 79, 119 in slots 12/13 with toms/snare), the bar 127 crash, and that breakdown bars 48–55 and 56–63 build with textures (no silent bar). Automation test must name at least `Knob::Cutoff`, `Knob::Resonance`, `Knob::EnvMod` on devices 1/2, `EffectKnob` drive/tone/sends, pad/keys chorus + `GlobalSend`, drum compressor + reverb send, rack reverb/delay lanes, and assert device 5 has no `Volume` lane. Update the old generic test `the_seven_sketches_are_not_full_songs_and_the_nine_songs_are` to `the_nine_newer_songs_are_full_racks` (stop asserting rows 0–6 are sketches; each song's own test asserts its full status). Add the Slow Acid load and render tests in `tests/demo_levels.rs` (seconds at 118 BPM ~260.3 s) and update the sketch count literal to 6.

- [ ] **Step 3: Run gates and commit.** Run the three cargo gates and `./docs/guide/check.sh`. Record Progress and commit.

### Task 2: Hard Techno Acid

**Files:** same three files as Task 1.
**Interfaces:** `fn hard_techno() -> Demo`, `fn hard_techno_line() -> (Pattern, Pattern)`, `fn hard_techno_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Hard Techno Acid.** Devices in lane order:
  1. ACID `HARD ACID`, old patch `[SAW, 0.5, 0.58, 0.86, 0.88, 0.28, 0.66, 0.95]`, A1–A8 originals, B1–B8 offbeat/roll/octave/fill lines.
  2. ACID `ACID SCREAM`, high resonant square/saw second 303 (`tuning 0.5`, distinct patch), 16 high quirky scream/counterline/fill patterns (sparse in grooves, active in builds/drops).
  3. DRUMS `TECHNO DRUMS`, kit `909`, A1–A8 `drum_variations`, B1–B8 slots 8..15 = pedal hat groove, roll, clap/snare layer, tom fill, drop tom fill (`slot 12`), snare roll (`slot 13`), long breakdown snare roll (`slot 14`), ending crash (`slot 15`).
  4. CEAZY `DARK ORGAN`, voice `FULL ORGAN`, 16 dark chord stabs/held swells over `Em7 | Fmaj7 | Cmaj7 | Dm9`.
  5. JUNIOR `DARK PAD`, voice `DARK CHOIR`, 16 long chord swells/breakdown bed over the same cycle.
  6. TEXZY `SUB BASS`, voice `SUB BASS` with its native `texzy.algo` (verify against `texzy_patches::takka_voice("SUB BASS").unwrap().algorithm`), 16 low-end patterns entering drops/breakdown tension.
  Mix/effects: both Acids Drive insert + sends; drums Compressor insert slot0, Drive insert slot1 (or a second insert) + reverb send; organ Chorus insert + reverb send; pad Chorus insert + reverb send; sub bass Drive/Compressor insert + sends; global reverb slot0 with the rack lanes; global delay slot1; `eq_on`; master < 1.

  Form (128): Intro 0–7 · Chug 8–23 · Build 1 24–31 · Drop 1 32–47 · Huge Breakdown/Build 48–63 · Drop 2 (massive return) 64–79 · Groove/Bridge 80–95 · Build 3 96–103 · Final Drop 104–119 · Outro 120–127. Huge drop requirements: bars 48–63 strip down to sub/kick/rim and a long snare roll (slot 14 placed over the late breakdown bars; drums audible, sub bass placed, no crash; at least one bar without both Acids), while bars 64–79 place all six devices, drums at bar 64 use a crash, and a drop-end fill at bar 79. Bars 47, 79, 119 are drop-ending fill slots 12/13; bar 127 uses slot 15 with crash. Every bar covered; all 16 slots used per lane.

  Automation: slow dual-303 cutoff/res/envmod/drive build across the whole song; huge breakdown sweeps in bars 48–63 of rack reverb SIZE/DAMP (`RackEffectKnob slot0 knob0/1`), rack delay FDBK/TONE (`slot1 knob1/2`), chorus/phaser depth on organ/pad (EffectKnob slot0 knob1), both 303 filters, drum compressor/drive/sends; drop lifts at 64 and 104; Master gentle full-length lane; no drum Volume; at least 5 unshadowed clip envelopes.

- [ ] **Step 2: Add Hard Techno Acid tests.** Common contract tests plus harmonic alignment on devices 4 and 5 over `Em7`, `Fmaj7`, `Cmaj7`, `Dm9`; final bars 126–127 resolve to `Em7`. Arrangement assertions for the breakdown 48–63 (no crash, sub/kick/rim texture, long snare roll present), massive return 64–79 (all six lanes, crash at 64, fill at 79), drop fills at 47/79/119 and final crash at 127. Automation test asserts rack sweeps and dual 303 lanes; device 3 has no `Volume` lane. Add load/render tests (~216.3 s at 142 BPM) and update sketch count literal to 5.

- [ ] **Step 3: Run gates, record Progress, commit.**

### Task 3: Blues

**Files:** same as Task 1 (plus `rust/crates/acid-app/tests/drum_banks.rs` only if the temporary sidecar/grid checks require no change — they should already pass).
**Interfaces:** `fn blues() -> Demo`, `fn blues_line() -> (Pattern, Pattern)`, `fn blues_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Blues.** Devices in lane order, `swing = 0.35` on **every** device:
  1. ACID `BLUES LEAD`, old patch `[SQUARE, 0.5, 0.3, 0.34, 0.36, 0.6, 0.3, 0.47]`, A1–A8 originals (`Grid::Sixteenth`), B1–B8 fills/answers/solo slides.
  2. FM `HARMONICA`, bank `vrc2b`, voice `Harmonica` (exact trimmed name; verify with `fm_banks::has_voice`), `fm.algo` = resolved patch algorithm, 16 draw/comp licks in A1–A8 and a full 12-bar solo + trade licks in B1–B8.
  3. FM `GUITAR`, bank `vrc1a2`, voice `Elec.Guit` (verify exact trimmed name; alternative `Ac.Guitar1` only if resolution says so), native `fm.algo`, 16 rhythm comping/strums in A1–A8 and fills/lead/turnaround B1–B8; every placed pattern contains the bar's chord pitch-class set so it can be a harmonic lane with the organ.
  4. CORGY `UPRIGHT BASS`, voice `FRETLESS`, 16 walking blues bass patterns A1–B8.
  5. DRUMS `BLUES DRUMS`, kit `Acoustic`, A1–A8 `drum_variations`, B1–B8 slots 8..15 = ride variation, brush variation, shuffle, break, tom fill (`slot 12`), crash/fill (`slot 13`), organ-break brush (`slot 14`), ending crash (`slot 15`).
  6. CEAZY `BLUES ORGAN`, voice `SOFT ORGAN`, 16 comping stabs and pads over the 12-bar changes.
  Mix/effects: harmonica Delay send + reverb send; guitar Drive insert + delay/reverb sends; upright bass Compressor/Drive insert + sends; drums Compressor + sends; organ Chorus insert + reverb send; acid Drive insert + sends; global reverb slot0, delay slot1, `eq_on`, master < 1.

  Form (96 = 8 × 12 bars): Intro 0–11 · Head/Verse 12–23 · Harmonica solo 24–35 · Guitar solo 36–47 · Breakdown/organ feature 48–59 · Harp–guitar trade 60–71 · Final head 72–83 · Outro/turnaround 84–95. Every harmonic lane follows the 12-bar cycle per bar: `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7` (bars 0..11, repeated each 12-bar section; final bar 95 is E7). Every bar covered, all 16 slots used per lane, bar 95 crash/fill slot 13/15, section-end bars 35/47/59/71/83/95 use fill/crash slots 12–15.

  Automation: harmonica/guitar delay and reverb sends plus guitar drive/tone and solo boosts; organ chorus/rotary depth (EffectKnob slot0 knob1); acid filter/drive movement (Cutoff/Resonance + Drive EffectKnob); bass compressor/drive; drum compressor/sends; rack reverb/delay sweeps at the breakdown/solos; Master gentle full-length; no drum Volume; at least 5 unshadowed clip envelopes.

- [ ] **Step 2: Add Blues tests.** Common contract tests; assert every device `swing == 0.35`; assert old patch tuning 0.5; harmonic alignment on devices 3 and 6 against the 12-bar chord sets (every 12-bar section repeats the same cycle, final bar 95 E7); FM voice resolution and `fm.algo` for devices 2/3; arrangement section map and solo/section-end fills; automation targets; add load/render tests (~250.4 s at 92 BPM) and update sketch count literal to 4.

- [ ] **Step 3: Run gates, record Progress, commit.**

### Task 4: Rock

**Files:** same as Task 1.
**Interfaces:** `fn rock() -> Demo`, `fn rock_line() -> (Pattern, Pattern)`, `fn rock_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Rock.** Devices in lane order:
  1. ACID `ROCK BASS`, old patch `[SQUARE, 0.5, 0.46, 0.26, 0.42, 0.52, 0.4, 0.44]`, A1–A8 originals, B1–B8 variations/fills.
  2. FM `RHYTHM GUITAR`, bank `vrc1a2`, voice `Elec.Guit` (or `Ac.Guitar1`, verify exact trimmed name), native `fm.algo`, Drive insert (slot0) + Chorus insert (slot1) so the chorus can be automated, 16 power-chord/strum patterns: A1–A8 verse/chorus variants, B1–B8 bridge/solo/outro variants, covering each section's chord pitch-class set per bar.
  3. FM `LEAD GUITAR`, bank `vrc1a2`, second voice `Comp.Lead` or `Guit.Synth` (verify exact trimmed name), native `fm.algo`, Drive insert + Delay/Reverb sends, 16 melody/solo patterns A1–B8.
  4. DRUMS `ROCK DRUMS`, kit `Acoustic`, A1–A8 originals, B1–B8 slots 8..15 = verse ride, pre-chorus build, crash/fill, half-time bridge, tom fill (`slot 12`), snare roll (`slot 13`), solo drive (`slot 14`), ending crash (`slot 15`).
  5. JUNIOR `ROCK ORGAN`, voice `WARM ORGAN`, 16 chord pad/stab patterns on the section progressions, Chorus insert + reverb send.
  6. CORGY `ROCK KEYS`, voice `SOLO PIANO`, 16 chorus-lift patterns on the section progressions, Chorus insert + delay/reverb sends.
  Mix/effects: bass Drive insert + sends; rhythm guitar Drive+Chorus inserts + sends; lead guitar Drive insert + delay/reverb sends; drums Compressor + reverb send; organ/keys chorus + sends; global reverb slot0, delay slot1, `eq_on`, master < 1.

  Form (136): Intro 0–7 · Verse 1 8–23 · Pre-chorus 1 24–31 · Chorus 1 32–47 · Verse 2 48–63 · Pre-chorus 2 64–71 · Chorus 2 72–87 · Guitar solo 88–103 · Bridge 104–111 · Final chorus 112–127 · Outro 128–135. Progressions per section, chord per bar:
  - Intro/Verse (`Em | G | C | D`, 4-bar cycle; intro can hold Em/G cycling),
  - Pre-chorus (`Am | C | D | B7`),
  - Chorus (`G | D | Em | C`),
  - Guitar solo / Bridge (`Am | Em | C | D`).
  All three harmonic lanes (devices 2, 5, 6) change chord together every bar; every bar covered, all 16 slots used per lane; section-end bars 7, 23, 31, 47, 63, 71, 87, 103, 111, 127 use a drums fill/crash slot; final bar 135 plays ending crash slot 15 with the Em chord.

  Automation: rhythm guitar drive/tone + chorus depth; lead guitar drive/tone, solo boost (EffectKnob/sends) and delay/reverb sends; organ chorus depth; bass Cutoff + drive; drum compressor/sends; rack reverb/delay sweeps; Master gentle full-length; no drum Volume; at least 5 unshadowed clip envelopes. Avoid electronic drop-length build formulas; shape sweeps over sections/verses/chorus lifts.

- [ ] **Step 2: Add Rock tests.** Common contract tests; assert section progressions and per-bar harmonic equality on devices 2, 5, 6; all three chord sets per section appear; final bar 135 Em + crash; section-end fills; FM voice resolution/algo for devices 2/3; automation targets; load/render tests (~259.1 s at 126 BPM); sketch count literal 3.

- [ ] **Step 3: Run gates, record Progress, commit.**

### Task 5: Funk

**Files:** same as Task 1.
**Interfaces:** `fn funk() -> Demo`, `fn funk_line() -> (Pattern, Pattern)`, `fn funk_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Funk.** Devices in lane order, `swing = 0.12` on **every** device:
  1. ACID `FUNK ACID`, old patch `[SAW, 0.5, 0.42, 0.58, 0.62, 0.34, 0.56, 0.88]`, A1–A8 originals, B1–B8 quirky synth-funk lead/answers.
  2. CORGY `FUNK BASS`, voice `SLAP BASS`, 16 ghost/slap/octave lines A1–B8, Compressor+Drive inserts + sends.
  3. DRUMS `FUNK DRUMS`, kit `Acoustic`, A1–A8 originals, B1–B8 slots 8..15 = ghost snare groove, open hats, congas, percussion break, tom fill (`slot 12`), snare/ghost fill (`slot 13`), conga fill (`slot 14`), ending crash (`slot 15`).
  4. CEAZY `CLAVINET`, voice `CLAV KEYS`, 16 percussive chord compings/stabs and solo patterns B1–B8, Phaser insert slot0 + Drive insert slot1, sends.
  5. CORGY `RHODES`, voice `RHODES EP`, 16 warm comping/rhythm chord patterns, Chorus insert + reverb/delay sends.
  6. CORGY `HORNS`, voice `BRASS STAB`, 16 horn stabs/answers, Chorus insert + reverb/delay sends.
  Mix/effects: acid Drive insert + sends; bass Compressor+Drive; drums Compressor + sends; clav Phaser (+Drive) + sends; Rhodes Chorus + sends; horns Chorus + sends; global reverb slot0, delay slot1, `eq_on`, master < 1.

  Form (112): Intro groove 0–7 · Verse 1 8–23 · Hook 1 24–39 · Percussion breakdown 40–47 · Clav/synth solo 48–55 · Verse 2 56–71 · Hook 2 72–87 · Bridge/turnaround 88–95 · Final hook 96–111. Chord cycle `Em9 | A13 | Dmaj9 | B7#9` per bar on harmonic lanes 4, 5, 6 (clav, Rhodes, horns) with every placed pattern covering the chord pitch-class set; all lanes agree every bar. Every bar covered, all 16 slots used per lane; section-end bars 7, 23/39, 47, 55, 71/87, 95, 111 use drum fills; final bar 111 plays ending crash slot 15 with `Em9`.

  Automation: clav phaser RATE/DEPTH/FDBK (EffectKnob slot0 knobs 0/1/2) and drive; Rhodes chorus depth/rate and sends; horns reverb/delay sends/swells; bass drive/compressor; acid filter/drive; drum compressor/sends; rack reverb/delay sweeps; Master gentle full-length; no drum Volume; at least 5 unshadowed clip envelopes. Shape moves over sections/verses/hooks, not build-drop formulas.

- [ ] **Step 2: Add Funk tests.** Common contract tests; assert every device `swing == 0.12`; harmonic equality on devices 4/5/6 over `Em9`, `A13`, `Dmaj9`, `B7#9`; final bar 111 Em9 + crash; section fills; effects/patch resolution; load/render tests (~258.5 s at 104 BPM); sketch count literal 2.

- [ ] **Step 3: Run gates, record Progress, commit.**

### Task 6: Acid Jazz

**Files:** same as Task 1.
**Interfaces:** `fn acid_jazz() -> Demo`, `fn acid_jazz_line() -> (Pattern, Pattern)`, `fn acid_jazz_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Acid Jazz.** Every device and every pattern on `Grid::EighthTriplet` (12 steps), `swing = 0.0` on every device. Devices in lane order:
  1. ACID `JAZZ ACID`, old patch `[SQUARE, 0.5, 0.5, 0.45, 0.55, 0.7, 0.4, 0.46]` (old tuning `0.6` normalised to `0.5`), A1–A8 originals, B1–B8 solo/comping answers.
  2. CORGY `JAZZ PIANO`, voice `SOLO PIANO`, 16 comping voicings/strums + solo patterns A1–B8 covering the 8-bar chord sets, Chorus insert + reverb send.
  3. CORGY `TENOR SAX`, voice `TENOR SAX`, 16 head melody/solo/answer patterns A1–B8, Delay send + reverb send.
  4. CORGY `JAZZ BASS`, voice `FRETLESS`, 16 walking bass patterns A1–B8, Compressor/Drive insert + sends.
  5. DRUMS `JAZZ DRUMS`, kit `Acoustic`, A1–A8 `drum_variations` on `Grid::EighthTriplet`, B1–B8 slots 8..15 = ride comping, brush groove, snare comping, brush break, tom fill (`slot 12`), brush fill (`slot 13`), crash comp (`slot 14`), ending crash (`slot 15`), Compressor insert + sends.
  6. CORGY `VIBES`, voice `VIBES`, 16 comping/colour figures covering the 8-bar chord sets, Chorus insert + reverb send.
  Mix/effects: acid Drive insert + sends; piano Chorus + sends; sax Delay send + reverb send; bass Compressor/Drive + sends; drums Compressor + sends; vibes Chorus + sends; global reverb slot0, delay slot1, `eq_on`, master < 1.

  Form (112): Intro 0–7 · Head 1 8–23 · Sax solo 24–39 · Piano solo 40–55 · Head 2 56–71 · Breakdown 72–79 · Trade 80–87 · Final head 88–103 · Outro 104–111. 8-bar jazz form cycle per bar: `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9`; harmonic lanes devices 2 and 6 agree every bar and cover all eight chord sets. Every bar covered, all 16 slots used per lane; section-end bars 7, 23/39, 55, 71, 79, 87, 103, 111 use fills/crash; final bar 111 plays Am9 and crash/fill slot 13/15.

  Automation: piano chorus depth/tone and sends; sax delay/reverb sends/swells; vibes Chorus depth/rate (tremolo colour) + subtle Pan/GlobalSend; acid Cutoff/Resonance + Drive EffectKnob slow sweep; bass compressor/drive; drum sends/compressor; rack reverb/delay sweeps; gentle Master full-length; no drum Volume; at least 5 unshadowed clip envelopes. No electronic drop builds; let arrangement and solos carry the arc.

- [ ] **Step 2: Add Acid Jazz tests.** Common contract tests; assert every device grid `EighthTriplet` with `len() == 12` and swing 0.0; old patch tuning `0.5`; harmonic equality on devices 2 and 6 over all 8 chord sets; final bar 111 Am9 + crash; section fills; effects/patch resolution; load/render tests (~192 s at 140 BPM); sketch count literal 1.

- [ ] **Step 3: Run gates, record Progress, commit.**

### Task 7: Fast Acid

**Files:** same as Task 1.
**Interfaces:** `fn fast_acid() -> Demo`, `fn fast_acid_line() -> (Pattern, Pattern)`, `fn fast_acid_drums() -> (Pattern, Pattern)`.

- [ ] **Step 1: Convert Fast Acid.** Every device and pattern on `Grid::ThirtySecond` (32 steps), `swing = 0.0` on every device. Devices in lane order:
  1. ACID `FAST ACID`, old patch `[SAW, 0.5, 0.28, 0.82, 0.8, 0.6, 0.58, 0.86]` (old tuning `0.35` normalised to `0.5`), A1–A8 originals, B1–B8 rolls/octave/stabs/sparse breakdown/fills.
  2. ACID `FAST COUNTER`, high quirky second 303 (`tuning 0.5`, distinct patch), 16 offbeat/32nd answer/counterline/fill patterns active in builds/drops.
  3. DRUMS `FAST DRUMS`, kit `909`, A1–A8 originals, B1–B8 slots 8..15 = 32nd hat roll, clap layer, kick roll, half-time break, tom fill (`slot 12`), snare roll (`slot 13`), breakdown roll (`slot 14`), ending crash (`slot 15`).
  4. TEXZY `TRANCE STABS`, voice `DIGI PLUCK` with native `texzy.algo` (verify), chord stabs/arp/lead lines covering the chord sets, Chorus/Delay inserts + sends.
  5. JUNIOR `TRANCE PAD`, voice `PULSE PAD`, chord pads/swells over the progression, Chorus insert + reverb send.
  6. CEAZY `TRANCE ORGAN`, voice `SOFT ORGAN`, chord stabs/lift over the progression, Chorus insert + reverb send.
  Mix/effects: both Acids Drive insert + sends; drums Compressor insert slot0 + Drive insert slot1 + reverb send; Texzy Chorus/Delay + sends; pad Chorus + reverb send; organ Chorus + reverb send; global reverb slot0, delay slot1, `eq_on`, master < 1.

  Form (160): Intro 0–7 · Groove 1 8–23 · Build 1 24–31 · Drop 1 32–47 · Breakdown 1 48–55 · Build 2 56–63 · Drop 2 64–79 · Groove 2 80–95 · Breakdown 2/Bridge 96–111 · Build 3 112–119 · Final Drop 120–151 (32 bars, layered) · Outro 152–159. Chord cycle `Em9 | Cmaj7 | G6 | Dsus4` per bar on harmonic lanes 4, 5, 6, all three agreeing every bar; every bar covered, all 16 slots used per lane. Drop-end fills: bars 47, 79 and 151 play drums slots 12/13 with toms or snare; final bar 159 plays slot 15 with crash and `Em9` on harmonic lanes (bars 158–159 resolve to `Em9`). Final drop 120–151 places all six lanes and layers the drums (some bars with crash/roll).

  Automation: slow long cutoff/resonance/envmod/decay + drive build on both 303s; drive/tone and delay/reverb send sweeps; delayed/reverb feedback sweeps; pad chorus/phaser depth sweeps (Chorus + maybe Phaser insert); organ/key sends; drum drive/compressor; rack `RackEffectKnob { slot: 0, knob: 0/1 }` and `{ slot: 1, knob: 1/2 }` sweeps; huge final-drop open filters/crash/rolls at 120–151; drop lifts; Master gentle full-length; no drum Volume; at least 5 unshadowed clip envelopes.

- [ ] **Step 2: Add Fast Acid tests.** Common contract tests; assert every device grid `ThirtySecond` with `len() == 32`; old patch tuning `0.5`; harmonic equality on devices 4/5/6 over `Em9`, `Cmaj7`, `G6`, `Dsus4`; final bars 158–159 Em9; drop fills at 47/79/151 and final crash 159; final drop bars 120–151 all six lanes placed; Texzy algo equality; effects/patch resolution; load/render tests (~252.6 s at 152 BPM); sketch count literal 0.

- [ ] **Step 3: Run gates, record Progress, commit.**

## Non-goals

- No sketch-path retirement, `Demo.drums` removal, browser changes, docs, guide pins or screenshots here (plans 11–13).
- No changes to the nine newer arranged songs or to the audio/automation engines.
- No new sample recordings or preset banks unless a required named voice fails to resolve (verify first; record any addition in Progress).

## Progress

- [x] Task 1 — Slow Acid (plus seed starter) — commit `c01b9a57`. Converted `slow_acid()` into a 5-device, 128-bar song at 118 BPM (`SLOW ACID`, `ACID ECHO`, `AMBIENT PAD`/`ROUND PAD`, `ELECTRIC KEYS`/`RHODES EP`, `SLOW DRUMS`/909), with original line/fill and groove in `slow_acid_line()`/`slow_acid_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. `Am9 | Fmaj7 | Dm9 | Em7` per-bar alignment on devices 3/4 with bars 126–127 resolving to Am9. Fill slots chosen: bars 47 and 119 play drums slot 12 (tom fill), bar 79 plays slot 13 (snare roll), bar 127 plays slot 15 (ending crash); breakdown 48–55 uses slots 10/11/14 and build 56–63 uses 8/9/12/13. Decisions: device 2/3/4/5 faders were set to 0.56/0.32/0.32/0.52 and the Master lane to 0.78–0.82 so the full render stays strictly below the limiter ceiling while device 1 keeps the original patch volume 0.87; `tests/songs_live.rs` sketch-count literal updated 7→6 because the card derives its full-song flags from `songs()`. `seed()` now returns `persist::new_song()` named `New song`; the first-run test asserts that starter. Tests: 7 Slow Acid unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`, sketch-count literal 6. Gates: `cargo nextest run --workspace` 3270 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 2 — Hard Techno Acid — commit `b163b52`. Converted `hard_techno()` into a 6-device, 128-bar song at 142 BPM (`HARD ACID`, `ACID SCREAM`, `TECHNO DRUMS`/909, `DARK ORGAN`/`FULL ORGAN`, `DARK PAD`/`DARK CHOIR`, `SUB BASS` with native `algo = 7`), with the original line/fill and groove in `hard_techno_line()`/`hard_techno_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. `Em7 | Fmaj7 | Cmaj7 | Dm9` per-bar alignment on devices 4/5 with bars 126–127 resolving to Em7. Drum fill slots chosen: slot 8 pedal hat groove, slot 9 roll, slot 10 clap/snare layer, slot 11 tom fill, slot 12 drop tom fill, slot 13 snare roll, slot 14 long breakdown snare roll, slot 15 ending crash; drop-ending bars 47 and 119 play slot 12, bar 79 plays slot 13, and bar 127 plays slot 15 with crash. The huge breakdown 48–63 has neither acid placed, strips drums to slot 2 (early) and slot 14 long snare roll (56–63) with no crash, keeps sub bass and the harmonic lanes placed; Drop 2 64–79 places all six lanes with a crash at 64. Decisions: device faders were lowered to 0.40/0.42/0.28/0.26/0.44 (ACID SCREAM, drums, organ, pad, sub bass) and the Master lane kept in 0.78–0.805 so the 142 BPM full render stays strictly below the limiter ceiling while device 1 keeps the original patch volume 0.95; the full-song automation contract count was updated 10→11, and the sketch-count literals updated 6→5 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Hard Techno Acid unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3279 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 3 — Blues — commit `a1598c23`. Converted `blues()` into a 6-device, 96-bar song at 92 BPM with `swing = 0.35` on every device (`BLUES LEAD`, `HARMONICA`/bank `vrc2b`/`Harmonica` with native `algo = 2`, `GUITAR`/bank `vrc1a2`/`Elec.Guit` with native `algo = 13`, `UPRIGHT BASS`/`FRETLESS`, `BLUES DRUMS`/`Acoustic`, `BLUES ORGAN`/`SOFT ORGAN`), with original line/fill and groove in `blues_line()`/`blues_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. Eight 12-bar choruses: Intro 0–11, Head/Verse 12–23, Harmonica solo 24–35, Guitar solo 36–47, Breakdown/organ feature 48–59, Harp–guitar trade 60–71, Final head 72–83, Outro/turnaround 84–95; devices 3 (guitar) and 6 (organ) match the cycle `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7` per bar with bar 95 resolving on E7. Drum B1–B8 slots chosen: 8 ride variation, 9 brush variation, 10 shuffle, 11 break, 12 tom fill, 13 crash/fill, 14 organ-break brush, 15 ending crash; section-end bars 35/47/59/71/83/95 play slots 12/13/14/12/13/15 and bar 95 plays slot 15 with `Drum::Crash`. Decisions: harmonica carries no insert effect (its delay/reverb are rack `GlobalSend`s) and its 16 patterns are distinct note-bar licks/transpositions because `variations`/`sparser` only walks step patterns, not note banks; the full-song automation contract count was updated 11→12, and the sketch-count literals updated 5→4 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Blues unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3288 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 4 — Rock — commit `847fac09`. Converted `rock()` into a 6-device, 136-bar song at 126 BPM with straight 16ths (`ROCK BASS`, FM `RHYTHM GUITAR`/bank `vrc1a2`/`Elec.Guit` with native `algo = 13`, FM `LEAD GUITAR`/`Comp.Lead` with native `algo = 5`, `ROCK DRUMS`/`Acoustic`, Junior `ROCK ORGAN`/`WARM ORGAN`, Corgy `ROCK KEYS`/`SOLO PIANO`), with the original line/fill and groove in `rock_line()`/`rock_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. Form: Intro 0–7, Verse 1 8–23, Pre-chorus 1 24–31, Chorus 1 32–47, Verse 2 48–63, Pre-chorus 2 64–71, Chorus 2 72–87, Guitar solo 88–103, Bridge 104–111, Final chorus 112–127, Outro 128–135; `rock_progression()` drives all three harmonic lanes (devices 2, 5, 6) per bar with `Em|G|C|D`, `Am|C|D|B7`, `G|D|Em|C` and `Am|Em|C|D` chord sets, with the outro resolving on Em at bar 135. Drum B1–B8 slots chosen: 8 verse ride, 9 pre-chorus build, 10 crash/fill, 11 half-time bridge, 12 tom fill, 13 snare roll, 14 solo drive, 15 ending crash; section-end bars 7/47/87 play slot 10, 23/63/103/127 play slot 12, 31/71/111 play slot 13, and bar 135 plays slot 15 with `Drum::Crash` and Em on all harmonic lanes. Decisions: the outro 128–135 runs `Em|G|C|D|Em|G|C|Em` so the final bar resolves to the tonic Em while still using all four chord sets; the three harmonic lanes share one slot map (slots 0–2 Em, 3–5 G, 6–8 C, 9–11 D, 12–13 Am, 14–15 B7); the bridge uses the half-time drums at every bar except its snare-roll fill; faders were set to 0.44 (acid, keeping the original patch volume), 0.34 rhythm guitar, 0.30 lead guitar, 0.50 drums, 0.28 organ, 0.34 keys so the 126 BPM full render stays strictly below the limiter ceiling; six clip envelopes sit on used slot 0 per device and are unshadowed by song lanes; the full-song automation contract count was updated 12→13, and the sketch-count literals updated 4→3 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Rock unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3297 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 5 — Funk — commit `a7ef60c8`. Converted `funk()` into a 6-device, 112-bar song at 104 BPM with `swing = 0.12` on every device (`FUNK ACID`, `FUNK BASS`/`SLAP BASS`, `FUNK DRUMS`/`Acoustic`, `CLAVINET`/`CLAV KEYS`, `RHODES`/`RHODES EP`, `HORNS`/`BRASS STAB`), with the original line/fill and groove in `funk_line()`/`funk_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. Form: Intro groove 0–7, Verse 1 8–23, Hook 1 24–39, Percussion breakdown 40–47, Clav/synth solo 48–55, Verse 2 56–71, Hook 2 72–87, Bridge/turnaround 88–95, Final hook 96–111; `funk_progression()` cycles `Em9 | A13 | Dmaj9 | B7#9` on devices 4/5/6 with all three harmonic lanes agreeing every bar and final bar 111 resolving to Em9. Drum B1–B8 slots chosen: 8 ghost snare groove, 9 open hats, 10 congas, 11 percussion break, 12 tom fill, 13 snare/ghost fill, 14 conga fill, 15 ending crash; section-end fills: bar 7 slot 12, 23 slot 13, 39 slot 12, 47 slot 14 (percussion breakdown), 55 slot 12, 71 slot 13, 87 slot 14, 95 slot 13, and bar 111 slot 15 with `Drum::Crash`. Decisions: each harmonic lane uses comping slots 0–7 (`2*c`, `2*c+1` per chord) through the band sections and the B-slot solo patterns 8–15 through the clav/synth solo, bridge/turnaround and final hook; the bass bank is four authored slap/ghost/octave lines transposed by `[0, 12, -12, 7]` into sixteen patterns; faders were set to 0.44 acid, 0.36 bass, 0.48 drums, 0.30 clavinet, 0.32 Rhodes, 0.30 horns with Master 0.80, and the 104 BPM render passed below the limiter ceiling without adjustment; six clip envelopes (one on used slot 0 per device) are unshadowed by song lanes; the full-song automation contract count was updated 13→14, and the sketch-count literals updated 3→2 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Funk unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3306 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 6 — Acid Jazz — commit `92bd7246`. Converted `acid_jazz()` into a 6-device, 112-bar song at 140 BPM with every device and pattern on `Grid::EighthTriplet` (12 steps) and `swing = 0.0` on every device (`JAZZ ACID`, `JAZZ PIANO`/`SOLO PIANO`, `TENOR SAX`/`TENOR SAX`, `JAZZ BASS`/`FRETLESS`, `JAZZ DRUMS`/`Acoustic`, `VIBES`/`VIBES`), with the original line/fill in `acid_jazz_line()` and groove in `acid_jazz_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. Form: Intro 0–7, Head 1 8–23, Sax solo 24–39, Piano solo 40–55, Head 2 56–71, Breakdown 72–79, Trade 80–87, Final head 88–103, Outro 104–111; `acid_jazz_progression()` cycles `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9` per bar on harmonic lanes 2 (piano) and 6 (vibes), which share slot map `2c`/`2c+1` and agree every bar with all eight chord sets present; final bar 111 resolves to Am9 with slot 15 ending crash. Drum B1–B8 slots chosen: 8 ride comping, 9 brush groove, 10 snare comping, 11 brush break, 12 tom fill, 13 brush fill, 14 crash comp, 15 ending crash; section-end bars 7/23/39/55/71/79/87/103 play fills 12/13/14 and bar 111 plays slot 15 with `Drum::Crash`, while breakdown 72–79 uses brush/break slots 9/11/13. Decisions: added grid-aware `chord_stabs_on`, `broken_chord_on` and `held_chord_on` helpers because the existing chord helpers are sixteenth-only; the bass walks two patterns per chord in slots 0–7/8–15 and harmonic lanes alternate comping/solo slots by eight-bar cycle so all 16 slots are used; the sax carries no insert effect and its delay/reverb are rack global sends; six clip envelopes (one per device, `EffectKnob` on acid/piano/bass/drums and subtle `Pan` on sax/vibes) are unshadowed by song lanes; faders were set to 0.44 acid (patch volume 0.46), 0.38 piano, 0.34 sax, 0.38 bass, 0.46 drums, 0.30 vibes with Master 0.80, and the 140 BPM render passed strictly below the limiter ceiling without adjustment; the full-song automation contract count was updated 14→15, and the sketch-count literals updated 2→1 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Acid Jazz unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3315 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
- [x] Task 7 — Fast Acid — commit `1c4b4042`. Converted `fast_acid()` into a 6-device, 160-bar song at 152 BPM with every device and every pattern on `Grid::ThirtySecond` (32 steps) and `swing = 0.0` on every device (`FAST ACID` with the original saw patch and old tuning 0.35 normalised to 0.5, `FAST COUNTER` with a distinct high square `tuning = 0.5` patch, `FAST DRUMS`/909, TEXZY `TRANCE STABS`/`DIGI PLUCK` with native `algo = 0`, JUNIOR `TRANCE PAD`/`PULSE PAD`, CEAZY `TRANCE ORGAN`/`SOFT ORGAN`), with original line/fill in `fast_acid_line()` and original groove/turnaround in `fast_acid_drums()` used by both song and tests; A1–A8 equal `variations(main, fill)` / `drum_variations(groove, turnaround)` and the temporary `Demo.drums` sidecar equals Drums A1–A8. Form: Intro 0–7, Groove 1 8–23, Build 1 24–31, Drop 1 32–47, Breakdown 1 48–55, Build 2 56–63, Drop 2 64–79, Groove 2 80–95, Breakdown 2/Bridge 96–111, Build 3 112–119, Final Drop 120–151 (32 bars, layered, all six lanes placed), Outro 152–159; `fast_acid_progression()` cycles `Em9 | Cmaj7 | G6 | Dsus4` per bar on harmonic lanes 4 (stabs), 5 (pad) and 6 (organ), all three agreeing every bar with all four chord sets present, and bars 158–159 resolve to Em9. Drum B1–B8 slots chosen: 8 32nd hat roll, 9 clap layer, 10 kick roll, 11 half-time break, 12 tom fill, 13 snare roll, 14 breakdown roll, 15 ending crash; drop-end fills at bars 47 and 151 play slot 12 (tom fill) and bar 79 plays slot 13 (snare roll), while final bar 159 plays slot 15 with `Drum::Crash` and Em9 on the harmonic lanes. Decisions: each harmonic lane gets four patterns per chord (4c+0..4c+3) and rotates variant by `(bar/4 + lane offset) % 4` so all 16 slots are used while the three lanes change chord together; the two Acids use the shared 303 tone lanes (`Cutoff`, `Resonance`, `EnvMod`, `Decay`) plus Drive/Tone and sends, the drums automate Compressor/Drive/sends with no Volume lane, the stabs/pad/organ automate Chorus/Delay/sends, rack reverb size/damp and delay feedback/tone lanes sweep with the sections, and six clip envelopes (one per device on used slots 8/8/0/0/0/0) are unshadowed by song lanes; faders were set to 0.36 acid (keeping the original patch volume 0.86), 0.30 counter acid, 0.44 drums, 0.30 stabs, 0.28 pad, 0.28 organ with Master 0.79–0.82, and the 152 BPM render passed strictly below the limiter ceiling without adjustment; the now-unused sketch-only `song()` helper was removed to keep clippy clean, the full-song automation contract count was updated 15→16, and the sketch-count literals updated 1→0 in `tests/demo_levels.rs` and `tests/songs_live.rs`. Tests: 7 Fast Acid unit tests in `demo.rs`, load+render pair in `tests/demo_levels.rs`. Gates: `cargo nextest run --workspace` 3324 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --check`; `./docs/guide/check.sh` (`guide: ok`).
