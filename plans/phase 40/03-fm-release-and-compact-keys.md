# 40.03 — FM release fix, compact buttons, no AUTO legend

## What is wrong today

- **FM RELEASE appears dead.** With the FM VCA active, `FmVoice::note_off` immediately keys up the DX7 note and
  `is_finished` retires the voice on `note.is_finished() || amp_env.is_idle()`. On a patch whose DX7 envelope release
  finishes early (for example `FM INIT`), the voice retires before the VCA release can run, so moving `RELEASE` has no
  audible effect; a long VCA release also cannot outlive the DX7 source. Neutral FM is bypassed and must stay
  bit-identical, so this only affects an active VCA.
- **Rectangular keys are too tall.** LFO shape/destination keys, performance keys (`OCT -`, octave well, `OCT +`,
  `CLEAR`, `RANDOM`) are 52 design px and switch-row keys (`BANK`, `PATTERN`, `COPY`, `PASTE`, `SAVE`, …) are 54 design
  px, while the bottom row (`REVERSE`, `TRANS -`, …) is 44 design px. The taller keys make the face look busier than it
  needs to.
- **The AUTO border/legend is fussy.** The player asked for it and has now asked to remove it; the three controls
  (`RANDOM`, `50%`, `CHROM`) stay in their right-hand positions without a group frame or legend.

## Design

### FM active VCA release

- When `amp_bypass` is true (neutral FM launch: attack 0, sustain 100 %, release 0), `note_off` keeps calling
  `self.note.keyup()` and `is_finished` keeps returning `self.note.is_finished()`; the old DX7 path stays bit-identical.
- When `amp_bypass` is false (any effective VCA control moved), `note_off` gates the VCA (`amp_env.gate_off()`) and the
  filter envelope, but leaves the DX7 note gated (no `self.note.keyup()`). The VCA release therefore fades the held DX7
  source for exactly the `RELEASE` time; `is_finished` returns `self.amp_env.is_idle()`. `panic()` still cuts
  immediately; `note_off_all`/stop/pause go through the same release; a stolen sounding voice still retriggers from its
  current VCA level; an inactive voice resets its VCA before `gate_on`.
- The existing `amp_env.silence_now()` on the inactive branch stays as a defensive reset. The regression test that used
  the old DX7-tail retirement to create an inactive voice with a non-zero VCA level is rewritten around the new
  lifetime rule (voice retires when VCA idle; reused voice starts from zero).
- Documentation/guide wording changes from “a long release never outlives the DX7 source” to “with the VCA active,
  `RELEASE` holds the DX7 source and fades it out over the chosen time; neutral bypass leaves the DX7 release in charge”.

### Compact rectangular keys and removing AUTO

- Introduce `layout::BUTTON_HEIGHT` as the 44 design-px key height matching the transport row. `layout::control_rect`
  and a new `control_rect_in(cell, design_band_height)` centre a 44 px rect in a group/performance/switch cell:
  - LFO shape/destination keys, `RANDOM`, `OCT -`, octave well, `OCT +`, `CLEAR` and every switch-row key
    (`BANK`, `PATTERN`, `COPY`, `PASTE`, `SAVE`, `BANKS`, `STEP`, `ROLL`, `SONG`, `MIX`) are 44 px high.
  - Dial controls stay at their 42 px face + 10 px caption inside the same 62 px group/performance boxes, so the legend
    spacing and dial size do not change.
  - `switches::cell` returns the 44 px key rect centred in the 54 px switch band; all existing click/font geometry
    derives from it, so the switch row's shortcuts and tests follow automatically.
- Remove the `AUTO` group border/legend: `row_perform` no longer calls `group::frame` for it; the right cluster keeps
  `RANDOM`, `50%`, `CHROM` right-aligned using the same key width/gap as the left cluster. Rename `perform_auto` to
  `perform_right` (or remove it if only the cells are needed) and update layout tests, `face_groups_live`, docs and
  `check.sh` pins accordingly. `ADSR`, `LFO1` and `LFO2` keep their thin borders and legends.

## Files and interfaces

- Modify `rust/crates/acid-core/src/fm/machine.rs`: `FmVoice::note_off` branches on `amp_bypass`; active `is_finished`
  uses `self.amp_env.is_idle()`; neutral bypass untouched.
- Modify `rust/crates/acid-app/src/ui/layout.rs`: `BUTTON_HEIGHT = 44.0`, `control_rect_in`, `control_rect`,
  `perform_cells` right cluster without AUTO padding (same width as left keys, right-aligned), remove `AUTO_*`
  constants/`perform_auto` (or rename), update tests.
- Modify `rust/crates/acid-app/src/ui/switches.rs`: `cell` returns the 44 px key rect inside the 54 px band; tests
  assert the key height and that centres/shortcuts still work.
- Modify `rust/crates/acid-app/src/ui/row_perform.rs`: no `group::frame` call; right cluster controls use `perform::cell`
  and `control_rect` as before; update comments.
- Modify tests: `acid-core/tests/fm_machine.rs` (release lifetime and inactive-voice regression rewrite),
  `acid-app/tests/fm_wiring.rs` (default `FM INIT` release 50 ms vs 500 ms audible tail), `amp_env_live.rs`,
  `face_groups_live.rs` (no AUTO legend/border; ADSR/LFO1/LFO2 only),
  `sampler_live.rs`/`fm_live.rs`/`panel_layout.rs`/`shortcuts_live.rs` where geometry changes, plus layout/knob/
  switches unit tests.
- Docs: update `04-the-face`, `10-performance-row`, `20-reference`, `26-the-sampler`, `27-the-poly-sampler`,
  `28-the-fm-machine`, `README.md`, `docs/guide/check.sh` to remove AUTO-group claims, mention 44 px keys and the FM
  active-release behaviour. No guide screenshot retakes until the player checks in again.

## Tests

- **FM release regression:** on the default `FM INIT` patch render 100 ms held, release the key, and compare the tail
  at 300–400 ms with `RELEASE` 50 ms vs 500 ms; the 500 ms release must still be audible and much louder than the
  50 ms one. Core tests verify neutral bypass still goes through `note.is_finished()` bit-identically, short VCA
  release cuts the tail, long VCA release keeps the voice alive until the VCA is idle, and panic cuts immediately.
- **Compact keys:** layout tests assert `control_rect` / LFO / performance / switch key heights are 44 design px, groups
  still 62 px tall with 42 px dials, and all cells stay inside their bands at 0.65× and 500×340. Existing panel tests
  that click key centres and check Shift shortcut underlines keep passing (the switch font and rect now both derive
  from the 44 px cell).
- **No AUTO group:** `face_groups_live` paints only `ADSR`, `LFO1`, `LFO2` on sampler/poly/FM and none on acid/drums;
  no border at the right cluster; `RANDOM` still rolls, `SHUFFLE` still swings, patch select still opens the card.
- **Gates:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## Non-goals

- No change to neutral FM sound, sampler/poly release, ADSR mapping, save format, controllers or templates.
- No change to band heights, step keys, top strip, cards, mixer or drum face.
- No screenshot retakes before the player's manual review.

## Tasks

1. **FM release root cause and fix.** Add the failing `fm_wiring` release test, verify it fails on the current branch,
   update `FmVoice` release/lifetime and the affected FM tests.
2. **Compact keys and AUTO removal.** Introduce 44 px key geometry, shrink switch-row keys, remove the AUTO border and
   legend, update layout/perform/switches and tests.
3. **Docs, gates and review check-in.** Update guide text and pins, run all four gates, then ask the player to check
   the app before retaking guide screenshots.

## Progress

- **Tasks 1–2 complete (2026-12-20):**
  - **FM release:** the failing `fm_wiring` regression (`FM INIT` with 500 ms release was silent 300–400 ms after key-up,
    RMS `1.25e-6`) confirmed an active VCA release was cut short by `note.keyup()` and
    `note.is_finished() || amp_env.is_idle()`. When the VCA is active, `FmVoice::note_off` now leaves the DX7 note gated
    and `is_finished` waits for `amp_env.is_idle()`; neutral bypass still calls `note.keyup()` and keeps
    `note.is_finished()` (bit-identical). Core tests updated: long release outlives the DX7 tail until VCA idle, reused
    voice starts from zero after VCA finish, panic/steal/decay tests green.
  - **Compact keys:** `layout::BUTTON_HEIGHT = 44.0`, `control_rect`/`control_rect_in` centre 44 px keys in
    group/performance/switch cells; `switches::cell` returns the 44 px rect; dials stay 42 px + caption. Layout tests,
    `face_groups_live` and `shortcuts_live` updated.
  - **AUTO removed:** `row_perform` no longer draws the AUTO border/legend; `perform_auto` and its constants are gone;
    the right cluster (RANDOM, 50%, CHROM) shares the left cluster's key width/gap and stays right-aligned.
    `face_groups_live` now expects only ADSR/LFO1/LFO2 and checks no right-cluster border.
  - Guide text/pins updated (no AUTO group, 44 px keys, FM active-release wording). **No screenshots retaken**; all four
    gates (`cargo test --workspace`, clippy `-D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`) are green.
- **Superseded for screenshots and review:** the player approved the face after plan 05; screenshots were retaken
  2026-12-20 under plan 05, and plan 05's branch review added the neutral-toggle release handoff fix and regressions in
  `fm/machine.rs` / `fm_machine.rs`.
