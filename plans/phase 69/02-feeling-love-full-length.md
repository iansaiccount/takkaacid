# Phase 69.02 — Feeling Love full-length song

**Goal:** Extend the **Feeling Love** demo from its 16-bar sketch into a proper full-length track of roughly five
minutes, with verses, choruses, breakdowns/drops, big builds and a proper ending — keeping the existing vibe, devices,
effects and mix, and preserving the seven single-machine sketches.

**Architecture:** The song is still a `SavedState` built in `rust/crates/acid-app/src/demo.rs` and loaded through
`Demo::load_into`; the demo/render/guide seams are already in place. This round expands the five device banks from
eight patterns to sixteen (keeping the existing A1–A8 patterns, adding B1–B8 for new sections), writes a 160-bar
arrangement (126 BPM ≈ 5:04.8) section by section, and extends song automation across the full timeline.

**Tech Stack:** Rust, `acid-app`/`acid-core`, existing pattern/arrangement/automation helpers, cargo nextest, mdBook
guide.

## Global Constraints

- Keep the existing A1–A8 patterns and the current devices, patches, effects and mix character; add B1–B8 patterns
  rather than replacing the opening eight.
- `Demo.drums` remains the eight-pattern drum sidecar used by `DEMO BANKS`; the Drums device bank may carry sixteen
  patterns for the full arrangement, with its first eight equal to `Demo.drums`.
- No new device/effect/save-field/UI/layout change; no `SAVE_VERSION` bump; no copyrighted audio/lyrics/MIDI assets.
- No hand-kept second list in tests: assert the song's contract (length, banks, coverage, audible render) rather than
  duplicating the whole 160-bar form.
- Old seven sketch level pins and drum-bank tests stay unchanged.
- Gates: cargo nextest, clippy `-D warnings`, fmt, `./docs/guide/check.sh`; kill any app/Xvfb started for checks.

## Design — 160-bar form (126 BPM ≈ 5:05)

Bars are 0-based; each section is a multiple of 4 or 8 bars:

| Bars | Section | Musical job |
|---|---|---|
| 0–7 | Intro | Drums and bass pulse enter, sparse high arp, filtered; small build. |
| 8–23 | Verse 1 | Bass groove, full drums, strings progression, organ stabs, arp answers. |
| 24–31 | Build 1 | Hats/shaker lift, harder bass, rising filter and arp send. |
| 32–47 | Chorus 1 | Full drums/peak, open strings, full arp, organ; bright and wide. |
| 48–63 | Verse 2 | Variation on verse 1 with busier drums/bass/arp and organ. |
| 64–71 | Breakdown 1 | Drums drop to kick-only/half-time, pad and arp carry, filter falls. |
| 72–79 | Build 2 | Bass/drums return, snare/tom fills, arp rises, filter and sends open to the drop. |
| 80–95 | Chorus 2 / Drop 1 | Biggest groove, shaker/crash, full arp, bright/open strings. |
| 96–103 | Breakdown 2 / Bridge | Drums out or sparse, suspended pad/organ, sparse arp. |
| 104–119 | Instrumental bridge | Arp/organ feature over half-time/returning groove, building tension. |
| 120–135 | Final build | Long big build: rising bass/arp filter, drum fills/rolls, swelling sends/volumes. |
| 136–151 | Final chorus / Drop 2 | Full peak return with max energy and variations. |
| 152–159 | Outro / Ending | Groove winds down, final C-minor cadence, held chord/crash and clear stop. |

- Each of the five devices gets 16 slots (A1–A8 existing + B1–B8 new) of distinct, audible one-bar patterns used by
  the sections. New patterns can be built from authored lines/chords/arps plus the existing variation helpers, so
  every slot has a job and no slot is a duplicate.
- Arrangement places linked `ClipRef::Bank` clips on all five lanes over the 160 bars. Every bar has at least one
  lane sounding; breakdowns intentionally thin/remove drums; builds grow; the final bar resolves.
- Song automation spans `0..=160*96` ticks: master section dynamics/ending, acid cutoff arcs for every build/chorus/
  breakdown/outro, drum/strings/arp/organ volume moves, strings/arp reverb/delay send swells, plus existing/extra
  valid clip envelopes on used slots.

## Tasks

### Task 1: Full-length song data, banks, arrangement, automation, tests and docs

**Files:**
- Modify: `rust/crates/acid-app/src/demo.rs`
- Modify: `rust/crates/acid-app/tests/demo_levels.rs`
- Modify: `docs/guide/src/12-songs-and-demos.md`
- Modify: `docs/guide/src/img/README.md` (only if a picture changes; banks-card still shows the same eight demo
  names, so no screenshot retake is expected)
- Modify: `docs/guide/check.sh`
- Modify: `EAR_TESTING.md`
- Modify: `README.md` if it states the old length
- Update: this plan's `## Progress`

**Interfaces:**
- Consumes: existing `feeling_love()` helpers, `place_form`, `bank_of`, `variations`, `held_chord`, `arp_bar`,
  `note_bar`, `stab_chords`, `without`, `also`, `lane`, `clip_envelope`.
- Produces: 160-bar Feeling Love with 16-pattern banks, full-section arrangement, full-length automation, updated
  tests/guide/ear-testing; arranged WAV about 5:05 long.

- [x] Expand the five banks to 16 distinct audible patterns each (A1–A8 unchanged; new B1–B8 section patterns), keeping
  Drums' first eight equal to `Demo.drums`.
- [x] Write the 160-bar form across the five lanes using section helpers, with all bars covered, real breakdown/drop
  contrasts, a big final build and a resolving final bar.
- [x] Extend automation and clip envelopes across all 160 bars, keeping points sorted/in range and making the builds,
  drops and ending audible.
- [x] Update `demo.rs` tests (5 devices, 160 bars ≈ 5 min, 16-pattern banks distinct/audible, arrangement coverage,
  linked audible slots, automation spans full song) and `tests/demo_levels.rs` (load test 160 bars, arranged render
  160 bars, ~5 min length, audible every bar, finite, below limiter ceiling). Keep synthetic fixture and sketch pins.
- [x] Run earcheck example (measure per-bar levels and total length, ensure no silent/too-hot bars), then gates and
  `./docs/guide/check.sh`. Update guide/EAR_TESTING/README/check pins from sixteen-bar to full-length/five-minute.
- [x] Update Progress with measurements, gates and commit.

## Progress

- [x] Task 1 complete (`154aef1a`). Feeling Love is a 160-bar song at 126 BPM: `render_song` measures 305.49 s (about
  5:05; 160 bars through the render's whole-block rounding), max peak 0.855 at bar 133
  (below the 0.980 limiter ceiling), per-bar RMS 0.0460 (bar 160) to 0.1654 (bar 132), no bar under `AUDIBLE_RMS` or
  at the ceiling, total RMS 0.1145. All five banks carry 16 distinct audible patterns (slots 0–15; 16–63 empty), with
  Drums' first eight equal to `Demo.drums`. `demo.rs` asserts the 160-bar contract, breakdown/drop contrast, final
  C-minor/crash resolution, full-song automation ending at tick 15360, and valid clip envelopes (bass slot 0 plus drum
  slot 10); `tests/demo_levels.rs` asserts the 160-bar load/render contract and per-bar audibility below the ceiling.
  (The sorted/clamped point checks also run through `sanitize`; the meaningful test assertions are start/end ticks,
  targets and live clip envelopes.)
- Gates: `cargo nextest run --workspace` (3180 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` (guide: ok). The earcheck example's WAVs stayed under the git-ignored
  `rust/earcheck/` directory.
- Screenshot rationale: `banks-card.png` still shows the same eight demo names and rows, so no picture was retaken and
  `docs/guide/src/img/README.md` is unchanged.
- Generated WAV check: no generated WAVs are tracked or staged; no app or Xvfb process was started for this task.
- Commit: `154aef1a` on `phase-69-feeling-love`; the progress record follows in its own commit.
- [x] Independent review findings addressed in `95a9bea3`:
  - ceiling assertion tightened from `<=` to strict `<` (and per-bar peak checked) because the master limiter clamps at
    the ceiling; the drum clip envelope retargeted from the already-shadowed drum `Volume` lane to `Pan { device: 2 }`
    so it is audible in song playback; the song-authoring skill updated for 16-pattern banks and full-length
    arrangements; Progress wording corrected to separate `demo.rs` structural assertions from `tests/demo_levels.rs`
    render/audibility checks.

