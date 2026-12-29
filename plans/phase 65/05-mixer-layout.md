# Mixer layout: lowered effects band and a longer fader — plan 05

> Follow-up to plans [`01`](01-ux-tidy-up.md)–[`04`](04-well-font-and-colours.md), requested by the player during the
> layout review. Branch `ux-tidy-up`; no push to `main`.

## What is wrong today

`layout::mixer_areas(knobs.area)` lays the console inside the old roll area (`knobs.area.top()` to `steps.bottom()`):
- channel strips are 234 design px tall (`y 151..385`), then an 8 px gap, then the 136 px effects band (`y 393..529`),
  leaving the 88 px space between the band and the new bottom action row (`y 617..649`) empty;
- the strip's fader/meter row is design `26..102` (76 px tall), with the sends, `PRE`/`POST`, `SOLO`/`MUTE` and lock keys
  packed below it.

The player wants the effects/EQ band moved down so its gap to the bottom action row matches the 8 px strip-to-band gap,
the strip bottom moved down to keep that same 8 px gap to the band, and the fader/meter row lengthened by the same
amount so the rows below it are pushed down.

## Design

All numbers are design pixels scaled by the panel's band unit (`knobs.area.height() / KNOB_BAND_HEIGHT`).

- **Band and strip positions** (`ui/layout.rs`):
  - Keep `MIXER_GAP = 8.0` and `MIXER_BAND_HEIGHT = 136.0`.
  - `mixer_areas` takes `&PanelLayout` (not the knob `Rect`) and lays out:
    - `band_bottom = l.actions.top() - MIXER_GAP * unit` → `609` at design (8 px above the action row at `617`);
    - `band_top = band_bottom - MIXER_BAND_HEIGHT * unit` → `473`;
    - `strips.bottom = band_top - MIXER_GAP * unit` → `465`;
    - `strips.top = l.knobs.area.top()` → `151`; strip height is therefore `314` design px.
  - `MIXER_STRIP_HEIGHT` is derived as `BANDS_PX[4].0 - BANDS_PX[1].0 - MIXER_BAND_HEIGHT - 2.0 * MIXER_GAP` (314),
    so the design constant and the bands cannot disagree. Update the doc comments.
  - Add `MixerAreas::card_panel(&self) -> Rect` (`strips.union(band)`) for the modal effect picker/sidechain card so
    their cards stay centred on the console and still fit the smallest window after the band moves down; update the
    call sites in `ui/mod.rs` and the picker/sidechain tests to use it.
- **Strip rows** (`ui/mixer_panel.rs`):
  - `FADER_TOP = 26.0` stays; `FADER_BOTTOM` becomes `182.0` (156 px tall, +80 px). `column_fader_meter` grows both the
    fader and its meter; the master uses the same helper and grows with it.
  - Every row below the fader shifts down by 80 design px, keeping the same gaps and the 18 px bottom margin:
    - `TRK1`/`GLB1` `188..216`, `TRK2`/`GLB2` `216..244`;
    - `PRE`/`POST` `248..262`, `SOLO`/`MUTE` `266..280`;
    - `KEY LOCK`/`AUTO LOCK` `284..296`.
  - `PAN` stays at `24..84` beside the top of the fader; strip name `4..20` unchanged.
- **Guide and pins**:
  - `docs/guide/src/24-the-mixer.md`: the console spans from the knob-band top to 8 design px above the bottom action
    row; a strip is 314 design px tall and its fader/meter row is longer (156 design px).
  - `docs/guide/src/20-reference.md`: strip height 234 → 314 design px.
  - `docs/guide/check.sh`: update the `234 design px tall` / `The 356 pixels` pins to the new facts and add gone guards
    for the retired 234 px and 356 px claims.
  - `docs/guide/src/img/README.md` and screenshots stay on hold until player layout approval.

## Tests

- `ui/layout.rs` / `tests/panel_layout.rs`: `mixer_areas(&l)` returns strips 314 design px tall at `151..465`, band at
  `473..609`, an 8 px gap strip↔band and an 8 px gap band↔actions at 0.65×, 1.0× and 1.6×; band width equals content
  width; `MixerAreas::card_panel` spans strips+band.
- `ui/mixer_panel.rs` unit tests: strip rows table updated to the new design rows, fader/meter row `26..182` (156 px),
  all rows still inside the strip, gaps preserved, master fader/meter share the same rows.
- `tests/mixer_live.rs` and other callers of `mixer_areas`: use the new `&PanelLayout` signature; update drag comments
  (fader travel 156 px); confirm fader drag still writes volume/master, effect picker and sidechain cards still fit the
  smallest window (using `card_panel`), and all mixer geometry tests pass.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`. No screenshots yet (player approval still pending).

## Task list

- [x] **Task 1:** Implement the layout/strip-row change, `card_panel` modal anchoring, all test updates and guide
  prose/pins; run all gates + guide check; update Progress; commit
  `feat(ui): lower the mixer effects band and lengthen the strip faders`.

## Non-goals

- No change to the effect band's internal 136 px layout, strip column width, mixer controls/behaviour, master semantics,
  or any non-mixer face/band.
- No change to the bottom action row or panel size.
- No screenshots or `img/README.md` row updates until the player approves the layout.

## Progress

- [x] Task 1 — lowered mixer effects band, longer strip fader and shifted key rows.
  - `layout::mixer_areas(&PanelLayout)` now places the 136 design px band 8 px above `actions.top()` (design `473..609`)
    and the strips from `knobs.area.top()` to 8 px above the band (design `151..465`); `MIXER_STRIP_HEIGHT` is derived as
    `BANDS_PX[4].0 - BANDS_PX[1].0 - MIXER_BAND_HEIGHT - 2.0 * MIXER_GAP` = 314. `MixerAreas::card_panel()` is
    `strips.union(band)` and the effect picker/sidechain card call sites and tests anchor to it.
  - `mixer_panel` strip rows: fader/meter `26..182` (156 px), `TRK1`/`GLB1` `188..216`, `TRK2`/`GLB2` `216..244`,
    `PRE`/`POST` `248..262`, `SOLO`/`MUTE` `266..280`, locks `284..296`; `PAN` `24..84` unchanged.
  - `tests/panel_layout.rs::the_mixer_scales_with_the_knob_band_it_is_drawn_over` now checks 314 px strips at
    `151..465`, band `473..609`, 8 px gaps to both the strips and the action row, band width, and `card_panel` at
    `0.65×`/`1.0×`/`1.6×`; `mixer_panel` row tests updated; guide prose/pins and gone guards updated in
    `24-the-mixer.md`, `20-reference.md`, `check.sh`.
  - Evidence: `cargo nextest run --workspace` 3140 passed, 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
    clean; `cargo fmt --check` clean; `./docs/guide/check.sh` ok. No screenshots or `img/README.md` changes, per plan.
