# Docs, guide pins and screenshots Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring the book (`docs/guide`), README, `EAR_TESTING.md`, the song skill and `docs/guide/check.sh` pins in line with all sixteen full-rack demos, the retired sketch path, the simple single-303 starter, the `BANKS` pager and the shared patch-card filter; retake every guide screenshot whose pixels changed.

**Architecture:** Prose pages stay in `docs/guide/src/NN-topic.md` with literal control names in backticks; check.sh pins positive facts grepped from the flattened book and `gone`/`gone_re` guards for retired wording; screenshots follow `docs/guide/src/img/README.md` and the `AGENTS.md` Xvfb procedure.

**Tech Stack:** mdBook pages, `docs/guide/check.sh`, Xvfb + xdotool + ImageMagick `import`, cargo built app.

**Spec:** `docs/superpowers/specs/2026-12-31-seven-original-demos-and-browsers-design.md` (`## Migration and cleanup`, `## Tests and gates`, Resolved builder-check questions). Authoring contract: `.agents/skills/takkaacid-song/SKILL.md`.

## Global Constraints

- Functionality is documented in the same push: a guide sentence contradicting the panel is a bug; a stale screenshot is a contradiction. Name controls in backticks exactly as the face spells them.
- No new page number is expected; update existing pages 01/03/04/05/12/22/27 (and 28 where it describes the shared patch card/bank menu) and `README.md`, `EAR_TESTING.md`, `.agents/skills/takkaacid-song/SKILL.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`.
- `./docs/guide/check.sh` must pass (mdBook build, every page reachable, every referenced image/link exists, every pin present, every gone guard absent).
- If the app or Xvfb is launched: check `DISPLAY=:N xdotool getdisplaygeometry` is `2000 1400` before launch, `getwindowgeometry` `1960x1340`, fresh `TAKKA_ACID_DATA_DIR`, use exact PIDs for the app and Xvfb, kill them at the end (`pkill -x takka-acid`; do not touch pre-existing Xvfb servers on 1280x800), and confirm with `pgrep`. Never commit WAVs.
- Any code change discovered while documenting still runs all cargo gates; this plan is docs/screenshots but final verification runs all gates and records Progress.
- Commit only the task's files; never push to `main`.

## Review Focus

- **Guide still calls rows 0–6 sketches or says a drum/PolySampler face loads a sketch/drum bank:** every mention of demo loading must say all sixteen rows load the whole rack and timeline as an unsaved `New song` from every face; search pages 01/03/04/05/12/22/27/28, README, EAR_TESTING, skill.
- **First run described as the Slow Acid demo:** `03-first-sound.md` and `01-what-it-is.md`/README/EAR_TESTING must say first run and `NEW` open a simple single-303 starter line named `New song`, not the Slow Acid full rack or demo.
- **Missing browser controls:** guide must name `BANKS` `PREV`/`NEXT`, `PAGE n / m`, search/chips/wheel, patch-card filter field (`search` hint), filtered voices/bank titles, `NOTHING MATCHES`, break picker sharing the filter, and sampler card keeping its own layout.
- **Pins drift from prose:** positive pins in `check.sh` must quote literal sentences the guide actually says; gone guards must not accidentally forbid new valid wording. Run `./docs/guide/check.sh` after edits.
- **Stale image pixels:** `banks-card.png` and `fm-card.png` are mandatory retakes; first-run state changed (single-303 starter pattern/tempo/knobs), so inspect and retake every image whose pixels show the first-run face/step row/top strip/clipboard notice, and record per-image state/commands in `img/README.md`.

## Task 1: Update the book, README, EAR_TESTING, skill and check pins

**Files:**
- Modify: `docs/guide/src/01-what-it-is.md`
- Modify: `docs/guide/src/03-first-sound.md`
- Modify: `docs/guide/src/04-the-face.md`
- Modify: `docs/guide/src/05-the-three-cards.md`
- Modify: `docs/guide/src/07-a-starting-patch.md` (first-run starter patch/line)
- Modify: `docs/guide/src/12-songs-and-demos.md`
- Modify: `docs/guide/src/22-the-drum-machine.md`
- Modify: `docs/guide/src/27-the-poly-sampler.md`
- Modify: `docs/guide/src/28-the-fm-machine.md` (shared patch card filter/bank-menu wording)
- Modify: `README.md`
- Modify: `EAR_TESTING.md`
- Modify: `.agents/skills/takkaacid-song/SKILL.md` (only if implementation revealed new authoring facts; keep the full-rack-only contract current)
- Modify: `docs/guide/check.sh`
- Modify: `plans/phase 69/13-docs-and-screenshots.md` (`## Progress`)
- Test: `./docs/guide/check.sh`

**Interfaces:**
- Consumes: final song data/tests from plans 69.10–11 (read each song's BPM, bars, key/chords, devices/presets/kits, sections and standout features from `demo.rs` tests before writing prose) and UI behavior from plan 69.12 (`Rects` pager ids/readout, filter behavior).
- Produces: updated prose/pins passing `./docs/guide/check.sh`; check.sh phase-69 block updated for all-full demos and browser controls, with gone guards for retired sketch/sketch-drum-bank/first-run-Slow-Acid wording.

- [ ] **Step 1: Update prose pages.**
  - `01-what-it-is.md`: keep sixteen demos; say all sixteen are full-rack arranged songs (no "seven sketches" wording anywhere in the book).
  - `03-first-sound.md`: first run opens on a simple single-303 starter line named `New song` (not the Slow Acid demo/full rack); `NEW` starts from the same starter phrase; face otherwise stays the one-machine acid view.
  - `04-the-face.md`: bottom action `BANKS` opens the browser; mention the browser's pager/filter where the face describes `BANKS` and patch headings.
  - `05-the-three-cards.md`: update the `BANKS` card description for the pager row (`PREV`/`NEXT`, `PAGE n / m`, wheel/search/chip reset), and the shared patch/bank card description for the `search` filter field: narrows the selected bank's voices and bank-menu titles, paging counts filtered rows, clears/restores, `NOTHING MATCHES` empty states, bank selector/changing banks, CHOPPER break picker sharing it, SAMPLER/PolySampler PATCH card unchanged.
  - `12-songs-and-demos.md`: rewrite the demo row section: all sixteen are full-rack arranged songs; every row loads its whole rack/effects/patterns/timeline/automation as unsaved `New song` from every face including `DRUMS` and `PolySampler`; no sketch drum-bank path. Describe each of the seven original songs' tempo, bar count, key/progression, device roster/lane names/presets/kits, structure/sections/solos/drop/effects/automation, and that their original line/fill/grooves remain `A1–A8` (pins will quote the sentences). Keep the nine newer descriptions accurate. Document `BANKS` search, chips, `PREV`/`NEXT`, `PAGE n / m`, wheel and reset, plus patch-card filter/filtered bank menu/`NOTHING MATCHES`.
  - `22-the-drum-machine.md`: remove the sketch drum-bank section; every demo row on a drum machine loads its whole rack and timeline (including the song's Drums device whose `A1–A8` are the old/new grooves), same guard as the song (replace the session twice if dirty).
  - `27-the-poly-sampler.md`: remove sketch line conversion wording; all demo rows load the whole rack/timeline from this face too, same patch card notes if mentioned.
  - `28-the-fm-machine.md`: describe the shared patch card's filter row (`search`) above the voice list/bank menu, filtering selected-bank voices and bank menu titles, filtered paging and `NOTHING MATCHES`, and that the SAMPLER/PolySampler PATCH card keeps its own layout.
  - `README.md`: update demo songs and saving text (all sixteen full-rack arranged songs, no sketch drum bank; seven originals converted with `A1–A8` originals + new devices/structures; mention pager/filter in UI summary; first-run starter). Update `EAR_TESTING.md` demo section: all sixteen full songs, table of tempo/grid/bar count/structure/listen-for notes per song (including the seven converted songs' original character, solos/drop/automation), one arranged WAV per song (sixteen WAVs via `earcheck-demos`), remove sketch three-take/level pins and "seven sketches" prose; keep voice ear-check sections.
  - `.agents/skills/takkaacid-song/SKILL.md`: update only if plan 10/11 discovered concrete facts worth pinning (e.g. exact FM factory voice names `vrc1a2`/`vrc2b` `Harmonica`/`Elec.Guit` and the `open_on`/`patch_card_rows`/filter test pattern is UI not song skill; at minimum keep the seven-song conversion results and any helper naming/fill slot conventions in step with the code). Do not rewrite approved rules unnecessarily.

- [ ] **Step 2: Update `docs/guide/check.sh` pins.** In the phase-69 block update the positive pins to match the new prose literally: keep sixteen-demo count pins, adjust/remove pins that quoted sketch sentences (`the seven sketch rows load that demo`, `A full-song row is the exception on that face too`, `Feeling Love, Stay, ... take the whole-rack path instead`), add pins for all sixteen full-rack arranged songs, each converted song's key/tempo/chords/devices/structure/solo/drop facts as written, first-run single-303 starter wording, `PREV`/`NEXT`/`PAGE`, patch filter/filtered bank menu/`NOTHING MATCHES`/break picker filter/sampler layout wording. Add `gone`/`gone_re` guards for retired wording: `single-machine sketch`, `seven sketch`, `drum bank` on demo rows, `full-song demo row` exception wording, `Slow Acid demo` as first run, old "seven ... sketches" counts, etc. Keep existing valid pins and go guards; ensure pins are literal sentences in the flattened `$flat` book (read the existing `flat`/`gone` conventions at the top of check.sh). Run `./docs/guide/check.sh`; fix pins or prose until green.

- [ ] **Step 3: Run gate, record Progress, commit.** Run `./docs/guide/check.sh` (and cargo gates only if code changed), record in Progress, commit docs/check.sh.

## Task 2: Retake changed screenshots and record commands

**Files:**
- Modify: `docs/guide/src/img/banks-card.png` (new `BANKS` pager row)
- Modify: `docs/guide/src/img/fm-card.png` (shared patch card filter row and reflowed bank menu/voices)
- Modify: any first-run-state image whose pixels changed for the single-303 starter (`docs/guide/src/img/first-sound.png`, `running.png`, `clipboard-notice.png`, `top-strip.png`, `knob-row.png`, `step-row.png`, and inspect `switches.png`, `35-grid.png`, `sampler-card.png`, `kit-browser.png`, `chopper-face.png`, `poly-roll.png` etc. — retake only if the visible state genuinely differs, otherwise record "checked, unchanged" with reason)
- Modify: `docs/guide/src/img/README.md` (new picture session entry and per-image rows updated with state/commands)
- Modify: `plans/phase 69/13-docs-and-screenshots.md` (`## Progress`)
- Test: `./docs/guide/check.sh`, `import` PNG dimensions/state check, process cleanup check

**Interfaces:**
- Consumes: built `takka-acid` binary from `rust/`, existing `img/README.md` click recipes (`banks-card.png` row, `fm-card.png` row, first-run rows) and current `Rects`/`patch_card::{bank_rect, bank_menu_rect}`/`sampler_panel::card_rect` geometry (compute click coords from code, not from a grab; a throwaway `examples/print_rects.rs` deleted afterwards is allowed, or derive from design x/y × 2).
- Produces: updated committed PNGs and `img/README.md` rows recording the fresh display, `TAKKA_ACID_DATA_DIR`, exact click sequence, pointer park and kill confirmation.

- [ ] **Step 1: Build and take the mandatory retakes.** Build `cd rust && cargo build -p acid-app --bin takka-acid`. Pick a free display N (check `DISPLAY=:N xdotool getdisplaygeometry` says `2000 1400`; if a pre-existing server is on 1280x800 pick another display; never kill someone else's Xvfb), start `Xvfb :N -screen 0 2000x1400x24`, launch with `DISPLAY=:N WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY= TAKKA_ACID_DATA_DIR=<fresh dir> ./target/debug/takka-acid`, verify window `1960x1340`, and take:
  - `banks-card.png`: fresh empty data dir, click `BANKS` at bottom action row `bottom_row::cell(layout(980×670).actions, Action::Banks)` doubled (old 162,1266), wait 1 s, park pointer at 1990,1390, `import -window <id> docs/guide/src/img/banks-card.png`; verify visually the pager row shows `PREV`/`NEXT`/`PAGE 1 / 1` (or page count for 16 rows) and search/chips/sixteen demo rows/strip unchanged. Update/keep the `banks-card.png` row text (it now includes the pager row).
  - `fm-card.png`: fresh data dir, `+` at strip add rect doubled (`layout::strip_add_rect`), click picker's `FM` row (compute from `device_card::picker_rect`/`picker_rows`), wait for notice, click FM patch heading (`device_box::layout` patch rect), click bank selector (`patch_card::bank_rect(card_rect(panel,s), s)`), park pointer 1990,1390, grab; verify filter row visible between title and voices/menu and menu starts below filter; update row text.
  Kill exact app PID and Xvfb PID after each session; `pgrep -x takka-acid` and `pgrep -a Xvfb` must show none of ours.

- [ ] **Step 2: Inspect and retake first-run-state images if changed.** Launch a fresh first-run session (single-303 `New song` starter) and compare/inspect the images showing first-run state: `first-sound.png`, `running.png` (press space/focus window, 1 s), `clipboard-notice.png` (ctrl+c/ctrl+v within the second), `top-strip.png` (crop `1960x112+0+174 +repage`), `knob-row.png` (`-crop 1960x352+0+292 +repage`), `step-row.png` (`-crop 1960x160+0+898 +repage`). Because the starter line/tempo/knobs differ from Slow Acid, retake any whose pixels/content changed (likely all six) with the existing crop/commands; check `switches.png` (bottom action row unchanged), `35-grid.png`, `sampler-card.png` (sampler card layout unchanged), `kit-browser.png` (no filter on kit browser), `chopper-face.png`/`poly-roll.png`/`fm-face.png` etc. and record "checked, unchanged" with the reason if their content did not change. Add a new picture-session paragraph to `img/README.md` and update each retaken row with date/state/commands; if the `banks-card.png`/`fm-card.png` state text changed update those rows too.

- [ ] **Step 3: Verify and commit.** Run `cd rust && cargo build -p acid-app --bin takka-acid` if needed, check PNG dimensions (`identify`/file) are 1960×1340 for full grabs (crops as recorded), run `./docs/guide/check.sh`, confirm `pgrep -x takka-acid` empty and no session-opened Xvfb remains, record Progress with session summary and commands, commit images + `img/README.md`.

## Non-goals

- No code behavior changes beyond doc-correctness fixes; no new guide pages or new screenshot topics (e.g. a new break-picker screenshot is not added unless a page references one).
- No push to `main`.

## Progress

- [x] Task 1 — book, README, EAR_TESTING, skill, check pins — commit `dcd76b28`. Updated `01-what-it-is.md`, `03-first-sound.md`, `04-the-face.md`, `05-the-three-cards.md`, `07-a-starting-patch.md` (added to Files by supervisor ruling: it described the first-run Slow Acid patch, now the single-303 starter), `12-songs-and-demos.md`, `22-the-drum-machine.md`, `27-the-poly-sampler.md`, `28-the-fm-machine.md`, `README.md`, `EAR_TESTING.md` and `.agents/skills/takkaacid-song/SKILL.md`. All sixteen demos are now documented as full-rack arranged songs loading their whole rack/timeline as unsaved `New song` from every face; the seven converted songs describe tempo/bars/key/chords/device rosters/forms/automation and their `A1–A8` originals; the nine newer descriptions stayed intact; first run/`NEW` is the simple single-303 `New song` starter; `BANKS` documents search/chips/wheel/`PREV`/`NEXT`/`PAGE n / m`/reset and the shared patch/break card documents the `search` filter, filtered voices/bank titles, empty `NOTHING MATCHES` and the SAMPLER/PolySampler `PATCH` card keeping its layout. `check.sh` phase-69 pins replaced with literal prose pins for all sixteen songs, converted-song facts, starter, pager/filter and empty states; removed the retired `drum bank` and `the tempo the session already has` pins; added gone guards for sketch/drum-bank/full-song-exception/first-run-Slow-Acid wording (and corrected the band row count pin to 17 rows). Skill gained the verified FM factory voice names (`vrc2b`/`Harmonica`, `vrc1a2`/`Elec.Guit`, `vrc1a2`/`Comp.Lead`) and the seven landed conversions. Validation: `./docs/guide/check.sh` → `guide: ok` (no code changed, so no cargo gates run). No screenshots touched (Task 2).
- [x] Task 2 — screenshots and img/README — commit `2b652b70` (progress commit follows). Retook 36 pictures on one fresh `Xvfb :690 -screen 0 2000x1400x24` reused sequentially (checked `2000 1400` before every launch, window `1960x1340`, fresh empty `TAKKA_ACID_DATA_DIR` under `/tmp/takka-guide-69-*` per state, pointer parked at 1990,1390 before every grab, `import -window` uncropped unless a crop is named). Every uncropped fresh-session picture showed the old first-run `118 BPM` Slow Acid state, so all such pictures were retaken along with the mandatory `banks-card.png` (new `PREV`/`NEXT`/`PAGE 1 / 1` pager row under sixteen demo rows) and `fm-card.png` (new shared `search` filter row above the bank menu; menu now fits fifteen rows and starts below the filter) and the first-run crops `top-strip.png` (`130 BPM`), `knob-row.png` (default knobs), `step-row.png` (starter line), `35-grid.png` (starter line at 1/32), plus `device-card.png`, `theme-list.png`, `picker.png`, `two-devices.png`, `sampler-face.png`, `sampler-card.png`, `poly-face.png`, `poly-roll.png`, `drum-face.png`, `junior-face.png`, `texzy-face.png`, `re-player-face.png`, `chopper-face.png` (first break `Funk` row moved from 252 to 316 by the filter row), `ceazy-face.png`, `corgy-face.png`, `effect-picker.png`, `sidechain-card.png`, `amp-face.png`/`amp-face-page2.png`, `compressor-face.png`/`compressor-face-page2.png`, `vocoder-face.png`/`vocoder-face-page2.png`, `robot-face.png`, `mixer.png` and `song.png`. Checked and left untouched (recorded in `img/README.md` with reasons): `switches.png`, `transport.png`, `strip.png`, `sampler-lfo.png`, `delay-column.png` and `sampler-edit.png` (fresh grabs byte-identical), `drum-playing.png` (empty drum grid crop unchanged), and opaque full-panel cards `help-card.png`, `settings-card.png`, `performance-card.png`, `mapping-card.png`, `kit-browser.png`, `sample-browser.png` (content/layout modules unchanged; no face visible behind). `img/README.md` gained the phase-69.13 Task 2 session paragraph with the display, data dirs, exact click/crop commands and kill confirmation, corrected the stale scratch-data-directory first-run note and updated every retaken/checked row. Validation: `./docs/guide/check.sh` → `guide: ok`; all 49 PNGs have the recorded dimensions (`1960x1340` full grabs, crops matching rows); throwaway `examples/print_rects.rs` deleted; each app killed by exact PID after its session, `Xvfb :690` (PID 2125289) killed by exact PID and `pgrep -a Xvfb` / `pgrep -x takka-acid` printed nothing. No code changes, so no cargo gates. No WAVs or temp files committed; no push.
