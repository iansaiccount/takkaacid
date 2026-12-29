# Mixer strip bottom inset and larger send knobs — plan 06

> Follow-up to plans [`01`](01-ux-tidy-up.md)–[`05`](05-mixer-layout.md), requested by the player during the layout
> review. Branch `ux-tidy-up`; no push to `main`.

## What is wrong today

After plan 05 the mixer strip is 314 design px tall with its fader/meter row at design `26..182`, the four send cells
(`TRK1`/`GLB1`, `TRK2`/`GLB2`) at `188..216` and `216..244` (28 px tall each), and the key rows ending at `296` with
**18 design px** of empty strip below the lock keys (`314 - 296`). A boxed effects row's bottom-left spare keys sit
`boxed::SPARE_BOTTOM_INSET` (4 design px) above the outer bottom border. Because the send knobs are painted by
`boxed::paint_knob` with `radius = rect.height() * 0.5 - 10`, a 28 px cell gives them a 4 px radius — tiny.

## Design

All rows are design pixels scaled by the strip unit (`strip.height() / MIXER_STRIP_HEIGHT`).

- **Bottom inset matches the effects boxes:** make `boxed::SPARE_BOTTOM_INSET` public and use it for the strip's lock-row
  bottom inset (4 design px). The lock row ends 4 px above the strip bottom border instead of 18.
- **More height for the sends:** reduce `layout::MIXER_GAP` from `8.0` to `4.0` design px — the player's "lose a few
  pixels from the bottom of the channel mixer". Both mixer gaps stay equal (strip↔band 4, band↔actions 4), the effects
  band (`136`) and action row are unchanged, and the channel strip grows to **322 design px** (`MIXER_STRIP_HEIGHT`
  derived: `617 - 151 - 136 - 2*4 = 322`; strips `151..473`, band `477..613`, actions `617..649`).
- **Strip rows** (`ui/mixer_panel.rs`):
  - Name `4..20`, fader/meter `26..182` (156 px), PAN `24..84` unchanged.
  - The four send cells take the freed space: two rows of **39 design px** each, `188..227` and `227..266`
    (`boxed::paint_knob` radius becomes `39 * 0.5 - 10 = 9.5` design px, up from 4).
  - Key rows move down keeping their 4 px gaps: `PRE`/`POST` `270..284`, `SOLO`/`MUTE` `288..302`,
    `KEY LOCK`/`AUTO LOCK` `306..318`; strip bottom is `322`, so the lock bottom gap is `boxed::SPARE_BOTTOM_INSET` = 4.
- **Modal cards:** `MixerAreas::card_panel()` already spans strips+band; it remains in use, and the pickers still fit the
  smallest window (card centre moves down slightly; tests confirm).

### Guide and pins

- `docs/guide/src/24-the-mixer.md`: console now sits **four design px** above the bottom action row; strip is **322
  design px** tall; the send knobs are larger two-row cells; the lock keys sit the same four design px above the strip
  border as an effects box's spare keys.
- `docs/guide/src/20-reference.md`: strip height 314 → 322 design px.
- `docs/guide/check.sh`: update `eight design px above the bottom action row` / `314 design px tall` pins and add gone
  guards for the retired 8 px gap / 314 px height; pin the 4 px lock inset / larger send fact.
- Screenshots and `docs/guide/src/img/README.md` remain on hold until the player approves.

## Tests

- `ui/mixer_panel.rs`: strip row table updated (`TRK1`/`GLB1` 188..227, `TRK2`/`GLB2` 227..266, `PRE`/`POST` 270..284,
  `SOLO`/`MUTE` 288..302, lock keys 306..318); assert lock row bottom = strip bottom − `boxed::SPARE_BOTTOM_INSET`;
  assert send cells are 39 design px tall (up from 28); master fader/meter rows unchanged at 26..182.
- `ui/layout.rs` / `tests/panel_layout.rs`: `MIXER_STRIP_HEIGHT == 322`, strips `151..473`, band `477..613`, both gaps
  `4` design px at 0.65×/1.0×/1.6×; card panel still fits the picker/sidechain small-window tests.
- `tests/mixer_live.rs` and other geometry callers: any pinned strip height / gap / send row expectations updated; fader
  drags, tips and small-window send knob drags still pass.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`.

## Task list

- [x] **Task 1:** Expose `boxed::SPARE_BOTTOM_INSET`, set `MIXER_GAP` 4, grow the strip to 322 and the send cells to 39
  with the bottom rows at 4 px inset; update tests and guide prose/pins; run all gates + guide check; update Progress;
  commit `feat(ui): enlarge the mixer send knobs and use the bottom strip inset`.

## Non-goals

- No change to the effects band's internals, strip column widths, fader height (stays 156 px), PAN, mixer controls,
  master behaviour, other faces, or the bottom action row.
- No screenshots or `img/README.md` row updates until the player approves the layout.

## Progress

- [x] Task 1 — larger mixer send knobs, 4 px lock inset and 322 px strip.
  - `boxed::SPARE_BOTTOM_INSET` is now `pub`; `layout::MIXER_GAP` is `4.0` so `MIXER_STRIP_HEIGHT` derives to `322`
    (design strips `151..473`, band `477..613`, both gaps `4`).
  - `mixer_panel::strip_rects` rows are now sends `188..227` / `227..266` (39 design px cells), `PRE`/`POST`
    `270..284`, `SOLO`/`MUTE` `288..302`, and `KEY LOCK`/`AUTO LOCK` ending `boxed::SPARE_BOTTOM_INSET` (4 px) above the
    strip bottom (`306..318`).
  - `ui/mixer_panel.rs` tests pin the new row table, send cell height 39 and the lock-row bottom inset;
    `tests/panel_layout.rs` pins `MIXER_STRIP_HEIGHT == 322`, strips `151..473`, band `477..613` and both 4 px gaps at
    0.65×/1.0×/1.6×; `tests/mixer_live.rs` expects 39 px send cells.
  - Guide: `24-the-mixer.md` states four design px above the action row, a 322 design px strip, 39 design px send
    cells and the lock row's 4 px inset; `20-reference.md` says 322 design px; `check.sh` pins the new facts and guards
    the retired 8 px gap / 314 px height.
  - Evidence: `./docs/guide/check.sh` ok; `cargo nextest run --workspace` 3140 passed, 1 skipped;
    `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No screenshots or
    `img/README.md` changes.
